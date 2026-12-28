use super::mutter::{session_bus, wake_monitors};
use zbus::{Connection, block_on};

const SESSION_MANAGER: &str = "org.gnome.SessionManager";
const NO_WINDOW: u32 = 0;
const INHIBIT_IDLE: u32 = 8;

pub struct Awake {
    bus: Connection,
}

pub fn keep_awake(why: &str) -> Option<Awake> {
    let bus = session_bus().ok()?;
    block_on(bus.call_method(
        Some(SESSION_MANAGER),
        "/org/gnome/SessionManager",
        Some(SESSION_MANAGER),
        "Inhibit",
        &("eagle", NO_WINDOW, why, INHIBIT_IDLE),
    ))
    .ok()?;
    wake_monitors(&bus);
    Some(Awake { bus })
}

impl Drop for Awake {
    fn drop(&mut self) {
        let _ = block_on(self.bus.clone().close());
    }
}
