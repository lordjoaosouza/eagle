use std::ffi::c_void;

pub type Id = u32;
pub const NO_ID: Id = u32::MAX;
pub const NOT_SUPPORTED: u32 = 0x8000_0000;

pub mod profile {
    pub const NONE: i32 = -1;
    pub const H264_HIGH: i32 = 7;
    pub const HEVC_MAIN: i32 = 17;
}

pub mod entrypoint {
    pub const ENCODE: u32 = 6;
    pub const ENCODE_LOW_POWER: u32 = 8;
    pub const VIDEO_PROCESSING: u32 = 10;
}

pub mod attribute {
    pub const SURFACE_FORMAT: u32 = 0;
    pub const RATE_CONTROL: u32 = 5;
    pub const PACKED_HEADERS: u32 = 10;
    pub const MAX_WIDTH: u32 = 18;
    pub const MAX_HEIGHT: u32 = 19;
    pub const PREDICTION: u32 = 39;
    pub const HEVC_FEATURES: u32 = 50;
    pub const HEVC_BLOCK_SIZES: u32 = 51;
}

pub const YUV420: u32 = 0x0000_0001;
pub const RGB32: u32 = 0x0002_0000;
pub const CONSTANT_BITRATE: u32 = 0x0000_0002;
pub const VARIABLE_BITRATE: u32 = 0x0000_0004;
pub const PACKED_SEQUENCE: u32 = 0x0000_0001;
pub const PACKED_PICTURE: u32 = 0x0000_0002;
pub const PACKED_SLICE: u32 = 0x0000_0004;
pub const BOTH_LISTS_ALWAYS: u32 = 0x0000_0004;

pub const NV12: u32 = u32::from_le_bytes(*b"NV12");
pub const BGRX: u32 = u32::from_le_bytes(*b"BGRX");
pub const DRM_XRGB8888: u32 = u32::from_le_bytes(*b"XR24");

pub mod surface_attribute {
    pub const PIXEL_FORMAT: u32 = 1;
    pub const MEMORY_TYPE: u32 = 6;
    pub const EXTERNAL_BUFFER: u32 = 7;
    pub const ALIGNMENT: u32 = 10;
    pub const SETTABLE: u32 = 2;
    pub const DRM_PRIME: i32 = 0x4000_0000;
}

pub mod buffer {
    pub const CODED: u32 = 21;
    pub const SEQUENCE: u32 = 22;
    pub const PICTURE: u32 = 23;
    pub const SLICE: u32 = 24;
    pub const PACKED_HEADER: u32 = 25;
    pub const PACKED_HEADER_DATA: u32 = 26;
    pub const SETTING: u32 = 27;
    pub const PROCESSING: u32 = 41;
}

pub mod setting {
    pub const FRAME_RATE: u32 = 0;
    pub const RATE_CONTROL: u32 = 1;
    pub const DECODER_BUFFER: u32 = 5;
}

pub const PROGRESSIVE: i32 = 1;
pub const BT709: u32 = 2;
pub const REDUCED_RANGE: u8 = 1;
pub const FULL_RANGE: u8 = 2;
pub const CODED_BADLY: u32 = 0x0000_8200;

/// # Safety
///
/// All bits at zero must be a valid value.
pub unsafe trait Plain: Copy {
    fn blank() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ConfigAttribute {
    pub kind: u32,
    pub value: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union AttributeValue {
    pub integer: i32,
    pub pointer: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SurfaceAttribute {
    pub kind: u32,
    pub flags: u32,
    pub value_kind: u32,
    pub value: AttributeValue,
}

impl SurfaceAttribute {
    const INTEGER: u32 = 1;
    const POINTER: u32 = 3;

    pub fn integer(kind: u32, integer: i32) -> Self {
        SurfaceAttribute {
            kind,
            flags: surface_attribute::SETTABLE,
            value_kind: Self::INTEGER,
            value: AttributeValue { integer },
        }
    }

    pub fn pointer<T>(kind: u32, target: &mut T) -> Self {
        SurfaceAttribute {
            kind,
            flags: surface_attribute::SETTABLE,
            value_kind: Self::POINTER,
            value: AttributeValue {
                pointer: (&raw mut *target).cast(),
            },
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ImageFormat {
    pub fourcc: u32,
    pub byte_order: u32,
    pub bits_per_pixel: u32,
    pub depth: u32,
    pub masks: [u32; 4],
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Image {
    pub id: Id,
    pub format: ImageFormat,
    pub buffer: Id,
    pub width: u16,
    pub height: u16,
    pub size: u32,
    pub planes: u32,
    pub strides: [u32; 3],
    pub offsets: [u32; 3],
    pub palette: [u32; 3],
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DrmObject {
    pub fd: i32,
    pub size: u32,
    pub modifier: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DrmLayer {
    pub format: u32,
    pub planes: u32,
    pub objects: [u32; 4],
    pub offsets: [u32; 4],
    pub strides: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DrmSurface {
    pub fourcc: u32,
    pub width: u32,
    pub height: u32,
    pub object_count: u32,
    pub objects: [DrmObject; 4],
    pub layer_count: u32,
    pub layers: [DrmLayer; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rectangle {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ColorProperties {
    pub chroma_location: u8,
    pub range: u8,
    pub primaries: u8,
    pub transfer: u8,
    pub matrix: u8,
    pub reserved: [u8; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Processing {
    pub source: Id,
    pub source_region: *const Rectangle,
    pub source_standard: u32,
    pub target_region: *const Rectangle,
    pub background: u32,
    pub target_standard: u32,
    pub pipeline_flags: u32,
    pub filter_flags: u32,
    pub filters: [usize; 5],
    pub later_reference_count: u32,
    pub rotation: u32,
    pub blending: *const c_void,
    pub mirroring: u32,
    pub additional_targets: *const c_void,
    pub additional_target_count: u32,
    pub source_flags: u32,
    pub target_flags: u32,
    pub source_colors: ColorProperties,
    pub target_colors: ColorProperties,
    pub mode: u32,
    pub metadata: *const c_void,
    pub reserved: [u32; 16],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PackedHeader {
    pub kind: u32,
    pub bits: u32,
    pub is_escaped: u8,
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Setting<T> {
    pub kind: u32,
    pub value: T,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FrameRate {
    pub frames_per_second: u32,
    pub layer: u32,
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RateControl {
    pub bits_per_second: u32,
    pub target_percentage: u32,
    pub window_ms: u32,
    pub initial_qp: u32,
    pub min_qp: u32,
    pub basic_unit: u32,
    pub flags: u32,
    pub constant_quality: u32,
    pub max_qp: u32,
    pub quality_factor: u32,
    pub target_frame_size: u32,
    pub reserved: [u32; 4],
}

impl RateControl {
    pub const NEVER_PAD: u32 = 1 << 2;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DecoderBuffer {
    pub initial_bits: u32,
    pub bits: u32,
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CodedSegment {
    pub size: u32,
    pub bit_offset: u32,
    pub status: u32,
    pub reserved: u32,
    pub data: *const u8,
    pub next: *const CodedSegment,
    pub reserved_too: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct H264Reference {
    pub surface: Id,
    pub frame_num: u32,
    pub flags: u32,
    pub top_order: i32,
    pub bottom_order: i32,
    pub reserved: [u32; 4],
}

impl H264Reference {
    pub const SHORT_TERM: u32 = 0x08;

    pub fn none() -> Self {
        H264Reference {
            surface: NO_ID,
            flags: 0x01,
            ..Self::blank()
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct H264Sequence {
    pub id: u8,
    pub level: u8,
    pub intra_period: u32,
    pub idr_period: u32,
    pub reference_distance: u32,
    pub bits_per_second: u32,
    pub reference_frames: u32,
    pub width_in_blocks: u16,
    pub height_in_blocks: u16,
    pub fields: u32,
    pub extra_luma_depth: u8,
    pub extra_chroma_depth: u8,
    pub order_cycle_frames: u8,
    pub order_offsets: [i32; 258],
    pub is_cropped: u8,
    pub crop_left: u32,
    pub crop_right: u32,
    pub crop_top: u32,
    pub crop_bottom: u32,
    pub has_usability: u8,
    pub usability: u32,
    pub aspect_ratio: u8,
    pub aspect_size: [u32; 2],
    pub tick_units: u32,
    pub tick_scale: u32,
    pub reserved: [u32; 4],
}

impl H264Sequence {
    pub const CHROMA_420: u32 = 1;
    pub const FRAMES_ONLY: u32 = 1 << 2;
    pub const DIRECT_8X8: u32 = 1 << 5;
    pub const FRAME_NUM_BITS_PLACE: u32 = 6;
    pub const ORDER_KIND_PLACE: u32 = 10;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct H264Picture {
    pub current: H264Reference,
    pub references: [H264Reference; 16],
    pub output: Id,
    pub picture_set: u8,
    pub sequence_set: u8,
    pub last_picture: u8,
    pub frame_num: u16,
    pub initial_qp: u8,
    pub last_index_list0: u8,
    pub last_index_list1: u8,
    pub cb_qp_offset: i8,
    pub cr_qp_offset: i8,
    pub fields: u32,
    pub reserved: [u32; 4],
}

impl H264Picture {
    pub const IS_KEY: u32 = 1;
    pub const IS_REFERENCE: u32 = 1 << 1;
    pub const CABAC: u32 = 1 << 3;
    pub const TRANSFORM_8X8: u32 = 1 << 8;
    pub const DEBLOCKING_CONTROL: u32 = 1 << 9;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct H264Slice {
    pub first_block: u32,
    pub blocks: u32,
    pub block_settings: Id,
    pub kind: u8,
    pub picture_set: u8,
    pub idr_id: u16,
    pub order_low_bits: u16,
    pub order_deltas: [i32; 3],
    pub direct_spatial: u8,
    pub overrides_last_index: u8,
    pub last_index_list0: u8,
    pub last_index_list1: u8,
    pub list0: [H264Reference; 32],
    pub list1: [H264Reference; 32],
    pub weights: [u16; 389],
    pub cabac_table: u8,
    pub qp_delta: i8,
    pub deblocking_off: u8,
    pub alpha_offset: i8,
    pub beta_offset: i8,
    pub reserved: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HevcReference {
    pub surface: Id,
    pub order: i32,
    pub flags: u32,
    pub reserved: [u32; 4],
}

impl HevcReference {
    pub const EARLIER: u32 = 0x10;

    pub fn none() -> Self {
        HevcReference {
            surface: NO_ID,
            flags: 0x01,
            ..Self::blank()
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HevcSequence {
    pub profile: u8,
    pub level: u8,
    pub tier: u8,
    pub intra_period: u32,
    pub idr_period: u32,
    pub reference_distance: u32,
    pub bits_per_second: u32,
    pub width: u16,
    pub height: u16,
    pub fields: u32,
    pub min_coding_block: u8,
    pub coding_block_range: u8,
    pub min_transform_block: u8,
    pub transform_block_range: u8,
    pub inter_depth: u8,
    pub intra_depth: u8,
    pub raw_blocks: [u32; 4],
    pub has_usability: u8,
    pub usability: u32,
    pub aspect_ratio: u8,
    pub aspect_size: [u32; 2],
    pub tick_units: u32,
    pub tick_scale: u32,
    pub segmentation: u16,
    pub size_limits: [u8; 2],
    pub screen_content: u32,
    pub reserved: [u32; 7],
}

impl HevcSequence {
    pub const CHROMA_420: u32 = 1;
    pub const SAMPLE_OFFSET: u32 = 1 << 12;
    pub const LOW_DELAY: u32 = 1 << 16;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HevcPicture {
    pub current: HevcReference,
    pub references: [HevcReference; 15],
    pub output: Id,
    pub collocated: u8,
    pub last_picture: u8,
    pub initial_qp: u8,
    pub qp_delta_depth: u8,
    pub cb_qp_offset: i8,
    pub cr_qp_offset: i8,
    pub tiles: [u8; 42],
    pub parallel_merge: u8,
    pub max_tree_bits: u8,
    pub last_index_list0: u8,
    pub last_index_list1: u8,
    pub picture_set: u8,
    pub unit_kind: u8,
    pub fields: u32,
    pub hierarchy: u8,
    pub reserved: u8,
    pub screen_content: u16,
    pub reserved_too: [u32; 15],
}

impl HevcPicture {
    pub const NO_COLLOCATED: u8 = 0xff;
    pub const IS_KEY: u32 = 1;
    pub const KIND_PLACE: u32 = 1;
    pub const IS_REFERENCE: u32 = 1 << 4;
    pub const TRANSFORM_SKIP: u32 = 1 << 8;
    pub const QP_DELTA: u32 = 1 << 9;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HevcSlice {
    pub first_block: u32,
    pub blocks: u32,
    pub kind: u8,
    pub picture_set: u8,
    pub last_index_list0: u8,
    pub last_index_list1: u8,
    pub list0: [HevcReference; 15],
    pub list1: [HevcReference; 15],
    pub weights: [u8; 182],
    pub merge_candidates: u8,
    pub qp_delta: i8,
    pub cb_qp_offset: i8,
    pub cr_qp_offset: i8,
    pub beta_offset: i8,
    pub tc_offset: i8,
    pub fields: u32,
    pub weight_table: [u32; 2],
    pub reserved: [u32; 6],
}

impl HevcSlice {
    pub const IS_LAST: u32 = 1;
    pub const LUMA_OFFSET: u32 = 1 << 5;
    pub const CHROMA_OFFSET: u32 = 1 << 6;
}

macro_rules! plain {
    ($($name:ident),* $(,)?) => { $(unsafe impl Plain for $name {})* };
}

plain!(
    ColorProperties,
    ConfigAttribute,
    DecoderBuffer,
    DrmLayer,
    DrmObject,
    DrmSurface,
    FrameRate,
    H264Picture,
    H264Reference,
    H264Sequence,
    H264Slice,
    HevcPicture,
    HevcReference,
    HevcSequence,
    HevcSlice,
    Image,
    ImageFormat,
    PackedHeader,
    Processing,
    RateControl,
);

unsafe impl<T: Plain> Plain for Setting<T> {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn sizes_match_the_headers_of_libva() {
        let sizes = [
            size_of::<SurfaceAttribute>(),
            size_of::<Image>(),
            size_of::<DrmSurface>(),
            size_of::<Processing>(),
            size_of::<PackedHeader>(),
            size_of::<FrameRate>(),
            size_of::<RateControl>(),
            size_of::<DecoderBuffer>(),
            size_of::<CodedSegment>(),
            size_of::<H264Sequence>(),
            size_of::<H264Picture>(),
            size_of::<H264Slice>(),
            size_of::<HevcSequence>(),
            size_of::<HevcPicture>(),
            size_of::<HevcSlice>(),
        ];
        let in_the_headers = [
            24, 120, 312, 224, 28, 24, 60, 24, 48, 1132, 648, 3140, 116, 576, 1076,
        ];
        assert_eq!(sizes, in_the_headers);
    }

    #[test]
    fn fields_are_where_libva_reads_them() {
        assert_eq!(offset_of!(SurfaceAttribute, value_kind), 8);
        assert_eq!(offset_of!(SurfaceAttribute, value), 16);
        assert_eq!(offset_of!(Image, buffer), 52);
        assert_eq!(offset_of!(Image, strides), 68);
        assert_eq!(offset_of!(Image, offsets), 80);
        assert_eq!(offset_of!(DrmSurface, layers), 84);
        assert_eq!(offset_of!(Processing, target_region), 24);
        assert_eq!(offset_of!(Processing, target_standard), 36);
        assert_eq!(offset_of!(Processing, rotation), 92);
        assert_eq!(offset_of!(Processing, source_flags), 124);
        assert_eq!(offset_of!(Processing, source_colors), 132);
        assert_eq!(offset_of!(Processing, target_colors), 140);
        assert_eq!(offset_of!(Processing, metadata), 152);
        assert_eq!(offset_of!(RateControl, flags), 24);
        assert_eq!(offset_of!(CodedSegment, data), 16);

        assert_eq!(offset_of!(H264Sequence, width_in_blocks), 24);
        assert_eq!(offset_of!(H264Sequence, fields), 28);
        assert_eq!(offset_of!(H264Sequence, is_cropped), 1068);
        assert_eq!(offset_of!(H264Sequence, usability), 1092);
        assert_eq!(offset_of!(H264Sequence, tick_scale), 1112);
        assert_eq!(offset_of!(H264Picture, output), 612);
        assert_eq!(offset_of!(H264Picture, frame_num), 620);
        assert_eq!(offset_of!(H264Picture, initial_qp), 622);
        assert_eq!(offset_of!(H264Picture, fields), 628);
        assert_eq!(offset_of!(H264Slice, order_low_bits), 16);
        assert_eq!(offset_of!(H264Slice, overrides_last_index), 33);
        assert_eq!(offset_of!(H264Slice, list0), 36);
        assert_eq!(offset_of!(H264Slice, list1), 1188);
        assert_eq!(offset_of!(H264Slice, cabac_table), 3118);

        assert_eq!(offset_of!(HevcSequence, width), 20);
        assert_eq!(offset_of!(HevcSequence, min_coding_block), 28);
        assert_eq!(offset_of!(HevcSequence, has_usability), 52);
        assert_eq!(offset_of!(HevcSequence, tick_scale), 76);
        assert_eq!(offset_of!(HevcPicture, output), 448);
        assert_eq!(offset_of!(HevcPicture, parallel_merge), 500);
        assert_eq!(offset_of!(HevcPicture, unit_kind), 505);
        assert_eq!(offset_of!(HevcPicture, fields), 508);
        assert_eq!(offset_of!(HevcSlice, list0), 12);
        assert_eq!(offset_of!(HevcSlice, list1), 432);
        assert_eq!(offset_of!(HevcSlice, merge_candidates), 1034);
        assert_eq!(offset_of!(HevcSlice, fields), 1040);
    }
}
