use std::{collections::HashMap, path::Path, sync::OnceLock};
struct Formats {
    ext: HashMap<&'static str, usize>,
    rows: Vec<(usize, &'static str, &'static str, &'static str)>,
}
fn table() -> &'static Formats {
    static DB: OnceLock<Formats> = OnceLock::new();
    DB.get_or_init(|| {
        let mut f = Formats {
            ext: HashMap::new(),
            rows: vec![],
        };
        for line in include_str!("formats.txt").lines() {
            let mut parts = line.split('|');
            let c = parts.next().unwrap().parse().unwrap();
            let name = parts.next().unwrap();
            for e in parts.next().unwrap().split_whitespace() {
                f.ext.insert(e, f.rows.len());
            }
            f.rows.push((
                c,
                name,
                parts.next().unwrap_or_default(),
                parts.next().unwrap_or_default(),
            ));
        }
        f
    })
}
pub fn lookup(path: &Path) -> Option<usize> {
    let db = table();
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    for (i, _) in name.match_indices('.') {
        if let Some(&idx) = db.ext.get(&name[i + 1..]) {
            return Some(idx);
        }
    }
    None
}
pub fn entry(i: usize) -> (usize, &'static str) {
    let r = table().rows[i];
    (r.0, r.1)
}
#[cfg(any(target_os = "macos", test))]
pub fn hint(s: &str) -> Option<usize> {
    let s = s.to_ascii_lowercase();
    table()
        .rows
        .iter()
        .enumerate()
        .flat_map(|(i, row)| {
            row.2
                .split_whitespace()
                .chain(row.3.split_whitespace())
                .map(move |key| (i, key))
        })
        .filter(|(_, key)| {
            s.split(|c: char| c.is_whitespace() || matches!(c, '"' | ',' | '(' | ')' | ';'))
                .any(|part| {
                    part == *key
                        || key.ends_with('/') && part.starts_with(key)
                        || part.strip_prefix(key).is_some_and(|x| x.starts_with('.'))
                })
        })
        .max_by_key(|(_, key)| key.len())
        .map(|(i, _)| i)
}
#[test]
fn formats() {
    let f = table();
    assert!(f.ext.len() > 450);
    for (name, k) in [
        ("a.TAR.GZ", 4),
        ("a.fb2.zip", 3),
        ("foo.JPEG", 1),
        ("b.MKV", 0),
        ("run.EXE", 5),
        ("a.aac", 2),
    ] {
        assert_eq!(entry(lookup(Path::new(name)).unwrap()).0, k)
    }
    assert_eq!(entry(hint("public.image").unwrap()).0, 1);
    assert_eq!(entry(hint("application/pdf").unwrap()).1, "PDF");
    assert!(hint("public.data").is_none());
}
