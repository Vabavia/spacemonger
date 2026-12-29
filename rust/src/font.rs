//! Bitmap Small Fonts at 96 dpi. Read from the local Windows installation only.
use super::*;
pub struct Small {
    atlas: TextureHandle,
    width: [u8; 256],
}
impl Small {
    pub fn load(ctx: &Context) -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
        let data = std::fs::read(dir.join("smalle.fon")).ok()?;
        let mut image = ColorImage::new([4096, 11], Color32::TRANSPARENT);
        let mut width = [0u8; 256];
        let f = data
            .windows(122)
            .enumerate()
            .find(|(_, h)| {
                h[0..2] == [0, 2] && h[88] == 11 && h[95] == 32 && h[118..120] == [2, 0]
            })?
            .0;
        let buf = &data[f..];
        for c in 32..=buf[96] as usize {
            let start = 118 + (c - 32) * 4;
            let row = buf.get(start..start + 4)?;
            let w = row[0].min(16);
            let offset = u16::from_le_bytes([row[2], row[3]]) as usize;
            width[c] = w;
            for x in 0..w as usize {
                for y in 0..11 {
                    if buf.get(offset + x / 8 * 11 + y)? & (128 >> (x % 8)) != 0 {
                        image[(16 * c + x, y)] = Color32::WHITE;
                    }
                }
            }
        }
        Some(Self {
            atlas: ctx.load_texture("Small Fonts", image, TextureOptions::NEAREST),
            width,
        })
    }
    pub fn line(&self, p: &Painter, r: Rect, y: f32, text: &str, left: bool, ink: Color32) -> bool {
        let w = text
            .bytes()
            .map(|b| self.width[b as usize] as f32)
            .sum::<f32>();
        let clipped = w > r.width() - 2.;
        let mut x = if left || clipped {
            r.left() + 2.
        } else {
            (r.center().x - w / 2.).floor()
        };
        for c in text.bytes() {
            if x >= r.right() {
                break;
            }
            let width = self.width[c as usize] as f32;
            let u = c as f32 / 256.;
            p.image(
                self.atlas.id(),
                Rect::from_min_size(pos2(x, y.floor()), vec2(width, 11.)),
                Rect::from_min_max(pos2(u, 0.), pos2(u + width / 4096., 1.)),
                ink,
            );
            x += width
        }
        clipped
    }
}
pub fn init(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let windows = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default()).join("Fonts");
    for (key, paths) in [
        (
            "labels",
            vec![
                windows.join("micross.ttf"),
                PathBuf::from("/System/Library/Fonts/Supplemental/Arial.ttf"),
            ],
        ),
        (
            "interface",
            vec![
                windows.join("segoeui.ttf"),
                PathBuf::from("/System/Library/Fonts/Supplemental/Arial.ttf"),
            ],
        ),
    ] {
        let family = if key == "labels" {
            FontFamily::Name("labels".into())
        } else {
            FontFamily::Proportional
        };
        let mut list = fonts.families[&FontFamily::Proportional].clone();
        if let Some(data) = paths
            .iter()
            .filter(|p| p.is_absolute())
            .find_map(|p| std::fs::read(p).ok())
        {
            fonts
                .font_data
                .insert(key.into(), FontData::from_owned(data).into());
            list.insert(0, key.into());
        }
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts)
}
