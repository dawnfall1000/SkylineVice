//! SDL3 endpoint for the pinned AnyPS5 AudioOut2 main mix.

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, Thread};

use sdl3::sys::audio::{
    SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, SDL_AUDIO_F32, SDL_AudioSpec, SDL_AudioStream,
    SDL_DestroyAudioStream, SDL_OpenAudioDeviceStream, SDL_PutAudioStreamData,
    SDL_ResumeAudioStreamDevice,
};
use sdl3::sys::error::SDL_GetError;
use sdl3::sys::log::SDL_Log;

const CHANNELS: usize = 2;
const SAMPLE_RATE: i32 = 48_000;
const FRAME_BYTES: usize = CHANNELS * size_of::<f32>();
const SCRATCH_FRAMES: usize = 2048;

static AUDIO_READY: Mutex<bool> = Mutex::new(false);
const PCM_TRACE_ARMED: u64 = 1;
// Zero is inactive. A recorded value holds peak bits above the frame count.
static PCM_TRACE: AtomicU64 = AtomicU64::new(0);
static PCM_REPORTER: OnceLock<Thread> = OnceLock::new();

fn arm_pcm_trace() {
    if std::env::var_os("APS5_TRACE_AUDIOOUT2").is_none() {
        return;
    }

    PCM_TRACE.store(PCM_TRACE_ARMED, Ordering::Relaxed);
    match thread::Builder::new().spawn(|| {
        loop {
            let observation = PCM_TRACE.load(Ordering::Acquire);
            match observation {
                0 => return,
                PCM_TRACE_ARMED => thread::park(),
                _ => {
                    let peak = f32::from_bits((observation >> 32) as u32);
                    let frames = observation as u32;
                    eprintln!("AUDIOOUT2_SDL3_FIRST_NONZERO_PCM peak={peak:e} frames={frames}");
                    return;
                }
            }
        }
    }) {
        Ok(reporter) => {
            let _ = PCM_REPORTER.set(reporter.thread().clone());
        }
        Err(_) => PCM_TRACE.store(0, Ordering::Relaxed),
    }
}

/// Initialize on the initial title thread, but keep the SDL reference for the
/// lifetime of the process-resident arena host.
pub(crate) fn prepare(sdl: &sdl3::Sdl) -> Result<(), sdl3::Error> {
    let mut ready = AUDIO_READY.lock().expect("SDL audio owner lock");
    if !*ready {
        // Quitting WASAPI from a Windows TLS destructor can hang at process
        // exit. Individual streams are still explicitly closed by the provider.
        std::mem::forget(sdl.audio()?);
        arm_pcm_trace();
        *ready = true;
    }
    Ok(())
}

// Host C ABI on both sides. Guest SysV thunks and SDK structures stay in AnyPS5.
pub type Render = unsafe extern "C" fn(*mut c_void, *mut u8, i32);

struct Playback {
    stream: *mut SDL_AudioStream,
    callback: Callback,
}

struct Callback {
    render: Render,
    context: *mut c_void,
    reported_queue_error: bool,
}

unsafe extern "C" fn refill(
    userdata: *mut c_void,
    stream: *mut SDL_AudioStream,
    additional_bytes: i32,
    _total_bytes: i32,
) {
    if additional_bytes <= 0 {
        return;
    }

    // SDL serializes stream callbacks and supplies demand in input-format bytes.
    let callback = unsafe { &mut *userdata.cast::<Callback>() };
    let mut remaining = (additional_bytes as usize).div_ceil(FRAME_BYTES);
    let mut scratch = [0.0_f32; SCRATCH_FRAMES * CHANNELS];
    while remaining != 0 {
        let frames = remaining.min(SCRATCH_FRAMES);
        let bytes = (frames * FRAME_BYTES) as i32;
        let samples = scratch.as_mut_ptr().cast::<u8>();
        // The provider callback fills every frame and owns all underrun behavior.
        unsafe { (callback.render)(callback.context, samples, bytes) };
        if !unsafe { SDL_PutAudioStreamData(stream, samples.cast(), bytes) } {
            if !callback.reported_queue_error {
                callback.reported_queue_error = true;
                unsafe {
                    SDL_Log(
                        c"SkylineVice could not queue the AudioOut2 main mix: %s".as_ptr(),
                        SDL_GetError(),
                    )
                };
            }
            return;
        }
        if crate::audio_witness::enabled() {
            crate::audio_witness::main_mix(&scratch[..frames * CHANNELS]);
        }
        if PCM_TRACE.load(Ordering::Relaxed) == PCM_TRACE_ARMED {
            let peak = scratch[..frames * CHANNELS]
                .iter()
                .map(|sample| sample.abs())
                .filter(|sample| sample.is_finite())
                .fold(0.0_f32, f32::max);
            if peak > 0.0
                && PCM_TRACE
                    .compare_exchange(
                        PCM_TRACE_ARMED,
                        (u64::from(peak.to_bits()) << 32) | frames as u64,
                        Ordering::Release,
                        Ordering::Relaxed,
                    )
                    .is_ok()
                && let Some(reporter) = PCM_REPORTER.get()
            {
                reporter.unpark();
            }
        }
        remaining -= frames;
    }
}

/// Open the provider's 48 kHz interleaved stereo float mix on the default playback
/// route. SDL converts from the app format to the endpoint format and channel layout.
///
/// The callback context must stay valid through close. SDL starts the stream paused.
pub unsafe extern "C" fn skylinevice_audio_out2_open(
    render: Option<Render>,
    context: *mut c_void,
) -> *mut c_void {
    let Some(render) = render else {
        return ptr::null_mut();
    };
    let ready = AUDIO_READY.lock().expect("SDL audio owner lock");
    if context.is_null() || !*ready {
        return ptr::null_mut();
    }

    let spec = SDL_AudioSpec {
        format: SDL_AUDIO_F32,
        channels: CHANNELS as i32,
        freq: SAMPLE_RATE,
    };
    let playback = Box::into_raw(Box::new(Playback {
        stream: ptr::null_mut(),
        callback: Callback {
            render,
            context,
            reported_queue_error: false,
        },
    }));
    let stream = unsafe {
        SDL_OpenAudioDeviceStream(
            SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK,
            &spec,
            Some(refill),
            (&raw mut (*playback).callback).cast(),
        )
    };
    if stream.is_null() {
        unsafe {
            SDL_Log(
                c"SkylineVice could not open the AudioOut2 endpoint: %s".as_ptr(),
                SDL_GetError(),
            );
            drop(Box::from_raw(playback));
        }
        return ptr::null_mut();
    }
    unsafe { (*playback).stream = stream };
    playback.cast()
}

/// Start a valid paused handle after the provider has published it to the callback.
pub unsafe extern "C" fn skylinevice_audio_out2_start(handle: *mut c_void) -> i32 {
    let ready = AUDIO_READY.lock().expect("SDL audio owner lock");
    if !*ready {
        return 0;
    }
    let stream = unsafe { (*handle.cast::<Playback>()).stream };
    if unsafe { SDL_ResumeAudioStreamDevice(stream) } {
        return 1;
    }
    unsafe {
        SDL_Log(
            c"SkylineVice could not resume the AudioOut2 endpoint: %s".as_ptr(),
            SDL_GetError(),
        )
    };
    0
}

/// Close a valid handle once, with the provider's callback mutex unlocked.
pub unsafe extern "C" fn skylinevice_audio_out2_close(handle: *mut c_void) {
    let playback = handle.cast::<Playback>();
    // SDL joins any in-flight use of the callback before returning from destroy.
    unsafe {
        SDL_DestroyAudioStream((*playback).stream);
        drop(Box::from_raw(playback));
    }
}
