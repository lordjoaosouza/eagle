use super::cursor::{Announced, announced_cursor};
use crate::platform::Sink;
use crate::platform::imp::encode::{Frame, Source};
use crate::proto::CursorShape;
use pipewire::spa::sys::{SPA_CHUNK_FLAG_CORRUPTED, SPA_DATA_DmaBuf, spa_buffer, spa_data};
use pipewire::stream::Stream;
use pipewire::sys::pw_buffer;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::Arc;

const PIXEL_BYTES: u32 = 4;

#[derive(Clone, Copy)]
pub struct Format {
    pub size: (u32, u32),
    pub dmabuf_modifier: Option<u64>,
}

pub struct Buffers {
    pub format: Option<Format>,
    held: *mut pw_buffer,
    last_number: usize,
    cursor: Option<CursorShape>,
    sink: Arc<dyn Sink>,
}

impl Buffers {
    pub fn new(sink: Arc<dyn Sink>) -> Self {
        Buffers {
            format: None,
            held: null_mut(),
            last_number: 0,
            cursor: None,
            sink,
        }
    }

    pub fn number(&mut self, buffer: *mut pw_buffer) {
        self.last_number += 1;
        unsafe { (*buffer).user_data = self.last_number as *mut c_void };
    }

    pub fn forget(&mut self, buffer: *mut pw_buffer) -> bool {
        let was_held = self.held == buffer;
        if was_held {
            self.held = null_mut();
        }
        was_held
    }

    pub fn take_newest(&mut self, stream: &Stream) -> bool {
        let before = self.held;
        loop {
            let buffer = unsafe { stream.dequeue_raw_buffer() };
            if buffer.is_null() {
                break;
            }
            let content = unsafe { &*(*buffer).buffer };
            self.follow_cursor(content);
            let spare = if unsafe { has_picture(content) } {
                std::mem::replace(&mut self.held, buffer)
            } else {
                buffer
            };
            if !spare.is_null() {
                unsafe { stream.queue_raw_buffer(spare) };
            }
        }
        self.held != before
    }

    fn follow_cursor(&mut self, buffer: &spa_buffer) {
        let shape = match unsafe { announced_cursor(buffer) } {
            Announced::NoChange => return,
            Announced::Hidden => None,
            Announced::Shape(shape) => Some(shape),
        };
        if shape != self.cursor {
            self.cursor = shape;
            self.sink.cursor(self.cursor.clone());
        }
    }

    pub fn newest_frame(&self) -> Option<Frame<'_>> {
        let format = self.format?;
        let (width, height) = format.size;
        let held = unsafe { self.held.as_ref() }?;
        let data: &spa_data = unsafe { (*held.buffer).datas.as_ref() }?;
        let chunk = unsafe { data.chunk.as_ref() }?;
        let stride = u32::try_from(chunk.stride).ok()?;
        if stride < width * PIXEL_BYTES {
            return None;
        }
        let source = if data.type_ == SPA_DATA_DmaBuf {
            Source::DmaBuf {
                fd: data.fd as i32,
                number: held.user_data as u64,
                modifier: format.dmabuf_modifier.unwrap_or_default(),
            }
        } else {
            let offset = chunk.offset as usize;
            let length = stride as usize * height as usize;
            if data.data.is_null() || offset + length > data.maxsize as usize {
                return None;
            }
            let start = unsafe { data.data.cast::<u8>().add(offset) };
            Source::Memory(unsafe { std::slice::from_raw_parts(start, length) })
        };
        Some(Frame {
            size: format.size,
            stride,
            source,
        })
    }
}

unsafe fn has_picture(buffer: &spa_buffer) -> bool {
    if buffer.n_datas == 0 {
        return false;
    }
    let data = unsafe { &*buffer.datas };
    let Some(chunk) = (unsafe { data.chunk.as_ref() }) else {
        return false;
    };
    let is_corrupted = chunk.flags & SPA_CHUNK_FLAG_CORRUPTED as i32 != 0;
    !is_corrupted && (data.type_ == SPA_DATA_DmaBuf || chunk.size > 0)
}
