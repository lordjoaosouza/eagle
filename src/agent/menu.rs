use super::model::{Cmd, Link, Peer, Snapshot};
use crate::host::SessionView;
use crate::logos;
use crate::proto::Os;
use crate::update::Update;
use crate::{t, tf};
use serde::{Serialize, Serializer};

#[derive(Serialize)]
pub struct Menu {
    pub lit: bool,
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Item {
    Title { text: String },
    Line,
    Action(Action),
}

#[derive(Serialize)]
pub struct Action {
    #[serde(serialize_with = "logo_name")]
    pub icon: Option<Os>,
    pub text: String,
    pub detail: String,
    pub on: bool,
    pub enabled: bool,
    pub cmd: Cmd,
}

fn logo_name<S: Serializer>(os: &Option<Os>, s: S) -> Result<S::Ok, S::Error> {
    os.map(logos::name).serialize(s)
}

impl Action {
    fn new(text: impl Into<String>, cmd: Cmd) -> Self {
        Action {
            icon: None,
            text: text.into(),
            detail: String::new(),
            on: false,
            enabled: true,
            cmd,
        }
    }
}

impl Item {
    fn title(text: &str) -> Self {
        Item::Title { text: text.into() }
    }
}

impl From<&Snapshot> for Menu {
    fn from(s: &Snapshot) -> Self {
        let mut items = vec![Item::title(t!("Seus computadores", "Your computers"))];
        items.extend(computers(&s.peers));
        if !s.sessions.is_empty() {
            items.push(Item::Line);
            items.push(Item::title(t!(
                "Conectados neste computador",
                "Connected to this computer"
            )));
            items.extend(s.sessions.iter().map(disconnect));
        }
        items.push(Item::Line);
        items.push(Item::Action(Action {
            on: s.share,
            ..Action::new(
                t!("Permitir conexões", "Allow connections"),
                Cmd::Share(!s.share),
            )
        }));
        if let Update::Available(version) = &s.update {
            items.push(Item::Action(Action::new(
                tf!(
                    "Atualizar para a versão {version}…",
                    "Update to version {version}…"
                ),
                Cmd::Window,
            )));
        }
        items.push(Item::Action(Action::new(
            t!("Abrir o Eagle…", "Open Eagle…"),
            Cmd::Window,
        )));
        items.push(Item::Line);
        items.push(Item::Action(Action::new(
            t!("Sair do Eagle", "Quit Eagle"),
            Cmd::Quit,
        )));
        Menu {
            lit: s.is_in_use(),
            title: title(s),
            items,
        }
    }
}

fn title(s: &Snapshot) -> String {
    match (&s.problem, s.sessions.len()) {
        _ if !s.share => t!("Eagle: não compartilhado", "Eagle: not shared").into(),
        (Some(problem), _) => format!("Eagle: {problem}"),
        (None, 0) => t!("Eagle: ninguém conectado", "Eagle: nobody connected").into(),
        (None, 1) => t!("Eagle: 1 conectado", "Eagle: 1 connected").into(),
        (None, n) => tf!("Eagle: {n} conectados", "Eagle: {n} connected"),
    }
}

fn computers(peers: &[Peer]) -> Vec<Item> {
    let actions: Vec<Item> = peers.iter().filter(|p| p.known).map(open).collect();
    if !actions.is_empty() {
        return actions;
    }
    let text = t!(
        "Nenhum outro computador com o Eagle",
        "No other computer with Eagle"
    );
    vec![Item::Action(Action {
        enabled: false,
        ..Action::new(text, Cmd::Window)
    })]
}

fn open(p: &Peer) -> Item {
    let action = if p.wants_wake() {
        Action::new(
            tf!("Acordar {}", "Wake {}", p.name),
            Cmd::Wake(p.id.clone()),
        )
    } else {
        Action::new(p.name.as_str(), Cmd::Connect(p.id.clone()))
    };
    Item::Action(Action {
        icon: Some(p.os),
        detail: p.status_text(),
        enabled: p.link == Link::Ready || p.wants_wake(),
        ..action
    })
}

fn disconnect(v: &SessionView) -> Item {
    Item::Action(Action {
        icon: Some(v.os),
        detail: match v.minutes {
            0 => t!("agora", "just now").into(),
            n => tf!("há {n} min", "for {n} min"),
        },
        ..Action::new(
            tf!("Desconectar {}", "Disconnect {}", v.name),
            Cmd::Kick(v.id),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::super::model::samples;
    use super::*;
    use serde_json::{Value, json};

    fn without_texts(menu: &Menu) -> Value {
        let mut v = serde_json::to_value(menu).unwrap();
        for item in v["items"].as_array_mut().unwrap() {
            let fields = item.as_object_mut().unwrap();
            fields.remove("text");
            fields.remove("detail");
        }
        v["items"].take()
    }

    fn action(icon: Value, on: bool, enabled: bool, cmd: Value) -> Value {
        json!({"kind": "action", "icon": icon, "on": on, "enabled": enabled, "cmd": cmd})
    }

    #[test]
    fn keeps_the_json_the_gnome_panel_reads() {
        let menu = Menu::from(&samples::snapshot());
        let (title, line) = (json!({"kind": "title"}), json!({"kind": "line"}));
        assert_eq!(
            without_texts(&menu),
            json!([
                title,
                action(json!("ubuntu"), false, true, json!({"Connect": "n1"})),
                line,
                title,
                action(json!("apple"), false, true, json!({"Kick": 1})),
                line,
                action(Value::Null, true, true, json!({"Share": false})),
                action(Value::Null, false, true, json!("Window")),
                action(Value::Null, false, true, json!("Window")),
                line,
                action(Value::Null, false, true, json!("Quit")),
            ])
        );
        assert!(menu.lit);
        assert!(menu.title.starts_with("Eagle: "));
        let first = serde_json::to_string(&menu.items[0]).unwrap();
        assert!(first.starts_with(r#"{"kind":"title","text":""#), "{first}");
    }

    #[test]
    fn a_sleeping_computer_can_be_woken() {
        let asleep = Peer {
            link: Link::Offline,
            ..samples::peer()
        };
        let snapshot = Snapshot {
            peers: vec![asleep.clone()],
            ..Default::default()
        };
        let items = without_texts(&Menu::from(&snapshot));
        assert_eq!(
            items[1],
            action(json!("ubuntu"), false, true, json!({"Wake": "n1"}))
        );
        let without_wake = Peer {
            can_wake: false,
            ..asleep
        };
        let Item::Action(a) = open(&without_wake) else {
            panic!()
        };
        assert_eq!((a.enabled, a.cmd), (false, Cmd::Connect("n1".into())));
    }

    #[test]
    fn an_empty_list_says_so() {
        let menu = Menu::from(&Snapshot::default());
        assert!(!menu.lit);
        assert_eq!(
            without_texts(&menu)[1],
            action(Value::Null, false, false, json!("Window"))
        );
    }
}
