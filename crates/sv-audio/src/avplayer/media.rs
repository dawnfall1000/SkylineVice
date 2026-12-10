//! FFmpeg-owning types: the demuxer input over the title's file callbacks or a host file,
//! per-stream metadata snapshots, packets, decoders and the frame converters that write
//! title output buffers (NV12 video planes, interleaved s16 audio).

use core::ffi::{c_char, c_int, c_void};
use std::ffi::CString;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::abi::FileReplacement;
use super::ffi::{self, Lib, Rational, field, off, set_field};

/// Errors carry a short description for the log; the guest sees an AvPlayer error code.
pub type MediaResult<T> = Result<T, String>;

// ---------------------------------------------------------------------------------------
// File access

enum FileBackend {
    /// The title's file replacement, opened on the title thread in AddSource.
    Title {
        repl: FileReplacement,
    },
    Host {
        file: std::fs::File,
    },
}

/// Byte source behind the AVIO context.
pub struct FileIo {
    backend: FileBackend,
    pos: u64,
    size: u64,
}

// SAFETY: the title callbacks are plain function pointers with the title's object pointer;
// one thread at a time drives the demuxer.
unsafe impl Send for FileIo {}

impl FileIo {
    /// Open through the title replacement (when it supplies `open`) or a host file.
    pub fn open(path: &str, repl: &FileReplacement) -> MediaResult<FileIo> {
        if let Some(open) = repl.open {
            let (Some(_), Some(_), Some(size_fn)) = (repl.close, repl.read_offset, repl.size)
            else {
                return Err("file replacement without close/read_offset/size".into());
            };
            let c = CString::new(path).map_err(|_| "path contains NUL".to_string())?;
            // SAFETY: title callback; `c` outlives the call.
            let rc = unsafe { open(repl.object, c.as_ptr()) };
            if rc < 0 {
                return Err(format!("title open({path}) returned {rc:#x}"));
            }
            // From here the title file is open; dropping `io` closes it.
            let mut io = FileIo {
                backend: FileBackend::Title { repl: *repl },
                pos: 0,
                size: 0,
            };
            // SAFETY: title callback.
            io.size = unsafe { size_fn(repl.object) };
            io.check_size()?;
            return Ok(io);
        }
        let host =
            super::host::resolve_path(path).ok_or_else(|| format!("no host path for {path}"))?;
        let file =
            std::fs::File::open(&host).map_err(|e| format!("open {}: {e}", host.display()))?;
        let size = file
            .metadata()
            .map_err(|e| format!("stat {}: {e}", host.display()))?
            .len();
        let io = FileIo {
            backend: FileBackend::Host { file },
            pos: 0,
            size,
        };
        io.check_size()?;
        Ok(io)
    }

    fn check_size(&self) -> MediaResult<()> {
        if self.size == 0 || self.size > i64::MAX as u64 {
            Err(format!("unusable file size {}", self.size))
        } else {
            Ok(())
        }
    }

    fn read(&mut self, buf: &mut [u8]) -> c_int {
        if self.pos >= self.size {
            return ffi::AVERROR_EOF;
        }
        let len = buf
            .len()
            .min((self.size - self.pos) as usize)
            .min(c_int::MAX as usize);
        let got: i64 = match &mut self.backend {
            FileBackend::Title { repl } => match repl.read_offset {
                // SAFETY: title callback writing at most `len` bytes into `buf`.
                Some(read) => {
                    i64::from(unsafe { read(repl.object, buf.as_mut_ptr(), self.pos, len as u32) })
                }
                None => -1,
            },
            FileBackend::Host { file } => {
                let mut done = 0usize;
                let res = file.seek(SeekFrom::Start(self.pos)).and_then(|_| {
                    while done < len {
                        match file.read(&mut buf[done..len])? {
                            0 => break,
                            n => done += n,
                        }
                    }
                    Ok(())
                });
                if res.is_err() { -1 } else { done as i64 }
            }
        };
        if got < 0 {
            return got.max(i64::from(c_int::MIN)) as c_int;
        }
        if got == 0 || got as usize > len {
            return ffi::AVERROR_EIO;
        }
        self.pos += got as u64;
        got as c_int
    }

    fn seek(&mut self, offset: i64, whence: c_int) -> i64 {
        if whence & ffi::AVSEEK_SIZE != 0 {
            return self.size as i64;
        }
        let base = match whence & !ffi::AVSEEK_FORCE {
            ffi::SEEK_SET => 0i64,
            ffi::SEEK_CUR => self.pos as i64,
            ffi::SEEK_END => self.size as i64,
            _ => return i64::from(ffi::AVERROR_EINVAL),
        };
        match base.checked_add(offset) {
            Some(p) if p >= 0 => {
                self.pos = p as u64;
                p
            }
            _ => i64::from(ffi::AVERROR_EINVAL),
        }
    }
}

impl Drop for FileIo {
    fn drop(&mut self) {
        if let FileBackend::Title { repl } = &self.backend
            && let Some(close) = repl.close
        {
            // SAFETY: closes the file opened in `FileIo::open`.
            unsafe { close(repl.object) };
        }
    }
}

unsafe extern "C" fn avio_read(opaque: *mut c_void, buf: *mut u8, len: c_int) -> c_int {
    if len <= 0 {
        return 0;
    }
    // SAFETY: `opaque` is the boxed FileIo owned by the Input that owns this AVIO context;
    // FFmpeg passes a writable buffer of `len` bytes.
    let (io, buf) = unsafe {
        (
            &mut *opaque.cast::<FileIo>(),
            core::slice::from_raw_parts_mut(buf, len as usize),
        )
    };
    io.read(buf)
}

unsafe extern "C" fn avio_seek(opaque: *mut c_void, offset: i64, whence: c_int) -> i64 {
    // SAFETY: as for `avio_read`.
    unsafe { &mut *opaque.cast::<FileIo>() }.seek(offset, whence)
}

unsafe extern "C" fn io_interrupt(opaque: *mut c_void) -> c_int {
    // SAFETY: `opaque` is the AtomicBool kept alive by the Input.
    c_int::from(unsafe { &*opaque.cast::<AtomicBool>() }.load(Ordering::Relaxed))
}

// ---------------------------------------------------------------------------------------
// Streams

/// What the player needs about one container stream, read once after probing.
#[derive(Clone, Debug)]
pub struct StreamDesc {
    pub media_type: i32,
    pub codec_id: i32,
    pub time_base: Rational,
    pub duration_ms: u64,
    pub width: u32,
    pub height: u32,
    pub sample_aspect: Rational,
    pub color_range: i32,
    pub color_primaries: u32,
    pub color_trc: u32,
    pub channels: u32,
    pub sample_rate: u32,
    pub frame_size: u32,
    pub frame_rate: f64,
    pub language: [u8; 4],
    pub decoder_available: bool,
}

impl StreamDesc {
    pub fn full_range(&self) -> bool {
        self.color_range == ffi::AVCOL_RANGE_JPEG
    }
}

fn language(lib: &Lib, metadata: *const c_void) -> [u8; 4] {
    let mut out = [0u8; 4];
    // SAFETY: `metadata` is the stream's AVDictionary (or null); the key is NUL-terminated.
    let entry = unsafe { (lib.av_dict_get)(metadata, c"language".as_ptr(), core::ptr::null(), 0) };
    if !entry.is_null() {
        // SAFETY: AVDictionaryEntry.value is a NUL-terminated string.
        let value: *const c_char = unsafe { field(entry, off::DICT_ENTRY_VALUE) };
        if !value.is_null() {
            let bytes = unsafe { core::ffi::CStr::from_ptr(value) }.to_bytes();
            let n = bytes.len().min(3);
            out[..n].copy_from_slice(&bytes[..n]);
            return out;
        }
    }
    *b"und\0"
}

// ---------------------------------------------------------------------------------------
// Demuxer input

/// An open container: AVFormatContext over a custom AVIO context.
pub struct Input {
    lib: &'static Lib,
    fmt: *mut c_void,
    avio: *mut c_void,
    /// Read through the AVIO opaque pointer; owned here so it outlives the AVIO context.
    _io: Box<FileIo>,
    interrupt: Arc<AtomicBool>,
    pub streams: Vec<StreamDesc>,
    pub container_duration_ms: u64,
}

// SAFETY: the FFmpeg objects are used by one thread at a time (the Source's lifecycle lock or
// the demux worker that holds the Input's mutex).
unsafe impl Send for Input {}

impl Input {
    pub fn open(
        lib: &'static Lib,
        path: &str,
        repl: &FileReplacement,
        interrupt: Arc<AtomicBool>,
    ) -> MediaResult<Input> {
        const AVIO_BUFFER: usize = 64 * 1024;
        let mut io = Box::new(FileIo::open(path, repl)?);
        // SAFETY: FFmpeg allocator.
        let buffer = unsafe { (lib.av_malloc)(AVIO_BUFFER) }.cast::<u8>();
        if buffer.is_null() {
            return Err("av_malloc failed".into());
        }
        let opaque = (&raw mut *io).cast::<c_void>();
        // SAFETY: `buffer` is av_malloc'ed; `opaque` lives in the Box kept by the Input.
        let avio = unsafe {
            (lib.avio_alloc_context)(
                buffer,
                AVIO_BUFFER as c_int,
                0,
                opaque,
                Some(avio_read),
                None,
                Some(avio_seek),
            )
        };
        if avio.is_null() {
            // SAFETY: frees the buffer allocated above.
            unsafe { (lib.av_free)(buffer.cast()) };
            return Err("avio_alloc_context failed".into());
        }
        // SAFETY: FFmpeg allocator.
        let mut fmt = unsafe { (lib.avformat_alloc_context)() };
        let mut input = Input {
            lib,
            fmt: core::ptr::null_mut(),
            avio,
            _io: io,
            interrupt,
            streams: Vec::new(),
            container_duration_ms: 0,
        };
        if fmt.is_null() {
            return Err("avformat_alloc_context failed".into());
        }
        // SAFETY: fields of the freshly allocated AVFormatContext (offsets in `ffi::off`).
        unsafe {
            set_field(fmt, off::FMT_PB, avio);
            set_field(
                fmt,
                off::FMT_INTERRUPT_CALLBACK,
                Some(io_interrupt as ffi::InterruptFn),
            );
            set_field(
                fmt,
                off::FMT_INTERRUPT_OPAQUE,
                Arc::as_ptr(&input.interrupt).cast::<c_void>(),
            );
        }
        let url = CString::new(path).ok();
        let url_ptr = url.as_ref().map_or(core::ptr::null(), |u| u.as_ptr());
        // SAFETY: on failure FFmpeg frees `fmt` and nulls it; the custom AVIO stays ours.
        let rc = unsafe {
            (lib.avformat_open_input)(&mut fmt, url_ptr, core::ptr::null(), core::ptr::null_mut())
        };
        if rc < 0 {
            return Err(format!(
                "avformat_open_input({path}): {}",
                lib.error_text(rc)
            ));
        }
        input.fmt = fmt;
        // SAFETY: open context.
        let rc = unsafe { (lib.avformat_find_stream_info)(fmt, core::ptr::null_mut()) };
        if rc < 0 {
            return Err(format!("avformat_find_stream_info: {}", lib.error_text(rc)));
        }
        input.snapshot();
        Ok(input)
    }

    fn snapshot(&mut self) {
        let lib = self.lib;
        // SAFETY: AVFormatContext fields after a successful probe.
        let (count, streams, duration): (u32, *const *mut c_void, i64) = unsafe {
            (
                field(self.fmt, off::FMT_NB_STREAMS),
                field(self.fmt, off::FMT_STREAMS),
                field(self.fmt, off::FMT_DURATION),
            )
        };
        self.container_duration_ms = if duration > 0 {
            (duration / 1000) as u64
        } else {
            0
        };
        self.streams = (0..count as usize)
            .map(|i| {
                // SAFETY: `streams` has `count` valid AVStream pointers, each with codecpar.
                unsafe {
                    let s = *streams.add(i);
                    let par: *mut c_void = field(s, off::STREAM_CODECPAR);
                    let time_base: Rational = field(s, off::STREAM_TIME_BASE);
                    let sdur: i64 = field(s, off::STREAM_DURATION);
                    let avg: Rational = field(s, off::STREAM_AVG_FRAME_RATE);
                    let real: Rational = field(s, off::STREAM_R_FRAME_RATE);
                    let codec_id: i32 = field(par, off::PAR_CODEC_ID);
                    StreamDesc {
                        media_type: field(par, off::PAR_CODEC_TYPE),
                        codec_id,
                        time_base,
                        duration_ms: if sdur != ffi::AV_NOPTS_VALUE {
                            lib.rescale_to_ms(sdur, time_base)
                        } else {
                            self.container_duration_ms
                        },
                        width: field::<i32>(par, off::PAR_WIDTH).max(0) as u32,
                        height: field::<i32>(par, off::PAR_HEIGHT).max(0) as u32,
                        sample_aspect: field(s, off::STREAM_SAMPLE_ASPECT),
                        color_range: field(par, off::PAR_COLOR_RANGE),
                        color_primaries: field(par, off::PAR_COLOR_PRIMARIES),
                        color_trc: field(par, off::PAR_COLOR_TRC),
                        channels: field::<i32>(par, off::PAR_CH_LAYOUT + off::CH_LAYOUT_NB_CHANNELS)
                            .max(0) as u32,
                        sample_rate: field::<i32>(par, off::PAR_SAMPLE_RATE).max(0) as u32,
                        frame_size: field::<i32>(par, off::PAR_FRAME_SIZE).max(0) as u32,
                        frame_rate: if avg.num != 0 {
                            avg.as_f64()
                        } else {
                            real.as_f64()
                        },
                        language: language(lib, field(s, off::STREAM_METADATA)),
                        decoder_available: !(lib.avcodec_find_decoder)(codec_id).is_null(),
                    }
                }
            })
            .collect();
    }

    fn codecpar(&self, index: usize) -> *const c_void {
        // SAFETY: `index` < nb_streams (callers index `self.streams`).
        unsafe {
            let streams: *const *mut c_void = field(self.fmt, off::FMT_STREAMS);
            field(*streams.add(index), off::STREAM_CODECPAR)
        }
    }

    /// Read the next packet. `Ok(None)` at end of file.
    pub fn read(&mut self) -> MediaResult<Option<Packet>> {
        let pkt = Packet::alloc(self.lib)?;
        // SAFETY: open context, fresh packet.
        let rc = unsafe { (self.lib.av_read_frame)(self.fmt, pkt.0) };
        match rc {
            0.. => Ok(Some(pkt)),
            ffi::AVERROR_EOF => Ok(None),
            _ => Err(format!("av_read_frame: {}", self.lib.error_text(rc))),
        }
    }

    /// Seek every stream to `ms` (keyframe at or before when the container allows).
    pub fn seek_ms(&mut self, stream: Option<usize>, ms: u64) -> MediaResult<()> {
        let (index, ts) = match stream {
            Some(i) => (
                i as c_int,
                self.lib.rescale_from_ms(ms, self.streams[i].time_base),
            ),
            None => (
                -1,
                i64::try_from(ms).unwrap_or(i64::MAX).saturating_mul(1000),
            ),
        };
        // SAFETY: open context.
        let rc =
            unsafe { (self.lib.avformat_seek_file)(self.fmt, index, i64::MIN, ts, i64::MAX, 0) };
        if rc < 0 {
            Err(format!(
                "avformat_seek_file({ms} ms): {}",
                self.lib.error_text(rc)
            ))
        } else {
            Ok(())
        }
    }

    pub fn open_decoder(&self, index: usize) -> MediaResult<Decoder> {
        Decoder::open(self.lib, self.streams[index].codec_id, self.codecpar(index))
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        let lib = self.lib;
        // SAFETY: tear down in reverse order of construction; the custom AVIO is not freed by
        // avformat_close_input, and its buffer may have been replaced by FFmpeg.
        unsafe {
            if !self.fmt.is_null() {
                (lib.avformat_close_input)(&mut self.fmt);
            }
            if !self.avio.is_null() {
                (lib.av_freep)(self.avio.cast::<u8>().add(off::AVIO_BUFFER).cast());
                (lib.avio_context_free)(&mut self.avio);
            }
        }
        // `self._io` drops after this body, closing the title file.
    }
}

// ---------------------------------------------------------------------------------------
// Packets and frames

/// An owned AVPacket.
pub struct Packet(*mut c_void, &'static Lib);

// SAFETY: an AVPacket owns its data and has no thread affinity.
unsafe impl Send for Packet {}

impl Packet {
    fn alloc(lib: &'static Lib) -> MediaResult<Packet> {
        // SAFETY: FFmpeg allocator.
        let p = unsafe { (lib.av_packet_alloc)() };
        if p.is_null() {
            Err("av_packet_alloc failed".into())
        } else {
            Ok(Packet(p, lib))
        }
    }

    pub fn stream_index(&self) -> usize {
        // SAFETY: AVPacket.stream_index.
        unsafe { field::<c_int>(self.0, off::PKT_STREAM_INDEX) }.max(0) as usize
    }

    pub fn size(&self) -> usize {
        // SAFETY: AVPacket.size.
        unsafe { field::<c_int>(self.0, off::PKT_SIZE) }.max(0) as usize
    }
}

impl Drop for Packet {
    fn drop(&mut self) {
        // SAFETY: frees the packet allocated in `alloc`.
        unsafe { (self.1.av_packet_free)(&mut self.0) };
    }
}

/// An owned AVFrame.
pub struct Frame(*mut c_void, &'static Lib);

impl Frame {
    fn alloc(lib: &'static Lib) -> MediaResult<Frame> {
        // SAFETY: FFmpeg allocator.
        let p = unsafe { (lib.av_frame_alloc)() };
        if p.is_null() {
            Err("av_frame_alloc failed".into())
        } else {
            Ok(Frame(p, lib))
        }
    }

    fn get<T: Copy>(&self, offset: usize) -> T {
        // SAFETY: reads a public AVFrame field.
        unsafe { field(self.0, offset) }
    }

    pub fn width(&self) -> u32 {
        self.get::<c_int>(off::FRAME_WIDTH).max(0) as u32
    }
    pub fn height(&self) -> u32 {
        self.get::<c_int>(off::FRAME_HEIGHT).max(0) as u32
    }
    pub fn format(&self) -> c_int {
        self.get(off::FRAME_FORMAT)
    }
    pub fn nb_samples(&self) -> u32 {
        self.get::<c_int>(off::FRAME_NB_SAMPLES).max(0) as u32
    }
    pub fn sample_rate(&self) -> u32 {
        self.get::<c_int>(off::FRAME_SAMPLE_RATE).max(0) as u32
    }
    pub fn channels(&self) -> u32 {
        self.get::<c_int>(off::FRAME_CH_LAYOUT + off::CH_LAYOUT_NB_CHANNELS)
            .max(0) as u32
    }
    pub fn sample_aspect(&self) -> Rational {
        self.get(off::FRAME_SAMPLE_ASPECT)
    }
    /// Best-effort timestamp, falling back to pts, in stream time base.
    pub fn timestamp(&self) -> i64 {
        let best: i64 = self.get(off::FRAME_BEST_EFFORT_TS);
        if best != ffi::AV_NOPTS_VALUE {
            best
        } else {
            self.get(off::FRAME_PTS)
        }
    }
    /// (top, bottom, left, right)
    pub fn crop(&self) -> (usize, usize, usize, usize) {
        (
            self.get(off::FRAME_CROP_TOP),
            self.get(off::FRAME_CROP_BOTTOM),
            self.get(off::FRAME_CROP_LEFT),
            self.get(off::FRAME_CROP_RIGHT),
        )
    }
    fn data(&self) -> [*const u8; 8] {
        self.get(off::FRAME_DATA)
    }
    fn linesize(&self) -> [c_int; 8] {
        self.get(off::FRAME_LINESIZE)
    }
    fn extended_data(&self) -> *const *const u8 {
        self.get(off::FRAME_EXTENDED_DATA)
    }
    fn ch_layout(&self) -> *const c_void {
        // SAFETY: address of the embedded AVChannelLayout.
        unsafe { self.0.cast::<u8>().add(off::FRAME_CH_LAYOUT).cast() }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        // SAFETY: frees the frame allocated in `alloc`.
        unsafe { (self.1.av_frame_free)(&mut self.0) };
    }
}

// ---------------------------------------------------------------------------------------
// Decoder

pub enum Received {
    Frame(Frame),
    /// The decoder needs more input.
    NeedInput,
    /// The decoder is fully drained.
    Drained,
}

/// An open AVCodecContext.
pub struct Decoder {
    lib: &'static Lib,
    ctx: *mut c_void,
}

// SAFETY: a codec context is used by one decoder worker at a time.
unsafe impl Send for Decoder {}

impl Decoder {
    fn open(lib: &'static Lib, codec_id: i32, par: *const c_void) -> MediaResult<Decoder> {
        // SAFETY: decoder registry lookup.
        let codec = unsafe { (lib.avcodec_find_decoder)(codec_id) };
        if codec.is_null() {
            return Err(format!("no FFmpeg decoder for codec id {codec_id}"));
        }
        // SAFETY: FFmpeg allocator.
        let ctx = unsafe { (lib.avcodec_alloc_context3)(codec) };
        if ctx.is_null() {
            return Err("avcodec_alloc_context3 failed".into());
        }
        let dec = Decoder { lib, ctx };
        // SAFETY: `par` is the stream's codecpar; `ctx` is fresh.
        let rc = unsafe { (lib.avcodec_parameters_to_context)(ctx, par) };
        if rc < 0 {
            return Err(format!(
                "avcodec_parameters_to_context: {}",
                lib.error_text(rc)
            ));
        }
        let mut opts: *mut c_void = core::ptr::null_mut();
        // SAFETY: dictionary helpers with NUL-terminated strings; `opts` freed below.
        unsafe {
            (lib.av_dict_set)(&mut opts, c"threads".as_ptr(), c"auto".as_ptr(), 0);
            let rc = (lib.avcodec_open2)(ctx, codec, &mut opts);
            (lib.av_dict_free)(&mut opts);
            if rc < 0 {
                return Err(format!(
                    "avcodec_open2(codec {codec_id}): {}",
                    lib.error_text(rc)
                ));
            }
        }
        Ok(dec)
    }

    /// Send a packet (`None` drains). `Ok(false)` when the decoder wants output read first.
    pub fn send(&mut self, packet: Option<&Packet>) -> MediaResult<bool> {
        let p = packet.map_or(core::ptr::null_mut(), |p| p.0);
        // SAFETY: open codec context; packet is null or valid.
        let rc = unsafe { (self.lib.avcodec_send_packet)(self.ctx, p) };
        match rc {
            0.. | ffi::AVERROR_EOF => Ok(true),
            ffi::AVERROR_EAGAIN => Ok(false),
            _ => Err(format!("avcodec_send_packet: {}", self.lib.error_text(rc))),
        }
    }

    pub fn receive(&mut self) -> MediaResult<Received> {
        let frame = Frame::alloc(self.lib)?;
        // SAFETY: open codec context, fresh frame.
        let rc = unsafe { (self.lib.avcodec_receive_frame)(self.ctx, frame.0) };
        match rc {
            0.. => Ok(Received::Frame(frame)),
            ffi::AVERROR_EAGAIN => Ok(Received::NeedInput),
            ffi::AVERROR_EOF => Ok(Received::Drained),
            _ => Err(format!(
                "avcodec_receive_frame: {}",
                self.lib.error_text(rc)
            )),
        }
    }

    pub fn flush(&mut self) {
        // SAFETY: open codec context.
        unsafe { (self.lib.avcodec_flush_buffers)(self.ctx) };
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: frees the context allocated in `open`.
        unsafe { (self.lib.avcodec_free_context)(&mut self.ctx) };
    }
}

// ---------------------------------------------------------------------------------------
// Video output: NV12 planes at a 256-byte pitch

/// Geometry of a title video buffer: luma plane `pitch * height`, then interleaved chroma
/// `pitch * ceil(height / 2)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoLayout {
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
}

pub fn align_up(v: u32, a: u32) -> u32 {
    if a == 0 { v } else { v.div_ceil(a) * a }
}

impl VideoLayout {
    /// Software2 decoders report the coded size; the default decoder pads to 16.
    pub fn for_stream(s: &StreamDesc, software2: bool) -> VideoLayout {
        let (width, height) = if software2 {
            (s.width, s.height)
        } else {
            (align_up(s.width, 16), align_up(s.height, 16))
        };
        VideoLayout {
            width,
            height,
            pitch: align_up(width.max(1), 256),
        }
    }

    pub fn chroma_rows(&self) -> u32 {
        self.height.div_ceil(2)
    }

    pub fn buffer_size(&self) -> u64 {
        u64::from(self.pitch) * u64::from(self.height + self.chroma_rows())
    }
}

/// Converts decoded pictures to NV12 inside title buffers.
pub struct VideoConverter {
    lib: &'static Lib,
    sws: *mut c_void,
    key: (u32, u32, c_int),
}

// SAFETY: owned by one decoder worker.
unsafe impl Send for VideoConverter {}

impl VideoConverter {
    pub fn new(lib: &'static Lib) -> Self {
        Self {
            lib,
            sws: core::ptr::null_mut(),
            key: (0, 0, -1),
        }
    }

    /// Write `frame` into `dst` laid out as `layout`. Padding is filled with black so a
    /// sampler that reads past the crop sees black, not green.
    pub fn write(
        &mut self,
        frame: &Frame,
        layout: VideoLayout,
        full_range: bool,
        dst: &mut [u8],
    ) -> MediaResult<()> {
        let (w, h) = (frame.width(), frame.height());
        if w == 0
            || h == 0
            || w > layout.pitch
            || h > layout.height
            || (dst.len() as u64) < layout.buffer_size()
        {
            return Err(format!(
                "frame {w}x{h} does not fit buffer {layout:?} ({} bytes)",
                dst.len()
            ));
        }
        let pitch = layout.pitch as usize;
        let luma_len = pitch * layout.height as usize;
        let (luma, chroma) = dst.split_at_mut(luma_len);
        let chroma = &mut chroma[..pitch * layout.chroma_rows() as usize];
        luma.fill(if full_range { 0 } else { 16 });
        chroma.fill(128);
        if frame.format() == ffi::AV_PIX_FMT_NV12 {
            let (data, lines) = (frame.data(), frame.linesize());
            let chroma_w = (w as usize).div_ceil(2) * 2;
            if data[0].is_null()
                || data[1].is_null()
                || (lines[0] as i64) < i64::from(w)
                || (lines[1] as i64) < chroma_w as i64
            {
                return Err("NV12 frame without planes".into());
            }
            for y in 0..h as usize {
                // SAFETY: plane 0 has `h` rows of `linesize[0]` >= w bytes.
                let src = unsafe {
                    core::slice::from_raw_parts(
                        data[0].offset(y as isize * lines[0] as isize),
                        w as usize,
                    )
                };
                luma[y * pitch..y * pitch + w as usize].copy_from_slice(src);
            }
            for y in 0..(h as usize).div_ceil(2) {
                // SAFETY: plane 1 has ceil(h/2) rows of `linesize[1]` >= chroma_w bytes.
                let src = unsafe {
                    core::slice::from_raw_parts(
                        data[1].offset(y as isize * lines[1] as isize),
                        chroma_w,
                    )
                };
                chroma[y * pitch..y * pitch + chroma_w].copy_from_slice(src);
            }
            return Ok(());
        }
        let key = (w, h, frame.format());
        if self.sws.is_null() || self.key != key {
            self.free();
            // SAFETY: plain context constructor.
            self.sws = unsafe {
                (self.lib.sws_getContext)(
                    w as c_int,
                    h as c_int,
                    frame.format(),
                    w as c_int,
                    h as c_int,
                    ffi::AV_PIX_FMT_NV12,
                    ffi::SWS_FAST_BILINEAR,
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    core::ptr::null(),
                )
            };
            if self.sws.is_null() {
                return Err(format!("sws_getContext(format {}) failed", frame.format()));
            }
            self.key = key;
        }
        let src = frame.data();
        let src_lines = frame.linesize();
        let dst_planes: [*mut u8; 4] = [
            luma.as_mut_ptr(),
            chroma.as_mut_ptr(),
            core::ptr::null_mut(),
            core::ptr::null_mut(),
        ];
        let dst_lines: [c_int; 4] = [pitch as c_int, pitch as c_int, 0, 0];
        // SAFETY: source planes from the decoder; destination planes are inside `dst` with
        // `h` luma rows and ceil(h/2) chroma rows at `pitch` >= w.
        let rows = unsafe {
            (self.lib.sws_scale)(
                self.sws,
                src.as_ptr(),
                src_lines.as_ptr(),
                0,
                h as c_int,
                dst_planes.as_ptr(),
                dst_lines.as_ptr(),
            )
        };
        if rows != h as c_int {
            Err(format!("sws_scale wrote {rows} of {h} rows"))
        } else {
            Ok(())
        }
    }

    fn free(&mut self) {
        if !self.sws.is_null() {
            // SAFETY: frees the context created in `write`.
            unsafe { (self.lib.sws_freeContext)(self.sws) };
            self.sws = core::ptr::null_mut();
        }
    }
}

impl Drop for VideoConverter {
    fn drop(&mut self) {
        self.free();
    }
}

// ---------------------------------------------------------------------------------------
// Audio output: interleaved s16 at the source rate and layout

/// Decoded audio as the title receives it.
pub struct Pcm {
    pub samples: Vec<i16>,
    pub channels: u32,
    pub sample_rate: u32,
}

/// Local storage for one `AVChannelLayout` (`order`, `nb_channels`, the mask/map union,
/// `opaque`: 24 bytes, 8-byte aligned). FFmpeg reads and writes it as the struct, so a bare
/// byte array (alignment 1) is not enough.
#[repr(C, align(8))]
pub(crate) struct ChLayoutStorage(pub(crate) [u8; ffi::CH_LAYOUT_SIZE]);

impl ChLayoutStorage {
    pub(crate) fn zeroed() -> Self {
        Self([0; ffi::CH_LAYOUT_SIZE])
    }

    pub(crate) fn as_mut_ptr(&mut self) -> *mut c_void {
        (self as *mut Self).cast()
    }
}

/// Converts decoded audio to interleaved s16 with the source layout and rate.
pub struct AudioConverter {
    lib: &'static Lib,
    swr: *mut c_void,
    key: (c_int, u32, u32),
}

// SAFETY: owned by one decoder worker.
unsafe impl Send for AudioConverter {}

impl AudioConverter {
    pub fn new(lib: &'static Lib) -> Self {
        Self {
            lib,
            swr: core::ptr::null_mut(),
            key: (-1, 0, 0),
        }
    }

    pub fn convert(&mut self, frame: &Frame) -> MediaResult<Pcm> {
        let channels = frame.channels();
        let rate = frame.sample_rate();
        let n = frame.nb_samples();
        if channels == 0 {
            return Err("audio frame without channel layout".into());
        }
        if frame.format() == ffi::AV_SAMPLE_FMT_S16 {
            let data = frame.data()[0];
            if data.is_null() {
                return Err("s16 frame without data".into());
            }
            // SAFETY: packed s16 frame with `n * channels` samples (2 bytes each) in plane 0.
            let src = unsafe { core::slice::from_raw_parts(data, (n * channels) as usize * 2) };
            let samples = src
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_ne_bytes(*b))
                .collect();
            return Ok(Pcm {
                samples,
                channels,
                sample_rate: rate,
            });
        }
        let key = (frame.format(), channels, rate);
        if self.swr.is_null() || self.key != key {
            self.free();
            let layout = frame.ch_layout();
            let mut out_layout = ChLayoutStorage::zeroed();
            // SAFETY: copies the frame layout into local AVChannelLayout storage; the
            // resampler copies both layouts, then the local copy is released.
            unsafe {
                let out_ptr = out_layout.as_mut_ptr();
                if (self.lib.av_channel_layout_copy)(out_ptr, layout) < 0 {
                    return Err("av_channel_layout_copy failed".into());
                }
                let rc = (self.lib.swr_alloc_set_opts2)(
                    &mut self.swr,
                    out_ptr,
                    ffi::AV_SAMPLE_FMT_S16,
                    rate as c_int,
                    layout,
                    frame.format(),
                    rate as c_int,
                    0,
                    core::ptr::null_mut(),
                );
                (self.lib.av_channel_layout_uninit)(out_ptr);
                if rc < 0 || self.swr.is_null() {
                    self.free();
                    return Err(format!("swr_alloc_set_opts2: {}", self.lib.error_text(rc)));
                }
                let rc = (self.lib.swr_init)(self.swr);
                if rc < 0 {
                    self.free();
                    return Err(format!("swr_init: {}", self.lib.error_text(rc)));
                }
            }
            self.key = key;
        }
        // SAFETY: initialised resampler.
        let capacity = unsafe { (self.lib.swr_get_out_samples)(self.swr, n as c_int) }
            .max(n as c_int)
            .max(0) as usize;
        let mut samples = vec![0i16; capacity * channels as usize];
        let out: [*mut u8; 1] = [samples.as_mut_ptr().cast()];
        // SAFETY: `out` holds `capacity` interleaved s16 frames; input planes come from the
        // decoder's extended_data with `n` samples.
        let got = unsafe {
            (self.lib.swr_convert)(
                self.swr,
                out.as_ptr(),
                capacity as c_int,
                frame.extended_data(),
                n as c_int,
            )
        };
        if got < 0 {
            return Err(format!("swr_convert: {}", self.lib.error_text(got)));
        }
        samples.truncate(got as usize * channels as usize);
        Ok(Pcm {
            samples,
            channels,
            sample_rate: rate,
        })
    }

    fn free(&mut self) {
        if !self.swr.is_null() {
            // SAFETY: frees the context created in `convert`.
            unsafe { (self.lib.swr_free)(&mut self.swr) };
        }
    }
}

impl Drop for AudioConverter {
    fn drop(&mut self) {
        self.free();
    }
}
