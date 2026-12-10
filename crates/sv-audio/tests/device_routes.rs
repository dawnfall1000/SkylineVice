//! Real-WASAPI AudioOut2 format and user-setting route tests.
//! These never change the Windows default endpoint or certify physical hotplug.
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use sv_audio::abi::{ContextParam, OK, PortParam};
use sv_audio::backend::{Backend, Clock, Sink, SinkSpec};
use sv_audio::diag::Stats;
use sv_audio::haptics::Haptics;
use sv_audio::layout::OutputType;
use sv_audio::out2::{AudioOut2, RawAttr};
use sv_audio::sdl::{self, SdlBackend};
use sv_audio::settings::{OutputSetting, Settings};

struct ObservedBackend {
    inner: SdlBackend,
    last: Mutex<Option<Weak<dyn Sink>>>,
}

impl ObservedBackend {
    fn sink(&self) -> Arc<dyn Sink> {
        self.last
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .upgrade()
            .expect("context owns a live stream")
    }
}

impl Backend for ObservedBackend {
    fn clock(&self) -> &dyn Clock {
        self.inner.clock()
    }
    fn route(&self) -> sv_audio::layout::Route {
        self.inner.route()
    }
    fn device_generation(&self) -> u32 {
        self.inner.device_generation()
    }
    fn rumble(&self, large: u8, small: u8) {
        self.inner.rumble(large, small);
    }
    fn open_sink(&self, spec: SinkSpec) -> Option<Arc<dyn Sink>> {
        let sink = self.inner.open_sink(spec)?;
        *self.last.lock().unwrap() = Some(Arc::downgrade(&sink));
        Some(sink)
    }
}

fn advance(audio: &AudioOut2, context: u64) {
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        let status = audio.context_advance(context);
        if status == OK {
            return;
        }
        assert_eq!(status, sv_audio::abi::out2::NOT_READY);
        assert!(std::time::Instant::now() < deadline, "Advance deadline");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
#[ignore = "opens actual WASAPI streams; synthetic low-volume output, no endpoint changes"]
fn physical_context_formats_and_configured_routes() {
    assert!(std::env::var_os("SDL_AUDIODRIVER").is_none());
    sdl::initialize().expect("SDL audio");
    // SAFETY: SDL audio is initialized; its driver name remains valid in this session.
    let driver_ptr = unsafe { sdl3::sys::audio::SDL_GetCurrentAudioDriver() };
    assert!(!driver_ptr.is_null());
    let driver = unsafe { std::ffi::CStr::from_ptr(driver_ptr) };
    assert_eq!(driver.to_bytes(), b"wasapi");
    let settings = Arc::new(Settings::default());
    settings.set_master_volume(0.01);
    let backend = Arc::new(ObservedBackend {
        inner: SdlBackend::new(settings.clone()),
        last: Mutex::new(None),
    });
    let stats = Arc::new(Stats::default());
    let audio = AudioOut2::new(
        backend.clone(),
        settings.clone(),
        stats.clone(),
        Arc::new(Haptics::new(settings.clone())),
    );
    let user = audio.user_create(1000);
    let mut cases = 0;
    for channels in [1u32, 2, 6, 8] {
        for s16 in [false, true] {
            for standard in [false, true] {
                let context = audio
                    .context_create(&ContextParam {
                        max_ports: 1,
                        queue_depth: 2,
                        num_grains: 256,
                        ..ContextParam::default()
                    })
                    .expect("context");
                let format = (channels << 8) | u32::from(s16) | if standard { 0x80 } else { 0 };
                let port = audio
                    .port_create(
                        context,
                        &PortParam {
                            data_format: format,
                            sampling_freq: 48_000,
                            user_handle: user,
                            ..PortParam::default()
                        },
                    )
                    .expect("PCM port");
                let pcm: Vec<u8> = (0..256 * channels)
                    .flat_map(|i| {
                        let sample = ((i / channels) as f32 * 0.13).sin() * 0.01;
                        if s16 {
                            ((sample * 32767.0) as i16).to_le_bytes().to_vec()
                        } else {
                            sample.to_le_bytes().to_vec()
                        }
                    })
                    .collect();
                let pointer = (pcm.as_ptr() as u64).to_le_bytes();
                let before = stats.snapshot();
                for _ in 0..30 {
                    // SAFETY: both the attribute and PCM stay live for the synchronous copy.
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
                    advance(&audio, context);
                    assert_eq!(audio.context_push(context, 1), OK);
                }
                let sink = backend.sink();
                assert!(
                    sink.has_device(),
                    "format case must not run on the sample clock"
                );
                let queued = sink.queued_frames();
                assert!(queued > 0, "format case queued no PCM");
                std::thread::sleep(Duration::from_millis(150));
                let drained = sink.queued_frames();
                assert!(drained < queued, "format case was not consumed by WASAPI");
                println!("context_queue_frames_before={queued} after_150ms={drained}");
                drop(sink);
                let after = stats.snapshot();
                assert_eq!(after.sinks_opened, before.sinks_opened + 1);
                assert_eq!(after.put_failures, before.put_failures);
                assert_eq!(after.stalls, before.stalls);
                println!(
                    "AudioOut2_PCM format={format:#06x} channels={channels} s16={s16} standard={standard} rate=48000 REAL_SINK_PASS"
                );
                assert_eq!(audio.port_destroy(port), OK);
                assert_eq!(audio.context_destroy(context), OK);
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 16);
    let context = audio
        .context_create(&ContextParam {
            max_ports: 1,
            queue_depth: 2,
            num_grains: 256,
            ..ContextParam::default()
        })
        .unwrap();
    let port = audio
        .port_create(
            context,
            &PortParam {
                data_format: 0x0800,
                sampling_freq: 48_000,
                user_handle: user,
                ..PortParam::default()
            },
        )
        .unwrap();
    settings.set_output(OutputSetting::Fixed(OutputType::Tv));
    // Establish the initial stream before checking deltas. Only supported native
    // output settings are changed; this is not a physical default-device change.
    advance(&audio, context);
    assert_eq!(audio.context_push(context, 1), OK);
    let mut changes = 0;
    for output in [
        OutputType::SoundBar,
        OutputType::AvReceiver,
        OutputType::Headphones,
        OutputType::Tv,
    ] {
        settings.set_output(OutputSetting::Fixed(output));
        let expected = backend.route();
        let state = audio.port_get_state(port);
        assert_eq!(u32::from(state.num_channels), output.channels());
        advance(&audio, context);
        assert_eq!(audio.context_push(context, 1), OK);
        changes += 1;
        assert_eq!(stats.snapshot().reroutes, changes);
        println!(
            "configured_route={output:?} bus_channels={} title_reroute={} expected_generation={} SETTINGS_ONLY_PASS",
            expected.bus_channels, state.reroute_counter, expected.generation
        );
    }
    settings.set_output(OutputSetting::Auto);
    backend.route();
    assert_eq!(audio.port_destroy(port), OK);
    assert_eq!(audio.context_destroy(context), OK);
    assert_eq!(audio.user_destroy(user), OK);
    assert_eq!(stats.snapshot().put_failures, 0);
    assert_eq!(stats.snapshot().stalls, 0);
    let closed = sdl::shutdown();
    assert!(closed.released);
    assert_eq!(closed.streams_destroyed, 0);
    println!(
        "context_format_cases={cases} configured_route_changes={changes}; physical_hotplug=NOT_TESTED"
    );
}
