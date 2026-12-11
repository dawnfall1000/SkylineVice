//! Opt-in signal source for tools/kyty/audio-qa-calibrated-output.py.
//! Successful submission is not output proof: the external recorder must verify PCM.
use std::sync::Arc;
use sv_audio::abi::OK;
use sv_audio::diag::Stats;
use sv_audio::haptics::Haptics;
use sv_audio::legacy::{AudioOut, TYPE_MAIN};
use sv_audio::mix::UNITY_VOLUME;
use sv_audio::sdl::{self, SdlBackend};
use sv_audio::settings::Settings;

#[test]
#[ignore = "emits a quiet 997 Hz signal on the actual default playback endpoint"]
fn physical_loopback_signal() {
    assert!(std::env::var_os("SDL_AUDIODRIVER").is_none());
    let mode = std::env::var("SV_AUDIO_SIGNAL_MODE").expect("explicit signal mode required");
    assert!(["full", "master-quarter", "port-asymmetric", "mute"].contains(&mode.as_str()));
    sdl::initialize().expect("SDL init");
    // SAFETY: initialized SDL owns the non-null driver string.
    let driver = unsafe {
        let ptr = sdl3::sys::audio::SDL_GetCurrentAudioDriver();
        assert!(!ptr.is_null());
        std::ffi::CStr::from_ptr(ptr)
    };
    assert_eq!(driver.to_bytes(), b"wasapi");
    let settings = Arc::new(Settings::default());
    settings.set_master_volume(match mode.as_str() {
        "master-quarter" => 0.25,
        "mute" => 0.0,
        _ => 1.0,
    });
    let backend = Arc::new(SdlBackend::new(settings.clone()));
    let stats = Arc::new(Stats::default());
    let audio = AudioOut::new(
        backend,
        settings.clone(),
        stats.clone(),
        Arc::new(Haptics::new(settings)),
    );
    let port = audio.open(1000, TYPE_MAIN, 0, 480, 48_000, 4);
    assert!(port > 0);
    assert_eq!(stats.snapshot().sinks_opened, 1, "requires actual device");
    if mode == "port-asymmetric" {
        let volumes = [UNITY_VOLUME / 4, UNITY_VOLUME / 2];
        // SAFETY: both selected channel volumes remain live throughout this call.
        assert_eq!(unsafe { audio.set_volume(port, 3, volumes.as_ptr()) }, OK);
    }
    let mut pcm = Vec::with_capacity(480 * 2 * 4);
    for block in 0..300 {
        pcm.clear();
        for frame in 0..480 {
            let phase = (block * 480 + frame) as f64 * 997.0 * std::f64::consts::TAU / 48_000.0;
            let sample = (phase.sin() * 0.02) as f32;
            pcm.extend_from_slice(&sample.to_le_bytes());
            pcm.extend_from_slice(&sample.to_le_bytes());
        }
        assert_eq!(audio.output(port, Some(&pcm)), 480);
    }
    assert_eq!(audio.output(port, None), 480);
    assert_eq!(audio.close(port), OK);
    assert_eq!(stats.snapshot().put_failures, 0);
    assert_eq!(stats.snapshot().stalls, 0);
    assert!(sdl::shutdown().released);
    println!("signal_mode={mode} frames=144000 rate=48000 tone_hz=997 amplitude=0.02");
}
