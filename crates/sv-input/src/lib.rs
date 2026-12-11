//! Native pad snapshots. Only `InputOwner` touches SDL input objects; the arena
//! exports read snapshots and submit output commands without calling SDL.

pub mod guest;
pub mod ime;
mod owner;
mod script;
mod shared;

pub use owner::{DeviceIdentity, InputOwner, RemapTransform};
pub use shared::{read, read_raw, set_lightbar, set_trigger_effect, set_vibration, user_for_port};

/// The exact native read implementation used by the DLL's C export.
/// # Safety
/// Non-null `out` must be writable for one `SvPadState`.
pub unsafe extern "C" fn sv_input_read(port: i32, out: *mut SvPadState) -> i32 {
    if out.is_null() {
        return -1;
    }
    let Some(state) = read(port) else { return -1 };
    // SAFETY: the C caller supplies writable output storage.
    unsafe {
        out.write_unaligned(state);
    }
    0
}

pub const PORT_COUNT: i32 = 4;
const PORTS: usize = PORT_COUNT as usize;

/// Shared native-input C ABI. Quaternion order is x, y, z, w.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SvPadState {
    pub version: u32,
    pub connected: u32,
    pub connect_generation: u64,
    pub timestamp_us: u64,
    pub buttons: u32,
    pub lx: u8,
    pub ly: u8,
    pub rx: u8,
    pub ry: u8,
    pub l2: u8,
    pub r2: u8,
    pub device_class: u8,
    pub touch_count: u8,
    pub touch_x: [u16; 2],
    pub touch_y: [u16; 2],
    pub accel: [f32; 3],
    pub gyro: [f32; 3],
    pub orientation: [f32; 4],
}

const _: () = {
    use std::mem::{offset_of, size_of};
    assert!(size_of::<SvPadState>() == 88);
    assert!(offset_of!(SvPadState, connect_generation) == 8);
    assert!(offset_of!(SvPadState, buttons) == 24);
    assert!(offset_of!(SvPadState, touch_x) == 36);
    assert!(offset_of!(SvPadState, accel) == 44);
    assert!(offset_of!(SvPadState, orientation) == 68);
};

impl SvPadState {
    const NEUTRAL: Self = Self {
        version: 1,
        connected: 0,
        connect_generation: 0,
        timestamp_us: 0,
        buttons: 0,
        lx: 128,
        ly: 128,
        rx: 128,
        ry: 128,
        l2: 0,
        r2: 0,
        device_class: 0,
        touch_count: 0,
        touch_x: [0; 2],
        touch_y: [0; 2],
        accel: [0.0, 1.0, 0.0],
        gyro: [0.0; 3],
        orientation: [0.0, 0.0, 0.0, 1.0],
    };
}

// PS5 pad masks: external/AnyPS5/core/libs/prx/libScePad/include/
// PadInputTypes.hpp:36–54 (PadButton).
mod mask {
    pub const L3: u32 = 0x0002;
    pub const R3: u32 = 0x0004;
    pub const OPTIONS: u32 = 0x0008;
    pub const UP: u32 = 0x0010;
    pub const RIGHT: u32 = 0x0020;
    pub const DOWN: u32 = 0x0040;
    pub const LEFT: u32 = 0x0080;
    pub const L2: u32 = 0x0100;
    pub const R2: u32 = 0x0200;
    pub const L1: u32 = 0x0400;
    pub const R1: u32 = 0x0800;
    pub const TRIANGLE: u32 = 0x1000;
    pub const CIRCLE: u32 = 0x2000;
    pub const CROSS: u32 = 0x4000;
    pub const SQUARE: u32 = 0x8000;
    pub const TOUCHPAD: u32 = 0x10_0000;
}
