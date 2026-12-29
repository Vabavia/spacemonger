// Layout and palette ported from JRpersonal/spacemonger, MIT. See SpaceMonger-LICENSE.txt.
use super::*;
const PALETTE: [[u8; 3]; 24] = [
    [0xFF, 0x7F, 0x7F],
    [0xFF, 0xBF, 0x7F],
    [0xFF, 0xFF, 0x00],
    [0x7F, 0xFF, 0x7F],
    [0x7F, 0xFF, 0xFF],
    [0xBF, 0xBF, 0xFF],
    [0xBF, 0xBF, 0xBF],
    [0xFF, 0x7F, 0xFF],
    [0xFF, 0xBF, 0xBF],
    [0xFF, 0xDF, 0xBF],
    [0xFF, 0xFF, 0xBF],
    [0xBF, 0xFF, 0xBF],
    [0xDF, 0xFF, 0xFF],
    [0xDF, 0xDF, 0xFF],
    [0xDF, 0xDF, 0xDF],
    [0xFF, 0xBF, 0xFF],
    [0xBF, 0x7F, 0x7F],
    [0xBF, 0x9F, 0x5F],
    [0xBF, 0xBF, 0x3F],
    [0x7F, 0xBF, 0x7F],
    [0x7F, 0xBF, 0xBF],
    [0x9F, 0x9F, 0xFF],
    [0x9F, 0x9F, 0x9F],
    [0xBF, 0x7F, 0xBF],
];
fn palette(i: usize) -> Color32 {
    let [r, g, b] = PALETTE[i];
    Color32::from_rgb(r, g, b)
}
fn tint(c: Color32, f: impl Fn(u8) -> u8) -> Color32 {
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}
pub struct Map<'a> {
    pub painter: Painter,
    pub pos: Option<Pos2>,
    pub hit: Option<Vec<usize>>,
    pub clipped: bool,
    pub selected: &'a [usize],
    pub cfg: &'a Settings,
    pub small: Option<&'a font::Small>,
    pub query: &'a str,
    pub filter: &'a str,
    pub mute_system: bool,
}
fn split(r: Rect, f: f32, bias: f32) -> (Rect, Rect) {
    let mut a = r;
    let mut b = r;
    if r.width() * (8. + bias.max(0.)) > r.height() * (8. + (-bias).max(0.)) {
        a.max.x = r.left() + (f * r.width()).floor();
        b.min.x = a.max.x
    } else {
        a.max.y = r.top() + (f * r.height()).floor();
        b.min.y = a.max.y
    }
    (a, b)
}

impl Map<'_> {
    fn paint(&mut self, r: Rect, n: &Node, path: &mut Vec<usize>, depth: usize, placeholder: bool) {
        let folder = n.dir && !placeholder;
        let selected = !placeholder && path.as_slice() == self.selected;
        let over = self.pos.is_some_and(|p| r.contains(p));
        if over && !placeholder {
            self.hit = Some(path.clone());
            self.clipped = false;
        }
        let i = depth % 8;
        let scheme = if n.dir {
            self.cfg.folder
        } else {
            self.cfg.file
        };
        let (mut c, mut hi, mut lo) = (palette(i), palette(i + 8), palette(i + 16));
        if self.cfg.kinds {
            if n.dir {
                let g = if self.cfg.dark { 160 } else { 236 } - (depth % 4) as u8 * 8;
                c = Color32::from_gray(g);
                hi = Color32::from_gray(250);
                lo = Color32::from_gray(g - 40)
            } else {
                c = kind_color(&kind(n));
                hi = tint(c, |x| x.saturating_add(40));
                lo = tint(c, |x| (x as u16 * 3 / 4) as u8)
            }
        } else if scheme == 1 {
            for v in [&mut c, &mut hi, &mut lo] {
                *v = tint(*v, |x| 127 + x / 2 + x % 2)
            }
        } else if scheme > 1 {
            c = match scheme {
                2 => Color32::from_gray(240),
                3 => Color32::WHITE,
                4 => Color32::from_gray(191),
                5 => Color32::from_gray(127),
                _ => palette([0, 1, 2, 3, 4, 5, 7][(scheme - 6).min(6)]),
            };
            hi = tint(c, |x| x.saturating_add(55));
            lo = tint(c, |x| x.saturating_sub(60));
        }
        if self.cfg.roll {
            if over {
                lo = c;
                c = hi;
                hi = Color32::WHITE
            } else {
                hi = c;
                c = lo
            }
        }
        let system = self.mute_system
            || (depth == 0
                && matches!(
                    n.label().to_ascii_lowercase().as_str(),
                    "windows"
                        | "program files"
                        | "program files (x86)"
                        | "system"
                        | "system volume information"
                        | "programdata"
                ));
        let muted = (!self.query.is_empty() && !n.label().to_lowercase().contains(self.query))
            || (!self.filter.is_empty() && !n.dir && kind(n) != self.filter)
            || (!self.cfg.system && system);
        if muted {
            for v in [&mut c, &mut hi, &mut lo] {
                *v = tint(*v, |x| 192 + x / 4)
            }
        }
        if selected {
            c = Color32::BLACK;
            hi = c;
            lo = c
        }
        let p = self.painter.with_clip_rect(r);
        let fill = |r: Rect, c| {
            if r.is_positive() {
                p.rect_filled(r, 0., c);
            }
        };
        let px = 1. / p.pixels_per_point();
        fill(r, Color32::BLACK);
        let inside = Rect::from_min_max(r.min + Vec2::splat(px), r.max);
        fill(inside, lo);
        fill(
            Rect::from_min_max(inside.min, inside.max - Vec2::splat(px)),
            hi,
        );
        fill(inside.shrink(px), c);
        if placeholder {
            return;
        }
        let scaled = p.pixels_per_point() > 1.01;
        let line = if scaled { 16. } else { 12. };
        let ink = if selected {
            Color32::WHITE
        } else if muted {
            Color32::GRAY
        } else {
            Color32::BLACK
        };
        let draw = |s: &str, y: f32, left: bool| {
            if !scaled && s.is_ascii() {
                if let Some(font) = self.small {
                    return font.line(&p, r, y, s, left, ink);
                }
            }
            let t = p.layout_no_wrap(
                s.to_owned(),
                FontId::new(
                    if scaled { 11. } else { 10. },
                    FontFamily::Name("labels".into()),
                ),
                ink,
            );
            let clipped = t.size().x > r.width() - 4.;
            let x = if clipped || left {
                r.left() + if scaled { 4. } else { 2. }
            } else {
                r.center().x - t.size().x / 2.
            };
            p.galley(pos2(x, y), t, ink);
            clipped
        };
        let label = if folder {
            format!("{} ({})", n.label(), map_size(n.size))
        } else {
            n.label()
        };
        let mut y = if folder {
            r.top() + if scaled { 3. } else { 1. }
        } else {
            r.center().y - 5.5
        };
        if !folder && r.height() >= line * 3. && r.width() >= line * 4. {
            draw(&map_size(n.size), y + 1., false);
            if let Some(t) = n.modified {
                let dt: chrono::DateTime<chrono::Local> = t.into();
                draw(
                    &dt.format("%d.%m.%Y %H:%M").to_string(),
                    y + line - 1.,
                    false,
                );
            }
            y -= line
        }
        let clipped = draw(&label, y, folder);
        if over {
            self.clipped = clipped
        }
        if folder && depth < 512 {
            let body = Rect::from_min_max(r.min + vec2(3., line), r.max - vec2(3., 3.));
            fill(
                body,
                if self.cfg.dark {
                    Color32::from_gray(45)
                } else {
                    Color32::from_gray(240)
                },
            );
            let old = self.mute_system;
            self.mute_system = system;
            self.draw(body, n, path, depth + 1);
            self.mute_system = old;
        }
    }
    pub fn draw(&mut self, r: Rect, n: &Node, path: &mut Vec<usize>, depth: usize) {
        let ids = (0..n.children.partition_point(|n| n.size > 0)).collect::<Vec<_>>();
        self.group(r, &n.children, path, &ids, depth, n.size)
    }
    fn group(
        &mut self,
        r: Rect,
        list: &[Node],
        path: &mut Vec<usize>,
        indices: &[usize],
        depth: usize,
        total: u64,
    ) {
        if total == 0 || indices.is_empty() || !r.is_positive() {
            return;
        }
        let (w, h) = DENSITY[self.cfg.density.min(6)];
        let tiny = r.width() <= w || r.height() <= h;
        if indices.len() == 1 || tiny {
            let i = indices[0];
            path.push(i);
            self.paint(r, &list[i], path, depth, tiny);
            path.pop();
            return;
        }
        let (a, b, sum) = balance(list, indices);
        let (left, right) = split(r, sum as f32 / total as f32, self.cfg.bias);
        self.group(left, list, path, &a, depth, sum);
        self.group(right, list, path, &b, depth, total - sum);
    }
}
pub const DENSITY: [(f32, f32); 7] = [
    (96., 64.),
    (64., 48.),
    (48., 32.),
    (32., 24.),
    (24., 16.),
    (16., 12.),
    (8., 6.),
];
fn balance(list: &[Node], indices: &[usize]) -> (Vec<usize>, Vec<usize>, u64) {
    let (mut a, mut b) = (vec![], vec![]);
    let (mut x, mut y) = (0u64, 0u64);
    for &i in indices {
        if x <= y {
            a.push(i);
            x = x.saturating_add(list[i].size)
        } else {
            b.push(i);
            y = y.saturating_add(list[i].size)
        }
    }
    (a, b, x)
}
#[test]
fn balanced_groups() {
    let nodes = [8, 7, 6, 5].map(|size| Node {
        size,
        ..Default::default()
    });
    assert_eq!(balance(&nodes, &[0, 1, 2, 3]), (vec![0, 3], vec![1, 2], 13))
}
#[test]
fn area() {
    for b in [-1., 0., 1.] {
        let (a, c) = split(Rect::from_min_size(Pos2::ZERO, vec2(100., 50.)), 0.25, b);
        assert_eq!(a.area(), 1250.);
        assert_eq!(c.area(), 3750.)
    }
}

fn map_size(bytes: u64) -> String {
    let mut v = bytes as f64;
    for unit in ["B", "KB", "MB", "GB", "TB", "PB", "EB"] {
        if v < 1024. {
            return if v < 10. && v.fract() > 0.05 {
                format!("{v:.1} {unit}")
            } else {
                format!("{v:.0} {unit}")
            };
        }
        v /= 1024.;
    }
    bytes.to_string()
}
