//! Native audio owner exports. The installer
//! `installers/av/attach_ps5_native_audio.py` points each of the title's 24
//! libSceAudioOut / libSceAudioOut2 PLT entries at one of these through
//! `.svtext` (`jmp [iat]`), so the title's audio thread, mixer frame, re-route
//! and movie player call them with their original SysV arguments.
//! Implementation: `sv_audio` (`guest` holds the entry points).
//!
//! The installer is part of the attach plan. Codec, DSP and media service exports
//! are forwarded separately by sv_audio_services; normal-host lifecycle hooks live
//! in sv_audio_lifecycle.
use std::sync::Once;

use sv_audio::abi::{
    AmbisonicsDecodeParam, Attribute, ContextParam, PortParam, PortState, SpeakerArrayParam,
    SpeakerInfo,
};
use sv_audio::guest;

/// Vibration-port envelopes drive the first pad's rumble motors through the
/// native input owner.
fn rumble(large: u8, small: u8) {
    sv_input::set_vibration(0, large, small);
}

/// Wire the owner to the rest of the host on the first audio call.
fn wire() {
    static WIRED: Once = Once::new();
    WIRED.call_once(|| guest::owner().backend.set_rumble_sink(rumble));
}

/// ekNvsT22rsY sceAudioOutOpen
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out_open(user_id: i32, port_type: i32, index: i32, len: u32, rate: u32, param: u32) -> i32 {
    wire();
    guest::audio_out_open(user_id, port_type, index, len, rate, param)
}

/// QOQtbeDqsT4 sceAudioOutOutput
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out_output(handle: i32, data: *const u8) -> i32 {
    wire();
    unsafe { guest::audio_out_output(handle, data) }
}

/// s1--uE9mBFw sceAudioOutClose
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out_close(handle: i32) -> i32 {
    wire();
    guest::audio_out_close(handle)
}

/// b+uAV89IlxE sceAudioOutSetVolume
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out_set_volume(handle: i32, flags: u32, volumes: *const i32) -> i32 {
    wire();
    unsafe { guest::audio_out_set_volume(handle, flags, volumes) }
}

/// wVwPU50pS1c sceAudioOutSetMixLevelPadSpk
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out_set_mix_level_pad_speaker(handle: i32, mix_level: u32) -> i32 {
    wire();
    guest::audio_out_set_mix_level_pad_speaker(handle, mix_level)
}

/// JK2wamZPzwM sceAudioOut2PortCreate
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out2_port_create(context: u64, params: *const PortParam, port: *mut u64) -> i32 {
    wire();
    unsafe { guest::audio_out2_port_create(context, params, port) }
}

/// gatEUKG+Ea4 sceAudioOut2PortGetState
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out2_port_get_state(port: u64, state: *mut PortState) -> i32 {
    wire();
    unsafe { guest::audio_out2_port_get_state(port, state) }
}

/// 8XTArSPyWHk sceAudioOut2PortSetAttributes
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out2_port_set_attributes(port: u64, attributes: *const Attribute, count: u32) -> i32 {
    wire();
    unsafe { guest::audio_out2_port_set_attributes(port, attributes, count) }
}

/// g2tViFIohHE sceAudioOut2Initialize
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out2_initialize() -> i32 {
    wire();
    guest::audio_out2_initialize()
}

/// t5YrizufpQc sceAudioOut2ContextResetParam
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out2_context_reset_param(params: *mut ContextParam) -> i32 {
    wire();
    unsafe { guest::audio_out2_context_reset_param(params) }
}

/// pDmme7Bgm6E sceAudioOut2ContextQueryMemory
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out2_context_query_memory(params: *const ContextParam, memory_size: *mut usize) -> i32 {
    wire();
    unsafe { guest::audio_out2_context_query_memory(params, memory_size) }
}

/// 0x6o1VVAYSY sceAudioOut2ContextCreate
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out2_context_create(params: *const ContextParam, buffer: *mut u8, buffer_size: usize, context: *mut u64) -> i32 {
    wire();
    unsafe { guest::audio_out2_context_create(params, buffer, buffer_size, context) }
}

/// 4dq2rblWlg0 sceAudioOut2ContextSetAttributes
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out2_context_set_attributes(context: u64, attributes: *const Attribute, count: u32) -> i32 {
    wire();
    guest::audio_out2_context_set_attributes(context, attributes, count)
}

/// xywYcRB7nbQ sceAudioOut2UserCreate
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out2_user_create(user_id: u32, handle: *mut u64) -> i32 {
    wire();
    unsafe { guest::audio_out2_user_create(user_id, handle) }
}

/// TViD1EZXkNI sceAudioOut2Set3DLatency
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out2_set_3d_latency(user_id: u32, output: u32, latency_us: u32) -> i32 {
    wire();
    guest::audio_out2_set_3d_latency(user_id, output, latency_us)
}

/// G1YOKDJYX2Y sceAudioOut2GetSpeakerArrayMemorySize
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out2_get_speaker_array_memory_size(count: u32, is_3d: u8, is_ambisonics: u8) -> usize {
    wire();
    guest::audio_out2_get_speaker_array_memory_size(count, is_3d, is_ambisonics)
}

/// +k91hoTuoA8 sceAudioOut2SpeakerArrayCreate
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out2_speaker_array_create(handle: *mut *mut u8, params: *const SpeakerArrayParam, ambisonics: *const AmbisonicsDecodeParam) -> i32 {
    wire();
    unsafe { guest::audio_out2_speaker_array_create(handle, params, ambisonics) }
}

/// IaZXJ9M79uo sceAudioOut2UserDestroy
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out2_user_destroy(handle: u64) -> i32 {
    wire();
    guest::audio_out2_user_destroy(handle)
}

/// on6ZH7Abo10 sceAudioOut2ContextDestroy
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out2_context_destroy(context: u64) -> i32 {
    wire();
    guest::audio_out2_context_destroy(context)
}

/// erCWQR5eKiQ sceAudioOut2SpeakerArrayDestroy
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out2_speaker_array_destroy(handle: *mut u8) -> i32 {
    wire();
    guest::audio_out2_speaker_array_destroy(handle)
}

/// PE2zHMqLSHs sceAudioOut2ContextAdvance
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out2_context_advance(context: u64) -> i32 {
    wire();
    guest::audio_out2_context_advance(context)
}

/// aII9h5nli9U sceAudioOut2ContextPush
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out2_context_push(context: u64, blocking: u32) -> i32 {
    wire();
    guest::audio_out2_context_push(context, blocking)
}

/// DImz2Ft9E2g sceAudioOut2GetSpeakerInfo
///
/// # Safety
/// The title's pointers are null or valid for this import's contract.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_native_audio_out2_get_speaker_info(info: *mut SpeakerInfo, flags: u32) -> i32 {
    wire();
    unsafe { guest::audio_out2_get_speaker_info(info, flags) }
}

/// cd+Rtw+D1x8 sceAudioOut2PortDestroy
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_native_audio_out2_port_destroy(port: u64) -> i32 {
    wire();
    guest::audio_out2_port_destroy(port)
}
