use super::Viewer;
use crate::client::{End, Phase};
use crate::ui::icons::{self, square};
use crate::ui::theme::{Font, Palette, font, job};
use crate::ui::widgets::{self, button, line, paragraph};
use crate::{t, tf};
use egui::{Align, Color32, Id, LayerId, Layout, Order, Rect, Ui, UiBuilder, pos2, vec2};
use std::time::Duration;

const BREATH_FRAME: Duration = Duration::from_millis(33);
const BREATH_SPEED: f32 = 2.2;
const FAINTEST_BREATH: f32 = 0.2;
const TITLE: Font = font(22.0, 700.0);
const STATUS: Font = font(15.0, 500.0);
const CONNECTING: Font = font(18.0, 600.0);
const DROP: Font = font(20.0, 600.0);
const BANNER_FROM_BOTTOM: f32 = 44.0;
const BANNER_WIDTH: f32 = 520.0;
const BANNER_RADIUS: u8 = 14;

pub fn view_only() -> &'static str {
    t!(
        "Só visualização: libere a Acessibilidade para o Eagle nesse Mac para poder controlar.",
        "View only: allow Accessibility for Eagle on that Mac to be able to control it."
    )
}

pub fn banner(ui: &Ui, text: &str) {
    let color = Palette::of(ui).text;
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout(text.into(), font, color, BANNER_WIDTH);
    let window = ui.max_rect();
    let center = pos2(window.center().x, window.bottom() - BANNER_FROM_BOTTOM);
    let rect = Rect::from_center_size(center, galley.size() + vec2(32.0, 20.0));
    widgets::surface(ui, "banner", rect, BANNER_RADIUS);
    ui.painter()
        .galley(center - galley.size() / 2.0, galley, color);
}

pub fn drop_here(ui: &Ui, host: &str) {
    let window = ui.max_rect();
    let layer = |order, id| ui.ctx().layer_painter(LayerId::new(order, Id::unique(id)));
    layer(Order::Foreground, "drop").rect_filled(window, 0, Color32::from_black_alpha(150));
    let text = tf!(
        "Solte para salvar em Downloads de {host}",
        "Drop to save in Downloads on {host}"
    );
    let above = layer(Order::Tooltip, "drop-text");
    let galley = above.layout_job(job(&text, DROP, Color32::WHITE));
    let at = window.center() - galley.size() / 2.0;
    above.galley(at, galley, Color32::WHITE);
}

fn in_a_column(ui: &mut Ui, area: Rect, add: impl FnOnce(&mut Ui)) {
    let centered = Layout::top_down(Align::Center);
    ui.scope_builder(UiBuilder::new().max_rect(area).layout(centered), add);
}

impl Viewer {
    pub(super) fn show_waiting(&mut self, ui: &mut Ui, notice: &str) {
        match self.phase.clone() {
            Phase::Ended(end, why) => self.show_ended(ui, end, &why),
            Phase::Lost(_) => self.show_lost(ui),
            Phase::Connected if !notice.is_empty() => {
                let title = tf!(
                    "{} ainda não mostra a tela",
                    "{} is not showing its screen yet",
                    self.host.name
                );
                self.show_connecting(ui, &title, notice);
            }
            Phase::Connected | Phase::Connecting => {
                let title = tf!("Conectando a {}", "Connecting to {}", self.host.name);
                self.show_connecting(ui, &title, "");
            }
        }
    }

    fn breath(&self, ui: &Ui) -> f32 {
        ui.ctx().request_repaint_after(BREATH_FRAME);
        let wave = (self.opened_at.elapsed().as_secs_f32() * BREATH_SPEED).sin();
        (0.55 + 0.45 * wave).max(FAINTEST_BREATH)
    }

    fn show_connecting(&self, ui: &mut Ui, title: &str, detail: &str) {
        let p = Palette::of(ui);
        let center = ui.max_rect().center() - vec2(0.0, 36.0);
        let logo = square(center - vec2(0.0, 40.0), 64.0);
        let tint = p.text.gamma_multiply(self.breath(ui));
        icons::logo(ui, logo, self.host.os, tint);
        let area = Rect::from_center_size(center + vec2(0.0, 70.0), vec2(420.0, 110.0));
        in_a_column(ui, area, |ui| {
            line(ui, title, CONNECTING, p.text);
            if !detail.is_empty() {
                paragraph(ui, detail, p.dim);
            }
        });
    }

    fn show_ended(&self, ui: &mut Ui, end: End, why: &str) {
        let (status, detail) = match end {
            End::ByThem => (
                t!(
                    "Desconectado do outro lado",
                    "Disconnected from the other side"
                ),
                why,
            ),
            End::Offline => (
                t!("Fora do ar", "Offline"),
                t!(
                    "Confira se ele está ligado e conectado ao Tailscale.",
                    "Check that it is on and connected to Tailscale."
                ),
            ),
            End::Refused => (t!("Não foi possível conectar", "Could not connect"), why),
        };
        self.show_without_session(ui, 1.0, status, detail, |ui| {
            ui.add_space(14.0);
            if button(ui, t!("Tentar de novo", "Try again"), true).clicked() {
                self.connection.retry();
            }
        });
    }

    fn show_lost(&self, ui: &mut Ui) {
        let status = t!("A conexão caiu", "The connection dropped");
        let detail = t!("Tentando de novo…", "Trying again…");
        self.show_without_session(ui, self.breath(ui), status, detail, |_| {});
    }

    fn show_without_session(
        &self,
        ui: &mut Ui,
        logo_strength: f32,
        status: &str,
        detail: &str,
        more: impl FnOnce(&mut Ui),
    ) {
        let p = Palette::of(ui);
        let window = ui.max_rect();
        ui.painter().rect_filled(window, 0, p.background);
        let center = window.center() - vec2(0.0, 30.0);
        let logo = square(center - vec2(0.0, 58.0), 72.0);
        let tint = p.text.gamma_multiply(logo_strength);
        icons::logo(ui, logo, self.host.os, tint);
        let area = Rect::from_center_size(center + vec2(0.0, 74.0), vec2(440.0, 150.0));
        in_a_column(ui, area, |ui| {
            line(ui, &self.host.name, TITLE, p.text);
            ui.add_space(2.0);
            line(ui, status, STATUS, p.text);
            if !detail.is_empty() {
                ui.add_space(6.0);
                paragraph(ui, detail, p.dim);
            }
            more(ui);
        });
    }
}
