//! Scoped RenderDoc captures for a Vulkan instance created under launcher injection.

use anyhow::{Context, Result, ensure};
use ash::vk::{self, Handle};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    marker::PhantomData,
    path::{Path, PathBuf},
    ptr::{self, NonNull},
    sync::{Mutex, MutexGuard},
};

static CAPTURE_LOCK: Mutex<()> = Mutex::new(());

type CaptureCall = unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32;

// Prefix through DiscardFrameCapture in the installed renderdoc_app.h.
// Later API versions append fields without moving this prefix.
#[repr(C)]
struct RawApi {
    before_path: [*const c_void; 11],
    set_path: unsafe extern "C" fn(*const c_char),
    get_path: unsafe extern "C" fn() -> *const c_char,
    capture_count: unsafe extern "C" fn() -> u32,
    get_capture: unsafe extern "C" fn(u32, *mut c_char, *mut u32, *mut u64) -> u32,
    before_start: [*const c_void; 4],
    start: unsafe extern "C" fn(*mut c_void, *mut c_void),
    is_capturing: unsafe extern "C" fn() -> u32,
    end: CaptureCall,
    before_discard: [*const c_void; 2],
    discard: CaptureCall,
}

const _: () = {
    let pointer = size_of::<*const c_void>();
    assert!(std::mem::offset_of!(RawApi, set_path) == 11 * pointer);
    assert!(std::mem::offset_of!(RawApi, get_path) == 12 * pointer);
    assert!(std::mem::offset_of!(RawApi, capture_count) == 13 * pointer);
    assert!(std::mem::offset_of!(RawApi, get_capture) == 14 * pointer);
    assert!(std::mem::offset_of!(RawApi, start) == 19 * pointer);
    assert!(std::mem::offset_of!(RawApi, is_capturing) == 20 * pointer);
    assert!(std::mem::offset_of!(RawApi, end) == 21 * pointer);
    assert!(std::mem::offset_of!(RawApi, discard) == 24 * pointer);
};

/// RenderDoc's Vulkan dispatch key and optional native window.
pub struct CaptureTarget<'a> {
    device: NonNull<c_void>,
    window: *mut c_void,
    _instance: PhantomData<&'a ash::Instance>,
}

impl<'a> CaptureTarget<'a> {
    /// Use the exact HWND for presentation, or None for offscreen Vulkan work.
    ///
    /// # Safety
    /// The Vulkan instance must be live and initialized under RenderDoc's
    /// Vulkan hooks. If supplied, the HWND must be the live native window for
    /// this instance's presentation surface. Keep both live through capture.
    pub unsafe fn vulkan(
        instance: &'a ash::Instance,
        window: Option<NonNull<c_void>>,
    ) -> Result<Self> {
        unsafe { Self::from_vulkan_handle(instance.handle(), window) }
    }

    unsafe fn from_vulkan_handle(
        handle: vk::Instance,
        window: Option<NonNull<c_void>>,
    ) -> Result<Self> {
        ensure!(
            handle != vk::Instance::null(),
            "missing Vulkan capture instance"
        );
        // RENDERDOC_DEVICEPOINTER_FROM_VKINSTANCE, not VkDevice or VkInstance itself.
        let device = unsafe { (handle.as_raw() as *const *mut c_void).read() };
        Ok(Self {
            device: NonNull::new(device).context("Vulkan capture dispatch key is null")?,
            window: window.map_or(ptr::null_mut(), NonNull::as_ptr),
            _instance: PhantomData,
        })
    }
}

/// API retrieved from the RenderDoc module already injected into this process.
pub struct RenderDoc(NonNull<RawApi>);

impl RenderDoc {
    /// Call before creating the Vulkan instance when capture has been armed.
    pub fn from_injected() -> Result<Self> {
        #[cfg(windows)]
        {
            use std::ffi::c_int;

            let _guard = CAPTURE_LOCK.try_lock().map_err(|error| {
                anyhow::anyhow!("could not acquire RenderDoc API lock: {error}")
            })?;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetModuleHandleExW(
                    flags: u32,
                    name: *const u16,
                    module: *mut *mut c_void,
                ) -> i32;
                fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *const c_void;
            }
            const PIN_LOADED_MODULE: u32 = 1;
            const API_1_4_0: c_int = 10400;
            let name: Vec<_> = "renderdoc.dll\0".encode_utf16().collect();
            let mut module = ptr::null_mut();
            unsafe {
                ensure!(
                    GetModuleHandleExW(PIN_LOADED_MODULE, name.as_ptr(), &mut module) != 0,
                    "RenderDoc capture requested but renderdoc.dll is absent. Launch with renderdoccmd capture."
                );
                let entry = GetProcAddress(module, c"RENDERDOC_GetAPI".as_ptr());
                ensure!(
                    !entry.is_null(),
                    "injected RenderDoc lacks RENDERDOC_GetAPI"
                );
                let get_api: unsafe extern "C" fn(c_int, *mut *mut c_void) -> c_int =
                    std::mem::transmute(entry);
                let mut api = ptr::null_mut();
                ensure!(
                    get_api(API_1_4_0, &mut api) == 1,
                    "injected RenderDoc rejected application API 1.4.0"
                );
                Ok(Self(
                    NonNull::new(api.cast()).context("injected RenderDoc returned a null API")?,
                ))
            }
        }
        #[cfg(not(windows))]
        {
            anyhow::bail!("launcher-injected RenderDoc capture is currently supported on Windows")
        }
    }

    /// Begin on one known Vulkan target with an explicit output template.
    /// RenderDoc appends the frame suffix and writes the actual path on finish.
    /// Use the renderer thread and serialize with any other RenderDoc API use.
    pub fn begin<'a>(
        &self,
        target: CaptureTarget<'a>,
        template: &Path,
    ) -> Result<ActiveCapture<'a>> {
        ensure!(
            !template.as_os_str().is_empty() && template.file_stem().is_some(),
            "missing RenderDoc output filename"
        );
        let template =
            std::path::absolute(template).context("resolve RenderDoc output template")?;
        let template = CString::new(
            template
                .to_str()
                .context("RenderDoc output path must be UTF-8")?,
        )
        .context("RenderDoc output path contains a null byte")?;
        let guard = CAPTURE_LOCK.try_lock().map_err(|error| {
            anyhow::anyhow!("could not acquire RenderDoc capture lock: {error}")
        })?;
        // from_injected pins the module, so its function table outlives the
        // RenderDoc wrapper. The borrowed target still sets the safe lifetime.
        let api = unsafe { self.0.as_ref() };
        unsafe {
            ensure!((api.is_capturing)() == 0, "RenderDoc is already capturing");
            let previous = NonNull::new((api.get_path)().cast_mut())
                .context("RenderDoc did not return its current output template")?;
            let previous = CStr::from_ptr(previous.as_ptr()).to_owned();
            let first_index = (api.capture_count)();
            (api.set_path)(template.as_ptr());
            (api.start)(target.device.as_ptr(), target.window);
            if (api.is_capturing)() == 0 {
                (api.set_path)(previous.as_ptr());
                anyhow::bail!("RenderDoc did not start capture on the selected Vulkan target");
            }
            Ok(ActiveCapture {
                api,
                target,
                previous,
                first_index,
                active: true,
                _guard: guard,
            })
        }
    }

    /// Begin a capture spanning separately entered callbacks on the renderer thread.
    ///
    /// # Safety
    /// The caller must keep the RenderDoc-initialized Vulkan instance and its
    /// actual presentation HWND alive until the returned guard is finished or
    /// dropped. Finish or discard it before tearing either one down.
    pub unsafe fn begin_vulkan_frame(
        &self,
        instance: vk::Instance,
        window: NonNull<c_void>,
        template: &Path,
    ) -> Result<ActiveCapture<'static>> {
        let target = unsafe { CaptureTarget::from_vulkan_handle(instance, Some(window))? };
        self.begin(target, template)
    }
}

/// One active capture. On early return or unwind it discards without saving.
#[must_use]
pub struct ActiveCapture<'a> {
    api: &'a RawApi,
    target: CaptureTarget<'a>,
    previous: CString,
    first_index: u32,
    active: bool,
    _guard: MutexGuard<'a, ()>,
}

impl ActiveCapture<'_> {
    /// Finish and return the actual nonempty .rdc file reported by RenderDoc.
    pub fn finish(mut self) -> Result<PathBuf> {
        let result = unsafe { (self.api.end)(self.target.device.as_ptr(), self.target.window) };
        ensure!(result == 1, "RenderDoc failed to end and write the capture");
        self.restore_template();
        let count = unsafe { (self.api.capture_count)() };
        ensure!(
            self.first_index.checked_add(1) == Some(count),
            "RenderDoc did not report exactly one new capture"
        );
        let get_capture = self.api.get_capture;
        let mut length = 0;
        let found = unsafe {
            get_capture(
                self.first_index,
                ptr::null_mut(),
                &mut length,
                ptr::null_mut(),
            )
        };
        ensure!(
            found == 1 && length != 0,
            "RenderDoc did not return the saved capture path"
        );
        let mut path = vec![0u8; length as usize + 1];
        let found = unsafe {
            get_capture(
                self.first_index,
                path.as_mut_ptr().cast(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        ensure!(found == 1, "RenderDoc capture path lookup failed");
        let path = PathBuf::from(CStr::from_bytes_until_nul(&path)?.to_str()?);
        ensure!(
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("rdc")),
            "unexpected RenderDoc output path {}",
            path.display()
        );
        let metadata = std::fs::metadata(&path)
            .with_context(|| format!("inspect RenderDoc capture {}", path.display()))?;
        ensure!(
            metadata.is_file() && metadata.len() > 0,
            "empty RenderDoc capture {}",
            path.display()
        );
        Ok(path)
    }

    /// Discard the active capture without saving a .rdc file.
    pub fn abort(mut self) -> Result<()> {
        self.discard()
    }

    fn discard(&mut self) -> Result<()> {
        let result = unsafe { (self.api.discard)(self.target.device.as_ptr(), self.target.window) };
        self.restore_template();
        ensure!(
            result == 1,
            "RenderDoc failed to discard the active capture"
        );
        Ok(())
    }

    fn restore_template(&mut self) {
        self.active = false;
        unsafe { (self.api.set_path)(self.previous.as_ptr()) };
    }
}

impl Drop for ActiveCapture<'_> {
    fn drop(&mut self) {
        if self.active {
            if unsafe { (self.api.is_capturing)() } == 0 {
                self.restore_template();
            } else if let Err(error) = self.discard() {
                eprintln!("{error:#}");
            }
        }
    }
}
