use crate::platform;
use egui::epaint::text::VariationCoords;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, Style,
    Theme, Ui, vec2,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

pub const MAC: bool = cfg!(target_os = "macos");

const SYSTEM: &str = "system";
const SYSTEM_BOLD: &str = "system-bold";
const BOLD_FAMILY: &str = "bold";
const BOLD_FROM: f32 = 600.0;
const BRIGHT_ACCENT: f32 = 175.0;
const FONTS_IF_THE_SYSTEM_NAMES_NONE: [&str; 5] = [
    "/usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf",
    "/usr/share/fonts/cantarell/Cantarell-VF.otf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
];

static HAS_BOLD_FILE: AtomicBool = AtomicBool::new(false);
static ACCENT: AtomicU32 = AtomicU32::new(0x007AFF);

#[derive(Clone, Copy)]
pub struct Palette {
    pub background: Color32,
    pub panel: Color32,
    pub control: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    #[cfg(target_os = "linux")]
    pub card: Color32,
    #[cfg(target_os = "linux")]
    pub connected: Color32,
    #[cfg(target_os = "linux")]
    pub connected_text: Color32,
}

impl Palette {
    #[cfg(target_os = "macos")]
    pub fn new(_dark: bool) -> Self {
        let accent = accent();
        Palette {
            background: rgb(0x1E1E20),
            panel: rgb(0x2A2A2D),
            control: white(0.13),
            hover: white(0.09),
            line: white(0.10),
            text: white(0.96),
            dim: white(0.60),
            accent,
            on_accent: on(accent),
        }
    }

    #[cfg(target_os = "linux")]
    pub fn new(dark: bool) -> Self {
        let accent = accent();
        if dark {
            return Palette {
                background: rgb(0x222226),
                panel: rgb(0x36363A),
                control: white(0.10),
                hover: white(0.07),
                line: white(0.10),
                text: Color32::WHITE,
                dim: white(0.60),
                accent,
                on_accent: on(accent),
                card: white(0.07),
                connected: rgb(0xFFB41F),
                connected_text: rgb(0xFFC657),
            };
        }
        Palette {
            background: rgb(0xFAFAFB),
            panel: rgb(0xFFFFFF),
            control: black(0.08),
            hover: black(0.05),
            line: black(0.10),
            text: black(0.80),
            dim: black(0.55),
            accent,
            on_accent: on(accent),
            card: rgb(0xFFFFFF),
            connected: rgb(0xF09A00),
            connected_text: rgb(0x8A5500),
        }
    }

    pub fn of(ui: &Ui) -> Self {
        Palette::new(ui.visuals().dark_mode)
    }

    #[cfg(target_os = "linux")]
    pub fn shadow() -> Color32 {
        Color32::from_black_alpha(90)
    }
}

pub fn white(opacity: f32) -> Color32 {
    Color32::from_white_alpha((opacity * 255.0) as u8)
}

pub fn black(opacity: f32) -> Color32 {
    Color32::from_black_alpha((opacity * 255.0) as u8)
}

const fn rgb(hex: u32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

fn accent() -> Color32 {
    rgb(ACCENT.load(Relaxed))
}

fn on(accent: Color32) -> Color32 {
    let [r, g, b, _] = accent.to_array().map(f32::from);
    if 0.299 * r + 0.587 * g + 0.114 * b > BRIGHT_ACCENT {
        rgb(0x1B1B1D)
    } else {
        Color32::WHITE
    }
}

pub fn install(ctx: &Context) {
    ctx.set_fonts(fonts());
    refresh(ctx);
}

pub fn refresh(ctx: &Context) {
    let [r, g, b] = platform::accent();
    ACCENT.store(u32::from_be_bytes([0, r, g, b]), Relaxed);
    for (theme, dark) in [(Theme::Dark, true), (Theme::Light, false)] {
        ctx.style_mut_of(theme, |s| apply(Palette::new(dark), s));
    }
    #[cfg(target_os = "macos")]
    ctx.set_theme(Theme::Dark);
    #[cfg(target_os = "linux")]
    if let Some(dark) = platform::prefers_dark() {
        ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
    }
}

fn apply(p: Palette, s: &mut Style) {
    s.spacing.item_spacing = vec2(8.0, 4.0);
    s.spacing.scroll = egui::style::ScrollStyle::thin();
    let v = &mut s.visuals;
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(10);
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.accent.gamma_multiply(0.6);
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.extreme_bg_color = Color32::TRANSPARENT;
    v.text_cursor.stroke = Stroke::new(1.5, p.accent);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(8);
        w.expansion = 0.0;
        w.bg_stroke = Stroke::NONE;
    }
    v.widgets.inactive.bg_fill = p.control;
    v.widgets.hovered.bg_fill = p.dim;
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let found = platform::font().or_else(|| {
        let mut files = FONTS_IF_THE_SYSTEM_NAMES_NONE.iter();
        files.find_map(|f| std::fs::read(f).ok()).map(|f| (f, None))
    });
    let Some((regular, bold)) = found else {
        return fonts;
    };
    let mut add = |name: &str, data| {
        let data = Arc::new(FontData::from_owned(data));
        fonts.font_data.insert(name.into(), data);
    };
    add(SYSTEM, regular);
    if let Some(bold) = bold {
        add(SYSTEM_BOLD, bold);
        HAS_BOLD_FILE.store(true, Relaxed);
        let mut family = fonts.families[&FontFamily::Proportional].clone();
        family.insert(0, SYSTEM_BOLD.into());
        fonts
            .families
            .insert(FontFamily::Name(BOLD_FAMILY.into()), family);
    }
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, SYSTEM.into());
    fonts
}

#[derive(Clone, Copy)]
pub struct Font {
    pub size: f32,
    pub weight: f32,
}

pub const fn font(size: f32, weight: f32) -> Font {
    Font { size, weight }
}

pub fn job(text: &str, font: Font, color: Color32) -> LayoutJob {
    let family = if font.weight >= BOLD_FROM && HAS_BOLD_FILE.load(Relaxed) {
        FontFamily::Name(BOLD_FAMILY.into())
    } else {
        FontFamily::Proportional
    };
    let format = TextFormat {
        font_id: FontId::new(font.size, family),
        color,
        coords: VariationCoords::new([(b"wght", font.weight)]),
        ..Default::default()
    };
    LayoutJob::single_section(text.into(), format)
}
