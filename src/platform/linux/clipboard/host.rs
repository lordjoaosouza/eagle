use crate::i18n::Msg;
use crate::platform::Clipboard;
use crate::platform::imp::mutter::{Session, open_clipboard};
use crate::proto::{CLIP_MAX, ClipData};
use crate::{log, percent, t};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use zbus::{OwnedVariant, Variant};

const PLAIN_TEXT: &str = "text/plain;charset=utf-8";
const TEXTS: [&str; 5] = [PLAIN_TEXT, "text/plain", "UTF8_STRING", "STRING", "TEXT"];
const HTML: &str = "text/html";
const PNG: &str = "image/png";
const URI_LIST: &str = "text/uri-list";
const GNOME_FILES: &str = "x-special/gnome-copied-files";
const PASSWORD: &str = "x-kde-passwordManagerHint";
const READ_WITHIN: Duration = Duration::from_secs(2);
const BUFFER: usize = 64 << 10;
const COPIED_BEFORE_THIS_SESSION: Duration = Duration::from_millis(400);

type Offers = Vec<(&'static str, Arc<Vec<u8>>)>;

#[derive(Default)]
struct Selection {
    formats: Vec<String>,
    is_ours: bool,
    has_changed: bool,
    offers: Offers,
}

impl Selection {
    fn offered(&self, format: &str) -> Option<Arc<Vec<u8>>> {
        let is_text = TEXTS.contains(&format);
        let mut offers = self.offers.iter();
        let (_, data) =
            offers.find(|(name, _)| *name == format || (is_text && *name == PLAIN_TEXT))?;
        Some(data.clone())
    }
}

struct GnomeClipboard {
    session: Arc<Session>,
    selection: Arc<Mutex<Selection>>,
}

pub fn host_clipboard() -> Option<Box<dyn Clipboard>> {
    match open() {
        Ok(clipboard) => Some(Box::new(clipboard)),
        Err(e) => {
            log::report(t!("área de transferência", "clipboard"), e);
            None
        }
    }
}

fn open() -> Result<GnomeClipboard, Msg> {
    let session = Arc::new(open_clipboard()?);
    let selection = Arc::new(Mutex::new(Selection::default()));
    follow_changes(&session, selection.clone())?;
    answer_pastes(&session, selection.clone())?;
    let no_options: HashMap<&str, Variant> = HashMap::new();
    session.call("EnableClipboard", &(no_options,))?;
    Ok(GnomeClipboard { session, selection })
}

fn follow_changes(session: &Session, selection: Arc<Mutex<Selection>>) -> zbus::Result<()> {
    let changes = session.signals("SelectionOwnerChanged")?;
    let started = Instant::now();
    thread::spawn(move || {
        for change in changes {
            let Ok(about) = change.body().deserialize::<HashMap<String, OwnedVariant>>() else {
                continue;
            };
            let is_ours = about.get("session-is-owner");
            let formats = about.get("mime-types");
            let mut s = selection.lock().unwrap();
            s.is_ours = is_ours.is_some_and(|v| bool::try_from(v).unwrap_or(false));
            s.formats = formats.map(|v| texts_in(v)).unwrap_or_default();
            if !s.is_ours {
                s.offers.clear();
                s.has_changed = started.elapsed() > COPIED_BEFORE_THIS_SESSION;
            }
        }
    });
    Ok(())
}

fn answer_pastes(session: &Arc<Session>, selection: Arc<Mutex<Selection>>) -> zbus::Result<()> {
    let requests = session.signals("SelectionTransfer")?;
    let session = Arc::downgrade(session);
    thread::spawn(move || {
        for request in requests {
            let Ok((format, serial)) = request.body().deserialize::<(String, u32)>() else {
                continue;
            };
            let Some(session) = session.upgrade() else {
                return;
            };
            let data = selection.lock().unwrap().offered(&format);
            thread::spawn(move || {
                let sent = data.is_some_and(|d| write(&session, serial, &d).is_ok());
                let _ = session.call("SelectionWriteDone", &(serial, sent));
            });
        }
    });
    Ok(())
}

fn write(session: &Session, serial: u32, data: &[u8]) -> Result<(), Msg> {
    let answer = session.call("SelectionWrite", &(serial,))?;
    let pipe: zbus::OwnedFd = answer.body().deserialize()?;
    Ok(File::from(OwnedFd::from(pipe)).write_all(data)?)
}

fn texts_in(v: &Variant) -> Vec<String> {
    match v {
        Variant::Str(s) => vec![s.to_string()],
        Variant::Array(a) => a.iter().flat_map(texts_in).collect(),
        Variant::Structure(s) => s.fields().iter().flat_map(texts_in).collect(),
        Variant::Variant(v) => texts_in(v),
        _ => vec![],
    }
}

fn read_until_end(mut pipe: File) -> Option<Vec<u8>> {
    let deadline = Instant::now() + READ_WITHIN;
    let mut out = vec![];
    let mut buffer = vec![0u8; BUFFER];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let mut waiting = libc::pollfd {
            fd: pipe.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let is_ready = unsafe { libc::poll(&mut waiting, 1, left.as_millis() as i32) } > 0;
        if !is_ready {
            return None;
        }
        match pipe.read(&mut buffer) {
            Ok(0) => return Some(out),
            Ok(n) if out.len() + n <= CLIP_MAX => out.extend_from_slice(&buffer[..n]),
            _ => return None,
        }
    }
}

impl GnomeClipboard {
    fn read(&self, format: &str) -> Option<Vec<u8>> {
        let answer = self.session.call("SelectionRead", &(format,)).ok()?;
        let pipe: zbus::OwnedFd = answer.body().deserialize().ok()?;
        read_until_end(File::from(OwnedFd::from(pipe)))
    }

    fn read_text(&self, format: &str) -> Option<String> {
        let text = String::from_utf8(self.read(format)?).ok()?;
        (!text.is_empty()).then_some(text)
    }

    fn read_all(&self, formats: &[String]) -> Option<ClipData> {
        let has = |format: &str| formats.iter().any(|f| f == format);
        if has(PASSWORD) {
            return None;
        }
        if let Some(format) = [GNOME_FILES, URI_LIST].into_iter().find(|f| has(f)) {
            let files = paths_in(&self.read_text(format)?);
            if !files.is_empty() {
                return Some(ClipData {
                    files,
                    ..Default::default()
                });
            }
        }
        let text = TEXTS.iter().find(|f| has(f));
        let mut copied = ClipData {
            text: text.and_then(|f| self.read_text(f)),
            ..Default::default()
        };
        if has(HTML) {
            copied.html = self.read_text(HTML);
        }
        if copied.text.is_none() && has(PNG) {
            copied.png = self.read(PNG);
        }
        (!copied.is_empty()).then_some(copied)
    }
}

impl Clipboard for GnomeClipboard {
    fn poll(&mut self) -> Option<ClipData> {
        if self.session.is_closed() {
            return None;
        }
        let formats = {
            let mut s = self.selection.lock().unwrap();
            if !std::mem::take(&mut s.has_changed) || s.is_ours {
                return None;
            }
            s.formats.clone()
        };
        self.read_all(&formats)
    }

    fn set(&mut self, c: &ClipData) -> Result<(), Msg> {
        let offers = offers_for(c);
        let formats: Vec<&str> = offers
            .iter()
            .flat_map(|(name, _)| match *name {
                PLAIN_TEXT => TEXTS.to_vec(),
                other => vec![other],
            })
            .collect();
        {
            let mut s = self.selection.lock().unwrap();
            (s.offers, s.is_ours, s.has_changed) = (offers, true, false);
        }
        let options = HashMap::from([("mime-types", Variant::from(formats))]);
        self.session.call("SetSelection", &(options,))?;
        Ok(())
    }
}

fn offers_for(c: &ClipData) -> Offers {
    let mut offers = vec![];
    let mut offer = |format, data: Vec<u8>| offers.push((format, Arc::new(data)));
    if !c.files.is_empty() {
        let uris = c.files.iter();
        let uris: Vec<String> = uris
            .map(|path| format!("file://{}", percent::encode(path)))
            .collect();
        offer(GNOME_FILES, format!("copy\n{}", uris.join("\n")).into());
        offer(URI_LIST, format!("{}\r\n", uris.join("\r\n")).into());
    }
    if let Some(text) = &c.text {
        offer(PLAIN_TEXT, text.clone().into());
    }
    if let Some(html) = &c.html {
        offer(HTML, html.clone().into());
    }
    if let Some(png) = &c.png {
        offer(PNG, png.clone());
    }
    offers
}

fn paths_in(list: &str) -> Vec<String> {
    list.lines()
        .filter_map(|line| line.trim().strip_prefix("file://"))
        .map(percent::decode)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered(selection: &Selection, format: &str) -> Option<String> {
        let data = selection.offered(format)?;
        Some(String::from_utf8(data.to_vec()).unwrap())
    }

    #[test]
    fn files_are_offered_in_both_formats() {
        let files = ClipData {
            files: vec!["/a b".into(), "/ç".into()],
            ..Default::default()
        };
        let s = Selection {
            offers: offers_for(&files),
            ..Default::default()
        };
        let gnome = offered(&s, GNOME_FILES).unwrap();
        assert_eq!(gnome, "copy\nfile:///a%20b\nfile:///%C3%A7");
        let list = offered(&s, URI_LIST).unwrap();
        assert_eq!(list, "file:///a%20b\r\nfile:///%C3%A7\r\n");
        assert_eq!(paths_in(&gnome), files.files);
        assert_eq!(paths_in(&list), files.files);
        assert_eq!(offered(&s, "text/plain"), None);
    }

    #[test]
    fn text_answers_to_every_text_format() {
        let s = Selection {
            offers: offers_for(&ClipData {
                text: Some("oi".into()),
                html: Some("<b>oi</b>".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        for format in TEXTS {
            assert_eq!(offered(&s, format).as_deref(), Some("oi"));
        }
        assert_eq!(offered(&s, HTML).as_deref(), Some("<b>oi</b>"));
        assert_eq!(offered(&s, PNG), None);
    }

    #[test]
    fn formats_come_wrapped() {
        let wrapped = Variant::from((vec!["text/plain", "image/png"],));
        assert_eq!(texts_in(&wrapped), ["text/plain", "image/png"]);
    }
}
