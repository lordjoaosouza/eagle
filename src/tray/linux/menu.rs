use crate::agent::{Action, Agent, Cmd, Item, Menu};
use crate::logos;
use crate::platform::{self, Pixels};
use crate::proto::Os;
use crate::ui::icons;
use ksni::blocking::Handle;
use ksni::menu::StandardItem;
use ksni::{Icon, MenuItem, ToolTip};
use std::sync::Arc;

const LOGO_ON_LIGHT: [u8; 3] = [0x2e, 0x34, 0x36];
const CHECK: &str = "ornament-check-symbolic";

pub struct Tray {
    agent: Arc<Agent>,
    lines: usize,
}

pub fn refresh(icon: &Handle<Tray>) {
    let new_lines = icon.update(|tray| {
        let lines = count_lines(&tray.content().items);
        (lines != tray.lines).then_some(lines)
    });
    if let Some(lines) = new_lines.flatten() {
        icon.update(|tray| tray.lines = lines);
    }
}

impl Tray {
    pub fn new(agent: Arc<Agent>) -> Self {
        let lines = count_lines(&Menu::from(&agent.snapshot()).items);
        Tray { agent, lines }
    }

    fn content(&self) -> Menu {
        Menu::from(&self.agent.snapshot())
    }

    fn run(&self, cmd: Cmd) {
        let _already_reported = self.agent.run(cmd);
    }
}

impl ksni::Tray for Tray {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "eagle".into()
    }

    fn title(&self) -> String {
        "Eagle".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let icon = if self.content().lit {
            icons::TRAY_ON
        } else {
            icons::TRAY_IDLE
        };
        icons::decode(icon).map(argb).into_iter().collect()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.content().title,
            ..Default::default()
        }
    }

    fn menu_about_to_show(&mut self) {
        self.agent.mark_as_looked_at();
        self.agent.refresh();
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        with_lines_in_place(self.content().items, self.lines)
            .map(show)
            .collect()
    }
}

fn count_lines(items: &[Item]) -> usize {
    items.iter().filter(|i| matches!(i, Item::Line)).count()
}

fn with_lines_in_place(items: Vec<Item>, shown: usize) -> impl Iterator<Item = Item> {
    let in_place = count_lines(&items) == shown;
    items
        .into_iter()
        .filter(move |i| in_place || !matches!(i, Item::Line))
}

fn show(item: Item) -> MenuItem<Tray> {
    match item {
        Item::Line => MenuItem::Separator,
        Item::Title { text } => StandardItem {
            label: without_mnemonics(&text),
            enabled: false,
            ..Default::default()
        }
        .into(),
        Item::Action(action) => StandardItem {
            label: without_mnemonics(&label(&action)),
            enabled: action.enabled,
            icon_name: if action.on {
                CHECK.into()
            } else {
                String::new()
            },
            icon_data: action.icon.map(logo).unwrap_or_default(),
            activate: Box::new(move |tray: &mut Tray, _| tray.run(action.cmd.clone())),
            ..Default::default()
        }
        .into(),
    }
}

fn label(action: &Action) -> String {
    let Action { text, detail, .. } = action;
    if detail.is_empty() {
        text.clone()
    } else {
        format!("{text}  ·  {detail}")
    }
}

fn without_mnemonics(label: &str) -> String {
    label.replace('_', "__")
}

fn argb(p: Pixels) -> Icon {
    let mut data = p.rgba;
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.rotate_right(1);
    }
    Icon {
        width: p.w as i32,
        height: p.h as i32,
        data,
    }
}

fn logo(os: Os) -> Vec<u8> {
    let png = logos::png(os);
    if platform::prefers_dark() != Some(false) {
        return png.into();
    }
    icons::decode(png)
        .and_then(|p| tinted(p, LOGO_ON_LIGHT))
        .unwrap_or_else(|| png.into())
}

fn tinted(mut p: Pixels, color: [u8; 3]) -> Option<Vec<u8>> {
    for [r, g, b, _] in p.rgba.as_chunks_mut::<4>().0 {
        [*r, *g, *b] = color;
    }
    let mut png = vec![];
    let mut encoder = png::Encoder::new(&mut png, p.w, p.h);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&p.rgba).ok()?;
    writer.finish().ok()?;
    Some(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        let action = |detail: &str| Action {
            icon: None,
            text: "my_pc".into(),
            detail: detail.into(),
            on: false,
            enabled: true,
            cmd: Cmd::Window,
        };
        assert_eq!(label(&action("")), "my_pc");
        assert_eq!(label(&action("Off")), "my_pc  ·  Off");
        assert_eq!(without_mnemonics("my_pc"), "my__pc");
    }

    #[test]
    fn lines_leave_the_menu_before_their_number_changes() {
        let menu = || {
            let title = |text: &str| Item::Title { text: text.into() };
            vec![title("a"), Item::Line, title("b"), Item::Line, title("c")]
        };
        let shown = |lines| {
            with_lines_in_place(menu(), lines)
                .map(|i| match i {
                    Item::Title { text } => text,
                    _ => "-".into(),
                })
                .collect::<String>()
        };
        assert_eq!(count_lines(&menu()), 2);
        assert_eq!(shown(2), "a-b-c");
        assert_eq!(shown(3), "abc");
    }

    #[test]
    fn icons_become_argb() {
        let icon = argb(Pixels {
            w: 1,
            h: 1,
            rgba: vec![1, 2, 3, 4],
        });
        assert_eq!(icon.data, [4, 1, 2, 3]);
    }

    #[test]
    fn logos_can_be_tinted() {
        let logo = icons::decode(logos::png(Os::Ubuntu)).unwrap();
        let alpha = |p: &Pixels| {
            p.rgba
                .iter()
                .skip(3)
                .step_by(4)
                .copied()
                .collect::<Vec<_>>()
        };
        let before = alpha(&logo);
        let dark = icons::decode(&tinted(logo, LOGO_ON_LIGHT).unwrap()).unwrap();
        assert_eq!(dark.rgba[..3], LOGO_ON_LIGHT);
        assert_eq!(alpha(&dark), before);
    }
}
