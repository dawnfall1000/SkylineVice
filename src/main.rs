mod collector;
mod gpu;
mod index_buffer;
mod present;
mod ray;

use anyhow::{Context, Result, bail, ensure};
use gpu::GpuContext;
use present::Presenter;
use sdl3::{
    EventPump, GamepadSubsystem, Sdl,
    audio::{AudioFormat, AudioSpec, AudioStreamOwner},
    event::{Event, WindowEvent},
    gamepad::{Button, Gamepad},
    joystick::{JoystickId, JoystickType, VirtualJoystickDescription},
    keyboard::{Keycode, Mod, Scancode},
    mouse::MouseButton,
    video::Window,
};
use skylinevice_render_capture::{CaptureTarget, RenderDoc};
use std::{
    collections::HashMap,
    env,
    f32::consts::TAU,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Input {
    quit: bool,
    // Each input changes a different channel of the clear color.
    channels: [u8; 3],
    pads: HashMap<JoystickId, Gamepad>,
}

impl Input {
    fn open_pad(&mut self, pads: &GamepadSubsystem, id: JoystickId) {
        if let std::collections::hash_map::Entry::Vacant(slot) = self.pads.entry(id) {
            match pads.open(id) {
                Ok(pad) => {
                    slot.insert(pad);
                }
                Err(e) => eprintln!("Could not open gamepad {id}: {e}"),
            }
        }
    }

    fn poll(&mut self, pump: &mut EventPump, pads: &GamepadSubsystem) {
        for event in pump.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::Window {
                    win_event: WindowEvent::CloseRequested,
                    ..
                }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => self.quit = true,
                Event::KeyDown {
                    keycode: Some(Keycode::Space),
                    repeat: false,
                    ..
                } => {
                    self.channels[0] = self.channels[0].wrapping_add(1);
                }
                Event::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    ..
                } => {
                    self.channels[1] = self.channels[1].wrapping_add(1);
                }
                Event::GamepadButtonDown {
                    which,
                    button: Button::South,
                    ..
                } if self.pads.contains_key(&which) => {
                    self.channels[2] = self.channels[2].wrapping_add(1);
                }
                Event::GamepadAdded { which, .. } => self.open_pad(pads, which),
                Event::GamepadRemoved { which, .. } => {
                    self.pads.remove(&which);
                }
                _ => {}
            }
        }
    }

    fn color(&self) -> [f32; 4] {
        let [r, g, b] = self.channels.map(|v| f32::from(v % 5) * 0.18);
        [0.03 + r, 0.06 + g, 0.12 + b, 1.0]
    }
}

fn open_audio(sdl: &Sdl) -> Result<Option<AudioStreamOwner>> {
    let audio = sdl.audio()?;
    if audio.audio_playback_device_ids()?.is_empty() {
        println!("SKIP SDL playback (no output device)");
        return Ok(None);
    }
    let spec = AudioSpec::new(Some(48_000), Some(1), Some(AudioFormat::s16_sys()));
    let stream = audio
        .default_playback_device()
        .open_device_stream(Some(&spec))?;
    println!("SDL playback driver {}", audio.current_audio_driver());
    Ok(Some(stream))
}

fn queue_tone(stream: &AudioStreamOwner) -> Result<i32> {
    // Smoothly fade both ends of a 100 ms tone.
    let samples: Vec<i16> = (0..4800)
        .map(|i| {
            let t = i as f32 / 4800.0;
            (1200.0 * (TAU * 44.0 * t).sin() * (std::f32::consts::PI * t).sin()) as i16
        })
        .collect();
    stream.put_data_i16(&samples)?;
    stream.flush()?;
    Ok(std::mem::size_of_val(samples.as_slice()) as i32)
}

fn verify_audio(stream: &AudioStreamOwner) -> Result<()> {
    stream.pause()?;
    let bytes = queue_tone(stream)?;
    let queued = stream.queued_bytes()?;
    ensure!(
        queued == bytes,
        "expected {bytes} queued PCM bytes, got {queued}"
    );
    stream.resume()?;
    let start = Instant::now();
    while stream.queued_bytes()? > 0 {
        ensure!(
            start.elapsed() < Duration::from_secs(3),
            "SDL playback queue did not drain"
        );
        thread::sleep(Duration::from_millis(5));
    }
    println!("PASS SDL playback consumed {queued} PCM bytes");
    Ok(())
}

fn verify_input(
    sdl: &Sdl,
    window: &Window,
    pads: &GamepadSubsystem,
    input: &mut Input,
    pump: &mut EventPump,
) -> Result<()> {
    let events = sdl.event()?;
    input.poll(pump, pads);
    let before = input.channels;
    let window_id = window.id();
    events.push_event(Event::KeyDown {
        timestamp: 0,
        window_id,
        keycode: Some(Keycode::Space),
        scancode: Some(Scancode::Space),
        keymod: Mod::empty(),
        repeat: false,
        which: 0,
        raw: 0,
    })?;
    events.push_event(Event::MouseButtonDown {
        timestamp: 0,
        window_id,
        which: 0,
        mouse_btn: MouseButton::Left,
        clicks: 1,
        x: 10.0,
        y: 10.0,
    })?;

    let joysticks = sdl.joystick()?;
    let connection = joysticks.attach_virtual_joystick(
        VirtualJoystickDescription::new()
            .name("SkylineVice smoke gamepad")
            .joystick_type(JoystickType::Gamepad)
            .with_button(Button::South),
    )?;
    let id = connection.id();
    let joystick = joysticks.open(id)?;
    let start = Instant::now();
    while !input.pads.contains_key(&id) {
        input.poll(pump, pads);
        ensure!(
            start.elapsed() < Duration::from_secs(3),
            "SDL gamepad add event timed out"
        );
        thread::sleep(Duration::from_millis(5));
    }
    joystick.set_virtual_button(0, true)?;
    joysticks.update();
    let expected = before.map(|v| v.wrapping_add(1));
    while input.channels != expected {
        input.poll(pump, pads);
        ensure!(
            start.elapsed() < Duration::from_secs(3),
            "SDL input channels {:?}, expected {expected:?}",
            input.channels
        );
        thread::sleep(Duration::from_millis(5));
    }
    drop(joystick);
    drop(connection);
    while input.pads.contains_key(&id) {
        input.poll(pump, pads);
        ensure!(
            start.elapsed() < Duration::from_secs(3),
            "SDL gamepad removal event timed out"
        );
        thread::sleep(Duration::from_millis(5));
    }
    println!("PASS SDL keyboard, mouse and virtual gamepad connect/button/disconnect");
    Ok(())
}

fn verify_gpu(gpu: &GpuContext) -> Result<()> {
    index_buffer::verify(gpu).context("index buffer readback")?;
    println!("PASS index buffer readback");
    if gpu.wave32 && gpu.storage16 {
        collector::verify(gpu).context("collector compute verification")?;
        println!("PASS collector compute readback");
    } else {
        println!(
            "SKIP collector (1024-thread Wave32 support {}, 16-bit SSBO support {})",
            gpu.wave32, gpu.storage16
        );
    }
    if gpu.ray_tracing {
        ray::verify(gpu).context("ray tracing verification")?;
        println!("PASS ray tracing readback");
    } else {
        println!(
            "SKIP ray tracing (KHR pipeline, acceleration structure or device address unavailable)"
        );
    }
    Ok(())
}

fn drawable(window: &Window) -> (u32, u32) {
    if window.is_minimized() {
        (0, 0)
    } else {
        window.size_in_pixels()
    }
}

fn presented_capture_target<'a>(
    gpu: &'a GpuContext,
    window: &'a Window,
) -> Result<CaptureTarget<'a>> {
    #[cfg(windows)]
    unsafe {
        let properties = sdl3::sys::video::SDL_GetWindowProperties(window.raw());
        let hwnd = sdl3::sys::properties::SDL_GetPointerProperty(
            properties,
            sdl3::sys::video::SDL_PROP_WINDOW_WIN32_HWND_POINTER,
            std::ptr::null_mut(),
        );
        let hwnd =
            std::ptr::NonNull::new(hwnd).context("SDL did not expose a Win32 HWND for capture")?;
        CaptureTarget::vulkan(&gpu.instance, Some(hwnd))
    }
    #[cfg(not(windows))]
    {
        let _ = (gpu, window);
        bail!("presented RenderDoc capture is currently supported on Windows")
    }
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let smoke = match (args.next().as_deref(), args.next()) {
        (None, None) => false,
        (Some("--smoke"), None) => true,
        (Some("--help" | "-h"), None) => {
            println!(
                "skylinevice [--smoke]\nSpace, left click and the south gamepad button change color and play a tone. Escape quits.\n\nRenderDoc (Windows): launch with renderdoccmd capture and set SKYLINEVICE_CAPTURE_FRAME to an output filename template. Set SKYLINEVICE_CAPTURE_OFFSCREEN with --smoke to capture the GPU probes separately."
            );
            return Ok(());
        }
        _ => bail!("usage: skylinevice [--smoke]"),
    };
    let mut capture_frame = env::var_os("SKYLINEVICE_CAPTURE_FRAME").map(PathBuf::from);
    let capture_offscreen = env::var_os("SKYLINEVICE_CAPTURE_OFFSCREEN").map(PathBuf::from);
    ensure!(
        smoke || capture_offscreen.is_none(),
        "SKYLINEVICE_CAPTURE_OFFSCREEN requires --smoke"
    );
    let capture = (capture_frame.is_some() || capture_offscreen.is_some())
        .then(RenderDoc::from_injected)
        .transpose()?;
    if smoke {
        sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
    }
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let mut window = video
        .window("SkylineVice | Vulkan platform validation", 800, 450)
        .vulkan()
        .resizable()
        .build()?;
    let gpu = GpuContext::new(&window)?;
    println!(
        "Vulkan device {}",
        gpu.properties.device_name_as_c_str()?.to_string_lossy()
    );
    let mut presenter = Presenter::new(&gpu)?;
    let stream = open_audio(&sdl)?;
    let pads = sdl.gamepad()?;
    let mut input = Input::default();
    for id in pads.gamepads()? {
        input.open_pad(&pads, id);
    }
    let mut pump = sdl.event_pump()?;
    if smoke {
        if let Some(stream) = &stream {
            verify_audio(stream)?;
        }
        verify_input(&sdl, &window, &pads, &mut input, &mut pump)?;
        if let (Some(renderdoc), Some(path)) = (&capture, &capture_offscreen) {
            // The instance identifies the offscreen GPU work without matching a window.
            let target = unsafe { CaptureTarget::vulkan(&gpu.instance, None) }?;
            let active = renderdoc
                .begin(target, path)
                .context("start offscreen GPU capture")?;
            verify_gpu(&gpu)?;
            let path = active.finish().context("save offscreen GPU capture")?;
            println!("RenderDoc offscreen capture: {}", path.display());
        } else {
            verify_gpu(&gpu)?;
        }
    } else if let Some(stream) = &stream {
        queue_tone(stream)?;
        stream.resume()?;
    }

    let initial = drawable(&window);
    let start = Instant::now();
    let mut frames = 0u32;
    let mut has_presented = false;
    loop {
        let before = input.channels;
        input.poll(&mut pump, &pads);
        if input.quit {
            ensure!(!smoke, "window closed before smoke verification finished");
            ensure!(
                capture_frame.is_none(),
                "window closed before the requested frame capture"
            );
            break;
        }
        if before != input.channels
            && let Some(stream) = &stream
            && stream.queued_bytes()? < 9600
        {
            queue_tone(stream)?;
        }
        let (w, h) = drawable(&window);
        let presented = if has_presented
            && w != 0
            && h != 0
            && let (Some(renderdoc), Some(path)) = (&capture, &capture_frame)
        {
            // A successful warm-up present registers the instance/HWND pair.
            let target = presented_capture_target(&gpu, &window)?;
            let active = renderdoc
                .begin(target, path)
                .context("start presented frame capture")?;
            let presented = if smoke {
                presenter.draw_capture_fixture(w, h, input.color())?
            } else {
                presenter.draw(w, h, input.color())?
            };
            if presented {
                let path = active.finish().context("save presented frame capture")?;
                println!("RenderDoc frame capture: {}", path.display());
                capture_frame = None;
            } else {
                active
                    .abort()
                    .context("discard frame without a successful present")?;
            }
            presented
        } else {
            presenter.draw(w, h, input.color())?
        };
        has_presented |= presented;
        if smoke {
            ensure!(
                start.elapsed() < Duration::from_secs(8),
                "timed out presenting frames across resize"
            );
            let expected_size = if frames < 3 {
                (w, h) == initial
            } else {
                window.size() == (640, 360) && (w, h) != initial
            };
            if presented && expected_size {
                frames += 1;
                if frames == 3 {
                    window.set_size(640, 360)?;
                }
                if frames == 6 {
                    ensure!(
                        capture_frame.is_none(),
                        "smoke finished without the requested frame capture"
                    );
                    println!(
                        "PASS WSI presented 3 frames at {}x{} and 3 after resize to {w}x{h}",
                        initial.0, initial.1
                    );
                    break;
                }
            }
        }
        if !presented {
            thread::sleep(Duration::from_millis(10));
        }
    }
    Ok(())
}
