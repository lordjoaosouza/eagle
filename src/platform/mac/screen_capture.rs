use super::{SendCf, can_capture};
use crate::i18n::Msg;
use crate::msg;
use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{SCContentFilter, SCDisplay, SCShareableContent, SCStream};
use std::sync::mpsc::channel;
use std::time::Duration;

const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);

pub fn system_message(e: &NSError) -> Msg {
    let text = e.localizedDescription();
    msg!("{text}", "{text}")
}

pub fn shareable_displays() -> Result<Retained<NSArray<SCDisplay>>, Msg> {
    if !can_capture() {
        return Err(msg!(
            "Esse Mac ainda não permite a gravação de tela. Ative em Ajustes do Sistema > Privacidade e Segurança > Gravação de Tela.",
            "That Mac does not allow screen recording yet. Turn it on in System Settings > Privacy & Security > Screen Recording."
        ));
    }
    let (tx, rx) = channel();
    let block = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        let _ = tx.send(SendCf(unsafe { Retained::retain(content) }));
    });
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&block) };
    let content = rx
        .recv_timeout(ANSWER_TIMEOUT)
        .ok()
        .and_then(|c| c.0)
        .ok_or_else(|| {
            msg!(
                "O macOS não liberou a captura da tela",
                "macOS did not allow the screen to be captured"
            )
        })?;
    Ok(unsafe { content.displays() })
}

pub fn whole_display(display: &SCDisplay) -> Retained<SCContentFilter> {
    unsafe {
        SCContentFilter::initWithDisplay_excludingWindows(
            SCContentFilter::alloc(),
            display,
            &NSArray::new(),
        )
    }
}

pub fn begin(stream: &SCStream) -> Result<(), Msg> {
    let (tx, rx) = channel();
    let block = RcBlock::new(move |e: *mut NSError| {
        let _ = tx.send(unsafe { e.as_ref() }.map(|e| e.localizedDescription().to_string()));
    });
    unsafe { stream.startCaptureWithCompletionHandler(Some(&block)) };
    match rx.recv_timeout(ANSWER_TIMEOUT) {
        Ok(None) => Ok(()),
        Ok(Some(e)) => Err(msg!(
            "A captura não começou: {e}",
            "The capture did not start: {e}"
        )),
        Err(_) => Err(msg!(
            "A captura não respondeu",
            "The capture did not answer"
        )),
    }
}
