mod ipc;
mod menu;
mod model;
mod neighbors;
mod texts;
mod windows;

pub use ipc::{announce_viewing, ask};
pub use menu::{Action, Item, Menu};
pub use model::{Cmd, Link, Peer, Snapshot};
pub use windows::open_window;

use crate::config::{self, Config};
use crate::host::Host;
use crate::i18n::Msg;
use crate::proto::Os;
use crate::update::{self, Updates};
use crate::{client, computers, disk, log, platform, t};
use ipc::Watchers;
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

const TIME_TO_FORGET_A_DISK: Duration = Duration::from_millis(1500);

pub struct Interface {
    pub changed: Box<dyn Fn() + Send + Sync>,
    pub show_window: fn(),
    pub open_again: fn() -> io::Result<()>,
}

pub struct Agent {
    host: Arc<Host>,
    updates: Arc<Updates>,
    cfg: Arc<RwLock<Config>>,
    name: Mutex<String>,
    peers: Mutex<Vec<Peer>>,
    viewing: Mutex<BTreeMap<String, u32>>,
    looked_at: Mutex<Instant>,
    refresh_wanted: (Mutex<bool>, Condvar),
    interface: Arc<Interface>,
    watchers: Arc<Watchers>,
}

impl Agent {
    pub fn start(interface: Interface) -> io::Result<Option<Arc<Agent>>> {
        config::ensure_dir()?;
        let Some(listener) = ipc::listen()? else {
            return Ok(None);
        };
        disk::close_all();
        let cfg = Arc::new(RwLock::new(config::load()));
        let interface = Arc::new(interface);
        let watchers = Arc::new(Watchers::default());
        let on_change = || {
            let (interface, watchers) = (interface.clone(), watchers.clone());
            Box::new(move || {
                (interface.changed)();
                watchers.notify();
            })
        };
        let host = Host::new(cfg.clone(), on_change());
        let open_again = interface.open_again;
        let restart = Box::new(move || restart(open_again));
        let updates = Updates::new(cfg.clone(), on_change(), restart);
        let agent = Arc::new(Agent {
            host: host.clone(),
            updates: updates.clone(),
            cfg,
            name: Default::default(),
            peers: Default::default(),
            viewing: Default::default(),
            looked_at: Mutex::new(Instant::now()),
            refresh_wanted: Default::default(),
            interface,
            watchers,
        });
        spawn("host", move || host.run())?;
        spawn("updates", move || updates.follow())?;
        spawn("neighbors", {
            let agent = agent.clone();
            move || agent.follow_neighbors()
        })?;
        spawn("control", {
            let agent = agent.clone();
            move || agent.serve(&listener)
        })?;
        Ok(Some(agent))
    }

    pub fn run(&self, cmd: Cmd) -> Result<(), Msg> {
        if cmd.only_reads() {
            self.mark_as_looked_at();
            return Ok(());
        }
        let result = self.execute(cmd);
        if let Err(e) = &result {
            log::report(t!("comando", "command"), e);
        }
        self.changed();
        result
    }

    pub fn mark_as_looked_at(&self) {
        *self.looked_at.lock().unwrap() = Instant::now();
    }

    pub fn refresh(&self) {
        *self.refresh_wanted.0.lock().unwrap() = true;
        self.refresh_wanted.1.notify_one();
    }

    pub fn snapshot(&self) -> Snapshot {
        let cfg = self.cfg.read().unwrap();
        let viewing = self.viewing.lock().unwrap();
        let mut peers = self.peers.lock().unwrap().clone();
        for p in &mut peers {
            p.viewing = viewing.contains_key(&p.id);
            p.blocked = cfg.blocked.contains(&p.id);
        }
        Snapshot {
            name: self.name.lock().unwrap().clone(),
            os: Os::current(),
            problem: self.host.problem(),
            can_capture: platform::can_capture(),
            can_control: platform::can_control(),
            can_clipboard: platform::can_clipboard(),
            sessions: self.host.views(),
            peers,
            share: cfg.share,
            autostart: platform::autostart(),
            version: update::VERSION.into(),
            update: self.updates.now(),
            look_for_updates: cfg.look_for_updates,
            failed: None,
        }
    }

    fn execute(&self, cmd: Cmd) -> Result<(), Msg> {
        match cmd {
            Cmd::Share(on) => {
                let saved = self.change(|c| c.share = on);
                if !on {
                    self.host.stop_sharing();
                }
                saved
            }
            Cmd::Block(id, on) => self.change(|c| {
                if on {
                    c.blocked.insert(id.clone());
                } else {
                    c.blocked.remove(&id);
                }
            }),
            Cmd::Kick(session) => {
                self.host.kick(session);
                Ok(())
            }
            Cmd::Autostart(on) => Ok(platform::set_autostart(on)?),
            Cmd::Permission(what) => {
                platform::request_permission(what);
                Ok(())
            }
            Cmd::Wake(id) => match self.cfg.read().unwrap().wake.get(&id) {
                Some(cards) => Ok(client::wake(cards)?),
                None => Ok(()),
            },
            Cmd::Connect(id) => Ok(open_window(&["connect", &id])?),
            Cmd::Files(id) => open_files(&id),
            Cmd::Rename(id, name) => self.rename(&id, name.trim()),
            Cmd::Window => {
                (self.interface.show_window)();
                Ok(())
            }
            Cmd::LookForUpdates(on) => {
                self.change(|c| c.look_for_updates = on)?;
                if on { self.updates.look() } else { Ok(()) }
            }
            Cmd::LookForUpdate => self.updates.look(),
            Cmd::Update => self.updates.install(),
            Cmd::Quit => quit(),
            Cmd::State | Cmd::Viewing(_) | Cmd::Menu(_) | Cmd::Watch => Ok(()),
        }
    }

    fn changed(&self) {
        (self.interface.changed)();
        self.watchers.notify();
    }

    fn change(&self, f: impl Fn(&mut Config)) -> Result<(), Msg> {
        let saved = config::update(&f);
        let mut cfg = self.cfg.write().unwrap();
        let result = match saved {
            Ok(next) => {
                *cfg = next;
                Ok(())
            }
            Err(e) => {
                f(&mut cfg);
                Err(e.into())
            }
        };
        drop(cfg);
        self.refresh();
        result
    }

    fn rename(&self, id: &str, name: &str) -> Result<(), Msg> {
        let before = computers::resolve(id).ok();
        self.change(|c| {
            if name.is_empty() {
                c.names.remove(id);
            } else {
                c.names.insert(id.into(), name.into());
            }
        })?;
        if let Some(old) = before.filter(|t| disk::is_open(&t.name)) {
            disk::close(&old.name);
            thread::sleep(TIME_TO_FORGET_A_DISK);
            open_files(id)?;
        }
        Ok(())
    }
}

fn open_files(id: &str) -> Result<(), Msg> {
    disk::open(&computers::resolve(id)?)
}

fn quit() -> ! {
    leave();
    std::process::exit(0);
}

fn restart(open_again: fn() -> io::Result<()>) {
    leave();
    if let Err(e) = open_again() {
        log::report(t!("abrir de novo", "opening again"), e);
    }
    std::process::exit(0);
}

fn leave() {
    disk::close_all();
    ipc::stop_listening();
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) -> io::Result<()> {
    thread::Builder::new().name(name.into()).spawn(f)?;
    Ok(())
}
