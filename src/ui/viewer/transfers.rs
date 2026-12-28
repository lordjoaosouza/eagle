use super::Viewer;
use crate::client::{self, with_clipboard};
use crate::i18n::Msg;
use crate::proto::{ClipData, Dest, ViewerMsg};
use crate::transfer::{self, Progress};
use crate::ui::shell::{Wake, Waker};
use crate::{agent, disk, t, tf};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const RESULT_STAYS: Duration = Duration::from_secs(6);

pub struct Transfer {
    pub label: String,
    pub progress: Arc<Progress>,
    pub outcome: Option<Result<String, Msg>>,
    result: Arc<Mutex<Option<Result<String, Msg>>>>,
    ended: Option<Instant>,
}

pub struct Transfers {
    list: Vec<Transfer>,
    waker: Waker,
    pub dismissed_offer: Vec<String>,
}

impl Transfers {
    pub fn new(waker: Waker) -> Self {
        Transfers {
            list: vec![],
            waker,
            dismissed_offer: vec![],
        }
    }

    pub fn current(&mut self) -> &[Transfer] {
        for t in &mut self.list {
            if let Some(outcome) = t.result.lock().unwrap().take() {
                t.outcome = Some(outcome);
                t.ended = Some(Instant::now());
            }
        }
        self.list
            .retain(|t| t.ended.is_none_or(|at| at.elapsed() < RESULT_STAYS));
        &self.list
    }

    fn start(
        &mut self,
        label: String,
        work: impl FnOnce(&Progress) -> Result<String, Msg> + Send + 'static,
    ) {
        let transfer = Transfer {
            label,
            progress: Default::default(),
            outcome: None,
            result: Default::default(),
            ended: None,
        };
        let (progress, result) = (transfer.progress.clone(), transfer.result.clone());
        let waker = self.waker.clone();
        thread::spawn(move || {
            let outcome = work(&progress);
            *result.lock().unwrap() = Some(outcome);
            let _ = waker.send_event(Wake::Interface);
        });
        self.list.push(transfer);
    }
}

impl Viewer {
    pub(super) fn upload(&mut self, paths: Vec<PathBuf>, dest: Dest) {
        let names = paths.iter().filter_map(|p| p.file_name()?.to_str());
        let Some(what) = describe(names) else { return };
        let (connection, host) = (self.connection.clone(), self.host.name.clone());
        let label = tf!("Enviando {what}", "Sending {what}");
        self.transfers.start(label, move |progress| {
            let will_paste = dest == Dest::Clipboard;
            let saved = client::upload(connection.addr, &paths, dest, progress)?;
            if will_paste {
                connection.send(ViewerMsg::PasteFiles(saved));
                return Ok(tf!("{what} colado em {host}", "{what} pasted on {host}"));
            }
            Ok(tf!(
                "{what} salvo em Downloads de {host}",
                "{what} saved in Downloads on {host}"
            ))
        });
    }

    pub(super) fn bring_here(&mut self, paths: Vec<String>) {
        let Some(what) = describe_paths(&paths) else {
            return;
        };
        let addr = self.connection.addr;
        let label = tf!("Baixando {what}", "Downloading {what}");
        self.transfers.start(label, move |progress| {
            let saved = client::download(addr, paths, &transfer::downloads(), progress)?;
            let files = saved
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect();
            let clip = ClipData {
                files,
                ..Default::default()
            };
            Ok(match with_clipboard(|board| board.set(&clip)) {
                Some(Ok(())) => tf!(
                    "{what} salvo em Downloads e pronto para colar",
                    "{what} saved in Downloads and ready to paste"
                ),
                _ => tf!("{what} salvo em Downloads", "{what} saved in Downloads"),
            })
        });
    }

    pub(super) fn show_files(&mut self) {
        let host = self.host.clone();
        let label = tf!(
            "Abrindo os arquivos de {}",
            "Opening the files on {}",
            host.name
        );
        self.transfers.start(label, move |_| {
            match agent::ask(&agent::Cmd::Files(host.name.clone())) {
                Ok(answer) => answer.failed.map_or(Ok(()), Err)?,
                Err(_) => disk::open(&host)?,
            }
            Ok(tf!(
                "Arquivos de {} abertos",
                "Files on {} opened",
                host.name
            ))
        });
    }
}

pub fn describe_paths(paths: &[String]) -> Option<String> {
    describe(paths.iter().filter_map(|p| p.rsplit('/').next()))
}

fn describe<'a>(names: impl Iterator<Item = &'a str>) -> Option<String> {
    let names: Vec<&str> = names.collect();
    match names[..] {
        [] => None,
        [""] => Some(t!("arquivo", "file").into()),
        [one] => Some(one.into()),
        _ => Some(tf!("{} itens", "{} items", names.len())),
    }
}
