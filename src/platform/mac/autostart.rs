use crate::config::home;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn launch_agent() -> PathBuf {
    home().join("Library/LaunchAgents/dev.eagle.app.plist")
}

pub fn autostart() -> bool {
    launch_agent().exists()
}

pub fn set_autostart(on: bool) -> io::Result<()> {
    let path = launch_agent();
    if on {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, launch_agent_for(&env::current_exe()?))
    } else if path.exists() {
        fs::remove_file(path)
    } else {
        Ok(())
    }
}

fn launch_agent_for(exe: &Path) -> String {
    let exe = exe
        .to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>dev.eagle.app</string>
<key>ProgramArguments</key><array><string>{exe}</string></array>
<key>RunAtLoad</key><true/>
<key>LimitLoadToSessionType</key><string>Aqua</string>
</dict></plist>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_path_makes_valid_xml() {
        let plist = launch_agent_for(Path::new("/A & B/<x>/eagle"));
        assert!(plist.contains("<string>/A &amp; B/&lt;x>/eagle</string>"));
        assert!(plist.starts_with("<?xml") && plist.ends_with("</plist>\n"));
    }
}
