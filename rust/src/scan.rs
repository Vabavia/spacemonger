use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};
#[derive(Default)]
pub struct Progress {
    pub cancel: AtomicBool,
    pub files: AtomicUsize,
    pub dirs: AtomicUsize,
    pub errors: AtomicUsize,
}
#[derive(Default)]
pub struct Node {
    pub name: std::ffi::OsString,
    pub size: u64,
    pub modified: Option<std::time::SystemTime>,
    pub dir: bool,
    pub package: bool,
    pub format: Option<usize>,
    pub source: u8,
    #[cfg(target_os = "macos")]
    pub local: bool,
    pub children: Vec<Node>,
    pub files: usize,
    pub dirs: usize,
    pub problem: Option<String>,
}
impl Node {
    pub fn label(&self) -> String {
        super::display(Path::new(&self.name))
    }
    pub fn recount(&mut self) {
        self.size = 0;
        self.files = 0;
        self.dirs = 0;
        for n in &self.children {
            self.size = self.size.saturating_add(n.size);
            self.files += n.files;
            self.dirs += n.dirs + n.dir as usize
        }
        self.children
            .sort_unstable_by(|a, b| b.size.cmp(&a.size).then(a.name.cmp(&b.name)))
    }
    pub fn get(&self, index: &[usize]) -> &Self {
        index.iter().fold(self, |n, &i| &n.children[i])
    }
    pub fn path(&self, index: &[usize]) -> PathBuf {
        let mut p = PathBuf::from(&self.name);
        let mut n = self;
        for &i in index {
            n = &n.children[i];
            p.push(&n.name)
        }
        p
    }
    pub fn remove(&mut self, index: &[usize]) {
        if let Some((&i, rest)) = index.split_first() {
            if rest.is_empty() {
                self.children.remove(i);
            } else {
                self.children[i].remove(rest)
            }
            self.recount()
        }
    }
}
pub fn attrs(m: &fs::Metadata) -> String {
    let mut a = vec![];
    if m.permissions().readonly() {
        a.push("только чтение")
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        for (bit, name) in [
            (2, "скрытый"),
            (4, "системный"),
            (32, "архивный"),
            (256, "временный"),
            (512, "разреженный"),
            (1024, "точка повторной обработки"),
            (2048, "сжатый"),
            (4096, "офлайн"),
            (16384, "зашифрованный"),
        ] {
            if m.file_attributes() & bit != 0 {
                a.push(name)
            }
        }
    }
    if m.is_symlink() {
        a.push("ссылка")
    }
    if a.is_empty() {
        a.push("обычный")
    }
    a.join(", ")
}
pub fn link(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.is_dir() && m.file_attributes() & 1024 != 0 {
            return true;
        }
    }
    m.is_symlink()
}
pub fn scan(p: &Path, s: &Progress, depth: usize) -> Node {
    let mut n = Node {
        name: if depth == 0 {
            p.as_os_str()
        } else {
            p.file_name().unwrap()
        }
        .to_owned(),
        ..Default::default()
    };
    let mut read = || -> std::io::Result<()> {
        if cfg!(target_os = "macos")
            && depth > 0
            && (p == Path::new("/System/Volumes") || p == Path::new("/Volumes"))
        {
            return Err(std::io::Error::other("Другие тома открываются отдельно"));
        }
        let m = p.symlink_metadata()?;
        n.modified = m.modified().ok();
        if link(&m) || depth > 512 {
            return Err(std::io::Error::other(
                "Пропущена ссылка или слишком глубокий путь",
            ));
        }
        if m.is_dir() {
            let is_app = cfg!(target_os = "macos")
                && depth > 0
                && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"));
            n.dir = true;
            if depth > 0 {
                s.dirs.fetch_add(1, Relaxed);
            }
            for item in fs::read_dir(p)? {
                if s.cancel.load(Relaxed) {
                    return Ok(());
                }
                match item {
                    Ok(e) => n.children.push(scan(&e.path(), s, depth + 1)),
                    Err(_) => {
                        s.errors.fetch_add(1, Relaxed);
                    }
                }
            }
            n.recount();
            if is_app {
                n.package = true;
                n.format = crate::formats::lookup(p);
                n.source = 3;
                n.dir = false;
                n.files = 1;
                n.dirs = 0;
                n.children = vec![];
            }
        } else if m.is_file() {
            n.size = m.len();
            n.format = crate::formats::lookup(p);
            #[cfg(target_os = "macos")]
            {
                use std::os::macos::fs::MetadataExt;
                n.local = m.st_flags() & 0x40000000 == 0 && (m.st_blocks() > 0 || m.len() == 0);
            }
            n.files = 1;
            s.files.fetch_add(1, Relaxed);
        }
        Ok(())
    };
    if let Err(e) = read() {
        n.problem = Some(e.to_string());
        s.errors.fetch_add(1, Relaxed);
    }
    #[cfg(target_os = "macos")]
    if depth == 0 && !s.cancel.load(Relaxed) {
        let mut batch = vec![];
        queue(&mut n, p, &mut batch, s);
        if !s.cancel.load(Relaxed) {
            classify(&mut batch);
        }
    }
    n
}
#[test]
fn counts() {
    let s = Progress::default();
    let mut n = scan(Path::new("src"), &s, 0);
    assert!(n.files >= 2);
    let total = n.size;
    let first = n.children[0].size;
    assert!(n.path(&[0]).is_file());
    n.remove(&[0]);
    assert_eq!(n.size, total - first);
    s.cancel.store(true, Relaxed);
    assert!(scan(Path::new("src"), &s, 0).children.is_empty())
}
#[cfg(target_os = "macos")]
fn queue<'a>(n: &'a mut Node, p: &Path, batch: &mut Vec<(&'a mut Node, PathBuf)>, s: &Progress) {
    if s.cancel.load(Relaxed) {
        return;
    }
    if n.dir {
        for c in &mut n.children {
            let next = p.join(&c.name);
            queue(c, &next, batch, s);
        }
    } else if n.local && n.problem.is_none() && !n.package && n.format.is_none() {
        batch.push((n, p.to_owned()));
        if batch.len() == 64 {
            classify(batch);
            batch.clear()
        }
    }
}
#[cfg(target_os = "macos")]
fn classify(batch: &mut [(&mut Node, PathBuf)]) {
    use std::process::Command;
    if batch.is_empty() {
        return;
    }
    if let Ok(out) = Command::new("/usr/bin/mdls")
        .args([
            "-raw",
            "-name",
            "kMDItemContentType",
            "-name",
            "kMDItemContentTypeTree",
        ])
        .args(batch.iter().map(|x| &x.1))
        .output()
    {
        let data = String::from_utf8_lossy(&out.stdout);
        let fields: Vec<_> = data.trim_end_matches('\0').split('\0').collect();
        if out.status.success() && fields.len() == batch.len() * 2 {
            for ((node, _), parts) in batch.iter_mut().zip(fields.chunks_exact(2)) {
                node.format =
                    crate::formats::hint(parts[0]).or_else(|| crate::formats::hint(parts[1]));
                if node.format.is_some() {
                    node.source = 1;
                }
            }
        }
    }
    let mut unknown: Vec<_> = batch
        .iter_mut()
        .filter(|(n, _)| n.format.is_none())
        .collect();
    if unknown.is_empty() {
        return;
    }
    if let Ok(out) = Command::new("/usr/bin/file")
        .args(["-b", "--mime-type", "--"])
        .args(unknown.iter().map(|x| &x.1))
        .output()
    {
        let data = String::from_utf8_lossy(&out.stdout);
        if out.status.success() && data.lines().count() == unknown.len() {
            for (row, t) in unknown.iter_mut().zip(data.lines()) {
                row.0.format = crate::formats::hint(t);
                if row.0.format.is_some() {
                    row.0.source = 2
                }
            }
        }
    }
}
#[cfg(target_os = "macos")]
#[test]
fn mac_fixture() {
    let Some(dir) = std::env::var_os("SMX_FIXTURES") else {
        return;
    };
    let root = scan(Path::new(&dir), &Progress::default(), 0);
    for (label, expected) in [
        ("Note", 3),
        ("Photo", 1),
        ("Archive", 4),
        ("Example.app", 5),
    ] {
        let n = root.children.iter().find(|n| n.label() == label).unwrap();
        assert_eq!(
            n.format.map(|i| crate::formats::entry(i).0),
            Some(expected),
            "{label}"
        );
        if label == "Note" {
            assert_eq!(n.source, 1)
        }
        if n.package {
            assert!(!n.dir && n.children.is_empty() && n.files == 1 && n.size > 0)
        }
    }
}
