use anyhow::{Context, Result, ensure};
use ash::vk;
use sdl3::video::Window;
use skylinevice_render_capture::{ActiveCapture, RenderDoc};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

struct CaptureRequest {
    epoch: u32,
    template: PathBuf,
    saved: AtomicBool,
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
    let epoch = std::env::var("SKYLINEVICE_CAPTURE_TITLE_EPOCH")
        .context("set SKYLINEVICE_CAPTURE_TITLE_EPOCH to the desired regular title epoch")?
        .parse::<u32>()
        .context("invalid regular title capture epoch")?;
    RenderDoc::from_injected().context("arm regular title frame capture")?;
    Ok(Some(CaptureRequest {
        epoch,
        template,
        saved: AtomicBool::new(false),
    }))
}

/// Validate launcher injection before creating the renderer's Vulkan instance.
pub(crate) fn prepare_title_frame_capture() {
    let _ = request();
}

/// Native HWND captured on SDL's owner thread, before the window is shared.
pub(crate) struct TitleFrameCaptureWindow(NonZeroUsize);

impl TitleFrameCaptureWindow {
    /// Fetch the HWND only when regular title capture is armed.
    pub(crate) fn from_window(window: &Window) -> Option<Self> {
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
    pub(crate) unsafe fn begin(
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
pub(crate) struct TitleFrameCapture {
    active: ActiveCapture<'static>,
    request: &'static CaptureRequest,
}

impl TitleFrameCapture {
    /// Use the engine epoch, before the first command is recorded. The closure
    /// resolves the live instance and HWND only for the selected epoch.
    pub(crate) fn begin(
        epoch: u32,
        target: impl FnOnce(&Path) -> Result<ActiveCapture<'static>>,
    ) -> Option<Self> {
        let request = request()?;
        if request.epoch != epoch || request.saved.load(Ordering::Acquire) {
            return None;
        }
        match target(&request.template) {
            Ok(active) => {
                eprintln!("SkylineVice began regular title frame capture for epoch {epoch}");
                Some(Self { active, request })
            }
            Err(error) => {
                eprintln!("SkylineVice could not capture regular title epoch {epoch}: {error:#}");
                None
            }
        }
    }

    /// Call only after a successful Vulkan presentation of this engine epoch.
    pub(crate) fn finish(self, epoch: u32) {
        if epoch != self.request.epoch {
            eprintln!(
                "SkylineVice discarded frame capture for epoch {} after an unexpected present for epoch {epoch}",
                self.request.epoch
            );
            return;
        }
        match self.active.finish() {
            Ok(path) => {
                self.request.saved.store(true, Ordering::Release);
                eprintln!(
                    "SkylineVice saved regular title frame capture for epoch {epoch}: {}",
                    path.display()
                );
            }
            Err(error) => {
                eprintln!("SkylineVice could not save regular title epoch {epoch}: {error:#}");
            }
        }
    }
}
