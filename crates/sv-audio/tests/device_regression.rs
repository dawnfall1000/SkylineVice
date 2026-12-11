//! Opt-in real-device regression. Never runs as part of ordinary cargo test.
//! `cargo test -p sv-audio --test device_regression -- --ignored --nocapture`
//! This proves API/device-queue behavior, not speaker audibility or title integration.
use std::sync::Arc;
use std::time::{Duration, Instant};
use sv_audio::abi::{ContextParam, OK, PortParam};
use sv_audio::backend::{Backend, SinkKind, SinkSpec};
use sv_audio::diag::Stats;
use sv_audio::haptics::Haptics;
use sv_audio::legacy::{AudioOut, TYPE_MAIN};
use sv_audio::out2::{AudioOut2, RawAttr};
use sv_audio::sdl::{self, SdlBackend};
use sv_audio::settings::Settings;

fn set_pcm(audio: &AudioOut2, port: u64, pcm: &[f32]) {
    let pointer = (pcm.as_ptr() as u64).to_le_bytes();
    // SAFETY: PCM and pointer bytes stay live across this synchronous copy.
    assert_eq!(
        unsafe {
            audio.port_set_attributes(
                port,
                &[RawAttr {
                    id: 0,
                    value: Some(&pointer),
                }],
            )
        },
        OK
    );
}

fn prove_device_consumes(backend: &SdlBackend, spec: SinkSpec) {
    let sink = backend.open_sink(spec).expect("physical device stream");
    assert!(
        sink.has_device(),
        "silent sample-clock fallback is not playback"
    );
    assert!(sink.put(&vec![0.0; spec.rate as usize * spec.channels as usize]));
    let queued = sink.queued_frames();
    assert!(
        queued > spec.rate as usize / 2,
        "known one-second probe must queue"
    );
    std::thread::sleep(Duration::from_millis(250));
    let drained = sink.queued_frames();
    assert!(drained < queued, "device did not consume the known probe");
    println!("device_queue_before={queued} after_250ms={drained}");
    sink.clear();
}

#[test]
#[ignore = "opens the physical Windows playback device; emits quiet test tones for ~30s"]
fn physical_device_formats_mixing_streaming_and_lifecycle() {
    assert!(
        std::env::var_os("SDL_AUDIODRIVER").is_none(),
        "do not substitute a dummy driver for this test"
    );
    sdl::initialize().expect("SDL audio initialization");
    // SAFETY: the initialized subsystem owns this pointer; check it before reading.
    let driver_ptr = unsafe { sdl3::sys::audio::SDL_GetCurrentAudioDriver() };
    assert!(!driver_ptr.is_null());
    let driver = unsafe { std::ffi::CStr::from_ptr(driver_ptr) }.to_string_lossy();
    assert_eq!(
        driver, "wasapi",
        "this fixture certifies the Windows WASAPI path only"
    );
    let devices = sdl::playback_devices();
    assert!(!devices.is_empty(), "requires an actual playback endpoint");
    println!("driver={driver} devices={devices:?}");
    let settings = Arc::new(Settings::default());
    settings.set_master_volume(0.1);
    let backend = Arc::new(SdlBackend::new(settings.clone()));
    // Prove consumption by a real device, not successful sample-clock fallback.
    let probe_spec = SinkSpec {
        kind: SinkKind::Main,
        rate: 48_000,
        channels: 2,
    };
    prove_device_consumes(&backend, probe_spec);
    let stats = Arc::new(Stats::default());
    let haptics = Arc::new(Haptics::new(settings.clone()));
    let legacy = Arc::new(AudioOut::new(
        backend.clone(),
        settings.clone(),
        stats.clone(),
        haptics.clone(),
    ));
    // All eight public legacy formats; representative standard rates, not every u32 rate.
    for rate in [
        8_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 88_200, 96_000, 192_000, 384_000,
    ] {
        for (format, channels, s16) in [
            (0, 1, true),
            (1, 2, true),
            (2, 8, true),
            (3, 1, false),
            (4, 2, false),
            (5, 8, false),
            (6, 8, true),
            (7, 8, false),
        ] {
            let frames = rate / 32;
            let opened = stats.snapshot().sinks_opened;
            let handle = legacy.open(1000, TYPE_MAIN, 0, frames, rate, format);
            assert!(handle > 0);
            assert_eq!(
                stats.snapshot().sinks_opened,
                opened + 1,
                "no real sink for format={format} rate={rate}"
            );
            let pcm: Vec<u8> = (0..frames as usize * channels)
                .flat_map(|i| {
                    let sample =
                        ((i / channels) as f32 * 997.0 * std::f32::consts::TAU / rate as f32).sin()
                            * 0.02;
                    if s16 {
                        ((sample * 32767.0) as i16).to_le_bytes().to_vec()
                    } else {
                        sample.to_le_bytes().to_vec()
                    }
                })
                .collect();
            assert_eq!(legacy.output(handle, Some(&pcm)), frames as i32);
            assert_eq!(legacy.output(handle, None), frames as i32);
            assert_eq!(legacy.close(handle), OK);
        }
        println!("legacy_formats=8 rate={rate} API_PASS");
    }
    let audio = Arc::new(AudioOut2::new(
        backend.clone(),
        settings.clone(),
        stats.clone(),
        haptics,
    ));
    let context = audio
        .context_create(&ContextParam {
            max_ports: 3,
            max_object_ports: 36,
            queue_depth: 2,
            num_grains: 256,
            flags: 1,
            ..ContextParam::default()
        })
        .expect("title context");
    let user = audio.user_create(1000);
    let bed = audio
        .port_create(
            context,
            &PortParam {
                data_format: 0x0800,
                sampling_freq: 48_000,
                user_handle: user,
                ..PortParam::default()
            },
        )
        .expect("8ch bed");
    let mut objects = Vec::new();
    for index in 0u32..36 {
        let port = audio
            .port_create(
                context,
                &PortParam {
                    port_type: 0x100,
                    data_format: 0x0100,
                    sampling_freq: 48_000,
                    user_handle: user,
                    ..PortParam::default()
                },
            )
            .expect("mono object");
        let acn = (64 + index).to_le_bytes();
        // SAFETY: the four attribute bytes remain readable during the synchronous copy.
        assert_eq!(
            unsafe {
                audio.port_set_attributes(
                    port,
                    &[RawAttr {
                        id: 8,
                        value: Some(&acn),
                    }],
                )
            },
            OK
        );
        objects.push(port);
    }
    let mono: Vec<f32> = (0..256).map(|i| (i as f32 * 0.05).sin() * 0.001).collect();
    let bed_pcm: Vec<f32> = mono.iter().flat_map(|&v| [v; 8]).collect();
    // One additional rate-converted stream submitted concurrently on a separate thread.
    let before = stats.snapshot();
    let concurrent = legacy.clone();
    let worker = std::thread::spawn(move || {
        let h = concurrent.open(1000, TYPE_MAIN, 0, 1024, 44_100, 1);
        assert!(h > 0);
        let pcm = vec![0u8; 1024 * 4];
        for _ in 0..400 {
            assert_eq!(concurrent.output(h, Some(&pcm)), 1024);
        }
        assert_eq!(concurrent.close(h), OK);
    });
    let grains = std::env::var("SV_AUDIO_SOAK_GRAINS")
        .map(|v| {
            v.parse::<u32>()
                .expect("SV_AUDIO_SOAK_GRAINS is an integer")
        })
        .unwrap_or(2000);
    assert!((2000..=112_500).contains(&grains));
    let expected_seconds = f64::from(grains) * 256.0 / 48_000.0;
    let deadline = Duration::from_secs_f64(expected_seconds + 10.0);
    let start = Instant::now();
    let mut max_push = Duration::ZERO;
    let mut push_times = Vec::with_capacity(grains as usize);
    for grain in 0..grains {
        assert!(start.elapsed() < deadline, "stream deadline exceeded");
        assert_eq!(stats.snapshot().stalls, 0, "device stopped consuming");
        if grain == 600 {
            backend.set_paused(true);
            assert!(backend.paused());
        }
        if grain == 800 {
            backend.set_paused(false);
            assert!(!backend.paused());
        }
        if grain == 1000 {
            settings.set_master_volume(0.0);
        }
        if grain == 1200 {
            settings.set_master_volume(0.1);
        }
        set_pcm(&audio, bed, &bed_pcm);
        for &port in &objects {
            set_pcm(&audio, port, &mono);
        }
        // Advance can legitimately answer NOT_READY; only admitted grains may be pushed.
        while audio.context_advance(context) != OK {
            assert!(start.elapsed() < deadline, "Advance never became ready");
            std::thread::sleep(Duration::from_millis(1));
        }
        let push = Instant::now();
        assert_eq!(audio.context_push(context, 1), OK);
        let push_time = push.elapsed();
        max_push = max_push.max(push_time);
        push_times.push(push_time.as_secs_f64() * 1000.0);
    }
    let elapsed = start.elapsed().as_secs_f64();
    assert!(
        (expected_seconds - 1.0..expected_seconds + 5.0).contains(&elapsed),
        "{grains} grains took {elapsed}s, expected {expected_seconds}s"
    );
    worker.join().expect("concurrent output worker");
    let after = stats.snapshot();
    let expected_reroutes = std::env::var("SV_AUDIO_EXPECT_REROUTES")
        .map(|v| {
            v.parse::<u64>()
                .expect("SV_AUDIO_EXPECT_REROUTES is an integer")
        })
        .unwrap_or(0);
    if expected_reroutes == 0 {
        assert_eq!(
            after.sinks_opened,
            before.sinks_opened + 2,
            "context and concurrent streams must both open"
        );
    } else {
        assert!(after.sinks_opened >= before.sinks_opened + 2);
        assert!(
            after.reroutes >= expected_reroutes,
            "real default-device route changes not observed"
        );
    }
    assert_eq!(after.underruns, 0);
    assert!(after.peak > 0.0);
    assert_eq!(after.put_failures, 0);
    assert_eq!(after.stalls, 0);
    println!(
        "stream_seconds={elapsed:.6} max_push_ms={:.3} before={before:?} after={after:?}",
        max_push.as_secs_f64() * 1000.0
    );
    push_times.sort_by(f64::total_cmp);
    println!(
        "push_ms_p50={:.3} p95={:.3} p99={:.3} samples={}; NOT_end_to_end_latency",
        push_times[push_times.len() / 2],
        push_times[(push_times.len() - 1) * 95 / 100],
        push_times[(push_times.len() - 1) * 99 / 100],
        push_times.len()
    );
    assert_eq!(audio.port_destroy(bed), OK);
    for port in objects {
        assert_eq!(audio.port_destroy(port), OK);
    }
    assert_eq!(audio.user_destroy(user), OK);
    assert_eq!(audio.context_destroy(context), OK);
    assert_eq!(legacy.shutdown(), 0);
    let generation = backend.device_generation();
    let report = sdl::shutdown();
    assert!(report.released);
    assert_eq!(report.streams_destroyed, 0);
    assert!(!sdl::shutdown().released);
    sdl::initialize().expect("reinitialize");
    assert_ne!(generation, backend.device_generation());
    prove_device_consumes(&backend, probe_spec);
    assert!(sdl::shutdown().released);
    println!(
        "physical_device_API_PASS; audibility, physical hotplug and title parity NOT_CERTIFIED"
    );
}
