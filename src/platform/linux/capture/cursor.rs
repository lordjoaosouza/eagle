use super::formats::LARGEST_CURSOR;
use crate::platform::unpremultiply;
use crate::proto::CursorShape;
use pipewire::spa::sys::*;

const PIXEL_BYTES: usize = 4;
const CURSOR_BYTES: usize = size_of::<spa_meta_cursor>();
const BITMAP_BYTES: usize = size_of::<spa_meta_bitmap>();

pub enum Announced {
    NoChange,
    Hidden,
    Shape(CursorShape),
}

pub unsafe fn announced_cursor(buffer: &spa_buffer) -> Announced {
    unsafe { read(buffer) }.unwrap_or(Announced::NoChange)
}

unsafe fn read(buffer: &spa_buffer) -> Option<Announced> {
    if buffer.n_metas == 0 {
        return None;
    }
    let metas = unsafe { std::slice::from_raw_parts(buffer.metas, buffer.n_metas as usize) };
    let meta = metas
        .iter()
        .find(|m| m.type_ == SPA_META_Cursor && m.size as usize >= CURSOR_BYTES)?;
    let size = meta.size as usize;
    let cursor = unsafe { &*meta.data.cast::<spa_meta_cursor>() };
    let bitmap_at = cursor.bitmap_offset as usize;
    if cursor.id == 0 || bitmap_at < CURSOR_BYTES || bitmap_at + BITMAP_BYTES > size {
        return None;
    }
    let start = unsafe { meta.data.cast::<u8>().add(bitmap_at) };
    let bitmap = unsafe { &*start.cast::<spa_meta_bitmap>() };
    let (width, height) = (bitmap.size.width as usize, bitmap.size.height as usize);
    if bitmap.format == 0 || width == 0 || height == 0 {
        return Some(Announced::Hidden);
    }
    let stride = usize::try_from(bitmap.stride).ok()?;
    let pixels_at = bitmap.offset as usize;
    if width > LARGEST_CURSOR
        || height > LARGEST_CURSOR
        || stride < width * PIXEL_BYTES
        || bitmap_at + pixels_at + stride * height > size
    {
        return None;
    }
    let pixels = unsafe { std::slice::from_raw_parts(start.add(pixels_at), stride * height) };
    let mut rgba = to_rgba(pixels, stride, width, channel_order(bitmap.format)?);
    unpremultiply(&mut rgba);
    Some(Announced::Shape(CursorShape {
        w: width as u16,
        h: height as u16,
        hot_x: cursor.hotspot.x.max(0) as u16,
        hot_y: cursor.hotspot.y.max(0) as u16,
        scale: 1.0,
        rgba,
    }))
}

fn channel_order(format: u32) -> Option<[usize; PIXEL_BYTES]> {
    match format {
        SPA_VIDEO_FORMAT_RGBA => Some([0, 1, 2, 3]),
        SPA_VIDEO_FORMAT_BGRA => Some([2, 1, 0, 3]),
        SPA_VIDEO_FORMAT_ARGB => Some([1, 2, 3, 0]),
        SPA_VIDEO_FORMAT_ABGR => Some([3, 2, 1, 0]),
        _ => None,
    }
}

fn to_rgba(pixels: &[u8], stride: usize, width: usize, order: [usize; PIXEL_BYTES]) -> Vec<u8> {
    pixels
        .chunks_exact(stride)
        .flat_map(|row| row[..width * PIXEL_BYTES].as_chunks::<PIXEL_BYTES>().0)
        .flat_map(|pixel| order.map(|channel| pixel[channel]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_are_reordered_and_padding_is_skipped() {
        let two_rows = [3, 2, 1, 4, 99, 99, 7, 6, 5, 8, 99, 99];
        let order = channel_order(SPA_VIDEO_FORMAT_BGRA).unwrap();
        assert_eq!(to_rgba(&two_rows, 6, 1, order), [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(channel_order(0), None);
    }
}
