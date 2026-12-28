use crate::platform::{self, Clipboard};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const TRY_AGAIN_AFTER: Duration = Duration::from_secs(60);

struct Slot {
    open: Option<Box<dyn Clipboard>>,
    tried: Option<Instant>,
}

static CLIPBOARD: Mutex<Slot> = Mutex::new(Slot {
    open: None,
    tried: None,
});

pub fn with_clipboard<R>(f: impl FnOnce(&mut dyn Clipboard) -> R) -> Option<R> {
    let mut slot = CLIPBOARD.lock().unwrap();
    if slot.open.is_none() {
        if slot.tried.is_some_and(|t| t.elapsed() < TRY_AGAIN_AFTER) {
            return None;
        }
        slot.open = platform::viewer_clipboard();
        slot.tried = Some(Instant::now());
    }
    slot.open.as_mut().map(|c| f(c.as_mut()))
}
