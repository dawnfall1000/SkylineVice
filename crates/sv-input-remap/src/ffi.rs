//! C entries for the arena DLL (feature `c-abi`). sv-input calls the Rust API directly; these
//! exist for tools, the engine-side installers and tests. All never block and are callable from
//! any thread. They operate on [`crate::global`].
//!
//! ```c
//! int32_t sv_input_remap_reload(void);              /* re-read the TOML, apply live; 0 ok, <0 no path */
//! int32_t sv_input_remap_save(void);                /* write the TOML; 0 ok, <0 error */
//! int32_t sv_input_remap_reset_all(void);           /* every profile back to identity (applied live) */
//! uint64_t sv_input_remap_version(void);            /* bumps on every profile change */
//! int32_t sv_input_remap_overlay_open(void);        /* 1 while the overlay holds the pad */
//! int32_t sv_input_remap_scale_vibration(int32_t port, uint8_t* large, uint8_t* small);
//! int32_t sv_input_remap_lightbar(int32_t port, uint8_t rgb[3]);   /* in: game colour, out: colour to send */
//! ```

use crate::shared::{PORTS, global};

fn port_ok(port: i32) -> Option<usize> {
    usize::try_from(port).ok().filter(|p| *p < PORTS)
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_input_remap_reload() -> i32 {
    if global().reload() { 0 } else { -1 }
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_input_remap_save() -> i32 {
    match global().save() {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_input_remap_reset_all() -> i32 {
    global().replace(Default::default());
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_input_remap_version() -> u64 {
    global().version()
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_input_remap_overlay_open() -> i32 {
    i32::from(global().overlay_open())
}

/// # Safety
/// `large` and `small` must be valid for reads and writes of one byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sv_input_remap_scale_vibration(
    port: i32,
    large: *mut u8,
    small: *mut u8,
) -> i32 {
    let Some(port) = port_ok(port) else { return -1 };
    if large.is_null() || small.is_null() {
        return -2;
    }
    let (l, s) = unsafe { global().scale_vibration(port, *large, *small) };
    unsafe {
        *large = l;
        *small = s;
    }
    0
}

/// # Safety
/// `rgb` must point to three writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sv_input_remap_lightbar(port: i32, rgb: *mut u8) -> i32 {
    let Some(port) = port_ok(port) else { return -1 };
    if rgb.is_null() {
        return -2;
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(rgb, 3) };
    let out = global().lightbar(port, [slice[0], slice[1], slice[2]]);
    slice.copy_from_slice(&out);
    0
}
