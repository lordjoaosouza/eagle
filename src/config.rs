use crate::proto::{NetworkCard, Os, Quality};
use crate::tailnet::Node;
use crate::{log, t};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const FILE: &str = "config.json";
const LOCK: &str = "config.lock";
const SET_ASIDE: &str = "config.json.unreadable";
const ONLY_THE_OWNER: u32 = 0o700;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub share: bool,
    pub blocked: BTreeSet<String>,
    pub allow_users: BTreeSet<String>,
    pub quality: Quality,
    pub audio: bool,
    pub smart_modifiers: bool,
    pub look_for_updates: bool,
    pub wake: BTreeMap<String, Vec<NetworkCard>>,
    pub known: BTreeMap<String, Os>,
    pub names: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            share: true,
            blocked: Default::default(),
            allow_users: Default::default(),
            quality: Default::default(),
            audio: true,
            smart_modifiers: true,
            look_for_updates: true,
            wake: Default::default(),
            known: Default::default(),
            names: Default::default(),
        }
    }
}

impl Config {
    fn closed() -> Self {
        Config {
            share: false,
            ..Default::default()
        }
    }

    pub fn name_of(&self, node: &Node) -> String {
        self.names
            .get(&node.id)
            .cloned()
            .unwrap_or_else(|| node.tailnet_name())
    }

    pub fn os_of(&self, node: &Node) -> Os {
        self.known
            .get(&node.id)
            .copied()
            .unwrap_or_else(|| node.os_guess())
    }
}

enum Stored {
    Missing,
    Valid(Config),
    Unreadable(io::Error),
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| "/".into(), PathBuf::from)
}

pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("EAGLE_HOME") {
        return d.into();
    }
    if cfg!(target_os = "macos") {
        return home().join("Library/Application Support/Eagle");
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map_or_else(|| home().join(".config"), PathBuf::from)
        .join("eagle")
}

pub fn ensure_dir() -> io::Result<PathBuf> {
    let d = dir();
    make_private(&d)?;
    Ok(d)
}

fn make_private(d: &Path) -> io::Result<()> {
    fs::create_dir_all(d)?;
    fs::set_permissions(d, Permissions::from_mode(ONLY_THE_OWNER))
}

pub fn is_first_run() -> bool {
    !dir().join(FILE).exists()
}

pub fn load() -> Config {
    load_from(&dir())
}

pub fn update(change: impl FnOnce(&mut Config)) -> io::Result<Config> {
    update_in(&dir(), change)
}

fn read(d: &Path) -> Stored {
    let parsed = fs::read(d.join(FILE)).and_then(|b| Ok(serde_json::from_slice(&b)?));
    match parsed {
        Ok(c) => Stored::Valid(c),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Stored::Missing,
        Err(e) => Stored::Unreadable(e),
    }
}

fn load_from(d: &Path) -> Config {
    match read(d) {
        Stored::Valid(c) => c,
        Stored::Missing => Config::default(),
        Stored::Unreadable(e) => {
            log::report(t!("configurações", "settings"), e);
            Config::closed()
        }
    }
}

fn update_in(d: &Path, change: impl FnOnce(&mut Config)) -> io::Result<Config> {
    make_private(d)?;
    let lock = File::create(d.join(LOCK))?;
    lock.lock()?;
    let (before, must_write) = match read(d) {
        Stored::Valid(c) => (c, false),
        Stored::Missing => (Config::default(), false),
        Stored::Unreadable(_) => {
            fs::rename(d.join(FILE), d.join(SET_ASIDE))?;
            (Config::closed(), true)
        }
    };
    let mut next = before.clone();
    change(&mut next);
    if must_write || next != before {
        let tmp = d.join(format!("{FILE}.{}", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(&next)?)?;
        fs::rename(tmp, d.join(FILE))?;
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp_dir;

    #[test]
    fn the_file_format_is_stable() {
        let json = r#"{"share":true,"blocked":["n1"],"allow_users":["ana@x"],"quality":"Auto","audio":true,"smart_modifiers":true,"look_for_updates":true,"wake":{"n1":[[[1,2,3,4,5,255],[10,0,0,255]]]},"known":{"n1":"PopOs"},"names":{"n1":"PC"}}"#;
        let c: Config = serde_json::from_str(json).unwrap();
        assert_eq!(c.known["n1"], Os::Pop);
        assert_eq!(c.wake["n1"][0].broadcast, [10, 0, 0, 255]);
        assert_eq!(serde_json::to_string(&c).unwrap(), json);
    }

    #[test]
    fn older_files_get_the_defaults() {
        let c: Config = serde_json::from_str(r#"{"blocked":["n1"]}"#).unwrap();
        assert!(c.share && c.audio && c.smart_modifiers && c.look_for_updates);
        assert!(c.blocked.contains("n1"));
    }

    #[test]
    fn a_missing_file_is_a_first_run() {
        let d = temp_dir("config-missing");
        assert_eq!(load_from(&d), Config::default());
        update_in(&d, |_| {}).unwrap();
        assert!(!d.join(FILE).exists(), "nothing changed, nothing written");
    }

    #[test]
    fn an_unreadable_file_lets_nobody_in() {
        let d = temp_dir("config-broken");
        fs::write(d.join(FILE), r#"{"blocked":["n1"],"#).unwrap();
        assert!(!load_from(&d).share);
        let next = update_in(&d, |c| c.audio = false).unwrap();
        assert!(!next.share && !next.audio);
        assert_eq!(load_from(&d), next);
        assert!(d.join(SET_ASIDE).exists(), "the old file is kept");
    }

    #[test]
    fn simultaneous_changes_are_all_kept() {
        let d = temp_dir("config-race");
        let writers: Vec<_> = (0..8)
            .map(|i| {
                let d = d.clone();
                std::thread::spawn(move || {
                    for j in 0..10 {
                        update_in(&d, |c| {
                            c.blocked.insert(format!("{i}-{j}"));
                        })
                        .unwrap();
                    }
                })
            })
            .collect();
        writers.into_iter().for_each(|w| w.join().unwrap());
        assert_eq!(load_from(&d).blocked.len(), 80);
    }
}
