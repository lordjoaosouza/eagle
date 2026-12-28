use super::monitors::{Monitor, monitors};
use super::session_bus;
use crate::i18n::Msg;
use crate::msg;
use futures_util::StreamExt;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;
use zbus::message::Flags;
use zbus::proxy::SignalStream;
use zbus::{Connection, DynamicType, Message, OwnedObjectPath, Proxy, Variant, block_on};

const CAPTURE_STARTS_WITHIN: Duration = Duration::from_secs(3);
const CURSOR_AS_DATA: u32 = 2;
const SCREEN_SAVER: &str = "org.gnome.ScreenSaver";
const STREAM: &str = "org.gnome.Mutter.ScreenCast.Stream";

struct Service {
    name: &'static str,
    path: &'static str,
    session: &'static str,
}

static REMOTE_DESKTOP: Service = Service {
    name: "org.gnome.Mutter.RemoteDesktop",
    path: "/org/gnome/Mutter/RemoteDesktop",
    session: "org.gnome.Mutter.RemoteDesktop.Session",
};

static SCREEN_CAST: Service = Service {
    name: "org.gnome.Mutter.ScreenCast",
    path: "/org/gnome/Mutter/ScreenCast",
    session: "org.gnome.Mutter.ScreenCast.Session",
};

pub struct Signals(SignalStream<'static>);

impl Signals {
    fn of(
        proxy: impl Future<Output = zbus::Result<Proxy<'static>>>,
        name: &'static str,
    ) -> zbus::Result<Self> {
        block_on(async { proxy.await?.receive_signal(name).await }).map(Signals)
    }
}

impl Iterator for Signals {
    type Item = Message;

    fn next(&mut self) -> Option<Message> {
        block_on(self.0.next())
    }
}

pub struct Session {
    bus: Connection,
    service: &'static Service,
    path: OwnedObjectPath,
    closed: Arc<AtomicBool>,
}

impl Session {
    fn new(bus: Connection, service: &'static Service, path: OwnedObjectPath) -> Self {
        Session {
            bus,
            service,
            path,
            closed: Default::default(),
        }
    }

    fn for_remote_desktop(bus: Connection) -> zbus::Result<Self> {
        let s = &REMOTE_DESKTOP;
        let created = bus.call_method(Some(s.name), s.path, Some(s.name), "CreateSession", &());
        let path = block_on(created)?.body().deserialize()?;
        Ok(Session::new(bus, s, path))
    }

    fn start(&self) -> zbus::Result<()> {
        let mut ended = self.signals("Closed")?;
        let closed = self.closed.clone();
        thread::spawn(move || {
            ended.next();
            closed.store(true, Relaxed);
        });
        self.call("Start", &()).map(|_| ())
    }

    async fn proxy(&self) -> zbus::Result<Proxy<'static>> {
        let Service { name, session, .. } = *self.service;
        Proxy::new(&self.bus, name, self.path.clone(), session).await
    }

    pub fn signals(&self, name: &'static str) -> zbus::Result<Signals> {
        Signals::of(self.proxy(), name)
    }

    fn id(&self) -> zbus::Result<String> {
        block_on(async { self.proxy().await?.get_property("SessionId").await })
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Relaxed)
    }

    pub fn call(
        &self,
        method: &str,
        body: &(impl Serialize + DynamicType),
    ) -> zbus::Result<Message> {
        let Service { name, session, .. } = *self.service;
        let answer = self
            .bus
            .call_method(Some(name), &self.path, Some(session), method, body);
        block_on(answer)
    }

    pub fn notify(&self, method: &str, body: &(impl Serialize + DynamicType)) {
        let Service { name, session, .. } = *self.service;
        let message = Message::method_call(&self.path, method)
            .destination(name)
            .interface(session)
            .with_flags(Flags::NO_REPLY_EXPECTED)
            .build(body);
        if let Ok(m) = message {
            let _ = block_on(self.bus.send(&m));
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if !self.is_closed() {
            let _ = self.call("Stop", &());
        }
        let _ = block_on(self.bus.clone().close());
    }
}

fn create_screen_cast(
    bus: &Connection,
    options: HashMap<&str, Variant>,
) -> zbus::Result<OwnedObjectPath> {
    let s = &SCREEN_CAST;
    let created = block_on(bus.call_method(
        Some(s.name),
        s.path,
        Some(s.name),
        "CreateSession",
        &(options,),
    ))?;
    created.body().deserialize()
}

fn record(
    bus: &Connection,
    screen_cast: &OwnedObjectPath,
    display: &str,
) -> zbus::Result<OwnedObjectPath> {
    let options = HashMap::from([("cursor-mode", Variant::from(CURSOR_AS_DATA))]);
    let recorded = block_on(bus.call_method(
        Some(SCREEN_CAST.name),
        screen_cast,
        Some(SCREEN_CAST.session),
        "RecordMonitor",
        &(display, options),
    ))?;
    recorded.body().deserialize()
}

fn find_monitor(display: &str) -> Result<Monitor, Msg> {
    monitors()?
        .into_iter()
        .find(|m| m.display.id == display)
        .ok_or_else(|| {
            msg!(
                "Essa tela não está mais ligada",
                "That display is no longer on"
            )
        })
}

fn is_locked(bus: &Connection) -> bool {
    let answer = bus.call_method(
        Some(SCREEN_SAVER),
        "/org/gnome/ScreenSaver",
        Some(SCREEN_SAVER),
        "GetActive",
        &(),
    );
    block_on(answer).is_ok_and(|answer| answer.body().deserialize().unwrap_or(false))
}

fn open<T>(build: impl FnOnce(Connection) -> Result<T, Msg>) -> Result<T, Msg> {
    let bus = session_bus()?;
    let is_locked = is_locked(&bus);
    build(bus).map_err(|e| {
        if !is_locked {
            return e;
        }
        msg!(
            "A tela desse computador está bloqueada. O GNOME não permite acesso remoto até alguém desbloquear.",
            "That computer's screen is locked. GNOME does not allow remote access until somebody unlocks it."
        )
    })
}

pub struct ScreenCast {
    session: Session,
    pub node: u32,
    pub size: (u32, u32),
}

impl ScreenCast {
    pub fn open(display: &str) -> Result<Self, Msg> {
        open(|bus| {
            let size = find_monitor(display)?.pixels;
            let path = create_screen_cast(&bus, HashMap::new())?;
            let session = Session::new(bus, &SCREEN_CAST, path);
            let stream = record(&session.bus, &session.path, display)?;
            let node = announced_node(&session.bus, stream)?;
            session.start()?;
            let node = node
                .recv_timeout(CAPTURE_STARTS_WITHIN)
                .map_err(|_| msg!("A captura não começou", "The capture did not start"))?;
            Ok(ScreenCast {
                session,
                node,
                size,
            })
        })
    }

    pub fn is_closed(&self) -> bool {
        self.session.is_closed()
    }
}

fn announced_node(bus: &Connection, stream: OwnedObjectPath) -> zbus::Result<Receiver<u32>> {
    let stream = Proxy::new(bus, SCREEN_CAST.name, stream, STREAM);
    let mut added = Signals::of(stream, "PipeWireStreamAdded")?;
    let (announce, node) = channel();
    thread::spawn(move || {
        if let Some(id) = added.next().and_then(|m| m.body().deserialize().ok()) {
            let _ = announce.send(id);
        }
    });
    Ok(node)
}

pub struct RemoteInput {
    pub session: Session,
    pub stream: OwnedObjectPath,
    pub size: (u32, u32),
}

impl RemoteInput {
    pub fn open(display: &str) -> Result<Self, Msg> {
        open(|bus| {
            let session = Session::for_remote_desktop(bus)?;
            let size = find_monitor(display)?.pixels;
            let id = session.id()?;
            let options = HashMap::from([("remote-desktop-session-id", Variant::from(id))]);
            let screen_cast = create_screen_cast(&session.bus, options)?;
            let stream = record(&session.bus, &screen_cast, display)?;
            session.start()?;
            Ok(RemoteInput {
                session,
                stream,
                size,
            })
        })
    }
}

pub fn open_clipboard() -> Result<Session, Msg> {
    open(|bus| {
        let session = Session::for_remote_desktop(bus)?;
        session.start()?;
        Ok(session)
    })
}
