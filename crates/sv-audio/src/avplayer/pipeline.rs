//! Demux and decode workers and the bounded queues between them.
//!
//! demuxer --(packet queue, byte-bounded)--> decoder --(ready frames)--> title
//!                                               ^                          |
//!                                               +---- free title buffers --+
//!
//! A decoder blocks for a free title buffer, so the title's consumption rate paces decode and
//! the packet queues pace the demuxer. A loop restart is a `None` packet carrying the new
//! timestamp offset: the decoder drains, flushes and continues with the offset.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use super::abi::{AudioDetailsEx, FrameInfoEx, StreamDetailsEx, VideoDetailsEx};
use super::ffi::Lib;
use super::media::{
    AudioConverter, Decoder, Frame, Input, Packet, Received, StreamDesc, VideoConverter,
    VideoLayout,
};
use super::title::GuestBuffer;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One demuxed packet, or a loop boundary (`packet == None`).
pub struct DemuxItem {
    pub packet: Option<Packet>,
    pub timestamp_offset: u64,
}

struct PacketInner {
    items: VecDeque<DemuxItem>,
    bytes: usize,
}

/// Packet queue bounded by payload bytes. A single packet larger than the bound is still
/// accepted into an empty queue.
pub struct PacketQueue {
    inner: Mutex<PacketInner>,
    cv: Condvar,
    capacity: usize,
}

impl PacketQueue {
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Mutex::new(PacketInner {
                items: VecDeque::new(),
                bytes: 0,
            }),
            cv: Condvar::new(),
            capacity,
        }
    }

    /// Blocks while full. `false` when `stop` is raised.
    pub fn push(&self, item: DemuxItem, stop: &AtomicBool) -> bool {
        let size = item.packet.as_ref().map_or(0, Packet::size);
        let mut g = lock(&self.inner);
        while !stop.load(Ordering::Acquire) && g.bytes + size > self.capacity && !g.items.is_empty()
        {
            g = self.cv.wait(g).unwrap_or_else(PoisonError::into_inner);
        }
        if stop.load(Ordering::Acquire) {
            return false;
        }
        g.bytes += size;
        g.items.push_back(item);
        self.cv.notify_all();
        true
    }

    /// Blocks until an item, `stop`, or `finished` with an empty queue.
    pub fn wait_pop(&self, stop: &AtomicBool, finished: &AtomicBool) -> Option<DemuxItem> {
        let mut g = lock(&self.inner);
        loop {
            if stop.load(Ordering::Acquire) {
                return None;
            }
            if let Some(item) = g.items.pop_front() {
                g.bytes -= item.packet.as_ref().map_or(0, Packet::size);
                self.cv.notify_all();
                return Some(item);
            }
            if finished.load(Ordering::Acquire) {
                return None;
            }
            g = self.cv.wait(g).unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn clear(&self) {
        let mut g = lock(&self.inner);
        g.items.clear();
        g.bytes = 0;
        self.cv.notify_all();
    }

    pub fn len(&self) -> usize {
        lock(&self.inner).items.len()
    }

    pub fn is_empty(&self) -> bool {
        lock(&self.inner).items.is_empty()
    }

    /// Wake waiters after a flag change. Taking the lock orders the flag store before the
    /// waiter's next predicate check, so the wakeup cannot be lost.
    pub fn notify(&self) {
        let _g = lock(&self.inner);
        self.cv.notify_all();
    }
}

/// Unbounded FIFO with blocking pop.
pub struct WorkQueue<T> {
    inner: Mutex<VecDeque<T>>,
    cv: Condvar,
}

impl<T> Default for WorkQueue<T> {
    fn default() -> Self {
        Self {
            inner: Mutex::new(VecDeque::new()),
            cv: Condvar::new(),
        }
    }
}

impl<T> WorkQueue<T> {
    pub fn push(&self, value: T) {
        lock(&self.inner).push_back(value);
        self.cv.notify_all();
    }

    pub fn try_pop(&self) -> Option<T> {
        lock(&self.inner).pop_front()
    }

    pub fn try_pop_if(&self, pred: impl FnOnce(&T) -> bool) -> Option<T> {
        let mut g = lock(&self.inner);
        if g.front().is_some_and(pred) {
            g.pop_front()
        } else {
            None
        }
    }

    pub fn wait_pop(&self, stop: &AtomicBool) -> Option<T> {
        let mut g = lock(&self.inner);
        loop {
            if stop.load(Ordering::Acquire) {
                return None;
            }
            if let Some(v) = g.pop_front() {
                return Some(v);
            }
            g = self.cv.wait(g).unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub fn is_empty(&self) -> bool {
        lock(&self.inner).is_empty()
    }

    pub fn len(&self) -> usize {
        lock(&self.inner).len()
    }

    /// Remove every item. The caller drops them on its own thread.
    pub fn drain(&self) -> Vec<T> {
        lock(&self.inner).drain(..).collect()
    }

    pub fn notify(&self) {
        let _g = lock(&self.inner);
        self.cv.notify_all();
    }
}

/// A decoded frame in a title buffer.
pub struct ReadyFrame {
    pub buffer: GuestBuffer,
    pub info: FrameInfoEx,
    /// Loop offset added to the stream timestamps for presentation timing.
    pub timestamp_offset: u64,
}

// SAFETY: `info.data` points into `buffer`, which this value owns.
unsafe impl Send for ReadyFrame {}

/// State shared by the Source and its workers for one source's lifetime.
pub struct Pipeline {
    pub stop: AtomicBool,
    pub failed: AtomicBool,
    pub demux_eof: AtomicBool,
    pub video_done: AtomicBool,
    pub audio_done: AtomicBool,
    pub looping: AtomicBool,
    /// Interrupts blocking FFmpeg I/O (AVIOInterruptCB).
    pub interrupt: Arc<AtomicBool>,
    pub video_packets: PacketQueue,
    pub audio_packets: PacketQueue,
    pub video_buffers: WorkQueue<GuestBuffer>,
    pub audio_buffers: WorkQueue<GuestBuffer>,
    pub video_frames: WorkQueue<ReadyFrame>,
    pub audio_frames: WorkQueue<ReadyFrame>,
}

impl Pipeline {
    pub fn new(packet_bytes: usize, interrupt: Arc<AtomicBool>) -> Self {
        Self {
            stop: AtomicBool::new(true),
            failed: AtomicBool::new(false),
            demux_eof: AtomicBool::new(true),
            video_done: AtomicBool::new(true),
            audio_done: AtomicBool::new(true),
            looping: AtomicBool::new(false),
            interrupt,
            video_packets: PacketQueue::new(packet_bytes),
            audio_packets: PacketQueue::new(packet_bytes),
            video_buffers: WorkQueue::default(),
            audio_buffers: WorkQueue::default(),
            video_frames: WorkQueue::default(),
            audio_frames: WorkQueue::default(),
        }
    }

    pub fn notify_all(&self) {
        self.video_packets.notify();
        self.audio_packets.notify();
        self.video_buffers.notify();
        self.audio_buffers.notify();
    }

    /// Raise stop and interrupt I/O.
    pub fn halt(&self) {
        self.stop.store(true, Ordering::Release);
        self.interrupt.store(true, Ordering::Release);
        self.notify_all();
    }

    fn fail(&self, what: &str) {
        if !self.stop.load(Ordering::Acquire) {
            eprintln!("[avplayer-native] pipeline failed: {what}");
            self.failed.store(true, Ordering::Release);
        }
        self.halt();
    }

    pub fn drained(&self) -> bool {
        self.demux_eof.load(Ordering::Acquire)
            && self.video_done.load(Ordering::Acquire)
            && self.audio_done.load(Ordering::Acquire)
            && self.video_frames.is_empty()
            && self.audio_frames.is_empty()
    }
}

// ---------------------------------------------------------------------------------------
// Demuxer

pub struct DemuxJob {
    pub input: Arc<Mutex<Input>>,
    pub video: Option<usize>,
    pub audio: Option<usize>,
    /// Added to the timestamps after each loop restart.
    pub loop_period_ms: u64,
}

pub fn run_demux(p: &Pipeline, job: DemuxJob) {
    let mut input = lock(&job.input);
    let mut offset = 0u64;
    while !p.stop.load(Ordering::Acquire) {
        match input.read() {
            Ok(Some(pkt)) => {
                let idx = Some(pkt.stream_index());
                let queue = if idx == job.video {
                    &p.video_packets
                } else if idx == job.audio {
                    &p.audio_packets
                } else {
                    continue;
                };
                if !queue.push(
                    DemuxItem {
                        packet: Some(pkt),
                        timestamp_offset: offset,
                    },
                    &p.stop,
                ) {
                    break;
                }
            }
            Ok(None) if p.looping.load(Ordering::Acquire) => {
                offset += job.loop_period_ms;
                let marker = |q: &PacketQueue| {
                    q.push(
                        DemuxItem {
                            packet: None,
                            timestamp_offset: offset,
                        },
                        &p.stop,
                    )
                };
                if (job.video.is_some() && !marker(&p.video_packets))
                    || (job.audio.is_some() && !marker(&p.audio_packets))
                {
                    break;
                }
                if let Err(e) = input.seek_ms(job.video.or(job.audio), 0) {
                    p.fail(&e);
                    break;
                }
            }
            Ok(None) => break,
            Err(e) => {
                p.fail(&e);
                break;
            }
        }
    }
    p.demux_eof.store(true, Ordering::Release);
    p.video_packets.notify();
    p.audio_packets.notify();
}

// ---------------------------------------------------------------------------------------
// Decoders

pub enum Delivery {
    Continue,
    Stopped,
}

/// Writes decoded frames into title buffers.
pub trait FrameSink: Send {
    fn deliver(&mut self, frame: Frame, offset: u64, p: &Pipeline) -> Result<Delivery, String>;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Video,
    Audio,
}

impl Kind {
    fn queues(self, p: &Pipeline) -> (&PacketQueue, &AtomicBool) {
        match self {
            Kind::Video => (&p.video_packets, &p.video_done),
            Kind::Audio => (&p.audio_packets, &p.audio_done),
        }
    }
}

pub fn run_decoder(p: &Pipeline, kind: Kind, mut dec: Decoder, mut sink: Box<dyn FrameSink>) {
    let (packets, done) = kind.queues(p);
    let mut offset = 0u64;
    let result = (|| -> Result<(), String> {
        while !p.stop.load(Ordering::Acquire) {
            let flow = match packets.wait_pop(&p.stop, &p.demux_eof) {
                None if p.stop.load(Ordering::Acquire) => return Ok(()),
                // End of input: drain what the decoder still holds.
                None => return decode(&mut dec, None, offset, sink.as_mut(), p).map(|_| ()),
                Some(DemuxItem {
                    packet: None,
                    timestamp_offset,
                }) => {
                    let flow = decode(&mut dec, None, offset, sink.as_mut(), p)?;
                    dec.flush();
                    offset = timestamp_offset;
                    flow
                }
                Some(DemuxItem {
                    packet: Some(pkt),
                    timestamp_offset,
                }) => {
                    offset = timestamp_offset;
                    decode(&mut dec, Some(&pkt), offset, sink.as_mut(), p)?
                }
            };
            if let Delivery::Stopped = flow {
                return Ok(());
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        p.fail(&format!("{kind:?} decode: {e}"));
    }
    done.store(true, Ordering::Release);
}

fn decode(
    dec: &mut Decoder,
    pkt: Option<&Packet>,
    offset: u64,
    sink: &mut dyn FrameSink,
    p: &Pipeline,
) -> Result<Delivery, String> {
    if !dec.send(pkt)? {
        if let Delivery::Stopped = receive_all(dec, offset, sink, p)? {
            return Ok(Delivery::Stopped);
        }
        if !dec.send(pkt)? {
            return Err("decoder refused input after its output was drained".into());
        }
    }
    receive_all(dec, offset, sink, p)
}

fn receive_all(
    dec: &mut Decoder,
    offset: u64,
    sink: &mut dyn FrameSink,
    p: &Pipeline,
) -> Result<Delivery, String> {
    loop {
        if p.stop.load(Ordering::Acquire) {
            return Ok(Delivery::Stopped);
        }
        match dec.receive()? {
            Received::Frame(f) => {
                if let Delivery::Stopped = sink.deliver(f, offset, p)? {
                    return Ok(Delivery::Stopped);
                }
            }
            Received::NeedInput | Received::Drained => return Ok(Delivery::Continue),
        }
    }
}

// ---------------------------------------------------------------------------------------
// Sinks

pub struct VideoSink {
    pub lib: &'static Lib,
    pub layout: VideoLayout,
    pub stream: StreamDesc,
    pub conv: VideoConverter,
}

impl FrameSink for VideoSink {
    fn deliver(&mut self, frame: Frame, offset: u64, p: &Pipeline) -> Result<Delivery, String> {
        let Some(mut buf) = p.video_buffers.wait_pop(&p.stop) else {
            return Ok(Delivery::Stopped);
        };
        if let Err(e) = self.conv.write(
            &frame,
            self.layout,
            self.stream.full_range(),
            buf.bytes_mut(),
        ) {
            p.video_buffers.push(buf);
            return Err(e);
        }
        let info = video_info(self.lib, &self.stream, self.layout, &frame, buf.ptr());
        p.video_frames.push(ReadyFrame {
            buffer: buf,
            info,
            timestamp_offset: offset,
        });
        Ok(Delivery::Continue)
    }
}

fn aspect(r: super::ffi::Rational) -> f32 {
    if r.num > 0 && r.den > 0 {
        r.as_f64() as f32
    } else {
        0.0
    }
}

pub fn video_details(
    s: &StreamDesc,
    layout: VideoLayout,
    sample_aspect: super::ffi::Rational,
) -> VideoDetailsEx {
    VideoDetailsEx {
        width: layout.width,
        height: layout.height,
        aspect_ratio: aspect(sample_aspect),
        language_code: s.language,
        pitch: layout.pitch,
        luma_bit_depth: 8,
        chroma_bit_depth: 8,
        video_full_range_flag: u8::from(s.full_range()),
        framerate: s.frame_rate,
        colour_primaries: s.color_primaries,
        transfer_characteristics: s.color_trc,
        ..VideoDetailsEx::default()
    }
}

fn video_info(
    lib: &Lib,
    s: &StreamDesc,
    layout: VideoLayout,
    frame: &Frame,
    data: *mut u8,
) -> FrameInfoEx {
    let (top, bottom, left, right) = frame.crop();
    let mut v = video_details(s, layout, frame.sample_aspect());
    v.crop_left_offset = left as u32;
    v.crop_right_offset = (right as u32).saturating_add(layout.pitch.saturating_sub(frame.width()));
    v.crop_top_offset = top as u32;
    v.crop_bottom_offset =
        (bottom as u32).saturating_add(layout.height.saturating_sub(frame.height()));
    let mut info = FrameInfoEx::zeroed();
    info.data = data;
    info.time_stamp = lib.rescale_to_ms(frame.timestamp(), s.time_base);
    info.details = StreamDetailsEx { video: v };
    info
}

pub struct AudioSink {
    pub lib: &'static Lib,
    pub stream: StreamDesc,
    pub conv: AudioConverter,
}

/// Split `frames` interleaved sample frames into chunks of at most `capacity` frames.
pub fn audio_chunks(frames: usize, capacity: usize) -> impl Iterator<Item = (usize, usize)> {
    let step = capacity.max(1);
    (0..frames)
        .step_by(step)
        .map(move |start| (start, step.min(frames - start)))
}

impl FrameSink for AudioSink {
    fn deliver(&mut self, frame: Frame, offset: u64, p: &Pipeline) -> Result<Delivery, String> {
        let pcm = self.conv.convert(&frame)?;
        let ch = pcm.channels as usize;
        let total = pcm.samples.len() / ch;
        let base_ms = self
            .lib
            .rescale_to_ms(frame.timestamp(), self.stream.time_base);
        let mut start = 0usize;
        while start < total {
            let Some(mut buf) = p.audio_buffers.wait_pop(&p.stop) else {
                return Ok(Delivery::Stopped);
            };
            let capacity = buf.size() as usize / (ch * 2);
            if capacity == 0 {
                let size = buf.size();
                p.audio_buffers.push(buf);
                return Err(format!(
                    "audio buffer of {size} bytes holds no {ch}-channel frame"
                ));
            }
            let (_, n) = audio_chunks(total - start, capacity)
                .next()
                .unwrap_or((0, 0));
            let src = &pcm.samples[start * ch..(start + n) * ch];
            let bytes = buf.bytes_mut();
            for (dst, s) in bytes.as_chunks_mut::<2>().0.iter_mut().zip(src) {
                *dst = s.to_le_bytes();
            }
            let chunk_ms = if pcm.sample_rate > 0 {
                (start as u64 * 1000) / u64::from(pcm.sample_rate)
            } else {
                0
            };
            let mut info = FrameInfoEx::zeroed();
            info.data = buf.ptr();
            info.time_stamp = base_ms + chunk_ms;
            info.details = StreamDetailsEx {
                audio: AudioDetailsEx {
                    channel_count: ch as u16,
                    sample_rate: pcm.sample_rate,
                    size: (n * ch * 2) as u32,
                    language_code: self.stream.language,
                    ..AudioDetailsEx::default()
                },
            };
            p.audio_frames.push(ReadyFrame {
                buffer: buf,
                info,
                timestamp_offset: offset,
            });
            start += n;
        }
        Ok(Delivery::Continue)
    }
}

/// Bytes per title audio buffer: at least 1024 sample frames (the title's direct-output
/// grain at 08D57180) or the codec frame size, at the stream's channel count.
pub fn audio_buffer_bytes(s: &StreamDesc) -> u32 {
    let channels = s.channels.max(1);
    let samples = s.frame_size.max(1024);
    channels * samples * 2
}
