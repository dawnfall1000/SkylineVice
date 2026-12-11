//! SysV entry points for the title's 24 device-layer imports (19 libSceAudioOut2, 5
//! libSceAudioOut). The arena cdylib exports them; the installer
//! `tools/title-startup/installers/av/attach_ps5_native_audio.py` points the title's PLT
//! entries at those exports. Guest structure layouts stay in [`crate::abi`].
//!
//! Every function runs on the calling title thread. None of them touches console state.
//!
//! Lifecycle: the owner and SDL audio start lazily on the first import call. The host ends
//! them with [`shutdown`] on its normal clean-shutdown path (never from a DLL or thread-local
//! destructor) and may start them again with [`initialize`].

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::abi::{
    AmbisonicsDecodeParam, Attribute, ContextParam, OK, PortParam, PortState, SpeakerArrayParam,
    SpeakerInfo, out, out2,
};
use crate::diag::Stats;
use crate::haptics::Haptics;
use crate::legacy::AudioOut;
use crate::out2::{AudioOut2, RawAttr};
use crate::sdl::{self, SdlBackend};
use crate::settings::Settings;
use crate::speaker_array::{CreateParams, MAX_SPEAKERS, SpeakerArrays, memory_size};

/// The process-wide native audio owner.
pub struct Owner {
    pub settings: Arc<Settings>,
    pub stats: Arc<Stats>,
    pub backend: Arc<SdlBackend>,
    pub out2: AudioOut2,
    pub legacy: AudioOut,
    pub arrays: SpeakerArrays,
}

static OWNER: OnceLock<Owner> = OnceLock::new();
/// Serialises [`initialize`] and [`shutdown`] against each other.
static LIFECYCLE: Mutex<()> = Mutex::new(());

/// The owner, created on first use with settings from the environment.
pub fn owner() -> &'static Owner {
    OWNER.get_or_init(|| {
        let settings = Arc::new(Settings::from_env());
        let stats = Arc::new(Stats::default());
        let backend = Arc::new(SdlBackend::new(settings.clone()));
        let haptics = Arc::new(Haptics::new(settings.clone()));
        Owner {
            out2: AudioOut2::new(backend.clone(), settings.clone(), stats.clone(), haptics.clone()),
            legacy: AudioOut::new(backend.clone(), settings.clone(), stats.clone(), haptics),
            arrays: SpeakerArrays::default(),
            settings,
            stats,
            backend,
        }
    })
}

/// What [`shutdown`] closed and released.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShutdownReport {
    /// AudioOut2 contexts closed (with their ports and users).
    pub contexts: usize,
    /// Legacy `sceAudioOut` ports closed.
    pub legacy_ports: usize,
    /// What SDL audio released.
    pub sdl: sdl::ShutdownReport,
}

/// Clean shutdown of the native audio owner, for the host's normal shutdown path: refuse
/// new device streams, close every AudioOut2 context and legacy port (each waits for a push
/// or output in flight under its own lock), then release SDL audio (streams still held, such
/// as the controller's, are destroyed first; the event watch is removed before the
/// subsystem reference is dropped). Idempotent; never creates the owner or starts SDL.
///
/// Title calls afterwards see unknown handles; contexts created afterwards run silent on the
/// sample clock until [`initialize`]. Speaker arrays are guest memory records and are kept.
pub fn shutdown() -> ShutdownReport {
    let _serial = LIFECYCLE.lock().unwrap_or_else(PoisonError::into_inner);
    sdl::begin_shutdown();
    let (contexts, legacy_ports) = match OWNER.get() {
        Some(owner) => (owner.out2.shutdown(), owner.legacy.shutdown()),
        None => (0, 0),
    };
    let report = ShutdownReport { contexts, legacy_ports, sdl: sdl::shutdown() };
    eprintln!(
        "[audio-native] shutdown: {} context(s), {} legacy port(s), {} stream(s) force-closed, SDL released {}",
        report.contexts, report.legacy_ports, report.sdl.streams_destroyed, report.sdl.released
    );
    report
}

/// Start SDL audio again after [`shutdown`] (or up front). Idempotent. Owners reopen their
/// streams on their next push; the title may call `sceAudioOut2Initialize` again.
pub fn initialize() -> Result<(), String> {
    let _serial = LIFECYCLE.lock().unwrap_or_else(PoisonError::into_inner);
    sdl::initialize()
}

/// Log the first call of an import, so a boot log shows which of them the title reached.
macro_rules! entered {
    ($name:literal) => {{
        static SEEN: AtomicBool = AtomicBool::new(false);
        if !SEEN.swap(true, Ordering::Relaxed) {
            eprintln!(concat!("[audio-native] first call: ", $name));
        }
    }};
}

/// Longest attribute value read from the title (a 16-channel gain block is 64 bytes).
const MAX_ATTRIBUTE_BYTES: usize = 256;
const MAX_ATTRIBUTES: u32 = 64;

/// g2tViFIohHE sceAudioOut2Initialize
pub extern "sysv64" fn audio_out2_initialize() -> i32 {
    entered!("sceAudioOut2Initialize");
    owner().out2.initialize()
}

/// t5YrizufpQc sceAudioOut2ContextResetParam
///
/// # Safety
/// `params` is null or writable.
pub unsafe extern "sysv64" fn audio_out2_context_reset_param(params: *mut ContextParam) -> i32 {
    entered!("sceAudioOut2ContextResetParam");
    if params.is_null() {
        return out2::INVALID_POINTER;
    }
    unsafe { params.write_unaligned(AudioOut2::context_reset_param()) };
    OK
}

/// pDmme7Bgm6E sceAudioOut2ContextQueryMemory
///
/// # Safety
/// The pointers are null or valid.
pub unsafe extern "sysv64" fn audio_out2_context_query_memory(
    params: *const ContextParam,
    memory_size: *mut usize,
) -> i32 {
    entered!("sceAudioOut2ContextQueryMemory");
    if params.is_null() || memory_size.is_null() {
        return out2::INVALID_POINTER;
    }
    match AudioOut2::context_query_memory(&unsafe { params.read_unaligned() }) {
        Ok(size) => {
            unsafe { memory_size.write_unaligned(size) };
            OK
        }
        Err(code) => code,
    }
}

/// 0x6o1VVAYSY sceAudioOut2ContextCreate. The title's buffer is not used.
///
/// # Safety
/// The pointers are null or valid.
pub unsafe extern "sysv64" fn audio_out2_context_create(
    params: *const ContextParam,
    _buffer: *mut u8,
    _buffer_size: usize,
    context: *mut u64,
) -> i32 {
    entered!("sceAudioOut2ContextCreate");
    if params.is_null() || context.is_null() {
        return out2::INVALID_POINTER;
    }
    let params = unsafe { params.read_unaligned() };
    match owner().out2.context_create(&params) {
        Ok(handle) => {
            eprintln!(
                "[audio-native] context {handle}: {} channel ports, {} object ports, depth {}, grain {}",
                params.max_ports, params.max_object_ports, params.queue_depth, params.num_grains
            );
            unsafe { context.write_unaligned(handle) };
            OK
        }
        Err(code) => code,
    }
}

/// on6ZH7Abo10 sceAudioOut2ContextDestroy
pub extern "sysv64" fn audio_out2_context_destroy(context: u64) -> i32 {
    entered!("sceAudioOut2ContextDestroy");
    owner().out2.context_destroy(context)
}

/// 4dq2rblWlg0 sceAudioOut2ContextSetAttributes
pub extern "sysv64" fn audio_out2_context_set_attributes(
    context: u64,
    attributes: *const Attribute,
    count: u32,
) -> i32 {
    entered!("sceAudioOut2ContextSetAttributes");
    owner().out2.context_set_attributes(context, !attributes.is_null(), count)
}

/// PE2zHMqLSHs sceAudioOut2ContextAdvance
pub extern "sysv64" fn audio_out2_context_advance(context: u64) -> i32 {
    entered!("sceAudioOut2ContextAdvance");
    owner().out2.context_advance(context)
}

/// aII9h5nli9U sceAudioOut2ContextPush
pub extern "sysv64" fn audio_out2_context_push(context: u64, blocking: u32) -> i32 {
    entered!("sceAudioOut2ContextPush");
    owner().out2.context_push(context, blocking)
}

/// xywYcRB7nbQ sceAudioOut2UserCreate
///
/// # Safety
/// `handle` is null or writable.
pub unsafe extern "sysv64" fn audio_out2_user_create(user_id: u32, handle: *mut u64) -> i32 {
    entered!("sceAudioOut2UserCreate");
    if handle.is_null() {
        return out2::INVALID_PARAM;
    }
    unsafe { handle.write_unaligned(owner().out2.user_create(user_id)) };
    OK
}

/// IaZXJ9M79uo sceAudioOut2UserDestroy
pub extern "sysv64" fn audio_out2_user_destroy(handle: u64) -> i32 {
    entered!("sceAudioOut2UserDestroy");
    owner().out2.user_destroy(handle)
}

/// JK2wamZPzwM sceAudioOut2PortCreate
///
/// # Safety
/// The pointers are null or valid.
pub unsafe extern "sysv64" fn audio_out2_port_create(
    context: u64,
    params: *const PortParam,
    port: *mut u64,
) -> i32 {
    entered!("sceAudioOut2PortCreate");
    if params.is_null() || port.is_null() {
        return out2::INVALID_POINTER;
    }
    let params = unsafe { params.read_unaligned() };
    match owner().out2.port_create(context, &params) {
        Ok(handle) => {
            unsafe { port.write_unaligned(handle) };
            OK
        }
        Err(code) => code,
    }
}

/// cd+Rtw+D1x8 sceAudioOut2PortDestroy
pub extern "sysv64" fn audio_out2_port_destroy(port: u64) -> i32 {
    entered!("sceAudioOut2PortDestroy");
    owner().out2.port_destroy(port)
}

/// 8XTArSPyWHk sceAudioOut2PortSetAttributes
///
/// # Safety
/// `attributes` is null or points at `count` attributes whose values are readable for
/// their sizes; a PCM attribute's data pointer is null or readable for one grain.
pub unsafe extern "sysv64" fn audio_out2_port_set_attributes(
    port: u64,
    attributes: *const Attribute,
    count: u32,
) -> i32 {
    entered!("sceAudioOut2PortSetAttributes");
    if count != 0 && attributes.is_null() {
        return out2::INVALID_PARAM;
    }
    let mut raw = [RawAttr { id: u32::MAX, value: None }; MAX_ATTRIBUTES as usize];
    let count = count.min(MAX_ATTRIBUTES) as usize;
    for (index, slot) in raw.iter_mut().enumerate().take(count) {
        let attribute = unsafe { attributes.add(index).read_unaligned() };
        slot.id = attribute.attribute_id;
        slot.value = (!attribute.value.is_null()).then(|| unsafe {
            std::slice::from_raw_parts(attribute.value, attribute.value_size.min(MAX_ATTRIBUTE_BYTES))
        });
    }
    unsafe { owner().out2.port_set_attributes(port, &raw[..count]) }
}

/// gatEUKG+Ea4 sceAudioOut2PortGetState
///
/// # Safety
/// `state` is null or writable.
pub unsafe extern "sysv64" fn audio_out2_port_get_state(port: u64, state: *mut PortState) -> i32 {
    entered!("sceAudioOut2PortGetState");
    if state.is_null() {
        return out2::INVALID_POINTER;
    }
    unsafe { state.write_unaligned(owner().out2.port_get_state(port)) };
    OK
}

/// DImz2Ft9E2g sceAudioOut2GetSpeakerInfo
///
/// # Safety
/// `info` is null or writable.
pub unsafe extern "sysv64" fn audio_out2_get_speaker_info(info: *mut SpeakerInfo, flags: u32) -> i32 {
    entered!("sceAudioOut2GetSpeakerInfo");
    if info.is_null() {
        return out2::INVALID_POINTER;
    }
    match owner().out2.speaker_info(flags) {
        Ok(value) => {
            unsafe { info.write_unaligned(value) };
            OK
        }
        Err(code) => code,
    }
}

/// TViD1EZXkNI sceAudioOut2Set3DLatency
pub extern "sysv64" fn audio_out2_set_3d_latency(user_id: u32, output: u32, latency_us: u32) -> i32 {
    entered!("sceAudioOut2Set3DLatency");
    owner().out2.set_3d_latency(user_id, output, latency_us)
}

/// G1YOKDJYX2Y sceAudioOut2GetSpeakerArrayMemorySize
pub extern "sysv64" fn audio_out2_get_speaker_array_memory_size(
    count: u32,
    is_3d: u8,
    is_ambisonics: u8,
) -> usize {
    entered!("sceAudioOut2GetSpeakerArrayMemorySize");
    memory_size(count, is_3d != 0, is_ambisonics != 0)
}

/// +k91hoTuoA8 sceAudioOut2SpeakerArrayCreate
///
/// # Safety
/// The pointers are null or valid; `positions` holds `count` entries.
pub unsafe extern "sysv64" fn audio_out2_speaker_array_create(
    handle: *mut *mut u8,
    params: *const SpeakerArrayParam,
    ambisonics: *const AmbisonicsDecodeParam,
) -> i32 {
    entered!("sceAudioOut2SpeakerArrayCreate");
    if handle.is_null() || params.is_null() {
        return out2::INVALID_PARAM;
    }
    let params = unsafe { params.read_unaligned() };
    if params.positions.is_null() || params.count > MAX_SPEAKERS {
        return out2::INVALID_PARAM;
    }
    let positions = unsafe { std::slice::from_raw_parts(params.positions, params.count as usize) };
    let ambisonics = (!ambisonics.is_null()).then(|| {
        let decode = unsafe { ambisonics.read_unaligned() };
        (decode.ordering, decode.height_aware != 0)
    });
    let created = owner().arrays.create(&CreateParams {
        positions,
        is_3d: params.is_3d != 0,
        buffer: params.buffer as u64,
        size: params.size,
        correction_type: params.correction_type,
        correction_gain: params.correction_gain,
        ambisonics,
    });
    match created {
        Ok(buffer) => {
            eprintln!(
                "[audio-native] speaker array: {} speakers, 3D {}, ambisonics {:?}",
                params.count, params.is_3d != 0, ambisonics
            );
            unsafe { handle.write_unaligned(buffer as *mut u8) };
            OK
        }
        Err(code) => code,
    }
}

/// erCWQR5eKiQ sceAudioOut2SpeakerArrayDestroy
pub extern "sysv64" fn audio_out2_speaker_array_destroy(handle: *mut u8) -> i32 {
    entered!("sceAudioOut2SpeakerArrayDestroy");
    owner().arrays.destroy(handle as u64)
}

/// ekNvsT22rsY sceAudioOutOpen
pub extern "sysv64" fn audio_out_open(
    user_id: i32,
    port_type: i32,
    index: i32,
    len: u32,
    rate: u32,
    param: u32,
) -> i32 {
    entered!("sceAudioOutOpen");
    let handle = owner().legacy.open(user_id, port_type, index, len, rate, param);
    eprintln!(
        "[audio-native] sceAudioOutOpen(type {port_type}, {len} frames, {rate} Hz, param {param:#x}) -> {handle:#x}"
    );
    handle
}

/// s1--uE9mBFw sceAudioOutClose
pub extern "sysv64" fn audio_out_close(handle: i32) -> i32 {
    entered!("sceAudioOutClose");
    owner().legacy.close(handle)
}

/// QOQtbeDqsT4 sceAudioOutOutput. A null `data` waits for the queued audio to play.
///
/// # Safety
/// `data` is null or readable for one output of the port.
pub unsafe extern "sysv64" fn audio_out_output(handle: i32, data: *const u8) -> i32 {
    entered!("sceAudioOutOutput");
    let legacy = &owner().legacy;
    if data.is_null() {
        return legacy.output(handle, None);
    }
    let Some(bytes) = legacy.output_bytes(handle) else {
        return out::INVALID_PORT;
    };
    legacy.output(handle, Some(unsafe { std::slice::from_raw_parts(data, bytes) }))
}

/// b+uAV89IlxE sceAudioOutSetVolume
///
/// # Safety
/// `volumes` is null or readable at every channel index selected by `flags`.
pub unsafe extern "sysv64" fn audio_out_set_volume(handle: i32, flags: u32, volumes: *const i32) -> i32 {
    entered!("sceAudioOutSetVolume");
    unsafe { owner().legacy.set_volume(handle, flags, volumes) }
}

/// wVwPU50pS1c sceAudioOutSetMixLevelPadSpk
pub extern "sysv64" fn audio_out_set_mix_level_pad_speaker(handle: i32, mix_level: u32) -> i32 {
    entered!("sceAudioOutSetMixLevelPadSpk");
    owner().legacy.set_mix_level_pad_speaker(handle, mix_level)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Null and malformed arguments are answered before the owner (and SDL) is touched.
    #[test]
    fn null_arguments_are_refused_without_a_device() {
        unsafe {
            assert_eq!(audio_out2_context_reset_param(std::ptr::null_mut()), out2::INVALID_POINTER);
            let mut params = ContextParam { max_ports: 99, ..ContextParam::default() };
            assert_eq!(audio_out2_context_reset_param(&mut params), OK);
            assert_eq!((params.max_ports, params.queue_depth, params.num_grains), (8, 1, 256));
            let mut size = 0;
            assert_eq!(audio_out2_context_query_memory(&params, std::ptr::null_mut()), out2::INVALID_POINTER);
            assert_eq!(audio_out2_context_query_memory(&params, &mut size), OK);
            assert_eq!(size, 0x10000 + 0x590);
            params.max_object_ports = 513;
            assert_eq!(audio_out2_context_query_memory(&params, &mut size), out2::INVALID_PARAM);
            assert_eq!(
                audio_out2_context_create(std::ptr::null(), std::ptr::null_mut(), 0, std::ptr::null_mut()),
                out2::INVALID_POINTER
            );
            assert_eq!(audio_out2_user_create(1, std::ptr::null_mut()), out2::INVALID_PARAM);
            assert_eq!(audio_out2_port_create(1, std::ptr::null(), std::ptr::null_mut()), out2::INVALID_POINTER);
            assert_eq!(audio_out2_port_set_attributes(1, std::ptr::null(), 2), out2::INVALID_PARAM);
            assert_eq!(audio_out2_port_get_state(1, std::ptr::null_mut()), out2::INVALID_POINTER);
            assert_eq!(audio_out2_get_speaker_info(std::ptr::null_mut(), 0), out2::INVALID_POINTER);
            assert_eq!(
                audio_out2_speaker_array_create(std::ptr::null_mut(), std::ptr::null(), std::ptr::null()),
                out2::INVALID_PARAM
            );
        }
        assert_eq!(audio_out2_get_speaker_array_memory_size(8, 0, 1), 0x400 + 8 * 0x100);
    }
}
