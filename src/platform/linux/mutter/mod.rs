mod monitors;
mod session;

pub use monitors::{displays, wake_monitors};
pub use session::{RemoteInput, ScreenCast, Session, open_clipboard};

use crate::i18n::Msg;
use crate::msg;
use std::time::Duration;
use zbus::{Connection, block_on, connection::Builder};

const ANSWER_WITHIN: Duration = Duration::from_secs(4);

impl From<zbus::Error> for Msg {
    fn from(e: zbus::Error) -> Msg {
        msg!("O GNOME recusou o acesso: {e}", "GNOME refused access: {e}")
    }
}

pub fn session_bus() -> Result<Connection, Msg> {
    block_on(Builder::session().method_timeout(ANSWER_WITHIN).build()).map_err(|_| {
        msg!(
            "Ninguém entrou na área de trabalho desse computador",
            "Nobody is logged in to that computer's desktop"
        )
    })
}
