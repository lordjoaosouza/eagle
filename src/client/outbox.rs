use super::requests::request;
use crate::proto::{CLIP_INLINE, Hello, ViewerMsg, send};
use crate::{log, t};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::mpsc::Receiver;

pub struct Outbox {
    waiting: Receiver<ViewerMsg>,
    next: Option<ViewerMsg>,
}

impl Outbox {
    pub fn new(waiting: Receiver<ViewerMsg>) -> Self {
        Outbox {
            waiting,
            next: None,
        }
    }

    pub fn deliver(self, mut sock: TcpStream, addr: SocketAddr, session: u64) {
        for msg in self {
            match msg {
                ViewerMsg::Clip(clip) if clip.size() > CLIP_INLINE => {
                    let push = Hello::ClipPush { session, clip };
                    if let Err(e) = request::<()>(addr, &push) {
                        log::report(t!("área de transferência", "clipboard"), e);
                    }
                }
                msg => {
                    if send(&mut sock, &msg).is_err() {
                        let _ = sock.shutdown(Shutdown::Both);
                        return;
                    }
                }
            }
        }
    }
}

impl Iterator for Outbox {
    type Item = ViewerMsg;

    fn next(&mut self) -> Option<ViewerMsg> {
        let mut msg = self.next.take().or_else(|| self.waiting.recv().ok())?;
        while matches!(msg, ViewerMsg::Move { .. })
            && let Ok(newer) = self.waiting.try_recv()
        {
            if !matches!(newer, ViewerMsg::Move { .. }) {
                self.next = Some(newer);
                break;
            }
            msg = newer;
        }
        Some(msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn only_the_last_of_consecutive_moves_is_sent() {
        let (tx, rx) = channel();
        let click = |down| ViewerMsg::Button { button: 0, down };
        for msg in [
            ViewerMsg::Move { x: 1, y: 1 },
            ViewerMsg::Move { x: 2, y: 2 },
            click(true),
            ViewerMsg::Move { x: 3, y: 3 },
            click(false),
        ] {
            tx.send(msg).unwrap();
        }
        drop(tx);
        let sent: Vec<ViewerMsg> = Outbox::new(rx).collect();
        assert_eq!(
            sent,
            [
                ViewerMsg::Move { x: 2, y: 2 },
                click(true),
                ViewerMsg::Move { x: 3, y: 3 },
                click(false),
            ]
        );
    }
}
