use crate::logos;
use crate::proto::Os;
use crate::ui::appkit::{ns, template_image};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBox, NSBoxType, NSColor, NSFont, NSImageView, NSLayoutAttribute,
    NSLayoutConstraintOrientation, NSLineBreakMode, NSStackView, NSTextField, NSTitlePosition,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::NSEdgeInsets;

const TITLE_SIZE: f64 = 13.0;
const DETAIL_SIZE: f64 = 11.0;
const LOGO_SIZE: f64 = 24.0;
const LOGO_COLUMN: f64 = 26.0;
const AFTER_LOGO: f64 = 12.0;
const ROW_SIDE: f64 = 14.0;
const ROW_MARGINS: NSEdgeInsets = NSEdgeInsets {
    top: 10.0,
    left: ROW_SIDE,
    bottom: 10.0,
    right: ROW_SIDE,
};
const CARD_RADIUS: f64 = 12.0;
const SMALLEST_GAP: f64 = 4.0;
const STRETCHES_FIRST: f32 = 1.0;
const SHRINKS_FIRST: f32 = 200.0;
const LONG_TEXT: usize = 48;

pub struct Logo {
    pub os: Os,
    pub is_connected: bool,
}

pub struct Row<'a> {
    pub logo: Option<Logo>,
    pub title: &'a str,
    pub detail: &'a str,
    pub is_dim: bool,
    pub controls: Vec<Retained<NSView>>,
}

impl<'a> Row<'a> {
    pub fn new(title: &'a str) -> Self {
        Row {
            logo: None,
            title,
            detail: "",
            is_dim: false,
            controls: vec![],
        }
    }

    pub fn build(self, mtm: MainThreadMarker) -> Retained<NSView> {
        let row = NSStackView::new(mtm);
        row.setSpacing(8.0);
        row.setEdgeInsets(ROW_MARGINS);
        if let Some(logo) = &self.logo {
            let image = logo.build(self.is_dim, mtm);
            row.addArrangedSubview(&image);
            row.setCustomSpacing_afterView(AFTER_LOGO, &image);
        }
        row.addArrangedSubview(&self.texts(mtm));
        row.addArrangedSubview(&stretching_gap(mtm));
        for control in &self.controls {
            row.addArrangedSubview(control);
        }
        Retained::into_super(row)
    }

    fn texts(&self, mtm: MainThreadMarker) -> Retained<NSStackView> {
        let texts = NSStackView::new(mtm);
        texts.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        texts.setAlignment(NSLayoutAttribute::Leading);
        texts.setSpacing(1.0);
        texts.setHuggingPriority_forOrientation(
            STRETCHES_FIRST,
            NSLayoutConstraintOrientation::Horizontal,
        );
        texts.setContentCompressionResistancePriority_forOrientation(
            SHRINKS_FIRST,
            NSLayoutConstraintOrientation::Horizontal,
        );
        let title_color = if self.is_dim {
            NSColor::secondaryLabelColor()
        } else {
            NSColor::labelColor()
        };
        let title_font = NSFont::systemFontOfSize(TITLE_SIZE);
        texts.addArrangedSubview(&label(self.title, &title_font, &title_color, mtm));
        if !self.detail.is_empty() {
            let detail_color = if self.logo.as_ref().is_some_and(|l| l.is_connected) {
                NSColor::systemOrangeColor()
            } else {
                NSColor::secondaryLabelColor()
            };
            let detail_font = NSFont::systemFontOfSize(DETAIL_SIZE);
            texts.addArrangedSubview(&label(self.detail, &detail_font, &detail_color, mtm));
        }
        texts
    }
}

impl Logo {
    fn build(&self, is_dim: bool, mtm: MainThreadMarker) -> Retained<NSImageView> {
        let view = NSImageView::new(mtm);
        view.setImage(template_image(logos::png(self.os), LOGO_SIZE).as_deref());
        let tint = if self.is_connected {
            NSColor::systemOrangeColor()
        } else if is_dim {
            NSColor::secondaryLabelColor()
        } else {
            NSColor::labelColor()
        };
        view.setContentTintColor(Some(&tint));
        view.widthAnchor()
            .constraintEqualToConstant(LOGO_COLUMN)
            .setActive(true);
        view
    }
}

fn stretching_gap(mtm: MainThreadMarker) -> Retained<NSView> {
    let gap = NSView::new(mtm);
    gap.setContentHuggingPriority_forOrientation(
        STRETCHES_FIRST,
        NSLayoutConstraintOrientation::Horizontal,
    );
    gap.widthAnchor()
        .constraintGreaterThanOrEqualToConstant(SMALLEST_GAP)
        .setActive(true);
    gap
}

pub fn paragraph(text: &str, width: f64, mtm: MainThreadMarker) -> Retained<NSView> {
    let font = NSFont::systemFontOfSize(TITLE_SIZE);
    let text = NSTextField::wrappingLabelWithString(&ns(text), mtm);
    text.setSelectable(false);
    text.setFont(Some(&font));
    text.setTextColor(Some(&NSColor::secondaryLabelColor()));
    text.setPreferredMaxLayoutWidth(width - 2.0 * ROW_SIDE);
    let row = NSStackView::new(mtm);
    row.setEdgeInsets(ROW_MARGINS);
    row.addArrangedSubview(&text);
    Retained::into_super(row)
}

pub fn heading(text: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let font = NSFont::boldSystemFontOfSize(TITLE_SIZE);
    label(text, &font, &NSColor::secondaryLabelColor(), mtm)
}

fn label(
    text: &str,
    font: &NSFont,
    color: &NSColor,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&ns(text), mtm);
    label.setFont(Some(font));
    label.setTextColor(Some(color));
    label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    label.setContentCompressionResistancePriority_forOrientation(
        SHRINKS_FIRST,
        NSLayoutConstraintOrientation::Horizontal,
    );
    if text.len() > LONG_TEXT {
        label.setToolTip(Some(&ns(text)));
    }
    label
}

pub fn separated(rows: &[Retained<NSView>], mtm: MainThreadMarker) -> Retained<NSView> {
    let list = NSStackView::new(mtm);
    list.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    list.setSpacing(0.0);
    list.setAlignment(NSLayoutAttribute::Leading);
    list.setTranslatesAutoresizingMaskIntoConstraints(false);
    for (n, row) in rows.iter().enumerate() {
        if n > 0 {
            add_separator(&list, mtm);
        }
        list.addArrangedSubview(row);
        row.widthAnchor()
            .constraintEqualToAnchor(&list.widthAnchor())
            .setActive(true);
    }
    let background = NSBox::new(mtm);
    background.setBoxType(NSBoxType::Custom);
    background.setTitlePosition(NSTitlePosition::NoTitle);
    background.setCornerRadius(CARD_RADIUS);
    background.setBorderWidth(0.0);
    background.setFillColor(&NSColor::quaternarySystemFillColor());
    background.setTranslatesAutoresizingMaskIntoConstraints(false);
    let card = NSView::new(mtm);
    card.setTranslatesAutoresizingMaskIntoConstraints(false);
    for view in [&*background as &NSView, &list] {
        card.addSubview(view);
        pin(view, &card);
    }
    card
}

fn add_separator(list: &NSStackView, mtm: MainThreadMarker) {
    let line = NSBox::new(mtm);
    line.setBoxType(NSBoxType::Separator);
    list.addArrangedSubview(&line);
    line.leadingAnchor()
        .constraintEqualToAnchor_constant(&list.leadingAnchor(), ROW_SIDE)
        .setActive(true);
    line.trailingAnchor()
        .constraintEqualToAnchor_constant(&list.trailingAnchor(), -ROW_SIDE)
        .setActive(true);
}

pub fn pin(view: &NSView, to: &NSView) {
    for constraint in [
        view.topAnchor().constraintEqualToAnchor(&to.topAnchor()),
        view.bottomAnchor()
            .constraintEqualToAnchor(&to.bottomAnchor()),
        view.leadingAnchor()
            .constraintEqualToAnchor(&to.leadingAnchor()),
        view.trailingAnchor()
            .constraintEqualToAnchor(&to.trailingAnchor()),
    ] {
        constraint.setActive(true);
    }
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "EagleTopDownView"]
    #[ivars = ()]
    pub struct TopDownView;

    impl TopDownView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl TopDownView {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}
