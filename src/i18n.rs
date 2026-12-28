use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::{fmt, io};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lang {
    Pt,
    En,
}

fn choose<'a>(preferred: impl IntoIterator<Item = &'a str>) -> Lang {
    let known = |locale: &str| {
        let language = locale.split(['-', '_', '.', '@']).next()?;
        match language.to_ascii_lowercase().as_str() {
            "pt" => Some(Lang::Pt),
            "en" => Some(Lang::En),
            _ => None,
        }
    };
    preferred.into_iter().find_map(known).unwrap_or(Lang::En)
}

pub fn pt() -> bool {
    static LANG: OnceLock<Lang> = OnceLock::new();
    *LANG.get_or_init(|| match std::env::var("EAGLE_LANG") {
        Ok(l) => choose([l.as_str()]),
        Err(_) => choose(system().iter().map(String::as_str)),
    }) == Lang::Pt
}

#[cfg(target_os = "macos")]
fn system() -> Vec<String> {
    objc2_foundation::NSLocale::preferredLanguages()
        .iter()
        .map(|l| l.to_string())
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn system() -> Vec<String> {
    from_env(|k| std::env::var(k).ok())
}

#[cfg(any(test, not(target_os = "macos")))]
fn from_env(get: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| get(k))
        .find(|v| !v.is_empty())
        .unwrap_or_default();
    if matches!(locale.split('.').next(), None | Some("" | "C" | "POSIX")) {
        return vec![];
    }
    let mut v: Vec<String> = get("LANGUAGE")
        .unwrap_or_default()
        .split(':')
        .filter(|s| !s.is_empty())
        .map(Into::into)
        .collect();
    v.push(locale);
    v
}

#[macro_export]
macro_rules! t {
    ($pt:expr, $en:expr) => {
        if $crate::i18n::pt() { $pt } else { $en }
    };
}

#[macro_export]
macro_rules! tf {
    ($pt:literal, $en:literal $(, $a:expr)* $(,)?) => {
        if $crate::i18n::pt() { format!($pt $(, $a)*) } else { format!($en $(, $a)*) }
    };
}

#[macro_export]
macro_rules! msg {
    ($pt:literal, $en:literal $(, $a:expr)* $(,)?) => {
        $crate::i18n::Msg { pt: format!($pt $(, $a)*), en: format!($en $(, $a)*) }
    };
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Msg {
    pub pt: String,
    pub en: String,
}

impl Msg {
    pub fn untranslated(text: impl fmt::Display) -> Self {
        msg!("{text}", "{text}")
    }
}

impl fmt::Display for Msg {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(if pt() { &self.pt } else { &self.en })
    }
}

impl std::error::Error for Msg {}

impl From<Msg> for io::Error {
    fn from(m: Msg) -> Self {
        io::Error::other(m)
    }
}

impl From<io::Error> for Msg {
    fn from(e: io::Error) -> Self {
        use io::ErrorKind::*;
        if let Some(m) = e.get_ref().and_then(|e| e.downcast_ref::<Msg>()) {
            return m.clone();
        }
        match e.kind() {
            NotFound => msg!(
                "Esse arquivo ou pasta não existe mais",
                "That file or folder no longer exists"
            ),
            PermissionDenied => msg!(
                "O sistema não permite o acesso a esse item",
                "The system does not allow access to that item"
            ),
            ConnectionRefused => msg!(
                "O Eagle não está aberto nesse computador",
                "Eagle is not open on that computer"
            ),
            StorageFull => msg!("O disco está cheio", "The disk is full"),
            ReadOnlyFilesystem => msg!("Esse disco não aceita gravação", "That disk is read-only"),
            Interrupted => msg!("Cancelado", "Canceled"),
            WouldBlock | TimedOut => msg!(
                "O outro computador demorou demais para responder",
                "The other computer took too long to answer"
            ),
            BrokenPipe | ConnectionReset | UnexpectedEof => msg!(
                "A conexão foi interrompida",
                "The connection was interrupted"
            ),
            _ => Msg::untranslated(e),
        }
    }
}

pub fn decimal(v: f64) -> String {
    let s = format!("{v:.1}");
    if pt() { s.replace('.', ",") } else { s }
}

pub fn file_size(bytes: u64) -> String {
    const STEP: f64 = 1000.0;
    if bytes < STEP as u64 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / STEP;
    let mut unit = "KB";
    for larger in ["MB", "GB", "TB"] {
        if value < STEP {
            break;
        }
        value /= STEP;
        unit = larger;
    }
    format!("{} {unit}", decimal(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_computer() {
        assert_eq!(choose(["pt-BR", "en-US"]), Lang::Pt);
        assert_eq!(choose(["en-BR", "pt-BR"]), Lang::En);
        assert_eq!(choose(["es-ES", "pt-PT", "en"]), Lang::Pt);
        assert_eq!(choose(["de-DE", "fr_FR.UTF-8"]), Lang::En);
        assert_eq!(choose([]), Lang::En);
    }

    #[test]
    fn linux_locales() {
        let lang = |vars: &[(&str, &str)]| {
            let l = from_env(|k| vars.iter().find(|v| v.0 == k).map(|v| v.1.to_string()));
            choose(l.iter().map(String::as_str))
        };
        assert_eq!(lang(&[("LANG", "pt_BR.UTF-8")]), Lang::Pt);
        assert_eq!(
            lang(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "pt_BR:en")]),
            Lang::Pt
        );
        assert_eq!(
            lang(&[("LANG", "pt_BR.UTF-8"), ("LC_ALL", "en_US.UTF-8")]),
            Lang::En
        );
        assert_eq!(lang(&[("LANG", "de_DE.UTF-8")]), Lang::En);
        assert_eq!(
            lang(&[("LANG", "C.UTF-8"), ("LANGUAGE", "pt_BR")]),
            Lang::En
        );
        assert_eq!(lang(&[]), Lang::En);
    }

    #[test]
    fn file_sizes() {
        let size = |bytes| file_size(bytes).replace(',', ".");
        assert_eq!(size(0), "0 B");
        assert_eq!(size(999), "999 B");
        assert_eq!(size(1_000), "1.0 KB");
        assert_eq!(size(2_500_000), "2.5 MB");
        assert_eq!(size(7_000_000_000_000_000), "7000.0 TB");
    }

    #[test]
    fn errors_keep_both_languages() {
        let m = msg!("disco {}", "disk {}", 7);
        let e: io::Error = m.clone().into();
        assert_eq!(Msg::from(e), m);
        assert_eq!(
            Msg::from(io::Error::from(io::ErrorKind::StorageFull)).en,
            "The disk is full"
        );
    }
}
