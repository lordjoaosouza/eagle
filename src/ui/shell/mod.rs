mod gpu;
mod live;
mod surface;

pub use gpu::Gpu;

use super::theme::Palette;
use crate::i18n::Msg;
use crate::log;
use crate::t;
use live::Live;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

#[derive(Clone, Copy, Debug)]
pub enum Wake {
    Interface,
    Picture,
}

pub type Waker = EventLoopProxy<Wake>;

pub trait View {
    fn ui(&mut self, ui: &mut egui::Ui, window: &Window);

    fn handle_event(&mut self, _: &WindowEvent, _: &Window, _: &egui::Context) -> bool {
        false
    }

    fn prepare_picture(&mut self, _: &Gpu, _size: (u32, u32)) -> bool {
        false
    }

    fn paint_picture(&self, _: &mut wgpu::RenderPass<'static>) {}

    fn update_cursor(&mut self, _: &ActiveEventLoop, _: &Window) {}

    fn owns_cursor(&self) -> bool {
        false
    }

    fn background(&self, dark: bool) -> egui::Color32 {
        Palette::new(dark).background
    }

    #[cfg(target_os = "linux")]
    fn content_height(&self) -> Option<f32> {
        None
    }

    fn wants_to_close(&self) -> bool {
        false
    }

    fn closed(&mut self) {}
}

pub struct Options {
    pub title: String,
    pub size: (f64, f64),
    pub smallest: (f64, f64),
}

struct Shell<V, F> {
    options: Options,
    make_view: Option<F>,
    waker: Waker,
    open: Option<(Live, V)>,
    repaint_at: Option<Instant>,
    picture_is_due: bool,
    is_covered: bool,
}

pub fn run<V: View>(options: Options, make_view: impl FnOnce(Waker, &Gpu) -> V) -> Result<(), Msg> {
    let mut events = EventLoop::<Wake>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        events
            .with_activation_policy(ActivationPolicy::Regular)
            .with_default_menu(false);
    }
    let events = events.build().map_err(Msg::untranslated)?;
    let mut shell = Shell {
        options,
        make_view: Some(make_view),
        waker: events.create_proxy(),
        open: None,
        repaint_at: None,
        picture_is_due: false,
        is_covered: false,
    };
    events.run_app(&mut shell).map_err(Msg::untranslated)
}

impl<V: View, F: FnOnce(Waker, &Gpu) -> V> Shell<V, F> {
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Msg> {
        let Some(make_view) = self.make_view.take() else {
            return Ok(());
        };
        let live = Live::open(event_loop, &self.options, &self.waker)?;
        let view = make_view(self.waker.clone(), live.gpu());
        self.open = Some((live, view));
        self.draw_picture();
        self.draw(event_loop);
        if let Some((live, _)) = &self.open {
            live.show();
        }
        Ok(())
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        if let Some((live, view)) = &mut self.open {
            self.repaint_at = live.draw(view, event_loop);
        }
    }

    fn draw_picture(&mut self) {
        #[cfg(target_os = "macos")]
        if let Some((live, view)) = &mut self.open
            && live.draw_picture(view).is_err()
        {
            let _ = self.waker.send_event(Wake::Picture);
        }
    }
}

impl<V: View, F: FnOnce(Waker, &Gpu) -> V> ApplicationHandler<Wake> for Shell<V, F> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_none()
            && let Err(e) = self.open(event_loop)
        {
            log::report(t!("janela", "window"), e);
            event_loop.exit();
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. })
            && let Some((live, _)) = &self.open
        {
            self.repaint_at = None;
            live.request_redraw();
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, wake: Wake) {
        let Some((live, _)) = &self.open else { return };
        if matches!(wake, Wake::Picture) && cfg!(target_os = "macos") {
            self.picture_is_due = true;
        } else {
            live.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.as_ref().is_some_and(|(_, v)| v.wants_to_close()) {
            return event_loop.exit();
        }
        if std::mem::take(&mut self.picture_is_due) && !self.is_covered {
            self.draw_picture();
        }
        event_loop.set_control_flow(
            self.repaint_at
                .map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
        );
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some((live, view)) = &mut self.open else {
            return;
        };
        match &event {
            WindowEvent::RedrawRequested => {
                if !self.is_covered {
                    self.draw(event_loop);
                }
                return;
            }
            WindowEvent::CloseRequested => return event_loop.exit(),
            WindowEvent::Occluded(is_covered) => {
                self.is_covered = *is_covered;
                if !is_covered {
                    self.picture_is_due = true;
                    live.request_redraw();
                }
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                live.resize(size.width, size.height);
                self.picture_is_due = true;
            }
            WindowEvent::Focused(true) => live.refresh_theme(),
            _ => {}
        }
        live.pass_event(view, &event);
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some((_, mut view)) = self.open.take() {
            view.closed();
        }
    }
}
