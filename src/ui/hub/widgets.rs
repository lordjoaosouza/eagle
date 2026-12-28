use crate::ui::theme::{Font, Palette, font, job};
use crate::ui::widgets::{focus_ring, line};
use egui::text::TextWrapping;
use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, Role, Sense, Stroke, Ui,
    UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

const CARD_RADIUS: u8 = 12;
const CARD_SIDE: i8 = 14;
const HEADING: Font = font(14.0, 700.0);
const TITLE: Font = font(14.0, 400.0);
const DETAIL: Font = font(12.0, 400.0);
const ROW_HEIGHT: f32 = 56.0;
const BEFORE_CONTROLS: f32 = 10.0;
const SWITCH: Vec2 = Vec2::new(46.0, 26.0);
const KNOB_MARGIN: f32 = 3.0;

pub fn heading(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        line(ui, text, HEADING, Palette::of(ui).text);
    });
    ui.add_space(6.0);
}

pub fn group(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let p = Palette::of(ui);
    let border = if ui.visuals().dark_mode {
        Stroke::NONE
    } else {
        Stroke::new(1.0, p.line)
    };
    Frame::NONE
        .fill(p.card)
        .stroke(border)
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::symmetric(CARD_SIDE, 2))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

pub fn separator(ui: &mut Ui, inset: f32) {
    let y = ui.cursor().top();
    let across = ui.max_rect().x_range();
    let to_the_edge = across.min + inset..=across.max + f32::from(CARD_SIDE);
    let stroke = Stroke::new(1.0, Palette::of(ui).line);
    ui.painter().hline(to_the_edge, y, stroke);
}

pub fn beside<R>(ui: &mut Ui, row: Rect, add: impl FnOnce(&mut Ui) -> R) -> (R, Rect) {
    let from_the_right = Layout::right_to_left(Align::Center);
    let mut side = ui.new_child(UiBuilder::new().max_rect(row).layout(from_the_right));
    let result = add(&mut side);
    (result, side.min_rect())
}

pub struct TextRow<'a> {
    pub title: &'a str,
    pub detail: &'a str,
    pub title_color: Color32,
    pub detail_color: Color32,
}

pub fn show_texts(ui: &Ui, row: Rect, inset: f32, controls: Rect, texts: &TextRow) {
    let at = row.left_center() + vec2(inset, 0.0);
    let width = controls.left() - at.x - BEFORE_CONTROLS;
    for (above, text, font, color) in [
        (9.0, texts.title, TITLE, texts.title_color),
        (-10.0, texts.detail, DETAIL, texts.detail_color),
    ] {
        text_at(ui, at - vec2(0.0, above), text, font, color, width);
    }
}

pub fn text_at(ui: &Ui, at: Pos2, text: &str, font: Font, color: Color32, width: f32) {
    let mut job = job(text, font, color);
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    let galley = ui.painter().layout_job(job);
    let top_left = at - vec2(0.0, galley.size().y / 2.0);
    ui.painter().galley(top_left, galley, color);
}

pub fn show_row<R>(
    ui: &mut Ui,
    title: &str,
    detail: &str,
    control: impl FnOnce(&mut Ui) -> R,
) -> R {
    let p = Palette::of(ui);
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    let (result, controls) = beside(ui, row, control);
    let texts = TextRow {
        title,
        detail,
        title_color: p.text,
        detail_color: p.dim,
    };
    show_texts(ui, row, 0.0, controls, &texts);
    result
}

pub fn switch(ui: &mut Ui, is_on: bool, label: &str) -> Option<bool> {
    let p = Palette::of(ui);
    let (rect, mut r) = ui.allocate_exact_size(SWITCH, Sense::click());
    let shown = is_on ^ r.clicked();
    if r.clicked() {
        r.mark_changed();
    }
    r.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), shown, label));
    let progress = ui.ctx().animate_bool_responsive(r.id, shown);
    let radius = (SWITCH.y / 2.0) as u8;
    let round = CornerRadius::same(radius);
    ui.painter().rect_filled(rect, round, p.control);
    ui.painter()
        .rect_filled(rect, round, p.accent.gamma_multiply(progress));
    let knob = SWITCH.y / 2.0 - KNOB_MARGIN;
    let from_edge = KNOB_MARGIN + knob;
    let x = egui::lerp(rect.left() + from_edge..=rect.right() - from_edge, progress);
    ui.painter()
        .circle_filled(pos2(x, rect.center().y), knob, Color32::WHITE);
    focus_ring(ui, &r, radius);
    r.changed().then_some(shown)
}
