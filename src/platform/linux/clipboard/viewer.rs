use super::image::{from_png, to_png};
use super::with_png;
use crate::i18n::Msg;
use crate::platform::Clipboard;
use crate::proto::{CLIP_MAX, ClipData};
use crate::{log, msg, t};
use std::time::{Duration, Instant};

const READ_IMAGES_EVERY: Duration = Duration::from_secs(3);

struct DesktopClipboard {
    board: arboard::Clipboard,
    last: u64,
    image_read_at: Option<Instant>,
}

pub fn viewer_clipboard() -> Option<Box<dyn Clipboard>> {
    match arboard::Clipboard::new() {
        Ok(board) => Some(Box::new(DesktopClipboard {
            board,
            last: 0,
            image_read_at: None,
        })),
        Err(e) => {
            log::report(t!("área de transferência", "clipboard"), e);
            None
        }
    }
}

impl DesktopClipboard {
    fn read(&mut self) -> Option<ClipData> {
        if let Ok(files) = self.board.get().file_list()
            && !files.is_empty()
        {
            let paths = files.iter().map(|p| p.to_string_lossy().into_owned());
            return Some(ClipData {
                files: paths.collect(),
                ..Default::default()
            });
        }
        if let Ok(text) = self.board.get_text()
            && !text.is_empty()
        {
            return Some(ClipData {
                text: Some(text),
                html: self.board.get().html().ok(),
                ..Default::default()
            });
        }
        let is_too_soon = |at: Instant| at.elapsed() <= READ_IMAGES_EVERY;
        if self.image_read_at.is_some_and(is_too_soon) {
            return None;
        }
        self.read_image().map(with_png)
    }

    fn read_image(&mut self) -> Option<Vec<u8>> {
        self.image_read_at = Some(Instant::now());
        to_png(&self.board.get_image().ok()?)
    }
}

impl Clipboard for DesktopClipboard {
    fn poll(&mut self) -> Option<ClipData> {
        let copied = self.read().filter(|c| c.size() <= CLIP_MAX)?;
        let fingerprint = copied.fingerprint();
        if fingerprint == self.last {
            return None;
        }
        self.last = fingerprint;
        Some(copied)
    }

    fn set(&mut self, c: &ClipData) -> Result<(), Msg> {
        self.last = c.fingerprint();
        let result = if !c.files.is_empty() {
            self.board.set().file_list(&c.files)
        } else if let Some(html) = &c.html {
            self.board.set().html(html.as_str(), c.text.as_deref())
        } else if let Some(text) = &c.text {
            self.board.set_text(text.as_str())
        } else if let Some(png) = &c.png {
            let image = from_png(png).ok_or_else(|| msg!("Imagem inválida", "Invalid image"))?;
            let result = self.board.set_image(image);
            let as_read_back = self.read_image().map(with_png);
            self.last = as_read_back.map_or(0, |c| c.fingerprint());
            result
        } else {
            Ok(())
        };
        result.map_err(Msg::untranslated)
    }
}
