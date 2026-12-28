use crate::i18n::Msg;
use crate::platform::Clipboard;
use crate::proto::{CLIP_MAX, ClipData};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard, NSPasteboardTypeFileURL,
    NSPasteboardTypeHTML, NSPasteboardTypePNG, NSPasteboardTypeString, NSPasteboardTypeTIFF,
    NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString, NSURL, ns_string};

const NOTHING_SEEN: isize = -1;

struct MacClipboard {
    last_seen: isize,
}

pub fn host_clipboard() -> Option<Box<dyn Clipboard>> {
    Some(Box::new(MacClipboard {
        last_seen: board().changeCount(),
    }))
}

pub fn viewer_clipboard() -> Option<Box<dyn Clipboard>> {
    Some(Box::new(MacClipboard {
        last_seen: NOTHING_SEEN,
    }))
}

impl Clipboard for MacClipboard {
    fn poll(&mut self) -> Option<ClipData> {
        autoreleasepool(|_| {
            let board = board();
            let count = board.changeCount();
            if count == self.last_seen {
                return None;
            }
            self.last_seen = count;
            Some(read(&board)).filter(|c| !c.is_empty() && c.size() <= CLIP_MAX)
        })
    }

    fn set(&mut self, c: &ClipData) -> Result<(), Msg> {
        autoreleasepool(|_| {
            let board = board();
            write(&board, c);
            self.last_seen = board.changeCount();
        });
        Ok(())
    }
}

fn board() -> Retained<NSPasteboard> {
    match std::env::var("EAGLE_PASTEBOARD") {
        Ok(name) => NSPasteboard::pasteboardWithName(&NSString::from_str(&name)),
        Err(_) => NSPasteboard::generalPasteboard(),
    }
}

fn read(board: &NSPasteboard) -> ClipData {
    let types = board.types().unwrap_or_default();
    let has = |t: &NSString| types.containsObject(t);
    let is_secret = has(ns_string!("org.nspasteboard.ConcealedType"))
        || has(ns_string!("org.nspasteboard.TransientType"));
    if is_secret {
        return ClipData::default();
    }
    let files = copied_files(board);
    if !files.is_empty() {
        return ClipData {
            files,
            ..Default::default()
        };
    }
    let string = |kind: &NSString| {
        let text = board.stringForType(kind)?.to_string();
        Some(text).filter(|t| !t.is_empty())
    };
    let text = string(unsafe { NSPasteboardTypeString });
    ClipData {
        html: string(unsafe { NSPasteboardTypeHTML }),
        png: if text.is_none() {
            copied_image(board)
        } else {
            None
        },
        text,
        files,
    }
}

fn copied_files(board: &NSPasteboard) -> Vec<String> {
    board
        .pasteboardItems()
        .unwrap_or_default()
        .iter()
        .filter_map(|item| {
            let url = item.stringForType(unsafe { NSPasteboardTypeFileURL })?;
            Some(NSURL::URLWithString(&url)?.path()?.to_string())
        })
        .collect()
}

fn copied_image(board: &NSPasteboard) -> Option<Vec<u8>> {
    if let Some(png) = board.dataForType(unsafe { NSPasteboardTypePNG }) {
        return Some(png.to_vec());
    }
    let tiff = board.dataForType(unsafe { NSPasteboardTypeTIFF })?;
    let image = NSBitmapImageRep::imageRepWithData(&tiff)?;
    let png = unsafe {
        image.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    Some(png?.to_vec())
}

fn write(board: &NSPasteboard, c: &ClipData) {
    board.clearContents();
    if !c.files.is_empty() {
        let urls: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = c
            .files
            .iter()
            .map(|f| NSURL::fileURLWithPath(&NSString::from_str(f)))
            .map(ProtocolObject::from_retained)
            .collect();
        board.writeObjects(&NSArray::from_retained_slice(&urls));
    }
    unsafe {
        if let Some(html) = &c.html {
            board.setString_forType(&NSString::from_str(html), NSPasteboardTypeHTML);
        }
        if let Some(text) = &c.text {
            board.setString_forType(&NSString::from_str(text), NSPasteboardTypeString);
        }
        if let Some(png) = &c.png {
            board.setData_forType(Some(&NSData::with_bytes(png)), NSPasteboardTypePNG);
        }
    }
}
