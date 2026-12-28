use super::model::{Link, Peer};
use super::{Agent, quit};
use crate::config::{self, Config};
use crate::proto::HostInfo;
use crate::tailnet::{self, Node, Status};
use crate::{client, log, platform, t};
use std::thread;
use std::time::Duration;

const PROBE_TIMEOUT: Duration = Duration::from_millis(2500);
const SOMEONE_IS_LOOKING: Duration = Duration::from_secs(10);
const PAUSE_WHILE_LOOKED_AT: Duration = Duration::from_secs(4);
const PAUSE: Duration = Duration::from_secs(20);

struct Probe {
    node: Node,
    answer: Option<(HostInfo, Duration)>,
}

impl Agent {
    pub(super) fn follow_neighbors(&self) {
        loop {
            if let Ok(status) = tailnet::status() {
                self.look_around(&status);
            }
            if self.host.views().is_empty()
                && platform::must_reopen()
                && platform::reopen(&[]).is_ok()
            {
                quit();
            }
            self.wait_for_next_look();
        }
    }

    fn look_around(&self, status: &Status) {
        let probes = if status.is_running() {
            probe_all(status.peers().filter(|n| n.is_computer()))
        } else {
            vec![]
        };
        self.learn(&probes);
        let cfg = self.cfg.read().unwrap().clone();
        let name = status.me.as_ref().map(|m| cfg.name_of(m));
        *self.name.lock().unwrap() = name.unwrap_or_default();
        let my_user = status.me.as_ref().map_or(0, |m| m.user_id);
        let mut peers: Vec<Peer> = probes
            .into_iter()
            .map(|p| describe(&cfg, p, my_user))
            .collect();
        peers.sort_by_key(|p| {
            let not_ready = p.link != Link::Ready;
            let offline = p.link == Link::Offline;
            (not_ready, !p.known, offline, p.name.to_lowercase())
        });
        let before = std::mem::replace(&mut *self.peers.lock().unwrap(), peers.clone());
        if !same_except_for_delay(&before, &peers) {
            self.changed();
        }
    }

    fn learn(&self, probes: &[Probe]) {
        let learned = config::update(|c| {
            for p in probes {
                if let Some((info, _)) = &p.answer {
                    c.known.insert(p.node.id.clone(), info.os);
                    if !info.wake.is_empty() {
                        c.wake.insert(p.node.id.clone(), info.wake.clone());
                    }
                }
            }
        });
        match learned {
            Ok(next) => *self.cfg.write().unwrap() = next,
            Err(e) => log::report(t!("configurações", "settings"), e),
        }
    }

    fn wait_for_next_look(&self) {
        let looked_at = self.looked_at.lock().unwrap().elapsed();
        let pause = if looked_at < SOMEONE_IS_LOOKING {
            PAUSE_WHILE_LOOKED_AT
        } else {
            PAUSE
        };
        let (wanted, wake) = &self.refresh_wanted;
        let (mut wanted, _) = wake
            .wait_timeout_while(wanted.lock().unwrap(), pause, |w| !*w)
            .unwrap();
        *wanted = false;
    }
}

fn probe_all<'a>(nodes: impl Iterator<Item = &'a Node>) -> Vec<Probe> {
    let probes: Vec<_> = nodes
        .cloned()
        .map(|node| {
            thread::spawn(move || {
                let addr = node.addr().filter(|_| node.online);
                let answer = addr.and_then(|a| client::info(a, PROBE_TIMEOUT).ok());
                Probe { node, answer }
            })
        })
        .collect();
    probes.into_iter().filter_map(|p| p.join().ok()).collect()
}

fn describe(cfg: &Config, probe: Probe, my_user: i64) -> Peer {
    let Probe { node, answer } = probe;
    let mut peer = Peer {
        name: cfg.name_of(&node),
        os: cfg.os_of(&node),
        link: if node.online {
            Link::NoApp
        } else {
            Link::Offline
        },
        direct: node.is_direct(),
        ms: 0,
        viewers: vec![],
        viewing: false,
        can_wake: cfg.wake.contains_key(&node.id),
        known: cfg.known.contains_key(&node.id),
        blocked: false,
        mine: node.user_id == my_user && !node.is_tagged(),
        id: node.id,
    };
    if let Some((info, round_trip)) = answer {
        peer.link = Link::Ready;
        peer.os = info.os;
        peer.viewers = info.viewers;
        peer.ms = round_trip.as_millis() as u32;
    }
    peer
}

fn same_except_for_delay(a: &[Peer], b: &[Peer]) -> bool {
    let same = |(a, b): (&Peer, &Peer)| {
        *a == Peer {
            ms: a.ms,
            ..b.clone()
        }
    };
    a.len() == b.len() && a.iter().zip(b).all(same)
}

#[cfg(test)]
mod tests {
    use super::super::model::samples;
    use super::*;
    use crate::proto::Os;
    use crate::tailnet::sample_status;

    fn probe(id: &str, answer: Option<(HostInfo, Duration)>) -> Probe {
        let status = sample_status();
        let node = status.peers().find(|n| n.id == id).unwrap().clone();
        Probe { node, answer }
    }

    #[test]
    fn what_answers_is_ready() {
        let info = HostInfo {
            os: Os::Ubuntu,
            viewers: vec!["mac".into()],
            ..Default::default()
        };
        let delay = Duration::from_millis(7);
        let p = describe(&Config::default(), probe("mine", Some((info, delay))), 1);
        assert_eq!((p.link, p.os, p.ms), (Link::Ready, Os::Ubuntu, 7));
        assert_eq!(p.viewers, ["mac"]);
        assert!(p.mine);
    }

    #[test]
    fn what_does_not_answer_has_no_app() {
        let cfg = Config {
            names: [("mine".to_string(), "Mesa".to_string())].into(),
            ..Default::default()
        };
        let p = describe(&cfg, probe("mine", None), 1);
        assert_eq!((p.link, p.name.as_str()), (Link::NoApp, "Mesa"));
        assert!(!p.known);
        let others = |id| describe(&cfg, probe(id, None), 1).mine;
        assert!(!others("tag") && !others("other"));
    }

    #[test]
    fn a_new_delay_alone_is_not_news() {
        let a = samples::peer();
        let slower = Peer {
            ms: 90,
            ..a.clone()
        };
        let renamed = Peer {
            name: "x".into(),
            ..a.clone()
        };
        let a = [a];
        assert!(same_except_for_delay(&a, &[slower]));
        assert!(!same_except_for_delay(&a, &[renamed]));
        assert!(!same_except_for_delay(&a, &[]));
    }
}
