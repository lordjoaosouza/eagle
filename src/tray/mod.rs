#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
mod system;

pub use system::{run, show_window};
