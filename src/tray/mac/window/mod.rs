mod content;
mod controls;
mod layout;

use super::run_command;
use crate::agent::{Agent, Cmd, Peer, Snapshot};
use crate::platform;
use crate::ui::appkit::{bring_to_front, ns};
use crate::ui::fit::{self, Fit};
use crate::{t, tf};
use content::Act;
use layout::{TopDownView, pin};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSApplication, NSApplicationActivationPolicy,
    NSBackingStoreType, NSControl, NSLayoutAttribute, NSScreen, NSScrollView, NSStackView,
    NSTextField, NSToolbar, NSUserInterfaceLayoutOrientation, NSVisualEffectBlendingMode,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindow, NSWindowDelegate,
    NSWindowStyleMask, NSWindowTabbingMode, NSWindowToolbarStyle,
};
use objc2_foundation::{
    NSEdgeInsets, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSTimer,
};
use std::cell::{Cell, RefCell};
use std::sync::Arc;

const SIZE_BEFORE_THE_CONTENT: NSSize = NSSize::new(fit::WIDTH, 420.0);
const NAME_FIELD: NSSize = NSSize::new(260.0, 24.0);
const REFRESH_SECONDS: f64 = 1.5;
const DELAY_STEP_MS: u32 = 25;
const SIDE_MARGIN: f64 = 20.0;
const MARGINS: NSEdgeInsets = NSEdgeInsets {
    top: 12.0,
    left: SIDE_MARGIN,
    bottom: 24.0,
    right: SIDE_MARGIN,
};

pub struct Ivars {
    agent: Arc<Agent>,
    window: Retained<NSWindow>,
    content: Retained<NSStackView>,
    acts: RefCell<Vec<Act>>,
    shown: RefCell<Option<Snapshot>>,
    is_choosing_access: Cell<bool>,
    fit: RefCell<Fit>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "EagleMainWindow"]
    #[ivars = Ivars]
    pub struct MainWindow;

    unsafe impl NSObjectProtocol for MainWindow {}

    unsafe impl NSWindowDelegate for MainWindow {
        #[unsafe(method(windowWillClose:))]
        fn will_close(&self, _: &NSNotification) {
            NSApplication::sharedApplication(self.mtm())
                .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        }
    }

    impl MainWindow {
        #[unsafe(method(act:))]
        fn act(&self, sender: &NSControl) {
            let chosen = usize::try_from(sender.tag())
                .ok()
                .and_then(|n| self.ivars().acts.borrow().get(n).cloned());
            if let Some(act) = chosen {
                self.perform(act, sender.integerValue() != 0);
            }
        }

        #[unsafe(method(tick:))]
        fn tick(&self, _: &NSTimer) {
            if self.ivars().window.isVisible() {
                self.ivars().agent.mark_as_looked_at();
                self.refresh();
            }
        }
    }
);

impl MainWindow {
    pub fn new(mtm: MainThreadMarker, agent: Arc<Agent>) -> Retained<Self> {
        let window = make_window(mtm);
        let content = make_content(mtm);
        window.setContentView(Some(&scrollable(&content, mtm)));
        window.setTitlebarAppearsTransparent(true);
        let this = Self::alloc(mtm).set_ivars(Ivars {
            agent,
            window: window.clone(),
            content,
            acts: RefCell::default(),
            shown: RefCell::default(),
            is_choosing_access: Cell::new(false),
            fit: RefCell::default(),
        });
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        window.setDelegate(Some(ProtocolObject::from_ref(&*this)));
        unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                REFRESH_SECONDS,
                &this,
                sel!(tick:),
                None,
                true,
            )
        };
        this.refresh();
        window.center();
        this
    }

    pub fn show(&self) {
        NSApplication::sharedApplication(self.mtm())
            .setActivationPolicy(NSApplicationActivationPolicy::Regular);
        self.refresh();
        if !self.ivars().window.isVisible() {
            self.ivars().fit.take();
            self.fit();
        }
        self.ivars().window.makeKeyAndOrderFront(None);
        bring_to_front(self.mtm());
    }

    pub fn refresh(&self) {
        let now = self.ivars().agent.snapshot();
        self.ivars().window.setSubtitle(&ns(&now.summary()));
        let shown = self.ivars().shown.borrow().as_ref().map(steady);
        if shown.is_none_or(|old| old != steady(&now)) {
            self.rebuild(now);
        }
    }

    fn rebuild(&self, now: Snapshot) {
        self.ivars().acts.borrow_mut().clear();
        for view in &self.ivars().content.arrangedSubviews() {
            view.removeFromSuperview();
        }
        self.fill(&now);
        *self.ivars().shown.borrow_mut() = Some(now);
        self.fit();
    }

    fn fit(&self) {
        let window = &self.ivars().window;
        let frame = window.frame();
        let screen = window.screen().or_else(|| NSScreen::mainScreen(self.mtm()));
        let room = screen.map_or(frame, |s| s.visibleFrame());
        let title_bar = frame.size.height - window.contentLayoutRect().size.height;
        let content = self.ivars().content.fittingSize().height;
        let needed = (content + title_bar).ceil().min(room.size.height);
        let mut fit = self.ivars().fit.borrow_mut();
        let Some(height) = fit.new_height(frame.size.height, needed) else {
            return;
        };
        drop(fit);
        window.setContentMinSize(NSSize::new(fit::WIDTH, needed));
        let top = frame.origin.y + frame.size.height;
        let bottom = (top - height).max(room.origin.y);
        let size = NSSize::new(frame.size.width, height);
        let place = NSRect::new(NSPoint::new(frame.origin.x, bottom), size);
        window.setFrame_display(place, true);
    }

    fn perform(&self, act: Act, is_on: bool) {
        let cmd = match act {
            Act::Run(cmd) => cmd,
            Act::Share => Cmd::Share(is_on),
            Act::Autostart => Cmd::Autostart(is_on),
            Act::Access(id) => Cmd::Block(id, !is_on),
            Act::Rename { id, name } => match ask_name(self.mtm(), &name) {
                Some(new_name) => Cmd::Rename(id, new_name),
                None => return,
            },
            Act::LookForUpdates => Cmd::LookForUpdates(is_on),
            Act::Update(version) if agrees_to_update(self.mtm(), &version) => Cmd::Update,
            Act::Update(_) => return,
            Act::ToggleAccess => {
                let choosing = &self.ivars().is_choosing_access;
                choosing.set(!choosing.get());
                return self.rebuild(self.ivars().agent.snapshot());
            }
        };
        run_command(&self.ivars().agent, cmd);
    }
}

fn steady(s: &Snapshot) -> Snapshot {
    let peers = s.peers.iter().map(|p| Peer {
        ms: p.ms / DELAY_STEP_MS,
        ..p.clone()
    });
    Snapshot {
        peers: peers.collect(),
        ..s.clone()
    }
}

fn make_window(mtm: MainThreadMarker) -> Retained<NSWindow> {
    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable
        | NSWindowStyleMask::FullSizeContentView;
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(NSPoint::ZERO, SIZE_BEFORE_THE_CONTENT),
            style,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&ns("Eagle"));
    let toolbar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), &ns("main"));
    window.setToolbar(Some(&toolbar));
    window.setToolbarStyle(NSWindowToolbarStyle::Unified);
    window.setTabbingMode(NSWindowTabbingMode::Disallowed);
    window
}

fn make_content(mtm: MainThreadMarker) -> Retained<NSStackView> {
    let content = NSStackView::new(mtm);
    content.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    content.setAlignment(NSLayoutAttribute::Leading);
    content.setSpacing(8.0);
    content.setEdgeInsets(MARGINS);
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    content
}

fn scrollable(content: &NSStackView, mtm: MainThreadMarker) -> Retained<NSVisualEffectView> {
    let scroll = NSScrollView::new(mtm);
    scroll.setHasVerticalScroller(true);
    scroll.setDrawsBackground(false);
    scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
    let page = TopDownView::new(mtm);
    page.setTranslatesAutoresizingMaskIntoConstraints(false);
    page.addSubview(content);
    scroll.setDocumentView(Some(&page));
    pin(content, &page);
    page.widthAnchor()
        .constraintEqualToAnchor(&scroll.contentView().widthAnchor())
        .setActive(true);

    let background = NSVisualEffectView::new(mtm);
    background.setMaterial(NSVisualEffectMaterial::UnderWindowBackground);
    background.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    background.setState(NSVisualEffectState::FollowsWindowActiveState);
    background.addSubview(&scroll);
    pin(&scroll, &background);
    background
}

fn agrees_to_update(mtm: MainThreadMarker, version: &str) -> bool {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&ns(&tf!(
        "Atualizar para o Eagle {version}?",
        "Update to Eagle {version}?"
    )));
    alert.setInformativeText(&ns(what_an_update_does()));
    alert.addButtonWithTitle(&ns(t!("Atualizar", "Update")));
    alert.addButtonWithTitle(&ns(t!("Cancelar", "Cancel")));
    bring_to_front(mtm);
    alert.runModal() == NSAlertFirstButtonReturn
}

fn what_an_update_does() -> &'static str {
    if platform::update_keeps_permissions() {
        return t!(
            "O Eagle fecha e abre de novo sozinho. Quem estiver conectado a este Mac cai por alguns segundos.",
            "Eagle closes and opens again by itself. Whoever is connected to this Mac is cut off for a few seconds."
        );
    }
    t!(
        "O Eagle fecha e abre de novo sozinho. Depois, o macOS pede outra vez a gravação de tela e a acessibilidade, que só dá para liberar na frente deste Mac. Até lá, os outros computadores não veem nem controlam esta tela.",
        "Eagle closes and opens again by itself. Then macOS asks again for screen recording and accessibility, which can only be allowed in front of this Mac. Until then, the other computers cannot see or control this screen."
    )
}

fn ask_name(mtm: MainThreadMarker, now: &str) -> Option<String> {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&ns(t!("Renomear computador", "Rename computer")));
    alert.setInformativeText(&ns(t!(
        "É o nome que aparece no Eagle, no Finder e no app Arquivos. Deixe em branco para usar o nome do Tailscale.",
        "This is the name shown in Eagle, Finder and the Files app. Leave it empty to use the name from Tailscale."
    )));
    alert.addButtonWithTitle(&ns(t!("Renomear", "Rename")));
    alert.addButtonWithTitle(&ns(t!("Cancelar", "Cancel")));
    let field = NSTextField::initWithFrame(
        NSTextField::alloc(mtm),
        NSRect::new(NSPoint::ZERO, NAME_FIELD),
    );
    field.setStringValue(&ns(now));
    alert.setAccessoryView(Some(&field));
    alert.window().setInitialFirstResponder(Some(&field));
    bring_to_front(mtm);
    (alert.runModal() == NSAlertFirstButtonReturn).then(|| field.stringValue().to_string())
}
