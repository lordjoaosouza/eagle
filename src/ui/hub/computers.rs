use super::Commands;
use super::widgets::{TextRow, beside, group, heading, separator, show_texts};
use crate::agent::{Cmd, Link, Peer, Snapshot};
use crate::t;
use crate::ui::icons::{self, Icon, square};
use crate::ui::theme::Palette;
use crate::ui::widgets::{button, paragraph, tool};
use egui::{Align2, Key, Rect, Sense, TextEdit, Ui, pos2, vec2};

const ROW_HEIGHT: f32 = 60.0;
const LOGO_SIDE: f32 = 28.0;
const FIELD_HEIGHT: f32 = 28.0;
const NARROWEST_FIELD: f32 = 80.0;
pub const AFTER_LOGO: f32 = 44.0;

pub struct Renaming {
    id: String,
    name: String,
    must_focus: bool,
}

enum Edit {
    Save,
    Cancel,
}

pub fn show(ui: &mut Ui, s: &Snapshot, renaming: &mut Option<Renaming>) -> Commands {
    heading(ui, t!("Seus computadores", "Your computers"));
    let mut commands = vec![];
    group(ui, |ui| {
        let mut computers = s.with_eagle().peekable();
        if computers.peek().is_none() {
            show_none(ui);
        }
        for (n, p) in computers.enumerate() {
            if n > 0 {
                separator(ui, AFTER_LOGO);
            }
            if renaming.as_ref().is_some_and(|r| r.id == p.id) {
                commands.extend(show_renaming(ui, p, renaming));
            } else {
                commands.extend(show_computer(ui, p, renaming));
            }
        }
    });
    commands
}

fn show_none(ui: &mut Ui) {
    ui.add_space(10.0);
    paragraph(
        ui,
        t!(
            "Nenhum outro computador com o Eagle ainda. Instale e abra o Eagle em outra máquina da sua tailnet e ela aparece aqui sozinha.",
            "No other computer with Eagle yet. Install and open Eagle on another machine in your tailnet and it shows up here by itself."
        ),
        Palette::of(ui).dim,
    );
    ui.add_space(10.0);
}

fn show_logo(ui: &Ui, row: Rect, peer: &Peer) {
    let p = Palette::of(ui);
    let logo = square(row.left_center() + vec2(LOGO_SIDE / 2.0, 0.0), LOGO_SIDE);
    let tint = if peer.link == Link::Ready {
        p.text
    } else {
        p.dim.gamma_multiply(0.7)
    };
    icons::logo(ui, logo, peer.os, tint);
    if peer.is_connected() {
        icons::connected(ui.painter(), logo, p.connected);
    }
}

fn show_computer(ui: &mut Ui, peer: &Peer, renaming: &mut Option<Renaming>) -> Option<Cmd> {
    let p = Palette::of(ui);
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let (row, r) = ui.allocate_exact_size(size, Sense::click());
    show_logo(ui, row, peer);
    let (cmd, controls) = beside(ui, row, |ui| {
        let mut cmd = None;
        if peer.link == Link::Ready {
            cmd = show_open(ui, peer, r.double_clicked());
        } else if peer.wants_wake() {
            let wake = button(ui, t!("Acordar", "Wake"), false).on_hover_text(t!(
                "Funciona quando os dois estão na mesma rede local",
                "Works when both are on the same local network"
            ));
            cmd = wake.clicked().then(|| Cmd::Wake(peer.id.clone()));
        }
        ui.add_space(2.0);
        if tool(ui, Icon::Rename, false, t!("Renomear", "Rename")).clicked() {
            *renaming = Some(Renaming {
                id: peer.id.clone(),
                name: peer.name.clone(),
                must_focus: true,
            });
        }
        cmd
    });
    let texts = TextRow {
        title: &peer.name,
        detail: &peer.status_text(),
        title_color: if peer.link == Link::Ready {
            p.text
        } else {
            p.dim
        },
        detail_color: if peer.is_connected() {
            p.connected_text
        } else {
            p.dim
        },
    };
    show_texts(ui, row, AFTER_LOGO, controls, &texts);
    cmd
}

fn show_open(ui: &mut Ui, peer: &Peer, is_double_clicked: bool) -> Option<Cmd> {
    let label = if peer.viewing {
        t!("Abrir outra", "Open another")
    } else {
        t!("Conectar", "Connect")
    };
    let connects = button(ui, label, !peer.viewing).clicked() || is_double_clicked;
    ui.add_space(2.0);
    let files = t!("Abrir os arquivos", "Open its files");
    let opens_files = tool(ui, Icon::Folder, false, files).clicked();
    if connects {
        Some(Cmd::Connect(peer.id.clone()))
    } else {
        opens_files.then(|| Cmd::Files(peer.id.clone()))
    }
}

fn show_renaming(ui: &mut Ui, peer: &Peer, renaming: &mut Option<Renaming>) -> Option<Cmd> {
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    show_logo(ui, row, peer);
    let (pressed, controls) = beside(ui, row, |ui| {
        let saves = button(ui, t!("Salvar", "Save"), true).clicked();
        ui.add_space(4.0);
        let cancels = button(ui, t!("Cancelar", "Cancel"), false).clicked();
        if saves {
            Some(Edit::Save)
        } else {
            cancels.then_some(Edit::Cancel)
        }
    });
    let edited = show_name_field(ui, row, controls, renaming.as_mut()?);
    match pressed.or(edited)? {
        Edit::Save => renaming.take().map(|r| Cmd::Rename(r.id, r.name)),
        Edit::Cancel => {
            *renaming = None;
            None
        }
    }
}

fn show_name_field(ui: &mut Ui, row: Rect, controls: Rect, r: &mut Renaming) -> Option<Edit> {
    let left = row.left() + AFTER_LOGO;
    let width = (controls.left() - left - 10.0).max(NARROWEST_FIELD);
    let place = Rect::from_min_size(
        pos2(left, row.center().y - FIELD_HEIGHT / 2.0),
        vec2(width, FIELD_HEIGHT),
    );
    let hint = t!("Nome do Tailscale", "Name from Tailscale");
    let edit = TextEdit::singleline(&mut r.name)
        .hint_text(hint)
        .min_size(place.size())
        .align(Align2::LEFT_CENTER);
    let field = ui.put(place, edit);
    if std::mem::take(&mut r.must_focus) {
        field.request_focus();
    }
    if !field.lost_focus() {
        return None;
    }
    if ui.input(|i| i.key_pressed(Key::Enter)) {
        Some(Edit::Save)
    } else {
        let escapes = ui.input(|i| i.key_pressed(Key::Escape));
        escapes.then_some(Edit::Cancel)
    }
}
