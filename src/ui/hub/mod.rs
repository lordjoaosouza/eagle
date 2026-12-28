mod computers;
mod link;
mod this_computer;
mod updates;
mod widgets;

use super::fit;
use super::icons::{self, square};
use super::shell::{self, Gpu, Options, View, Waker};
use super::theme::{Font, Palette, font, job};
use super::widgets::{line, paragraph};
use crate::agent::{Cmd, Snapshot};
use crate::i18n::Msg;
use crate::t;
use computers::Renaming;
use egui::text::TextWrapping;
use egui::{CentralPanel, Frame, Margin, ScrollArea, Sense, Ui, pos2, vec2};
use link::AgentLink;
use winit::window::Window;

const NAME: Font = font(24.0, 700.0);
const STATUS: Font = font(13.0, 400.0);
const OPENING: Font = font(15.0, 600.0);
const MARK_SIDE: f32 = 52.0;
const AFTER_MARK: f32 = 66.0;
const EYE_IN_THE_MARK: f32 = 19.5 / 24.0;
const EYE_RADIUS: f32 = 5.6;
const HEIGHT_WHILE_OPENING: f64 = 420.0;

struct Hub {
    agent: AgentLink,
    is_choosing_access: bool,
    renaming: Option<Renaming>,
    content_height: Option<f32>,
}

pub fn run() -> Result<(), Msg> {
    let options = Options {
        title: "Eagle".into(),
        size: (fit::WIDTH, HEIGHT_WHILE_OPENING),
        smallest: (fit::WIDTH, HEIGHT_WHILE_OPENING),
    };
    shell::run(options, |waker: Waker, _: &Gpu| Hub {
        agent: AgentLink::open(waker),
        is_choosing_access: false,
        renaming: None,
        content_height: None,
    })
}

impl View for Hub {
    fn ui(&mut self, ui: &mut Ui, _: &Window) {
        let margin = Margin {
            left: 20,
            right: 12,
            top: 14,
            bottom: 0,
        };
        let (snapshot, failed) = self.agent.latest();
        CentralPanel::default()
            .frame(Frame::NONE.inner_margin(margin))
            .show(ui, |ui| match snapshot {
                Some(s) => self.show(ui, &s, failed),
                None => show_opening(ui),
            });
    }

    fn content_height(&self) -> Option<f32> {
        self.content_height
    }
}

impl Hub {
    fn show(&mut self, ui: &mut Ui, s: &Snapshot, failed: Option<Msg>) {
        let page = ScrollArea::vertical().auto_shrink([false, false]);
        let shown = page.show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 8.0);
            show_header(ui, s);
            if let Some(why) = failed {
                ui.add_space(12.0);
                paragraph(ui, &why.to_string(), Palette::of(ui).text);
            }
            ui.add_space(22.0);
            let mut commands = computers::show(ui, s, &mut self.renaming);
            ui.add_space(26.0);
            commands.extend(this_computer::show(ui, s, &mut self.is_choosing_access));
            ui.add_space(26.0);
            commands.extend(updates::show(ui, s));
            ui.add_space(18.0);
            commands
        });
        self.content_height = Some(shown.inner_rect.top() + shown.content_size.y);
        for cmd in shown.inner {
            self.agent.send(cmd);
        }
    }
}

type Commands = Vec<Cmd>;

fn show_opening(ui: &mut Ui) {
    let p = Palette::of(ui);
    ui.add_space(40.0);
    line(ui, t!("Abrindo o Eagle", "Opening Eagle"), OPENING, p.text);
    paragraph(
        ui,
        t!(
            "Se isto não mudar em alguns segundos, feche a janela e abra o aplicativo de novo.",
            "If this does not change in a few seconds, close the window and open the app again."
        ),
        p.dim,
    );
}

fn show_header(ui: &mut Ui, s: &Snapshot) {
    let p = Palette::of(ui);
    let size = vec2(ui.available_width(), MARK_SIDE);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let mark = square(r.left_center() + vec2(MARK_SIDE / 2.0, 0.0), MARK_SIDE);
    icons::mark(ui, mark, p.text);
    if s.is_in_use() {
        let eye = mark.min + egui::Vec2::splat(MARK_SIDE * EYE_IN_THE_MARK);
        ui.painter().circle_filled(eye, EYE_RADIUS, p.connected);
    }
    let name = ui.painter().layout_job(job("Eagle", NAME, p.text));
    let left = r.left() + AFTER_MARK;
    ui.painter().galley(pos2(left, r.top() + 1.0), name, p.text);
    let color = if s.is_in_use() {
        p.connected_text
    } else {
        p.dim
    };
    let mut status = job(&s.summary(), STATUS, color);
    status.wrap = TextWrapping::truncate_at_width(r.width() - 70.0);
    let status = ui.painter().layout_job(status);
    ui.painter()
        .galley(pos2(left, r.top() + 31.0), status, color);
}
