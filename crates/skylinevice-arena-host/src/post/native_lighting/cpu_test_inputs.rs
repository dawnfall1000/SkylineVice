//! Artificial numerical inputs for isolated CPU field assertions, NOT runtime defaults.
use super::{NumericArgs, NumericEnvironment, TimecycleNumeric};
pub fn environment() -> NumericEnvironment {
    let bank = TimecycleNumeric {
        signed_radius_scale: [[1.0; 2]; 2],
        ordinary_radius_scale: [1.0; 2],
        classified_radius_scale: [1.0; 2],
        classified_tail_scale: 1.0,
        aux_enable_threshold: 1.0,
        tail_limit: 1000.0,
        interior_tail_limit: 1000.0,
        special_tail_limit: 1000.0,
        reserved: [0; 12],
    };
    NumericEnvironment {
        camera_origin: [0.0; 4],
        cpu_thread_flags: 0,
        scalar_gate_a90e4b0: 0,
        class_gate_b3f073c: 0,
        class_gate_b3f073d: 0,
        colour_gate_b4237f0: 0,
        profile_c167119: 0,
        profile_c16711a: 0,
        aux_enabled_18d: 0,
        aux_enabled_160: 0,
        aux_bit_16d: 0,
        reserved0: [0; 3],
        aux_scale_15c: 1.0,
        fallback_scalar_a912620: 1024.0,
        reserved1: [0; 8],
        colour_scale_main: [1.0; 4],
        colour_scale_worker: [1.0; 4],
        zero_colour_fallback_be4cc40: [1.0; 4],
        packed_world_origin: [0; 4],
        main: bank,
        worker: bank,
    }
}
pub fn args() -> NumericArgs {
    NumericArgs {
        engine_slot: -1,
        current_slot: -1,
        light_lane_30c: 0,
        unused: [0; 8],
        source_dimensions: [1; 2],
        resource_mode: 1,
        previous_slot: -1,
        aux_slot: -1,
        override_selected: 0,
        depth_bin_gate: 0,
        alternate_scalar: 0,
        caller_zero_2b: 0,
        source_bit1: 0,
        shadow_list_admission: 0,
        classified_tail_gate: 0,
        frame_half_index: 0,
        unscaled_radius: 0,
        reserved_tail: [0; 3],
    }
}
