mod host;
mod image;
mod viewer;

pub use host::host_clipboard;
pub use viewer::viewer_clipboard;

use crate::proto::ClipData;

fn with_png(png: Vec<u8>) -> ClipData {
    ClipData {
        png: Some(png),
        ..Default::default()
    }
}
