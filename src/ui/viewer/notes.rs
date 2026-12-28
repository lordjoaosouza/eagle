use super::Viewer;
use super::transfers::{Transfer, describe_paths};
use crate::i18n::file_size;
use crate::ui::icons::Icon;
use crate::ui::theme::{Font, Palette, font};
use crate::ui::widgets::{NOTE_RADIUS, button, floating, line, paragraph, tool};
use crate::{t, tf};
use egui::{Align, Align2, CornerRadius, Id, Layout, Margin, Order, Rect, Sense, Ui, vec2};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

const REFRESH_EVERY: Duration = Duration::from_millis(120);
const WIDTH: f32 = 300.0;
const LABEL_WIDTH: f32 = 250.0;
const PROGRESS_HEIGHT: f32 = 4.0;
const LABEL: Font = font(13.0, 500.0);
const AMOUNT: Font = font(12.0, 400.0);

enum Answer {
    Bring,
    Ignore,
}

impl Viewer {
    pub(super) fn show_notes(&mut self, ui: &mut Ui, offered: &[String]) {
        let offer = describe_paths(offered).filter(|_| offered != self.transfers.dismissed_offer);
        let transfers = self.transfers.current();
        if transfers.is_empty() && offer.is_none() {
            return;
        }
        ui.ctx().request_repaint_after(REFRESH_EVERY);
        let host = &self.host.name;
        let answer = egui::Area::new(Id::unique("notes"))
            .order(Order::Foreground)
            .pivot(Align2::LEFT_BOTTOM)
            .fixed_pos(ui.max_rect().left_bottom() + vec2(16.0, -16.0))
            .show(ui.ctx(), |ui| {
                let margin = Margin::symmetric(16, 13);
                floating(ui, "notes", NOTE_RADIUS, margin, |ui| {
                    ui.set_width(WIDTH);
                    for (n, transfer) in transfers.iter().enumerate() {
                        if n > 0 {
                            ui.add_space(10.0);
                        }
                        show_transfer(ui, transfer);
                    }
                    let what = offer?;
                    if !transfers.is_empty() {
                        ui.add_space(12.0);
                    }
                    show_offer(ui, &what, host)
                })
                .inner
            })
            .inner;
        if let Some(answer) = answer {
            self.transfers.dismissed_offer = offered.to_vec();
            if let Answer::Bring = answer {
                self.bring_here(offered.to_vec());
            }
        }
    }
}

fn show_offer(ui: &mut Ui, what: &str, host: &str) -> Option<Answer> {
    let text = tf!("{what} copiado em {host}", "{what} copied on {host}");
    paragraph(ui, &text, Palette::of(ui).text);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let bring = button(ui, t!("Trazer para cá", "Bring here"), true).clicked();
        let ignore = button(ui, t!("Ignorar", "Ignore"), false).clicked();
        if bring {
            Some(Answer::Bring)
        } else {
            ignore.then_some(Answer::Ignore)
        }
    })
    .inner
}

fn show_transfer(ui: &mut Ui, transfer: &Transfer) {
    let color = Palette::of(ui).text;
    match &transfer.outcome {
        Some(Ok(text)) => {
            paragraph(ui, text, color);
        }
        Some(Err(why)) => {
            let text = tf!(
                "{}: não deu certo. {why}",
                "{}: it did not work. {why}",
                transfer.label
            );
            paragraph(ui, &text, color);
        }
        None => show_progress(ui, transfer),
    }
}

fn show_progress(ui: &mut Ui, transfer: &Transfer) {
    let p = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.scope(|ui| {
            ui.set_max_width(LABEL_WIDTH);
            line(ui, &transfer.label, LABEL, p.text);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if tool(ui, Icon::Close, false, t!("Cancelar", "Cancel")).clicked() {
                transfer.progress.cancel.store(true, Relaxed);
            }
        });
    });
    let total = transfer.progress.total.load(Relaxed);
    let done = transfer.progress.done.load(Relaxed);
    let part = if total > 0 {
        done as f32 / total as f32
    } else {
        0.0
    };
    let (track, _) = ui.allocate_exact_size(vec2(WIDTH, PROGRESS_HEIGHT), Sense::hover());
    let filled = Rect::from_min_size(track.min, vec2(track.width() * part, PROGRESS_HEIGHT));
    let round = CornerRadius::same(2);
    ui.painter().rect_filled(track, round, p.line);
    ui.painter().rect_filled(filled, round, p.accent);
    if total > 0 {
        let (done, total) = (file_size(done), file_size(total));
        line(
            ui,
            &tf!("{done} de {total}", "{done} of {total}"),
            AMOUNT,
            p.dim,
        );
    }
}
