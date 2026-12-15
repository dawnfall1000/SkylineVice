//! Windowed presentation. Title primaries are offscreen images at the title's
//! own extent (title config +0x114/+0x118); after the title frame is submitted
//! this owner scales the presented primary into an independent, resizable SDL
//! window swapchain with an aspect-preserving letterbox. Title-facing facts
//! (extent, slots, flip receipts) never see the window size.
use crate::startup_frame_output::{OFFSCREEN_PRESENTED_LAYOUT, present_timing};
use crate::vk_device::lock_renderer_pool;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, khr, vk};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const PRESENT_SLOTS: usize = 3;
const DEFAULT_INTERVAL_NS: u64 = 16_666_667;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WindowStyle {
    /// Decorated, resizable window; title primaries are offscreen and scaled.
    Windowed,
    /// Legacy: borderless window at the title extent; swapchain images are primaries.
    Borderless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WindowRequest {
    pub style: WindowStyle,
    pub size: Option<(u32, u32)>,
}

pub(crate) fn parse_style(value: Option<&str>) -> Result<WindowStyle> {
    match value.map(str::trim) {
        None | Some("") => Ok(WindowStyle::Windowed),
        Some(value) if value.eq_ignore_ascii_case("windowed") => Ok(WindowStyle::Windowed),
        Some(value) if value.eq_ignore_ascii_case("borderless") => Ok(WindowStyle::Borderless),
        Some(value) => bail!("SKYLINEVICE_WINDOW={value:?}: expected windowed or borderless"),
    }
}

/// `WxH` in SDL window coordinates, e.g. `1600x900`.
pub(crate) fn parse_size(value: &str) -> Result<(u32, u32)> {
    let value = value.trim();
    let (width, height) = value
        .split_once(['x', 'X'])
        .with_context(|| format!("SKYLINEVICE_WINDOW_SIZE={value:?}: expected WxH"))?;
    let width: u32 = width.trim().parse().context("window width")?;
    let height: u32 = height.trim().parse().context("window height")?;
    ensure!(
        (1..=16_384).contains(&width) && (1..=16_384).contains(&height),
        "SKYLINEVICE_WINDOW_SIZE={value:?} is outside 1..=16384"
    );
    Ok((width, height))
}

/// Environment selection; invalid values fall back to the default windowed mode.
pub(crate) fn window_request() -> WindowRequest {
    let style = std::env::var("SKYLINEVICE_WINDOW").ok();
    let style = parse_style(style.as_deref()).unwrap_or_else(|error| {
        eprintln!("SkylineVice window style ignored: {error:#}");
        WindowStyle::Windowed
    });
    let size = std::env::var("SKYLINEVICE_WINDOW_SIZE").ok().and_then(|value| {
        parse_size(&value)
            .map_err(|error| eprintln!("SkylineVice window size ignored: {error:#}"))
            .ok()
    });
    WindowRequest { style, size }
}

/// Largest 16:9 rectangle whose sides are at most half the work area's.
pub(crate) fn default_window_size(work_width: u32, work_height: u32) -> (u32, u32) {
    let max_width = u64::from(work_width / 2).max(16);
    let max_height = u64::from(work_height / 2).max(9);
    let (width, height) = if max_width * 9 <= max_height * 16 {
        (max_width, max_width * 9 / 16)
    } else {
        (max_height * 16 / 9, max_height)
    };
    (width.max(1) as u32, height.max(1) as u32)
}

/// Top-left position centring `size` in the work area; never left/above it.
pub(crate) fn centered_position(work: (i32, i32, u32, u32), size: (u32, u32)) -> (i32, i32) {
    let axis = |origin: i32, span: u32, length: u32| -> i32 {
        let slack = i64::from(span) - i64::from(length);
        (i64::from(origin) + slack.max(0) / 2) as i32
    };
    (axis(work.0, work.2, size.0), axis(work.1, work.3, size.1))
}

/// Aspect-preserving fit of `source` inside `target`, centred (letterbox or
/// pillarbox). Every visible side is at least one pixel.
pub(crate) fn letterbox(source: vk::Extent2D, target: vk::Extent2D) -> vk::Rect2D {
    let (sw, sh) = (u64::from(source.width.max(1)), u64::from(source.height.max(1)));
    let (tw, th) = (u64::from(target.width), u64::from(target.height));
    let (width, height) = if tw * sh <= th * sw {
        (tw, ((tw * sh + sw / 2) / sw).clamp(1, th.max(1)))
    } else {
        (((th * sw + sh / 2) / sh).clamp(1, tw.max(1)), th)
    };
    let (width, height) = (width.max(1).min(tw.max(1)), height.max(1).min(th.max(1)));
    vk::Rect2D {
        offset: vk::Offset2D {
            x: ((tw.saturating_sub(width)) / 2) as i32,
            y: ((th.saturating_sub(height)) / 2) as i32,
        },
        extent: vk::Extent2D {
            width: width as u32,
            height: height as u32,
        },
    }
}

static WINDOW_PIXELS: AtomicU64 = AtomicU64::new(0);

/// Called by the SDL main-thread pump; a minimized or empty window presents nothing.
pub(crate) fn publish_window_pixels(width: u32, height: u32, minimized: bool) {
    let packed = if minimized || width == 0 || height == 0 {
        0
    } else {
        (u64::from(width) << 32) | u64::from(height)
    };
    WINDOW_PIXELS.store(packed, Ordering::Release);
}

fn window_pixels() -> Option<vk::Extent2D> {
    let packed = WINDOW_PIXELS.load(Ordering::Acquire);
    (packed != 0).then(|| vk::Extent2D {
        width: (packed >> 32) as u32,
        height: packed as u32,
    })
}

/// Usage of the window swapchain images. We only blit into them (TRANSFER_DST), but overlay
/// layers that draw at vkQueuePresentKHR (frame-rate overlays, store overlays) bind them as
/// colour attachments; without the bit that is invalid usage in our device
/// (VUID-VkFramebufferCreateInfo-pAttachments-00877). COLOR_ATTACHMENT is the one usage every
/// surface supports (spec: VkSurfaceCapabilitiesKHR::supportedUsageFlags).
pub(crate) fn window_image_usage(supported: vk::ImageUsageFlags) -> vk::ImageUsageFlags {
    vk::ImageUsageFlags::TRANSFER_DST | (supported & vk::ImageUsageFlags::COLOR_ATTACHMENT)
}

/// Window present mode choice. Spec (VkPresentModeKHR): FIFO is the only mode
/// every surface must offer and it blocks on the vertical blank; FIFO_RELAXED
/// may tear when late; MAILBOX replaces the pending image without blocking the
/// producer; IMMEDIATE presents at once and may tear. The CPU pacer needs a
/// mode that does not quantise to the refresh, so non-FIFO modes are preferred.
pub(crate) fn choose_present_mode(
    available: &[vk::PresentModeKHR],
    forced: Option<vk::PresentModeKHR>,
) -> vk::PresentModeKHR {
    if let Some(mode) = forced {
        if available.contains(&mode) {
            return mode;
        }
    }
    [
        vk::PresentModeKHR::MAILBOX,
        vk::PresentModeKHR::IMMEDIATE,
        vk::PresentModeKHR::FIFO_RELAXED,
    ]
    .into_iter()
    .find(|mode| available.contains(mode))
    .unwrap_or(vk::PresentModeKHR::FIFO)
}

/// `SKYLINEVICE_PRESENT_MODE` value; `Err(())` for an unknown spelling.
pub(crate) fn parse_present_mode(value: Option<&str>) -> std::result::Result<Option<vk::PresentModeKHR>, ()> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("auto") => Ok(None),
        Some("fifo") => Ok(Some(vk::PresentModeKHR::FIFO)),
        Some("fifo_relaxed") => Ok(Some(vk::PresentModeKHR::FIFO_RELAXED)),
        Some("mailbox") => Ok(Some(vk::PresentModeKHR::MAILBOX)),
        Some("immediate") => Ok(Some(vk::PresentModeKHR::IMMEDIATE)),
        Some(_) => Err(()),
    }
}

/// True when the display refresh period divides the flip interval within 1%
/// (FIFO then lands every present on a vblank exactly interval apart).
/// An unknown refresh rate keeps the relative-timing behaviour.
pub(crate) fn refresh_divides_interval(refresh_hz: Option<f32>, interval_ns: u64) -> bool {
    let Some(hz) = refresh_hz.filter(|hz| hz.is_finite() && *hz > 1.0) else {
        return true;
    };
    let refresh_ns = 1e9 / f64::from(hz);
    let ratio = interval_ns as f64 / refresh_ns;
    ratio >= 0.99 && (ratio - ratio.round()).abs() <= 0.01 * ratio.round()
}

/// Absolute-deadline schedule on a caller-supplied nanosecond clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Schedule {
    interval_ns: u64,
    next_ns: Option<u64>,
}

impl Schedule {
    pub(crate) fn new(interval_ns: u64) -> Self {
        Self { interval_ns, next_ns: None }
    }

    /// Continue from now with a new interval.
    pub(crate) fn reset(&mut self, interval_ns: u64) {
        *self = Self::new(interval_ns);
    }

    /// Called right after a present returned at `now_ns`; returns the instant
    /// to wait until. Deadlines accumulate from the previous deadline; a stall
    /// of more than one interval past it resynchronises instead of bursting.
    pub(crate) fn next_deadline(&mut self, now_ns: u64) -> u64 {
        let target = match self.next_ns {
            Some(deadline) if now_ns <= deadline.saturating_add(self.interval_ns) => deadline,
            _ => now_ns.saturating_add(self.interval_ns),
        };
        self.next_ns = Some(target.saturating_add(self.interval_ns));
        target
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateWaitableTimerExW(
        attributes: *const core::ffi::c_void,
        name: *const u16,
        flags: u32,
        access: u32,
    ) -> isize;
    fn SetWaitableTimer(
        timer: isize,
        due: *const i64,
        period: i32,
        completion: *const core::ffi::c_void,
        argument: *const core::ffi::c_void,
        resume: i32,
    ) -> i32;
    fn WaitForSingleObject(handle: isize, milliseconds: u32) -> u32;
    fn CloseHandle(handle: isize) -> i32;
}

const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x2;
const TIMER_ALL_ACCESS: u32 = 0x001F_0003;
const SPIN_TAIL: Duration = Duration::from_millis(1);

/// CPU frame pacer: absolute schedule, high-resolution timer then a spin tail.
struct Pacer {
    epoch: Instant,
    schedule: Schedule,
    timer: isize,
}

impl Pacer {
    fn new() -> Self {
        // SAFETY: plain kernel32 call; a zero handle means unavailable.
        let timer = unsafe {
            CreateWaitableTimerExW(
                std::ptr::null(),
                std::ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        if timer == 0 {
            eprintln!("SkylineVice window pacer: high-resolution timer unavailable, using thread sleep");
        }
        Self { epoch: Instant::now(), schedule: Schedule::new(DEFAULT_INTERVAL_NS), timer }
    }

    fn set_interval(&mut self, interval_ns: u64) {
        self.schedule.reset(interval_ns);
    }

    /// Wait for the next frame deadline (call after the present returned).
    fn wait(&mut self) {
        let now = Instant::now();
        let now_ns = now.saturating_duration_since(self.epoch).as_nanos() as u64;
        let target = self.epoch + Duration::from_nanos(self.schedule.next_deadline(now_ns));
        self.wait_until(target);
    }

    fn wait_until(&self, target: Instant) {
        let coarse = target.checked_sub(SPIN_TAIL);
        if let Some(coarse) = coarse {
            let remaining = coarse.saturating_duration_since(Instant::now());
            if !remaining.is_zero() {
                self.sleep(remaining);
            }
        }
        while Instant::now() < target {
            std::hint::spin_loop();
        }
    }

    fn sleep(&self, duration: Duration) {
        if self.timer != 0 {
            // Negative due time is relative, in 100 ns units.
            let due = -((duration.as_nanos() / 100).max(1) as i64);
            // SAFETY: owned timer handle; no completion routine.
            let armed = unsafe {
                SetWaitableTimer(self.timer, &due, 0, std::ptr::null(), std::ptr::null(), 0)
            };
            if armed != 0 {
                unsafe { WaitForSingleObject(self.timer, 1000) };
                return;
            }
        }
        std::thread::sleep(duration);
    }
}

impl Drop for Pacer {
    fn drop(&mut self) {
        if self.timer != 0 {
            // SAFETY: handle created in `new` and owned here.
            unsafe { CloseHandle(self.timer) };
        }
    }
}

static MODE_OVERRIDE_LOGGED: AtomicBool = AtomicBool::new(false);

fn present_mode_override() -> Option<vk::PresentModeKHR> {
    let value = std::env::var("SKYLINEVICE_PRESENT_MODE").ok();
    match parse_present_mode(value.as_deref()) {
        Ok(mode) => mode,
        Err(()) => {
            if !MODE_OVERRIDE_LOGGED.swap(true, Ordering::Relaxed) {
                eprintln!(
                    "SkylineVice SKYLINEVICE_PRESENT_MODE={:?} unknown (fifo|fifo_relaxed|mailbox|immediate); using automatic choice",
                    value.unwrap_or_default()
                );
            }
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WindowPresent {
    Presented,
    Skipped(&'static str),
}

struct PresentSlot {
    acquired: vk::Semaphore,
    fence: vk::Fence,
    command: vk::CommandBuffer,
}

pub(crate) struct WindowPresenter {
    instance: ash::Instance,
    physical: vk::PhysicalDevice,
    device: Device,
    queue: vk::Queue,
    surfaces: khr::surface::Instance,
    swapchains: khr::swapchain::Device,
    surface: vk::SurfaceKHR,
    format: vk::SurfaceFormatKHR,
    alpha: vk::CompositeAlphaFlagsKHR,
    linear: bool,
    timing_stages: std::result::Result<vk::Flags, &'static str>,
    swapchain: vk::SwapchainKHR,
    extent: vk::Extent2D,
    /// Window pixel size the current swapchain was built for. Compared instead
    /// of `extent` so a surface that reports a different size cannot force a
    /// rebuild on every frame.
    built_for: vk::Extent2D,
    images: Vec<vk::Image>,
    rendered: Vec<vk::Semaphore>,
    pool: vk::CommandPool,
    slots: Vec<PresentSlot>,
    next_slot: usize,
    stale: bool,
    interval_ns: Option<u64>,
    clock: Option<present_timing::RelativeTiming>,
    logged_skips: u32,
    /// SDL display refresh rate at creation (None when SDL could not tell).
    refresh_hz: Option<f32>,
    present_mode: vk::PresentModeKHR,
    /// True: FIFO + relative present timing; false: CPU absolute-deadline pacer.
    use_relative: bool,
    pacer: Pacer,
}

impl WindowPresenter {
    /// # Safety
    /// Handles must be live and belong to `device`; `surface` must outlive this
    /// owner and the caller must hold the renderer queue lock (the initial
    /// swapchain is created here without taking it).
    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn new(
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        queue: vk::Queue,
        queue_family: u32,
        surfaces: &khr::surface::Instance,
        swapchains: &khr::swapchain::Device,
        surface: vk::SurfaceKHR,
        source_format: vk::Format,
        timing_stages: std::result::Result<vk::Flags, &'static str>,
        initial: vk::Extent2D,
        refresh_hz: Option<f32>,
    ) -> Result<Self> {
        let formats = unsafe { surfaces.get_physical_device_surface_formats(physical, surface)? };
        // UNORM only: the title writes display-encoded bytes, a blit must not re-encode them.
        let format = [source_format, vk::Format::B8G8R8A8_UNORM, vk::Format::R8G8B8A8_UNORM]
            .into_iter()
            .find_map(|wanted| {
                formats.iter().copied().find(|available| {
                    available.format == wanted
                        && available.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
                })
            })
            .context("the SDL surface offers no UNORM sRGB-nonlinear format for the window blit")?;
        let features = |format| unsafe {
            instance
                .get_physical_device_format_properties(physical, format)
                .optimal_tiling_features
        };
        ensure!(
            features(source_format).contains(vk::FormatFeatureFlags::BLIT_SRC)
                && features(format.format)
                    .contains(vk::FormatFeatureFlags::BLIT_DST | vk::FormatFeatureFlags::TRANSFER_DST),
            "window blit needs BLIT_SRC on {source_format:?} and BLIT_DST on {:?} (use SKYLINEVICE_WINDOW=borderless)",
            format.format
        );
        let linear = features(source_format)
            .contains(vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR);
        let caps = unsafe { surfaces.get_physical_device_surface_capabilities(physical, surface)? };
        ensure!(
            caps.supported_usage_flags.contains(vk::ImageUsageFlags::TRANSFER_DST),
            "the SDL surface does not support TRANSFER_DST swapchain images (use SKYLINEVICE_WINDOW=borderless)"
        );
        let alpha = [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::INHERIT,
        ]
        .into_iter()
        .find(|flags| caps.supported_composite_alpha.contains(*flags))
        .context("the SDL surface has no supported alpha mode")?;
        let mut presenter = Self {
            instance: instance.clone(),
            physical,
            device: device.clone(),
            queue,
            surfaces: surfaces.clone(),
            swapchains: swapchains.clone(),
            surface,
            format,
            alpha,
            linear,
            timing_stages,
            swapchain: vk::SwapchainKHR::null(),
            extent: vk::Extent2D::default(),
            built_for: vk::Extent2D::default(),
            images: Vec::new(),
            rendered: Vec::new(),
            pool: vk::CommandPool::null(),
            slots: Vec::with_capacity(PRESENT_SLOTS),
            next_slot: 0,
            stale: false,
            interval_ns: None,
            clock: None,
            logged_skips: 0,
            refresh_hz,
            present_mode: vk::PresentModeKHR::FIFO,
            use_relative: false,
            pacer: Pacer::new(),
        };
        let built = (|| -> Result<()> {
            unsafe {
                presenter.pool = device.create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(queue_family)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )?;
                let commands = device.allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(presenter.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(PRESENT_SLOTS as u32),
                )?;
                for command in commands {
                    let acquired = device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
                    let fence = device
                        .create_fence(
                            &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                            None,
                        )
                        .inspect_err(|_| device.destroy_semaphore(acquired, None))?;
                    presenter.slots.push(PresentSlot { acquired, fence, command });
                }
                presenter.rebuild(initial)?;
            }
            Ok(())
        })();
        if let Err(error) = built {
            unsafe { presenter.destroy() };
            return Err(error);
        }
        Ok(presenter)
    }

    /// Whether the relative present-timing clock (FIFO) paces this swapchain
    /// for `interval_ns`; otherwise the CPU absolute-deadline pacer does.
    fn wants_relative(&self, interval_ns: u64) -> bool {
        self.present_mode == vk::PresentModeKHR::FIFO
            && self.timing_stages.is_ok()
            && refresh_divides_interval(self.refresh_hz, interval_ns)
    }

    /// Log text for the active pacing method.
    pub(crate) fn pacing_label(&self) -> String {
        if self.use_relative {
            "FIFO relative presentation timing".to_string()
        } else {
            format!("CPU absolute-deadline pacer on {:?}", self.present_mode)
        }
    }

    /// Retail flip pacing for the window swapchain; re-armed after every rebuild.
    /// Continues from now with the new interval.
    pub(crate) fn set_flip_interval(&mut self, interval_ns: u64) -> Result<()> {
        self.interval_ns = Some(interval_ns);
        self.pacer.set_interval(interval_ns);
        self.clock = None;
        self.use_relative = self.wants_relative(interval_ns);
        if self.use_relative && self.swapchain != vk::SwapchainKHR::null() {
            let stages = self
                .timing_stages
                .map_err(|reason| anyhow::anyhow!("native flip pacing unavailable: {reason}"))?;
            self.clock = Some(unsafe {
                present_timing::relative_timing(&self.instance, &self.device, self.swapchain, stages)?
            });
        }
        Ok(())
    }

    /// (Re)create the window swapchain at the surface's current extent.
    /// Returns false while the surface has no area (minimized).
    ///
    /// # Safety
    /// Hold the renderer queue lock. Title targets are not touched.
    unsafe fn rebuild(&mut self, pixels: vk::Extent2D) -> Result<bool> {
        let caps = unsafe {
            self.surfaces
                .get_physical_device_surface_capabilities(self.physical, self.surface)?
        };
        let extent = if caps.current_extent.width != u32::MAX {
            caps.current_extent
        } else {
            vk::Extent2D {
                width: pixels.width.clamp(caps.min_image_extent.width, caps.max_image_extent.width),
                height: pixels
                    .height
                    .clamp(caps.min_image_extent.height, caps.max_image_extent.height),
            }
        };
        if extent.width == 0 || extent.height == 0 {
            return Ok(false);
        }
        let old = self.swapchain;
        if old != vk::SwapchainKHR::null() {
            // Retire every blit/present that references the old images and semaphores.
            unsafe {
                self.device.queue_wait_idle(self.queue).context("idle queue before window swapchain rebuild")?;
                let fences: Vec<_> = self.slots.iter().map(|slot| slot.fence).collect();
                self.device.wait_for_fences(&fences, true, 1_000_000_000)
                    .context("retire window present slots")?;
            }
        }
        let max = if caps.max_image_count == 0 { u32::MAX } else { caps.max_image_count };
        let modes = unsafe {
            self.surfaces
                .get_physical_device_surface_present_modes(self.physical, self.surface)?
        };
        let mode = choose_present_mode(&modes, present_mode_override());
        self.present_mode = mode;
        // MAILBOX keeps a spare image so acquire does not wait on the compositor.
        let wanted = if mode == vk::PresentModeKHR::MAILBOX { 3 } else { 2 };
        let count = (caps.min_image_count + 1).max(wanted).min(max);
        eprintln!(
            "SkylineVice window present mode {mode:?} (available {modes:?}), display refresh {}",
            self.refresh_hz.map_or("unknown".to_string(), |hz| format!("{hz} Hz"))
        );
        let timing = self.timing_stages.is_ok();
        let info = vk::SwapchainCreateInfoKHR::default()
            .flags(if timing {
                present_timing::SWAPCHAIN_FLAG
            } else {
                vk::SwapchainCreateFlagsKHR::empty()
            })
            .surface(self.surface)
            .min_image_count(count)
            .image_format(self.format.format)
            .image_color_space(self.format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(window_image_usage(caps.supported_usage_flags))
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(self.alpha)
            .present_mode(mode)
            .clipped(true)
            .old_swapchain(old);
        let created = unsafe { self.swapchains.create_swapchain(&info, None) };
        unsafe {
            if old != vk::SwapchainKHR::null() {
                // Retired either way: a failed create with oldSwapchain also retires it.
                self.swapchains.destroy_swapchain(old, None);
                self.swapchain = vk::SwapchainKHR::null();
            }
            for semaphore in self.rendered.drain(..) {
                self.device.destroy_semaphore(semaphore, None);
            }
        }
        self.images.clear();
        self.swapchain = created.context("create window swapchain")?;
        self.images = unsafe { self.swapchains.get_swapchain_images(self.swapchain)? };
        for _ in &self.images {
            self.rendered.push(unsafe {
                self.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?
            });
        }
        self.extent = extent;
        self.built_for = pixels;
        self.stale = false;
        self.clock = None;
        self.use_relative = self.interval_ns.is_some_and(|ns| self.wants_relative(ns));
        if let (true, Ok(stages)) = (self.use_relative, self.timing_stages) {
            match unsafe {
                present_timing::relative_timing(&self.instance, &self.device, self.swapchain, stages)
            } {
                Ok(clock) => self.clock = Some(clock),
                Err(error) => eprintln!("SkylineVice window pacing not re-armed: {error:#}"),
            }
        }
        eprintln!(
            "SkylineVice window swapchain {}x{}, {} images, {:?} (window {}x{})",
            extent.width,
            extent.height,
            self.images.len(),
            self.format.format,
            pixels.width,
            pixels.height,
        );
        Ok(true)
    }

    fn pace_after_present(&mut self) {
        if !self.use_relative && self.interval_ns.is_some() {
            self.pacer.wait();
        }
    }

    fn skip(&mut self, reason: &'static str, pace: bool) -> WindowPresent {
        if self.logged_skips < 8 {
            self.logged_skips += 1;
            eprintln!("SkylineVice window present skipped: {reason}");
        }
        if pace {
            // Keep the title near its flip cadence while nothing is visible;
            // same schedule as presented frames so it stays continuous.
            self.pacer.wait();
        }
        WindowPresent::Skipped(reason)
    }

    /// Scale the title's presented primary into the window.
    ///
    /// # Safety
    /// Do not hold the renderer queue lock. `source` is a title primary at
    /// `source_extent` whose final title submission is already queued and
    /// transitions it to OFFSCREEN_PRESENTED_LAYOUT with its writes visible to
    /// transfer reads. The next title write to it must be queued after this call.
    pub(crate) unsafe fn present(
        &mut self,
        source: vk::Image,
        source_extent: vk::Extent2D,
    ) -> Result<WindowPresent> {
        let Some(pixels) = window_pixels() else {
            return Ok(self.skip("window minimized", true));
        };
        if self.swapchain == vk::SwapchainKHR::null() || self.stale || pixels != self.built_for {
            let _queue = lock_renderer_pool()?;
            if !unsafe { self.rebuild(pixels)? } {
                drop(_queue);
                return Ok(self.skip("window surface has no area", true));
            }
        }
        let index = self.next_slot;
        let (fence, acquired_semaphore, command) = {
            let slot = &self.slots[index];
            (slot.fence, slot.acquired, slot.command)
        };
        match unsafe { self.device.wait_for_fences(&[fence], true, 2_000_000_000) } {
            Ok(()) => {}
            Err(vk::Result::TIMEOUT) => return Ok(self.skip("window present slot busy", false)),
            Err(error) => {
                sv_vkcore::vk_diag::note_result(error);
                return Err(error).context("wait window present slot");
            }
        }
        // FIFO back-pressure: block here, without the queue lock, like the
        // legacy primary acquire did at frame start.
        let acquired = unsafe {
            self.swapchains.acquire_next_image(
                self.swapchain,
                1_000_000_000,
                acquired_semaphore,
                vk::Fence::null(),
            )
        };
        let image_index = match acquired {
            Ok((image_index, suboptimal)) => {
                self.stale |= suboptimal;
                image_index
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.stale = true;
                return Ok(self.skip("window swapchain out of date", false));
            }
            Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => {
                return Ok(self.skip("window acquire timed out", false));
            }
            Err(error) => {
                sv_vkcore::vk_diag::note_result(error);
                self.stale = true;
                return Err(error).context("acquire window image");
            }
        };
        let target = *self
            .images
            .get(image_index as usize)
            .context("window image index outside the swapchain")?;
        let rendered = self.rendered[image_index as usize];
        let recorded = unsafe { self.record(command, source, source_extent, target) };
        let submitted = recorded.and_then(|()| {
            let queue = lock_renderer_pool()?;
            unsafe {
                self.device.reset_fences(&[fence]).context("reset window present fence")?;
                let waits = [acquired_semaphore];
                let stages = [vk::PipelineStageFlags::TRANSFER];
                let commands = [command];
                let signals = [rendered];
                let submit = self.device.queue_submit(
                    self.queue,
                    &[vk::SubmitInfo::default()
                        .wait_semaphores(&waits)
                        .wait_dst_stage_mask(&stages)
                        .command_buffers(&commands)
                        .signal_semaphores(&signals)],
                    fence,
                );
                if let Err(error) = submit {
                    sv_vkcore::vk_diag::note_result(error);
                    // Keep the slot reusable: the fence must be signalled for the next wait.
                    let _ = self.device.queue_submit(self.queue, &[], fence);
                    return Err(error).context("submit window blit");
                }
                let swapchains = [self.swapchain];
                let indices = [image_index];
                let mut info = vk::PresentInfoKHR::default()
                    .wait_semaphores(&signals)
                    .swapchains(&swapchains)
                    .image_indices(&indices);
                let timing = self
                    .clock
                    .filter(|_| self.use_relative)
                    .zip(self.interval_ns)
                    .map(|(clock, ns)| present_timing::TimingInfo::relative(clock, ns));
                let mut timings = timing.as_ref().map(present_timing::PresentTimings::single);
                if let Some(timings) = &mut timings {
                    info = info.push_next(timings);
                }
                let result = self.swapchains.queue_present(self.queue, &info);
                sv_vkcore::vk_diag::note(&result);
                drop(queue);
                Ok(result)
            }
        });
        self.next_slot = (index + 1) % self.slots.len();
        match submitted {
            Ok(Ok(false)) => {
                self.pace_after_present();
                Ok(WindowPresent::Presented)
            }
            Ok(Ok(true)) => {
                self.stale = true;
                self.pace_after_present();
                Ok(WindowPresent::Presented)
            }
            Ok(Err(vk::Result::ERROR_OUT_OF_DATE_KHR)) => {
                self.stale = true;
                Ok(self.skip("window present out of date", false))
            }
            Ok(Err(error)) => {
                self.stale = true;
                Err(error).context("present window image")
            }
            Err(error) => {
                // The acquired image was never presented and the acquire
                // semaphore may hold a pending signal: replace it and rebuild.
                self.stale = true;
                unsafe {
                    let replacement =
                        self.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
                    let _queue = lock_renderer_pool()?;
                    let _ = self.device.queue_wait_idle(self.queue);
                    let old = std::mem::replace(&mut self.slots[index].acquired, replacement);
                    self.device.destroy_semaphore(old, None);
                }
                Err(error)
            }
        }
    }

    unsafe fn record(
        &self,
        command: vk::CommandBuffer,
        source: vk::Image,
        source_extent: vk::Extent2D,
        target: vk::Image,
    ) -> Result<()> {
        let device = &self.device;
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        let layers = vk::ImageSubresourceLayers::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .layer_count(1);
        let barrier = vk::ImageMemoryBarrier2::default()
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(target)
            .subresource_range(range);
        // Chained with the acquire semaphore wait at the TRANSFER stage.
        let to_dst = barrier
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL);
        let after_clear = barrier
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL);
        let to_present = barrier
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::NONE)
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(vk::ImageLayout::PRESENT_SRC_KHR);
        let rect = letterbox(source_extent, self.extent);
        let full = rect.extent == self.extent;
        let filter = if self.linear && rect.extent != source_extent {
            vk::Filter::LINEAR
        } else {
            vk::Filter::NEAREST
        };
        let corner = |x: u32, y: u32| vk::Offset3D { x: x as i32, y: y as i32, z: 0 };
        let region = vk::ImageBlit2::default()
            .src_subresource(layers)
            .src_offsets([
                corner(0, 0),
                vk::Offset3D { z: 1, ..corner(source_extent.width, source_extent.height) },
            ])
            .dst_subresource(layers)
            .dst_offsets([
                vk::Offset3D { x: rect.offset.x, y: rect.offset.y, z: 0 },
                vk::Offset3D {
                    x: rect.offset.x + rect.extent.width as i32,
                    y: rect.offset.y + rect.extent.height as i32,
                    z: 1,
                },
            ]);
        unsafe {
            device
                .reset_command_buffer(command, vk::CommandBufferResetFlags::empty())
                .context("reset window blit command buffer")?;
            device
                .begin_command_buffer(
                    command,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .context("begin window blit command buffer")?;
            sv_vkcore::vk_diag::mark(
                command,
                sv_vkcore::vk_diag::Crumb {
                    label: "window present blit",
                    va: 0,
                    invocation: 0,
                    frame_generation: 0,
                    phase: sv_vkcore::vk_diag::Phase::Present,
                },
            );
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&[to_dst]),
            );
            if !full {
                device.cmd_clear_color_image(
                    command,
                    target,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &vk::ClearColorValue { float32: [0.0, 0.0, 0.0, 1.0] },
                    &[range],
                );
                device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().image_memory_barriers(&[after_clear]),
                );
            }
            let regions = [region];
            device.cmd_blit_image2(
                command,
                &vk::BlitImageInfo2::default()
                    .src_image(source)
                    .src_image_layout(OFFSCREEN_PRESENTED_LAYOUT)
                    .dst_image(target)
                    .dst_image_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .regions(&regions)
                    .filter(filter),
            );
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&[to_present]),
            );
            device
                .end_command_buffer(command)
                .context("end window blit command buffer")?;
        }
        Ok(())
    }

    /// # Safety
    /// The queue must be idle with respect to this owner's submissions and presents.
    pub(crate) unsafe fn destroy(&mut self) {
        unsafe {
            for slot in self.slots.drain(..) {
                self.device.destroy_semaphore(slot.acquired, None);
                self.device.destroy_fence(slot.fence, None);
            }
            for semaphore in self.rendered.drain(..) {
                self.device.destroy_semaphore(semaphore, None);
            }
            if self.pool != vk::CommandPool::null() {
                self.device.destroy_command_pool(self.pool, None);
                self.pool = vk::CommandPool::null();
            }
            if self.swapchain != vk::SwapchainKHR::null() {
                self.swapchains.destroy_swapchain(self.swapchain, None);
                self.swapchain = vk::SwapchainKHR::null();
            }
        }
        self.images.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent(width: u32, height: u32) -> vk::Extent2D {
        vk::Extent2D { width, height }
    }

    #[test]
    fn window_image_usage_adds_colour_attachment_when_supported() {
        use vk::ImageUsageFlags as U;
        assert_eq!(window_image_usage(U::TRANSFER_DST | U::COLOR_ATTACHMENT | U::STORAGE), U::TRANSFER_DST | U::COLOR_ATTACHMENT);
        assert_eq!(window_image_usage(U::TRANSFER_DST), U::TRANSFER_DST);
    }

    #[test]
    fn present_mode_choice_and_override() {
        use vk::PresentModeKHR as M;
        assert_eq!(choose_present_mode(&[M::FIFO, M::MAILBOX, M::IMMEDIATE], None), M::MAILBOX);
        assert_eq!(choose_present_mode(&[M::FIFO, M::IMMEDIATE, M::FIFO_RELAXED], None), M::IMMEDIATE);
        assert_eq!(choose_present_mode(&[M::FIFO, M::FIFO_RELAXED], None), M::FIFO_RELAXED);
        assert_eq!(choose_present_mode(&[M::FIFO], None), M::FIFO);
        assert_eq!(choose_present_mode(&[M::FIFO, M::MAILBOX], Some(M::FIFO)), M::FIFO);
        assert_eq!(choose_present_mode(&[M::FIFO], Some(M::MAILBOX)), M::FIFO);
        assert_eq!(parse_present_mode(Some("Mailbox")), Ok(Some(M::MAILBOX)));
        assert_eq!(parse_present_mode(Some("fifo_relaxed")), Ok(Some(M::FIFO_RELAXED)));
        assert_eq!(parse_present_mode(None), Ok(None));
        assert_eq!(parse_present_mode(Some("auto")), Ok(None));
        assert_eq!(parse_present_mode(Some("bogus")), Err(()));
    }

    #[test]
    fn refresh_divides_interval_predicate() {
        assert!(refresh_divides_interval(Some(60.0), 33_333_000));
        assert!(!refresh_divides_interval(Some(164.0), 33_333_000));
        assert!(refresh_divides_interval(Some(120.0), 33_333_000));
        assert!(!refresh_divides_interval(Some(144.0), 33_333_000));
        assert!(refresh_divides_interval(Some(59.94), 33_333_000));
        assert!(refresh_divides_interval(None, 33_333_000));
    }

    #[test]
    fn schedule_steady_state_is_exact_multiples() {
        let i = 33_333_000;
        let mut s = Schedule::new(i);
        let first = s.next_deadline(1_000);
        assert_eq!(first, 1_000 + i);
        let mut now = first;
        for k in 1..100u64 {
            // present returns slightly after the previous deadline each frame
            now += 2_000_000;
            let d = s.next_deadline(now);
            assert_eq!(d, first + k * i);
            now = d;
        }
    }

    #[test]
    fn schedule_late_frame_does_not_shift_later_deadlines() {
        let i = 33_333_000;
        let mut s = Schedule::new(i);
        let d0 = s.next_deadline(0);
        let d1 = s.next_deadline(d0 + 10_000_000);
        assert_eq!(d1, d0 + i);
        // frame 2 returns 20 ms late (< one interval): no wait, no shift
        let d2 = s.next_deadline(d1 + 20_000_000);
        assert_eq!(d2, d0 + 2 * i);
        let d3 = s.next_deadline(d2 + 1_000_000);
        assert_eq!(d3, d0 + 3 * i);
    }

    #[test]
    fn schedule_stall_resynchronises() {
        let i = 33_333_000;
        let mut s = Schedule::new(i);
        let d0 = s.next_deadline(0);
        let d1 = s.next_deadline(d0);
        let stalled = d1 + 2 * i + 1; // more than one interval past the pending deadline (d1 + i)
        assert_eq!(s.next_deadline(stalled), stalled + i);
        let mut s = Schedule::new(i);
        s.next_deadline(0);
        s.reset(16_000_000);
        assert_eq!(s.next_deadline(5), 5 + 16_000_000);
    }

    #[test]
    fn window_default_size_is_half_work_area_16_9() {
        assert_eq!(default_window_size(3840, 2160), (1920, 1080));
        assert_eq!(default_window_size(3840, 2100), (1866, 1050));
        assert_eq!(default_window_size(2560, 1400), (1244, 700));
        assert_eq!(default_window_size(1920, 1040), (924, 520));
        assert_eq!(default_window_size(5120, 1440), (1280, 720));
        assert_eq!(default_window_size(1366, 728), (647, 364));
        assert_eq!(default_window_size(0, 0), (16, 9));
    }

    #[test]
    fn window_centered_position_stays_in_work_area() {
        assert_eq!(centered_position((0, 0, 3840, 2100), (1866, 1050)), (987, 525));
        assert_eq!(centered_position((-1920, 40, 1920, 1040), (924, 520)), (-1422, 300));
        assert_eq!(centered_position((0, 0, 800, 600), (1920, 1080)), (0, 0));
    }

    #[test]
    fn window_env_parsing() {
        assert_eq!(parse_style(None).unwrap(), WindowStyle::Windowed);
        assert_eq!(parse_style(Some("Borderless")).unwrap(), WindowStyle::Borderless);
        assert_eq!(parse_style(Some(" windowed ")).unwrap(), WindowStyle::Windowed);
        assert!(parse_style(Some("fullscreen")).is_err());
        assert_eq!(parse_size("1600x900").unwrap(), (1600, 900));
        assert_eq!(parse_size(" 1280 X 720 ").unwrap(), (1280, 720));
        assert!(parse_size("1600").is_err());
        assert!(parse_size("0x900").is_err());
        assert!(parse_size("99999x900").is_err());
    }

    #[test]
    fn window_letterbox_preserves_aspect() {
        let title = extent(3840, 2160);
        let full = letterbox(title, extent(1920, 1080));
        assert_eq!((full.offset.x, full.offset.y, full.extent), (0, 0, extent(1920, 1080)));
        let tall = letterbox(title, extent(1920, 1200));
        assert_eq!((tall.offset.x, tall.offset.y, tall.extent), (0, 60, extent(1920, 1080)));
        let wide = letterbox(title, extent(2560, 1080));
        assert_eq!((wide.offset.x, wide.offset.y, wide.extent), (320, 0, extent(1920, 1080)));
        let odd = letterbox(title, extent(1000, 1080));
        assert_eq!((odd.offset.x, odd.offset.y, odd.extent), (0, 258, extent(1000, 563)));
        let sliver = letterbox(title, extent(1, 1000));
        assert_eq!(sliver.extent, extent(1, 1));
        assert!(sliver.offset.y >= 0 && sliver.offset.y as u32 + 1 <= 1000);
        let same = letterbox(extent(1920, 1080), extent(3840, 2160));
        assert_eq!((same.offset.x, same.offset.y, same.extent), (0, 0, extent(3840, 2160)));
    }

    #[test]
    fn window_pixels_publication() {
        publish_window_pixels(1920, 1080, false);
        assert_eq!(window_pixels(), Some(extent(1920, 1080)));
        publish_window_pixels(1920, 1080, true);
        assert_eq!(window_pixels(), None);
        publish_window_pixels(0, 1080, false);
        assert_eq!(window_pixels(), None);
    }
}
