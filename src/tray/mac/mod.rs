mod menu;
mod window;

use crate::agent::{self, Agent, Cmd, Interface, Menu};
use crate::i18n::Msg;
use crate::ui::appkit::{bring_to_front, ns, template_image};
use crate::ui::icons;
use crate::{config, msg, platform};
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAlert, NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSMenu,
    NSMenuDelegate, NSMenuItem, NSSquareStatusItemLength, NSStatusBar, NSStatusItem,
};
use objc2_foundation::NSObject;
use std::cell::{OnceCell, RefCell};
use std::sync::Arc;
use std::thread;
use window::MainWindow;

const STATUS_ICON: f64 = 20.0;

thread_local! {
    static TRAY: OnceCell<Retained<Tray>> = const { OnceCell::new() };
}

struct Ivars {
    agent: Arc<Agent>,
    window: Retained<MainWindow>,
    item: Retained<NSStatusItem>,
    commands: RefCell<Vec<Cmd>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "EagleTray"]
    #[ivars = Ivars]
    struct Tray;

    unsafe impl NSObjectProtocol for Tray {}

    unsafe impl NSMenuDelegate for Tray {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            let agent = &self.ivars().agent;
            agent.mark_as_looked_at();
            agent.refresh();
            let content = Menu::from(&agent.snapshot());
            *self.ivars().commands.borrow_mut() = menu::fill(menu, content.items, self);
        }
    }

    unsafe impl NSApplicationDelegate for Tray {
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _: &NSApplication, _: bool) -> bool {
            self.ivars().window.show();
            false
        }
    }

    impl Tray {
        #[unsafe(method(choose:))]
        fn choose(&self, item: &NSMenuItem) {
            let chosen = usize::try_from(item.tag())
                .ok()
                .and_then(|n| self.ivars().commands.borrow().get(n).cloned());
            if let Some(cmd) = chosen {
                run_command(&self.ivars().agent, cmd);
            }
        }
    }
);

impl Tray {
    fn new(mtm: MainThreadMarker, agent: Arc<Agent>) -> Retained<Self> {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength);
        let this = Self::alloc(mtm).set_ivars(Ivars {
            window: MainWindow::new(mtm, agent.clone()),
            agent,
            item,
            commands: RefCell::default(),
        });
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        menu.setDelegate(Some(ProtocolObject::from_ref(&*this)));
        this.ivars().item.setMenu(Some(&menu));
        this
    }

    fn refresh(&self) {
        let content = Menu::from(&self.ivars().agent.snapshot());
        if let Some(button) = self.ivars().item.button(self.mtm()) {
            let icon = if content.lit {
                icons::TRAY_ON
            } else {
                icons::TRAY_IDLE
            };
            button.setImage(template_image(icon, STATUS_ICON).as_deref());
            button.setToolTip(Some(&ns(&content.title)));
        }
        self.ivars().window.refresh();
    }
}

fn on_the_tray(act: fn(&Tray)) {
    DispatchQueue::main().exec_async(move || {
        TRAY.with(|tray| {
            if let Some(tray) = tray.get() {
                act(tray);
            }
        });
    });
}

pub fn show_window() {
    on_the_tray(|tray| tray.ivars().window.show());
}

fn run_command(agent: &Arc<Agent>, cmd: Cmd) {
    if !cmd.may_open_a_disk() {
        if let Err(e) = agent.run(cmd) {
            explain(&e);
        }
        return;
    }
    let agent = agent.clone();
    thread::spawn(move || {
        if let Err(e) = agent.run(cmd) {
            DispatchQueue::main().exec_async(move || explain(&e));
        }
    });
}

fn explain(why: &Msg) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&ns("Eagle"));
    alert.setInformativeText(&ns(&why.to_string()));
    bring_to_front(mtm);
    alert.runModal();
}

pub fn run() -> Result<(), Msg> {
    start(config::is_first_run())
}

pub fn run_with_window() -> Result<(), Msg> {
    start(true)
}

fn start(must_show_window: bool) -> Result<(), Msg> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| msg!("fora da thread principal", "not on the main thread"))?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let interface = Interface {
        changed: Box::new(|| on_the_tray(Tray::refresh)),
        show_window,
        open_again: || platform::reopen(&["window"]),
    };
    let Some(agent) = Agent::start(interface)? else {
        return Ok(agent::ask(&Cmd::Window).map(|_| ())?);
    };
    let tray = Tray::new(mtm, agent);
    app.setDelegate(Some(ProtocolObject::from_ref(&*tray)));
    tray.refresh();
    TRAY.with(|cell| {
        let _ = cell.set(tray);
    });
    if must_show_window {
        show_window();
    }
    app.run();
    Ok(())
}
