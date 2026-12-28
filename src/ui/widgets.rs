use super::icons::{self, Icon};
use super::theme::{Font, MAC, Palette, black, font, job, white};
use egui::{
    Color32, CornerRadius, InnerResponse, Margin, Rect, Response, Role, Sense, Stroke, StrokeKind,
    Ui, Vec2, WidgetInfo, vec2,
};

const BUTTON_HEIGHT: f32 = if MAC { 28.0 } else { 34.0 };
const BUTTON_RADIUS: u8 = if MAC { 14 } else { 9 };
const BUTTON_PADDING: f32 = if MAC { 28.0 } else { 34.0 };
const BUTTON_FONT: Font = font(13.0, if MAC { 500.0 } else { 700.0 });
const TOOL_SIDE: f32 = if MAC { 30.0 } else { 34.0 };
const TOOL_RADIUS: u8 = if MAC { 15 } else { 9 };
const PARAGRAPH: Font = font(13.0, 400.0);
pub const NOTE_RADIUS: u8 = if MAC { 18 } else { 12 };

pub fn line(ui: &mut Ui, text: &str, font: Font, color: Color32) -> Response {
    let label = egui::Label::new(job(text, font, color));
    ui.add(label.truncate().selectable(false))
}

pub fn paragraph(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let label = egui::Label::new(job(text, PARAGRAPH, color));
    ui.add(label.wrap().selectable(false))
}

pub fn button(ui: &mut Ui, text: &str, is_main: bool) -> Response {
    let p = Palette::of(ui);
    let enabled = ui.is_enabled();
    let (fill, color) = match (enabled, is_main) {
        (false, _) => (p.control, p.dim.gamma_multiply(0.6)),
        (true, true) => (p.accent, p.on_accent),
        (true, false) => (p.control, p.text),
    };
    let galley = ui.painter().layout_job(job(text, BUTTON_FONT, color));
    let size = vec2(galley.size().x + BUTTON_PADDING, BUTTON_HEIGHT);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    let radius = CornerRadius::same(BUTTON_RADIUS);
    ui.painter().rect_filled(rect, radius, fill);
    if enabled && r.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, radius, black(0.18));
    } else if enabled && r.hovered() {
        ui.painter().rect_filled(rect, radius, white(0.08));
    }
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    focus_ring(ui, &r, BUTTON_RADIUS);
    r
}

pub fn tool(ui: &mut Ui, icon: Icon, is_on: bool, label: &str) -> Response {
    let p = Palette::of(ui);
    let enabled = ui.is_enabled();
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(TOOL_SIDE), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let radius = CornerRadius::same(TOOL_RADIUS);
    if is_on {
        ui.painter().rect_filled(rect, radius, p.control);
    }
    if enabled && r.hovered() {
        ui.painter().rect_filled(rect, radius, p.hover);
    }
    let color = if enabled {
        p.text
    } else {
        p.dim.gamma_multiply(0.5)
    };
    icons::draw(ui.painter(), rect.center(), icon, color);
    focus_ring(ui, &r, TOOL_RADIUS);
    r.on_hover_text(label)
}

pub fn focus_ring(ui: &Ui, r: &Response, radius: u8) {
    if r.has_focus() {
        ui.painter().rect_stroke(
            r.rect.expand(2.0),
            CornerRadius::same(radius + 2),
            Stroke::new(2.0, Palette::of(ui).accent.gamma_multiply(0.8)),
            StrokeKind::Outside,
        );
    }
}

#[cfg(target_os = "macos")]
pub fn floating<R>(
    ui: &mut Ui,
    id: &'static str,
    radius: u8,
    margin: Margin,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let shown = egui::Frame::NONE.inner_margin(margin).show(ui, add);
    surface(ui, id, shown.response.rect, radius);
    shown
}

#[cfg(target_os = "macos")]
pub fn surface(ui: &Ui, id: &'static str, rect: Rect, radius: u8) {
    let radius = f32::from(radius);
    super::glass::ask(ui.ctx(), id, super::glass::Pane { rect, radius });
}

#[cfg(target_os = "linux")]
pub fn floating<R>(
    ui: &mut Ui,
    _id: &'static str,
    radius: u8,
    margin: Margin,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let below = [(); 2].map(|()| ui.painter().add(egui::Shape::Noop));
    let shown = egui::Frame::NONE.inner_margin(margin).show(ui, add);
    let shapes = surface_shapes(ui, shown.response.rect, radius);
    for (place, shape) in below.into_iter().zip(shapes) {
        ui.painter().set(place, shape);
    }
    shown
}

#[cfg(target_os = "linux")]
pub fn surface(ui: &Ui, _id: &'static str, rect: Rect, radius: u8) {
    ui.painter().extend(surface_shapes(ui, rect, radius));
}

#[cfg(target_os = "linux")]
fn surface_shapes(ui: &Ui, rect: Rect, radius: u8) -> [egui::Shape; 2] {
    let p = Palette::of(ui);
    let radius = CornerRadius::same(radius);
    let shadow = egui::Shadow {
        offset: [0, 4],
        blur: 18,
        spread: 0,
        color: Palette::shadow(),
    };
    let border = Stroke::new(1.0, p.line);
    let panel = egui::epaint::RectShape::new(rect, radius, p.panel, border, StrokeKind::Inside);
    [shadow.as_shape(rect, radius).into(), panel.into()]
}
