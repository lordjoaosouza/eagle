mod menu;

use crate::agent::{Agent, Interface, open_window};
use crate::i18n::Msg;
use crate::{config, log, platform, t, ui};
use ksni::blocking::{Handle, TrayMethods};
use menu::Tray;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;
use zbus::fdo::DBusProxy;
use zbus::names::BusName;
use zbus::{Connection, block_on};

const PANEL_EXTENSION: BusName<'static> = BusName::WellKnown(
    zbus::names::WellKnownName::from_static_str_unchecked("dev.eagle.Panel"),
);
const LOOK_FOR_THE_EXTENSION_EVERY: Duration = Duration::from_secs(2);
const CHANGES_COME_TOGETHER: Duration = Duration::from_millis(80);

pub fn show_window() {
    if let Err(e) = open_window(&["window"]) {
        log::report(t!("janela", "window"), e);
    }
}

pub fn run() -> Result<(), Msg> {
    let is_first_run = config::is_first_run();
    let (notify, changes) = channel();
    let interface = Interface {
        changed: Box::new(move || {
            let _ = notify.send(());
        }),
        show_window,
        open_again: platform::run_again,
    };
    let Some(agent) = Agent::start(interface)? else {
        return ui::hub::run();
    };
    if is_first_run {
        show_window();
    }
    show_icon_without_extension(&agent, &changes);
    Ok(())
}

fn show_icon_without_extension(agent: &Arc<Agent>, changes: &Receiver<()>) {
    let bus = block_on(Connection::session()).ok();
    let mut icon: Option<Handle<Tray>> = None;
    let mut has_warned = false;
    loop {
        let has_extension = bus.as_ref().is_some_and(is_extension_running);
        if has_extension {
            if let Some(shown) = icon.take() {
                shown.shutdown().wait();
            }
        } else if icon.is_none() {
            let tray = Tray::new(agent.clone());
            match tray.assume_sni_available(true).spawn() {
                Ok(shown) => icon = Some(shown),
                Err(e) if !has_warned => {
                    has_warned = true;
                    log::report(t!("sem bandeja do sistema", "no system tray"), e);
                }
                Err(_) => {}
            }
        }
        match changes.recv_timeout(LOOK_FOR_THE_EXTENSION_EVERY) {
            Ok(()) => {
                thread::sleep(CHANGES_COME_TOGETHER);
                changes.try_iter().for_each(drop);
                if let Some(shown) = &icon {
                    menu::refresh(shown);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn is_extension_running(bus: &Connection) -> bool {
    let has_owner = async {
        let proxy = DBusProxy::new(bus).await?;
        proxy.name_has_owner(PANEL_EXTENSION).await
    };
    block_on(has_owner).unwrap_or(false)
}
