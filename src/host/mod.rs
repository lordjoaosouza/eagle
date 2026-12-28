mod clipboard;
mod connection;
mod control;
mod disk;
mod listener;
mod session;
mod stream;

#[cfg(test)]
pub use disk::serve as serve_disk;
pub use session::SessionView;

use crate::access::{self, Refusal};
use crate::config::Config;
use crate::i18n::Msg;
use crate::msg;
use crate::platform;
use crate::proto::{HostInfo, NetworkCard, Os};
use crate::tailnet::{Node, Status};
use clipboard::SharedClipboard;
use session::Session;
use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

const SESSION_ID_BITS: u32 = 52;
const NETWORK_CARDS_LAST: Duration = Duration::from_secs(300);

pub struct Host {
    cfg: Arc<RwLock<Config>>,
    sessions: Mutex<BTreeMap<u64, Arc<Session>>>,
    problem: Mutex<Option<Msg>>,
    on_change: Box<dyn Fn() + Send + Sync>,
    clipboard: SharedClipboard,
    connections: AtomicUsize,
    next_session: AtomicU64,
    allow_self: bool,
    cards: Mutex<Option<(Instant, Vec<NetworkCard>)>>,
}

impl Host {
    pub fn new(cfg: Arc<RwLock<Config>>, on_change: Box<dyn Fn() + Send + Sync>) -> Arc<Host> {
        Arc::new(Host {
            cfg,
            sessions: Default::default(),
            problem: Mutex::new(Some(msg!("Iniciando", "Starting"))),
            on_change,
            clipboard: Default::default(),
            connections: Default::default(),
            next_session: AtomicU64::new(random_session_id()),
            allow_self: std::env::var_os("EAGLE_ALLOW_SELF").is_some(),
            cards: Default::default(),
        })
    }

    pub fn problem(&self) -> Option<Msg> {
        self.problem.lock().unwrap().clone()
    }

    pub fn views(&self) -> Vec<SessionView> {
        self.sessions().iter().map(|s| s.view()).collect()
    }

    pub fn kick(&self, id: u64) {
        let session = self.sessions.lock().unwrap().get(&id).cloned();
        if let Some(s) = session {
            s.end(msg!(
                "Alguém nesse computador encerrou a conexão",
                "Someone at that computer ended the connection"
            ));
        }
    }

    pub fn stop_sharing(&self) {
        for s in self.sessions() {
            s.end(msg!(
                "O compartilhamento foi desligado",
                "Sharing was turned off"
            ));
        }
    }

    fn sessions(&self) -> Vec<Arc<Session>> {
        self.sessions.lock().unwrap().values().cloned().collect()
    }

    fn session_of(&self, node: &Node, id: u64) -> Option<Arc<Session>> {
        let sessions = self.sessions.lock().unwrap();
        sessions.get(&id).filter(|s| s.node_id == node.id).cloned()
    }

    fn is_sharing(&self) -> bool {
        self.cfg.read().unwrap().share
    }

    fn authorize<'a>(&self, status: &'a Status, from: IpAddr) -> Result<&'a Node, Refusal> {
        access::authorize(status, from, &self.cfg.read().unwrap(), self.allow_self)
    }

    fn info(&self, status: &Status) -> HostInfo {
        let cfg = self.cfg.read().unwrap();
        HostInfo {
            name: status
                .me
                .as_ref()
                .map(|m| cfg.name_of(m))
                .unwrap_or_default(),
            os: Os::current(),
            version: env!("CARGO_PKG_VERSION").into(),
            displays: platform::displays().map_or(0, |d| d.len() as u8),
            viewers: self.sessions().iter().map(|s| s.name.clone()).collect(),
            wake: self.network_cards(),
        }
    }

    fn network_cards(&self) -> Vec<NetworkCard> {
        let mut known = self.cards.lock().unwrap();
        match &*known {
            Some((at, cards)) if at.elapsed() < NETWORK_CARDS_LAST => cards.clone(),
            _ => {
                let cards = platform::lan_cards();
                *known = Some((Instant::now(), cards.clone()));
                cards
            }
        }
    }

    fn open_connections(&self) -> usize {
        self.connections.load(Relaxed)
    }
}

fn random_session_id() -> u64 {
    RandomState::new().hash_one(()) >> (u64::BITS - SESSION_ID_BITS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_ids_survive_javascript() {
        const LARGEST_SAFE_INTEGER: u64 = (1 << 53) - 1;
        let ids: Vec<u64> = (0..100).map(|_| random_session_id()).collect();
        assert!(ids.iter().all(|id| *id < LARGEST_SAFE_INTEGER));
        assert_ne!(ids[0], ids[1]);
    }
}
