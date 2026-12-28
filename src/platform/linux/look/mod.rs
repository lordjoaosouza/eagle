mod icon_theme;

use super::mutter::session_bus;
use crate::platform::Pixels;
use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use zbus::{Connection, OwnedVariant, Variant, block_on};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PREFERS_DARK: u32 = 1;
const UBUNTU_ORANGE: [u8; 3] = [0xE9, 0x54, 0x20];
const USUAL_FONT: &str = "Ubuntu Sans 11";
const SYMBOL_PIXELS: u32 = 64;

fn portal_setting(key: &str) -> Option<OwnedVariant> {
    static BUS: OnceLock<Option<Connection>> = OnceLock::new();
    outside_the_tray_runtime(|| {
        let bus = BUS.get_or_init(|| session_bus().ok()).as_ref()?;
        let answer = block_on(bus.call_method(
            Some(PORTAL),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            "ReadOne",
            &("org.freedesktop.appearance", key),
        ));
        answer.ok()?.body().deserialize().ok()
    })
}

fn outside_the_tray_runtime<T: Send>(ask: impl FnOnce() -> Option<T> + Send) -> Option<T> {
    thread::scope(|s| s.spawn(ask).join()).ok()?
}

fn interface_setting(key: &str) -> Option<String> {
    let out = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", key])
        .output()
        .ok()?;
    let value = String::from_utf8(out.stdout).ok()?;
    let value = value.trim().trim_matches('\'');
    (!value.is_empty()).then(|| value.to_string())
}

pub fn prefers_dark() -> Option<bool> {
    let scheme = u32::try_from(portal_setting("color-scheme")?).ok()?;
    Some(scheme == PREFERS_DARK)
}

pub fn accent() -> [u8; 3] {
    let chosen = portal_setting("accent-color");
    chosen.and_then(|v| color_in(&v)).unwrap_or(UBUNTU_ORANGE)
}

fn color_in(v: &Variant) -> Option<[u8; 3]> {
    let Variant::Structure(channels) = v else {
        return None;
    };
    let channels = channels.fields().iter().map(|c| {
        let c = f64::try_from(c).ok()?;
        (0.0..=1.0).contains(&c).then(|| (c * 255.0).round() as u8)
    });
    channels.collect::<Option<Vec<u8>>>()?.try_into().ok()
}

pub fn font() -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    let chosen = interface_setting("font-name").unwrap_or_else(|| USUAL_FONT.into());
    let family = without_size(&chosen);
    let regular = font_file(family)?;
    let bold = font_file(&format!("{family}:bold")).filter(|b| *b != regular);
    let bold = bold.and_then(|b| std::fs::read(b).ok());
    Some((std::fs::read(regular).ok()?, bold))
}

fn without_size(font: &str) -> &str {
    match font.rsplit_once(' ') {
        Some((family, size)) if size.parse::<f32>().is_ok() => family,
        _ => font,
    }
}

fn font_file(pattern: &str) -> Option<String> {
    let out = Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    let file = String::from_utf8(out.stdout).ok()?;
    (!file.is_empty()).then_some(file)
}

pub fn symbol(name: &str) -> Option<Pixels> {
    let mut icon = icon_theme::load(&icon_theme::find(name)?, SYMBOL_PIXELS)?;
    for [r, g, b, _] in icon.rgba.as_chunks_mut::<4>().0 {
        (*r, *g, *b) = (255, 255, 255);
    }
    Some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::poll_fn;
    use std::os::unix::net::UnixStream;
    use std::pin::pin;
    use std::task::Poll;
    use zbus::connection::Builder;

    #[test]
    fn the_tray_can_ask_for_the_look_while_it_runs() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        let mut runtime_work = pin!(Builder::unix_stream(ours).build());
        let mut is_running = false;
        block_on(poll_fn(|cx| {
            if is_running {
                prefers_dark();
                return Poll::Ready(());
            }
            is_running = runtime_work.as_mut().poll(cx).is_pending();
            cx.waker().wake_by_ref();
            Poll::Pending
        }));
    }

    #[test]
    fn reads_the_accent_color() {
        let color = |r: f64, g: f64, b: f64| color_in(&Variant::from((r, g, b)));
        assert_eq!(color(0.0, 0.5, 1.0), Some([0, 128, 255]));
        assert_eq!(color(-1.0, -1.0, -1.0), None, "no preference");
        assert_eq!(color_in(&Variant::from("red")), None);
        assert_eq!(color_in(&Variant::from((0.1f64,))), None);
    }

    #[test]
    fn the_last_word_of_a_font_is_its_size() {
        assert_eq!(without_size("Adwaita Sans 11"), "Adwaita Sans");
        assert_eq!(without_size("Ubuntu Sans"), "Ubuntu Sans");
        assert_eq!(without_size("Cantarell"), "Cantarell");
    }
}
