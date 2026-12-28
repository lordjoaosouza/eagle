use super::theme;
use crate::logos;
use crate::platform::{self, Pixels};
use crate::proto::Os;
use egui::{Color32, Context, Painter, Pos2, Rect, Stroke, TextureHandle, Ui, Vec2, vec2};

pub const TRAY_IDLE: &[u8] = include_bytes!("../../assets/tray.png");
pub const TRAY_ON: &[u8] = include_bytes!("../../assets/tray-on.png");
pub const APP: &[u8] = include_bytes!("../../assets/app-256.png");

const SYMBOL_SIZE: f32 = if theme::MAC { 23.0 } else { 16.0 };
const WHOLE: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2 { x: 1.0, y: 1.0 },
};

pub fn decode(png: &[u8]) -> Option<Pixels> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut rgba).ok()?;
    if frame.color_type != png::ColorType::Rgba {
        return None;
    }
    rgba.truncate(frame.buffer_size());
    Some(Pixels {
        w: frame.width,
        h: frame.height,
        rgba,
    })
}

pub fn logo(ui: &Ui, rect: Rect, os: Os, tint: Color32) {
    image(ui, os.label(), logos::png(os), rect, tint);
}

fn image(ui: &Ui, name: &str, png: &[u8], rect: Rect, tint: Color32) {
    if let Some(t) = cached(ui.ctx(), name, || decode(png)) {
        ui.painter().image(t.id(), rect, WHOLE, tint);
    }
}

fn cached(
    ctx: &Context,
    name: &str,
    load: impl FnOnce() -> Option<Pixels>,
) -> Option<TextureHandle> {
    let id = egui::Id::unique(("image", name));
    if let Some(known) = ctx.data(|d| d.get_temp::<Option<TextureHandle>>(id)) {
        return known;
    }
    let texture = load().map(|p| {
        let size = [p.w as usize, p.h as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, &p.rgba);
        let smooth =
            egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
        ctx.load_texture(name, image, smooth)
    });
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

pub fn square(center: Pos2, side: f32) -> Rect {
    Rect::from_center_size(center, Vec2::splat(side))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Close,
    #[cfg(target_os = "linux")]
    Folder,
    #[cfg(target_os = "linux")]
    Sound,
    #[cfg(target_os = "linux")]
    Muted,
    #[cfg(target_os = "linux")]
    Options,
    #[cfg(target_os = "linux")]
    Expand,
    #[cfg(target_os = "linux")]
    Shrink,
    #[cfg(target_os = "linux")]
    Plus,
    #[cfg(target_os = "linux")]
    Check,
    #[cfg(target_os = "linux")]
    Rename,
}

impl Icon {
    #[cfg(target_os = "macos")]
    fn system_name(self) -> &'static str {
        match self {
            Icon::Close => "xmark",
        }
    }

    #[cfg(target_os = "linux")]
    fn system_name(self) -> &'static str {
        match self {
            Icon::Close => "window-close-symbolic",
            Icon::Folder => "folder-symbolic",
            Icon::Sound => "audio-volume-high-symbolic",
            Icon::Muted => "audio-volume-muted-symbolic",
            Icon::Options => "open-menu-symbolic",
            Icon::Expand => "view-fullscreen-symbolic",
            Icon::Shrink => "view-restore-symbolic",
            Icon::Plus => "list-add-symbolic",
            Icon::Check => "object-select-symbolic",
            Icon::Rename => "document-edit-symbolic",
        }
    }

    fn strokes(self) -> &'static [&'static [(f32, f32)]] {
        match self {
            Icon::Close => &[&[(-4.5, -4.5), (4.5, 4.5)], &[(4.5, -4.5), (-4.5, 4.5)]],
            #[cfg(target_os = "linux")]
            _ => self.strokes_on_linux(),
        }
    }

    #[cfg(target_os = "linux")]
    fn strokes_on_linux(self) -> &'static [&'static [(f32, f32)]] {
        const SPEAKER: &[(f32, f32)] = &[
            (-7.0, -2.5),
            (-4.0, -2.5),
            (0.0, -6.0),
            (0.0, 6.0),
            (-4.0, 2.5),
            (-7.0, 2.5),
            (-7.0, -2.5),
        ];
        match self {
            Icon::Plus => &[&[(-5.0, 0.0), (5.0, 0.0)], &[(0.0, -5.0), (0.0, 5.0)]],
            Icon::Check => &[&[(-5.0, 0.0), (-1.5, 3.5), (5.0, -4.0)]],
            Icon::Sound => &[SPEAKER, &[(3.0, -3.0), (4.3, 0.0), (3.0, 3.0)]],
            Icon::Muted => &[SPEAKER, &[(3.0, -2.5), (8.0, 2.5)]],
            Icon::Expand => &[
                &[(2.0, 6.5), (6.5, 6.5), (6.5, 2.0)],
                &[(-2.0, 6.5), (-6.5, 6.5), (-6.5, 2.0)],
                &[(2.0, -6.5), (6.5, -6.5), (6.5, -2.0)],
                &[(-2.0, -6.5), (-6.5, -6.5), (-6.5, -2.0)],
            ],
            Icon::Shrink => &[
                &[(6.5, 2.0), (2.0, 2.0), (2.0, 6.5)],
                &[(-6.5, 2.0), (-2.0, 2.0), (-2.0, 6.5)],
                &[(6.5, -2.0), (2.0, -2.0), (2.0, -6.5)],
                &[(-6.5, -2.0), (-2.0, -2.0), (-2.0, -6.5)],
            ],
            Icon::Options => &[
                &[(-7.0, -4.5), (7.0, -4.5)],
                &[(-7.0, 0.0), (7.0, 0.0)],
                &[(-7.0, 4.5), (7.0, 4.5)],
            ],
            _ => &[&[
                (-7.0, -5.0),
                (-2.0, -5.0),
                (0.0, -3.0),
                (7.0, -3.0),
                (7.0, 5.5),
                (-7.0, 5.5),
                (-7.0, -5.0),
            ]],
        }
    }
}

pub fn draw(painter: &Painter, center: Pos2, icon: Icon, color: Color32) {
    let name = icon.system_name();
    if let Some(t) = cached(painter.ctx(), name, || platform::symbol(name)) {
        painter.image(t.id(), square(center, SYMBOL_SIZE), WHOLE, color);
        return;
    }
    for points in icon.strokes() {
        let points = points.iter().map(|(x, y)| center + vec2(*x, *y));
        painter.line(points.collect(), Stroke::new(1.5, color));
    }
}

#[cfg(target_os = "linux")]
pub fn mark(ui: &Ui, rect: Rect, tint: Color32) {
    const MARK: &[u8] = include_bytes!("../../assets/mark.png");
    image(ui, "mark", MARK, rect, tint);
}

#[cfg(target_os = "linux")]
pub fn connected(painter: &Painter, icon: Rect, color: Color32) {
    painter.circle_filled(icon.right_bottom() + vec2(0.5, 0.5), 4.5, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_embedded_image_opens() {
        for png in [TRAY_IDLE, TRAY_ON, APP] {
            let p = decode(png).unwrap();
            assert_eq!(p.rgba.len(), (p.w * p.h * 4) as usize);
        }
        for os in [Os::Mac, Os::Windows, Os::HomeAssistant, Os::Pop] {
            assert!(decode(logos::png(os)).is_some(), "{os:?}");
        }
    }
}
