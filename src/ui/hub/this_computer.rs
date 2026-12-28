use super::Commands;
use super::computers::AFTER_LOGO;
use super::widgets::{
    TextRow, beside, group, heading, separator, show_row, show_texts, switch, text_at,
};
use crate::agent::{Cmd, Peer, Snapshot};
use crate::host::SessionView;
use crate::t;
use crate::ui::icons::{self, square};
use crate::ui::theme::{Font, Palette, font};
use crate::ui::widgets::button;
use egui::{Sense, Ui, vec2};

const VISITOR_HEIGHT: f32 = 56.0;
const VISITOR_LOGO: f32 = 24.0;
const ACCESS_HEIGHT: f32 = 42.0;
const ACCESS_LOGO: f32 = 18.0;
const ACCESS_NAME: Font = font(13.0, 400.0);
const LOGO_CENTER: f32 = 14.0;

pub fn show(ui: &mut Ui, s: &Snapshot, is_choosing_access: &mut bool) -> Commands {
    heading(ui, t!("Este computador", "This computer"));
    let mut commands = vec![];
    group(ui, |ui| {
        for v in &s.sessions {
            commands.extend(show_visitor(ui, v));
            separator(ui, 0.0);
        }
        let share = t!("Permitir conexões", "Allow connections");
        commands.extend(show_setting(
            ui,
            share,
            &s.sharing_text(),
            s.share,
            Cmd::Share,
        ));
        separator(ui, 0.0);
        commands.extend(show_setting(
            ui,
            t!("Abrir ao iniciar a sessão", "Open at login"),
            t!(
                "Fica disponível sem você precisar abrir",
                "Stays available without you opening it"
            ),
            s.autostart,
            Cmd::Autostart,
        ));
        if s.share {
            commands.extend(show_access(ui, s, is_choosing_access));
        }
    });
    commands
}

fn show_visitor(ui: &mut Ui, v: &SessionView) -> Option<Cmd> {
    let p = Palette::of(ui);
    let size = vec2(ui.available_width(), VISITOR_HEIGHT);
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    let logo = square(row.left_center() + vec2(LOGO_CENTER, 0.0), VISITOR_LOGO);
    icons::logo(ui, logo, v.os, p.text);
    icons::connected(ui.painter(), logo, p.connected);
    let (kicks, controls) = beside(ui, row, |ui| {
        button(ui, t!("Desconectar", "Disconnect"), false).clicked()
    });
    let texts = TextRow {
        title: &v.name,
        detail: &v.time_text(),
        title_color: p.text,
        detail_color: p.connected_text,
    };
    show_texts(ui, row, AFTER_LOGO, controls, &texts);
    kicks.then_some(Cmd::Kick(v.id))
}

fn show_setting(
    ui: &mut Ui,
    name: &str,
    detail: &str,
    is_on: bool,
    cmd: fn(bool) -> Cmd,
) -> Option<Cmd> {
    let changed = show_row(ui, name, detail, |ui| switch(ui, is_on, name));
    changed.map(cmd)
}

fn show_access(ui: &mut Ui, s: &Snapshot, is_choosing: &mut bool) -> Commands {
    let computers = s.of_this_person();
    if computers.is_empty() {
        return vec![];
    }
    separator(ui, 0.0);
    let name = t!("Quem pode entrar", "Who can connect");
    let label = if *is_choosing {
        t!("Ocultar", "Hide")
    } else {
        t!("Escolher", "Choose")
    };
    let toggles = show_row(ui, name, &s.access_text(), |ui| {
        button(ui, label, false).clicked()
    });
    *is_choosing ^= toggles;
    if !*is_choosing {
        return vec![];
    }
    let changes = computers.iter().filter_map(|c| show_permission(ui, c));
    changes.collect()
}

fn show_permission(ui: &mut Ui, c: &Peer) -> Option<Cmd> {
    let color = Palette::of(ui).text;
    separator(ui, AFTER_LOGO);
    let size = vec2(ui.available_width(), ACCESS_HEIGHT);
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    let logo = square(row.left_center() + vec2(LOGO_CENTER, 0.0), ACCESS_LOGO);
    icons::logo(ui, logo, c.os, color);
    let at = row.left_center() + vec2(AFTER_LOGO, 0.0);
    text_at(ui, at, &c.name, ACCESS_NAME, color, row.width() - 110.0);
    let (changed, _) = beside(ui, row, |ui| switch(ui, !c.blocked, &c.name));
    changed.map(|may_enter| Cmd::Block(c.id.clone(), !may_enter))
}
