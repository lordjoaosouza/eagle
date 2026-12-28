use super::Commands;
use super::widgets::{group, heading, separator, show_row, switch};
use crate::agent::{Cmd, Snapshot};
use crate::t;
use crate::ui::widgets::button;
use egui::Ui;

pub fn show(ui: &mut Ui, s: &Snapshot) -> Commands {
    heading(ui, t!("Atualizações", "Updates"));
    let mut commands = vec![];
    group(ui, |ui| {
        let name = format!("Eagle {}", s.version);
        let step = show_row(ui, &name, &s.update_text(), |ui| {
            let (label, cmd) = s.update_step()?;
            button(ui, label, cmd == Cmd::Update)
                .clicked()
                .then_some(cmd)
        });
        commands.extend(step);
        if s.can_update() {
            separator(ui, 0.0);
            let name = t!(
                "Avisar quando sair uma versão nova",
                "Tell me about new versions"
            );
            let detail = t!(
                "Pergunta ao GitHub uma vez por dia",
                "Asks GitHub once a day"
            );
            let changed = show_row(ui, name, detail, |ui| switch(ui, s.look_for_updates, name));
            commands.extend(changed.map(Cmd::LookForUpdates));
        }
    });
    commands
}
