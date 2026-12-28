use super::bits::{Code, Unit, fixed, flag, golomb};
use super::layout::{H264Picture, H264Reference, H264Sequence, H264Slice, NO_ID, Plain, buffer};
use super::library::Failure;
use super::picture::{
    Dimensions, Format, Level, NO_PERIODIC_KEYS, Picture, Request, USUAL_QP, colors, header, when,
};

pub const BLOCK: u32 = 16;

const PROFILE_HIGH: u32 = 100;
const FRAMES_ONLY_AND_NO_B_SLICES: u32 = 0b0000_1100;
const FRAME_NUM_BITS: u32 = 4;
const SHOWN_IN_DECODING_ORDER: u32 = 2;
const LONGEST_MOTION: u32 = 15;

const SEQUENCE_UNIT: u8 = 0x67;
const PICTURE_UNIT: u8 = 0x68;
const KEY_UNIT: u8 = 0x65;
const OTHER_UNIT: u8 = 0x61;

const SLICE_P: u8 = 0;
const SLICE_I: u8 = 2;
const SAME_FOR_THE_WHOLE_PICTURE: u32 = 5;

const fn level(code: u8, blocks_per_picture: u64, blocks_per_second: u64) -> Level {
    const SAMPLES: u64 = (BLOCK * BLOCK) as u64;
    Level {
        code,
        samples_per_picture: blocks_per_picture * SAMPLES,
        samples_per_second: blocks_per_second * SAMPLES,
    }
}

const LEVELS: [Level; 5] = [
    level(51, 36_864, 983_040),
    level(52, 36_864, 2_073_600),
    level(60, 139_264, 4_177_920),
    level(61, 139_264, 8_355_840),
    level(62, 139_264, 16_711_680),
];

pub struct H264 {
    dimensions: Dimensions,
    level: u8,
}

fn slice_kind(picture: &Picture) -> u8 {
    if picture.is_key { SLICE_I } else { SLICE_P }
}

fn frame_num(since_key: u32) -> u32 {
    since_key % (1 << FRAME_NUM_BITS)
}

fn idr_id(picture: &Picture) -> u32 {
    picture.keys_before % 2
}

fn short_term(surface: u32, since_key: u32) -> H264Reference {
    let order = since_key.cast_signed() * 2;
    H264Reference {
        surface,
        frame_num: frame_num(since_key),
        flags: H264Reference::SHORT_TERM,
        top_order: order,
        bottom_order: order,
        ..H264Reference::blank()
    }
}

fn earlier(picture: &Picture) -> H264Reference {
    if picture.is_key {
        H264Reference::none()
    } else {
        short_term(picture.reference, picture.since_key - 1)
    }
}

fn picture_header() -> Unit {
    let syntax = [
        ("pic_parameter_set_id", golomb(0)),
        ("seq_parameter_set_id", golomb(0)),
        ("entropy_coding_mode_flag", flag(true)),
        ("bottom_field_pic_order_in_frame_present_flag", flag(false)),
        ("num_slice_groups_minus1", golomb(0)),
        ("num_ref_idx_l0_default_active_minus1", golomb(0)),
        ("num_ref_idx_l1_default_active_minus1", golomb(0)),
        ("weighted_pred_flag", flag(false)),
        ("weighted_bipred_idc", fixed(2, 0)),
        ("pic_init_qp_minus26", golomb(0)),
        ("pic_init_qs_minus26", golomb(0)),
        ("chroma_qp_index_offset", golomb(0)),
        ("deblocking_filter_control_present_flag", flag(true)),
        ("constrained_intra_pred_flag", flag(false)),
        ("redundant_pic_cnt_present_flag", flag(false)),
        ("transform_8x8_mode_flag", flag(true)),
        ("pic_scaling_matrix_present_flag", flag(false)),
        ("second_chroma_qp_index_offset", golomb(0)),
        ("rbsp_trailing_bits", Code::CloseByte),
    ];
    Unit::new(&[PICTURE_UNIT], &syntax)
}

fn slice_header(picture: &Picture) -> Unit {
    let kind = u32::from(slice_kind(picture)) + SAME_FOR_THE_WHOLE_PICTURE;
    let mut syntax = vec![
        ("first_mb_in_slice", golomb(0)),
        ("slice_type", golomb(kind)),
        ("pic_parameter_set_id", golomb(0)),
        (
            "frame_num",
            fixed(FRAME_NUM_BITS, frame_num(picture.since_key)),
        ),
    ];
    let unit = if picture.is_key {
        syntax.extend([
            ("idr_pic_id", golomb(idr_id(picture))),
            ("no_output_of_prior_pics_flag", flag(false)),
            ("long_term_reference_flag", flag(false)),
        ]);
        KEY_UNIT
    } else {
        syntax.extend([
            ("num_ref_idx_active_override_flag", flag(false)),
            ("ref_pic_list_modification_flag_l0", flag(false)),
            ("adaptive_ref_pic_marking_mode_flag", flag(false)),
            ("cabac_init_idc", golomb(0)),
        ]);
        OTHER_UNIT
    };
    syntax.extend([
        ("slice_qp_delta", golomb(0)),
        ("disable_deblocking_filter_idc", golomb(0)),
        ("slice_alpha_c0_offset_div2", golomb(0)),
        ("slice_beta_offset_div2", golomb(0)),
    ]);
    Unit::new(&[unit], &syntax)
}

impl H264 {
    pub fn new(dimensions: Dimensions, fps: u32) -> Result<Self, Failure> {
        Ok(H264 {
            dimensions,
            level: Level::smallest(&LEVELS, dimensions.coded, fps)?,
        })
    }

    fn blocks(&self) -> (u32, u32) {
        let (width, height) = self.dimensions.coded;
        (width / BLOCK, height / BLOCK)
    }

    fn sequence_header(&self) -> Unit {
        let (width, height) = self.blocks();
        let mut syntax = vec![
            ("profile_idc", fixed(8, PROFILE_HIGH)),
            (
                "constraint_set_flags",
                fixed(8, FRAMES_ONLY_AND_NO_B_SLICES),
            ),
            ("level_idc", fixed(8, self.level.into())),
            ("seq_parameter_set_id", golomb(0)),
            ("chroma_format_idc", golomb(1)),
            ("bit_depth_luma_minus8", golomb(0)),
            ("bit_depth_chroma_minus8", golomb(0)),
            ("qpprime_y_zero_transform_bypass_flag", flag(false)),
            ("seq_scaling_matrix_present_flag", flag(false)),
            ("log2_max_frame_num_minus4", golomb(FRAME_NUM_BITS - 4)),
            ("pic_order_cnt_type", golomb(SHOWN_IN_DECODING_ORDER)),
            ("max_num_ref_frames", golomb(1)),
            ("gaps_in_frame_num_value_allowed_flag", flag(false)),
            ("pic_width_in_mbs_minus1", golomb(width - 1)),
            ("pic_height_in_map_units_minus1", golomb(height - 1)),
            ("frame_mbs_only_flag", flag(true)),
            ("direct_8x8_inference_flag", flag(true)),
        ];
        syntax.extend(self.dimensions.cropping());
        syntax.push(("vui_parameters_present_flag", flag(true)));
        syntax.extend(colors());
        syntax.extend([
            ("timing_info_present_flag", flag(false)),
            ("nal_hrd_parameters_present_flag", flag(false)),
            ("vcl_hrd_parameters_present_flag", flag(false)),
            ("pic_struct_present_flag", flag(false)),
            ("bitstream_restriction_flag", flag(true)),
            ("motion_vectors_over_pic_boundaries_flag", flag(true)),
            ("max_bytes_per_pic_denom", golomb(0)),
            ("max_bits_per_mb_denom", golomb(0)),
            ("log2_max_mv_length_horizontal", golomb(LONGEST_MOTION)),
            ("log2_max_mv_length_vertical", golomb(LONGEST_MOTION)),
            ("max_num_reorder_frames", golomb(0)),
            ("max_dec_frame_buffering", golomb(1)),
            ("rbsp_trailing_bits", Code::CloseByte),
        ]);
        Unit::new(&[SEQUENCE_UNIT], &syntax)
    }

    fn sequence(&self, picture: &Picture) -> H264Sequence {
        let (width, height) = self.blocks();
        let (right, bottom) = self.dimensions.hidden_chroma();
        H264Sequence {
            level: self.level,
            intra_period: NO_PERIODIC_KEYS,
            idr_period: NO_PERIODIC_KEYS,
            reference_distance: 1,
            bits_per_second: picture.bitrate,
            reference_frames: 1,
            width_in_blocks: width as u16,
            height_in_blocks: height as u16,
            fields: H264Sequence::CHROMA_420
                | H264Sequence::FRAMES_ONLY
                | H264Sequence::DIRECT_8X8
                | (FRAME_NUM_BITS - 4) << H264Sequence::FRAME_NUM_BITS_PLACE
                | SHOWN_IN_DECODING_ORDER << H264Sequence::ORDER_KIND_PLACE,
            is_cropped: u8::from((right, bottom) != (0, 0)),
            crop_right: right,
            crop_bottom: bottom,
            ..H264Sequence::blank()
        }
    }

    fn picture(picture: &Picture) -> H264Picture {
        let mut references = [H264Reference::none(); 16];
        references[0] = earlier(picture);
        H264Picture {
            current: short_term(picture.target, picture.since_key),
            references,
            output: picture.output,
            frame_num: frame_num(picture.since_key) as u16,
            initial_qp: USUAL_QP,
            fields: when(picture.is_key, H264Picture::IS_KEY)
                | H264Picture::IS_REFERENCE
                | H264Picture::CABAC
                | H264Picture::TRANSFORM_8X8
                | H264Picture::DEBLOCKING_CONTROL,
            ..H264Picture::blank()
        }
    }

    fn slice(&self, picture: &Picture) -> H264Slice {
        let (width, height) = self.blocks();
        let mut list0 = [H264Reference::none(); 32];
        list0[0] = earlier(picture);
        H264Slice {
            blocks: width * height,
            block_settings: NO_ID,
            kind: slice_kind(picture),
            idr_id: idr_id(picture) as u16,
            list0,
            list1: [H264Reference::none(); 32],
            ..H264Slice::blank()
        }
    }
}

impl Format for H264 {
    fn describe(&self, picture: &Picture, request: &mut Request) -> Result<(), Failure> {
        if picture.is_key {
            request.add(buffer::SEQUENCE, &self.sequence(picture))?;
            request.header(header::SEQUENCE, &self.sequence_header())?;
        }
        request.add(buffer::PICTURE, &Self::picture(picture))?;
        if picture.is_key {
            request.header(header::PICTURE, &picture_header())?;
        }
        request.header(header::SLICE, &slice_header(picture))?;
        request.add(buffer::SLICE, &self.slice(picture))
    }
}
