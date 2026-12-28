use super::menu::Menu;
use super::model::{Cmd, Snapshot};
use super::{Agent, spawn};
use crate::config;
use serde::Serialize;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SOCKET: &str = "agente.sock";
const ANSWER_TIMEOUT: Duration = Duration::from_secs(3);
const DISK_TIMEOUT: Duration = Duration::from_secs(40);

#[derive(Default)]
pub struct Watchers(Mutex<Vec<UnixStream>>);

impl Watchers {
    pub fn notify(&self) {
        let mut all = self.0.lock().unwrap();
        all.retain_mut(|s| s.write_all(b"\n").is_ok());
    }

    fn add(&self, s: UnixStream) {
        if s.set_nonblocking(true).is_ok() {
            self.0.lock().unwrap().push(s);
        }
    }
}

fn socket() -> PathBuf {
    config::dir().join(SOCKET)
}

pub fn listen() -> io::Result<Option<UnixListener>> {
    if UnixStream::connect(socket()).is_ok() {
        return Ok(None);
    }
    let _ = fs::remove_file(socket());
    UnixListener::bind(socket()).map(Some)
}

pub fn stop_listening() {
    let _ = fs::remove_file(socket());
}

pub fn ask(cmd: &Cmd) -> io::Result<Snapshot> {
    let mut s = UnixStream::connect(socket())?;
    s.set_read_timeout(Some(if cmd.may_open_a_disk() {
        DISK_TIMEOUT
    } else {
        ANSWER_TIMEOUT
    }))?;
    write_line(&mut s, cmd)?;
    let mut answer = String::new();
    BufReader::new(s).read_line(&mut answer)?;
    Ok(serde_json::from_str(&answer)?)
}

pub fn announce_viewing(id: &str) -> io::Result<UnixStream> {
    let mut s = UnixStream::connect(socket())?;
    write_line(&mut s, &Cmd::Viewing(id.into()))?;
    Ok(s)
}

fn write_line(s: &mut UnixStream, value: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    s.write_all(&line)
}

impl Agent {
    pub(super) fn serve(self: &Arc<Self>, listener: &UnixListener) {
        for s in listener.incoming().flatten() {
            let agent = self.clone();
            let _ = spawn("control connection", move || {
                let _ = agent.answer(s);
            });
        }
    }

    fn answer(&self, s: UnixStream) -> io::Result<()> {
        let mut out = s.try_clone()?;
        for line in BufReader::new(s).lines() {
            match serde_json::from_str(&line?)? {
                Cmd::Viewing(id) => {
                    self.view_until_closed(&id, &mut out);
                    return Ok(());
                }
                Cmd::Watch => {
                    self.watchers.add(out);
                    return Ok(());
                }
                Cmd::Menu(is_opening) => {
                    if is_opening {
                        let _ = self.run(Cmd::State);
                        self.refresh();
                    }
                    write_line(&mut out, &Menu::from(&self.snapshot()))?;
                }
                cmd => {
                    let failed = self.run(cmd).err();
                    let snapshot = Snapshot {
                        failed,
                        ..self.snapshot()
                    };
                    write_line(&mut out, &snapshot)?;
                }
            }
        }
        Ok(())
    }

    fn view_until_closed(&self, id: &str, s: &mut UnixStream) {
        *self
            .viewing
            .lock()
            .unwrap()
            .entry(id.to_string())
            .or_default() += 1;
        self.refresh();
        let _ = io::copy(s, &mut io::sink());
        let mut viewing = self.viewing.lock().unwrap();
        if let Some(count) = viewing.get_mut(id) {
            *count -= 1;
            if *count == 0 {
                viewing.remove(id);
            }
        }
        drop(viewing);
        self.refresh();
    }
}
