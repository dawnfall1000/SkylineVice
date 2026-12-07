use crate::startup_frame_commands::SubmittedFrame;
use anyhow::{Context, Result, ensure};
use ash::vk;
use sdl3::video::Window;
use skylinevice_render_capture::{ActiveCapture, RenderDoc};
use std::fs::File;
use std::io::Read;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

struct CaptureRequest {
    trigger: CaptureTrigger,
    template: PathBuf,
    saved: AtomicBool,
}

enum CaptureTrigger {
    Epoch(u32),
    Manual(PathBuf),
}

#[derive(Debug, PartialEq, Eq)]
enum CaptureSelection {
    FixedEpoch,
    OperatorDraw(String),
}

impl CaptureTrigger {
    fn select(
        &self,
        epoch: u32,
        manual_draw: impl FnOnce(&Path) -> Option<String>,
    ) -> Option<CaptureSelection> {
        match self {
            Self::Epoch(expected) if *expected == epoch => Some(CaptureSelection::FixedEpoch),
            Self::Epoch(_) => None,
            Self::Manual(path) => manual_draw(path).map(CaptureSelection::OperatorDraw),
        }
    }
}

fn read_manual_draw(path: &Path) -> Option<String> {
    let mut draw = String::new();
    File::open(path).ok()?.take(257).read_to_string(&mut draw).ok()?;
    let label = draw.trim();
    if draw.len() > 256 || label.is_empty() || !label.bytes().all(|b| b.is_ascii_graphic() || b == b' ') {
        return None;
    }
    Some(label.to_owned())
}

static REQUEST: OnceLock<Option<CaptureRequest>> = OnceLock::new();

fn request() -> Option<&'static CaptureRequest> {
    REQUEST
        .get_or_init(|| match parse_request() {
            Ok(request) => request,
            Err(error) => {
                eprintln!("SkylineVice regular frame capture disabled: {error:#}");
                None
            }
        })
        .as_ref()
}

fn parse_request() -> Result<Option<CaptureRequest>> {
    let Some(template) = std::env::var_os("SKYLINEVICE_CAPTURE_TITLE_FRAME") else {
        return Ok(None);
    };
    let template = PathBuf::from(template);
    ensure!(
        template.file_stem().is_some(),
        "missing frame capture filename"
    );
    let trigger = match (
        std::env::var_os("SKYLINEVICE_CAPTURE_TITLE_EPOCH"),
        std::env::var_os("SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE"),
    ) {
        (Some(epoch), None) => CaptureTrigger::Epoch(
            epoch.to_str().context("invalid title capture epoch encoding")?
                .parse::<u32>().context("invalid regular title capture epoch")?,
        ),
        (None, Some(file)) => {
            let file = PathBuf::from(file);
            ensure!(file.is_absolute(), "expected an absolute title capture trigger path");
            ensure!(!file.try_exists()?, "title capture trigger already exists; choose a fresh path");
            CaptureTrigger::Manual(file)
        }
        _ => anyhow::bail!("set exactly one of SKYLINEVICE_CAPTURE_TITLE_EPOCH and SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE"),
    };
    RenderDoc::from_injected().context("arm regular title frame capture")?;
    if matches!(&trigger, CaptureTrigger::Manual(_)) {
        eprintln!("SkylineVice armed manual regular title frame capture (waiting for operator)");
    }
    Ok(Some(CaptureRequest {
        trigger,
        template,
        saved: AtomicBool::new(false),
    }))
}

/// Validate launcher injection before creating the renderer's Vulkan instance.
pub fn prepare_title_frame_capture() {
    let _ = request();
}

/// Native HWND captured on SDL's owner thread, before the window is shared.
pub struct TitleFrameCaptureWindow(NonZeroUsize);

impl TitleFrameCaptureWindow {
    /// Fetch the HWND only when regular title capture is armed.
    pub fn from_window(window: &Window) -> Option<Self> {
        request()?;
        let hwnd = unsafe {
            let properties = sdl3::sys::video::SDL_GetWindowProperties(window.raw());
            sdl3::sys::properties::SDL_GetPointerProperty(
                properties,
                sdl3::sys::video::SDL_PROP_WINDOW_WIN32_HWND_POINTER,
                std::ptr::null_mut(),
            )
        };
        let hwnd = NonZeroUsize::new(hwnd.expose_provenance());
        if hwnd.is_none() {
            eprintln!("SkylineVice SDL window has no Win32 HWND for regular frame capture");
        }
        hwnd.map(Self)
    }

    /// # Safety
    /// This HWND and the RenderDoc-initialized Vulkan instance must be live and
    /// belong to this output until the capture guard is finished or dropped.
    pub unsafe fn begin(
        &self,
        instance: vk::Instance,
        template: &Path,
    ) -> Result<ActiveCapture<'static>> {
        // The stored HWND address is nonzero and came from SDL.
        let hwnd = NonNull::with_exposed_provenance(self.0);
        let renderdoc = RenderDoc::from_injected()?;
        unsafe { renderdoc.begin_vulkan_frame(instance, hwnd, template) }
    }
}

/// One capture on the title renderer thread. Dropping the guard discards it.
#[must_use]
pub struct TitleFrameCapture {
    active: ActiveCapture<'static>,
    request: &'static CaptureRequest,
    epoch: u32,
    selection: CaptureSelection,
}

impl TitleFrameCapture {
    /// Use the engine epoch, before the first command is recorded. The closure
    /// resolves the live instance and HWND only for the selected epoch.
    pub fn begin(
        epoch: u32,
        target: impl FnOnce(&Path) -> Result<ActiveCapture<'static>>,
    ) -> Option<Self> {
        let request = request()?;
        if request.saved.load(Ordering::Acquire) {
            return None;
        }
        let selection = request.trigger.select(epoch, read_manual_draw)?;
        match target(&request.template) {
            Ok(active) => {
                eprintln!("SkylineVice began regular title frame capture for epoch {epoch}");
                Some(Self { active, request, epoch, selection })
            }
            Err(error) => {
                eprintln!("SkylineVice could not capture regular title epoch {epoch}: {error:#}");
                None
            }
        }
    }

    /// Call only after a successful Vulkan presentation of this engine epoch.
    pub fn finish(self, submission: SubmittedFrame) {
        let frame = submission.key();
        let epoch = frame.epoch();
        if epoch != self.epoch {
            eprintln!(
                "SkylineVice discarded frame capture for epoch {} after an unexpected present for epoch {epoch}",
                self.epoch
            );
            return;
        }
        match self.active.finish() {
            Ok(path) => {
                self.request.saved.store(true, Ordering::Release);
                eprintln!(
                    "SkylineVice saved regular title frame capture for epoch {epoch}: {} submission={frame:?} selection={:?}",
                    path.display(), self.selection,
                );
            }
            Err(error) => {
                eprintln!("SkylineVice could not save regular title epoch {epoch}: {error:#}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CaptureSelection, CaptureTrigger};

    #[test]
    fn manual_title_capture_ignores_presents_before_operator_signal() {
        let trigger = CaptureTrigger::Manual("menu.trigger".into());
        for epoch in [1, 2, 3] {
            assert_eq!(trigger.select(epoch, |_| None), None);
        }
        assert_eq!(
            trigger.select(4, |_| Some("movie=observed layer=123".into())),
            Some(CaptureSelection::OperatorDraw("movie=observed layer=123".into())),
        );
    }
}
