use crate::proto::Os;

macro_rules! logos {
    ($($os:pat => $name:literal),* $(,)?) => {
        pub fn name(os: Os) -> &'static str {
            match os { $($os => $name),* }
        }

        pub fn png(os: Os) -> &'static [u8] {
            match os { $($os => include_bytes!(concat!("../assets/os/", $name, ".png"))),* }
        }
    };
}

logos! {
    Os::Mac | Os::Ios => "apple",
    Os::Windows => "windows",
    Os::Android => "android",
    Os::Linux => "linux",
    Os::Ubuntu => "ubuntu",
    Os::HomeAssistant => "homeassistant",
    Os::Arch => "arch",
    Os::Debian => "debian",
    Os::Fedora => "fedora",
    Os::Mint => "mint",
    Os::Manjaro => "manjaro",
    Os::OpenSuse => "opensuse",
    Os::Pop => "popos",
    Os::Nix => "nixos",
}

pub fn host_name(os: Os) -> &'static str {
    match os {
        Os::Windows | Os::Android | Os::HomeAssistant => name(Os::Linux),
        os => name(os),
    }
}

#[cfg(target_os = "linux")]
pub fn host_svg(os: Os) -> &'static str {
    macro_rules! svg {
        ($($name:literal),*) => {
            match host_name(os) {
                $($name => include_str!(concat!("../assets/os/", $name, ".svg")),)*
                _ => include_str!("../assets/os/linux.svg"),
            }
        };
    }
    svg!(
        "apple", "ubuntu", "arch", "debian", "fedora", "mint", "manjaro", "opensuse", "popos",
        "nixos"
    )
}
