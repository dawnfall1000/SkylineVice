//! Diagnosis-owned native semantic ABI; not a production module installation.
//! All numerical input bits are runtime-selected. No console indices, fake
//! descriptors, original C90510 call or renderer-thread-state mirror.
#![allow(dead_code)]
use std::mem::{offset_of, size_of};

#[derive(Clone, Copy)]
#[repr(C)]
pub struct TimecycleNumeric {
    /// Original bank+3D0,3D4,3D8,3DC; sign-selected row of two scales.
    pub signed_radius_scale: [[f32; 2]; 2],
    /// Original D799948 / D79B008, then D79994C / D79B00C.
    pub ordinary_radius_scale: [f32; 2],
    /// Original D7999C0/C4 or D79B080/84.
    pub classified_radius_scale: [f32; 2],
    pub classified_tail_scale: f32, // D7999BC / D79B07C
    pub aux_enable_threshold: f32,  // D7999B4 / D79B074
    pub tail_limit: f32,            // D7999A0 / D79B060
    pub interior_tail_limit: f32,   // D7999A4 / D79B064
    pub special_tail_limit: f32,    // D7999A8 / D79B068
    pub reserved: [u8; 12],
}

#[derive(Clone, Copy)]
#[repr(C, align(16))]
pub struct NumericEnvironment {
    pub camera_origin: [f32; 4],
    /// Ordinary game CPU flags at fs:0 minus F0, captured under ProducerBorrow.
    pub cpu_thread_flags: u32,
    pub scalar_gate_a90e4b0: u8,
    pub class_gate_b3f073c: u8,
    pub class_gate_b3f073d: u8,
    pub colour_gate_b4237f0: u8,
    pub profile_c167119: u8,
    pub profile_c16711a: u8,
    /// Scalar fields of the actual CC360C0 publication, NOT the root object.
    pub aux_enabled_18d: u8,
    pub aux_enabled_160: u8,
    pub aux_bit_16d: u8,
    pub reserved0: [u8; 3],
    pub aux_scale_15c: f32,
    pub fallback_scalar_a912620: f32,
    pub reserved1: [u8; 8],
    /// C15F300+740 and D6FF4F0+740, selected by CPU flags &6.
    pub colour_scale_main: [f32; 4],
    pub colour_scale_worker: [f32; 4],
    pub zero_colour_fallback_be4cc40: [f32; 4],
    /// Original packed origin D8269A0, including signed halfwords12/14.
    pub packed_world_origin: [u32; 4],
    pub main: TimecycleNumeric,
    pub worker: TimecycleNumeric,
}

/// Private native transport. Numerical source names stay neutral where the
/// recovered identity is a packed engine lane, not a fully named retail field.
/// The 8 holes at0C/10 are NEVER READ by the native recipe; they are not dummy
/// descriptor arguments. No resource index enters this ABI.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct NumericArgs {
    pub engine_slot: i32,       // original args+00, E414F0 result
    pub current_slot: i32,      // original args+04, current transaction slot
    pub light_lane_30c: u32,    // original args+08, low9 in out+10
    pub unused: [u8; 8],
    pub source_dimensions: [u32; 2], // +14,+18, original converts SIGNED dwords
    pub resource_mode: u32,     // +1C: source byte42 expanded, default1
    pub previous_slot: i32,     // +20: previous history bank, missing -1
    pub aux_slot: i32,          // +24: BE77100 signed halfword expanded or -1
    pub override_selected: u8,  // +28: BE77800==1 AND bitBE77700
    pub depth_bin_gate: u8,     // +29: flag124 bit12 AND ordered L338>0
    pub alternate_scalar: u8,   // +2A: select L384 instead of L338, deferred0
    pub caller_zero_2b: u8,
    pub source_bit1: u8,        // +2C: (L80>>1)&1
    pub shadow_list_admission: u8, // +2D: producer's v938, kept distinct
    pub classified_tail_gate: u8,  // +2E: original class/flags predicate
    pub frame_half_index: u8,   // +2F: L3BC+2*index; deferred0, not static API constant
    pub unscaled_radius: u8,    // +30: only value1 takes original direct-radius arm
    pub reserved_tail: [u8; 3],
}

#[derive(Clone)]
#[repr(C)]
pub struct NumericN1(pub [u8; 512]);

/// Engine-native publication identity. Not a descriptor address/heap ordinal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resource2Slot { Base, Profile100, Profile80, LightOverride(u32) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resource2Domain {
    /// Pinned BE779F8 factory's actual type: native acceleration bucket.
    AccelerationPointer16,
    /// Only admitted with a separately proven native T32 owner/view type.
    SampledT32,
}
pub struct Resource2Identity<R> {
    pub scene_identity: u64,
    pub scene_publication: u64,
    pub slot: Resource2Slot,
    pub domain: Resource2Domain,
    /// Retains selected AS/backing/view plus build completion, NOT just shell.
    pub retained_owner: R,
}
pub struct Resource2Override {
    pub active: [u32; 2],
    pub light_key: u64,
}
pub struct Resource2Selection<'a> {
    pub enabled_bits_be77800: u8,
    pub scene_present: bool,
    pub base_published: bool,
    pub profile_c167119: u8,
    pub profile_c16711a: u8,
    pub cpu_thread_flags: u32,
    /// E6B6F90+58/+5C (the two original scheduler buffer-index dwords).
    pub scheduler_buffer_indices: [i32; 2],
    pub override_rows: &'a [Resource2Override],
}
#[derive(Debug, PartialEq, Eq)]
pub enum SelectionError { InvalidBufferIndex(i32) }
/// Complete original CPU selection order; no heap math. Caller resolves the
/// returned scene slot from ONE generation-coherent native publication.
pub fn select_resource2_slot(
    light_flags124: u32, light_key: u64, s: &Resource2Selection<'_>,
) -> Result<Option<Resource2Slot>, SelectionError> {
    if s.enabled_bits_be77800 & 1 == 0 || !s.scene_present || !s.base_published {
        return Ok(None);
    }
    let mut slot = Resource2Slot::Base;
    if s.profile_c167119 != 0 || s.profile_c16711a & 1 != 0 {
        match light_flags124 & 0x180 {
            0x100 => slot = Resource2Slot::Profile100,
            0x080 => slot = Resource2Slot::Profile80,
            _ => (),
        }
    }
    if !s.override_rows.is_empty() {
        let scheduler_lane = usize::from(s.cpu_thread_flags & 0x26 != 0);
        let b = s.scheduler_buffer_indices[scheduler_lane];
        let bank = match b { 0 => 0, 1 => 1, n => return Err(SelectionError::InvalidBufferIndex(n)) };
        for (i, row) in s.override_rows.iter().enumerate() {
            if row.light_key == light_key && row.active[bank] != 0 {
                // No break: later matching rows win in the original loop.
                slot = Resource2Slot::LightOverride(i as u32);
            }
        }
    }
    Ok(Some(slot))
}

unsafe extern "sysv64" {
    /// The NEW native recipe, not an address in the guest ELF.
    pub fn sv_c90510_numeric_recipe(
        out: *mut NumericN1, light: *const [u8; 976],
        args: *const NumericArgs, environment: *const NumericEnvironment,
    );
}
const _: () = {
    assert!(size_of::<TimecycleNumeric>() == 64);
    assert!(size_of::<NumericEnvironment>() == 240);
    assert!(offset_of!(NumericEnvironment, cpu_thread_flags) == 16);
    assert!(offset_of!(NumericEnvironment, aux_scale_15c) == 32);
    assert!(offset_of!(NumericEnvironment, colour_scale_main) == 48);
    assert!(offset_of!(NumericEnvironment, colour_scale_worker) == 64);
    assert!(offset_of!(NumericEnvironment, zero_colour_fallback_be4cc40) == 80);
    assert!(offset_of!(NumericEnvironment, packed_world_origin) == 96);
    assert!(offset_of!(NumericEnvironment, main) == 112);
    assert!(offset_of!(NumericEnvironment, worker) == 176);
    assert!(size_of::<NumericArgs>() == 52);
    assert!(offset_of!(NumericArgs, source_dimensions) == 0x14);
    assert!(offset_of!(NumericArgs, previous_slot) == 0x20);
    assert!(offset_of!(NumericArgs, frame_half_index) == 0x2f);
    assert!(offset_of!(NumericArgs, unscaled_radius) == 0x30);
    assert!(size_of::<NumericN1>() == 512);
};
