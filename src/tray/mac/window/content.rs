use super::layout::{Logo, Row, heading, paragraph, separated};
use super::{MainWindow, SIDE_MARGIN};
use crate::agent::{Cmd, Link, Peer, Snapshot};
use crate::platform::Permission;
use crate::t;
use crate::ui::fit;
use crate::update::Update;
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadOnly};
use objc2_app_kit::NSView;

const BEFORE_A_HEADING: f64 = 22.0;
const HEADING_INDENT: f64 = 32.0;

#[derive(Clone)]
pub enum Act {
    Run(Cmd),
    Share,
    Autostart,
    Access(String),
    ToggleAccess,
    Update(String),
    LookForUpdates,
    Rename { id: String, name: String },
}

struct MissingPermission {
    what: Permission,
    name: &'static str,
    why: &'static str,
}

fn missing_permissions(s: &Snapshot) -> Vec<MissingPermission> {
    let mut missing = vec![];
    if s.share && !s.can_capture {
        missing.push(MissingPermission {
            what: Permission::Screen,
            name: t!(
                "Gravação de tela não liberada",
                "Screen recording is not allowed yet"
            ),
            why: t!(
                "Sem isso os outros não veem esta tela",
                "Without it the others cannot see this screen"
            ),
        });
    }
    if s.share && !s.can_control {
        missing.push(MissingPermission {
            what: Permission::Control,
            name: t!(
                "Acessibilidade não liberada",
                "Accessibility is not allowed yet"
            ),
            why: t!(
                "Sem isso os outros veem, mas não controlam",
                "Without it the others can see but not control"
            ),
        });
    }
    if !s.can_clipboard {
        missing.push(MissingPermission {
            what: Permission::Clipboard,
            name: t!("O macOS pergunta a cada cópia", "macOS asks on every copy"),
            why: t!(
                "Escolha Permitir para copiar e colar direto",
                "Choose Allow to copy and paste directly"
            ),
        });
    }
    missing
}

impl MainWindow {
    pub(super) fn fill(&self, s: &Snapshot) {
        self.add_heading(t!("Seus computadores", "Your computers"));
        let mut computers: Vec<_> = s.with_eagle().map(|p| self.computer(p)).collect();
        if computers.is_empty() {
            let text = t!(
                "Instale e abra o Eagle em outra máquina da sua tailnet e ela aparece aqui sozinha.",
                "Install and open Eagle on another machine in your tailnet and it shows up here by itself."
            );
            let width = fit::WIDTH - 2.0 * SIDE_MARGIN;
            computers.push(paragraph(text, width, self.mtm()));
        }
        self.add_group(&computers);
        self.add_heading(t!("Este computador", "This computer"));
        self.add_group(&self.this_computer(s));
        self.add_heading(t!("Atualizações", "Updates"));
        self.add_group(&self.updates(s));
    }

    fn computer(&self, p: &Peer) -> Retained<NSView> {
        let rename = Act::Rename {
            id: p.id.clone(),
            name: p.name.clone(),
        };
        let mut controls = vec![self.icon_button("pencil", t!("Renomear", "Rename"), rename)];
        if p.link == Link::Ready {
            controls.push(self.icon_button(
                "folder",
                t!("Abrir os arquivos no Finder", "Open its files in Finder"),
                Act::Run(Cmd::Files(p.id.clone())),
            ));
            let connect = Act::Run(Cmd::Connect(p.id.clone()));
            controls.push(if p.viewing {
                self.button(t!("Abrir outra", "Open another"), connect)
            } else {
                self.main_button(t!("Conectar", "Connect"), connect)
            });
        } else if p.wants_wake() {
            let wake = Act::Run(Cmd::Wake(p.id.clone()));
            controls.push(self.button(t!("Acordar", "Wake"), wake));
        }
        self.row(Row {
            logo: Some(Logo {
                os: p.os,
                is_connected: p.is_connected(),
            }),
            detail: &p.status_text(),
            is_dim: p.link != Link::Ready,
            controls,
            ..Row::new(&p.name)
        })
    }

    fn this_computer(&self, s: &Snapshot) -> Vec<Retained<NSView>> {
        let mut rows = vec![];
        for v in &s.sessions {
            let kick = Act::Run(Cmd::Kick(v.id));
            rows.push(self.row(Row {
                logo: Some(Logo {
                    os: v.os,
                    is_connected: true,
                }),
                detail: &v.time_text(),
                controls: vec![self.button(t!("Desconectar", "Disconnect"), kick)],
                ..Row::new(&v.name)
            }));
        }
        rows.push(self.row(Row {
            detail: &s.sharing_text(),
            controls: vec![self.switch(s.share, Act::Share)],
            ..Row::new(t!("Permitir conexões", "Allow connections"))
        }));
        for missing in missing_permissions(s) {
            let allow = Act::Run(Cmd::Permission(missing.what));
            rows.push(self.row(Row {
                detail: missing.why,
                controls: vec![self.main_button(t!("Liberar", "Allow"), allow)],
                ..Row::new(missing.name)
            }));
        }
        rows.push(self.row(Row {
            detail: t!(
                "Fica disponível sem você precisar abrir",
                "Stays available without you opening it"
            ),
            controls: vec![self.switch(s.autostart, Act::Autostart)],
            ..Row::new(t!("Abrir ao iniciar a sessão", "Open at login"))
        }));
        if s.share {
            rows.extend(self.access(s));
        }
        rows
    }

    fn access(&self, s: &Snapshot) -> Vec<Retained<NSView>> {
        let computers = s.of_this_person();
        if computers.is_empty() {
            return vec![];
        }
        let is_choosing = self.ivars().is_choosing_access.get();
        let label = if is_choosing {
            t!("Ocultar", "Hide")
        } else {
            t!("Escolher", "Choose")
        };
        let mut rows = vec![self.row(Row {
            detail: &s.access_text(),
            controls: vec![self.button(label, Act::ToggleAccess)],
            ..Row::new(t!("Quem pode entrar", "Who can connect"))
        })];
        if is_choosing {
            rows.extend(computers.iter().map(|p| {
                let access = Act::Access(p.id.clone());
                self.row(Row {
                    logo: Some(Logo {
                        os: p.os,
                        is_connected: false,
                    }),
                    controls: vec![self.switch(!p.blocked, access)],
                    ..Row::new(&p.name)
                })
            }));
        }
        rows
    }

    fn updates(&self, s: &Snapshot) -> Vec<Retained<NSView>> {
        let step = s.update_step().map(|(label, cmd)| match &s.update {
            Update::Available(version) => self.main_button(label, Act::Update(version.clone())),
            _ => self.button(label, Act::Run(cmd)),
        });
        let mut rows = vec![self.row(Row {
            detail: &s.update_text(),
            controls: step.into_iter().collect(),
            ..Row::new(&format!("Eagle {}", s.version))
        })];
        if s.can_update() {
            rows.push(self.row(Row {
                detail: t!(
                    "Pergunta ao GitHub uma vez por dia",
                    "Asks GitHub once a day"
                ),
                controls: vec![self.switch(s.look_for_updates, Act::LookForUpdates)],
                ..Row::new(t!(
                    "Avisar quando sair uma versão nova",
                    "Tell me about new versions"
                ))
            }));
        }
        rows
    }

    fn row(&self, row: Row) -> Retained<NSView> {
        row.build(self.mtm())
    }

    fn add_heading(&self, text: &str) {
        let content = &self.ivars().content;
        if let Some(last) = content.arrangedSubviews().lastObject() {
            content.setCustomSpacing_afterView(BEFORE_A_HEADING, &last);
        }
        let heading = heading(text, self.mtm());
        content.addArrangedSubview(&heading);
        heading
            .leadingAnchor()
            .constraintEqualToAnchor_constant(&content.leadingAnchor(), HEADING_INDENT)
            .setActive(true);
    }

    fn add_group(&self, rows: &[Retained<NSView>]) {
        let content = &self.ivars().content;
        let card = separated(rows, self.mtm());
        content.addArrangedSubview(&card);
        card.widthAnchor()
            .constraintEqualToAnchor_constant(&content.widthAnchor(), -2.0 * SIDE_MARGIN)
            .setActive(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_permissions_only_matter_while_sharing() {
        let missing = |s: Snapshot| {
            let missing = missing_permissions(&s);
            missing.into_iter().map(|m| m.what).collect::<Vec<_>>()
        };
        let sharing = Snapshot {
            share: true,
            ..Default::default()
        };
        assert_eq!(
            missing(sharing.clone()),
            [
                Permission::Screen,
                Permission::Control,
                Permission::Clipboard
            ]
        );
        assert_eq!(missing(Snapshot::default()), [Permission::Clipboard]);
        let allowed = Snapshot {
            can_capture: true,
            can_control: true,
            can_clipboard: true,
            ..sharing
        };
        assert!(missing(allowed).is_empty());
    }
}
