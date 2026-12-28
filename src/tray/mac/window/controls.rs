use super::MainWindow;
use super::content::Act;
use crate::ui::appkit::{has_glass, ns, state, symbol};
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadOnly, sel};
use objc2_app_kit::{
    NSBezelStyle, NSButton, NSCellImagePosition, NSColor, NSControlBorderShape, NSControlSize,
    NSSwitch, NSView,
};

const ICON_BUTTON: (f64, f64) = (38.0, 26.0);

impl MainWindow {
    pub(super) fn button(&self, text: &str, act: Act) -> Retained<NSView> {
        self.plain_button(text, act).into_super().into_super()
    }

    pub(super) fn main_button(&self, text: &str, act: Act) -> Retained<NSView> {
        let button = self.plain_button(text, act);
        button.setBezelColor(Some(&NSColor::controlAccentColor()));
        button.into_super().into_super()
    }

    pub(super) fn icon_button(&self, icon: &str, about: &str, act: Act) -> Retained<NSView> {
        let button = self.plain_button("", act);
        button.setImage(symbol(icon, about).as_deref());
        button.setImagePosition(NSCellImagePosition::ImageOnly);
        button.setToolTip(Some(&ns(about)));
        let (width, height) = ICON_BUTTON;
        for (side, length) in [
            (button.widthAnchor(), width),
            (button.heightAnchor(), height),
        ] {
            side.constraintEqualToConstant(length).setActive(true);
        }
        button.into_super().into_super()
    }

    pub(super) fn switch(&self, is_on: bool, act: Act) -> Retained<NSView> {
        let switch = NSSwitch::new(self.mtm());
        switch.setState(state(is_on));
        switch.setControlSize(NSControlSize::Small);
        unsafe {
            switch.setTarget(Some(self));
            switch.setAction(Some(sel!(act:)));
        }
        switch.setTag(self.remember(act));
        switch.into_super().into_super()
    }

    fn plain_button(&self, text: &str, act: Act) -> Retained<NSButton> {
        let button = unsafe {
            NSButton::buttonWithTitle_target_action(
                &ns(text),
                Some(self),
                Some(sel!(act:)),
                self.mtm(),
            )
        };
        button.setTag(self.remember(act));
        if has_glass() {
            button.setBezelStyle(NSBezelStyle::Glass);
            button.setBorderShape(NSControlBorderShape::Capsule);
        } else {
            button.setBezelStyle(NSBezelStyle::Push);
        }
        button
    }

    fn remember(&self, act: Act) -> isize {
        let mut acts = self.ivars().acts.borrow_mut();
        acts.push(act);
        acts.len() as isize - 1
    }
}
