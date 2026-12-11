//! Device-free tests. The end-to-end test needs the FFmpeg 7.x DLLs (`SV_FFMPEG_DIR`) and a
//! media file (`SV_AVPLAYER_TEST_MEDIA`, for example one made with
//! `ffmpeg -f lavfi -i testsrc2=size=320x180:rate=30 -f lavfi -i sine=frequency=440:sample_rate=48000
//!  -ac 2 -t 2 -c:v libx264 -pix_fmt yuv420p -c:a aac av.mp4`); it is ignored by default and requires both when run with `--ignored`.

use core::ffi::c_void;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::abi::{
    self, EventReplacement, FileReplacement, FrameInfo, FrameInfoEx, InitDataEx, MemAllocator,
    StreamInfo,
};
use super::media::{StreamDesc, VideoLayout, align_up};
use super::pipeline::{DemuxItem, PacketQueue, WorkQueue, audio_buffer_bytes, audio_chunks};
use super::source::{Clock, codec_allowed, source_type_from_path};
use super::*;

#[test]
fn source_type_follows_extension() {
    assert_eq!(
        source_type_from_path("/app0/movies/intro.mp4"),
        abi::SOURCE_FILE_MP4
    );
    assert_eq!(
        source_type_from_path("/app0/movies/INTRO.MOV?x=1"),
        abi::SOURCE_FILE_MP4
    );
    assert_eq!(
        source_type_from_path("/app0/a.webm#t"),
        abi::SOURCE_FILE_WEBM
    );
    assert_eq!(source_type_from_path("http://h/list.m3u8"), abi::SOURCE_HLS);
    assert_eq!(
        source_type_from_path("/app0/movies/noext"),
        abi::SOURCE_UNKNOWN
    );
    assert_eq!(
        source_type_from_path("/app0/dir.mp4/file"),
        abi::SOURCE_FILE_MP4
    );
}

#[test]
fn webm_restricts_codecs() {
    use super::ffi::*;
    assert!(codec_allowed(
        abi::SOURCE_FILE_WEBM,
        AVMEDIA_TYPE_VIDEO,
        AV_CODEC_ID_VP9
    ));
    assert!(!codec_allowed(
        abi::SOURCE_FILE_WEBM,
        AVMEDIA_TYPE_VIDEO,
        27
    ));
    assert!(codec_allowed(
        abi::SOURCE_FILE_WEBM,
        AVMEDIA_TYPE_AUDIO,
        AV_CODEC_ID_OPUS
    ));
    assert!(!codec_allowed(
        abi::SOURCE_FILE_WEBM,
        AVMEDIA_TYPE_AUDIO,
        86018
    ));
    assert!(codec_allowed(abi::SOURCE_FILE_MP4, AVMEDIA_TYPE_VIDEO, 27));
}

fn desc(width: u32, height: u32) -> StreamDesc {
    StreamDesc {
        media_type: super::ffi::AVMEDIA_TYPE_VIDEO,
        codec_id: 27,
        time_base: super::ffi::Rational { num: 1, den: 90000 },
        duration_ms: 1000,
        width,
        height,
        sample_aspect: super::ffi::Rational { num: 1, den: 1 },
        color_range: 1,
        color_primaries: 1,
        color_trc: 1,
        channels: 2,
        sample_rate: 48000,
        frame_size: 1024,
        frame_rate: 30.0,
        language: *b"und\0",
        decoder_available: true,
    }
}

#[test]
fn video_layout_pitch_and_size() {
    let s = desc(1920, 1080);
    let sw2 = VideoLayout::for_stream(&s, true);
    assert_eq!((sw2.width, sw2.height, sw2.pitch), (1920, 1080, 2048));
    assert_eq!(sw2.buffer_size(), 2048 * 1080 * 3 / 2);
    let def = VideoLayout::for_stream(&s, false);
    assert_eq!((def.width, def.height), (1920, 1088));
    let odd = VideoLayout::for_stream(&desc(321, 181), true);
    assert_eq!(odd.pitch, 512);
    assert_eq!(odd.buffer_size(), 512 * (181 + 91));
    assert_eq!(align_up(0, 256), 0);
}

#[test]
fn audio_buffers_hold_the_title_grain() {
    let mut s = desc(0, 0);
    s.channels = 2;
    s.frame_size = 1024;
    assert_eq!(audio_buffer_bytes(&s), 2 * 1024 * 2);
    s.frame_size = 2048;
    s.channels = 6;
    assert_eq!(audio_buffer_bytes(&s), 6 * 2048 * 2);
    s.frame_size = 0;
    s.channels = 0;
    assert_eq!(audio_buffer_bytes(&s), 1024 * 2);
}

#[test]
fn audio_chunks_cover_every_sample() {
    let chunks: Vec<_> = audio_chunks(2500, 1024).collect();
    assert_eq!(chunks, vec![(0, 1024), (1024, 1024), (2048, 452)]);
    assert_eq!(audio_chunks(0, 1024).count(), 0);
    assert_eq!(
        audio_chunks(1024, 1024).collect::<Vec<_>>(),
        vec![(0, 1024)]
    );
}

#[test]
fn clock_excludes_paused_time() {
    let t0 = Instant::now();
    let mut c = Clock::new(500, t0);
    assert_eq!(c.now_ms(false, t0 + Duration::from_millis(100)), 600);
    c.pause_at = t0 + Duration::from_millis(200);
    assert_eq!(c.now_ms(true, t0 + Duration::from_millis(900)), 700);
    c.paused_total += Duration::from_millis(700);
    assert_eq!(c.now_ms(false, t0 + Duration::from_millis(1000)), 800);
}

#[test]
fn packet_queue_markers_and_stop() {
    let q = PacketQueue::new(16);
    let stop = AtomicBool::new(false);
    let eof = AtomicBool::new(false);
    assert!(q.push(
        DemuxItem {
            packet: None,
            timestamp_offset: 7
        },
        &stop
    ));
    assert_eq!(q.len(), 1);
    let item = q.wait_pop(&stop, &eof).expect("marker");
    assert!(item.packet.is_none());
    assert_eq!(item.timestamp_offset, 7);
    eof.store(true, Ordering::Release);
    assert!(q.wait_pop(&stop, &eof).is_none());
    stop.store(true, Ordering::Release);
    assert!(!q.push(
        DemuxItem {
            packet: None,
            timestamp_offset: 0
        },
        &stop
    ));
}

#[test]
fn work_queue_wakes_on_stop() {
    let q = std::sync::Arc::new(WorkQueue::<u32>::default());
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let (q2, s2) = (q.clone(), stop.clone());
    let t = std::thread::spawn(move || q2.wait_pop(&s2));
    std::thread::sleep(Duration::from_millis(20));
    stop.store(true, Ordering::Release);
    q.notify();
    assert_eq!(t.join().expect("join"), None);
    q.push(3);
    assert_eq!(q.try_pop_if(|v| *v == 4), None);
    assert_eq!(q.try_pop_if(|v| *v == 3), Some(3));
}

// ---------------------------------------------------------------------------------------
// Title stand-ins: allocator and event callbacks with the guest ABI.

#[derive(Default)]
struct TitleSide {
    live: Mutex<HashMap<usize, (std::alloc::Layout, bool)>>,
    events: Mutex<Vec<(i32, i32)>>,
}

unsafe extern "sysv64" fn t_alloc(obj: *mut c_void, align: u32, size: u32) -> *mut c_void {
    alloc_impl(obj, align, size, false)
}
unsafe extern "sysv64" fn t_alloc_tex(obj: *mut c_void, align: u32, size: u32) -> *mut c_void {
    alloc_impl(obj, align, size, true)
}
fn alloc_impl(obj: *mut c_void, align: u32, size: u32, tex: bool) -> *mut c_void {
    let side = unsafe { &*obj.cast::<TitleSide>() };
    let layout = std::alloc::Layout::from_size_align(size.max(1) as usize, align.max(1) as usize)
        .expect("layout");
    let p = unsafe { std::alloc::alloc(layout) };
    side.live
        .lock()
        .expect("lock")
        .insert(p as usize, (layout, tex));
    p.cast()
}
unsafe extern "sysv64" fn t_free(obj: *mut c_void, p: *mut c_void) {
    free_impl(obj, p, false)
}
unsafe extern "sysv64" fn t_free_tex(obj: *mut c_void, p: *mut c_void) {
    free_impl(obj, p, true)
}
fn free_impl(obj: *mut c_void, p: *mut c_void, tex: bool) {
    let side = unsafe { &*obj.cast::<TitleSide>() };
    let (layout, was_tex) = side
        .live
        .lock()
        .expect("lock")
        .remove(&(p as usize))
        .expect("double free or foreign pointer");
    assert_eq!(was_tex, tex, "freed through the other deallocator");
    unsafe { std::alloc::dealloc(p.cast(), layout) };
}
unsafe extern "sysv64" fn t_event(obj: *mut c_void, id: i32, _source: i32, data: *mut c_void) {
    let side = unsafe { &*obj.cast::<TitleSide>() };
    let code = if data.is_null() {
        0
    } else {
        unsafe { data.cast::<i32>().read() }
    };
    side.events.lock().expect("lock").push((id, code));
}

fn init_block(side: &TitleSide, with_events: bool) -> InitDataEx {
    let obj = (side as *const TitleSide).cast_mut().cast::<c_void>();
    let zero_thread = abi::ThreadInfo {
        priority: 0,
        stack_size: 0,
        affinity: 0,
        reserved: [0; 32],
    };
    InitDataEx {
        this_size: core::mem::size_of::<InitDataEx>(),
        memory: MemAllocator {
            object: obj,
            allocate: Some(t_alloc),
            deallocate: Some(t_free),
            allocate_texture: Some(t_alloc_tex),
            deallocate_texture: Some(t_free_tex),
        },
        file: FileReplacement {
            object: core::ptr::null_mut(),
            open: None,
            close: None,
            read_offset: None,
            size: None,
        },
        event: EventReplacement {
            object: obj,
            callback: with_events.then_some(t_event as abi::EventFn),
        },
        default_language: c"eng".as_ptr(),
        debug_level: 0,
        auto_start: 0,
        reserved: [0; 3],
        audio_decoder: zero_thread,
        video_decoder: zero_thread,
        demuxer: zero_thread,
        event_thread: zero_thread,
        call_queue: zero_thread,
        http_command_processor: zero_thread,
        http_segment_manager: zero_thread,
        http_streamlist: zero_thread,
        file_streaming: zero_thread,
        num_output_video_framebuffers: 3,
        reserved2: [0; 4],
    }
}

#[test]
fn init_requires_all_allocators_and_close_frees_handle() {
    let side = TitleSide::default();
    let mut init = init_block(&side, true);
    let mut h: *mut c_void = core::ptr::null_mut();
    unsafe {
        assert_eq!(skylinevice_native_avplayer_init_ex(&init, &mut h), abi::OK);
        assert!(!h.is_null());
        assert_eq!(skylinevice_native_avplayer_stream_count(h), 0);
        assert_eq!(skylinevice_native_avplayer_is_active(h), 1);
        assert_eq!(
            skylinevice_native_avplayer_start(h),
            abi::ERROR_INVALID_PARAMS
        );
        let mut info = StreamInfo::zeroed();
        assert_eq!(
            skylinevice_native_avplayer_get_stream_info(h, 0, &mut info),
            abi::ERROR_OPERATION_FAILED
        );
        let mut v = FrameInfoEx::zeroed();
        assert_eq!(skylinevice_native_avplayer_get_video_data_ex(h, &mut v), 0);
        assert_eq!(skylinevice_native_avplayer_close(h), abi::OK);
        init.memory.deallocate_texture = None;
        assert_eq!(
            skylinevice_native_avplayer_init_ex(&init, &mut h),
            abi::ERROR_INVALID_PARAMS
        );
        assert!(h.is_null());
        assert_eq!(
            skylinevice_native_avplayer_is_active(core::ptr::null_mut()),
            0
        );
        assert_eq!(
            skylinevice_native_avplayer_close(core::ptr::null_mut()),
            abi::ERROR_INVALID_PARAMS
        );
    }
    assert!(side.events.lock().expect("lock").is_empty());
}

#[test]
#[ignore = "requires FFmpeg 7.x DLLs and SV_AVPLAYER_TEST_MEDIA; run explicitly with --ignored"]
fn ffmpeg_end_to_end() {
    assert!(
        std::env::var_os("SV_FFMPEG_DIR").is_some(),
        "set SV_FFMPEG_DIR"
    );
    let media = std::env::var("SV_AVPLAYER_TEST_MEDIA").expect("set SV_AVPLAYER_TEST_MEDIA");
    let side = TitleSide::default();
    let init = init_block(&side, true);
    let mut h: *mut c_void = core::ptr::null_mut();
    let path = std::ffi::CString::new(media).expect("path");
    unsafe {
        assert_eq!(skylinevice_native_avplayer_init_ex(&init, &mut h), abi::OK);
        let mut post = abi::PostInitData::default();
        post.video_decoder_init.decoder_type = abi::VIDEO_DECODER_SOFTWARE2;
        assert_eq!(skylinevice_native_avplayer_post_init(h, &post), abi::OK);
        assert_eq!(
            skylinevice_native_avplayer_add_source(h, path.as_ptr()),
            abi::OK
        );
        let n = skylinevice_native_avplayer_stream_count(h);
        assert!(n >= 1);
        let mut kinds = Vec::new();
        for i in 0..n as u32 {
            let mut info = StreamInfo::zeroed();
            assert_eq!(
                skylinevice_native_avplayer_get_stream_info(h, i, &mut info),
                abi::OK
            );
            kinds.push(info.stream_type);
            if matches!(info.stream_type, abi::STREAM_VIDEO | abi::STREAM_AUDIO) {
                assert_eq!(skylinevice_native_avplayer_enable_stream(h, i), abi::OK);
            }
        }
        assert_eq!(skylinevice_native_avplayer_start(h), abi::OK);
        let (mut video, mut audio, mut last_v) = (0u32, 0u32, None::<u64>);
        let mut paused_once = false;
        let mut samples_per_channel = 0u64;
        let mut audio_peak = 0i32;
        let deadline = Instant::now() + Duration::from_secs(60);
        while skylinevice_native_avplayer_is_active(h) == 1 && Instant::now() < deadline {
            let mut a = FrameInfo::zeroed();
            if skylinevice_native_avplayer_get_audio_data(h, &mut a) == 1 {
                let d = a.details.audio;
                assert!(!a.data.is_null());
                assert!(d.channel_count > 0 && d.sample_rate > 0);
                assert_eq!(d.size % (u32::from(d.channel_count) * 2), 0);
                samples_per_channel += u64::from(d.size) / (u64::from(d.channel_count) * 2);
                let pcm = std::slice::from_raw_parts(a.data.cast::<i16>(), d.size as usize / 2);
                audio_peak =
                    audio_peak.max(pcm.iter().map(|&v| i32::from(v).abs()).max().unwrap_or(0));
                audio += 1;
            }
            let mut v = FrameInfoEx::zeroed();
            if skylinevice_native_avplayer_get_video_data_ex(h, &mut v) == 1 {
                let d = v.details.video;
                assert!(!v.data.is_null());
                assert_eq!(d.pitch % 256, 0);
                assert!(d.width > 0 && d.height > 0 && d.pitch >= d.width);
                if let Some(prev) = last_v {
                    assert!(v.time_stamp >= prev);
                }
                last_v = Some(v.time_stamp);
                video += 1;
            }
            // Audio-only sources never increment `video`; exercise pause/resume on either
            // stream instead of falsely failing the pause-event assertion after decoding.
            if !paused_once && (video >= 5 || audio >= 5) {
                assert_eq!(skylinevice_native_avplayer_pause(h), abi::OK);
                let mut held_video = FrameInfoEx::zeroed();
                let mut held_audio = FrameInfo::zeroed();
                assert_eq!(
                    skylinevice_native_avplayer_get_video_data_ex(h, &mut held_video),
                    0
                );
                assert_eq!(
                    skylinevice_native_avplayer_get_audio_data(h, &mut held_audio),
                    0
                );
                assert_eq!(skylinevice_native_avplayer_resume(h), abi::OK);
                paused_once = true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            paused_once,
            "media must provide at least five audio or video frames for pause/resume"
        );
        if kinds.contains(&abi::STREAM_VIDEO) {
            assert!(video > 0, "no video frames");
        }
        if kinds.contains(&abi::STREAM_AUDIO) {
            assert!(audio > 0, "no audio frames");
            assert!(audio_peak > 0, "tone fixture decoded only digital silence");
            let minimum = std::env::var("SV_AVPLAYER_TEST_MIN_SAMPLES")
                .map(|v| {
                    v.parse::<u64>()
                        .expect("SV_AVPLAYER_TEST_MIN_SAMPLES is an integer")
                })
                .unwrap_or(1);
            assert!(
                samples_per_channel >= minimum,
                "decoded {samples_per_channel} samples, expected at least {minimum}"
            );
            println!(
                "decoded_audio_frames={audio} samples_per_channel={samples_per_channel} peak_s16={audio_peak}"
            );
        }
        // Still in the playing state (drained playback stays there until Stop).
        assert_eq!(skylinevice_native_avplayer_jump_to_time(h, 0), abi::OK);
        assert_eq!(skylinevice_native_avplayer_stop(h), abi::OK);
        assert_eq!(skylinevice_native_avplayer_close(h), abi::OK);
    }
    assert!(
        side.live.lock().expect("lock").is_empty(),
        "title buffers leaked"
    );
    let events = side.events.lock().expect("lock").clone();
    assert_eq!(events.first(), Some(&(abi::EVENT_STATE_READY, 0)));
    assert!(events.contains(&(abi::EVENT_STATE_PLAY, 0)));
    assert!(events.contains(&(abi::EVENT_STATE_PAUSE, 0)));
    assert!(events.contains(&(abi::EVENT_STATE_STOP, 0)));
}

// ---------------------------------------------------------------------------------------
// Safety regressions: InitEx bounds, opaque handles, lifecycle transitions, lazy buffers,
// channel layout storage.

/// An InitEx block advertising and owning exactly `N` bytes.
#[repr(C, align(8))]
struct ShortInit<const N: usize>([u8; N]);

fn short_init<const N: usize>(full: &InitDataEx, this_size: usize) -> ShortInit<N> {
    let mut b = ShortInit([0u8; N]);
    // SAFETY: the first N bytes (N <= 120) of InitDataEx are initialised fields without
    // padding (this_size, memory, file, event, default_language, debug_level, auto_start,
    // reserved).
    unsafe {
        core::ptr::copy_nonoverlapping(
            (full as *const InitDataEx).cast::<u8>(),
            b.0.as_mut_ptr(),
            N,
        )
    };
    b.0[..8].copy_from_slice(&this_size.to_ne_bytes());
    b
}

#[test]
fn init_ex_rejects_blocks_shorter_than_auto_start() {
    assert_eq!(INIT_EX_MIN_SIZE, 117);
    let side = TitleSide::default();
    let full = init_block(&side, false);
    let short = short_init::<116>(&full, 116);
    let mut h: *mut c_void = 0x10usize as *mut c_void;
    unsafe {
        assert_eq!(
            skylinevice_native_avplayer_init_ex(short.0.as_ptr().cast(), &mut h),
            abi::ERROR_INVALID_PARAMS
        );
    }
    assert!(h.is_null());
    let tiny = short_init::<8>(&full, 8);
    unsafe {
        assert_eq!(
            skylinevice_native_avplayer_init_ex(tiny.0.as_ptr().cast(), &mut h),
            abi::ERROR_INVALID_PARAMS
        );
    }
}

#[test]
fn init_ex_reads_only_the_advertised_prefix() {
    let side = TitleSide::default();
    let mut full = init_block(&side, false);
    full.auto_start = 1;
    let short = short_init::<117>(&full, 117);
    let mut h: *mut c_void = core::ptr::null_mut();
    unsafe {
        assert_eq!(
            skylinevice_native_avplayer_init_ex(short.0.as_ptr().cast(), &mut h),
            abi::OK
        );
    }
    let p = player(h).expect("open handle");
    assert!(p.auto_start);
    // num_output_video_framebuffers (byte 552) lies outside the block: default count.
    assert_eq!(p.video_buffers, 2);
    drop(p);
    unsafe { assert_eq!(skylinevice_native_avplayer_close(h), abi::OK) };

    // The title's full 560-byte block keeps its buffer count.
    let full = init_block(&side, false);
    assert_eq!(full.this_size, 560);
    unsafe { assert_eq!(skylinevice_native_avplayer_init_ex(&full, &mut h), abi::OK) };
    assert_eq!(player(h).expect("open handle").video_buffers, 3);
    unsafe { assert_eq!(skylinevice_native_avplayer_close(h), abi::OK) };
}

#[test]
fn closed_and_guessed_handles_are_refused() {
    let side = TitleSide::default();
    let init = init_block(&side, false);
    let mut h: *mut c_void = core::ptr::null_mut();
    unsafe {
        assert_eq!(skylinevice_native_avplayer_init_ex(&init, &mut h), abi::OK);
        assert_eq!(skylinevice_native_avplayer_close(h), abi::OK);
        // Stale handle: refused, not dereferenced.
        assert_eq!(
            skylinevice_native_avplayer_close(h),
            abi::ERROR_INVALID_PARAMS
        );
        assert_eq!(
            skylinevice_native_avplayer_stream_count(h),
            abi::ERROR_INVALID_PARAMS
        );
        assert_eq!(skylinevice_native_avplayer_is_active(h), 0);
        assert_eq!(
            skylinevice_native_avplayer_jump_to_time(h, 0),
            abi::ERROR_INVALID_PARAMS
        );
        // Guessed values, including a real host pointer, never reach a deref.
        let mut local = 0u64;
        for guess in [
            3usize as *mut c_void,
            0x1234usize as *mut c_void,
            (&raw mut local).cast::<c_void>(),
            usize::MAX as *mut c_void,
        ] {
            assert_eq!(
                skylinevice_native_avplayer_stream_count(guess),
                abi::ERROR_INVALID_PARAMS
            );
            assert_eq!(
                skylinevice_native_avplayer_close(guess),
                abi::ERROR_INVALID_PARAMS
            );
        }
    }
}

#[test]
fn concurrent_close_succeeds_once() {
    let side = TitleSide::default();
    let init = init_block(&side, false);
    let mut h: *mut c_void = core::ptr::null_mut();
    unsafe { assert_eq!(skylinevice_native_avplayer_init_ex(&init, &mut h), abi::OK) };
    let id = h as usize;
    let threads: Vec<_> = (0..8)
        .map(|_| {
            std::thread::spawn(move || unsafe {
                skylinevice_native_avplayer_close(id as *mut c_void)
            })
        })
        .collect();
    let codes: Vec<i32> = threads
        .into_iter()
        .map(|t| t.join().expect("join"))
        .collect();
    assert_eq!(codes.iter().filter(|&&c| c == abi::OK).count(), 1);
    assert!(
        codes
            .iter()
            .all(|&c| c == abi::OK || c == abi::ERROR_INVALID_PARAMS)
    );
}

#[test]
fn call_in_flight_outlives_close() {
    let side = TitleSide::default();
    let init = init_block(&side, false);
    let mut h: *mut c_void = core::ptr::null_mut();
    unsafe { assert_eq!(skylinevice_native_avplayer_init_ex(&init, &mut h), abi::OK) };
    // What a call holds while it runs.
    let held = player(h).expect("open handle");
    unsafe { assert_eq!(skylinevice_native_avplayer_close(h), abi::OK) };
    assert!(held.is_closing());
    assert!(player(h).is_none());
    // Still a live player for the call that holds it; no new source after close.
    assert_eq!(held.stream_count(), 0);
    assert_eq!(
        held.add_source("/app0/x.mp4", abi::SOURCE_UNKNOWN),
        abi::ERROR_OPERATION_FAILED
    );
}

struct NoopJoin(std::sync::Arc<AtomicBool>);
impl WorkerJoin for NoopJoin {
    fn join(self: Box<Self>) {
        self.0.store(true, Ordering::Release);
    }
}

#[test]
fn lifecycle_transition_refuses_reentry_and_returns_workers() {
    use super::source::Lifecycle;
    let life = Lifecycle::default();
    let joined = std::sync::Arc::new(AtomicBool::new(false));
    {
        let mut t = life.begin().expect("first transition");
        assert!(life.busy());
        // Reentry (for example from a title allocator callback) is refused, not deadlocked.
        assert!(life.begin().is_none());
        t.workers.push(Box::new(NoopJoin(joined.clone())));
    }
    assert!(!life.busy());
    assert_eq!(life.worker_count(), 1);
    {
        let t = life.begin().expect("after release");
        assert_eq!(t.workers.len(), 1);
        assert_eq!(life.worker_count(), 0);
        // Another title thread is refused without blocking while the transition runs.
        std::thread::scope(|s| {
            let other = s.spawn(|| life.begin().is_none());
            assert!(other.join().expect("join"));
        });
    }
    assert_eq!(life.worker_count(), 1);
    assert!(!joined.load(Ordering::Acquire));
}

#[test]
fn lifecycle_transition_released_on_unwind() {
    use super::source::Lifecycle;
    let life = Lifecycle::default();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _t = life.begin().expect("transition");
        panic!("title callback failed");
    }));
    assert!(r.is_err());
    assert!(!life.busy());
    assert!(life.begin().is_some());
}

static NULL_ALLOC_FREES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

unsafe extern "sysv64" fn t_alloc_null(_: *mut c_void, _: u32, _: u32) -> *mut c_void {
    core::ptr::null_mut()
}
unsafe extern "sysv64" fn t_free_count(_: *mut c_void, _: *mut c_void) {
    NULL_ALLOC_FREES.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn failed_allocation_never_frees_null() {
    let alloc = super::title::Allocator::new(MemAllocator {
        object: core::ptr::null_mut(),
        allocate: Some(t_alloc_null),
        deallocate: Some(t_free_count),
        allocate_texture: Some(t_alloc_null),
        deallocate_texture: Some(t_free_count),
    })
    .expect("all callbacks present");
    assert!(alloc.allocate(0x100, 4096, false).is_none());
    assert!(alloc.allocate(0x100, 4096, true).is_none());
    assert_eq!(NULL_ALLOC_FREES.load(Ordering::SeqCst), 0);
}

#[test]
fn channel_layout_storage_matches_avchannellayout() {
    use super::media::ChLayoutStorage;
    assert_eq!(
        core::mem::size_of::<ChLayoutStorage>(),
        super::ffi::CH_LAYOUT_SIZE
    );
    assert_eq!(core::mem::align_of::<ChLayoutStorage>(), 8);
    let mut l = ChLayoutStorage::zeroed();
    assert_eq!(l.as_mut_ptr() as usize % 8, 0);
    assert!(l.0.iter().all(|&b| b == 0));
}
