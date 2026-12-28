mod download;
mod release;

use crate::config::{self, Config};
use crate::i18n::Msg;
use crate::platform::{self, Package};
use crate::{log, msg, t};
use release::{Release, Version};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime};
use std::{fs, io, thread};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const LOOK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const SEE_IF_IT_IS_TIME: Duration = Duration::from_secs(60 * 60);
const FOLDER: &str = "update";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Update {
    #[default]
    NotLooked,
    FromSource,
    Looking,
    Newest,
    Available(String),
    Installing(String),
    Failed(Msg),
}

impl Update {
    fn is_busy(&self) -> bool {
        matches!(self, Update::Looking | Update::Installing(_))
    }
}

pub struct Updates {
    cfg: Arc<RwLock<Config>>,
    now: Mutex<Update>,
    found: Mutex<Option<Release>>,
    on_change: Box<dyn Fn() + Send + Sync>,
    restart: Box<dyn Fn() + Send + Sync>,
}

impl Updates {
    pub fn new(
        cfg: Arc<RwLock<Config>>,
        on_change: Box<dyn Fn() + Send + Sync>,
        restart: Box<dyn Fn() + Send + Sync>,
    ) -> Arc<Self> {
        let now = match platform::package() {
            Some(_) => Update::NotLooked,
            None => Update::FromSource,
        };
        Arc::new(Updates {
            cfg,
            now: Mutex::new(now),
            found: Mutex::default(),
            on_change,
            restart,
        })
    }

    pub fn now(&self) -> Update {
        self.now.lock().unwrap().clone()
    }

    pub fn follow(&self) {
        let Some(package) = platform::package() else {
            return;
        };
        let mut looked_at: Option<SystemTime> = None;
        loop {
            let is_time = looked_at
                .and_then(|at| at.elapsed().ok())
                .is_none_or(|past| past >= LOOK_EVERY);
            if is_time && self.cfg.read().unwrap().look_for_updates {
                match self.find(&package) {
                    Ok(found) => {
                        looked_at = Some(SystemTime::now());
                        self.settle(found);
                    }
                    Err(e) => log::report(t!("atualização", "update"), e),
                }
            }
            thread::sleep(SEE_IF_IT_IS_TIME);
        }
    }

    pub fn look(self: &Arc<Self>) -> Result<(), Msg> {
        let package = platform::package().ok_or_else(from_source)?;
        self.work(Update::Looking, move |this| {
            let found = this.find(&package).unwrap_or_else(Update::Failed);
            this.show(found);
        })
    }

    pub fn install(self: &Arc<Self>) -> Result<(), Msg> {
        let Some(release) = self.found.lock().unwrap().clone() else {
            return self.look();
        };
        let version = release.version.to_string();
        self.work(Update::Installing(version), move |this| {
            match bring(&release) {
                Ok(()) => (this.restart)(),
                Err(e) => this.show(Update::Failed(e)),
            }
        })
    }

    fn work(
        self: &Arc<Self>,
        stage: Update,
        job: impl FnOnce(&Self) + Send + 'static,
    ) -> Result<(), Msg> {
        let mut now = self.now.lock().unwrap();
        if now.is_busy() {
            return Ok(());
        }
        let this = self.clone();
        thread::Builder::new()
            .name("update".into())
            .spawn(move || job(&this))?;
        *now = stage;
        Ok(())
    }

    fn find(&self, package: &Package) -> Result<Update, Msg> {
        let latest = download::latest(&download::releases(), package)?;
        let is_newer = VERSION
            .parse()
            .is_ok_and(|mine: Version| latest.version > mine);
        if !is_newer {
            *self.found.lock().unwrap() = None;
            return Ok(Update::Newest);
        }
        let version = latest.version.to_string();
        *self.found.lock().unwrap() = Some(latest);
        Ok(Update::Available(version))
    }

    fn settle(&self, found: Update) {
        if !self.now().is_busy() {
            self.show(found);
        }
    }

    fn show(&self, next: Update) {
        let before = std::mem::replace(&mut *self.now.lock().unwrap(), next.clone());
        if before != next {
            (self.on_change)();
        }
    }
}

fn from_source() -> Msg {
    msg!(
        "Esta cópia do Eagle não veio de um pacote",
        "This copy of Eagle did not come from a package"
    )
}

fn bring(release: &Release) -> Result<(), Msg> {
    let folder = Workshop::open()?;
    let package = folder.0.join(&release.file);
    download::fetch(&download::releases(), release, &package)?;
    platform::install(&package, &release.version.to_string())
}

struct Workshop(PathBuf);

impl Workshop {
    fn open() -> io::Result<Self> {
        let folder = config::ensure_dir()?.join(FOLDER);
        if folder.exists() {
            fs::remove_dir_all(&folder)?;
        }
        fs::create_dir(&folder)?;
        Ok(Workshop(folder))
    }
}

impl Drop for Workshop {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
