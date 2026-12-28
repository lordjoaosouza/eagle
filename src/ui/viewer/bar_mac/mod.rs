mod images;

use super::controls::{Choice, Face, Press, modifiers_choice, options_label, quality_choices};
use crate::proto::Display;
use crate::t;
use crate::ui::appkit::{ns, state, symbol};
use crate::ui::shell::{Wake, Waker};
use images::{outline, speaker};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Imp, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplicationPresentationOptions, NSMenu, NSMenuDelegate, NSMenuItem, NSMenuToolbarItem,
    NSSegmentSwitchTracking, NSSegmentedControl, NSToolbar, NSToolbarDelegate,
    NSToolbarDisplayMode, NSToolbarFlexibleSpaceItemIdentifier, NSToolbarItem, NSView, NSWindow,
    NSWindowToolbarStyle,
};
use objc2_foundation::{NSArray, NSCopying, NSObject, NSObjectProtocol, NSString};
use std::cell::RefCell;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

const DISPLAYS: &str = "displays";
const FILES: &str = "files";
const SOUND: &str = "sound";
const OPTIONS: &str = "options";
const DISPLAY_WIDTH: f64 = 34.0;

pub struct Bar {
    waker: Waker,
    toolbar: Option<Toolbar>,
}

impl Bar {
    pub fn new(waker: Waker) -> Self {
        Bar {
            waker,
            toolbar: None,
        }
    }

    pub fn show(&mut self, _: &egui::Ui, window: &Window, face: Face) -> Vec<Press> {
        if self.toolbar.is_none() {
            self.toolbar = Toolbar::new(window, self.waker.clone());
        }
        self.toolbar
            .as_ref()
            .map_or(vec![], |toolbar| toolbar.show(face))
    }
}

struct Ivars {
    face: RefCell<Face>,
    pressed: RefCell<Vec<Press>>,
    choices: RefCell<Vec<Press>>,
    waker: Waker,
    displays: RefCell<Option<Retained<NSSegmentedControl>>>,
    sound: RefCell<Option<Retained<NSToolbarItem>>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "EagleSessionToolbar"]
    #[ivars = Ivars]
    struct Items;

    unsafe impl NSObjectProtocol for Items {}

    unsafe impl NSToolbarDelegate for Items {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn item(&self, _: &NSToolbar, id: &NSString, _: bool) -> Option<Retained<NSToolbarItem>> {
            self.make(id)
        }

        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn default_items(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.order()
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn allowed_items(&self, _: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.order()
        }
    }

    unsafe impl NSMenuDelegate for Items {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            self.fill(menu);
        }
    }

    impl Items {
        #[unsafe(method(pressFiles:))]
        fn press_files(&self, _: &AnyObject) {
            self.press(Press::Files);
        }

        #[unsafe(method(pressSound:))]
        fn press_sound(&self, _: &AnyObject) {
            self.press(Press::Sound);
        }

        #[unsafe(method(pressDisplay:))]
        fn press_display(&self, control: &NSSegmentedControl) {
            let chosen = usize::try_from(control.selectedSegment()).unwrap_or(0);
            let face = self.ivars().face.borrow();
            if chosen != face.current && let Some(d) = face.displays.get(chosen) {
                self.press(Press::Display(d.id.clone()));
            }
        }

        #[unsafe(method(pressChoice:))]
        fn press_choice(&self, item: &NSMenuItem) {
            let choices = self.ivars().choices.borrow();
            let chosen = usize::try_from(item.tag()).ok().and_then(|n| choices.get(n));
            if let Some(press) = chosen {
                self.press(press.clone());
            }
        }
    }
);

impl Items {
    fn new(mtm: MainThreadMarker, waker: Waker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            face: RefCell::default(),
            pressed: RefCell::default(),
            choices: RefCell::default(),
            waker,
            displays: RefCell::default(),
            sound: RefCell::default(),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn press(&self, press: Press) {
        self.ivars().pressed.borrow_mut().push(press);
        let _ = self.ivars().waker.send_event(Wake::Interface);
    }

    fn order(&self) -> Retained<NSArray<NSString>> {
        let mut ids = vec![unsafe { NSToolbarFlexibleSpaceItemIdentifier }.copy()];
        if self.ivars().face.borrow().displays.len() > 1 {
            ids.push(ns(DISPLAYS));
        }
        ids.extend([FILES, SOUND, OPTIONS].map(ns));
        NSArray::from_retained_slice(&ids)
    }

    fn make(&self, id: &NSString) -> Option<Retained<NSToolbarItem>> {
        match id.to_string().as_str() {
            DISPLAYS => Some(self.make_displays(id)),
            FILES => {
                let label = t!("Arquivos no Finder", "Files in Finder");
                let item = self.make_button(id, label, sel!(pressFiles:));
                item.setImage(symbol("folder", label).as_deref());
                Some(item)
            }
            SOUND => {
                let label = t!("Som", "Sound");
                let item = self.make_button(id, label, sel!(pressSound:));
                let audio = self.ivars().face.borrow().audio;
                item.setImage(speaker(audio, label).as_deref());
                *self.ivars().sound.borrow_mut() = Some(item.clone());
                Some(item)
            }
            OPTIONS => Some(self.make_options(id)),
            _ => None,
        }
    }

    fn make_button(&self, id: &NSString, label: &str, action: Sel) -> Retained<NSToolbarItem> {
        let item = NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(self.mtm()), id);
        item.setLabel(&ns(label));
        item.setToolTip(Some(&ns(label)));
        item.setBordered(true);
        unsafe {
            item.setTarget(Some(self));
            item.setAction(Some(action));
        }
        item
    }

    fn make_displays(&self, id: &NSString) -> Retained<NSToolbarItem> {
        let face = self.ivars().face.borrow();
        let control = NSSegmentedControl::new(self.mtm());
        control.setSegmentCount(face.displays.len() as isize);
        for n in 0..face.displays.len() {
            control.setWidth_forSegment(DISPLAY_WIDTH, n as isize);
        }
        draw_displays(&control, &face.displays);
        control.setTrackingMode(NSSegmentSwitchTracking::SelectOne);
        control.setSelectedSegment(face.current as isize);
        unsafe {
            control.setTarget(Some(self));
            control.setAction(Some(sel!(pressDisplay:)));
        }
        let item = NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(self.mtm()), id);
        item.setLabel(&ns(t!("Telas", "Displays")));
        item.setView(Some(&control));
        *self.ivars().displays.borrow_mut() = Some(control);
        item
    }

    fn make_options(&self, id: &NSString) -> Retained<NSToolbarItem> {
        let mtm = self.mtm();
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        menu.setDelegate(Some(ProtocolObject::from_ref(self)));
        let item = NSMenuToolbarItem::initWithItemIdentifier(NSMenuToolbarItem::alloc(mtm), id);
        let label = options_label();
        item.setLabel(&ns(label));
        item.setToolTip(Some(&ns(label)));
        item.setImage(symbol("slider.horizontal.3", label).as_deref());
        item.setMenu(&menu);
        Retained::into_super(item)
    }

    fn fill(&self, menu: &NSMenu) {
        menu.removeAllItems();
        self.ivars().choices.borrow_mut().clear();
        let face = self.ivars().face.borrow();
        for choice in quality_choices(face.quality) {
            self.add_choice(menu, choice);
        }
        if let Some(is_on) = face.smart_modifiers {
            menu.addItem(&NSMenuItem::separatorItem(self.mtm()));
            self.add_choice(menu, modifiers_choice(is_on));
        }
        if face.can_virtual {
            menu.addItem(&NSMenuItem::separatorItem(self.mtm()));
            self.add_choice(menu, virtual_display_choice(face.has_virtual()));
        }
    }

    fn add_choice(&self, menu: &NSMenu, choice: Choice) {
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(self.mtm()),
                &ns(choice.name),
                Some(sel!(pressChoice:)),
                &ns(""),
            )
        };
        unsafe { item.setTarget(Some(self)) };
        item.setSubtitle(Some(&ns(choice.detail)));
        item.setState(state(choice.is_on));
        let mut choices = self.ivars().choices.borrow_mut();
        item.setTag(choices.len() as isize);
        choices.push(choice.press);
        menu.addItem(&item);
    }
}

fn virtual_display_choice(has_one: bool) -> Choice {
    let (press, name, detail) = if has_one {
        (
            Press::RemoveVirtual,
            t!("Remover a tela virtual", "Remove the virtual display"),
            "",
        )
    } else {
        (
            Press::AddVirtual,
            t!("Criar tela virtual", "Create a virtual display"),
            t!("Do tamanho desta janela", "The size of this window"),
        )
    };
    Choice {
        press,
        is_on: false,
        name,
        detail,
    }
}

fn draw_displays(control: &NSSegmentedControl, displays: &[Display]) {
    for (n, d) in displays.iter().enumerate() {
        let about = format!("{}\n{}x{}", d.name, d.w, d.h);
        control.setImage_forSegment(Some(&outline(n + 1, d)), n as isize);
        control.setToolTip_forSegment(Some(&ns(&about)), n as isize);
    }
}

struct Toolbar {
    items: Retained<Items>,
    window: Retained<NSWindow>,
}

impl Toolbar {
    fn new(window: &Window, waker: Waker) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
        let toolbar = Toolbar {
            items: Items::new(mtm, waker),
            window: view.window()?,
        };
        toolbar.install(mtm);
        hide_toolbar_in_full_screen(&toolbar.window);
        Some(toolbar)
    }

    fn install(&self, mtm: MainThreadMarker) {
        let displays = self.items.ivars().face.borrow().displays.len();
        let id = ns(&format!("session-{displays}"));
        let bar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), &id);
        bar.setDelegate(Some(ProtocolObject::from_ref(&*self.items)));
        bar.setAllowsUserCustomization(false);
        bar.setDisplayMode(NSToolbarDisplayMode::IconOnly);
        self.window.setToolbar(Some(&bar));
        self.window.setToolbarStyle(NSWindowToolbarStyle::Unified);
    }

    fn show(&self, new: Face) -> Vec<Press> {
        let ivars = self.items.ivars();
        let old = ivars.face.replace(new.clone());
        if old != new {
            self.update(&old, &new);
        }
        ivars.pressed.take()
    }

    fn update(&self, old: &Face, new: &Face) {
        if subtitle(old) != subtitle(new) {
            self.window.setSubtitle(&ns(&subtitle(new)));
        }
        if old.displays.len() != new.displays.len()
            && let Some(mtm) = MainThreadMarker::new()
        {
            self.install(mtm);
        }
        let ivars = self.items.ivars();
        if let Some(control) = &*ivars.displays.borrow() {
            let same_count = control.segmentCount() == new.displays.len() as isize;
            if old.displays != new.displays && same_count {
                draw_displays(control, &new.displays);
            }
            control.setSelectedSegment(new.current as isize);
        }
        if let Some(sound) = &*ivars.sound.borrow() {
            let label = new.sound_label();
            sound.setImage(speaker(new.audio, label).as_deref());
            sound.setToolTip(Some(&ns(label)));
        }
    }
}

fn subtitle(face: &Face) -> String {
    face.stats
        .map_or(String::new(), |s| format!("{} ms", s.rtt_ms))
}

fn hide_toolbar_in_full_screen(window: &NSWindow) {
    type Options = NSApplicationPresentationOptions;
    type Method = extern "C-unwind" fn(&AnyObject, Sel, &NSWindow, Options) -> Options;

    extern "C-unwind" fn options(
        _: &AnyObject,
        _: Sel,
        _: &NSWindow,
        proposed: Options,
    ) -> Options {
        proposed | Options::FullScreen | Options::AutoHideMenuBar | Options::AutoHideToolbar
    }

    let Some(delegate) = window.delegate() else {
        return;
    };
    let delegate: &AnyObject = delegate.as_ref();
    let selector = sel!(window:willUseFullScreenPresentationOptions:);
    if let Some(method) = delegate.class().instance_method(selector) {
        unsafe { method.set_implementation(std::mem::transmute::<Method, Imp>(options)) };
    }
}
