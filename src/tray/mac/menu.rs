use super::Tray;
use crate::agent::{Action, Cmd, Item};
use crate::logos;
use crate::ui::appkit::{ns, template_image};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{AnyThread, MainThreadOnly, msg_send, sel};
use objc2_app_kit::{
    NSAttributedStringNSStringDrawing as _, NSColor, NSFont, NSFontAttributeName,
    NSForegroundColorAttributeName, NSMenu, NSMenuItem, NSMutableParagraphStyle,
    NSParagraphStyleAttributeName, NSTextAlignment, NSTextTab,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSDictionary, NSMutableAttributedString,
};

const LOGO: f64 = 20.0;
const AFTER_LOGO: f64 = 6.0;
const BETWEEN_COLUMNS: f64 = 32.0;
const CHECK: &str = "✓";
const ALWAYS_VISIBLE: isize = 1;

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Normal,
    Gray,
}

pub fn fill(menu: &NSMenu, items: Vec<Item>, target: &Tray) -> Vec<Cmd> {
    let mtm = target.mtm();
    let right_edge = right_edge(&items);
    let mut commands = vec![];
    menu.removeAllItems();
    for item in items {
        match item {
            Item::Line => menu.addItem(&NSMenuItem::separatorItem(mtm)),
            Item::Title { text } => {
                menu.addItem(&NSMenuItem::sectionHeaderWithTitle(&ns(&text), mtm));
            }
            Item::Action(action) => {
                let shown = show(&action, right_edge, target);
                shown.setTag(commands.len() as isize);
                commands.push(action.cmd);
                menu.addItem(&shown);
            }
        }
    }
    commands
}

fn show(action: &Action, right_edge: f64, target: &Tray) -> Retained<NSMenuItem> {
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(target.mtm()),
            &ns(&action.text),
            Some(sel!(choose:)),
            &ns(""),
        )
    };
    unsafe { item.setTarget(Some(target)) };
    item.setEnabled(action.enabled);
    if let Some(right) = right_side(action) {
        let title = two_columns(&action.text, right, right_edge - indent(action));
        item.setAttributedTitle(Some(&title));
    }
    if let Some(os) = action.icon {
        item.setImage(template_image(logos::png(os), LOGO).as_deref());
        if item.respondsToSelector(sel!(setPreferredImageVisibility:)) {
            let _: () = unsafe { msg_send![&*item, setPreferredImageVisibility: ALWAYS_VISIBLE] };
        }
    }
    item
}

fn right_side(action: &Action) -> Option<(&str, Tone)> {
    if action.detail.is_empty() {
        action.on.then_some((CHECK, Tone::Normal))
    } else {
        Some((&action.detail, Tone::Gray))
    }
}

fn indent(action: &Action) -> f64 {
    action.icon.map_or(0.0, |_| LOGO + AFTER_LOGO)
}

fn right_edge(items: &[Item]) -> f64 {
    let (mut widest_name, mut widest_detail) = (0f64, 0f64);
    for item in items {
        if let Item::Action(action) = item
            && let Some(right) = right_side(action)
        {
            let name = indent(action) + width((&action.text, Tone::Normal));
            widest_name = widest_name.max(name);
            widest_detail = widest_detail.max(width(right));
        }
    }
    widest_name + BETWEEN_COLUMNS + widest_detail
}

fn width(part: (&str, Tone)) -> f64 {
    styled(part, None).size().width
}

fn two_columns(left: &str, right: (&str, Tone), right_edge: f64) -> Retained<NSAttributedString> {
    let line = NSMutableAttributedString::new();
    let left = format!("{left}\t");
    for part in [(left.as_str(), Tone::Normal), right] {
        line.appendAttributedString(&styled(part, Some(right_edge)));
    }
    line.into_super()
}

fn styled((text, tone): (&str, Tone), right_edge: Option<f64>) -> Retained<NSAttributedString> {
    let mut keys: Vec<&NSAttributedStringKey> = vec![unsafe { NSFontAttributeName }];
    let mut values: Vec<Retained<AnyObject>> = vec![NSFont::menuFontOfSize(0.0).into()];
    if tone == Tone::Gray {
        keys.push(unsafe { NSForegroundColorAttributeName });
        values.push(NSColor::secondaryLabelColor().into());
    }
    if let Some(at) = right_edge {
        let stop = unsafe {
            NSTextTab::initWithTextAlignment_location_options(
                NSTextTab::alloc(),
                NSTextAlignment::Right,
                at,
                &NSDictionary::new(),
            )
        };
        let style = NSMutableParagraphStyle::new();
        style.setTabStops(Some(&NSArray::from_retained_slice(&[stop])));
        keys.push(unsafe { NSParagraphStyleAttributeName });
        values.push(style.into());
    }
    let values: Vec<&AnyObject> = values.iter().map(|v| &**v).collect();
    let attributes = NSDictionary::from_slices(&keys, &values);
    unsafe { NSAttributedString::new_with_attributes(&ns(text), &attributes) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(text: &str, detail: &str, on: bool) -> Item {
        Item::Action(Action {
            icon: None,
            text: text.into(),
            detail: detail.into(),
            on,
            enabled: true,
            cmd: Cmd::Window,
        })
    }

    #[test]
    fn the_right_column_fits_the_widest_row() {
        let alone = right_edge(&[action("Mac", "Ready", false)]);
        let with_longer = right_edge(&[
            action("Mac", "Ready", false),
            action("A much longer name", "", true),
        ]);
        assert!(alone > BETWEEN_COLUMNS);
        assert!(with_longer > alone);
        let without_details = right_edge(&[Item::Line, action("Quit", "", false)]);
        assert_eq!(without_details, BETWEEN_COLUMNS);
    }

    #[test]
    fn details_come_before_the_check() {
        let side = |item: Item| {
            let Item::Action(a) = item else { panic!() };
            right_side(&a).map(|(text, _)| text.to_string())
        };
        assert_eq!(side(action("a", "b", true)).as_deref(), Some("b"));
        assert_eq!(side(action("a", "", true)).as_deref(), Some(CHECK));
        assert_eq!(side(action("a", "", false)), None);
    }
}
