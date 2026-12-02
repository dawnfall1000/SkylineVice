use anyhow::{Context, Result, ensure};
use sdl3::video::{DisplayMode, Window};

fn desktop_dimensions() -> std::result::Result<(u32, u32), String> {
    let sdl = sdl3::init().map_err(|error| error.to_string())?;
    if let Err(error) = crate::audio_out2::prepare(&sdl) {
        eprintln!("SkylineVice SDL3 audio unavailable: {error}");
    }
    let video = sdl.video().map_err(|error| error.to_string())?;
    let display = video
        .get_primary_display()
        .map_err(|error| error.to_string())?;
    let mode = display.get_mode().map_err(|error| error.to_string())?;
    if mode.w <= 0 || mode.h <= 0 {
        return Err("SDL3 reported invalid primary display dimensions".into());
    }
    Ok((mode.w as u32, mode.h as u32))
}

/// Called from the title's display probe on the startup thread. A successful
/// result carries width in the low word and height in the high word.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_query_startup_display() -> u64 {
    match desktop_dimensions() {
        Ok((width, height)) => {
            eprintln!("SkylineVice SDL3 primary display {width}x{height}");
            (u64::from(height) << 32) | u64::from(width)
        }
        Err(error) => {
            eprintln!("SkylineVice SDL3 primary display unavailable: {error}");
            0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WindowMode {
    pub display: u32,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: f32,
}

/// Read the active mode on the SDL video thread for this exact window.
pub(crate) fn window_mode(window: &Window) -> Result<WindowMode> {
    let display = window.get_display().context("resolve SDL window display")?;
    let raw = unsafe { sdl3::sys::video::SDL_GetCurrentDisplayMode(display.to_ll()) };
    let raw = unsafe { raw.as_ref() }.context("read active SDL window display mode")?;
    let mode = unsafe { DisplayMode::from_ll(raw) };
    ensure!(
        mode.display == display
            && mode.w > 0
            && mode.h > 0
            && mode.refresh_rate.is_finite()
            && mode.refresh_rate > 0.0,
        "invalid active SDL window display mode"
    );
    Ok(WindowMode {
        display: display.to_ll().0,
        width: mode.w as u32,
        height: mode.h as u32,
        refresh_hz: mode.refresh_rate,
    })
}
