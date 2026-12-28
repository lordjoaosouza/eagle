use super::virtual_display;
use crate::i18n::Msg;
use crate::proto::Display;
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_core_graphics::{CGDisplayBounds, CGDisplayIsMain, CGGetActiveDisplayList};
use objc2_foundation::{NSNumber, ns_string};
use std::collections::HashMap;

const MOST_DISPLAYS: usize = 16;

pub fn displays() -> Result<Vec<Display>, Msg> {
    let mut ids = [0u32; MOST_DISPLAYS];
    let mut count = 0;
    unsafe { CGGetActiveDisplayList(MOST_DISPLAYS as u32, ids.as_mut_ptr(), &mut count) };
    let names = screen_names();
    let virtual_id = virtual_display::current_id();
    Ok(ids[..count as usize]
        .iter()
        .map(|&id| {
            let bounds = CGDisplayBounds(id);
            Display {
                id: id.to_string(),
                name: names.get(&id).cloned().unwrap_or_else(|| "Display".into()),
                x: bounds.origin.x as i32,
                y: bounds.origin.y as i32,
                w: bounds.size.width as u32,
                h: bounds.size.height as u32,
                primary: CGDisplayIsMain(id),
                virt: Some(id) == virtual_id,
            }
        })
        .collect())
}

fn screen_names() -> HashMap<u32, String> {
    let mtm = unsafe { MainThreadMarker::new_unchecked() };
    NSScreen::screens(mtm)
        .iter()
        .filter_map(|s| {
            let number = s
                .deviceDescription()
                .objectForKey(ns_string!("NSScreenNumber"))?
                .downcast::<NSNumber>()
                .ok()?;
            Some((number.unsignedIntValue(), s.localizedName().to_string()))
        })
        .collect()
}
