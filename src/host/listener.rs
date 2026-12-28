use super::Host;
use crate::i18n::Msg;
use crate::proto::PORT;
use crate::tailnet::{self, Status};
use crate::{msg, transfer};
use socket2::{Domain, Socket, Type};
use std::io;
use std::net::{IpAddr, SocketAddr, TcpListener};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread;
use std::time::Duration;

const LOOK_AGAIN: Duration = Duration::from_secs(5);
const ACCEPT_TIMEOUT: Duration = Duration::from_secs(1);
const PAUSE_AFTER_ERROR: Duration = Duration::from_millis(200);
const WAITING_CONNECTIONS: i32 = 16;

struct Listening {
    ip: IpAddr,
    stopping: Arc<AtomicBool>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stopping.store(true, Relaxed);
    }
}

impl Host {
    pub fn run(self: &Arc<Self>) {
        transfer::forget_old_copies();
        let mut open = Vec::new();
        loop {
            let problem = match self.wanted_addresses() {
                Ok(ips) => self.listen_only_on(&ips, &mut open).err(),
                Err(e) => {
                    open.clear();
                    Some(e)
                }
            };
            let before = std::mem::replace(&mut *self.problem.lock().unwrap(), problem.clone());
            if before != problem {
                (self.on_change)();
            }
            thread::park_timeout(LOOK_AGAIN);
        }
    }

    fn wanted_addresses(&self) -> Result<Vec<IpAddr>, Msg> {
        if !self.is_sharing() {
            self.stop_sharing();
            return Ok(vec![]);
        }
        let status = tailnet::status()?;
        if !status.is_running() {
            return Err(msg!(
                "O Tailscale está desconectado",
                "Tailscale is disconnected"
            ));
        }
        self.end_sessions_without_access(&status);
        let ips = status.my_ips().iter().copied();
        let ips: Vec<IpAddr> = ips.filter(|i| tailnet::is_tailnet(*i)).collect();
        if ips.is_empty() {
            return Err(msg!(
                "O Tailscale não deu um endereço a este computador",
                "Tailscale gave this computer no address"
            ));
        }
        Ok(ips)
    }

    fn end_sessions_without_access(&self, status: &Status) {
        for session in self.sessions() {
            if self.authorize(status, session.from).is_err() {
                session.end(msg!(
                    "Esse computador removeu o seu acesso",
                    "That computer removed your access"
                ));
            }
        }
    }

    fn listen_only_on(
        self: &Arc<Self>,
        ips: &[IpAddr],
        open: &mut Vec<Listening>,
    ) -> Result<(), Msg> {
        open.retain(|l| ips.contains(&l.ip));
        let mut failure = None;
        for &ip in ips {
            if open.iter().all(|l| l.ip != ip) {
                match self.listen(ip) {
                    Ok(l) => open.push(l),
                    Err(e) => failure = Some(e),
                }
            }
        }
        match failure {
            Some(e) if open.is_empty() => Err(msg!(
                "Não foi possível abrir a porta {PORT}: {e}",
                "Could not open port {PORT}: {e}"
            )),
            _ => Ok(()),
        }
    }

    fn listen(self: &Arc<Self>, ip: IpAddr) -> io::Result<Listening> {
        let listener = bind(SocketAddr::new(ip, PORT))?;
        let stopping = Arc::new(AtomicBool::new(false));
        let (host, stop) = (self.clone(), stopping.clone());
        thread::Builder::new()
            .name("listener".into())
            .spawn(move || {
                while !stop.load(Relaxed) {
                    host.accept_one(&listener);
                }
            })?;
        Ok(Listening { ip, stopping })
    }

    fn accept_one(self: &Arc<Self>, listener: &TcpListener) {
        match listener.accept() {
            Ok((sock, from)) => self.admit(sock, from),
            Err(e) => {
                let nobody_came = matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                );
                if !nobody_came {
                    thread::sleep(PAUSE_AFTER_ERROR);
                }
            }
        }
    }
}

fn bind(addr: SocketAddr) -> io::Result<TcpListener> {
    let s = Socket::new(Domain::for_address(addr), Type::STREAM, None)?;
    s.set_reuse_address(true)?;
    s.bind(&addr.into())?;
    s.listen(WAITING_CONNECTIONS)?;
    s.set_read_timeout(Some(ACCEPT_TIMEOUT))?;
    Ok(s.into())
}
