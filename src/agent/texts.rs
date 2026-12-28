use super::model::{Cmd, Peer, Snapshot};
use crate::host::SessionView;
use crate::update::Update;
use crate::{t, tf};

impl SessionView {
    pub fn time_text(&self) -> String {
        match self.minutes {
            0 => t!("Conectado agora", "Connected just now").into(),
            n => tf!("Conectado há {n} min", "Connected for {n} min"),
        }
    }
}

impl Snapshot {
    pub fn is_in_use(&self) -> bool {
        !self.sessions.is_empty() || self.peers.iter().any(|p| p.viewing)
    }

    pub fn with_eagle(&self) -> impl Iterator<Item = &Peer> {
        self.peers.iter().filter(|p| p.known)
    }

    pub fn of_this_person(&self) -> Vec<&Peer> {
        self.peers.iter().filter(|p| p.mine).collect()
    }

    pub fn summary(&self) -> String {
        let viewing: Vec<&str> = self
            .peers
            .iter()
            .filter(|p| p.viewing)
            .map(|p| p.name.as_str())
            .collect();
        match &self.sessions[..] {
            [] if !viewing.is_empty() => {
                tf!("Você está em {}", "You are on {}", viewing.join(", "))
            }
            [] if !self.share => t!("Não compartilhado", "Not shared").into(),
            [] => t!("Ninguém conectado", "Nobody connected").into(),
            [one] => tf!("{} está aqui", "{} is here", one.name),
            many => tf!(
                "{} computadores estão aqui",
                "{} computers are here",
                many.len()
            ),
        }
    }

    pub fn sharing_text(&self) -> String {
        match &self.problem {
            _ if !self.share => t!("Ninguém consegue se conectar", "Nobody can connect").into(),
            Some(problem) => problem.to_string(),
            None => tf!(
                "Aparece como {} nos seus outros computadores",
                "Shows up as {} on your other computers",
                self.name
            ),
        }
    }

    pub fn access_text(&self) -> String {
        match self.peers.iter().filter(|p| p.mine && p.blocked).count() {
            0 => t!(
                "Todos os seus computadores, e mais ninguém",
                "All your computers, and nobody else"
            )
            .into(),
            n => tf!("Seus computadores, menos {n}", "Your computers, except {n}"),
        }
    }

    pub fn can_update(&self) -> bool {
        self.update != Update::FromSource
    }

    pub fn update_text(&self) -> String {
        match &self.update {
            Update::FromSource => t!(
                "Veio do código-fonte, não de um pacote",
                "Comes from the source, not from a package"
            )
            .into(),
            Update::NotLooked => t!("Ainda não verificada", "Not checked yet").into(),
            Update::Looking => {
                t!("Procurando uma versão nova", "Checking for a new version").into()
            }
            Update::Newest => t!("É a versão mais recente", "This is the newest version").into(),
            Update::Available(version) => {
                tf!("A versão {version} saiu", "Version {version} is out")
            }
            Update::Installing(version) => {
                tf!(
                    "Instalando a versão {version}",
                    "Installing version {version}"
                )
            }
            Update::Failed(why) => why.to_string(),
        }
    }

    pub fn update_step(&self) -> Option<(&'static str, Cmd)> {
        match &self.update {
            Update::FromSource | Update::Looking | Update::Installing(_) => None,
            Update::Available(_) => Some((t!("Atualizar", "Update"), Cmd::Update)),
            Update::NotLooked | Update::Newest | Update::Failed(_) => {
                Some((t!("Procurar", "Check"), Cmd::LookForUpdate))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::samples;
    use super::*;

    #[test]
    fn an_update_is_offered_once_found() {
        let step = |update: Update| {
            let s = Snapshot {
                update,
                ..Default::default()
            };
            assert!(!s.update_text().is_empty());
            s.update_step().map(|(_, cmd)| cmd)
        };
        let version = || "0.2.0".to_string();
        assert_eq!(step(Update::Available(version())), Some(Cmd::Update));
        assert_eq!(step(Update::Newest), Some(Cmd::LookForUpdate));
        let failed = Update::Failed(crate::msg!("não", "no"));
        assert_eq!(step(failed), Some(Cmd::LookForUpdate));
        for busy in [Update::Looking, Update::Installing(version())] {
            assert_eq!(step(busy), None);
        }
        assert_eq!(step(Update::FromSource), None);
    }

    #[test]
    fn in_use_from_either_side() {
        let both = samples::snapshot();
        assert!(both.is_in_use());
        let viewed = Snapshot {
            peers: vec![],
            ..both.clone()
        };
        let viewing = Snapshot {
            sessions: vec![],
            ..both
        };
        assert!(viewed.is_in_use() && viewing.is_in_use());
        assert!(!Snapshot::default().is_in_use());
        assert_ne!(viewed.summary(), viewing.summary());
    }
}
