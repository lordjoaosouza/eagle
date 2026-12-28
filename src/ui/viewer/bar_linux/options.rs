use super::super::controls::{
    Choice, Face, Press, modifiers_choice, options_label, quality_choices,
};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{Font, Palette, font, job};
use crate::ui::widgets::{NOTE_RADIUS, floating, focus_ring, tool};
use egui::{Align2, CornerRadius, Id, Key, Margin, Order, Role, Sense, Ui, WidgetInfo, vec2};

const WIDTH: f32 = 270.0;
const CHOICE_HEIGHT: f32 = 42.0;
const CHOICE_RADIUS: u8 = 7;
const NAME: Font = font(13.0, 500.0);
const DETAIL: Font = font(11.5, 400.0);

pub fn show(ui: &mut Ui, face: &Face, is_open: &mut bool) -> Option<Press> {
    let opener = tool(ui, Icon::Options, *is_open, options_label());
    if opener.clicked() {
        *is_open = !*is_open;
    }
    if !*is_open {
        return None;
    }
    let mut pressed = None;
    let menu = egui::Area::new(Id::unique("options"))
        .order(Order::Foreground)
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(opener.rect.center_bottom() + vec2(0.0, 14.0))
        .constrain(true)
        .show(ui.ctx(), |ui| {
            floating(ui, "options", NOTE_RADIUS, Margin::same(8), |ui| {
                ui.set_width(WIDTH);
                for choice in quality_choices(face.quality) {
                    pressed = pressed.take().or(show_choice(ui, choice));
                }
                if let Some(is_on) = face.smart_modifiers {
                    ui.separator();
                    pressed = pressed.take().or(show_choice(ui, modifiers_choice(is_on)));
                }
            });
        });
    let closes = ui.input(|i| {
        let pressed_at = i.pointer.interact_pos().filter(|_| i.pointer.any_pressed());
        let is_outside =
            pressed_at.is_some_and(|p| !menu.response.rect.contains(p) && !opener.rect.contains(p));
        is_outside || i.key_pressed(Key::Escape)
    });
    if closes {
        *is_open = false;
    }
    pressed
}

fn show_choice(ui: &mut Ui, choice: Choice) -> Option<Press> {
    let p = Palette::of(ui);
    let size = vec2(ui.available_width(), CHOICE_HEIGHT);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, choice.is_on, choice.name));
    if r.hovered() {
        let radius = CornerRadius::same(CHOICE_RADIUS);
        ui.painter().rect_filled(rect, radius, p.hover);
    }
    if choice.is_on {
        let at = rect.left_center() + vec2(16.0, 0.0);
        icons::draw(ui.painter(), at, Icon::Check, p.accent);
    }
    for (text, font, color, y) in [
        (choice.name, NAME, p.text, 5.0),
        (choice.detail, DETAIL, p.dim, 22.0),
    ] {
        let galley = ui.painter().layout_job(job(text, font, color));
        ui.painter().galley(rect.min + vec2(32.0, y), galley, color);
    }
    focus_ring(ui, &r, CHOICE_RADIUS);
    r.clicked().then_some(choice.press)
}
