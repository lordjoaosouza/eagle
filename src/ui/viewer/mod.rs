#[cfg(target_os = "linux")]
#[path = "bar_linux/mod.rs"]
mod bar;
#[cfg(target_os = "macos")]
#[path = "bar_mac/mod.rs"]
mod bar;
mod controls;
#[cfg(target_os = "linux")]
#[path = "cursor_linux.rs"]
mod cursor;
#[cfg(target_os = "macos")]
#[path = "cursor_mac.rs"]
mod cursor;
mod input;
mod messages;
mod notes;
mod transfers;

use super::painter::{Painter, fit};
use super::shell::{self, Gpu, Options, View, Wake, Waker};
use super::theme::Palette;
use crate::client::{Change, Connection, Phase, with_clipboard};
use crate::computers::{self, Target};
use crate::i18n::Msg;
use crate::proto::{Dest, Os, Quality, ViewerMsg};
use crate::{agent, config, disk, log, t};
use bar::Bar;
use cursor::Cursor;
use egui::{Color32, Ui};
use input::Input;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use transfers::Transfers;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

const READ_CLIPBOARD_EVERY: Duration =
    Duration::from_millis(if cfg!(target_os = "macos") { 500 } else { 2000 });
const REFRESH_EVERY: Duration = Duration::from_millis(600);
const AROUND_THE_PICTURE: Color32 = Color32::from_gray(8);

struct Viewer {
    connection: Arc<Connection>,
    host: Target,
    phase: Phase,
    painter: Painter,
    picture_size: (u32, u32),
    picture_area: [f32; 4],
    input: Input,
    bar: Bar,
    quality: Quality,
    audio: bool,
    smart_modifiers: bool,
    cursor: Cursor,
    cursor_version: u64,
    transfers: Transfers,
    copied_here: Vec<PathBuf>,
    clipboard_read_at: Instant,
    is_file_over: bool,
    opened_at: Instant,
    #[cfg(target_os = "linux")]
    wants_to_close: bool,
}

pub fn run(who: &str) -> Result<(), Msg> {
    let host = computers::resolve(who)?;
    let options = Options {
        title: host.name.clone(),
        size: (1280.0, 800.0),
        smallest: (480.0, 320.0),
    };
    shell::run(options, |waker, gpu| Viewer::new(host, waker, gpu))
}

impl Viewer {
    fn new(host: Target, waker: Waker, gpu: &Gpu) -> Self {
        let cfg = config::load();
        let on_change = Mutex::new(waker.clone());
        let connection = Connection::start(
            host.addr,
            cfg.quality,
            cfg.audio,
            Box::new(move |change| {
                let _ = on_change.lock().unwrap().send_event(match change {
                    Change::Picture => Wake::Picture,
                    Change::Other => Wake::Interface,
                });
            }),
        );
        Viewer {
            connection,
            host,
            phase: Phase::Connecting,
            painter: Painter::new(&gpu.device, gpu.picture_format),
            picture_size: (0, 0),
            picture_area: [0.0; 4],
            input: Input::default(),
            bar: Bar::new(waker.clone()),
            quality: cfg.quality,
            audio: cfg.audio,
            smart_modifiers: cfg.smart_modifiers,
            cursor: Cursor::default(),
            cursor_version: 0,
            transfers: Transfers::new(waker),
            copied_here: vec![],
            clipboard_read_at: Instant::now(),
            is_file_over: false,
            opened_at: Instant::now(),
            #[cfg(target_os = "linux")]
            wants_to_close: false,
        }
    }

    fn is_live(&self) -> bool {
        self.phase == Phase::Connected && self.picture_size.0 > 0
    }

    fn send_clipboard(&mut self) {
        self.clipboard_read_at = Instant::now();
        let Some(copied) = with_clipboard(|board| board.poll()).flatten() else {
            return;
        };
        if copied.files.is_empty() {
            self.copied_here.clear();
            self.connection.send(ViewerMsg::Clip(copied));
        } else {
            self.copied_here = copied.files.into_iter().map(PathBuf::from).collect();
        }
    }

    fn keep_choices(&self) {
        let saved = config::update(|c| {
            c.quality = self.quality;
            c.audio = self.audio;
            c.smart_modifiers = self.smart_modifiers;
        });
        if let Err(e) = saved {
            log::report(t!("configurações", "settings"), e);
        }
    }
}

impl View for Viewer {
    fn handle_event(&mut self, event: &WindowEvent, window: &Window, ctx: &egui::Context) -> bool {
        match event {
            WindowEvent::Focused(is_focused) => {
                self.input.is_focused = *is_focused;
                if *is_focused {
                    self.send_clipboard();
                } else {
                    self.release_all();
                }
                false
            }
            WindowEvent::HoveredFile(_) => {
                self.is_file_over = true;
                true
            }
            WindowEvent::HoveredFileCancelled => {
                self.is_file_over = false;
                true
            }
            WindowEvent::DroppedFile(path) => {
                self.is_file_over = false;
                self.upload(vec![path.clone()], Dest::Downloads);
                true
            }
            _ => self.handle_input(event, window, ctx),
        }
    }

    fn ui(&mut self, ui: &mut Ui, window: &Window) {
        let (face, notice, offered, can_control) = {
            let s = self.connection.state.lock().unwrap();
            self.phase = s.phase.clone();
            if let Some(w) = &s.welcome {
                self.host.os = w.info.os;
            }
            let can_control = s.welcome.as_ref().is_none_or(|w| w.can_control);
            (
                self.face(&s),
                s.notice.clone(),
                s.remote_files.clone(),
                can_control,
            )
        };
        if !self.is_live() {
            self.show_waiting(ui, &notice);
        } else if !notice.is_empty() {
            messages::banner(ui, &notice);
        } else if !can_control {
            messages::banner(ui, messages::view_only());
        }
        for press in self.bar.show(ui, window, face) {
            self.obey(press, window);
        }
        self.show_notes(ui, &offered);
        if self.is_file_over {
            messages::drop_here(ui, &self.host.name);
        }
        if self.input.is_focused {
            if self.clipboard_read_at.elapsed() > READ_CLIPBOARD_EVERY {
                self.send_clipboard();
            }
            if self.is_live() {
                ui.ctx().request_repaint_after(REFRESH_EVERY);
            }
        }
    }

    fn prepare_picture(&mut self, gpu: &Gpu, (width, height): (u32, u32)) -> bool {
        let before = self.picture_size;
        let newest = self.connection.state.lock().unwrap().picture.take();
        if let Some(p) = newest {
            self.painter.upload(&gpu.device, &gpu.queue, &p);
            self.picture_size = (p.w, p.h);
        }
        let surface = (width as f32, height as f32);
        let (w, h) = self.picture_size;
        self.picture_area = fit((w as f32, h as f32), surface);
        self.painter.place(&gpu.queue, self.picture_area, surface);
        self.picture_size != before
    }

    fn paint_picture(&self, pass: &mut wgpu::RenderPass<'static>) {
        if self.picture_size.0 > 0 && !matches!(self.phase, Phase::Ended(..)) {
            self.painter.paint(pass);
        }
    }

    fn background(&self, dark: bool) -> Color32 {
        if self.is_live() {
            AROUND_THE_PICTURE
        } else {
            Palette::new(dark).background
        }
    }

    fn update_cursor(&mut self, event_loop: &ActiveEventLoop, window: &Window) {
        {
            let s = self.connection.state.lock().unwrap();
            if s.cursor_version != self.cursor_version {
                self.cursor_version = s.cursor_version;
                self.cursor.load(event_loop, s.cursor.as_ref());
            }
        }
        self.cursor.apply(window, self.owns_cursor());
    }

    fn owns_cursor(&self) -> bool {
        self.input.is_on_the_picture && self.is_live()
    }

    #[cfg(target_os = "linux")]
    fn wants_to_close(&self) -> bool {
        self.wants_to_close
    }

    fn closed(&mut self) {
        self.release_all();
        self.connection.close();
        let nobody_keeps_the_disks = agent::ask(&agent::Cmd::State).is_err();
        if nobody_keeps_the_disks {
            disk::close_all();
        }
        self.keep_choices();
    }
}

fn is_mac(os: Os) -> bool {
    os == Os::Mac
}
