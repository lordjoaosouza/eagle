use super::{Viewer, is_mac};
use crate::client::{State, Stats};
use crate::proto::{Display, Os, Quality, ViewerMsg};
use crate::t;
use winit::window::Window;

#[derive(Clone, PartialEq, Default)]
pub struct Face {
    #[cfg(target_os = "linux")]
    pub name: String,
    #[cfg(target_os = "linux")]
    pub os: Os,
    pub stats: Option<Stats>,
    pub displays: Vec<Display>,
    pub current: usize,
    pub audio: bool,
    pub quality: Quality,
    pub smart_modifiers: Option<bool>,
    pub can_virtual: bool,
}

impl Face {
    pub fn has_virtual(&self) -> bool {
        self.displays.iter().any(|d| d.virt)
    }

    pub fn sound_label(&self) -> &'static str {
        if self.audio {
            t!("Silenciar", "Mute")
        } else {
            t!("Ouvir o som", "Play sound")
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    Display(String),
    Files,
    Sound,
    Quality(Quality),
    SmartModifiers,
    AddVirtual,
    RemoveVirtual,
    #[cfg(target_os = "linux")]
    Leave,
}

pub struct Choice {
    pub press: Press,
    pub is_on: bool,
    pub name: &'static str,
    pub detail: &'static str,
}

pub fn options_label() -> &'static str {
    t!("Imagem e teclado", "Picture and keyboard")
}

pub fn quality_choices(now: Quality) -> [Choice; 3] {
    [
        (
            Quality::Auto,
            t!("Automática", "Automatic"),
            t!(
                "Acompanha a velocidade da rede",
                "Follows the speed of the network"
            ),
        ),
        (
            Quality::Max,
            t!("Máxima", "Maximum"),
            t!(
                "Até 90 Mbps, para rede local",
                "Up to 90 Mbps, for local networks"
            ),
        ),
        (
            Quality::Saver,
            t!("Economia de dados", "Data saver"),
            t!("20 quadros, até 2 Mbps", "20 frames, up to 2 Mbps"),
        ),
    ]
    .map(|(quality, name, detail)| Choice {
        press: Press::Quality(quality),
        is_on: quality == now,
        name,
        detail,
    })
}

pub fn modifiers_choice(is_on: bool) -> Choice {
    let (name, detail) = if is_mac(Os::current()) {
        (
            t!("Command vira Ctrl", "Command acts as Ctrl"),
            t!(
                "O da direita continua sendo Super",
                "The right one is still Super"
            ),
        )
    } else {
        (
            t!("Ctrl vira Command", "Ctrl acts as Command"),
            t!(
                "O da direita continua sendo Ctrl",
                "The right one is still Ctrl"
            ),
        )
    };
    Choice {
        press: Press::SmartModifiers,
        is_on,
        name,
        detail,
    }
}

impl Viewer {
    pub(super) fn face(&self, s: &State) -> Face {
        let needs_translation = is_mac(Os::current()) != is_mac(self.host.os);
        let current = s.displays.iter().position(|d| d.id == s.current);
        Face {
            #[cfg(target_os = "linux")]
            name: self.host.name.clone(),
            #[cfg(target_os = "linux")]
            os: self.host.os,
            stats: self.is_live().then_some(s.stats),
            displays: s.displays.clone(),
            current: current.unwrap_or(0),
            audio: self.audio,
            quality: self.quality,
            smart_modifiers: needs_translation.then_some(self.smart_modifiers),
            can_virtual: s.welcome.as_ref().is_some_and(|w| w.can_virtual),
        }
    }

    pub(super) fn obey(&mut self, press: Press, window: &Window) {
        match press {
            Press::Display(id) => self.connection.send(ViewerMsg::SetDisplay(id)),
            Press::Files => self.show_files(),
            Press::Sound => {
                self.audio = !self.audio;
                self.connection.send(ViewerMsg::SetAudio(self.audio));
            }
            Press::Quality(q) => {
                if q != self.quality {
                    self.quality = q;
                    self.connection.send(ViewerMsg::SetQuality(q));
                }
            }
            Press::SmartModifiers => {
                self.release_all();
                self.smart_modifiers = !self.smart_modifiers;
            }
            Press::AddVirtual => {
                let size = window.inner_size();
                let even = |v: u32| v & !1;
                self.connection.send(ViewerMsg::AddVirtual {
                    w: even(size.width),
                    h: even(size.height),
                    scale: window.scale_factor() as f32,
                });
            }
            Press::RemoveVirtual => self.connection.send(ViewerMsg::RemoveVirtual),
            #[cfg(target_os = "linux")]
            Press::Leave => self.wants_to_close = true,
        }
        window.request_redraw();
    }
}
