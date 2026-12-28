use super::super::controls::{Face, Press};
use crate::proto::Display;
use crate::t;
use crate::ui::icons::Icon;
use crate::ui::theme::{Font, Palette, font, job};
use crate::ui::widgets::{focus_ring, tool};
use egui::{CornerRadius, CursorIcon, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};

const HEIGHT: f32 = 30.0;
const WIDEST: f32 = 120.0;
const RADIUS: u8 = 3;
const NUMBER: Font = font(11.0, 600.0);

pub fn show(ui: &mut Ui, face: &Face) -> Option<Press> {
    let plan = Plan::of(&face.displays);
    let (area, _) = ui.allocate_exact_size(vec2(plan.width, HEIGHT), Sense::hover());
    let mut pressed = None;
    for (n, (d, place)) in face.displays.iter().zip(&plan.places).enumerate() {
        let place = place.translate(area.min.to_vec2());
        if show_display(ui, n + 1, d, place, n == face.current) {
            pressed = Some(Press::Display(d.id.clone()));
        }
    }
    if face.can_virtual {
        pressed = pressed.or(show_virtual(ui, face.has_virtual()));
    }
    pressed
}

fn show_display(ui: &mut Ui, number: usize, d: &Display, place: Rect, is_current: bool) -> bool {
    let p = Palette::of(ui);
    let id = ui.scope_id().with(("screen", &d.id));
    let r = ui
        .interact(place, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, is_current, &d.name));
    let (fill, color) = if is_current {
        (p.accent, p.on_accent)
    } else if r.hovered() {
        (p.line, p.text)
    } else {
        (p.control, p.text)
    };
    let radius = CornerRadius::same(RADIUS);
    ui.painter().rect_filled(place, radius, fill);
    let number = ui
        .painter()
        .layout_job(job(&number.to_string(), NUMBER, color));
    ui.painter()
        .galley(place.center() - number.size() / 2.0, number, color);
    focus_ring(ui, &r, RADIUS);
    let about = format!("{}\n{}x{}", d.name, d.w, d.h);
    r.on_hover_text(about).clicked() && !is_current
}

fn show_virtual(ui: &mut Ui, has_one: bool) -> Option<Press> {
    let (icon, label, press) = if has_one {
        (
            Icon::Close,
            t!("Remover a tela virtual", "Remove the virtual display"),
            Press::RemoveVirtual,
        )
    } else {
        (
            Icon::Plus,
            t!(
                "Criar uma tela virtual do tamanho desta janela",
                "Create a virtual display the size of this window"
            ),
            Press::AddVirtual,
        )
    };
    tool(ui, icon, false, label).clicked().then_some(press)
}

struct Plan {
    width: f32,
    places: Vec<Rect>,
}

impl Plan {
    fn of(displays: &[Display]) -> Self {
        let right = |d: &Display| d.x + d.w as i32;
        let bottom = |d: &Display| d.y + d.h as i32;
        let x0 = displays.iter().map(|d| d.x).min().unwrap_or(0);
        let y0 = displays.iter().map(|d| d.y).min().unwrap_or(0);
        let w = displays.iter().map(right).max().unwrap_or(1) - x0;
        let h = displays.iter().map(bottom).max().unwrap_or(1) - y0;
        let scale = (HEIGHT / h.max(1) as f32).min(WIDEST / w.max(1) as f32);
        let side_by_side = displays
            .iter()
            .all(|a| displays.iter().all(|b| a.y < bottom(b) && b.y < bottom(a)));
        let top = (HEIGHT - h as f32 * scale) / 2.0;
        let places = displays.iter().map(|d| {
            let size = vec2(d.w as f32, d.h as f32) * scale;
            let y = if side_by_side {
                (HEIGHT - size.y) / 2.0
            } else {
                top + (d.y - y0) as f32 * scale
            };
            Rect::from_min_size(pos2((d.x - x0) as f32 * scale, y), size).shrink(1.0)
        });
        Plan {
            width: w as f32 * scale,
            places: places.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(x: i32, y: i32, w: u32, h: u32) -> Display {
        Display {
            id: format!("{x},{y}"),
            name: String::new(),
            x,
            y,
            w,
            h,
            primary: false,
            virt: false,
        }
    }

    #[test]
    fn side_by_side_displays_are_centered() {
        let plan = Plan::of(&[display(0, 0, 1000, 1000), display(1000, 100, 1000, 500)]);
        let [a, b] = plan.places[..] else { panic!() };
        assert_eq!(plan.width, 2000.0 * HEIGHT / 1000.0);
        assert_eq!(a.center().y, b.center().y);
        assert!(a.right() < b.left() && b.height() < a.height());
    }

    #[test]
    fn stacked_displays_keep_their_places() {
        let plan = Plan::of(&[display(0, 1000, 1000, 1000), display(0, 0, 1000, 1000)]);
        assert!(plan.places[0].top() > plan.places[1].bottom());
        assert_eq!(Plan::of(&[]).places.len(), 0);
    }
}
