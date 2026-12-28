mod displays;
mod options;

use super::controls::{Face, Press};
use crate::client::Stats;
use crate::i18n::decimal;
use crate::proto::Codec;
use crate::ui::icons::{self, Icon};
use crate::ui::shell::Waker;
use crate::ui::theme::{Font, Palette, black, font, job, white};
use crate::ui::widgets::{floating, tool};
use crate::{t, tf};
use egui::{
    Align2, Context, CornerRadius, Id, Label, Margin, Order, Rect, Sense, Stroke, Ui, pos2, vec2,
};
use std::time::{Duration, Instant};
use winit::window::{Fullscreen, Window};

const STAYS_AFTER_OPENING: Duration = Duration::from_secs(4);
const STAYS_AFTER_REVEAL: Duration = Duration::from_millis(1500);
const STAYS_AFTER_USE: Duration = Duration::from_millis(700);
const ONE_FRAME: Duration = Duration::from_millis(16);
const SLIDE_SECONDS: f32 = 0.16;
const HIDDEN_Y: f32 = -56.0;
const SHOWN_Y: f32 = 8.0;
const HEIGHT: f32 = 36.0;
const RADIUS: u8 = 14;
const REVEAL_WITHIN: (f64, f64) = (130.0, 8.0);
const SLOWEST_SHOWN_MS: u32 = 9999;
const NAME: Font = font(13.0, 600.0);
const DELAY: Font = font(12.0, 400.0);

pub struct Bar {
    visible_until: Instant,
    area: Rect,
    options_open: bool,
}

impl Bar {
    pub fn new(_: Waker) -> Self {
        Bar {
            visible_until: Instant::now() + STAYS_AFTER_OPENING,
            area: Rect::NOTHING,
            options_open: false,
        }
    }

    pub fn reveal_if_near(&mut self, (x, y): (f64, f64), window: &Window) {
        let scale = window.scale_factor();
        let from_center = (x - f64::from(window.inner_size().width) / 2.0).abs();
        let (reach_x, reach_y) = REVEAL_WITHIN;
        if y < reach_y * scale && from_center < reach_x * scale {
            self.visible_until = Instant::now() + STAYS_AFTER_REVEAL;
        }
    }

    pub fn tuck_away(&mut self) {
        self.visible_until = Instant::now();
        self.options_open = false;
    }

    pub fn show(&mut self, ui: &mut Ui, window: &Window, face: Face) -> Vec<Press> {
        let ctx = ui.ctx().clone();
        let shown = self.slide(&ctx, face.stats.is_some());
        if face.stats.is_some() {
            draw_handle(ui, 1.0 - shown);
        }
        if shown <= 0.01 {
            self.area = Rect::NOTHING;
            return vec![];
        }
        let mut pressed = vec![];
        let y = egui::lerp(HIDDEN_Y..=SHOWN_Y, shown);
        let bar = egui::Area::new(Id::unique("toolbar"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_TOP, vec2(0.0, y))
            .show(&ctx, |ui| {
                let margin = Margin {
                    left: 12,
                    right: 8,
                    top: 6,
                    bottom: 6,
                };
                floating(ui, "toolbar", RADIUS, margin, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.set_height(HEIGHT);
                        ui.spacing_mut().item_spacing.x = 5.0;
                        self.show_items(ui, window, &face, &mut pressed);
                    });
                });
            });
        let area = bar.response.rect;
        if (self.area.width() - area.width()).abs() > 0.1 {
            ctx.request_discard("toolbar width");
        }
        self.area = area;
        pressed
    }

    fn slide(&mut self, ctx: &Context, is_live: bool) -> f32 {
        let now = Instant::now();
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let is_hovered = pointer.is_some_and(|p| self.area.expand(10.0).contains(p));
        if is_hovered || self.options_open || !is_live {
            self.visible_until = self.visible_until.max(now + STAYS_AFTER_USE);
        }
        let left = self.visible_until.saturating_duration_since(now);
        if !left.is_zero() {
            ctx.request_repaint_after(left + ONE_FRAME);
        }
        ctx.animate_bool_with_time(Id::unique("bar"), !left.is_zero(), SLIDE_SECONDS)
    }

    fn show_items(&mut self, ui: &mut Ui, window: &Window, face: &Face, pressed: &mut Vec<Press>) {
        let p = Palette::of(ui);
        let (logo, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        icons::logo(ui, logo, face.os, p.text);
        ui.add(Label::new(job(&face.name, NAME, p.text)).selectable(false));
        show_delay(ui, face.stats);
        if face.displays.len() > 1 || face.can_virtual {
            divider(ui);
            pressed.extend(displays::show(ui, face));
        }
        divider(ui);
        if tool(ui, Icon::Folder, false, t!("Arquivos", "Files")).clicked() {
            pressed.push(Press::Files);
        }
        let sound = if face.audio { Icon::Sound } else { Icon::Muted };
        if tool(ui, sound, false, face.sound_label()).clicked() {
            pressed.push(Press::Sound);
        }
        pressed.extend(options::show(ui, face, &mut self.options_open));
        show_full_screen_button(ui, window);
        if tool(ui, Icon::Close, false, t!("Desconectar", "Disconnect")).clicked() {
            pressed.push(Press::Leave);
        }
    }
}

fn draw_handle(ui: &Ui, strength: f32) {
    if strength <= 0.01 {
        return;
    }
    let center = pos2(ui.max_rect().center().x, 5.0);
    let handle = Rect::from_center_size(center, vec2(56.0, 4.0));
    let draw = |rect, radius, color| {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius), color)
    };
    draw(handle.expand(1.0), 3, black(0.43 * strength));
    draw(handle, 2, white(0.67 * strength));
}

fn show_delay(ui: &mut Ui, stats: Option<Stats>) {
    let (slot, r) = ui.allocate_exact_size(vec2(44.0, 18.0), Sense::hover());
    let Some(s) = stats else { return };
    let dim = Palette::of(ui).dim;
    let text = format!("{} ms", s.rtt_ms.min(SLOWEST_SHOWN_MS));
    let galley = ui.painter().layout_job(job(&text, DELAY, dim));
    let at = pos2(slot.left(), slot.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, dim);
    let codec = match s.codec {
        Some(Codec::Hevc) => "HEVC",
        Some(Codec::H264) => "H.264",
        None => "",
    };
    r.on_hover_text(tf!(
        "{}x{} {codec}\n{} quadros por segundo\n{} Mbps\nDecodificação: {} ms",
        "{}x{} {codec}\n{} frames per second\n{} Mbps\nDecoding: {} ms",
        s.w,
        s.h,
        s.fps,
        decimal(s.mbps.into()),
        decimal(s.decode_ms.into())
    ));
}

fn show_full_screen_button(ui: &mut Ui, window: &Window) {
    let is_full = window.fullscreen().is_some();
    let (icon, label) = if is_full {
        (Icon::Shrink, t!("Sair da tela cheia", "Exit full screen"))
    } else {
        (Icon::Expand, t!("Tela cheia", "Full screen"))
    };
    if tool(ui, icon, false, label).clicked() {
        window.set_fullscreen((!is_full).then_some(Fullscreen::Borderless(None)));
    }
}

fn divider(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 20.0), Sense::hover());
    let stroke = Stroke::new(1.0, Palette::of(ui).line);
    ui.painter().vline(r.center().x, r.y_range(), stroke);
}
