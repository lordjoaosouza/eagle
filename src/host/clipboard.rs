use super::Host;
use crate::i18n::Msg;
use crate::msg;
use crate::platform::{self, Clipboard};
use crate::proto::{CLIP_MAX, ClipData};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const LOOK_EVERY: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct SharedClipboard {
    open: Mutex<Option<Box<dyn Clipboard>>>,
    is_watched: AtomicBool,
}

impl SharedClipboard {
    pub fn set(&self, c: &ClipData) -> Result<(), Msg> {
        match self.open.lock().unwrap().as_mut() {
            Some(board) => board.set(c),
            None => Err(msg!(
                "Área de transferência indisponível",
                "Clipboard unavailable"
            )),
        }
    }

    fn poll(&self) -> Option<ClipData> {
        let mut open = self.open.lock().unwrap();
        open.as_mut()?.poll().filter(|c| c.size() <= CLIP_MAX)
    }
}

impl Host {
    pub(super) fn watch_clipboard(self: &Arc<Self>) {
        if self.clipboard.is_watched.swap(true, Relaxed) {
            return;
        }
        let host = self.clone();
        thread::spawn(move || {
            *host.clipboard.open.lock().unwrap() = platform::host_clipboard();
            host.offer_clips_until_everyone_leaves();
            *host.clipboard.open.lock().unwrap() = None;
            host.clipboard.is_watched.store(false, Relaxed);
            if !host.sessions().is_empty() {
                host.watch_clipboard();
            }
        });
    }

    fn offer_clips_until_everyone_leaves(&self) {
        loop {
            thread::sleep(LOOK_EVERY);
            let sessions = self.sessions();
            if sessions.is_empty() {
                return;
            }
            if let Some(clip) = self.clipboard.poll() {
                sessions.iter().for_each(|s| s.offer_clip(&clip));
            }
        }
    }
}
