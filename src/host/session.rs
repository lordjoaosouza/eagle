use super::Host;
use super::control::Control;
use crate::i18n::Msg;
use crate::media::quality::Limits;
use crate::media::rate::RateController;
use crate::platform::{self, Sink};
use crate::proto::{
    CLIP_INLINE, ClipData, Codec, CursorShape, Display, HostMsg, Os, Reply, SessionReq, VideoFrame,
    ViewerMsg, Welcome, encode, recv, send,
};
use crate::tailnet::{Node, Status};
use crate::{log, msg, t};
use serde::{Deserialize, Serialize};
use std::io::{self, BufReader, Write};
use std::net::{IpAddr, Shutdown, TcpStream};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const SILENCE_BEFORE_CLOSING: Duration = Duration::from_secs(12);
const TIME_TO_READ_GOODBYE: Duration = Duration::from_millis(300);
const READ_BUFFER: usize = 64 << 10;

pub struct Session {
    pub id: u64,
    pub node_id: String,
    pub name: String,
    pub from: IpAddr,
    os: Os,
    since: Instant,
    sock: TcpStream,
    out: Mutex<Sender<Vec<u8>>>,
    rate: Mutex<RateController>,
    next_frame: AtomicU32,
    waiting_clip: Mutex<Option<ClipData>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SessionView {
    pub id: u64,
    pub name: String,
    pub os: Os,
    pub minutes: u64,
}

impl Session {
    pub fn view(&self) -> SessionView {
        SessionView {
            id: self.id,
            name: self.name.clone(),
            os: self.os,
            minutes: self.since.elapsed().as_secs() / 60,
        }
    }

    pub fn end(&self, why: Msg) {
        self.post(&HostMsg::Bye(why));
        if let Ok(sock) = self.sock.try_clone() {
            thread::spawn(move || {
                thread::sleep(TIME_TO_READ_GOODBYE);
                let _ = sock.shutdown(Shutdown::Both);
            });
        }
    }

    pub fn post(&self, msg: &HostMsg) {
        if let Ok(buf) = encode(msg) {
            let _ = self.out.lock().unwrap().send(buf);
        }
    }

    pub fn offer_clip(&self, c: &ClipData) {
        if c.size() <= CLIP_INLINE {
            self.post(&HostMsg::Clip(c.clone()));
        } else {
            *self.waiting_clip.lock().unwrap() = Some(c.clone());
            self.post(&HostMsg::ClipReady);
        }
    }

    pub fn take_clip(&self) -> Option<ClipData> {
        self.waiting_clip.lock().unwrap().take()
    }

    pub fn start_rate(&self, limits: Limits) {
        *self.rate.lock().unwrap() = RateController::new(limits, Instant::now());
    }

    pub fn acknowledged(&self, frame: u32) {
        let mut rate = self.rate.lock().unwrap();
        rate.acknowledged(frame, Instant::now());
    }
}

impl Sink for Session {
    fn has_room(&self) -> bool {
        self.rate.lock().unwrap().has_room()
    }

    fn bitrate(&self) -> u32 {
        self.rate.lock().unwrap().bitrate()
    }

    fn packet(&self, codec: Codec, key: bool, (w, h): (u32, u32), data: Vec<u8>) {
        let seq = self.next_frame.fetch_add(1, Relaxed);
        self.rate
            .lock()
            .unwrap()
            .sent(seq, data.len(), Instant::now());
        self.post(&HostMsg::Video(VideoFrame {
            seq,
            codec,
            key,
            w: w as u16,
            h: h as u16,
            data,
        }));
    }

    fn cursor(&self, shape: Option<CursorShape>) {
        self.post(&shape.map_or(HostMsg::CursorHidden, HostMsg::Cursor));
    }

    fn notice(&self, text: Msg) {
        self.post(&HostMsg::Notice(text));
    }
}

struct Registration<'a> {
    host: &'a Host,
    session: &'a Session,
}

impl<'a> Registration<'a> {
    fn new(host: &'a Arc<Host>, session: &'a Arc<Session>) -> Self {
        let mut sessions = host.sessions.lock().unwrap();
        sessions.insert(session.id, session.clone());
        drop(sessions);
        host.watch_clipboard();
        (host.on_change)();
        log::report(t!("conectado", "connected"), &session.name);
        Registration { host, session }
    }
}

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        let mut sessions = self.host.sessions.lock().unwrap();
        sessions.remove(&self.session.id);
        if sessions.is_empty() {
            platform::remove_virtual();
        }
        drop(sessions);
        (self.host.on_change)();
        log::report(t!("desconectado", "disconnected"), &self.session.name);
    }
}

pub fn run(
    host: &Arc<Host>,
    mut sock: TcpStream,
    status: &Status,
    node: &Node,
    from: IpAddr,
    request: SessionReq,
) -> io::Result<()> {
    let displays = match platform::displays() {
        Ok(list) => list,
        Err(e) => return send(&mut sock, &Reply::<Welcome>::Err(e)),
    };
    let Some(display) = pick(&displays, request.display.as_deref()) else {
        let nothing_on = msg!(
            "Nenhuma tela ligada nesse computador",
            "No display is on at that computer"
        );
        return send(&mut sock, &Reply::<Welcome>::Err(nothing_on));
    };
    let (out, waiting) = channel();
    let session = Arc::new(Session {
        id: host.next_session.fetch_add(1, Relaxed),
        node_id: node.id.clone(),
        name: host.cfg.read().unwrap().name_of(node),
        from,
        os: host.cfg.read().unwrap().os_of(node),
        since: Instant::now(),
        sock: sock.try_clone()?,
        out: Mutex::new(out),
        rate: Mutex::new(RateController::new(request.quality.into(), Instant::now())),
        next_frame: AtomicU32::new(0),
        waiting_clip: Mutex::new(None),
    });
    let welcome = Welcome {
        session: session.id,
        info: host.info(status),
        displays: displays.clone(),
        can_control: platform::can_control(),
        can_virtual: platform::can_virtual(),
    };
    send(&mut sock, &Reply::Ok(welcome))?;
    start_writer(sock.try_clone()?, waiting)?;

    let _registration = Registration::new(host, &session);
    let _awake = platform::keep_awake(t!(
        "Eagle: controle remoto em uso",
        "Eagle: remote control in use"
    ));
    let mut control = Control::start(host, &session, request, displays, display);
    sock.set_read_timeout(Some(SILENCE_BEFORE_CLOSING))?;
    let mut r = BufReader::with_capacity(READ_BUFFER, sock);
    loop {
        match recv::<ViewerMsg>(&mut r) {
            Ok(msg) => control.handle(msg),
            Err(e) if viewer_left(&e) => return Ok(()),
            Err(e) => return Err(e),
        }
    }
}

fn viewer_left(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset
    )
}

fn start_writer(mut sock: TcpStream, waiting: Receiver<Vec<u8>>) -> io::Result<()> {
    thread::Builder::new()
        .name("session writer".into())
        .spawn(move || {
            for buf in waiting {
                if sock.write_all(&buf).is_err() {
                    let _ = sock.shutdown(Shutdown::Both);
                    break;
                }
            }
        })?;
    Ok(())
}

pub fn pick(list: &[Display], id: Option<&str>) -> Option<Display> {
    list.iter()
        .find(|d| Some(d.id.as_str()) == id)
        .or_else(|| list.iter().find(|d| d.primary))
        .or(list.first())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(id: &str, primary: bool) -> Display {
        Display {
            id: id.into(),
            name: String::new(),
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
            primary,
            virt: false,
        }
    }

    #[test]
    fn starts_on_the_wanted_display_or_the_main_one() {
        let list = [display("1", false), display("2", true), display("3", false)];
        let id = |wanted, list| pick(list, wanted).map(|d| d.id);
        assert_eq!(id(Some("3"), &list).as_deref(), Some("3"));
        assert_eq!(id(Some("9"), &list).as_deref(), Some("2"));
        assert_eq!(id(None, &list).as_deref(), Some("2"));
        assert_eq!(id(None, &list[..1]).as_deref(), Some("1"));
        assert_eq!(id(None, &[]), None);
    }
}
