//! Exported ABI facade for the ten live audio/display wrappers. The
//! implementations live in sv-av; these keep the cdylib export names, calling
//! conventions and raw-pointer semantics unchanged.
use std::ffi::c_void;

use sv_av::audio_out2::{self, Render};
use sv_av::{display, startup_audioout_adapter as adapter};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out2_open(
    render: Option<Render>,
    context: *mut c_void,
) -> *mut c_void {
    unsafe { audio_out2::skylinevice_audio_out2_open(render, context) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out2_start(handle: *mut c_void) -> i32 {
    unsafe { audio_out2::skylinevice_audio_out2_start(handle) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out2_close(handle: *mut c_void) {
    unsafe { audio_out2::skylinevice_audio_out2_close(handle) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_open(
    frequency: u32,
    channels: u32,
    sample_format: u32,
) -> u32 {
    unsafe { adapter::skylinevice_audio_out_open(frequency, channels, sample_format) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_put(id: u32, data: *const c_void, bytes: u32) -> i32 {
    unsafe { adapter::skylinevice_audio_out_put(id, data, bytes) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_queued(id: u32) -> i32 {
    unsafe { adapter::skylinevice_audio_out_queued(id) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_clear(id: u32) -> i32 {
    unsafe { adapter::skylinevice_audio_out_clear(id) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_running(id: u32) -> i32 {
    unsafe { adapter::skylinevice_audio_out_running(id) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_close(id: u32) {
    unsafe { adapter::skylinevice_audio_out_close(id) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_query_startup_display() -> u64 {
    display::skylinevice_query_startup_display()
}
