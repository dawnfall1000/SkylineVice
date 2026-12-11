//! Native owner of the title's libSceAvPlayer imports (15 imports, 19 call sites in the
//! movie player at 08D53620..08D57A9C; `docs/engine/audio-native/title-audio-callsites.tsv`).
//!
//! The player demuxes and decodes with FFmpeg 7.x loaded at runtime ([`ffi`]), and hands the
//! title what libSceAvPlayer hands it: NV12 video planes in buffers from the title's texture
//! allocator with millisecond timestamps (GetVideoDataEx), and interleaved s16 audio in
//! buffers from its allocator (GetAudioData). The title pushes that audio to its own legacy
//! port (`sceAudioOutOutput` at 08D5719C, now owned by [`crate::legacy`]); AvPlayer itself has
//! no output device. Lifecycle events go to the title's callback (`sub_8D54860`), which
//! reenters the player from the READY event; no player lock is held while it runs.
//!
//! Ownership: a frame returned to the title stays valid until the title fetches the next
//! frame of the same kind, stops, jumps or closes; then the buffer goes back to the decoder or
//! to the title's deallocator. Title buffers are allocated and released on title threads.
//! Workers run title code only through the file replacement's `read_offset` (see [`host`]).
//!
//! Exports: `skylinevice_native_avplayer_*`, SysV, one per import.

pub mod abi;
pub mod ffi;
pub mod host;
pub mod media;
pub mod pipeline;
pub mod source;
pub mod title;

#[cfg(test)]
mod tests;

use core::ffi::{CStr, c_char, c_void};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use abi::{
    Bool, EventReplacement, FileReplacement, FrameInfo, FrameInfoEx, InitDataEx, MemAllocator,
    PostInitData, StreamInfo,
};
use source::{Source, SourceConfig};
use title::{Allocator, Events};

pub use host::{
    PathResolver, WorkerBody, WorkerHost, WorkerJoin, set_path_resolver, set_worker_host,
};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The title's file replacement, kept for AddSource.
#[derive(Clone, Copy)]
struct TitleFile(FileReplacement);

// SAFETY: title function pointers plus the title's object pointer, as for `Allocator`; the
// title expects them to be called from AvPlayer threads. Player only copies the value.
unsafe impl Send for TitleFile {}
unsafe impl Sync for TitleFile {}

/// A player handle (`SceAvPlayerHandle`).
pub struct Player {
    alloc: Allocator,
    file: TitleFile,
    events: Events,
    auto_start: bool,
    video_buffers: usize,
    post_init: Mutex<PostInitData>,
    sync_mode: u32,
    source: Mutex<Option<Arc<Source>>>,
    /// Set by Close under the `source` lock; no source is installed afterwards.
    closing: AtomicBool,
}

impl Player {
    pub fn new(
        mem: MemAllocator,
        file: FileReplacement,
        event: EventReplacement,
        auto_start: bool,
        video_buffers: i32,
    ) -> Option<Player> {
        let events = Events::new(event);
        Some(Player {
            alloc: Allocator::new(mem)?,
            file: TitleFile(file),
            auto_start: auto_start || !events.has_callback(),
            events,
            video_buffers: if video_buffers <= 0 {
                2
            } else {
                video_buffers.clamp(2, 16) as usize
            },
            post_init: Mutex::new(PostInitData::default()),
            sync_mode: 0,
            source: Mutex::new(None),
            closing: AtomicBool::new(false),
        })
    }

    fn source(&self) -> Option<Arc<Source>> {
        lock(&self.source).clone()
    }

    pub fn post_init(&self, data: Option<PostInitData>) -> i32 {
        if let Some(d) = data {
            *lock(&self.post_init) = d;
        }
        abi::OK
    }

    pub fn is_closing(&self) -> bool {
        self.closing.load(Ordering::Acquire)
    }

    pub fn add_source(&self, path: &str, source_type: u32) -> i32 {
        if self.is_closing() || lock(&self.source).is_some() {
            return abi::ERROR_OPERATION_FAILED;
        }
        let lib = match ffi::lib() {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[avplayer-native] AddSource({path}) refused: FFmpeg not loaded ({e})");
                return abi::ERROR_OPERATION_FAILED;
            }
        };
        let post = *lock(&self.post_init);
        let cfg = SourceConfig {
            alloc: self.alloc,
            file: self.file.0,
            video_buffers: self.video_buffers,
            software2: post.video_decoder_init.decoder_type == abi::VIDEO_DECODER_SOFTWARE2,
            demux_buffer_size: post.demux_video_buffer_size,
            sync_mode: self.sync_mode,
        };
        let src = match Source::open(lib, path, source_type, cfg) {
            Ok(s) => Arc::new(s),
            Err(code) => return code,
        };
        {
            let mut slot = lock(&self.source);
            if slot.is_some() || self.is_closing() {
                return abi::ERROR_OPERATION_FAILED;
            }
            *slot = Some(src.clone());
        }
        self.events.emit(abi::EVENT_STATE_READY);
        if self.auto_start {
            let rc = src.start(0);
            if rc == abi::OK {
                self.events.emit(abi::EVENT_STATE_PLAY);
            }
            return rc;
        }
        abi::OK
    }

    pub fn stream_count(&self) -> i32 {
        self.source().map_or(0, |s| s.stream_count())
    }

    pub fn stream_info(&self, id: u32, out: &mut StreamInfo) -> i32 {
        match self.source() {
            Some(s) => s.info(id, out),
            None => abi::ERROR_OPERATION_FAILED,
        }
    }

    pub fn enable_stream(&self, id: u32) -> i32 {
        self.source()
            .map_or(abi::ERROR_INVALID_PARAMS, |s| s.enable(id))
    }

    pub fn start(&self) -> i32 {
        let Some(s) = self.source() else {
            return abi::ERROR_INVALID_PARAMS;
        };
        let rc = s.start(0);
        if rc == abi::OK {
            self.events.emit(abi::EVENT_STATE_PLAY);
        }
        rc
    }

    pub fn stop(&self) -> i32 {
        let Some(s) = self.source() else {
            return abi::ERROR_INVALID_PARAMS;
        };
        match s.stop() {
            Ok(was_playing) => {
                if was_playing {
                    self.events.emit(abi::EVENT_STATE_STOP);
                }
                abi::OK
            }
            Err(code) => code,
        }
    }

    pub fn pause(&self) -> i32 {
        let Some(s) = self.source() else {
            return abi::ERROR_INVALID_PARAMS;
        };
        let rc = s.pause();
        if rc == abi::OK {
            self.events.emit(abi::EVENT_STATE_PAUSE);
        }
        rc
    }

    pub fn resume(&self) -> i32 {
        let Some(s) = self.source() else {
            return abi::ERROR_INVALID_PARAMS;
        };
        let rc = s.resume();
        if rc == abi::OK {
            self.events.emit(abi::EVENT_STATE_PLAY);
        }
        rc
    }

    /// Loop at end of stream (`sceAvPlayerSetLooping`; not imported by this title).
    pub fn set_looping(&self, on: bool) -> i32 {
        let Some(s) = self.source() else {
            return abi::ERROR_INVALID_PARAMS;
        };
        s.set_looping(on);
        abi::OK
    }

    fn pump_warnings(&self, s: &Source) {
        while let Some(w) = s.take_warning() {
            self.events.emit_warning(w);
        }
    }

    pub fn video_data_ex(&self, out: &mut FrameInfoEx) -> bool {
        let Some(s) = self.source() else { return false };
        let ok = s.video(out);
        self.pump_warnings(&s);
        ok
    }

    pub fn audio_data(&self, out: &mut FrameInfo) -> bool {
        let Some(s) = self.source() else { return false };
        let ok = s.audio(out);
        self.pump_warnings(&s);
        ok
    }

    pub fn is_active(&self) -> bool {
        self.source().is_none_or(|s| s.active())
    }

    pub fn jump_to_time(&self, ms: u64) -> i32 {
        let Some(s) = self.source() else {
            return abi::ERROR_INVALID_PARAMS;
        };
        let rc = s.jump(ms);
        if rc == abi::OK {
            self.events.emit_warning(abi::WARNING_JUMP_COMPLETE);
        }
        rc
    }

    /// Release the source. A source still playing is stopped first (STATE_STOP is emitted,
    /// as by the stock destructor). Marks the player closing first, so a concurrent
    /// AddSource cannot install a source afterwards. If another title thread is in the
    /// middle of Start/Jump on this source, its stop is refused; that call holds its own
    /// reference, and the source's drop joins the workers when it returns.
    pub fn close(&self) {
        let src = {
            let mut slot = lock(&self.source);
            self.closing.store(true, Ordering::Release);
            slot.take()
        };
        if let Some(s) = src {
            if s.stop() == Ok(true) {
                self.events.emit(abi::EVENT_STATE_STOP);
            }
            drop(s);
        }
    }
}

// ---------------------------------------------------------------------------------------
// Handle table
//
// The title only ever sees an opaque id. Every call looks the id up and clones the
// `Arc<Player>` for the duration of the call, so a concurrent or reentrant Close (for example
// from the title's event callback) cannot free a player another call is using. Close removes
// the id before any callback runs; afterwards the id is unknown and every call on it fails
// with INVALID_PARAMS. Ids are never reused and are never dereferenced.

struct Handles {
    players: Mutex<Option<HashMap<usize, Arc<Player>>>>,
    next: AtomicUsize,
}

static HANDLES: Handles = Handles {
    players: Mutex::new(None),
    next: AtomicUsize::new(1),
};

/// Tag in the upper bits so a handle never looks like a small integer or a canonical host
/// pointer.
const HANDLE_TAG: usize = 0x5356_0000_0000_0000;

impl Handles {
    fn insert(&self, p: Player) -> *mut c_void {
        let id = HANDLE_TAG | self.next.fetch_add(1, Ordering::Relaxed);
        lock(&self.players)
            .get_or_insert_with(HashMap::new)
            .insert(id, Arc::new(p));
        id as *mut c_void
    }

    fn get(&self, h: *mut c_void) -> Option<Arc<Player>> {
        lock(&self.players).as_ref()?.get(&(h as usize)).cloned()
    }

    fn remove(&self, h: *mut c_void) -> Option<Arc<Player>> {
        lock(&self.players).as_mut()?.remove(&(h as usize))
    }
}

/// Close all players on the normal host shutdown path, while title callbacks and TLS remain valid.
/// The host must stop new title API calls before entering shutdown.
pub fn shutdown() {
    let players = lock(&HANDLES.players).take();
    if let Some(players) = players {
        for player in players.into_values() {
            player.close();
        }
    }
}

/// The open player behind `h`, or `None` for null, closed or unknown handles.
fn player(h: *mut c_void) -> Option<Arc<Player>> {
    if h.is_null() {
        return None;
    }
    HANDLES.get(h)
}

// ---------------------------------------------------------------------------------------
// SysV exports

macro_rules! entered {
    ($name:literal) => {{
        static SEEN: AtomicBool = AtomicBool::new(false);
        if !SEEN.swap(true, Ordering::Relaxed) {
            eprintln!(concat!("[avplayer-native] first call: ", $name));
        }
    }};
}

/// Smallest InitEx block that holds every field read unconditionally (through `auto_start`
/// at byte 116).
pub const INIT_EX_MIN_SIZE: usize = core::mem::offset_of!(InitDataEx, auto_start) + 1;

/// o9eWRkSL+M4 sceAvPlayerInitEx
///
/// # Safety
/// `init` is null or a readable `SceAvPlayerInitDataEx` of at least `this_size` bytes (and
/// at least 8 bytes for `this_size` itself); `handle` is null or writable.
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_init_ex(
    init: *const InitDataEx,
    handle: *mut *mut c_void,
) -> i32 {
    entered!("sceAvPlayerInitEx");
    if init.is_null() || handle.is_null() {
        return abi::ERROR_INVALID_PARAMS;
    }
    use core::mem::offset_of;
    let base = init.cast::<u8>();
    // SAFETY: `this_size` is the first field; the block may be unaligned.
    let size = unsafe { base.cast::<usize>().read_unaligned() };
    if size < INIT_EX_MIN_SIZE {
        // SAFETY: `handle` is writable.
        unsafe { handle.write_unaligned(core::ptr::null_mut()) };
        return abi::ERROR_INVALID_PARAMS;
    }
    // SAFETY: every read below lies inside the `size` bytes the title advertised: the
    // prefix through byte 116 by the check above, the buffer count only when present.
    let (mem, file, event, auto_start, buffers) = unsafe {
        let field = |off: usize| base.add(off);
        let buffers = if size >= offset_of!(InitDataEx, num_output_video_framebuffers) + 4 {
            field(offset_of!(InitDataEx, num_output_video_framebuffers))
                .cast::<i32>()
                .read_unaligned()
        } else {
            0
        };
        (
            field(offset_of!(InitDataEx, memory))
                .cast::<MemAllocator>()
                .read_unaligned(),
            field(offset_of!(InitDataEx, file))
                .cast::<FileReplacement>()
                .read_unaligned(),
            field(offset_of!(InitDataEx, event))
                .cast::<EventReplacement>()
                .read_unaligned(),
            field(offset_of!(InitDataEx, auto_start)).read() != 0,
            buffers,
        )
    };
    match Player::new(mem, file, event, auto_start, buffers) {
        Some(p) => {
            let h = HANDLES.insert(p);
            // SAFETY: `handle` is writable.
            unsafe { handle.write_unaligned(h) };
            abi::OK
        }
        None => {
            // SAFETY: `handle` is writable.
            unsafe { handle.write_unaligned(core::ptr::null_mut()) };
            abi::ERROR_INVALID_PARAMS
        }
    }
}

/// HD1YKVU26-M sceAvPlayerPostInit
///
/// # Safety
/// `h` as for [`player`]; `data` is null or a readable `SceAvPlayerPostInitData`.
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_post_init(
    h: *mut c_void,
    data: *const PostInitData,
) -> i32 {
    entered!("sceAvPlayerPostInit");
    let Some(p) = player(h) else {
        return abi::ERROR_INVALID_PARAMS;
    };
    // SAFETY: readable when non-null.
    let data = (!data.is_null()).then(|| unsafe { data.read_unaligned() });
    p.post_init(data)
}

/// KMcEa+rHsIo sceAvPlayerAddSource
///
/// # Safety
/// `h` as for [`player`]; `filename` is null or NUL-terminated.
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_add_source(
    h: *mut c_void,
    filename: *const c_char,
) -> i32 {
    entered!("sceAvPlayerAddSource");
    let Some(p) = player(h) else {
        return abi::ERROR_INVALID_PARAMS;
    };
    if filename.is_null() {
        return abi::ERROR_INVALID_PARAMS;
    }
    // SAFETY: NUL-terminated title string.
    let path = unsafe { CStr::from_ptr(filename) }
        .to_string_lossy()
        .into_owned();
    p.add_source(&path, abi::SOURCE_UNKNOWN)
}

/// hdTyRzCXQeQ sceAvPlayerStreamCount
///
/// # Safety
/// `h` as for [`player`].
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_stream_count(h: *mut c_void) -> i32 {
    entered!("sceAvPlayerStreamCount");
    player(h).map_or(abi::ERROR_INVALID_PARAMS, |p| p.stream_count())
}

/// d8FcbzfAdQw sceAvPlayerGetStreamInfo
///
/// # Safety
/// `h` as for [`player`]; `info` is null or writable for `SceAvPlayerStreamInfo`.
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_get_stream_info(
    h: *mut c_void,
    stream_id: u32,
    info: *mut StreamInfo,
) -> i32 {
    entered!("sceAvPlayerGetStreamInfo");
    let Some(p) = player(h) else {
        return abi::ERROR_INVALID_PARAMS;
    };
    if info.is_null() {
        return abi::ERROR_INVALID_PARAMS;
    }
    let mut out = StreamInfo::zeroed();
    let rc = p.stream_info(stream_id, &mut out);
    // SAFETY: writable per contract.
    unsafe { info.write_unaligned(out) };
    rc
}

/// ODJK2sn9w4A sceAvPlayerEnableStream
///
/// # Safety
/// `h` as for [`player`].
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_enable_stream(
    h: *mut c_void,
    stream_id: u32,
) -> i32 {
    entered!("sceAvPlayerEnableStream");
    player(h).map_or(abi::ERROR_INVALID_PARAMS, |p| p.enable_stream(stream_id))
}

/// ET4Gr-Uu07s sceAvPlayerStart
///
/// # Safety
/// `h` as for [`player`].
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_start(h: *mut c_void) -> i32 {
    entered!("sceAvPlayerStart");
    player(h).map_or(abi::ERROR_INVALID_PARAMS, |p| p.start())
}

/// ZC17w3vB5Lo sceAvPlayerStop
///
/// # Safety
/// `h` as for [`player`].
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_stop(h: *mut c_void) -> i32 {
    entered!("sceAvPlayerStop");
    player(h).map_or(abi::ERROR_INVALID_PARAMS, |p| p.stop())
}

/// 9y5v+fGN4Wk sceAvPlayerPause
///
/// # Safety
/// `h` as for [`player`].
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_pause(h: *mut c_void) -> i32 {
    entered!("sceAvPlayerPause");
    player(h).map_or(abi::ERROR_INVALID_PARAMS, |p| p.pause())
}

/// w5moABNwnRY sceAvPlayerResume
///
/// # Safety
/// `h` as for [`player`].
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_resume(h: *mut c_void) -> i32 {
    entered!("sceAvPlayerResume");
    player(h).map_or(abi::ERROR_INVALID_PARAMS, |p| p.resume())
}

/// JdksQu8pNdQ sceAvPlayerGetVideoDataEx
///
/// # Safety
/// `h` as for [`player`]; `info` is null or writable for `SceAvPlayerFrameInfoEx`.
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_get_video_data_ex(
    h: *mut c_void,
    info: *mut FrameInfoEx,
) -> Bool {
    entered!("sceAvPlayerGetVideoDataEx");
    let Some(p) = player(h) else {
        return 0;
    };
    if info.is_null() {
        return 0;
    }
    let mut out = FrameInfoEx::zeroed();
    if !p.video_data_ex(&mut out) {
        return 0;
    }
    // SAFETY: writable per contract.
    unsafe { info.write_unaligned(out) };
    1
}

/// Wnp1OVcrZgk sceAvPlayerGetAudioData
///
/// # Safety
/// `h` as for [`player`]; `info` is null or writable for `SceAvPlayerFrameInfo`.
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_get_audio_data(
    h: *mut c_void,
    info: *mut FrameInfo,
) -> Bool {
    entered!("sceAvPlayerGetAudioData");
    let Some(p) = player(h) else {
        return 0;
    };
    if info.is_null() {
        return 0;
    }
    let mut out = FrameInfo::zeroed();
    if !p.audio_data(&mut out) {
        return 0;
    }
    // SAFETY: writable per contract.
    unsafe { info.write_unaligned(out) };
    1
}

/// UbQoYawOsfY sceAvPlayerIsActive
///
/// # Safety
/// `h` as for [`player`].
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_is_active(h: *mut c_void) -> Bool {
    entered!("sceAvPlayerIsActive");
    Bool::from(player(h).is_some_and(|p| p.is_active()))
}

/// XC9wM+xULz8 sceAvPlayerJumpToTime
///
/// # Safety
/// `h` as for [`player`].
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_jump_to_time(
    h: *mut c_void,
    time_ms: u64,
) -> i32 {
    entered!("sceAvPlayerJumpToTime");
    player(h).map_or(abi::ERROR_INVALID_PARAMS, |p| p.jump_to_time(time_ms))
}

/// NkJwDzKmIlw sceAvPlayerClose
///
/// # Safety
/// `h` is any value; it is invalid after this call. Unknown or already closed handles
/// fail with INVALID_PARAMS.
pub unsafe extern "sysv64" fn skylinevice_native_avplayer_close(h: *mut c_void) -> i32 {
    entered!("sceAvPlayerClose");
    if h.is_null() {
        return abi::ERROR_INVALID_PARAMS;
    }
    // Unpublish first: a reentrant Close from the STOP callback, or a racing one, misses.
    let Some(p) = HANDLES.remove(h) else {
        return abi::ERROR_INVALID_PARAMS;
    };
    p.close();
    // Calls still in flight hold their own reference; the player drops with the last one.
    drop(p);
    abi::OK
}
