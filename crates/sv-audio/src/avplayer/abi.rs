//! Guest ABI of libSceAvPlayer as the title uses it: structure layouts, callback types,
//! event ids and error codes. Layouts follow `third_party/KytyPS5/src/libs/avPlayer.cpp`
//! (pinned `d3e3251`) and are cross-checked against the retail call site
//! `sub_8D53620` (InitEx at 08D53780, PostInit at 08D537E2): the title writes
//! `this_size = 560` and `num_output_video_framebuffers = 3` at offset 552 of the InitEx
//! block, and `video_decoder_init.decoder_type = 1` (Software2) at offset 8 of PostInit.
//! The audio consumer `sub_8D570C0` reads `channel_count` at +24, `sample_rate` at +28 and
//! `size` at +32 of the frame returned by GetAudioData.

use core::ffi::{c_char, c_void};

pub type Bool = u8;

pub type AllocateFn = unsafe extern "sysv64" fn(*mut c_void, u32, u32) -> *mut c_void;
pub type DeallocateFn = unsafe extern "sysv64" fn(*mut c_void, *mut c_void);
pub type OpenFileFn = unsafe extern "sysv64" fn(*mut c_void, *const c_char) -> i32;
pub type CloseFileFn = unsafe extern "sysv64" fn(*mut c_void) -> i32;
pub type ReadOffsetFn = unsafe extern "sysv64" fn(*mut c_void, *mut u8, u64, u32) -> i32;
pub type SizeFileFn = unsafe extern "sysv64" fn(*mut c_void) -> u64;
/// `(object, event_id, source_id, event_data)`
pub type EventFn = unsafe extern "sysv64" fn(*mut c_void, i32, i32, *mut c_void);

pub const EVENT_STATE_STOP: i32 = 0x01;
pub const EVENT_STATE_READY: i32 = 0x02;
pub const EVENT_STATE_PLAY: i32 = 0x03;
pub const EVENT_STATE_PAUSE: i32 = 0x04;
pub const EVENT_WARNING_ID: i32 = 0x20;

pub const OK: i32 = 0;
pub const ERROR_INVALID_PARAMS: i32 = -2140536831; // 0x806A0001
pub const ERROR_OPERATION_FAILED: i32 = -2140536830; // 0x806A0002
pub const ERROR_NO_MEMORY: i32 = -2140536829; // 0x806A0003
pub const ERROR_NOT_SUPPORTED: i32 = -2140536828; // 0x806A0004
pub const WARNING_LOOPING_BACK: i32 = -2140536671; // 0x806A00A1
pub const WARNING_JUMP_COMPLETE: i32 = -2140536669; // 0x806A00A3

pub const TRICK_SPEED_NORMAL: i32 = 100;

pub const DEMUX_BUFFER_DEFAULT: u32 = 4 * 1024 * 1024;
pub const DEMUX_BUFFER_MIN: u32 = 128 * 1024;
pub const DEMUX_BUFFER_MAX: u32 = 32 * 1024 * 1024;
pub const AUDIO_BUFFERS: usize = 8;

pub const SOURCE_UNKNOWN: u32 = 0;
pub const SOURCE_FILE_MP4: u32 = 1;
pub const SOURCE_FILE_WEBM: u32 = 2;
pub const SOURCE_HLS: u32 = 8;

pub const STREAM_UNKNOWN: u32 = 0;
pub const STREAM_VIDEO: u32 = 1;
pub const STREAM_AUDIO: u32 = 2;
pub const STREAM_TIMED_TEXT: u32 = 3;

pub const VIDEO_DECODER_SOFTWARE2: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MemAllocator {
    pub object: *mut c_void,
    pub allocate: Option<AllocateFn>,
    pub deallocate: Option<DeallocateFn>,
    pub allocate_texture: Option<AllocateFn>,
    pub deallocate_texture: Option<DeallocateFn>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FileReplacement {
    pub object: *mut c_void,
    pub open: Option<OpenFileFn>,
    pub close: Option<CloseFileFn>,
    pub read_offset: Option<ReadOffsetFn>,
    pub size: Option<SizeFileFn>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EventReplacement {
    pub object: *mut c_void,
    pub callback: Option<EventFn>,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ThreadInfo {
    pub priority: u32,
    pub stack_size: u32,
    pub affinity: u64,
    pub reserved: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct InitDataEx {
    pub this_size: usize,
    pub memory: MemAllocator,
    pub file: FileReplacement,
    pub event: EventReplacement,
    pub default_language: *const c_char,
    pub debug_level: i32,
    pub auto_start: Bool,
    pub reserved: [u8; 3],
    pub audio_decoder: ThreadInfo,
    pub video_decoder: ThreadInfo,
    pub demuxer: ThreadInfo,
    pub event_thread: ThreadInfo,
    pub call_queue: ThreadInfo,
    pub http_command_processor: ThreadInfo,
    pub http_segment_manager: ThreadInfo,
    pub http_streamlist: ThreadInfo,
    pub file_streaming: ThreadInfo,
    pub num_output_video_framebuffers: i32,
    pub reserved2: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DecoderInit {
    /// Video: 0 default, 1 Software2. Audio: 0 default.
    pub decoder_type: u32,
    pub reserved: [u8; 4],
    pub params: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PostInitData {
    pub demux_video_buffer_size: u32,
    pub reserved: [u8; 4],
    pub video_decoder_init: DecoderInit,
    pub audio_decoder_init: DecoderInit,
    pub http_context_id: u32,
    pub ssl_context_id: u32,
    pub reserved2: [u8; 56],
}

impl Default for PostInitData {
    fn default() -> Self {
        let blank = DecoderInit {
            decoder_type: 0,
            reserved: [0; 4],
            params: [0; 32],
        };
        Self {
            demux_video_buffer_size: DEMUX_BUFFER_DEFAULT,
            reserved: [0; 4],
            video_decoder_init: blank,
            audio_decoder_init: blank,
            http_context_id: 0,
            ssl_context_id: 0,
            reserved2: [0; 56],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct AudioDetails {
    pub channel_count: u16,
    pub reserved: [u8; 2],
    pub sample_rate: u32,
    pub size: u32,
    pub language_code: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct VideoDetails {
    pub width: u32,
    pub height: u32,
    pub aspect_ratio: f32,
    pub language_code: [u8; 4],
}

/// `SceAvPlayerStreamDetails`: 16-byte union.
#[repr(C)]
#[derive(Clone, Copy)]
pub union StreamDetails {
    pub audio: AudioDetails,
    pub video: VideoDetails,
    pub reserved: [u8; 16],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioDetailsEx {
    pub channel_count: u16,
    pub reserved: [u8; 2],
    pub sample_rate: u32,
    pub size: u32,
    pub language_code: [u8; 4],
    pub reserved1: [u8; 64],
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct VideoDetailsEx {
    pub width: u32,
    pub height: u32,
    pub aspect_ratio: f32,
    pub language_code: [u8; 4],
    pub reserved: [u8; 4],
    pub crop_left_offset: u32,
    pub crop_right_offset: u32,
    pub crop_top_offset: u32,
    pub crop_bottom_offset: u32,
    pub pitch: u32,
    pub luma_bit_depth: u8,
    pub chroma_bit_depth: u8,
    pub video_full_range_flag: Bool,
    pub reserved2: [u8; 5],
    pub framerate: f64,
    pub colour_primaries: u32,
    pub transfer_characteristics: u32,
    pub reserved3: [u8; 16],
}

impl Default for AudioDetailsEx {
    fn default() -> Self {
        Self {
            channel_count: 0,
            reserved: [0; 2],
            sample_rate: 0,
            size: 0,
            language_code: [0; 4],
            reserved1: [0; 64],
        }
    }
}

/// `SceAvPlayerStreamDetailsEx`: 80-byte union.
#[repr(C)]
#[derive(Clone, Copy)]
pub union StreamDetailsEx {
    pub audio: AudioDetailsEx,
    pub video: VideoDetailsEx,
    pub reserved: [u8; 80],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FrameInfo {
    pub data: *mut u8,
    pub reserved: [u8; 4],
    pub time_stamp: u64,
    pub details: StreamDetails,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FrameInfoEx {
    pub data: *mut u8,
    pub reserved: [u8; 4],
    pub time_stamp: u64,
    pub details: StreamDetailsEx,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StreamInfo {
    pub stream_type: u32,
    pub reserved: [u8; 4],
    pub details: StreamDetails,
    pub duration: u64,
}

impl FrameInfoEx {
    pub fn zeroed() -> Self {
        Self {
            data: core::ptr::null_mut(),
            reserved: [0; 4],
            time_stamp: 0,
            details: StreamDetailsEx { reserved: [0; 80] },
        }
    }
}

impl FrameInfo {
    pub fn zeroed() -> Self {
        Self {
            data: core::ptr::null_mut(),
            reserved: [0; 4],
            time_stamp: 0,
            details: StreamDetails { reserved: [0; 16] },
        }
    }
}

impl StreamInfo {
    pub fn zeroed() -> Self {
        Self {
            stream_type: STREAM_UNKNOWN,
            reserved: [0; 4],
            details: StreamDetails { reserved: [0; 16] },
            duration: 0,
        }
    }
}

// Layout checks against the Kyty static_asserts and the retail call sites.
const _: () = {
    use core::mem::{offset_of, size_of};
    assert!(size_of::<MemAllocator>() == 40);
    assert!(size_of::<FileReplacement>() == 40);
    assert!(size_of::<EventReplacement>() == 16);
    assert!(size_of::<ThreadInfo>() == 48);
    assert!(offset_of!(InitDataEx, memory) == 8);
    assert!(offset_of!(InitDataEx, file) == 48);
    assert!(offset_of!(InitDataEx, event) == 88);
    assert!(offset_of!(InitDataEx, default_language) == 104);
    assert!(offset_of!(InitDataEx, debug_level) == 112);
    assert!(offset_of!(InitDataEx, auto_start) == 116);
    assert!(offset_of!(InitDataEx, audio_decoder) == 120);
    assert!(offset_of!(InitDataEx, num_output_video_framebuffers) == 552);
    assert!(size_of::<InitDataEx>() == 560);
    assert!(size_of::<DecoderInit>() == 40);
    assert!(offset_of!(PostInitData, video_decoder_init) == 8);
    assert!(offset_of!(PostInitData, audio_decoder_init) == 48);
    assert!(offset_of!(PostInitData, http_context_id) == 88);
    assert!(size_of::<PostInitData>() == 152);
    assert!(size_of::<StreamDetails>() == 16);
    assert!(size_of::<StreamDetailsEx>() == 80);
    assert!(offset_of!(VideoDetailsEx, pitch) == 36);
    assert!(offset_of!(VideoDetailsEx, framerate) == 48);
    assert!(offset_of!(FrameInfo, time_stamp) == 16);
    assert!(offset_of!(FrameInfo, details) == 24);
    assert!(size_of::<FrameInfo>() == 40);
    assert!(offset_of!(FrameInfoEx, details) == 24);
    assert!(size_of::<FrameInfoEx>() == 104);
    assert!(offset_of!(StreamInfo, details) == 8);
    assert!(offset_of!(StreamInfo, duration) == 24);
    assert!(size_of::<StreamInfo>() == 32);
};
