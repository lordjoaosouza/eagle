use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Os {
    Mac,
    Windows,
    Ios,
    Android,
    #[default]
    Linux,
    Ubuntu,
    HomeAssistant,
    Arch,
    Debian,
    Fedora,
    Mint,
    Manjaro,
    OpenSuse,
    #[serde(rename = "PopOs")]
    Pop,
    #[serde(rename = "NixOs")]
    Nix,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::Mac
        } else {
            Os::from_release(&std::fs::read_to_string("/etc/os-release").unwrap_or_default())
        }
    }

    fn from_release(text: &str) -> Os {
        let id = text
            .lines()
            .find_map(|l| l.strip_prefix("ID="))
            .unwrap_or("")
            .trim_matches(['"', '\'']);
        match id {
            "ubuntu" => Os::Ubuntu,
            "arch" => Os::Arch,
            "debian" => Os::Debian,
            "fedora" => Os::Fedora,
            "linuxmint" => Os::Mint,
            "manjaro" => Os::Manjaro,
            "pop" => Os::Pop,
            "nixos" => Os::Nix,
            _ if id.starts_with("opensuse") => Os::OpenSuse,
            _ => Os::Linux,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Os::Mac => "macOS",
            Os::Windows => "Windows",
            Os::Ios => "iOS",
            Os::Android => "Android",
            Os::Linux => "Linux",
            Os::Ubuntu => "Ubuntu",
            Os::HomeAssistant => "Home Assistant",
            Os::Arch => "Arch Linux",
            Os::Debian => "Debian",
            Os::Fedora => "Fedora",
            Os::Mint => "Linux Mint",
            Os::Manjaro => "Manjaro",
            Os::OpenSuse => "openSUSE",
            Os::Pop => "Pop!_OS",
            Os::Nix => "NixOS",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_distributions() {
        let ubuntu = "NAME=\"Ubuntu\"\nID=ubuntu\nID_LIKE=debian\n";
        assert_eq!(Os::from_release(ubuntu), Os::Ubuntu);
        assert_eq!(Os::from_release("NAME=\"Arch Linux\"\nID=arch\n"), Os::Arch);
        assert_eq!(
            Os::from_release("ID=\"opensuse-tumbleweed\"\n"),
            Os::OpenSuse
        );
        assert_eq!(Os::from_release("ID=gentoo\n"), Os::Linux);
    }
}
