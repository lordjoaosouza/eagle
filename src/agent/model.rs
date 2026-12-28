use crate::host::SessionView;
use crate::i18n::Msg;
use crate::platform::Permission;
use crate::proto::Os;
use crate::update::Update;
use crate::{t, tf};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Link {
    Ready,
    NoApp,
    Offline,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub os: Os,
    pub link: Link,
    pub direct: bool,
    pub ms: u32,
    pub viewers: Vec<String>,
    pub viewing: bool,
    pub can_wake: bool,
    pub known: bool,
    pub blocked: bool,
    pub mine: bool,
}

impl Peer {
    pub fn is_connected(&self) -> bool {
        self.viewing || !self.viewers.is_empty()
    }

    pub fn wants_wake(&self) -> bool {
        self.link == Link::Offline && self.can_wake
    }

    pub fn status_text(&self) -> String {
        if self.viewing {
            return t!("Conectado", "Connected").into();
        }
        match self.link {
            Link::Ready if !self.viewers.is_empty() => {
                tf!("Em uso por {}", "In use by {}", self.viewers.join(", "))
            }
            Link::Ready if self.direct => {
                tf!("Disponível, {} ms", "Available, {} ms", self.ms)
            }
            Link::Ready => tf!(
                "Disponível por retransmissão, {} ms",
                "Available through a relay, {} ms",
                self.ms
            ),
            Link::NoApp if self.known => {
                t!("Ligado, com o Eagle fechado", "On, but Eagle is closed").into()
            }
            Link::NoApp => t!("Sem o Eagle", "Without Eagle").into(),
            Link::Offline => t!("Desligado", "Off").into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub name: String,
    pub os: Os,
    pub problem: Option<Msg>,
    pub can_capture: bool,
    pub can_control: bool,
    pub can_clipboard: bool,
    pub sessions: Vec<SessionView>,
    pub peers: Vec<Peer>,
    pub share: bool,
    pub autostart: bool,
    pub version: String,
    pub update: Update,
    pub look_for_updates: bool,
    pub failed: Option<Msg>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Cmd {
    State,
    Share(bool),
    Block(String, bool),
    Kick(u64),
    Autostart(bool),
    Permission(Permission),
    Wake(String),
    Connect(String),
    Files(String),
    Rename(String, String),
    Window,
    Viewing(String),
    Quit,
    Menu(bool),
    Watch,
    LookForUpdate,
    LookForUpdates(bool),
    Update,
}

impl Cmd {
    pub fn only_reads(&self) -> bool {
        matches!(self, Cmd::State | Cmd::Menu(_) | Cmd::Watch)
    }

    pub fn may_open_a_disk(&self) -> bool {
        matches!(self, Cmd::Files(_) | Cmd::Rename(..))
    }
}

#[cfg(test)]
pub mod samples {
    use super::*;
    use crate::msg;

    pub fn peer() -> Peer {
        Peer {
            id: "n1".into(),
            name: "PC".into(),
            os: Os::Ubuntu,
            link: Link::Ready,
            direct: true,
            ms: 3,
            viewers: vec!["v".into()],
            viewing: true,
            can_wake: true,
            known: true,
            blocked: false,
            mine: true,
        }
    }

    pub fn snapshot() -> Snapshot {
        Snapshot {
            name: "n".into(),
            os: Os::Mac,
            problem: Some(msg!("é", "e")),
            can_capture: true,
            can_control: true,
            can_clipboard: true,
            sessions: vec![SessionView {
                id: 1,
                name: "v".into(),
                os: Os::Mac,
                minutes: 2,
            }],
            peers: vec![peer()],
            share: true,
            autostart: true,
            version: "0.1.0".into(),
            update: Update::Available("0.2.0".into()),
            look_for_updates: true,
            failed: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_keep_their_json() {
        for (cmd, json) in [
            (Cmd::State, r#""State""#),
            (Cmd::Share(true), r#"{"Share":true}"#),
            (Cmd::Block("a".into(), true), r#"{"Block":["a",true]}"#),
            (Cmd::Kick(1), r#"{"Kick":1}"#),
            (Cmd::Autostart(true), r#"{"Autostart":true}"#),
            (
                Cmd::Permission(Permission::Screen),
                r#"{"Permission":"Screen"}"#,
            ),
            (Cmd::Wake("a".into()), r#"{"Wake":"a"}"#),
            (Cmd::Connect("a".into()), r#"{"Connect":"a"}"#),
            (Cmd::Files("a".into()), r#"{"Files":"a"}"#),
            (
                Cmd::Rename("a".into(), "b".into()),
                r#"{"Rename":["a","b"]}"#,
            ),
            (Cmd::Window, r#""Window""#),
            (Cmd::Viewing("a".into()), r#"{"Viewing":"a"}"#),
            (Cmd::Quit, r#""Quit""#),
            (Cmd::Menu(true), r#"{"Menu":true}"#),
            (Cmd::Watch, r#""Watch""#),
            (Cmd::LookForUpdate, r#""LookForUpdate""#),
            (Cmd::LookForUpdates(true), r#"{"LookForUpdates":true}"#),
            (Cmd::Update, r#""Update""#),
        ] {
            assert_eq!(serde_json::to_string(&cmd).unwrap(), json);
            assert_eq!(serde_json::from_str::<Cmd>(json).unwrap(), cmd);
        }
    }

    #[test]
    fn the_snapshot_keeps_its_json() {
        let json = r#"{"name":"n","os":"Mac","problem":{"pt":"é","en":"e"},"can_capture":true,"can_control":true,"can_clipboard":true,"sessions":[{"id":1,"name":"v","os":"Mac","minutes":2}],"peers":[{"id":"n1","name":"PC","os":"Ubuntu","link":"Ready","direct":true,"ms":3,"viewers":["v"],"viewing":true,"can_wake":true,"known":true,"blocked":false,"mine":true}],"share":true,"autostart":true,"version":"0.1.0","update":{"Available":"0.2.0"},"look_for_updates":true,"failed":null}"#;
        let snapshot = samples::snapshot();
        assert_eq!(serde_json::to_string(&snapshot).unwrap(), json);
        assert_eq!(serde_json::from_str::<Snapshot>(json).unwrap(), snapshot);
    }
}
