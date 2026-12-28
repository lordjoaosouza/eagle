pub fn split(path: &str) -> Option<(&str, &str)> {
    let (folder, name) = path.trim_end_matches('/').rsplit_once('/')?;
    let folder = if folder.is_empty() { "/" } else { folder };
    (!name.is_empty()).then_some((folder, name))
}

pub fn name(path: &str) -> &str {
    split(path).map_or("", |(_, name)| name)
}

pub fn join(folder: &str, name: &str) -> String {
    format!("{}/{name}", folder.trim_end_matches('/'))
}

pub fn is_scratch(path: &str) -> bool {
    let name = name(path);
    name.starts_with("._") || matches!(name, ".DS_Store" | ".localized" | ".VolumeIcon.icns")
}

#[cfg(target_os = "macos")]
pub fn is_never_there(path: &str) -> bool {
    let name = name(path);
    name.starts_with(".metadata_never_index")
        || matches!(
            name,
            ".Spotlight-V100"
                | ".hidden"
                | ".ql_disablethumbnails"
                | "Contents"
                | ".TemporaryItems"
                | ".apdisk"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_and_name() {
        assert_eq!(split("/a"), Some(("/", "a")));
        assert_eq!(split("/a/b/"), Some(("/a", "b")));
        assert_eq!(split("/"), None);
        assert_eq!(join("/", "a"), "/a");
        assert_eq!(join("/a", "b"), "/a/b");
    }

    #[test]
    fn finder_files_stay_here() {
        assert!(is_scratch("/a/._b") && is_scratch("/.DS_Store"));
        assert!(!is_scratch("/a/.bashrc") && !is_scratch("/"));
    }
}
