//! One media source: stream selection, start/stop/pause/resume/jump, presentation clock and
//! frame hand-off to the title.
//!
//! Lifecycle operations (enable, start, stop, pause, resume, jump) run inside a
//! [`Transition`]: the `lifecycle` lock is held only to claim the transition and take the
//! worker handles, never across title callbacks (allocator, deallocator, file reads) or
//! worker joins. While one transition is in flight, a conflicting lifecycle call from
//! another title thread or reentered from a title callback is refused with
//! OPERATION_FAILED instead of deadlocking or interleaving. Title callbacks run without
//! `ctl` held; events are emitted by the caller in `super` after every lock is released.
//! Workers take neither lock.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::abi::{
    self, AudioDetails, FileReplacement, FrameInfo, FrameInfoEx, StreamDetails, StreamInfo,
    VideoDetails,
};
use super::ffi::{self, Lib};
use super::host::{WorkerJoin, worker_host};
use super::media::{AudioConverter, Input, StreamDesc, VideoConverter, VideoLayout};
use super::pipeline::{self, AudioSink, DemuxJob, Kind, Pipeline, ReadyFrame, VideoSink};
use super::title::{Allocator, GuestBuffer};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Container type from the title path (query and fragment ignored), as libSceAvPlayer does
/// for `sceAvPlayerAddSource`.
pub fn source_type_from_path(path: &str) -> u32 {
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let Some(dot) = path.rfind('.') else {
        return abi::SOURCE_UNKNOWN;
    };
    let ext = path[dot..]
        .split('/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        ".mp4" | ".m4v" | ".m4a" | ".mov" | ".m3d" => abi::SOURCE_FILE_MP4,
        ".webm" => abi::SOURCE_FILE_WEBM,
        ".m3u8" => abi::SOURCE_HLS,
        _ => abi::SOURCE_UNKNOWN,
    }
}

/// WebM sources only carry VP8/VP9/AV1 video and Opus/Vorbis audio.
pub fn codec_allowed(source_type: u32, media_type: i32, codec_id: i32) -> bool {
    if source_type != abi::SOURCE_FILE_WEBM {
        return true;
    }
    match media_type {
        ffi::AVMEDIA_TYPE_VIDEO => matches!(
            codec_id,
            ffi::AV_CODEC_ID_VP8 | ffi::AV_CODEC_ID_VP9 | ffi::AV_CODEC_ID_AV1
        ),
        ffi::AVMEDIA_TYPE_AUDIO => {
            matches!(codec_id, ffi::AV_CODEC_ID_OPUS | ffi::AV_CODEC_ID_VORBIS)
        }
        _ => true,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Ready,
    Playing,
    Stopped,
}

/// Presentation clock: `start_ms` plus wall time since `base`, minus time spent paused.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub start_ms: u64,
    pub base: Instant,
    pub pause_at: Instant,
    pub paused_total: Duration,
}

impl Clock {
    pub fn new(start_ms: u64, now: Instant) -> Self {
        Self {
            start_ms,
            base: now,
            pause_at: now,
            paused_total: Duration::ZERO,
        }
    }

    pub fn now_ms(&self, paused: bool, now: Instant) -> u64 {
        let at = if paused { self.pause_at } else { now };
        let elapsed = at
            .saturating_duration_since(self.base)
            .saturating_sub(self.paused_total);
        self.start_ms + elapsed.as_millis() as u64
    }
}

struct Ctl {
    state: State,
    paused: bool,
    seek_frame_pending: bool,
    sync_mode: u32,
    clock: Clock,
    last_loop_offset: u64,
    pending_loop_warnings: u32,
    video_id: Option<usize>,
    audio_id: Option<usize>,
    current_video: Option<ReadyFrame>,
    current_audio: Option<ReadyFrame>,
}

impl Ctl {
    fn now_ms(&self) -> u64 {
        if self.state != State::Playing {
            return 0;
        }
        self.clock.now_ms(self.paused, Instant::now())
    }

    fn record_loop_boundary(&mut self, offset: u64) {
        if offset > self.last_loop_offset {
            self.last_loop_offset = offset;
            self.pending_loop_warnings += 1;
        }
    }
}

/// Worker handles plus the in-flight flag of the lifecycle transition.
#[derive(Default)]
struct Life {
    workers: Vec<Box<dyn WorkerJoin>>,
    busy: bool,
}

/// Serialises lifecycle operations without holding a lock across their work.
#[derive(Default)]
pub(crate) struct Lifecycle(Mutex<Life>);

impl Lifecycle {
    /// Claim the lifecycle, or `None` while another transition is in flight.
    pub(crate) fn begin(&self) -> Option<Transition<'_>> {
        let mut life = lock(&self.0);
        if life.busy {
            return None;
        }
        life.busy = true;
        let workers = std::mem::take(&mut life.workers);
        Some(Transition {
            owner: self,
            workers,
        })
    }

    #[cfg(test)]
    pub(crate) fn busy(&self) -> bool {
        lock(&self.0).busy
    }

    #[cfg(test)]
    pub(crate) fn worker_count(&self) -> usize {
        lock(&self.0).workers.len()
    }

    /// Exclusive access (drop): no transition can be in flight.
    fn workers_mut(&mut self) -> &mut Vec<Box<dyn WorkerJoin>> {
        &mut self
            .0
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .workers
    }
}

/// An in-flight lifecycle operation. Owns the worker handles until dropped, then hands them
/// back and releases the claim (also on unwind).
pub(crate) struct Transition<'a> {
    owner: &'a Lifecycle,
    pub(crate) workers: Vec<Box<dyn WorkerJoin>>,
}

impl Drop for Transition<'_> {
    fn drop(&mut self) {
        let mut life = lock(&self.owner.0);
        life.workers.append(&mut self.workers);
        life.busy = false;
    }
}

/// Title memory released by a reset. Dropped by the caller after `ctl` is unlocked.
#[derive(Default)]
#[must_use]
pub struct Garbage {
    buffers: Vec<GuestBuffer>,
    frames: Vec<ReadyFrame>,
}

/// Construction parameters from the player.
pub struct SourceConfig {
    pub alloc: Allocator,
    pub file: FileReplacement,
    pub video_buffers: usize,
    pub software2: bool,
    pub demux_buffer_size: u32,
    pub sync_mode: u32,
}

pub struct Source {
    lib: &'static Lib,
    alloc: Allocator,
    software2: bool,
    max_video_buffers: usize,
    source_type: u32,
    streams: Vec<StreamDesc>,
    loop_period_ms: u64,
    input: Arc<Mutex<Input>>,
    pipe: Arc<Pipeline>,
    lifecycle: Lifecycle,
    ctl: Mutex<Ctl>,
}

impl Source {
    /// Open and probe `path`. Runs the title's file callbacks on this thread.
    pub fn open(
        lib: &'static Lib,
        path: &str,
        requested_type: u32,
        cfg: SourceConfig,
    ) -> Result<Source, i32> {
        let source_type = if requested_type == abi::SOURCE_UNKNOWN {
            source_type_from_path(path)
        } else {
            requested_type
        };
        match source_type {
            abi::SOURCE_HLS => return Err(abi::ERROR_NOT_SUPPORTED),
            abi::SOURCE_UNKNOWN | abi::SOURCE_FILE_MP4 | abi::SOURCE_FILE_WEBM => {}
            _ => return Err(abi::ERROR_INVALID_PARAMS),
        }
        let requested = if cfg.demux_buffer_size == 0 {
            abi::DEMUX_BUFFER_DEFAULT
        } else {
            cfg.demux_buffer_size
        };
        let packet_bytes = requested.clamp(abi::DEMUX_BUFFER_MIN, abi::DEMUX_BUFFER_MAX) as usize;
        let interrupt = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let input = Input::open(lib, path, &cfg.file, interrupt.clone()).map_err(|e| {
            eprintln!("[avplayer-native] cannot open {path}: {e}");
            abi::ERROR_OPERATION_FAILED
        })?;
        let streams = input.streams.clone();
        let mut loop_period_ms = input.container_duration_ms;
        if loop_period_ms == 0 {
            loop_period_ms = streams
                .iter()
                .filter(|s| {
                    matches!(
                        s.media_type,
                        ffi::AVMEDIA_TYPE_VIDEO | ffi::AVMEDIA_TYPE_AUDIO
                    )
                })
                .map(|s| s.duration_ms)
                .max()
                .unwrap_or(0);
        }
        eprintln!(
            "[avplayer-native] opened {path}: {} streams, {} ms, type {source_type}",
            streams.len(),
            loop_period_ms
        );
        let now = Instant::now();
        Ok(Source {
            lib,
            alloc: cfg.alloc,
            software2: cfg.software2,
            max_video_buffers: cfg.video_buffers.clamp(2, 16),
            source_type,
            streams,
            loop_period_ms,
            input: Arc::new(Mutex::new(input)),
            pipe: Arc::new(Pipeline::new(packet_bytes, interrupt)),
            lifecycle: Lifecycle::default(),
            ctl: Mutex::new(Ctl {
                state: State::Ready,
                paused: false,
                seek_frame_pending: false,
                sync_mode: cfg.sync_mode,
                clock: Clock::new(0, now),
                last_loop_offset: 0,
                pending_loop_warnings: 0,
                video_id: None,
                audio_id: None,
                current_video: None,
                current_audio: None,
            }),
        })
    }

    pub fn stream_count(&self) -> i32 {
        self.streams.len() as i32
    }

    fn supported(&self, id: usize) -> bool {
        let Some(s) = self.streams.get(id) else {
            return false;
        };
        if !matches!(
            s.media_type,
            ffi::AVMEDIA_TYPE_VIDEO | ffi::AVMEDIA_TYPE_AUDIO
        ) {
            return true;
        }
        if !codec_allowed(self.source_type, s.media_type, s.codec_id) {
            eprintln!(
                "[avplayer-native] stream {id}: codec {} not allowed in source type {}",
                s.codec_id, self.source_type
            );
            return false;
        }
        if !s.decoder_available {
            eprintln!(
                "[avplayer-native] stream {id}: no FFmpeg decoder for codec {}",
                s.codec_id
            );
            return false;
        }
        true
    }

    pub fn enable(&self, id: u32) -> i32 {
        let Some(_t) = self.lifecycle.begin() else {
            return abi::ERROR_OPERATION_FAILED;
        };
        let mut ctl = lock(&self.ctl);
        if ctl.state == State::Playing || id as usize >= self.streams.len() {
            return abi::ERROR_OPERATION_FAILED;
        }
        let id = id as usize;
        if !self.supported(id) {
            return abi::ERROR_NOT_SUPPORTED;
        }
        match self.streams[id].media_type {
            ffi::AVMEDIA_TYPE_VIDEO => ctl.video_id = Some(id),
            ffi::AVMEDIA_TYPE_AUDIO => ctl.audio_id = Some(id),
            _ => return abi::ERROR_NOT_SUPPORTED,
        }
        abi::OK
    }

    pub fn info(&self, id: u32, out: &mut StreamInfo) -> i32 {
        *out = StreamInfo::zeroed();
        let Some(s) = self.streams.get(id as usize) else {
            return abi::ERROR_OPERATION_FAILED;
        };
        out.duration = s.duration_ms;
        match s.media_type {
            ffi::AVMEDIA_TYPE_VIDEO => {
                let layout = VideoLayout::for_stream(s, self.software2);
                out.stream_type = abi::STREAM_VIDEO;
                let aspect = if s.sample_aspect.num > 0 && s.sample_aspect.den > 0 {
                    s.sample_aspect.as_f64() as f32
                } else {
                    0.0
                };
                out.details = StreamDetails {
                    video: VideoDetails {
                        width: layout.width,
                        height: layout.height,
                        aspect_ratio: aspect,
                        language_code: s.language,
                    },
                };
            }
            ffi::AVMEDIA_TYPE_AUDIO => {
                out.stream_type = abi::STREAM_AUDIO;
                out.details = StreamDetails {
                    audio: AudioDetails {
                        channel_count: s.channels as u16,
                        sample_rate: s.sample_rate,
                        size: 0,
                        language_code: s.language,
                        ..AudioDetails::default()
                    },
                };
            }
            ffi::AVMEDIA_TYPE_SUBTITLE => out.stream_type = abi::STREAM_TIMED_TEXT,
            _ => out.stream_type = abi::STREAM_UNKNOWN,
        }
        abi::OK
    }

    pub fn set_looping(&self, on: bool) {
        self.pipe.looping.store(on, Ordering::Release);
    }

    pub fn start(&self, ms: u64) -> i32 {
        let Some(mut t) = self.lifecycle.begin() else {
            return abi::ERROR_OPERATION_FAILED;
        };
        self.start_impl(&mut t.workers, ms, false, false)
    }

    fn start_impl(
        &self,
        workers: &mut Vec<Box<dyn WorkerJoin>>,
        ms: u64,
        paused_after: bool,
        show_seek_frame: bool,
    ) -> i32 {
        lock(&self.ctl).state = State::Ready;
        self.join_workers(workers);
        self.pipe.interrupt.store(false, Ordering::Release);

        let (video, audio, garbage, retained_video, retained_audio) = {
            let mut ctl = lock(&self.ctl);
            let garbage = self.reset(&mut ctl, true);
            if ctl.video_id.is_none() && ctl.audio_id.is_none() {
                for id in 0..self.streams.len() {
                    if !self.supported(id) {
                        continue;
                    }
                    match self.streams[id].media_type {
                        ffi::AVMEDIA_TYPE_VIDEO if ctl.video_id.is_none() => {
                            ctl.video_id = Some(id)
                        }
                        ffi::AVMEDIA_TYPE_AUDIO if ctl.audio_id.is_none() => {
                            ctl.audio_id = Some(id)
                        }
                        _ => {}
                    }
                }
            }
            (
                ctl.video_id,
                ctl.audio_id,
                garbage,
                ctl.current_video.is_some(),
                ctl.current_audio.is_some(),
            )
        };
        drop(garbage);
        if video.is_none() && audio.is_none() {
            lock(&self.ctl).state = State::Stopped;
            return abi::ERROR_OPERATION_FAILED;
        }

        let fail = |code: i32| {
            let g = {
                let mut ctl = lock(&self.ctl);
                ctl.state = State::Stopped;
                self.reset(&mut ctl, true)
            };
            drop(g);
            code
        };

        // Decoders and seek on this thread: no worker holds the input now.
        let (video_dec, audio_dec) = {
            let mut input = lock(&self.input);
            let open = |id: Option<usize>| id.map(|i| input.open_decoder(i)).transpose();
            let decoders = open(video).and_then(|v| open(audio).map(|a| (v, a)));
            let (v, a) = match decoders {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("[avplayer-native] decoder open failed: {e}");
                    drop(input);
                    return fail(abi::ERROR_OPERATION_FAILED);
                }
            };
            if let Err(e) = input.seek_ms(video.or(audio), ms) {
                // A failed seek leaves the read position where it was; playback still runs.
                eprintln!("[avplayer-native] {e}");
            }
            (v, a)
        };

        // Title buffers, allocated on this (title) thread.
        let video_layout = video.map(|i| VideoLayout::for_stream(&self.streams[i], self.software2));
        if let Some(layout) = video_layout {
            let Ok(size) = u32::try_from(layout.buffer_size()) else {
                return fail(abi::ERROR_NO_MEMORY);
            };
            for _ in usize::from(retained_video)..self.max_video_buffers {
                match self.alloc.allocate(0x100, size, true) {
                    Some(b) => self.pipe.video_buffers.push(b),
                    None => return fail(abi::ERROR_NO_MEMORY),
                }
            }
        }
        if let Some(i) = audio {
            let size = pipeline::audio_buffer_bytes(&self.streams[i]);
            for _ in usize::from(retained_audio)..abi::AUDIO_BUFFERS {
                match self.alloc.allocate(0x100, size, false) {
                    Some(b) => self.pipe.audio_buffers.push(b),
                    None => return fail(abi::ERROR_NO_MEMORY),
                }
            }
        }

        {
            let mut ctl = lock(&self.ctl);
            let now = Instant::now();
            ctl.clock = Clock::new(ms, now);
            ctl.paused = paused_after;
            ctl.seek_frame_pending = paused_after && show_seek_frame && video.is_some();
        }

        let p = &self.pipe;
        p.stop.store(false, Ordering::Release);
        p.failed.store(false, Ordering::Release);
        p.demux_eof.store(false, Ordering::Release);
        p.video_done.store(video.is_none(), Ordering::Release);
        p.audio_done.store(audio.is_none(), Ordering::Release);

        let host = worker_host();
        let mut spawn = |name: &'static str, body: Box<dyn FnOnce() + Send>| -> bool {
            match host.spawn(name, body) {
                Ok(h) => {
                    workers.push(h);
                    true
                }
                Err(e) => {
                    eprintln!("[avplayer-native] {e}");
                    false
                }
            }
        };
        let mut ok = true;
        if let (Some(i), Some(dec), Some(layout)) = (video, video_dec, video_layout) {
            let pipe = self.pipe.clone();
            let sink = VideoSink {
                lib: self.lib,
                layout,
                stream: self.streams[i].clone(),
                conv: VideoConverter::new(self.lib),
            };
            ok &= spawn(
                "AvPlayerVideoDecoder",
                Box::new(move || pipeline::run_decoder(&pipe, Kind::Video, dec, Box::new(sink))),
            );
        }
        if let (true, Some(i), Some(dec)) = (ok, audio, audio_dec) {
            let pipe = self.pipe.clone();
            let sink = AudioSink {
                lib: self.lib,
                stream: self.streams[i].clone(),
                conv: AudioConverter::new(self.lib),
            };
            ok &= spawn(
                "AvPlayerAudioDecoder",
                Box::new(move || pipeline::run_decoder(&pipe, Kind::Audio, dec, Box::new(sink))),
            );
        }
        if ok {
            let pipe = self.pipe.clone();
            let job = DemuxJob {
                input: self.input.clone(),
                video,
                audio,
                loop_period_ms: self.loop_period_ms,
            };
            ok &= spawn(
                "AvPlayerDemuxer",
                Box::new(move || pipeline::run_demux(&pipe, job)),
            );
        }
        if !ok {
            self.join_workers(workers);
            return fail(abi::ERROR_OPERATION_FAILED);
        }
        lock(&self.ctl).state = State::Playing;
        if video.is_some() {
            eprintln!("[avplayer-native] video started at {ms} ms");
        }
        abi::OK
    }

    fn join_workers(&self, workers: &mut Vec<Box<dyn WorkerJoin>>) {
        self.pipe.halt();
        for w in workers.drain(..) {
            w.join();
        }
    }

    /// Return queued title memory to the caller and clear transient state. With `retain`,
    /// the frames the title currently holds stay valid.
    fn reset(&self, ctl: &mut Ctl, retain: bool) -> Garbage {
        let p = &self.pipe;
        p.video_packets.clear();
        p.audio_packets.clear();
        let mut g = Garbage::default();
        g.frames.extend(p.video_frames.drain());
        g.frames.extend(p.audio_frames.drain());
        g.buffers.extend(p.video_buffers.drain());
        g.buffers.extend(p.audio_buffers.drain());
        if !retain {
            g.frames.extend(ctl.current_video.take());
            g.frames.extend(ctl.current_audio.take());
        }
        p.demux_eof.store(true, Ordering::Release);
        p.video_done.store(true, Ordering::Release);
        p.audio_done.store(true, Ordering::Release);
        ctl.seek_frame_pending = false;
        ctl.last_loop_offset = 0;
        ctl.pending_loop_warnings = 0;
        g
    }

    /// Stop playback. Returns whether it was playing (the caller then emits STATE_STOP), or
    /// OPERATION_FAILED while another lifecycle transition is in flight.
    pub fn stop(&self) -> Result<bool, i32> {
        let Some(mut t) = self.lifecycle.begin() else {
            return Err(abi::ERROR_OPERATION_FAILED);
        };
        let was_playing = {
            let mut ctl = lock(&self.ctl);
            let was = ctl.state == State::Playing;
            ctl.state = State::Stopped;
            was
        };
        self.join_workers(&mut t.workers);
        let g = self.reset(&mut lock(&self.ctl), false);
        // Title deallocations run with the transition still claimed but no lock held.
        drop(g);
        drop(t);
        if was_playing {
            eprintln!("[avplayer-native] stopped");
        }
        Ok(was_playing)
    }

    pub fn pause(&self) -> i32 {
        let Some(_t) = self.lifecycle.begin() else {
            return abi::ERROR_OPERATION_FAILED;
        };
        let mut ctl = lock(&self.ctl);
        if ctl.state != State::Playing {
            return abi::ERROR_OPERATION_FAILED;
        }
        ctl.paused = true;
        ctl.clock.pause_at = Instant::now();
        abi::OK
    }

    pub fn resume(&self) -> i32 {
        let Some(_t) = self.lifecycle.begin() else {
            return abi::ERROR_OPERATION_FAILED;
        };
        let mut ctl = lock(&self.ctl);
        if ctl.paused {
            let now = Instant::now();
            let held = now.saturating_duration_since(ctl.clock.pause_at);
            ctl.clock.paused_total += held;
        }
        ctl.paused = false;
        ctl.seek_frame_pending = false;
        abi::OK
    }

    pub fn jump(&self, ms: u64) -> i32 {
        let Some(mut t) = self.lifecycle.begin() else {
            return abi::ERROR_OPERATION_FAILED;
        };
        let was_paused = {
            let ctl = lock(&self.ctl);
            if ctl.state != State::Playing {
                return abi::ERROR_OPERATION_FAILED;
            }
            ctl.paused
        };
        self.start_impl(&mut t.workers, ms, was_paused, true)
    }

    pub fn active(&self) -> bool {
        let ctl = lock(&self.ctl);
        match ctl.state {
            State::Ready => true,
            State::Playing => !self.pipe.failed.load(Ordering::Acquire) && !self.pipe.drained(),
            State::Stopped => false,
        }
    }

    pub fn is_playing(&self) -> bool {
        lock(&self.ctl).state == State::Playing
    }

    /// Next due video frame. The previous one goes back to the decoder.
    pub fn video(&self, out: &mut FrameInfoEx) -> bool {
        let mut ctl = lock(&self.ctl);
        if ctl.state != State::Playing || ctl.video_id.is_none() {
            return false;
        }
        let seek_frame = ctl.paused && ctl.seek_frame_pending;
        if ctl.paused && !seek_frame {
            return false;
        }
        let free_running = seek_frame || ctl.sync_mode != 0;
        let now = ctl.now_ms();
        let Some(frame) = self.pipe.video_frames.try_pop_if(|f| {
            free_running || now == 0 || f.info.time_stamp + f.timestamp_offset <= now
        }) else {
            return false;
        };
        if let Some(prev) = ctl.current_video.take() {
            self.pipe.video_buffers.push(prev.buffer);
        }
        *out = frame.info;
        ctl.record_loop_boundary(frame.timestamp_offset);
        ctl.current_video = Some(frame);
        if seek_frame {
            ctl.seek_frame_pending = false;
        }
        true
    }

    /// Next audio frame. Audio is the master clock: the presentation clock restarts at each
    /// delivered audio timestamp.
    pub fn audio(&self, out: &mut FrameInfo) -> bool {
        let mut ctl = lock(&self.ctl);
        if ctl.paused || ctl.state != State::Playing || ctl.audio_id.is_none() {
            return false;
        }
        let Some(frame) = self.pipe.audio_frames.try_pop() else {
            return false;
        };
        if let Some(prev) = ctl.current_audio.take() {
            self.pipe.audio_buffers.push(prev.buffer);
        }
        // SAFETY: audio frames carry the audio variant of the details union.
        let a = unsafe { frame.info.details.audio };
        *out = FrameInfo::zeroed();
        out.data = frame.info.data;
        out.time_stamp = frame.info.time_stamp;
        out.details = StreamDetails {
            audio: AudioDetails {
                channel_count: a.channel_count,
                sample_rate: a.sample_rate,
                size: a.size,
                language_code: a.language_code,
                ..AudioDetails::default()
            },
        };
        ctl.clock = Clock::new(
            frame.info.time_stamp + frame.timestamp_offset,
            Instant::now(),
        );
        ctl.record_loop_boundary(frame.timestamp_offset);
        ctl.current_audio = Some(frame);
        true
    }

    pub fn take_warning(&self) -> Option<i32> {
        let mut ctl = lock(&self.ctl);
        (ctl.pending_loop_warnings > 0).then(|| {
            ctl.pending_loop_warnings -= 1;
            abi::WARNING_LOOPING_BACK
        })
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        // Every transition borrows `self`, so none is in flight here.
        let mut workers = std::mem::take(self.lifecycle.workers_mut());
        self.join_workers(&mut workers);
        let g = self.reset(&mut lock(&self.ctl), false);
        drop(g);
        // `input` drops next: FFmpeg teardown, then the title's file close.
    }
}
