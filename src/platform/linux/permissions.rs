use crate::platform::Permission;
use std::{fmt, io};

pub fn can_control() -> bool {
    true
}

pub fn can_capture() -> bool {
    true
}

pub fn can_clipboard() -> bool {
    true
}

pub fn must_reopen() -> bool {
    false
}

pub fn reopen(_: &[&str]) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

pub fn request_permission(_: Permission) {}

pub struct PermissionReport;

impl PermissionReport {
    pub fn current() -> Self {
        PermissionReport
    }
}

impl fmt::Display for PermissionReport {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "screen={} control={}", can_capture(), can_control())
    }
}
