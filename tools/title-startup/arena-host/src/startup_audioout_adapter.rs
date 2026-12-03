//! SDL3 endpoint for the pinned AnyPS5 legacy `sceAudioOut*` main ports.
//!
//! `libSceAudioOut` keeps the console port contract (handles, grain size, volume,
//! channel maps, `sceAudioOutOutput` pacing). This module only replaces its SDL2
//! queue device with a push-mode SDL3 stream on the default playback route.
//! Layouts and handles here are host-local; no console structure crosses it.

use std::ffi::c_void;
use std::ptr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use sdl3::sys::audio::{
    SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, SDL_AUDIO_F32, SDL_AUDIO_S16, SDL_AudioDevicePaused,
    SDL_AudioSpec, SDL_AudioStream, SDL_ClearAudioStream, SDL_DestroyAudioStream,
    SDL_GetAudioStreamDevice, SDL_GetAudioStreamQueued, SDL_OpenAudioDeviceStream,
    SDL_PutAudioStreamData, SDL_ResumeAudioStreamDevice,
};
use sdl3::sys::error::SDL_GetError;
use sdl3::sys::init::{SDL_INIT_AUDIO, SDL_WasInit};
use sdl3::sys::log::SDL_Log;

const MAX_PORTS: usize = 64;
const MAX_CHANNELS: u32 = 8;
const MAX_FREQUENCY: u32 = 384_000;
const FORMAT_S16: u32 = 0;
const FORMAT_F32: u32 = 1;

struct Port {
    stream: *mut SDL_AudioStream,
    float: bool,
    channels: u32,
    puts: u64,
}

// The stream pointer is only touched under `PORTS`, and SDL streams are thread-safe.
unsafe impl Send for Port {}

static PORTS: Mutex<[Option<Port>; MAX_PORTS]> = Mutex::new([const { None }; MAX_PORTS]);
static FIRST_NONZERO_REPORTED: AtomicBool = AtomicBool::new(false);

fn trace_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var_os("APS5_TRACE_AUDIOOUT").is_some()
            || std::env::var_os("APS5_TRACE_AUDIOOUT2").is_some()
    })
}

/// Peak magnitude of finite samples. `None` when the byte count is not sample aligned.
pub(crate) fn peak(bytes: &[u8], float: bool) -> Option<f32> {
    if float {
        if bytes.len() % 4 != 0 {
            return None;
        }
        Some(
            bytes
                .chunks_exact(4)
                .map(|raw| f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
                .filter(|sample| sample.is_finite())
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs())),
        )
    } else {
        if bytes.len() % 2 != 0 {
            return None;
        }
        Some(
            bytes
                .chunks_exact(2)
                .map(|raw| i16::from_le_bytes([raw[0], raw[1]]))
                .fold(0.0_f32, |peak, sample| {
                    peak.max(f32::from(sample).abs() / 32768.0)
                }),
        )
    }
}

fn ready() -> bool {
    unsafe { SDL_WasInit(SDL_INIT_AUDIO) & SDL_INIT_AUDIO != 0 }
}

fn slot(id: u32) -> Option<usize> {
    let index = usize::try_from(id).ok()?.checked_sub(1)?;
    (index < MAX_PORTS).then_some(index)
}

/// Open one push-mode playback stream. `sample_format` is 0 for signed 16-bit and 1
/// for 32-bit float; PCM is interleaved. Returns a nonzero port id, or 0 when the host
/// audio subsystem is unavailable, the arguments are out of range or no endpoint opens.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_open(
    frequency: u32,
    channels: u32,
    sample_format: u32,
) -> u32 {
    if !ready()
        || frequency == 0
        || frequency > MAX_FREQUENCY
        || channels == 0
        || channels > MAX_CHANNELS
        || (sample_format != FORMAT_S16 && sample_format != FORMAT_F32)
    {
        return 0;
    }
    let mut ports = PORTS.lock().expect("legacy audio port table");
    let Some(index) = ports.iter().position(Option::is_none) else {
        return 0;
    };
    let spec = SDL_AudioSpec {
        format: if sample_format == FORMAT_F32 {
            SDL_AUDIO_F32
        } else {
            SDL_AUDIO_S16
        },
        channels: channels as i32,
        freq: frequency as i32,
    };
    let stream = unsafe {
        SDL_OpenAudioDeviceStream(SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, None, ptr::null_mut())
    };
    if stream.is_null() {
        unsafe {
            SDL_Log(
                c"SkylineVice could not open a legacy AudioOut endpoint: %s".as_ptr(),
                SDL_GetError(),
            )
        };
        return 0;
    }
    if !unsafe { SDL_ResumeAudioStreamDevice(stream) } {
        unsafe {
            SDL_Log(
                c"SkylineVice could not resume a legacy AudioOut endpoint: %s".as_ptr(),
                SDL_GetError(),
            );
            SDL_DestroyAudioStream(stream);
        }
        return 0;
    }
    ports[index] = Some(Port {
        stream,
        float: sample_format == FORMAT_F32,
        channels,
        puts: 0,
    });
    if trace_enabled() {
        eprintln!(
            "[audioout-sdl3] port {} opened: {frequency} Hz, {channels} channels, {}",
            index + 1,
            if sample_format == FORMAT_F32 { "float" } else { "s16" }
        );
    }
    index as u32 + 1
}

/// Queue interleaved PCM. Returns 1 when SDL accepted every byte, otherwise 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_put(id: u32, data: *const c_void, bytes: u32) -> i32 {
    if data.is_null() || bytes == 0 || i32::try_from(bytes).is_err() {
        return 0;
    }
    let Some(index) = slot(id) else { return 0 };
    let mut ports = PORTS.lock().expect("legacy audio port table");
    let Some(port) = ports[index].as_mut() else {
        return 0;
    };
    let pcm = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), bytes as usize) };
    if !unsafe { SDL_PutAudioStreamData(port.stream, data, bytes as i32) } {
        return 0;
    }
    port.puts += 1;
    if trace_enabled() && !FIRST_NONZERO_REPORTED.load(Ordering::Relaxed) {
        if let Some(level) = peak(pcm, port.float)
            && level > 0.0
            && !FIRST_NONZERO_REPORTED.swap(true, Ordering::Relaxed)
        {
            eprintln!(
                "AUDIOOUT_SDL3_FIRST_NONZERO_PCM port={id} peak={level:e} bytes={bytes} channels={} puts={}",
                port.channels, port.puts
            );
        }
    }
    1
}

/// Bytes accepted but not yet consumed by the device, in the port's input format;
/// -1 for an unknown port.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_queued(id: u32) -> i32 {
    let Some(index) = slot(id) else { return -1 };
    let ports = PORTS.lock().expect("legacy audio port table");
    match ports[index].as_ref() {
        Some(port) => unsafe { SDL_GetAudioStreamQueued(port.stream) }.max(0),
        None => -1,
    }
}

/// Drop queued PCM. Returns 1 for a known port.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_clear(id: u32) -> i32 {
    let Some(index) = slot(id) else { return 0 };
    let ports = PORTS.lock().expect("legacy audio port table");
    match ports[index].as_ref() {
        Some(port) => i32::from(unsafe { SDL_ClearAudioStream(port.stream) }),
        None => 0,
    }
}

/// 1 while the stream's device accepts playback, 0 when it is paused, lost or unknown.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_running(id: u32) -> i32 {
    let Some(index) = slot(id) else { return 0 };
    let ports = PORTS.lock().expect("legacy audio port table");
    match ports[index].as_ref() {
        Some(port) => {
            let device = unsafe { SDL_GetAudioStreamDevice(port.stream) };
            i32::from(device != 0 && !unsafe { SDL_AudioDevicePaused(device) })
        }
        None => 0,
    }
}

/// Close once. An unknown or already closed id is ignored.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn skylinevice_audio_out_close(id: u32) {
    let Some(index) = slot(id) else { return };
    let port = PORTS.lock().expect("legacy audio port table")[index].take();
    if let Some(port) = port {
        unsafe { SDL_DestroyAudioStream(port.stream) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_reads_both_formats_and_rejects_partial_samples() {
        let s16: Vec<u8> = [0_i16, -16384, 8192]
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        assert_eq!(peak(&s16, false), Some(0.5));
        assert_eq!(peak(&s16[..5], false), None);
        let f32s: Vec<u8> = [0.0_f32, f32::NAN, -0.25, f32::INFINITY]
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        assert_eq!(peak(&f32s, true), Some(0.25));
        assert_eq!(peak(&f32s[..6], true), None);
    }

    #[test]
    fn slots_are_one_based_and_bounded() {
        assert_eq!(slot(0), None);
        assert_eq!(slot(1), Some(0));
        assert_eq!(slot(MAX_PORTS as u32), Some(MAX_PORTS - 1));
        assert_eq!(slot(MAX_PORTS as u32 + 1), None);
    }

    fn wait_until(limit_ms: u64, mut done: impl FnMut() -> bool) -> bool {
        let start = std::time::Instant::now();
        while start.elapsed().as_millis() < u128::from(limit_ms) {
            if done() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        done()
    }

    #[test]
    #[ignore = "opens an SDL3 dummy audio endpoint; run with --include-ignored"]
    fn dummy_endpoint_round_trip() {
        unsafe {
            std::env::set_var("SDL_AUDIODRIVER", "dummy");
            std::env::set_var("APS5_TRACE_AUDIOOUT", "1");
        }
        assert_eq!(unsafe { skylinevice_audio_out_open(48_000, 2, FORMAT_F32) }, 0);

        let sdl = sdl3::init().expect("sdl init");
        let _audio = sdl.audio().expect("sdl audio");

        assert_eq!(unsafe { skylinevice_audio_out_open(0, 2, FORMAT_F32) }, 0);
        assert_eq!(unsafe { skylinevice_audio_out_open(48_000, 0, FORMAT_F32) }, 0);
        assert_eq!(unsafe { skylinevice_audio_out_open(48_000, 9, FORMAT_F32) }, 0);
        assert_eq!(unsafe { skylinevice_audio_out_open(48_000, 2, 2) }, 0);

        let main = unsafe { skylinevice_audio_out_open(48_000, 2, FORMAT_F32) };
        assert_ne!(main, 0);
        assert_eq!(unsafe { skylinevice_audio_out_running(main) }, 1);

        let silence = vec![0_u8; 1024 * 2 * 4];
        assert_eq!(
            unsafe { skylinevice_audio_out_put(main, silence.as_ptr().cast(), silence.len() as u32) },
            1
        );
        assert!(!FIRST_NONZERO_REPORTED.load(Ordering::Relaxed));

        let tone: Vec<u8> = (0..1024 * 2).flat_map(|_| 0.5_f32.to_le_bytes()).collect();
        assert_eq!(
            unsafe { skylinevice_audio_out_put(main, tone.as_ptr().cast(), tone.len() as u32) },
            1
        );
        assert!(FIRST_NONZERO_REPORTED.load(Ordering::Relaxed));
        assert!(unsafe { skylinevice_audio_out_queued(main) } > 0);
        assert!(
            wait_until(4000, || unsafe { skylinevice_audio_out_queued(main) } == 0),
            "the dummy device never consumed the queued PCM"
        );

        let mono = unsafe { skylinevice_audio_out_open(44_100, 1, FORMAT_S16) };
        assert_ne!(mono, 0);
        assert_ne!(mono, main);
        let pcm: Vec<u8> = (0..4096_i16).flat_map(|sample| sample.to_le_bytes()).collect();
        assert_eq!(
            unsafe { skylinevice_audio_out_put(mono, pcm.as_ptr().cast(), pcm.len() as u32) },
            1
        );
        assert_eq!(unsafe { skylinevice_audio_out_clear(mono) }, 1);
        assert_eq!(unsafe { skylinevice_audio_out_queued(mono) }, 0);
        assert_eq!(unsafe { skylinevice_audio_out_put(mono, ptr::null(), 4) }, 0);
        assert_eq!(unsafe { skylinevice_audio_out_put(mono, pcm.as_ptr().cast(), 0) }, 0);

        unsafe { skylinevice_audio_out_close(mono) };
        assert_eq!(unsafe { skylinevice_audio_out_queued(mono) }, -1);
        assert_eq!(unsafe { skylinevice_audio_out_running(mono) }, 0);
        assert_eq!(unsafe { skylinevice_audio_out_clear(mono) }, 0);
        assert_eq!(
            unsafe { skylinevice_audio_out_put(mono, pcm.as_ptr().cast(), pcm.len() as u32) },
            0
        );
        unsafe { skylinevice_audio_out_close(mono) };
        unsafe { skylinevice_audio_out_close(0) };
        unsafe { skylinevice_audio_out_close(MAX_PORTS as u32 + 7) };

        let mut opened = vec![main];
        loop {
            let id = unsafe { skylinevice_audio_out_open(48_000, 2, FORMAT_S16) };
            if id == 0 {
                break;
            }
            opened.push(id);
        }
        assert_eq!(opened.len(), MAX_PORTS);
        for id in opened {
            unsafe { skylinevice_audio_out_close(id) };
        }
        assert_ne!(unsafe { skylinevice_audio_out_open(48_000, 8, FORMAT_F32) }, 0);
    }
}
