//! Runtime binding to the FFmpeg 7.x shared libraries (avformat-61, avcodec-61, avutil-59,
//! swresample-5, swscale-8).
//!
//! The libraries are loaded with `LoadLibraryExW` from `SV_FFMPEG_DIR` (absolute directory,
//! dependencies resolved from the same directory) or, when that is unset, from the normal DLL
//! search path. Nothing is linked at build time, so the crate keeps no FFmpeg build
//! dependency and a process without the DLLs reports a precise load error instead of a fake
//! player.
//!
//! The structure field offsets below were measured with `offsetof` against the FFmpeg 7.0
//! headers of the shared build (`ffmpeg-7.0/x64/release/include`) and the FFmpeg 7.1 headers
//! of Kyty's static build (`target/kyty/build/externals/ffmpeg-9ac4cfd195f1/include`); both
//! sets agree. FFmpeg only appends public fields within a major version, so the offsets are
//! valid for every library with the majors checked in [`Lib::load`].

use core::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

pub const AVFORMAT_MAJOR: u32 = 61;
pub const AVCODEC_MAJOR: u32 = 61;
pub const AVUTIL_MAJOR: u32 = 59;
pub const SWRESAMPLE_MAJOR: u32 = 5;
pub const SWSCALE_MAJOR: u32 = 8;

pub const AVMEDIA_TYPE_VIDEO: i32 = 0;
pub const AVMEDIA_TYPE_AUDIO: i32 = 1;
pub const AVMEDIA_TYPE_SUBTITLE: i32 = 3;

pub const AV_CODEC_ID_VP8: i32 = 139;
pub const AV_CODEC_ID_VP9: i32 = 167;
pub const AV_CODEC_ID_AV1: i32 = 225;
pub const AV_CODEC_ID_VORBIS: i32 = 86021;
pub const AV_CODEC_ID_OPUS: i32 = 86076;

pub const AV_PIX_FMT_NV12: i32 = 23;
pub const AV_SAMPLE_FMT_S16: i32 = 1;
pub const AVCOL_RANGE_JPEG: i32 = 2;
pub const SWS_FAST_BILINEAR: c_int = 1;
pub const AV_LOG_ERROR: c_int = 16;

pub const AVERROR_EOF: c_int = -541478725;
pub const AVERROR_EAGAIN: c_int = -11;
pub const AVERROR_EIO: c_int = -5;
pub const AVERROR_EINVAL: c_int = -22;
pub const AVSEEK_SIZE: c_int = 0x10000;
pub const AVSEEK_FORCE: c_int = 0x20000;
pub const AV_NOPTS_VALUE: i64 = i64::MIN;
pub const SEEK_SET: c_int = 0;
pub const SEEK_CUR: c_int = 1;
pub const SEEK_END: c_int = 2;

/// Field offsets (bytes) inside FFmpeg 7.x public structures.
pub mod off {
    pub const FMT_PB: usize = 32;
    pub const FMT_NB_STREAMS: usize = 44;
    pub const FMT_STREAMS: usize = 48;
    pub const FMT_DURATION: usize = 104;
    pub const FMT_INTERRUPT_CALLBACK: usize = 216;
    pub const FMT_INTERRUPT_OPAQUE: usize = 224;

    pub const STREAM_CODECPAR: usize = 16;
    pub const STREAM_TIME_BASE: usize = 32;
    pub const STREAM_DURATION: usize = 48;
    pub const STREAM_SAMPLE_ASPECT: usize = 72;
    pub const STREAM_METADATA: usize = 80;
    pub const STREAM_AVG_FRAME_RATE: usize = 88;
    pub const STREAM_R_FRAME_RATE: usize = 216;

    pub const PAR_CODEC_TYPE: usize = 0;
    pub const PAR_CODEC_ID: usize = 4;
    pub const PAR_WIDTH: usize = 72;
    pub const PAR_HEIGHT: usize = 76;
    pub const PAR_COLOR_RANGE: usize = 100;
    pub const PAR_COLOR_PRIMARIES: usize = 104;
    pub const PAR_COLOR_TRC: usize = 108;
    pub const PAR_CH_LAYOUT: usize = 128;
    pub const PAR_SAMPLE_RATE: usize = 152;
    pub const PAR_FRAME_SIZE: usize = 160;

    pub const PKT_SIZE: usize = 32;
    pub const PKT_STREAM_INDEX: usize = 36;

    pub const FRAME_DATA: usize = 0;
    pub const FRAME_LINESIZE: usize = 64;
    pub const FRAME_EXTENDED_DATA: usize = 96;
    pub const FRAME_WIDTH: usize = 104;
    pub const FRAME_HEIGHT: usize = 108;
    pub const FRAME_NB_SAMPLES: usize = 112;
    pub const FRAME_FORMAT: usize = 116;
    pub const FRAME_SAMPLE_ASPECT: usize = 128;
    pub const FRAME_PTS: usize = 136;
    pub const FRAME_SAMPLE_RATE: usize = 192;
    pub const FRAME_BEST_EFFORT_TS: usize = 320;
    pub const FRAME_CROP_TOP: usize = 368;
    pub const FRAME_CROP_BOTTOM: usize = 376;
    pub const FRAME_CROP_LEFT: usize = 384;
    pub const FRAME_CROP_RIGHT: usize = 392;
    pub const FRAME_CH_LAYOUT: usize = 408;

    pub const AVIO_BUFFER: usize = 8;
    pub const DICT_ENTRY_VALUE: usize = 8;
    pub const CH_LAYOUT_NB_CHANNELS: usize = 4;
}

/// `AVRational`, passed by value.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rational {
    pub num: c_int,
    pub den: c_int,
}

impl Rational {
    pub const MILLI: Rational = Rational { num: 1, den: 1000 };
    pub fn as_f64(self) -> f64 {
        if self.den == 0 {
            0.0
        } else {
            f64::from(self.num) / f64::from(self.den)
        }
    }
}

/// `sizeof(AVChannelLayout)`; used as opaque storage.
pub const CH_LAYOUT_SIZE: usize = 24;

/// Read a field of type `T` at `offset` bytes from `base`.
///
/// # Safety
/// `base + offset` must point to a readable `T` inside a live FFmpeg object.
pub unsafe fn field<T: Copy>(base: *const c_void, offset: usize) -> T {
    unsafe { base.cast::<u8>().add(offset).cast::<T>().read_unaligned() }
}

/// Write a field of type `T` at `offset` bytes from `base`.
///
/// # Safety
/// `base + offset` must point to a writable `T` inside a live FFmpeg object.
pub unsafe fn set_field<T: Copy>(base: *mut c_void, offset: usize, value: T) {
    unsafe {
        base.cast::<u8>()
            .add(offset)
            .cast::<T>()
            .write_unaligned(value)
    }
}

pub type ReadPacketFn = unsafe extern "C" fn(*mut c_void, *mut u8, c_int) -> c_int;
pub type WritePacketFn = unsafe extern "C" fn(*mut c_void, *const u8, c_int) -> c_int;
pub type SeekFn = unsafe extern "C" fn(*mut c_void, i64, c_int) -> i64;
pub type InterruptFn = unsafe extern "C" fn(*mut c_void) -> c_int;

macro_rules! ffmpeg_table {
    ($( $lib:ident : { $( $name:ident : fn($($arg:ty),*) $(-> $ret:ty)? ;)* } )*) => {
        /// Resolved FFmpeg entry points.
        #[allow(non_snake_case)]
        pub struct Lib {
            $( $( pub $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?, )* )*
        }

        impl Lib {
            #[cfg(windows)]
            fn resolve(modules: &Modules) -> Result<Lib, String> {
                Ok(Lib {
                    $( $( $name: {
                        let p = modules.$lib.symbol(concat!(stringify!($name), "\0"))?;
                        // SAFETY: the symbol is the FFmpeg export of that name; the signature
                        // above is the one declared by the matching FFmpeg 7.x header.
                        unsafe { core::mem::transmute::<*mut c_void, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(p) }
                    }, )* )*
                })
            }
        }
    };
}

ffmpeg_table! {
    avutil: {
        avutil_version: fn() -> u32;
        av_log_set_level: fn(c_int);
        av_malloc: fn(usize) -> *mut c_void;
        av_free: fn(*mut c_void);
        av_freep: fn(*mut c_void);
        av_frame_alloc: fn() -> *mut c_void;
        av_frame_free: fn(*mut *mut c_void);
        av_frame_unref: fn(*mut c_void);
        av_dict_get: fn(*const c_void, *const c_char, *const c_void, c_int) -> *mut c_void;
        av_dict_set: fn(*mut *mut c_void, *const c_char, *const c_char, c_int) -> c_int;
        av_dict_free: fn(*mut *mut c_void);
        av_rescale_q: fn(i64, Rational, Rational) -> i64;
        av_strerror: fn(c_int, *mut c_char, usize) -> c_int;
        av_channel_layout_copy: fn(*mut c_void, *const c_void) -> c_int;
        av_channel_layout_uninit: fn(*mut c_void);
    }
    swresample: {
        swresample_version: fn() -> u32;
        swr_alloc_set_opts2: fn(*mut *mut c_void, *const c_void, c_int, c_int, *const c_void, c_int, c_int, c_int, *mut c_void) -> c_int;
        swr_init: fn(*mut c_void) -> c_int;
        swr_free: fn(*mut *mut c_void);
        swr_convert: fn(*mut c_void, *const *mut u8, c_int, *const *const u8, c_int) -> c_int;
        swr_get_out_samples: fn(*mut c_void, c_int) -> c_int;
    }
    swscale: {
        swscale_version: fn() -> u32;
        sws_getContext: fn(c_int, c_int, c_int, c_int, c_int, c_int, c_int, *mut c_void, *mut c_void, *const f64) -> *mut c_void;
        sws_freeContext: fn(*mut c_void);
        sws_scale: fn(*mut c_void, *const *const u8, *const c_int, c_int, c_int, *const *mut u8, *const c_int) -> c_int;
    }
    avcodec: {
        avcodec_version: fn() -> u32;
        avcodec_find_decoder: fn(c_int) -> *const c_void;
        avcodec_alloc_context3: fn(*const c_void) -> *mut c_void;
        avcodec_parameters_to_context: fn(*mut c_void, *const c_void) -> c_int;
        avcodec_open2: fn(*mut c_void, *const c_void, *mut *mut c_void) -> c_int;
        avcodec_free_context: fn(*mut *mut c_void);
        avcodec_send_packet: fn(*mut c_void, *const c_void) -> c_int;
        avcodec_receive_frame: fn(*mut c_void, *mut c_void) -> c_int;
        avcodec_flush_buffers: fn(*mut c_void);
        av_packet_alloc: fn() -> *mut c_void;
        av_packet_free: fn(*mut *mut c_void);
    }
    avformat: {
        avformat_version: fn() -> u32;
        avformat_alloc_context: fn() -> *mut c_void;
        avformat_free_context: fn(*mut c_void);
        avformat_open_input: fn(*mut *mut c_void, *const c_char, *const c_void, *mut *mut c_void) -> c_int;
        avformat_find_stream_info: fn(*mut c_void, *mut *mut c_void) -> c_int;
        avformat_close_input: fn(*mut *mut c_void);
        av_read_frame: fn(*mut c_void, *mut c_void) -> c_int;
        avformat_seek_file: fn(*mut c_void, c_int, i64, i64, i64, c_int) -> c_int;
        avio_alloc_context: fn(*mut u8, c_int, c_int, *mut c_void, Option<ReadPacketFn>, Option<WritePacketFn>, Option<SeekFn>) -> *mut c_void;
        avio_context_free: fn(*mut *mut c_void);
    }
}

// SAFETY: the table only holds function pointers into libraries that stay loaded for the
// life of the process.
unsafe impl Send for Lib {}
unsafe impl Sync for Lib {}

impl Lib {
    /// FFmpeg error text for `code`.
    pub fn error_text(&self, code: c_int) -> String {
        let mut buf = [0 as c_char; 128];
        // SAFETY: the buffer is writable for its length.
        let rc = unsafe { (self.av_strerror)(code, buf.as_mut_ptr(), buf.len()) };
        if rc < 0 {
            return format!("ffmpeg error {code}");
        }
        // SAFETY: av_strerror NUL-terminates within the buffer.
        unsafe { core::ffi::CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn rescale_to_ms(&self, value: i64, time_base: Rational) -> u64 {
        if value == AV_NOPTS_VALUE || time_base.den == 0 {
            return 0;
        }
        // SAFETY: pure arithmetic export.
        let ms = unsafe { (self.av_rescale_q)(value, time_base, Rational::MILLI) };
        ms.max(0) as u64
    }

    pub fn rescale_from_ms(&self, ms: u64, time_base: Rational) -> i64 {
        let ms = i64::try_from(ms).unwrap_or(i64::MAX);
        if time_base.num == 0 {
            return ms.saturating_mul(1000);
        }
        // SAFETY: pure arithmetic export.
        unsafe { (self.av_rescale_q)(ms, Rational::MILLI, time_base) }
    }
}

/// The process-wide FFmpeg binding, loaded on first use.
pub fn lib() -> Result<&'static Lib, &'static str> {
    static LIB: OnceLock<Result<Lib, String>> = OnceLock::new();
    LIB.get_or_init(|| {
        let result = Lib::load();
        match &result {
            Ok(_) => eprintln!("[avplayer-native] FFmpeg shared libraries loaded"),
            Err(e) => eprintln!("[avplayer-native] FFmpeg unavailable: {e}"),
        }
        result
    })
    .as_ref()
    .map_err(String::as_str)
}

#[cfg(windows)]
struct Module(*mut c_void);

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetLastError() -> u32;
}

#[cfg(windows)]
const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x8;

#[cfg(windows)]
impl Module {
    fn open(dir: Option<&std::path::Path>, file: &str) -> Result<Module, String> {
        use std::os::windows::ffi::OsStrExt;
        let (path, flags) = match dir {
            Some(d) => (d.join(file).into_os_string(), LOAD_WITH_ALTERED_SEARCH_PATH),
            None => (std::ffi::OsString::from(file), 0),
        };
        let wide: Vec<u16> = path.encode_wide().chain(Some(0)).collect();
        // SAFETY: `wide` is a NUL-terminated UTF-16 path.
        let handle = unsafe { LoadLibraryExW(wide.as_ptr(), core::ptr::null_mut(), flags) };
        if handle.is_null() {
            // SAFETY: plain Win32 query.
            let err = unsafe { GetLastError() };
            return Err(format!(
                "LoadLibraryExW({}) failed, Win32 error {err}",
                path.to_string_lossy()
            ));
        }
        Ok(Module(handle))
    }

    fn symbol(&self, name: &str) -> Result<*mut c_void, String> {
        // SAFETY: `name` is NUL-terminated by the caller macro.
        let p = unsafe { GetProcAddress(self.0, name.as_ptr()) };
        if p.is_null() {
            Err(format!(
                "missing FFmpeg export {}",
                name.trim_end_matches('\0')
            ))
        } else {
            Ok(p)
        }
    }
}

#[cfg(windows)]
struct Modules {
    avutil: Module,
    swresample: Module,
    swscale: Module,
    avcodec: Module,
    avformat: Module,
}

impl Lib {
    #[cfg(not(windows))]
    fn load() -> Result<Lib, String> {
        Err("the native AvPlayer binds FFmpeg DLLs and is Windows-only".into())
    }

    #[cfg(windows)]
    fn load() -> Result<Lib, String> {
        let dir = std::env::var_os("SV_FFMPEG_DIR").map(std::path::PathBuf::from);
        if let Some(d) = &dir
            && !d.is_absolute()
        {
            return Err(format!("SV_FFMPEG_DIR must be absolute: {}", d.display()));
        }
        let d = dir.as_deref();
        // Dependency order, so each library finds the ones it imports already loaded.
        let modules = Modules {
            avutil: Module::open(d, &format!("avutil-{AVUTIL_MAJOR}.dll"))?,
            swresample: Module::open(d, &format!("swresample-{SWRESAMPLE_MAJOR}.dll"))?,
            swscale: Module::open(d, &format!("swscale-{SWSCALE_MAJOR}.dll"))?,
            avcodec: Module::open(d, &format!("avcodec-{AVCODEC_MAJOR}.dll"))?,
            avformat: Module::open(d, &format!("avformat-{AVFORMAT_MAJOR}.dll"))?,
        };
        // `Module` has no Drop: the libraries are never unloaded, so every pointer in `lib`
        // stays valid for the life of the process.
        let lib = Lib::resolve(&modules)?;
        // SAFETY: version queries take no arguments.
        let versions = unsafe {
            [
                ("avformat", (lib.avformat_version)() >> 16, AVFORMAT_MAJOR),
                ("avcodec", (lib.avcodec_version)() >> 16, AVCODEC_MAJOR),
                ("avutil", (lib.avutil_version)() >> 16, AVUTIL_MAJOR),
                (
                    "swresample",
                    (lib.swresample_version)() >> 16,
                    SWRESAMPLE_MAJOR,
                ),
                ("swscale", (lib.swscale_version)() >> 16, SWSCALE_MAJOR),
            ]
        };
        for (name, got, want) in versions {
            if got != want {
                return Err(format!(
                    "{name} major {got} does not match the measured struct layouts (major {want})"
                ));
            }
        }
        // SAFETY: global log level setter.
        unsafe { (lib.av_log_set_level)(AV_LOG_ERROR) };
        Ok(lib)
    }
}
