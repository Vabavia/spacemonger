use super::*;
#[derive(Clone, Copy)]
pub enum Icon {
    Folder,
    Refresh,
    ZoomIn,
    ZoomOut,
    Full,
    Info,
    Free,
    System,
    Delete,
    Tree,
    Types,
    Settings,
}
pub fn button(ui: &mut Ui, icon: Icon, label: &str, enabled: bool, on: bool) -> Response {
    let ink = if enabled {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let g = ui
        .painter()
        .layout_no_wrap(label.into(), FontId::proportional(13.), ink);
    let (r, res) = ui.allocate_exact_size(
        vec2(
            26. + g.size().x + if label.is_empty() { 0. } else { 5. },
            25.,
        ),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let p = ui.painter();
    if on || res.hovered() && enabled {
        let bg = if on {
            if ui.visuals().dark_mode {
                Color32::from_rgb(36, 76, 110)
            } else {
                Color32::from_rgb(207, 232, 255)
            }
        } else {
            ui.visuals().widgets.hovered.bg_fill
        };
        p.rect_filled(r, 3., bg);
        p.rect_stroke(
            r,
            3.,
            Stroke::new(
                1_f32,
                if on {
                    Color32::from_rgb(121, 183, 241)
                } else {
                    Color32::GRAY
                },
            ),
            StrokeKind::Inside,
        );
    }
    let c = pos2(r.left() + 13., r.center().y);
    let stroke = Stroke::new(1_f32, ink);
    let line = |a: f32, b: f32, x: f32, y: f32| {
        p.line_segment([c + vec2(a, b), c + vec2(x, y)], stroke);
    };
    let circle = |x: f32, y: f32, r: f32| {
        p.circle_stroke(c + vec2(x, y), r, stroke);
    };
    match icon {
        Icon::Folder => {
            for [a, b, x, y] in [
                [-7., 5., -7., -6.],
                [-7., -6., -2., -6.],
                [-2., -6., 0., -4.],
                [0., -4., 6., -4.],
                [6., -4., 6., -2.],
                [-7., 5., 5., 5.],
                [5., 5., 7., -2.],
                [7., -2., -5., -2.],
                [-5., -2., -7., 5.],
            ] {
                line(a, b, x, y)
            }
        }
        Icon::Refresh => {
            circle(0., 0., 6.);
            line(1., -2., 6., -2.);
            line(6., -2., 6., -7.)
        }
        Icon::ZoomIn | Icon::ZoomOut => {
            circle(-1.5, -1.5, 5.);
            line(2., 2., 7., 7.);
            line(-4., -1.5, 1., -1.5);
            if matches!(icon, Icon::ZoomIn) {
                line(-1.5, -4., -1.5, 1.)
            }
        }
        Icon::Full => {
            line(-6., 6., 6., -6.);
            for d in [-6., 6.] {
                line(d, -d, d, 0.);
                line(d, -d, 0., -d)
            }
        }
        Icon::Info => {
            circle(0., 0., 7.);
            line(0., -1., 0., 4.);
            line(0., -5., 0., -3.)
        }
        Icon::Free => {
            circle(0., 0., 7.);
            line(0., -7., 0., 0.);
            line(0., 0., 7., 0.)
        }
        Icon::System => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(13., 9.)),
                1.,
                stroke,
                StrokeKind::Inside,
            );
            line(-7., 6., 7., 6.)
        }
        Icon::Delete => {
            line(-7., -5., 7., -5.);
            line(-2., -7., 2., -7.);
            line(-4., 6., 4., 6.);
            for d in [-1., 1.] {
                line(d * 5., -4., d * 4., 6.);
                line(d * 2., -2., d * 2., 4.)
            }
        }
        Icon::Tree => {
            line(-5., -6., -5., 5.);
            for y in [-5., 0., 5.] {
                line(-5., y, 5., y)
            }
        }
        Icon::Types => {
            for (i, k) in TYPES.iter().take(3).enumerate() {
                p.rect_filled(
                    Rect::from_center_size(c + vec2(i as f32 * 5. - 5., 0.), vec2(4., 12.)),
                    0.,
                    kind_color(k),
                );
            }
        }
        Icon::Settings => {
            circle(0., 0., 5.);
            circle(0., 0., 2.);
            for i in 0..8 {
                let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                line(v.x * 5., v.y * 5., v.x * 7., v.y * 7.)
            }
        }
    }
    p.galley(pos2(r.left() + 24., c.y - g.size().y / 2.), g, ink);
    res
}
