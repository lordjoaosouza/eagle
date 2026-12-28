use super::open_path;
use crate::platform::Permission;
use objc2::{msg_send, sel};
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_core_graphics::{
    CGPreflightScreenCaptureAccess, CGRequestPostEventAccess, CGRequestScreenCaptureAccess,
};
use objc2_foundation::NSBundle;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::{fmt, io};

const PASTEBOARD_ALWAYS_ALLOWED: isize = 2;
const OPEN_ONCE_CLOSED: &str =
    r#"while /bin/kill -0 "$0" 2>/dev/null; do sleep 0.1; done; exec /usr/bin/open -n "$@""#;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

pub fn can_control() -> bool {
    unsafe { AXIsProcessTrusted() }
}

pub fn can_capture() -> bool {
    CGPreflightScreenCaptureAccess()
}

pub fn can_clipboard() -> bool {
    let board = NSPasteboard::generalPasteboard();
    let asks: bool = unsafe { msg_send![&*board, respondsToSelector: sel!(accessBehavior)] };
    if !asks {
        return true;
    }
    let behavior: isize = unsafe { msg_send![&*board, accessBehavior] };
    behavior == PASTEBOARD_ALWAYS_ALLOWED
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PermissionReport {
    screen: bool,
    control: bool,
}

impl PermissionReport {
    pub fn current() -> Self {
        PermissionReport {
            screen: can_capture(),
            control: can_control(),
        }
    }

    fn parse(text: &str) -> Self {
        let has = |word| text.split_whitespace().any(|w| w == word);
        PermissionReport {
            screen: has("screen=true"),
            control: has("control=true"),
        }
    }

    fn allows_more_than(self, other: Self) -> bool {
        (self.screen && !other.screen) || (self.control && !other.control)
    }
}

impl fmt::Display for PermissionReport {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "screen={} control={}", self.screen, self.control)
    }
}

pub fn must_reopen() -> bool {
    let mine = PermissionReport::current();
    if mine.screen && mine.control {
        return false;
    }
    std::env::current_exe()
        .and_then(|exe| Command::new(exe).arg("permissions").output())
        .is_ok_and(|out| {
            PermissionReport::parse(&String::from_utf8_lossy(&out.stdout)).allows_more_than(mine)
        })
}

pub fn reopen(arguments: &[&str]) -> io::Result<()> {
    let app = app_bundle().ok_or(io::ErrorKind::NotFound)?;
    Command::new("/bin/sh")
        .args(["-c", OPEN_ONCE_CLOSED])
        .arg(std::process::id().to_string())
        .arg(app)
        .arg("--args")
        .args(arguments)
        .process_group(0)
        .spawn()?;
    Ok(())
}

pub fn app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = exe.ancestors().nth(3)?;
    (app.extension()? == "app").then(|| app.to_path_buf())
}

pub fn request_permission(what: Permission) {
    let page = match what {
        Permission::Screen => {
            forget_old_answer("ScreenCapture", can_capture());
            if CGRequestScreenCaptureAccess() {
                return;
            }
            "Privacy_ScreenCapture"
        }
        Permission::Control => {
            forget_old_answer("Accessibility", can_control());
            if CGRequestPostEventAccess() && can_control() {
                return;
            }
            "Privacy_Accessibility"
        }
        Permission::Clipboard => {
            let _ =
                NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString });
            "Privacy_Pasteboard"
        }
    };
    open_path(&format!(
        "x-apple.systempreferences:com.apple.preference.security?{page}"
    ));
}

fn forget_old_answer(service: &str, is_allowed: bool) {
    if !is_allowed && let Some(id) = NSBundle::mainBundle().bundleIdentifier() {
        let _ = Command::new("/usr/bin/tccutil")
            .args(["reset", service, &id.to_string()])
            .output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_process_reports_what_this_one_cannot_see() {
        let (none, screen) = (
            PermissionReport::parse(""),
            PermissionReport::parse("screen=true control=false\n"),
        );
        assert_eq!(screen.to_string(), "screen=true control=false");
        assert!(screen.allows_more_than(none));
        assert!(!none.allows_more_than(screen));
        assert!(!screen.allows_more_than(screen));
    }
}
