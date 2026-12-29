#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]
use eframe::egui::{self, *};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::Ordering::Relaxed, mpsc, Arc},
};
mod font;
mod locale;
mod toolbar;
use locale::tr;
mod formats;
mod map;
mod scan;
use scan::*;
fn size(n: u64) -> String {
    let mut v = n as f64;
    for u in ["Б", "КиБ", "МиБ", "ГиБ", "ТиБ", "ПиБ"] {
        if v < 1024. {
            return if u == "Б" {
                format!("{n} Б")
            } else {
                format!("{v:.1} {u}")
            };
        }
        v /= 1024.
    }
    format!("{n} Б")
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    dark: bool,
    system: bool,
    density: usize,
    kinds: bool,
    language: usize,
    name_delay: f32,

    bias: f32,
    file: usize,
    folder: usize,
    roll: bool,
    tips: bool,
    info: bool,
    delay: f32,
    fields: [bool; 6],
    animate: bool,
    remember: bool,
    disable: bool,
    auto: bool,
    free: bool,
    list: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: false,
            system: true,
            density: 3,
            kinds: false,
            language: 0,
            name_delay: 125.,

            bias: 0.,
            file: 0,
            folder: 0,
            roll: false,
            tips: true,
            info: true,
            delay: 250.,
            fields: [false, false, true, true, false, true],
            animate: true,
            remember: false,
            disable: false,
            auto: false,
            free: true,
            list: true,
        }
    }
}
#[derive(Default)]
struct App {
    cfg: Settings,
    pending_app: Option<std::ffi::OsString>,
    single_app: bool,
    root: Option<Node>,
    job: Option<(Arc<Progress>, mpsc::Receiver<Node>)>,
    zoom: Vec<usize>,
    sel: Vec<usize>,
    picker: bool,
    input: String,
    drives: Vec<(PathBuf, String, u64, u64)>,
    small: Option<font::Small>,
    expanded: std::collections::HashSet<Vec<usize>>,
    scroll: bool,
    settings: bool,
    draft: Settings,
    about: bool,

    filter: String,
    search_focus: bool,
    last_wheel: f64,
    title: String,
    props: bool,
    confirm: bool,
    msg: String,
    errors: usize,
    query: String,
    menu: Option<Pos2>,
    started: f64,
    hover: Option<(Vec<usize>, f64)>,
    rows: Vec<Vec<usize>>,
    dirty: bool,
}
#[derive(Clone, Copy)]
enum Action {
    Pick,
    Toggle,
    Parent,
    Zoom,
    Up,
    Full,
    Open,
    Info,
    Trash,
    Copy,
    Refresh,
}
use Action::*;
fn details(ui: &mut Ui, root: &Node, idx: &[usize], fields: [bool; 6]) {
    let n = root.get(idx);
    let path = root.path(idx);
    if fields[0] {
        ui.strong(n.label());
    }
    if fields[1] {
        ui.label(display(&path));
    }
    if fields[2] {
        ui.label(format!("{} Б   ·   {}", n.size, size(n.size)));
    }
    if n.dir {
        ui.label(format!("Файлов {}   Папок {}", n.files, n.dirs));
    }
    if fields[3] || fields[4] {
        if let Ok(m) = path.symlink_metadata() {
            if fields[3] {
                if let Ok(d) = m.modified() {
                    let dt: chrono::DateTime<chrono::Local> = d.into();
                    ui.label(format!("Изменено {}", dt.format("%d.%m.%Y  %H:%M:%S")));
                }
            }
            if fields[4] {
                ui.label(attrs(&m));
            }
        }
    }
    if fields[5] {
        if let Some(i) = n.format {
            ui.label(format!(
                "{} · {} · {}",
                kind(n),
                formats::entry(i).1,
                [
                    tr("Расширение"),
                    "Spotlight / UTI",
                    "MIME",
                    tr("Пакет приложения")
                ][n.source as usize]
            ));
        }
        ui.label(if n.dir {
            "■  Папка".to_string()
        } else {
            format!(
                "□  Файл {}",
                path.extension().unwrap_or_default().to_string_lossy()
            )
        });
    }
    if let Some(e) = &n.problem {
        ui.colored_label(Color32::ORANGE, e);
    }
}
impl App {
    fn disks(&mut self) {
        self.drives = sysinfo::Disks::new_with_refreshed_list()
            .iter()
            .map(|d| {
                (
                    d.mount_point().to_owned(),
                    d.name().to_string_lossy().into_owned(),
                    d.total_space(),
                    d.available_space(),
                )
            })
            .collect()
    }
    fn start(&mut self, p: PathBuf) {
        if self.job.is_some() {
            return;
        }
        let p = if cfg!(target_os = "macos")
            && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
        {
            self.pending_app = p.file_name().map(|e| e.to_owned());
            p.parent()
                .filter(|x| !x.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_owned()
        } else {
            self.pending_app = None;
            p
        };
        let p = match std::fs::canonicalize(&p) {
            Ok(p) if p.is_dir() => p,
            _ => {
                self.msg = format!("Каталог недоступен: {}", p.display());
                return;
            }
        };
        let (tx, rx) = mpsc::channel();
        let s = Arc::new(Progress::default());
        self.job = Some((s.clone(), rx));
        self.picker = false;
        self.msg.clear();
        self.menu = None;
        self.props = false;
        self.confirm = false;
        let package = self.pending_app.clone();
        std::thread::Builder::new()
            .stack_size(16 << 20)
            .spawn(move || {
                let n = if let Some(name) = package {
                    let item = scan(&p.join(name), &s, 1);
                    let mut base = Node {
                        name: p.into_os_string(),
                        dir: true,
                        children: vec![item],
                        ..Default::default()
                    };
                    base.recount();
                    base
                } else {
                    scan(&p, &s, 0)
                };
                let _ = tx.send(n);
            })
            .unwrap();
    }
    fn poll(&mut self, ctx: &Context) {
        let Some((s, rx)) = &self.job else { return };
        match rx.try_recv() {
            Ok(n) => {
                if !s.cancel.load(Relaxed) {
                    if let Some(e) = &n.problem {
                        self.msg = e.clone()
                    } else {
                        self.errors = s.errors.load(Relaxed);
                        self.expanded.clear();
                        let selected = self
                            .pending_app
                            .take()
                            .and_then(|name| n.children.iter().position(|x| x.name == name));
                        self.single_app = selected.is_some();
                        self.root = Some(n);
                        self.zoom.clear();
                        self.sel = selected.into_iter().collect();
                        self.scroll = true;
                        self.dirty = true;
                        self.filter.clear();
                        self.query.clear();
                        self.disks()
                    }
                }
                self.job = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.msg = tr("Сканирование прервано").into();
                self.job = None;
            }
            _ => {
                Window::new(tr("Сканирование"))
                    .collapsible(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        ui.spinner();
                        ui.label(format!(
                            "Файлов {}   Папок {}   Пропущено {}",
                            s.files.load(Relaxed),
                            s.dirs.load(Relaxed),
                            s.errors.load(Relaxed)
                        ));
                        if ui.button(tr("Отменить")).clicked() {
                            s.cancel.store(true, Relaxed)
                        }
                    });
                ctx.request_repaint_after(std::time::Duration::from_millis(90));
            }
        }
    }
    fn act(&mut self, a: Action, ctx: &Context) {
        let Some(root) = &self.root else { return };
        let p = root.path(&self.sel);
        match a {
            Pick => {
                self.disks();
                self.picker = true;
                return;
            }
            Toggle => {
                self.cfg.free = !self.cfg.free;
                return;
            }
            Parent => {
                if self.sel.len() > self.zoom.len() {
                    self.sel.pop();
                }
                return;
            }
            Refresh => {
                self.start(if self.single_app {
                    root.path(&[0])
                } else {
                    root.path(&[])
                });
                return;
            }
            Open => {
                if let Err(e) = open::that_detached(&p) {
                    self.msg = e.to_string()
                }
                return;
            }
            Copy => {
                ctx.copy_text(display(&p));
                return;
            }
            Trash => {
                self.confirm = !self.single_app
                    && !self.cfg.disable
                    && !self.sel.is_empty()
                    && root.get(&self.sel).problem.is_none();
                return;
            }
            Info => {
                self.props = true;
                return;
            }
            Zoom => {
                if !root.get(&self.sel).dir {
                    return;
                }
                self.zoom = self.sel.clone()
            }
            Up => {
                self.sel = self.zoom.clone();
                self.zoom.pop();
            }
            Full => {
                self.zoom.clear();
                self.sel.clear()
            }
        }
        self.expanded.clear();
        self.started = ctx.input(|i| i.time);
        self.query.clear();
        self.filter.clear();
        self.dirty = true;
    }
    fn delete(&mut self) {
        let Some(root) = &mut self.root else { return };
        if self.single_app || self.cfg.disable || self.sel.is_empty() {
            return;
        }
        let p = root.path(&self.sel);
        if !p.symlink_metadata().is_ok_and(|m| {
            !link(&m) && m.is_dir() == (root.get(&self.sel).dir || root.get(&self.sel).package)
        }) || std::fs::canonicalize(&p).ok().as_ref() != Some(&p)
        {
            self.msg = tr("Путь изменился. Обновите карту.").into();
            return;
        }
        match trash::delete(&p) {
            Err(e) => self.msg = e.to_string(),
            Ok(_) => {
                let base = root.path(&[]);
                if self.zoom.starts_with(&self.sel) {
                    self.zoom = self.sel[..self.sel.len() - 1].to_vec()
                }
                root.remove(&self.sel);
                self.expanded.clear();
                self.sel.clear();
                self.zoom.clear();

                self.rows.clear();
                self.dirty = true;
                self.props = false;
                self.disks();
                if self.cfg.auto {
                    self.start(base)
                }
            }
        }
    }
    fn choose(&mut self, ctx: &Context) {
        let mut go = None;
        Window::new(tr("Открыть диск или папку"))
            .default_width(510.)
            .open(&mut self.picker)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(tr("Тома"));
                ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                    for (path, name, total, free) in &self.drives {
                        if ui
                            .selectable_label(
                                false,
                                format!(
                                    "{}   {}     свободно {} из {}",
                                    path.display(),
                                    name,
                                    size(*free),
                                    size(*total)
                                ),
                            )
                            .clicked()
                        {
                            go = Some(path.clone())
                        }
                        if *total > 0 {
                            ui.add(
                                ProgressBar::new(1. - *free as f32 / *total as f32)
                                    .desired_height(4.),
                            );
                        }
                    }
                });
                ui.separator();
                ui.label(tr("Путь к папке или перетащите её в окно"));
                if !self.msg.is_empty() {
                    ui.colored_label(Color32::ORANGE, &self.msg);
                }
                ui.horizontal(|ui| {
                    let response =
                        ui.add(TextEdit::singleline(&mut self.input).desired_width(350.));
                    if ui.button(tr("Сканировать")).clicked()
                        || response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                    {
                        go = Some(PathBuf::from(&self.input))
                    }
                });
                if ui.button(tr("На уровень выше")).clicked() {
                    if let Some(p) = Path::new(&self.input).parent() {
                        self.input = p.display().to_string()
                    }
                }
                ScrollArea::vertical()
                    .id_salt("folders")
                    .max_height(165.)
                    .show(ui, |ui| {
                        if let Ok(dir) = std::fs::read_dir(&self.input) {
                            let mut dirs: Vec<_> = dir
                                .flatten()
                                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                                .collect();
                            dirs.sort_by_key(|e| e.file_name());
                            for e in dirs {
                                if ui
                                    .selectable_label(
                                        false,
                                        format!("▶  {}", e.file_name().to_string_lossy()),
                                    )
                                    .clicked()
                                {
                                    self.input = e.path().display().to_string()
                                }
                            }
                        }
                    });
            });
        if let Some(p) = go {
            self.start(p)
        }
    }
}
fn display(p: &Path) -> String {
    let s = p.display().to_string();
    s.strip_prefix(r"\\?\UNC\")
        .map(|x| format!(r"\\{x}"))
        .unwrap_or_else(|| s.trim_start_matches(r"\\?\").into())
}
fn settings(ui: &mut Ui, c: &mut Settings) {
    ui.horizontal(|ui| {
        for (i, label) in ["Русский", "English (US)", "English (UK/Aust.)", "Français"]
            .iter()
            .enumerate()
        {
            ui.selectable_value(&mut c.language, i, *label);
        }
    });
    ui.checkbox(&mut c.dark, tr("Тёмная тема"));
    ui.heading(tr("Карта"));
    let levels = [
        tr("Минимальная"),
        tr("Очень низкая"),
        tr("Обычная"),
        tr("Высокая"),
        tr("Очень высокая"),
        tr("Максимальная"),
        tr("Сверхплотная"),
    ];
    ComboBox::from_label(tr("Плотность"))
        .selected_text(levels[c.density.min(6)])
        .show_ui(ui, |ui| {
            for (i, label) in levels.iter().enumerate() {
                ui.selectable_value(&mut c.density, i, *label);
            }
        });
    ui.add(Slider::new(&mut c.bias, -20.0..=20.0).text(tr("Гориз. / вертик.")));
    let colors = [
        tr("Радуга"),
        tr("Пастель"),
        tr("Системные цвета"),
        tr("Белый"),
        tr("Светло-серый"),
        tr("Тёмно-серый"),
        tr("Красный"),
        tr("Оранжевый"),
        tr("Жёлтый"),
        tr("Зелёный"),
        tr("Бирюзовый"),
        tr("Синий"),
        tr("Фиолетовый"),
    ];
    for (title, v) in [(tr("Файлы"), &mut c.file), (tr("Папки"), &mut c.folder)] {
        ComboBox::from_label(title)
            .selected_text(colors[(*v).min(colors.len() - 1)])
            .show_ui(ui, |ui| {
                for (i, label) in colors.iter().enumerate() {
                    ui.selectable_value(v, i, *label);
                }
            });
    }
    ui.checkbox(&mut c.roll, tr("Рамка при наведении"));
    ui.checkbox(&mut c.animate, tr("Анимация переходов"));
    ui.separator();
    ui.horizontal(|ui| {
        ui.checkbox(&mut c.tips, tr("Имя при наведении"));
        ui.checkbox(&mut c.info, tr("Сведения"));
    });
    ui.add(Slider::new(&mut c.name_delay, 0.0..=5000.).text(tr("Имя, мс")));
    ui.add(Slider::new(&mut c.delay, 0.0..=5000.).text(tr("Сведения, мс")));
    ui.horizontal_wrapped(|ui| {
        for (v, s) in c.fields.iter_mut().zip([
            tr("Имя"),
            tr("Путь"),
            tr("Размер"),
            tr("Дата"),
            tr("Атрибуты"),
            tr("Значок и тип"),
        ]) {
            ui.checkbox(v, s);
        }
    });
    ui.separator();
    ui.checkbox(&mut c.remember, tr("Запоминать положение окна"));
    ui.checkbox(&mut c.disable, tr("Запретить удаление"));
    ui.checkbox(&mut c.auto, tr("Сканировать заново после удаления"));
    if ui.button(tr("Сбросить настройки")).clicked() {
        *c = Settings::default()
    }
}
impl eframe::App for App {
    fn save(&mut self, s: &mut dyn eframe::Storage) {
        eframe::set_value(s, "prefs", &self.cfg);
        if !self.cfg.remember {
            s.set_string("window", String::new())
        }
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        #[cfg(feature = "preview")]
        while self.job.is_some() {
            self.poll(ctx);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        #[cfg(not(feature = "preview"))]
        self.poll(ctx);
        if self.job.is_some() {
            return;
        }
        locale::set(self.cfg.language);
        let mut action = None;
        let active = self.job.is_none()
            && !self.confirm
            && !self.picker
            && !self.props
            && !self.settings
            && !self.about;
        if active && !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                for (k, a) in [
                    (Key::Enter, Zoom),
                    (Key::Backspace, Up),
                    (Key::Home, Full),
                    (Key::F5, Refresh),
                    (Key::Delete, Trash),
                    (Key::Space, Info),
                ] {
                    if i.key_pressed(k) {
                        action = Some(a)
                    }
                }
                if i.modifiers.command && i.key_pressed(Key::U) {
                    action = Some(Parent)
                }
                if i.modifiers.command && i.key_pressed(Key::F) {
                    self.cfg.list = true;
                    self.search_focus = true
                }
                if i.modifiers.command && i.key_pressed(Key::O) {
                    self.disks();
                    self.picker = true
                }
            });
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.picker = false;
            self.confirm = false;
            self.settings = false;
            self.about = false;
            self.props = false;
            self.menu = None
        }
        if (active || self.picker) && self.job.is_none() {
            if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                self.start(p)
            }
        }
        TopBottomPanel::top("tools")
            .min_height(if self.cfg.kinds {
                if ctx.screen_rect().width() < 880. {
                    135.
                } else {
                    96.
                }
            } else {
                68.
            })
            .show(ctx, |ui| {
                ui.add_enabled_ui(active, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.;
                        use toolbar::{button, Icon};
                        if button(ui, Icon::Folder, tr("Открыть"), active, false).clicked() {
                            self.disks();
                            self.picker = true
                        }
                        for (icon, a, hint) in [
                            (Icon::Refresh, Refresh, tr("Обновить")),
                            (Icon::Full, Full, tr("Вся карта")),
                            (Icon::ZoomIn, Zoom, tr("Приблизить")),
                            (Icon::ZoomOut, Up, tr("На уровень выше")),
                        ] {
                            if button(
                                ui,
                                icon,
                                if matches!(a, Refresh) { hint } else { "" },
                                active
                                    && allowed(
                                        a,
                                        self.root.as_ref(),
                                        &self.sel,
                                        &self.zoom,
                                        self.cfg.disable || self.single_app,
                                    ),
                                false,
                            )
                            .on_hover_text(hint)
                            .clicked()
                            {
                                action = Some(a)
                            }
                        }
                        ui.separator();
                        if button(ui, Icon::Free, tr("Свободно"), active, self.cfg.free).clicked()
                        {
                            self.cfg.free = !self.cfg.free
                        }
                        if button(ui, Icon::System, tr("Система"), active, self.cfg.system)
                            .clicked()
                        {
                            self.cfg.system = !self.cfg.system
                        }
                        if button(
                            ui,
                            Icon::Delete,
                            tr("В корзину"),
                            active
                                && allowed(
                                    Trash,
                                    self.root.as_ref(),
                                    &self.sel,
                                    &self.zoom,
                                    self.cfg.disable || self.single_app,
                                ),
                            false,
                        )
                        .clicked()
                        {
                            action = Some(Trash)
                        }
                        ui.separator();
                        if button(ui, Icon::Tree, tr("Дерево"), active, self.cfg.list).clicked()
                        {
                            self.cfg.list = !self.cfg.list;
                            self.dirty = true
                        }
                        if button(ui, Icon::Types, tr("По типам"), active, self.cfg.kinds).clicked()
                        {
                            self.cfg.kinds = !self.cfg.kinds;
                            self.filter.clear();
                            self.dirty = true;
                        }
                        ui.separator();
                        if button(ui, Icon::Settings, "", active, false)
                            .on_hover_text(tr("Настройки"))
                            .clicked()
                        {
                            self.draft = self.cfg.clone();
                            self.settings = true
                        }
                        if button(ui, Icon::Info, "", active, false)
                            .on_hover_text(tr("О программе"))
                            .clicked()
                        {
                            self.about = true
                        }
                    })
                });
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    let avail = ui.available_width();
                    ui.allocate_ui_with_layout(
                        vec2((avail - 300.).max(100.), 26.),
                        Layout::left_to_right(Align::Center).with_main_justify(true),
                        |ui| {
                            ui.horizontal(|ui| {
                                if let Some(root) = &self.root {
                                    if ui.link(display(Path::new(&root.name))).clicked() && active {
                                        action = Some(Full)
                                    }
                                    for i in 1..=self.zoom.len() {
                                        ui.label("›");
                                        if ui.link(root.get(&self.zoom[..i]).label()).clicked()
                                            && active
                                        {
                                            self.sel = self.zoom[..i].to_vec();
                                            action = Some(Zoom)
                                        }
                                    }
                                }
                            });
                        },
                    );
                    let search = ui.add_enabled(
                        active,
                        TextEdit::singleline(&mut self.query)
                            .desired_width(290.)
                            .hint_text(tr("Поиск во вложенных папках")),
                    );
                    if self.search_focus {
                        search.request_focus();
                        self.search_focus = false
                    }
                    if search.changed() {
                        self.cfg.list = true;
                        self.dirty = true
                    }
                });
                if self.cfg.kinds {
                    ui.horizontal_wrapped(|ui| {
                        for ext in TYPES {
                            let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
                            ui.painter().rect_filled(r, 0., kind_color(ext));
                            if ui.selectable_label(self.filter == ext, tr(ext)).clicked() {
                                if self.filter == ext {
                                    self.filter.clear()
                                } else {
                                    self.filter = ext.into()
                                }
                                self.dirty = true;
                                self.cfg.list = true
                            }
                        }
                    });
                }
            });
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            if !self.msg.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(Color32::ORANGE, &self.msg);
                    if ui.small_button("OK").clicked() {
                        self.msg.clear()
                    }
                });
            }
            if let Some(root) = &self.root {
                let n = root.get(&self.zoom);
                ui.horizontal_wrapped(|ui| {
                    ui.strong(size(n.size));
                    ui.label(format!(
                        "Файлов {}    Папок {}    Пропущено при сканировании {}",
                        n.files, n.dirs, self.errors
                    ));
                    ui.separator();
                    let selected = root.get(&self.sel);
                    let p = display(&root.path(&self.sel));
                    let volume = self
                        .drives
                        .iter()
                        .find(|d| display(Path::new(&root.name)) == display(&d.0));
                    let total = volume.map_or(root.size, |d| d.2);
                    let title = if self.sel.is_empty() {
                        if let Some(d) = volume {
                            format!(
                                "{} · {} / {} · {} — SpaceMongerX",
                                p,
                                size(d.2),
                                size(d.3),
                                tr("Свободно")
                            )
                        } else {
                            format!("{} · {} — SpaceMongerX", p, size(n.size))
                        }
                    } else {
                        format!(
                            "{} · {:.1}% · {} — SpaceMongerX",
                            p,
                            100. * selected.size as f64 / total.max(1) as f64,
                            size(selected.size)
                        )
                    };
                    if title != self.title {
                        ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
                        self.title = title
                    }
                    ui.label(p);
                });
            }
        });
        if let Some(root) = &self.root {
            let n = root.get(&self.zoom);
            if self.cfg.list {
                SidePanel::left("list")
                    .default_width(290.)
                    .min_width(190.)
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong(tr("Имя"));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.strong(tr("Размер"));
                            });
                        });
                        if self.dirty {
                            self.rows.clear();
                            flatten(
                                n,
                                &mut vec![],
                                &self.expanded,
                                &self.query.to_lowercase(),
                                &self.filter,
                                &mut self.rows,
                            );
                            self.dirty = false;
                        }
                        if !self.query.is_empty() || !self.filter.is_empty() {
                            ui.label(format!("Найдено {}", self.rows.len()));
                        }
                        ui.separator();
                        let h = (ui.available_height() - 180.).max(70.);
                        let mut tree = ScrollArea::vertical();
                        if self.scroll {
                            if let Some(i) = self.rows.iter().position(|p| {
                                self.sel.strip_prefix(self.zoom.as_slice()) == Some(p.as_slice())
                            }) {
                                tree =
                                    tree.vertical_scroll_offset((i as f32 * 24. - h / 2.).max(0.));
                            }
                            self.scroll = false;
                        }
                        tree.max_height(h).auto_shrink([false, false]).show_rows(
                            ui,
                            21.,
                            self.rows.len(),
                            |ui, range| {
                                for k in range {
                                    let item = n.get(&self.rows[k]);
                                    let mut idx = self.zoom.clone();
                                    idx.extend_from_slice(&self.rows[k]);
                                    ui.horizontal(|ui| {
                                        let rel = &self.rows[k];
                                        ui.add_space(((rel.len() - 1) * 12).min(100) as f32);
                                        if item.dir {
                                            let open = self.expanded.contains(rel);
                                            if ui
                                                .small_button(if open { "▼" } else { "▶" })
                                                .clicked()
                                            {
                                                if open {
                                                    self.expanded.remove(rel);
                                                } else {
                                                    self.expanded.insert(rel.clone());
                                                }
                                                self.dirty = true;
                                            }
                                        } else {
                                            ui.add_space(18.);
                                            if self.cfg.kinds {
                                                let (r, _) = ui.allocate_exact_size(
                                                    vec2(8., 8.),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    r,
                                                    0.,
                                                    kind_color(&kind(item)),
                                                );
                                            }
                                        }
                                        let label = item.label();
                                        let (rect, r) = ui.allocate_exact_size(
                                            vec2((ui.available_width() - 76.).max(38.), 21.),
                                            Sense::click(),
                                        );
                                        if self.sel == idx || r.hovered() {
                                            ui.painter().rect_filled(
                                                rect,
                                                2.,
                                                ui.visuals().selection.bg_fill,
                                            );
                                        }
                                        let ink = if ui.visuals().dark_mode {
                                            Color32::WHITE
                                        } else {
                                            Color32::BLACK
                                        };
                                        ui.painter().with_clip_rect(rect).text(
                                            rect.left_center() + vec2(3., 0.),
                                            Align2::LEFT_CENTER,
                                            label,
                                            FontId::proportional(13.),
                                            ink,
                                        );
                                        let r = r.on_hover_text(display(&root.path(&idx)));
                                        if active
                                            && (r.clicked()
                                                || r.secondary_clicked()
                                                || r.double_clicked())
                                        {
                                            self.sel = idx;
                                            if r.double_clicked() {
                                                action = Some(if item.dir { Zoom } else { Open })
                                            }
                                            if r.secondary_clicked() {
                                                self.menu = r.interact_pointer_pos()
                                            }
                                        }
                                        ui.label(size(item.size));
                                    });
                                }
                            },
                        );
                        ui.separator();
                        ScrollArea::vertical()
                            .id_salt("summary")
                            .max_height(90.)
                            .show(ui, |ui| {
                                details(
                                    ui,
                                    root,
                                    &self.sel,
                                    [true, false, true, false, false, false],
                                );
                            });
                        ui.add_enabled_ui(active, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for (label, a) in [
                                    (tr("Свойства"), Info),
                                    (tr("Открыть"), Open),
                                    (tr("В корзину"), Trash),
                                ] {
                                    if ui
                                        .add_enabled(
                                            allowed(
                                                a,
                                                self.root.as_ref(),
                                                &self.sel,
                                                &self.zoom,
                                                self.cfg.disable || self.single_app,
                                            ),
                                            Button::new(label),
                                        )
                                        .clicked()
                                    {
                                        action = Some(a)
                                    }
                                }
                            });
                        });
                    });
            }
        }
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let Some(root) = &self.root else {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.32);
                    ui.heading(tr("Карта диска"));
                    ui.label(tr("Перетащите папку сюда или выберите том"));
                });
                return;
            };
            let n = root.get(&self.zoom);
            let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
            let mut r = resp.rect;
            painter.rect_filled(
                r,
                0.,
                if self.cfg.dark {
                    Color32::from_gray(45)
                } else {
                    Color32::from_gray(240)
                },
            );
            if !self.single_app && self.cfg.free && self.zoom.is_empty() {
                if let Some((_, _, total, free)) = self
                    .drives
                    .iter()
                    .find(|d| display(Path::new(&root.name)) == d.0.display().to_string())
                {
                    let ratio = (*free as f32 / (*total).max(1) as f32).min(1.);
                    let mut area = r;
                    area.min.x = r.right() - r.width() * ratio;
                    r.max.x = area.left();
                    painter.rect_filled(
                        area,
                        3.,
                        if self.cfg.dark {
                            Color32::from_gray(28)
                        } else {
                            Color32::WHITE
                        },
                    );
                    painter.with_clip_rect(area).text(
                        area.center(),
                        Align2::CENTER_CENTER,
                        format!("Свободно\n{}\n{:.1}%", size(*free), ratio * 100.),
                        FontId::proportional(15.),
                        if self.cfg.dark {
                            Color32::LIGHT_GRAY
                        } else {
                            Color32::BLACK
                        },
                    );
                }
            }
            if n.size == 0 {
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    tr("Нет данных ненулевого размера"),
                    FontId::proportional(17.),
                    Color32::LIGHT_GRAY,
                );
                return;
            }
            let now = ctx.input(|i| i.time);
            if self.cfg.animate && self.started > 0. && now - self.started < 0.18 {
                r = r.shrink2(r.size() * ((0.18 - (now - self.started)) as f32 * 0.35));
                ctx.request_repaint()
            }
            let query = self.query.to_lowercase();
            let selected = self.sel.clone();
            let mut m = map::Map {
                clipped: false,
                small: self.small.as_ref(),
                query: &query,
                filter: &self.filter,
                mute_system: false,
                painter,
                pos: resp.hover_pos(),
                hit: None,

                selected: &selected,
                cfg: &self.cfg,
            };
            m.draw(r, n, &mut self.zoom.clone(), self.zoom.len());
            if resp.secondary_clicked() && m.hit.is_none() && active {
                self.sel = self.zoom.clone();
                self.menu = resp.interact_pointer_pos()
            }
            if let Some(idx) = m.hit.filter(|_| active && self.menu.is_none()) {
                let wheel = ctx.input(|i| i.raw_scroll_delta.y);
                if wheel.abs() > 0. && now - self.last_wheel > 0.22 {
                    self.last_wheel = now;
                    if wheel < 0. {
                        action = Some(Up)
                    } else {
                        self.sel = idx.clone();
                        if !root.get(&idx).dir {
                            self.sel.pop();
                        }
                        if self.sel.len() > self.zoom.len() {
                            action = Some(Zoom)
                        }
                    }
                }
                if resp.clicked() || resp.secondary_clicked() || resp.double_clicked() {
                    self.sel = idx.clone();
                    for i in 1..idx.len() - self.zoom.len() {
                        self.expanded
                            .insert(idx[self.zoom.len()..self.zoom.len() + i].to_vec());
                    }
                    self.dirty = true;
                    self.scroll = true;
                    if resp.secondary_clicked() {
                        self.menu = resp.interact_pointer_pos()
                    }
                    if resp.double_clicked() {
                        action = Some(if root.get(&idx).dir { Zoom } else { Open })
                    }
                }
                if self.hover.as_ref().map(|x| &x.0) != Some(&idx) {
                    self.hover = Some((idx.clone(), now))
                }
                if self.cfg.tips || self.cfg.info {
                    let elapsed = (now - self.hover.as_ref().unwrap().1) * 1000.;
                    let (name, info) = tip_state(&self.cfg, m.clipped, elapsed);
                    for (enabled, delay) in [
                        (self.cfg.tips && m.clipped, self.cfg.name_delay),
                        (self.cfg.info, self.cfg.delay),
                    ] {
                        if enabled && delay as f64 > elapsed {
                            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                                (delay as f64 - elapsed) / 1000.,
                            ));
                        }
                    }
                    if name || info {
                        egui::show_tooltip_at_pointer(ctx, ui.layer_id(), Id::new("tip"), |ui| {
                            ui.set_max_width(440.);
                            ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                            let mut f = if info { self.cfg.fields } else { [false; 6] };
                            f[0] |= name;
                            details(ui, root, &idx, f);
                        });
                    }
                }
            } else {
                self.hover = None
            }
        });
        if let Some(pos) = self.menu {
            let popup = Area::new(Id::new("context"))
                .fixed_pos(pos)
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(165.);
                        ui.vertical(|ui| {
                            for (a, label) in [
                                (Zoom, tr("Приблизить")),
                                (Up, tr("На уровень выше")),
                                (Full, tr("Вся карта")),
                                (Open, tr("Запустить / открыть")),
                                (Pick, tr("Открыть…")),
                                (Refresh, tr("Обновить")),
                                (
                                    Toggle,
                                    if self.cfg.free {
                                        tr("✓ Свободно")
                                    } else {
                                        tr("Свободно")
                                    },
                                ),
                                (Copy, tr("Копировать путь")),
                                (Info, tr("Свойства")),
                                (Trash, tr("В корзину…")),
                            ] {
                                if ui
                                    .add_enabled(
                                        allowed(
                                            a,
                                            self.root.as_ref(),
                                            &self.sel,
                                            &self.zoom,
                                            self.cfg.disable || self.single_app,
                                        ),
                                        Button::new(label),
                                    )
                                    .clicked()
                                {
                                    action = Some(a)
                                }
                            }
                        });
                    });
                });
            if (popup.response.clicked_elsewhere() && !ctx.input(|i| i.pointer.secondary_clicked()))
                || action.is_some()
            {
                self.menu = None
            }
        }
        if let Some(a) = action {
            self.act(a, ctx)
        }
        self.choose(ctx);
        let mut apply = false;
        let mut cancel = false;
        Window::new(tr("Настройки"))
            .open(&mut self.settings)
            .resizable(false)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.set_max_width(480.);
                settings(ui, &mut self.draft);
                ui.horizontal(|ui| {
                    apply = ui.button("OK").clicked();
                    cancel = ui.button(tr("Отмена")).clicked();
                });
            });
        if apply {
            self.cfg = self.draft.clone();
            ctx.set_theme(if self.cfg.dark {
                ThemePreference::Dark
            } else {
                ThemePreference::Light
            });
            self.filter.clear();
            self.dirty = true;
        }
        if apply || cancel {
            self.settings = false
        }
        Window::new(tr("О программе"))
            .open(&mut self.about)
            .show(ctx, |ui| {
                ui.heading("SpaceMongerX 0.2.0");
                ui.label("Rust · egui · SpaceMonger 1.4");
                ui.hyperlink("https://github.com/JRpersonal/spacemonger");
                ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                    ui.set_max_width(520.);
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                    ui.label(include_str!("../SpaceMonger-LICENSE.txt"));
                });
            });
        if let Some(root) = &self.root {
            Window::new(tr("Свойства"))
                .open(&mut self.props)
                .show(ctx, |ui| {
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                    ui.set_max_width(530.);
                    details(ui, root, &self.sel, [true; 6]);
                    if ui.button(tr("Копировать путь")).clicked() {
                        ctx.copy_text(display(&root.path(&self.sel)))
                    }
                });
            if self.confirm {
                let mut yes = false;
                Window::new(tr("Переместить в корзину?"))
                    .collapsible(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .show(ctx, |ui| {
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                        ui.set_max_width(500.);
                        details(ui, root, &self.sel, [true; 6]);
                        if root.get(&self.sel).dir {
                            ui.colored_label(
                                Color32::ORANGE,
                                tr("Будет перемещена вся папка, включая непрочитанные элементы."),
                            );
                        }
                        ui.horizontal(|ui| {
                            if ui.button(tr("Отмена")).clicked() {
                                self.confirm = false
                            }
                            yes = ui.button(tr("Переместить в корзину")).clicked()
                        });
                    });
                if yes {
                    self.confirm = false;
                    self.delete()
                }
            }
        }
    }
}
fn main() -> eframe::Result<()> {
    let mut opts = eframe::NativeOptions::default();
    opts.viewport = ViewportBuilder::default()
        .with_inner_size([1150., 750.])
        .with_min_inner_size([720., 460.]);
    eframe::run_native(
        "SpaceMongerX",
        opts,
        Box::new(|cc| {
            let mut app = App::default();
            app.cfg = cc
                .storage
                .and_then(|s| eframe::get_value(s, "prefs"))
                .unwrap_or_default();
            font::init(&cc.egui_ctx);
            if std::env::args_os().any(|s| s == "--types") {
                app.cfg.kinds = true;
            }
            if std::env::args_os().any(|s| s == "--dark") {
                app.cfg.dark = true;
            }
            if std::env::args_os().any(|s| s == "--map-only") {
                app.cfg.list = false;
            }
            app.small = font::Small::load(&cc.egui_ctx);
            cc.egui_ctx.set_theme(if app.cfg.dark {
                ThemePreference::Dark
            } else {
                ThemePreference::Light
            });
            cc.egui_ctx.style_mut(|s| {
                s.spacing.button_padding = vec2(5., 4.);
                s.spacing.item_spacing = vec2(4., 3.);
                s.wrap_mode = Some(TextWrapMode::Truncate)
            });
            app.input = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .unwrap_or_default();
            if let Some(p) = std::env::args_os()
                .skip(1)
                .find(|p| !p.to_string_lossy().starts_with("-"))
            {
                app.start(p.into())
            } else {
                app.disks();
                app.picker = false
            }
            Ok(Box::new(app))
        }),
    )
}

#[test]
fn navigate_and_protect_root() {
    let ctx = Context::default();
    let mut app = App::default();
    let mut root = Node {
        dir: true,
        ..Default::default()
    };
    root.children.push(Node {
        dir: true,
        name: "inner".into(),
        ..Default::default()
    });
    app.root = Some(root);
    app.act(Trash, &ctx);
    assert!(!app.confirm);
    app.sel.push(0);
    app.act(Zoom, &ctx);
    assert_eq!(app.zoom, [0]);
    app.act(Up, &ctx);
    assert!(app.zoom.is_empty());
    assert_eq!(app.sel, [0]);
    app.cfg.disable = true;
    app.act(Trash, &ctx);
    assert!(!app.confirm);
    app.cfg.disable = false;
    app.act(Trash, &ctx);
    assert!(app.confirm);
}
#[test]
fn names_and_sizes() {
    assert_eq!(display(Path::new(r"\\?\C:\Data")), r"C:\Data");
    assert_eq!(size(1536), "1.5 КиБ");
}
fn allowed(a: Action, r: Option<&Node>, sel: &[usize], zoom: &[usize], disable: bool) -> bool {
    let Some(root) = r else { return false };
    match a {
        Trash => !disable && !sel.is_empty() && root.get(sel).problem.is_none(),
        Zoom => sel != zoom && root.get(sel).dir,
        Up | Full => !zoom.is_empty(),
        _ => true,
    }
}
fn tip_state(c: &Settings, clipped: bool, ms: f64) -> (bool, bool) {
    (
        clipped && c.tips && ms >= c.name_delay as f64,
        c.info && ms >= c.delay as f64,
    )
}
const TYPES: [&str; 7] = [
    "Видео",
    "Изображения",
    "Аудио",
    "Документы",
    "Архивы и образы",
    "Программы",
    "Прочее",
];
fn kind_color(ext: &str) -> Color32 {
    let [r, g, b] = [
        [186, 140, 230],
        [122, 200, 120],
        [245, 176, 90],
        [110, 168, 235],
        [214, 188, 120],
        [232, 118, 118],
        [205, 205, 205],
    ][TYPES.iter().position(|&x| x == ext).unwrap_or(6)];
    Color32::from_rgb(r, g, b)
}
fn kind(n: &Node) -> String {
    TYPES[n.format.map(|i| formats::entry(i).0).unwrap_or(6)].to_owned()
}
fn flatten(
    n: &Node,
    path: &mut Vec<usize>,
    expanded: &std::collections::HashSet<Vec<usize>>,
    q: &str,
    filter: &str,
    rows: &mut Vec<Vec<usize>>,
) {
    let searching = !q.is_empty() || !filter.is_empty();
    for (i, c) in n.children.iter().enumerate() {
        path.push(i);
        let before = rows.len();
        let matched = (q.is_empty() || c.label().to_lowercase().contains(q))
            && (filter.is_empty() || !c.dir && kind(c) == filter);
        if !searching || matched {
            rows.push(path.clone())
        }
        if c.dir && (searching || expanded.contains(path)) {
            flatten(c, path, expanded, q, filter, rows);
            if searching && !matched && rows.len() > before {
                rows.insert(before, path.clone());
            }
        }
        path.pop();
    }
}
#[test]
fn independent_tips() {
    let c = Settings::default();
    assert_eq!(tip_state(&c, true, 130.), (true, false));
    assert_eq!(tip_state(&c, false, 251.), (false, true));
}
#[test]
fn nested_types() {
    let n = Node {
        dir: true,
        children: vec![scan(Path::new("src"), &Progress::default(), 0)],
        ..Default::default()
    };
    let mut rows = vec![];
    flatten(
        &n,
        &mut vec![],
        &Default::default(),
        "main",
        "Документы",
        &mut rows,
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(n.get(&rows[1]).label(), "main.rs");
}
