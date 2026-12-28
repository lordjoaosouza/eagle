use super::{Host, disk, session};
use crate::proto::{ClipData, Dest, Hello, Reply, accept, send};
use crate::tailnet::{self, Node, Status};
use crate::transfer::{self, Progress};
use crate::{computers, config, log, msg, t};
use std::io::{self, BufReader, BufWriter, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::thread;
use std::time::{Duration, Instant};

const MOST_CONNECTIONS: usize = 64;
const FIRST_MESSAGE_TIMEOUT: Duration = Duration::from_secs(10);
const WRITE_TIMEOUT: Duration = Duration::from_secs(15);
const RECHECK_ACCESS: Duration = Duration::from_secs(5);

struct ConnectionSlot(Arc<Host>);

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.connections.fetch_sub(1, Relaxed);
    }
}

impl Host {
    pub(super) fn admit(self: &Arc<Self>, sock: TcpStream, from: SocketAddr) {
        if !tailnet::is_tailnet(from.ip().to_canonical()) {
            return;
        }
        let Some(slot) = self.take_slot() else { return };
        let host = self.clone();
        let serving = thread::Builder::new()
            .name("connection".into())
            .spawn(move || {
                let _slot = slot;
                let _ = host.serve(sock, from.ip());
            });
        if let Err(e) = serving {
            log::report(t!("conexão", "connection"), e);
        }
    }

    fn take_slot(self: &Arc<Self>) -> Option<ConnectionSlot> {
        self.connections.fetch_add(1, Relaxed);
        let slot = ConnectionSlot(self.clone());
        (self.open_connections() <= MOST_CONNECTIONS).then_some(slot)
    }

    fn serve(self: &Arc<Self>, sock: TcpStream, from: IpAddr) -> io::Result<()> {
        if !self.is_sharing() {
            return Ok(());
        }
        let status = tailnet::status()?;
        match self.authorize(&status, from) {
            Ok(node) => self.answer(sock, &status, node, from),
            Err(why) => {
                log::report(t!("recusado", "refused"), format_args!("{from} ({why})"));
                Ok(())
            }
        }
    }

    fn answer(
        self: &Arc<Self>,
        mut sock: TcpStream,
        status: &Status,
        node: &Node,
        from: IpAddr,
    ) -> io::Result<()> {
        sock.set_nodelay(true)?;
        sock.set_nonblocking(false)?;
        sock.set_read_timeout(Some(FIRST_MESSAGE_TIMEOUT))?;
        sock.set_write_timeout(Some(WRITE_TIMEOUT))?;
        match accept(&mut sock)? {
            Hello::Info => send(&mut sock, &Reply::Ok(self.info(status))),
            Hello::Computers => {
                let list = computers::with_eagle(status, &self.cfg.read().unwrap());
                send(&mut sock, &Reply::Ok(list))
            }
            Hello::Session(request) => session::run(self, sock, status, node, from, request),
            Hello::ClipPush { session, clip } => {
                let reply = self.receive_clip(node, session, &clip);
                send(&mut sock, &reply)
            }
            Hello::ClipPull { session } => {
                let clip = self
                    .session_of(node, session)
                    .and_then(|s| s.take_clip())
                    .ok_or_else(|| msg!("Nada para copiar", "Nothing to copy"));
                send(&mut sock, &Reply::from(clip))
            }
            Hello::Disk => disk::serve(sock, &config::home(), self.access_check(node, from)),
            Hello::Download { paths } => {
                let paths: Vec<PathBuf> = paths.into_iter().map(Into::into).collect();
                let mut w = BufWriter::with_capacity(transfer::BUFFER, &sock);
                transfer::send(&mut w, &paths, &Progress::default())
            }
            Hello::Upload { dest } => receive_files(sock, &dest),
        }
    }

    fn receive_clip(&self, node: &Node, session: u64, clip: &ClipData) -> Reply<()> {
        match self.session_of(node, session) {
            Some(_) => self.clipboard.set(clip).into(),
            None => Reply::Err(msg!("Sessão encerrada", "Session ended")),
        }
    }

    fn access_check(self: &Arc<Self>, node: &Node, from: IpAddr) -> impl FnMut() -> bool {
        let (host, id) = (self.clone(), node.id.clone());
        let mut asked = Instant::now();
        move || {
            {
                let cfg = host.cfg.read().unwrap();
                if !cfg.share || cfg.blocked.contains(&id) {
                    return false;
                }
            }
            if asked.elapsed() < RECHECK_ACCESS {
                return true;
            }
            asked = Instant::now();
            tailnet::status().is_ok_and(|s| host.authorize(&s, from).is_ok())
        }
    }
}

fn receive_files(mut sock: TcpStream, dest: &Dest) -> io::Result<()> {
    let dir = match transfer::destination(dest) {
        Ok(d) => d,
        Err(e) => return send(&mut sock, &Reply::<()>::Err(e.into())),
    };
    send(&mut sock, &Reply::Ok(()))?;
    let mut r = BufReader::with_capacity(transfer::BUFFER, &sock);
    let made = transfer::receive(&mut r, &dir, &Progress::default()).map(|paths| {
        let paths = paths.iter().map(|p| p.to_string_lossy().into_owned());
        paths.collect::<Vec<String>>()
    });
    send(&mut sock, &Reply::from(made))?;
    sock.flush()
}
