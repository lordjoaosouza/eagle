use super::bits::{Code, Element, Unit, fixed, flag, golomb};
use super::display::Display;
use super::layout::{
    BOTH_LISTS_ALWAYS, HevcPicture, HevcReference, HevcSequence, HevcSlice, Plain, attribute,
    buffer, profile,
};
use super::library::Failure;
use super::picture::{
    Dimensions, Format, Level, NO_PERIODIC_KEYS, Picture, Request, USUAL_QP, colors, header, when,
};

const PROFILE_MAIN: u32 = 1;
const COMPATIBLE_WITH_MAIN_AND_MAIN_10: u32 = 0b11 << 29;
const HIGH_TIER: u32 = 1;
const ORDER_BITS: u32 = 4;
const MERGE_CANDIDATES: u8 = 5;

const VIDEO_UNIT: u8 = 32;
const SEQUENCE_UNIT: u8 = 33;
const PICTURE_UNIT: u8 = 34;
const KEY_UNIT: u8 = 20;
const OTHER_UNIT: u8 = 1;

const SLICE_B: u8 = 0;
const SLICE_P: u8 = 1;
const SLICE_I: u8 = 2;

const fn level(code: u8, samples_per_picture: u64, samples_per_second: u64) -> Level {
    Level {
        code,
        samples_per_picture,
        samples_per_second,
    }
}

const LEVELS: [Level; 5] = [
    level(153, 8_912_896, 534_773_760),
    level(156, 8_912_896, 1_069_547_520),
    level(180, 35_651_584, 1_069_547_520),
    level(183, 35_651_584, 2_139_095_040),
    level(186, 35_651_584, 4_278_190_080),
];

const ONE_REFERENCE_AND_NO_REORDERING: [Element; 4] = [
    ("sub_layer_ordering_info_present_flag", flag(true)),
    ("max_dec_pic_buffering_minus1", golomb(1)),
    ("max_num_reorder_pics", golomb(0)),
    ("max_latency_increase_plus1", golomb(0)),
];

#[derive(Clone, Copy)]
struct Tools {
    largest_tree: u32,
    smallest_coding: u32,
    largest_transform: u32,
    smallest_transform: u32,
    inter_depth: u32,
    intra_depth: u32,
    sample_offset: bool,
    transform_skip: bool,
    needs_both_lists: bool,
}

impl Tools {
    fn of(display: &Display, entrypoint: u32) -> Result<Self, Failure> {
        let ask = |kind| display.attribute(profile::HEVC_MAIN, entrypoint, kind);
        let sizes =
            ask(attribute::HEVC_BLOCK_SIZES).ok_or(Failure::NotOffered("block sizes for HEVC"))?;
        let features = ask(attribute::HEVC_FEATURES).unwrap_or(0);
        let prediction = ask(attribute::PREDICTION).unwrap_or(0);
        let size = |place: u32| sizes >> place & 0b11;
        let is_offered = |place: u32| features >> place & 0b11 != 0;
        Ok(Tools {
            largest_tree: size(0) + 3,
            smallest_coding: size(4) + 3,
            largest_transform: size(6) + 2,
            smallest_transform: size(8) + 2,
            inter_depth: size(10),
            intra_depth: size(14),
            sample_offset: is_offered(6),
            transform_skip: is_offered(20),
            needs_both_lists: prediction & BOTH_LISTS_ALWAYS != 0,
        })
    }
}

pub struct Hevc {
    dimensions: Dimensions,
    level: u8,
    tools: Tools,
}

fn earlier(picture: &Picture) -> HevcReference {
    if picture.is_key {
        HevcReference::none()
    } else {
        HevcReference {
            surface: picture.reference,
            order: picture.since_key.cast_signed() - 1,
            flags: HevcReference::EARLIER,
            ..HevcReference::blank()
        }
    }
}

fn unit_header(kind: u8) -> [u8; 2] {
    [kind << 1, 1]
}

fn unit_kind(picture: &Picture) -> u8 {
    if picture.is_key { KEY_UNIT } else { OTHER_UNIT }
}

impl Hevc {
    pub fn new(
        display: &Display,
        entrypoint: u32,
        dimensions: Dimensions,
        fps: u32,
    ) -> Result<Self, Failure> {
        Ok(Hevc {
            dimensions,
            level: Level::smallest(&LEVELS, dimensions.coded, fps)?,
            tools: Tools::of(display, entrypoint)?,
        })
    }

    fn profile_and_level(&self) -> [Element; 11] {
        [
            ("general_profile_space", fixed(2, 0)),
            ("general_tier_flag", fixed(1, HIGH_TIER)),
            ("general_profile_idc", fixed(5, PROFILE_MAIN)),
            (
                "general_profile_compatibility_flags",
                fixed(32, COMPATIBLE_WITH_MAIN_AND_MAIN_10),
            ),
            ("general_progressive_source_flag", flag(true)),
            ("general_interlaced_source_flag", flag(false)),
            ("general_non_packed_constraint_flag", flag(true)),
            ("general_frame_only_constraint_flag", flag(true)),
            ("general_reserved_zero_bits", fixed(32, 0)),
            ("general_reserved_zero_bits", fixed(12, 0)),
            ("general_level_idc", fixed(8, self.level.into())),
        ]
    }

    fn video_header(&self) -> Unit {
        let mut syntax = vec![
            ("vps_video_parameter_set_id", fixed(4, 0)),
            ("vps_base_layer_internal_flag", flag(true)),
            ("vps_base_layer_available_flag", flag(true)),
            ("vps_max_layers_minus1", fixed(6, 0)),
            ("vps_max_sub_layers_minus1", fixed(3, 0)),
            ("vps_temporal_id_nesting_flag", flag(true)),
            ("vps_reserved_0xffff_16bits", fixed(16, 0xffff)),
        ];
        syntax.extend(self.profile_and_level());
        syntax.extend(ONE_REFERENCE_AND_NO_REORDERING);
        syntax.extend([
            ("vps_max_layer_id", fixed(6, 0)),
            ("vps_num_layer_sets_minus1", golomb(0)),
            ("vps_timing_info_present_flag", flag(false)),
            ("vps_extension_flag", flag(false)),
            ("rbsp_trailing_bits", Code::CloseByte),
        ]);
        Unit::new(&unit_header(VIDEO_UNIT), &syntax)
    }

    fn sequence_header(&self) -> Unit {
        let (width, height) = self.dimensions.coded;
        let tools = &self.tools;
        let mut syntax = vec![
            ("sps_video_parameter_set_id", fixed(4, 0)),
            ("sps_max_sub_layers_minus1", fixed(3, 0)),
            ("sps_temporal_id_nesting_flag", flag(true)),
        ];
        syntax.extend(self.profile_and_level());
        syntax.extend([
            ("sps_seq_parameter_set_id", golomb(0)),
            ("chroma_format_idc", golomb(1)),
            ("pic_width_in_luma_samples", golomb(width)),
            ("pic_height_in_luma_samples", golomb(height)),
        ]);
        syntax.extend(self.dimensions.cropping());
        syntax.extend([
            ("bit_depth_luma_minus8", golomb(0)),
            ("bit_depth_chroma_minus8", golomb(0)),
            ("log2_max_pic_order_cnt_lsb_minus4", golomb(ORDER_BITS - 4)),
        ]);
        syntax.extend(ONE_REFERENCE_AND_NO_REORDERING);
        syntax.extend([
            (
                "log2_min_luma_coding_block_size_minus3",
                golomb(tools.smallest_coding - 3),
            ),
            (
                "log2_diff_max_min_luma_coding_block_size",
                golomb(tools.largest_tree - tools.smallest_coding),
            ),
            (
                "log2_min_luma_transform_block_size_minus2",
                golomb(tools.smallest_transform - 2),
            ),
            (
                "log2_diff_max_min_luma_transform_block_size",
                golomb(tools.largest_transform - tools.smallest_transform),
            ),
            (
                "max_transform_hierarchy_depth_inter",
                golomb(tools.inter_depth),
            ),
            (
                "max_transform_hierarchy_depth_intra",
                golomb(tools.intra_depth),
            ),
            ("scaling_list_enabled_flag", flag(false)),
            ("amp_enabled_flag", flag(false)),
            (
                "sample_adaptive_offset_enabled_flag",
                flag(tools.sample_offset),
            ),
            ("pcm_enabled_flag", flag(false)),
            ("num_short_term_ref_pic_sets", golomb(1)),
            ("num_negative_pics", golomb(1)),
            ("num_positive_pics", golomb(0)),
            ("delta_poc_s0_minus1", golomb(0)),
            ("used_by_curr_pic_s0_flag", flag(true)),
            ("long_term_ref_pics_present_flag", flag(false)),
            ("sps_temporal_mvp_enabled_flag", flag(false)),
            ("strong_intra_smoothing_enabled_flag", flag(false)),
            ("vui_parameters_present_flag", flag(true)),
        ]);
        syntax.extend(colors());
        syntax.extend([
            ("neutral_chroma_indication_flag", flag(false)),
            ("field_seq_flag", flag(false)),
            ("frame_field_info_present_flag", flag(false)),
            ("default_display_window_flag", flag(false)),
            ("vui_timing_info_present_flag", flag(false)),
            ("bitstream_restriction_flag", flag(false)),
            ("sps_extension_present_flag", flag(false)),
            ("rbsp_trailing_bits", Code::CloseByte),
        ]);
        Unit::new(&unit_header(SEQUENCE_UNIT), &syntax)
    }

    fn picture_header(&self) -> Unit {
        let syntax = [
            ("pps_pic_parameter_set_id", golomb(0)),
            ("pps_seq_parameter_set_id", golomb(0)),
            ("dependent_slice_segments_enabled_flag", flag(false)),
            ("output_flag_present_flag", flag(false)),
            ("num_extra_slice_header_bits", fixed(3, 0)),
            ("sign_data_hiding_enabled_flag", flag(false)),
            ("cabac_init_present_flag", flag(false)),
            ("num_ref_idx_l0_default_active_minus1", golomb(0)),
            ("num_ref_idx_l1_default_active_minus1", golomb(0)),
            ("init_qp_minus26", golomb(0)),
            ("constrained_intra_pred_flag", flag(false)),
            (
                "transform_skip_enabled_flag",
                flag(self.tools.transform_skip),
            ),
            ("cu_qp_delta_enabled_flag", flag(true)),
            ("diff_cu_qp_delta_depth", golomb(0)),
            ("pps_cb_qp_offset", golomb(0)),
            ("pps_cr_qp_offset", golomb(0)),
            ("pps_slice_chroma_qp_offsets_present_flag", flag(false)),
            ("weighted_pred_flag", flag(false)),
            ("weighted_bipred_flag", flag(false)),
            ("transquant_bypass_enabled_flag", flag(false)),
            ("tiles_enabled_flag", flag(false)),
            ("entropy_coding_sync_enabled_flag", flag(false)),
            ("pps_loop_filter_across_slices_enabled_flag", flag(false)),
            ("deblocking_filter_control_present_flag", flag(false)),
            ("pps_scaling_list_data_present_flag", flag(false)),
            ("lists_modification_present_flag", flag(false)),
            ("log2_parallel_merge_level_minus2", golomb(0)),
            ("slice_segment_header_extension_present_flag", flag(false)),
            ("pps_extension_present_flag", flag(false)),
            ("rbsp_trailing_bits", Code::CloseByte),
        ];
        Unit::new(&unit_header(PICTURE_UNIT), &syntax)
    }

    fn slice_kind(&self, picture: &Picture) -> u8 {
        if picture.is_key {
            SLICE_I
        } else if self.tools.needs_both_lists {
            SLICE_B
        } else {
            SLICE_P
        }
    }

    fn slice_header(&self, picture: &Picture) -> Unit {
        let kind = self.slice_kind(picture);
        let mut syntax = vec![("first_slice_segment_in_pic_flag", flag(true))];
        if picture.is_key {
            syntax.push(("no_output_of_prior_pics_flag", flag(false)));
        }
        syntax.extend([
            ("slice_pic_parameter_set_id", golomb(0)),
            ("slice_type", golomb(kind.into())),
        ]);
        if !picture.is_key {
            let order = picture.since_key % (1 << ORDER_BITS);
            syntax.extend([
                ("slice_pic_order_cnt_lsb", fixed(ORDER_BITS, order)),
                ("short_term_ref_pic_set_sps_flag", flag(true)),
            ]);
        }
        if self.tools.sample_offset {
            syntax.extend([
                ("slice_sao_luma_flag", flag(true)),
                ("slice_sao_chroma_flag", flag(true)),
            ]);
        }
        if !picture.is_key {
            syntax.push(("num_ref_idx_active_override_flag", flag(false)));
            if kind == SLICE_B {
                syntax.push(("mvd_l1_zero_flag", flag(false)));
            }
            syntax.push(("five_minus_max_num_merge_cand", golomb(0)));
        }
        syntax.extend([
            ("slice_qp_delta", golomb(0)),
            ("byte_alignment", Code::CloseByte),
        ]);
        Unit::new(&unit_header(unit_kind(picture)), &syntax)
    }

    fn sequence(&self, picture: &Picture) -> HevcSequence {
        let (width, height) = self.dimensions.coded;
        let tools = &self.tools;
        HevcSequence {
            profile: PROFILE_MAIN as u8,
            level: self.level,
            tier: HIGH_TIER as u8,
            intra_period: NO_PERIODIC_KEYS,
            idr_period: NO_PERIODIC_KEYS,
            reference_distance: 1,
            bits_per_second: picture.bitrate,
            width: width as u16,
            height: height as u16,
            fields: HevcSequence::CHROMA_420
                | HevcSequence::LOW_DELAY
                | when(tools.sample_offset, HevcSequence::SAMPLE_OFFSET),
            min_coding_block: (tools.smallest_coding - 3) as u8,
            coding_block_range: (tools.largest_tree - tools.smallest_coding) as u8,
            min_transform_block: (tools.smallest_transform - 2) as u8,
            transform_block_range: (tools.largest_transform - tools.smallest_transform) as u8,
            inter_depth: tools.inter_depth as u8,
            intra_depth: tools.intra_depth as u8,
            ..HevcSequence::blank()
        }
    }

    fn picture(&self, picture: &Picture) -> HevcPicture {
        let mut references = [HevcReference::none(); 15];
        references[0] = earlier(picture);
        let kind = 1 + u32::from(SLICE_I - self.slice_kind(picture));
        HevcPicture {
            current: HevcReference {
                surface: picture.target,
                order: picture.since_key.cast_signed(),
                ..HevcReference::blank()
            },
            references,
            output: picture.output,
            collocated: HevcPicture::NO_COLLOCATED,
            initial_qp: USUAL_QP,
            unit_kind: unit_kind(picture),
            fields: when(picture.is_key, HevcPicture::IS_KEY)
                | kind << HevcPicture::KIND_PLACE
                | HevcPicture::IS_REFERENCE
                | HevcPicture::QP_DELTA
                | when(self.tools.transform_skip, HevcPicture::TRANSFORM_SKIP),
            ..HevcPicture::blank()
        }
    }

    fn slice(&self, picture: &Picture) -> HevcSlice {
        let (width, height) = self.dimensions.coded;
        let tree = 1 << self.tools.largest_tree;
        let kind = self.slice_kind(picture);
        let mut lists = [[HevcReference::none(); 15]; 2];
        lists[0][0] = earlier(picture);
        if kind == SLICE_B {
            lists[1][0] = earlier(picture);
        }
        HevcSlice {
            blocks: width.div_ceil(tree) * height.div_ceil(tree),
            kind,
            list0: lists[0],
            list1: lists[1],
            merge_candidates: MERGE_CANDIDATES,
            fields: HevcSlice::IS_LAST
                | when(
                    self.tools.sample_offset,
                    HevcSlice::LUMA_OFFSET | HevcSlice::CHROMA_OFFSET,
                ),
            ..HevcSlice::blank()
        }
    }
}

impl Format for Hevc {
    fn describe(&self, picture: &Picture, request: &mut Request) -> Result<(), Failure> {
        if picture.is_key {
            request.add(buffer::SEQUENCE, &self.sequence(picture))?;
            let sets = self.video_header().followed_by(&self.sequence_header());
            request.header(header::SEQUENCE, &sets)?;
        }
        request.add(buffer::PICTURE, &self.picture(picture))?;
        if picture.is_key {
            request.header(header::PICTURE, &self.picture_header())?;
        }
        request.header(header::SLICE, &self.slice_header(picture))?;
        request.add(buffer::SLICE, &self.slice(picture))
    }
}
