use crate::config::home;
use crate::proto::Dest;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};
use std::{env, fs, io};

const CAN_STILL_BE_PASTED: Duration = Duration::from_hours(3 * 24);

pub fn downloads() -> PathBuf {
    env::var_os("EAGLE_DOWNLOADS")
        .map(PathBuf::from)
        .or_else(localized_downloads)
        .unwrap_or_else(|| home().join("Downloads"))
}

#[cfg(target_os = "macos")]
fn localized_downloads() -> Option<PathBuf> {
    None
}

#[cfg(target_os = "linux")]
fn localized_downloads() -> Option<PathBuf> {
    let dirs = fs::read_to_string(home().join(".config/user-dirs.dirs")).ok()?;
    downloads_in(&dirs).filter(|d| d.is_dir())
}

#[cfg(target_os = "linux")]
fn downloads_in(user_dirs: &str) -> Option<PathBuf> {
    let value = user_dirs
        .lines()
        .find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR=\""))?
        .trim_end_matches('"');
    Some(match value.strip_prefix("$HOME/") {
        Some(rest) => home().join(rest),
        None => PathBuf::from(value),
    })
}

pub fn staging() -> PathBuf {
    if cfg!(target_os = "macos") {
        home().join("Library/Caches/Eagle/clipboard")
    } else {
        home().join(".cache/eagle/clipboard")
    }
}

pub fn is_staged(path: &Path) -> bool {
    path.starts_with(staging()) && path.components().all(|c| c != Component::ParentDir)
}

pub fn forget_old_copies() {
    let Ok(dir) = fs::read_dir(staging()) else {
        return;
    };
    for entry in dir.flatten() {
        let modified = entry.metadata().and_then(|m| m.modified());
        let is_old = modified.is_ok_and(|t| t.elapsed().is_ok_and(|age| age > CAN_STILL_BE_PASTED));
        if is_old {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

pub fn destination(dest: &Dest) -> io::Result<PathBuf> {
    let dir = match dest {
        Dest::Downloads => downloads(),
        Dest::Clipboard => {
            let stamp = UNIX_EPOCH.elapsed().unwrap_or_default().as_micros();
            staging().join(stamp.to_string())
        }
    };
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_received_files_are_staged() {
        assert!(is_staged(&staging().join("1/a..b.txt")));
        assert!(!is_staged(&staging().join("../../secret")));
        assert!(!is_staged(Path::new("/etc/passwd")));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn follows_the_localized_name() {
        let dirs = "XDG_DESKTOP_DIR=\"$HOME/Mesa\"\nXDG_DOWNLOAD_DIR=\"$HOME/Transferências\"\n";
        assert_eq!(downloads_in(dirs), Some(home().join("Transferências")));
        let absolute = "XDG_DOWNLOAD_DIR=\"/data/in\"";
        assert_eq!(downloads_in(absolute), Some("/data/in".into()));
        assert_eq!(downloads_in(""), None);
    }
}
