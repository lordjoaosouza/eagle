use crate::agent::{self, Cmd, Snapshot};
use crate::i18n::Msg;
use crate::ui::shell::{Wake, Waker};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const ASK_EVERY: Duration = Duration::from_millis(1500);

type Latest = (Option<Snapshot>, Option<Msg>);

pub struct AgentLink {
    latest: Arc<Mutex<Latest>>,
    commands: Sender<Cmd>,
}

impl AgentLink {
    pub fn open(waker: Waker) -> Self {
        let latest = Arc::new(Mutex::new((ask_now(), None)));
        let (commands, received) = channel();
        thread::spawn({
            let latest = latest.clone();
            move || talk(&received, &latest, &waker)
        });
        AgentLink { latest, commands }
    }

    pub fn latest(&self) -> Latest {
        self.latest.lock().unwrap().clone()
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.commands.send(cmd);
    }
}

fn ask_now() -> Option<Snapshot> {
    let snapshot = agent::ask(&Cmd::State).ok()?;
    Some(Snapshot {
        failed: None,
        ..snapshot
    })
}

fn talk(commands: &Receiver<Cmd>, latest: &Mutex<Latest>, waker: &Waker) {
    let mut cmd = Cmd::State;
    loop {
        let mut snapshot = agent::ask(&cmd).ok();
        let failed = snapshot.as_mut().and_then(|s| s.failed.take());
        let has_changed = {
            let mut shown = latest.lock().unwrap();
            let failed = if cmd == Cmd::State {
                shown.1.clone()
            } else {
                failed
            };
            let next = (snapshot, failed);
            let has_changed = *shown != next;
            *shown = next;
            has_changed
        };
        if has_changed && waker.send_event(Wake::Interface).is_err() {
            return;
        }
        cmd = match commands.recv_timeout(ASK_EVERY) {
            Ok(cmd) => cmd,
            Err(RecvTimeoutError::Timeout) => Cmd::State,
            Err(RecvTimeoutError::Disconnected) => return,
        };
    }
}
