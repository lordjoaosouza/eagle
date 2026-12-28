use crate::platform::imp::pods::{OwnedPod, choice, id, property};
use pipewire::spa::pod::{ChoiceValue, Property, PropertyFlags, Value};
use pipewire::spa::sys::*;
use pipewire::spa::utils::{ChoiceEnum, Fraction, Rectangle};

pub const LARGEST_CURSOR: usize = 384;
const USUAL_CURSOR: usize = 64;
const LINEAR: i64 = 0;
const USUAL_PICTURE: Rectangle = rectangle(1920, 1080);
const LARGEST_PICTURE: Rectangle = rectangle(16384, 16384);
const VARIABLE_RATE: Fraction = Fraction { num: 0, denom: 1 };
const UNLIMITED_RATE: Fraction = Fraction { num: 0, denom: 0 };

const fn rectangle(width: u32, height: u32) -> Rectangle {
    Rectangle { width, height }
}

const fn per_second(num: u32) -> Fraction {
    Fraction { num, denom: 1 }
}

fn range<T>(min: T, default: T, max: T) -> ChoiceEnum<T>
where
    T: pipewire::spa::pod::CanonicalFixedSizedPod,
{
    ChoiceEnum::Range { default, min, max }
}

pub fn offers(allow_dmabuf: bool) -> Vec<OwnedPod> {
    let sources: &[bool] = if allow_dmabuf {
        &[true, false]
    } else {
        &[false]
    };
    sources
        .iter()
        .flat_map(|dmabuf| [offer(*dmabuf, true), offer(*dmabuf, false)])
        .collect()
}

fn offer(is_dmabuf: bool, has_no_rate_limit: bool) -> OwnedPod {
    let size = range(rectangle(1, 1), USUAL_PICTURE, LARGEST_PICTURE);
    let fastest = if has_no_rate_limit {
        Value::Fraction(UNLIMITED_RATE)
    } else {
        let rates = range(per_second(1), per_second(120), per_second(240));
        Value::Choice(ChoiceValue::Fraction(choice(rates)))
    };
    let mut properties = vec![
        property(SPA_FORMAT_mediaType, id(SPA_MEDIA_TYPE_video)),
        property(SPA_FORMAT_mediaSubtype, id(SPA_MEDIA_SUBTYPE_raw)),
        property(SPA_FORMAT_VIDEO_format, id(SPA_VIDEO_FORMAT_BGRx)),
    ];
    if is_dmabuf {
        properties.push(Property {
            key: SPA_FORMAT_VIDEO_modifier,
            flags: PropertyFlags::MANDATORY | PropertyFlags::DONT_FIXATE,
            value: Value::Choice(ChoiceValue::Long(choice(ChoiceEnum::Enum {
                default: LINEAR,
                alternatives: vec![LINEAR],
            }))),
        });
    }
    properties.extend([
        property(
            SPA_FORMAT_VIDEO_size,
            Value::Choice(ChoiceValue::Rectangle(choice(size))),
        ),
        property(SPA_FORMAT_VIDEO_framerate, Value::Fraction(VARIABLE_RATE)),
        property(SPA_FORMAT_VIDEO_maxFramerate, fastest),
    ]);
    OwnedPod::object(SPA_TYPE_OBJECT_Format, SPA_PARAM_EnumFormat, properties)
}

pub fn wanted_buffers(is_dmabuf: bool) -> OwnedPod {
    let types = if is_dmabuf {
        1 << SPA_DATA_DmaBuf
    } else {
        1 << SPA_DATA_MemFd | 1 << SPA_DATA_MemPtr
    };
    let types = ChoiceEnum::Flags {
        default: types,
        flags: vec![],
    };
    OwnedPod::object(
        SPA_TYPE_OBJECT_ParamBuffers,
        SPA_PARAM_Buffers,
        vec![
            property(
                SPA_PARAM_BUFFERS_buffers,
                Value::Choice(ChoiceValue::Int(choice(range(3, 4, 8)))),
            ),
            property(
                SPA_PARAM_BUFFERS_dataType,
                Value::Choice(ChoiceValue::Int(choice(types))),
            ),
        ],
    )
}

pub fn wanted_cursor() -> OwnedPod {
    let bytes = |side: usize| {
        let pixels = side * side * 4;
        (size_of::<spa_meta_cursor>() + size_of::<spa_meta_bitmap>() + pixels) as i32
    };
    let size = range(bytes(1), bytes(USUAL_CURSOR), bytes(LARGEST_CURSOR));
    OwnedPod::object(
        SPA_TYPE_OBJECT_ParamMeta,
        SPA_PARAM_Meta,
        vec![
            property(SPA_PARAM_META_type, id(SPA_META_Cursor)),
            property(
                SPA_PARAM_META_size,
                Value::Choice(ChoiceValue::Int(choice(size))),
            ),
        ],
    )
}
