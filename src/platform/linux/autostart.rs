use crate::config::home;
use crate::platform::this_program;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn desktop_file() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map_or_else(|| home().join(".config"), PathBuf::from)
        .join("autostart/eagle.desktop")
}

pub fn autostart() -> bool {
    desktop_file().exists()
}

pub fn set_autostart(on: bool) -> io::Result<()> {
    let path = desktop_file();
    if on {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, desktop_entry_for(&this_program()?))
    } else if path.exists() {
        fs::remove_file(path)
    } else {
        Ok(())
    }
}

fn desktop_entry_for(exe: &Path) -> String {
    let exe = quoted(&exe.to_string_lossy());
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Eagle\n\
         Comment=Control your computers over your tailnet\n\
         Comment[pt_BR]=Controle seus computadores pela sua tailnet\n\
         Exec={exe}\n\
         Icon=eagle\n\
         X-GNOME-Autostart-enabled=true\n"
    )
}

fn quoted(argument: &str) -> String {
    let mut out = String::from("\"");
    for c in argument.chars() {
        match c {
            '\\' => out.push_str(r"\\\\"),
            '"' | '`' | '$' => out.extend(['\\', '\\', c]),
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_path_makes_a_valid_entry() {
        let entry = desktop_entry_for(Path::new("/home/a b/eagle"));
        assert!(entry.starts_with("[Desktop Entry]\nType=Application\n"));
        assert!(entry.contains("\nExec=\"/home/a b/eagle\"\n"));
        assert_eq!(quoted(r#"/50%/$x"\"#), r#""/50%%/\\$x\\"\\\\""#);
    }
}
