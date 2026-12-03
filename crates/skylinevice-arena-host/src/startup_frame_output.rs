pub(crate) use sv_frame::output_receipt::{AcquiredOutput, PresentResult};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use anyhow::{Context, Result, ensure};
use ash::{Device, khr, vk};

use crate::startup_frame_commands::{FrameCommands, FrameGeneration, SubmittedFrame};

const FRAME_SLOTS: usize = 3;
static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);

// VK_EXT_present_timing revision 3 from the Khronos registry.
// https://docs.vulkan.org/refpages/latest/refpages/source/VK_EXT_present_timing.html
// Keep this ABI subset local until the pinned ash exposes it.
pub(crate) mod present_timing {
    use super::*;

    pub(super) const AT_RELATIVE_TIME: vk::Flags = 0x1;
    const FIRST_PIXEL_OUT: vk::Flags = 0x4;
    const FIRST_PIXEL_VISIBLE: vk::Flags = 0x8;
    pub(crate) const SWAPCHAIN_FLAG: vk::SwapchainCreateFlagsKHR =
        vk::SwapchainCreateFlagsKHR::from_raw(0x200);
    const STAGE_LOCAL: i32 = 1_000_208_000;

    #[repr(C)]
    pub(crate) struct Features {
        s_type: vk::StructureType,
        p_next: *mut c_void,
        pub present_timing: vk::Bool32,
        pub absolute_time: vk::Bool32,
        pub relative_time: vk::Bool32,
    }

    impl Default for Features {
        fn default() -> Self {
            Self {
                s_type: vk::StructureType::from_raw(1_000_208_000),
                p_next: null_mut(),
                present_timing: vk::FALSE,
                absolute_time: vk::FALSE,
                relative_time: vk::FALSE,
            }
        }
    }

    unsafe impl vk::ExtendsPhysicalDeviceFeatures2 for Features {}
    unsafe impl vk::ExtendsDeviceCreateInfo for Features {}

    #[repr(C)]
    pub(crate) struct SurfaceCapabilities {
        s_type: vk::StructureType,
        p_next: *mut c_void,
        pub present_timing: vk::Bool32,
        pub absolute_time: vk::Bool32,
        pub relative_time: vk::Bool32,
        pub stages: vk::Flags,
    }

    impl Default for SurfaceCapabilities {
        fn default() -> Self {
            Self {
                s_type: vk::StructureType::from_raw(1_000_208_008),
                p_next: null_mut(),
                present_timing: vk::FALSE,
                absolute_time: vk::FALSE,
                relative_time: vk::FALSE,
                stages: 0,
            }
        }
    }

    unsafe impl vk::ExtendsSurfaceCapabilities2KHR for SurfaceCapabilities {}

    #[repr(C)]
    struct TimeDomains {
        s_type: vk::StructureType,
        p_next: *mut c_void,
        count: u32,
        domains: *mut i32,
        ids: *mut u64,
    }

    #[derive(Clone, Copy)]
    pub(crate) struct RelativeTiming {
        pub(super) domain_id: u64,
        pub(super) stage: vk::Flags,
    }

    /// The extension and relative-time feature must be enabled for this
    /// device and the swapchain must have been created with SWAPCHAIN_FLAG.
    pub(crate) unsafe fn relative_timing(
        instance: &ash::Instance,
        device: &Device,
        swapchain: vk::SwapchainKHR,
        stages: vk::Flags,
    ) -> Result<RelativeTiming> {
        type Query = unsafe extern "system" fn(
            vk::Device, vk::SwapchainKHR, *mut TimeDomains, *mut u64,
        ) -> vk::Result;
        let query = unsafe {
            instance.get_device_proc_addr(
                device.handle(),
                c"vkGetSwapchainTimeDomainPropertiesEXT".as_ptr(),
            )
        }
        .context("VK_EXT_present_timing has no swapchain time-domain entry point")?;
        // The proc address comes from the enabled extension on this device.
        let query: Query = unsafe { std::mem::transmute(query) };
        let mut properties = TimeDomains {
            s_type: vk::StructureType::from_raw(1_000_208_002),
            p_next: null_mut(),
            count: 0,
            domains: null_mut(),
            ids: null_mut(),
        };
        unsafe { query(device.handle(), swapchain, &mut properties, null_mut()) }
            .result().context("count Vulkan swapchain time domains")?;
        ensure!(properties.count > 0, "Vulkan swapchain reported no time domains");
        let mut domains = vec![0; properties.count as usize];
        let mut ids = vec![0; domains.len()];
        properties.domains = domains.as_mut_ptr();
        properties.ids = ids.as_mut_ptr();
        unsafe { query(device.handle(), swapchain, &mut properties, null_mut()) }
            .result().context("query Vulkan swapchain time domains")?;
        let stage = if stages & FIRST_PIXEL_VISIBLE == 0 && stages & FIRST_PIXEL_OUT != 0 {
            // Win32 NVIDIA 621.40 advertises first-pixel-out timestamps.
            FIRST_PIXEL_OUT
        } else {
            FIRST_PIXEL_VISIBLE
        };
        let domain_id = domains.into_iter().zip(ids).take(properties.count as usize)
            .find_map(|(domain, id)| (domain == STAGE_LOCAL).then_some(id))
            .context("Vulkan swapchain reported no present-stage-local time domain")?;
        Ok(RelativeTiming { domain_id, stage })
    }

    #[repr(C)]
    pub(super) struct TimingInfo {
        s_type: vk::StructureType,
        p_next: *const c_void,
        flags: vk::Flags,
        target_time: u64,
        domain_id: u64,
        stage_queries: vk::Flags,
        target_stage: vk::Flags,
    }

    impl TimingInfo {
        pub(super) fn relative(clock: RelativeTiming, interval_ns: u64) -> Self {
            Self {
                s_type: vk::StructureType::from_raw(1_000_208_004),
                p_next: null(),
                flags: AT_RELATIVE_TIME,
                target_time: interval_ns,
                domain_id: clock.domain_id,
                stage_queries: 0,
                target_stage: clock.stage,
            }
        }
    }

    #[repr(C)]
    pub(super) struct PresentTimings<'a> {
        s_type: vk::StructureType,
        p_next: *const c_void,
        count: u32,
        info: &'a TimingInfo,
    }

    impl<'a> PresentTimings<'a> {
        pub(super) fn single(info: &'a TimingInfo) -> Self {
            Self {
                s_type: vk::StructureType::from_raw(1_000_208_003),
                p_next: null(),
                count: 1,
                info,
            }
        }
    }

    unsafe impl vk::ExtendsPresentInfoKHR for PresentTimings<'_> {}
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PresentCompletion {
    Reacquire,
    Maintenance1,
}

pub(crate) struct OutputGeneration {
    pub swapchain: vk::SwapchainKHR,
    pub image_count: usize,
    pub title_slot_count: u32,
    pub generation: u64,
    pub present_completion: PresentCompletion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AcquireResult {
    Acquired(AcquiredOutput),
    Busy,
    NotReady,
    Timeout,
    Recreate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Retirement {
    Pending,
    PresentationProofRequired,
    Ready,
}

#[derive(Default)]
struct AcquireSlot {
    available: vk::Semaphore,
    acquire_fence: vk::Fence,
    present_fence: vk::Fence,
    acquire_pending: bool,
    present_pending: bool,
    rendering: Option<SubmittedFrame>,
}

struct PresentationImage {
    rendered: vk::Semaphore,
    presented: bool,
}

struct Lease {
    acquired: AcquiredOutput,
    submitted: bool,
}

/// WSI synchronization for one existing swapchain generation.
#[must_use]
pub(crate) struct FrameOutput {
    owner: u64,
    device: Device,
    loader: khr::swapchain::Device,
    queue: vk::Queue,
    config: OutputGeneration,
    slots: [AcquireSlot; FRAME_SLOTS],
    images: Vec<PresentationImage>,
    active: Option<Lease>,
    closed: bool,
    external_presentation: bool,
    pacing: Option<(present_timing::RelativeTiming, u64)>,
}

impl FrameOutput {
    pub(crate) fn can_destroy(&self) -> bool {
        self.active.is_none()
            && !self.external_presentation
            && self.slots.iter().all(|slot| {
                !slot.acquire_pending && !slot.present_pending && slot.rendering.is_none()
            })
    }

    /// # Safety
    /// All handles must be live and belong to this device. Provide the actual
    /// image count and an existing graphics queue capable of presenting this
    /// swapchain. Every FrameCommands used here must belong to that same queue
    /// and device. Keep them, the device and the swapchain alive until retirement.
    /// This owner must control all acquires and presentation of this generation.
    /// Maintenance1 requires the enabled feature and extension.
    pub(crate) unsafe fn new(
        device: &Device,
        loader: &khr::swapchain::Device,
        queue: vk::Queue,
        config: OutputGeneration,
    ) -> Result<Self> {
        ensure!(queue != vk::Queue::null(), "missing output queue");
        ensure!(
            config.swapchain != vk::SwapchainKHR::null(),
            "missing output swapchain"
        );
        ensure!(
            config.title_slot_count != 0 && config.image_count != 0,
            "output requires title slots and native swapchain images"
        );
        let owner = NEXT_OWNER
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| anyhow::anyhow!("output owner IDs exhausted"))?;
        let mut output = Self {
            owner,
            device: device.clone(),
            loader: loader.clone(),
            queue,
            slots: std::array::from_fn(|_| AcquireSlot::default()),
            images: Vec::with_capacity(config.image_count),
            active: None,
            closed: false,
            external_presentation: false,
            pacing: None,
            config,
        };
        let semaphore = vk::SemaphoreCreateInfo::default();
        let fence = vk::FenceCreateInfo::default();
        unsafe {
            for slot in &mut output.slots {
                slot.available = device
                    .create_semaphore(&semaphore, None)
                    .context("create output acquire semaphore")?;
                slot.acquire_fence = device
                    .create_fence(&fence, None)
                    .context("create output acquire fence")?;
                if output.config.present_completion == PresentCompletion::Maintenance1 {
                    slot.present_fence = device
                        .create_fence(&fence, None)
                        .context("create output present fence")?;
                }
            }
            for _ in 0..output.config.image_count {
                let rendered = device
                    .create_semaphore(&semaphore, None)
                    .context("create per-image present semaphore")?;
                output.images.push(PresentationImage {
                    rendered,
                    presented: false,
                });
            }
        }
        Ok(output)
    }

    /// Install the retail post-flip rate for subsequent presents in this generation.
    pub(crate) fn set_flip_interval(
        &mut self,
        clock: present_timing::RelativeTiming,
        interval_ns: u64,
    ) -> Result<()> {
        ensure!(
            !self.closed && self.active.is_none() && self.images.iter().any(|image| image.presented),
            "flip rate requires an open output with a queued present and no live lease"
        );
        self.pacing = Some((clock, interval_ns));
        Ok(())
    }

    /// Acquire for a live recording using a finite timeout in nanoseconds.
    /// Busy, NotReady and Timeout leave the recording and image ownership alone.
    pub(crate) fn acquire(
        &mut self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
        title_slot: u32,
        timeout_ns: u64,
    ) -> Result<AcquireResult> {
        ensure!(
            title_slot < self.config.title_slot_count,
            "title output slot is out of range"
        );
        ensure!(
            timeout_ns != u64::MAX,
            "output acquisition must have a finite timeout"
        );
        if self.closed {
            return Ok(AcquireResult::Recreate);
        }
        ensure!(self.active.is_none(), "output already has an active lease");
        ensure!(
            commands
                .active()
                .is_some_and(|active| active.key() == frame),
            "output acquire requires the active frame recording"
        );
        let slot = self
            .slots
            .get_mut(frame.slot())
            .context("frame recording slot does not fit the output owner")?;
        if !retire_slot(&self.device, commands, slot, &|| 0)? {
            return Ok(AcquireResult::Busy);
        }
        let fences = [slot.acquire_fence, slot.present_fence];
        let count = if slot.present_fence == vk::Fence::null() {
            1
        } else {
            2
        };
        if let Err(error) = unsafe { self.device.reset_fences(&fences[..count]) } {
            self.closed = true;
            return Err(error).context("reset output fences");
        }
        let result = unsafe {
            self.loader.acquire_next_image(
                self.config.swapchain,
                timeout_ns,
                slot.available,
                slot.acquire_fence,
            )
        };
        let (image_index, suboptimal) = match result {
            Ok(acquired) => acquired,
            Err(vk::Result::NOT_READY) => return Ok(AcquireResult::NotReady),
            Err(vk::Result::TIMEOUT) => return Ok(AcquireResult::Timeout),
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.closed = true;
                return Ok(AcquireResult::Recreate);
            }
            Err(error) => {
                self.closed = true;
                return Err(error).context("acquire output image");
            }
        };
        slot.acquire_pending = true;
        let Some(image) = self.images.get(image_index as usize) else {
            self.closed = true;
            anyhow::bail!("acquired image index is outside the swapchain");
        };
        let acquired = AcquiredOutput::from_acquire(
            self.owner, frame, self.config.generation, title_slot, image_index, suboptimal,
            if image.presented {
                vk::ImageLayout::PRESENT_SRC_KHR
            } else {
                vk::ImageLayout::UNDEFINED
            },
        );
        self.active = Some(Lease {
            acquired,
            submitted: false,
        });
        Ok(AcquireResult::Acquired(acquired))
    }

    /// Submit the recorded work, consuming its acquire wait and signaling its image's present wait.
    ///
    /// # Safety
    /// Externally serialize access to the shared queue. The selected wait
    /// stage must cover the first image access and its layout transition.
    /// The caller records the work and transition to PRESENT_SRC_KHR and
    /// retains all recorded Vulkan resources through the returned receipt.
    pub(crate) unsafe fn submit(
        &mut self,
        commands: &mut FrameCommands,
        acquired: AcquiredOutput,
        first_access: vk::PipelineStageFlags,
        title_image: Option<*mut u8>,
    ) -> Result<SubmittedFrame> {
        let lease = self.lease(acquired)?;
        ensure!(
            !self.closed && !lease.submitted,
            "output lease cannot be submitted"
        );
        ensure!(
            !first_access.is_empty(),
            "output submit must wait at the first access stage"
        );
        ensure!(
            commands
                .active()
                .is_some_and(|active| active.key() == acquired.frame()),
            "output submit requires the matching frame recording"
        );
        // r22-p4: replay job-worker sync logs into this recording and evaluate
        // the host gates of its waits before the work is queued.
        if let Some(image) = title_image {
            let command = commands.active().map(|active| active.command_buffer());
            if let Some(command) = command {
                // r23-p3: replayed ACB compute passes keep their resources
                // through the frame's own retention list.
                let frame = acquired.frame();
                let mut retain = |owner: std::sync::Arc<dyn Send + Sync>| commands.retain(frame, owner);
                if let Err(error) = unsafe {
                    crate::startup_sync_owner::prepare_primary_submit(image, &self.device, command, &mut retain)
                } {
                    sv_frame::startup_sync_owner::on_primary_aborted();
                    self.closed = true;
                    return Err(error).context("replay worker sync logs before output submit");
                }
            }
        }
        let slot = &mut self.slots[acquired.frame().slot()];
        let wait = [slot.available];
        let stages = [first_access];
        let signal = [self.images[acquired.image_index() as usize].rendered];
        let accepted = unsafe {
            if let Some(image) = title_image {
                crate::startup_cmd_recorders::submit_engine_lane(
                    image, 0,
                    crate::startup_cmd_recorders::BinarySync {
                        waits: &wait, stages: &stages, signals: &signal,
                    },
                    commands, acquired.frame(),
                )
            } else {
                commands.submit(acquired.frame(), vk::SubmitInfo::default()
                    .wait_semaphores(&wait).wait_dst_stage_mask(&stages).signal_semaphores(&signal))
            }
        };
        let submitted = match accepted {
            Ok(submitted) => {
                // r21-p9: bind the sync owner's recorded labels to the lane-0 stamp just published.
                if let Some(image) = title_image {
                    unsafe { crate::startup_sync_owner::skylinevice_sync_primary_submitted(image) };
                }
                submitted
            }
            Err(error) => {
                if title_image.is_some() {
                    sv_frame::startup_sync_owner::on_primary_aborted();
                }
                self.closed = true;
                return Err(error).context("submit acquired output");
            }
        };
        slot.rendering = Some(submitted);
        self.active.as_mut().unwrap().submitted = true;
        Ok(submitted)
    }

    /// Present exactly the image whose rendering was submitted by this owner.
    ///
    /// # Safety
    /// Externally serialize the queue. The caller must have recorded the final
    /// layout and completed all work affecting the displayed image in submit.
    pub(crate) unsafe fn present(&mut self, acquired: AcquiredOutput) -> Result<PresentResult> {
        let lease = self.lease(acquired)?;
        ensure!(
            !self.closed && lease.submitted,
            "output is not submitted for presentation"
        );
        let slot = &mut self.slots[acquired.frame().slot()];
        let image = &mut self.images[acquired.image_index() as usize];
        let wait = [image.rendered];
        let swapchains = [self.config.swapchain];
        let indices = [acquired.image_index()];
        let mut info = vk::PresentInfoKHR::default()
            .wait_semaphores(&wait)
            .swapchains(&swapchains)
            .image_indices(&indices);
        let fences = [slot.present_fence];
        let mut completion = vk::SwapchainPresentFenceInfoEXT::default().fences(&fences);
        if slot.present_fence != vk::Fence::null() {
            info = info.push_next(&mut completion);
        }
        // FIFO scheduling targets a minimum interval from the preceding image.
        // Host refresh and composition can quantize the visible interval.
        // Request no timing readback, so no timing queue or CPU wait is needed.
        let timing = self.pacing.map(|(clock, ns)| present_timing::TimingInfo::relative(clock, ns));
        let mut timings = timing.as_ref().map(present_timing::PresentTimings::single);
        if let Some(timings) = &mut timings {
            info = info.push_next(timings);
        }
        let result = unsafe { self.loader.queue_present(self.queue, &info) };
        self.active = None;
        match result {
            Ok(suboptimal) => {
                image.presented = true;
                if slot.present_fence == vk::Fence::null() {
                    self.external_presentation = true;
                } else {
                    slot.present_pending = true;
                }
                if suboptimal || acquired.suboptimal() {
                    self.closed = true;
                    Ok(PresentResult::Suboptimal)
                } else {
                    Ok(PresentResult::Presented)
                }
            }
            Err(error) => {
                // A failed call does not give this owner a reliable present fence.
                self.closed = true;
                self.external_presentation = true;
                if error == vk::Result::ERROR_OUT_OF_DATE_KHR {
                    Ok(PresentResult::OutOfDate)
                } else {
                    Err(error).context("present acquired output")
                }
            }
        }
    }

    /// Close the generation with an outstanding acquire, before or after submit.
    /// Follow with retirement and swapchain destruction or replacement. Abort a
    /// still-active FrameCommands recording separately.
    pub(crate) fn abandon(&mut self, acquired: AcquiredOutput) -> Result<()> {
        self.lease(acquired)?;
        self.active = None;
        self.closed = true;
        Ok(())
    }

    /// Stop further acquisitions and wait within one caller-provided budget.
    /// Retain the output and swapchain until Ready.
    pub(crate) fn retire(
        &mut self,
        commands: &mut FrameCommands,
        timeout_ns: u64,
    ) -> Result<Retirement> {
        ensure!(
            self.active.is_none(),
            "present or abandon the output lease before retirement"
        );
        self.closed = true;
        let start = Instant::now();
        let remaining =
            || timeout_ns.saturating_sub(start.elapsed().as_nanos().min(u64::MAX as u128) as u64);
        for slot in &mut self.slots {
            if !retire_slot(&self.device, commands, slot, &remaining)? {
                return Ok(Retirement::Pending);
            }
        }
        Ok(if self.external_presentation {
            Retirement::PresentationProofRequired
        } else {
            Retirement::Ready
        })
    }

    /// # Safety
    /// The old generation must be closed. The caller must have actual WSI
    /// evidence that all prior presents and their synchronization objects are
    /// retired, including a failed present with uncertain enqueue status.
    pub(crate) unsafe fn confirm_external_presentation_retired(&mut self) -> Result<()> {
        ensure!(
            self.closed && self.active.is_none(),
            "output generation is still in use"
        );
        self.external_presentation = false;
        Ok(())
    }

    fn lease(&self, acquired: AcquiredOutput) -> Result<&Lease> {
        self.active
            .as_ref()
            .filter(|lease| lease.acquired == acquired)
            .context("stale or foreign output lease")
    }
}

fn retire_slot(
    device: &Device,
    commands: &mut FrameCommands,
    slot: &mut AcquireSlot,
    remaining: &impl Fn() -> u64,
) -> Result<bool> {
    if let Some(submission) = slot.rendering {
        let timeout = remaining();
        let complete = if timeout == 0 {
            commands.is_complete(submission)?
        } else {
            commands.wait_complete(submission, timeout)?
        };
        if !complete {
            return Ok(false);
        }
        slot.rendering = None;
    }
    for (pending, fence) in [
        (&mut slot.acquire_pending, slot.acquire_fence),
        (&mut slot.present_pending, slot.present_fence),
    ] {
        if !*pending {
            continue;
        }
        let timeout = remaining();
        let complete = if timeout == 0 {
            unsafe { device.get_fence_status(fence) }.context("poll WSI completion")?
        } else {
            match unsafe { device.wait_for_fences(&[fence], true, timeout) } {
                Ok(()) => true,
                Err(vk::Result::TIMEOUT) => false,
                Err(error) => return Err(error).context("wait for WSI completion"),
            }
        };
        if !complete {
            return Ok(false);
        }
        *pending = false;
    }
    Ok(true)
}

impl Drop for FrameOutput {
    fn drop(&mut self) {
        if !self.can_destroy() {
            eprintln!(
                "Vulkan frame output dropped without retirement proof. Synchronization objects retained."
            );
            return;
        }
        unsafe {
            for image in &self.images {
                self.device.destroy_semaphore(image.rendered, None);
            }
            for slot in &self.slots {
                if slot.available != vk::Semaphore::null() {
                    self.device.destroy_semaphore(slot.available, None);
                }
                for fence in [slot.acquire_fence, slot.present_fence] {
                    if fence != vk::Fence::null() {
                        self.device.destroy_fence(fence, None);
                    }
                }
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use ash::{Entry, ext};
    use std::{ffi::CString, thread, time::Duration};

    struct TestWsi {
        _entry: Entry,
        instance: ash::Instance,
        surface_api: khr::surface::Instance,
        surface: vk::SurfaceKHR,
        device: Option<Device>,
        swapchain: vk::SwapchainKHR,
    }

    impl Drop for TestWsi {
        fn drop(&mut self) {
            unsafe {
                if let Some(device) = &self.device {
                    if self.swapchain != vk::SwapchainKHR::null() {
                        khr::swapchain::Device::new(&self.instance, device)
                            .destroy_swapchain(self.swapchain, None);
                    }
                    device.destroy_device(None);
                }
                if self.surface != vk::SurfaceKHR::null() {
                    self.surface_api.destroy_surface(self.surface, None);
                }
                self.instance.destroy_instance(None);
            }
        }
    }

    #[test]
    fn sdl_acquire_clear_submit_present_reuse_and_abandon() -> Result<()> {
        unsafe {
            let sdl = sdl3::init()?;
            let video = sdl.video()?;
            let window = video
                .window("SkylineVice WSI lifecycle probe", 256, 144)
                .vulkan()
                .build()?;
            let mut pump = sdl.event_pump()?;
            let entry = Entry::load()?;
            let sdl_extensions = window
                .vulkan_instance_extensions()?
                .into_iter()
                .map(CString::new)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let mut extensions: Vec<_> = sdl_extensions.iter().map(|name| name.as_ptr()).collect();
            extensions.extend([
                khr::get_surface_capabilities2::NAME.as_ptr(),
                ext::surface_maintenance1::NAME.as_ptr(),
            ]);
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default()
                    .application_info(&app)
                    .enabled_extension_names(&extensions),
                None,
            )?;
            let mut wsi = TestWsi {
                surface_api: khr::surface::Instance::new(&entry, &instance),
                _entry: entry,
                instance,
                surface: vk::SurfaceKHR::null(),
                device: None,
                swapchain: vk::SwapchainKHR::null(),
            };
            wsi.surface = window.vulkan_create_surface(wsi.instance.handle())?;
            let mut devices = wsi.instance.enumerate_physical_devices()?;
            devices.sort_by_key(|gpu| {
                wsi.instance
                    .get_physical_device_properties(*gpu)
                    .device_type
                    != vk::PhysicalDeviceType::DISCRETE_GPU
            });
            let (physical, family) = devices
                .into_iter()
                .find_map(|gpu| {
                    let mut maintenance =
                        vk::PhysicalDeviceSwapchainMaintenance1FeaturesEXT::default();
                    let mut features =
                        vk::PhysicalDeviceFeatures2::default().push_next(&mut maintenance);
                    wsi.instance
                        .get_physical_device_features2(gpu, &mut features);
                    if maintenance.swapchain_maintenance1 == vk::FALSE {
                        return None;
                    }
                    let family = wsi
                        .instance
                        .get_physical_device_queue_family_properties(gpu)
                        .iter()
                        .enumerate()
                        .find(|&(i, queue)| {
                            queue.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                                && wsi
                                    .surface_api
                                    .get_physical_device_surface_support(gpu, i as u32, wsi.surface)
                                    .unwrap_or(false)
                        })?
                        .0 as u32;
                    Some((gpu, family))
                })
                .context("WSI probe requires graphics/present and VK_EXT_swapchain_maintenance1")?;
            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priorities)];
            let extensions = [
                khr::swapchain::NAME.as_ptr(),
                ext::swapchain_maintenance1::NAME.as_ptr(),
            ];
            let mut maintenance = vk::PhysicalDeviceSwapchainMaintenance1FeaturesEXT::default()
                .swapchain_maintenance1(true);
            wsi.device = Some(
                wsi.instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .enabled_extension_names(&extensions)
                        .push_next(&mut maintenance),
                    None,
                )?,
            );
            let device = wsi.device.as_ref().unwrap();
            let queue = device.get_device_queue(family, 0);
            let loader = khr::swapchain::Device::new(&wsi.instance, device);
            let properties = wsi.instance.get_physical_device_properties(physical);
            eprintln!(
                "frame output probe on {}",
                properties.device_name_as_c_str()?.to_string_lossy()
            );
            let caps = wsi
                .surface_api
                .get_physical_device_surface_capabilities(physical, wsi.surface)?;
            let format = wsi
                .surface_api
                .get_physical_device_surface_formats(physical, wsi.surface)?
                .into_iter()
                .find(|format| format.format != vk::Format::UNDEFINED)
                .context("WSI probe surface format")?;
            ensure!(
                caps.supported_usage_flags
                    .contains(vk::ImageUsageFlags::TRANSFER_DST)
            );
            let alpha = [
                vk::CompositeAlphaFlagsKHR::OPAQUE,
                vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
                vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
                vk::CompositeAlphaFlagsKHR::INHERIT,
            ]
            .into_iter()
            .find(|alpha| caps.supported_composite_alpha.contains(*alpha))
            .context("WSI probe alpha")?;
            let extent = if caps.current_extent.width == u32::MAX {
                let (width, height) = window.size_in_pixels();
                vk::Extent2D { width, height }
            } else {
                caps.current_extent
            };
            wsi.swapchain = loader.create_swapchain(
                &vk::SwapchainCreateInfoKHR::default()
                    .surface(wsi.surface)
                    .min_image_count(caps.min_image_count.max(2))
                    .image_format(format.format)
                    .image_color_space(format.color_space)
                    .image_extent(extent)
                    .image_array_layers(1)
                    .image_usage(vk::ImageUsageFlags::TRANSFER_DST)
                    .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .pre_transform(caps.current_transform)
                    .composite_alpha(alpha)
                    .present_mode(vk::PresentModeKHR::FIFO)
                    .clipped(true),
                None,
            )?;
            let images = loader.get_swapchain_images(wsi.swapchain)?;
            // Deliberately use a valid engine ordinal outside the native image range.
            let last_title_slot = u32::try_from(images.len())?;
            let title_slot_count = last_title_slot
                .checked_add(1)
                .context("slot count overflow")?;
            let mut commands = FrameCommands::new(device, queue, family)?;
            let mut output = FrameOutput::new(
                device,
                &loader,
                queue,
                OutputGeneration {
                    swapchain: wsi.swapchain,
                    image_count: images.len(),
                    title_slot_count,
                    generation: 7,
                    present_completion: PresentCompletion::Maintenance1,
                },
            )?;
            let run = (|| -> Result<()> {
                let mut seen = vec![false; images.len()];
                let mut reused = false;
                let mut last = None;
                for epoch in 0..10 {
                    let start = Instant::now();
                    let recording = loop {
                        pump.poll_iter().for_each(drop);
                        if let Some(recording) = commands.begin(epoch)? {
                            break recording;
                        }
                        ensure!(
                            start.elapsed() < Duration::from_secs(5),
                            "command slot stayed busy"
                        );
                        thread::sleep(Duration::from_millis(1));
                    };
                    let key = recording.key();
                    ensure!(key.epoch() == epoch && key.generation() == u64::from(epoch / 3 + 1));
                    ensure!(output.acquire(&mut commands, key, title_slot_count, 0).is_err());
                    ensure!(output.acquire(&mut commands, key, 0, u64::MAX).is_err());
                    let title_slot = if epoch % 2 == 0 { last_title_slot } else { 0 };
                    let acquired = loop {
                        pump.poll_iter().for_each(drop);
                        match output.acquire(&mut commands, key, title_slot, 1_000_000)? {
                            AcquireResult::Acquired(acquired) => break acquired,
                            AcquireResult::Busy
                            | AcquireResult::NotReady
                            | AcquireResult::Timeout => {}
                            AcquireResult::Recreate => {
                                anyhow::bail!("unexpected recreation in WSI probe")
                            }
                        }
                        ensure!(
                            start.elapsed() < Duration::from_secs(5),
                            "image acquisition timed out"
                        );
                    };
                    let index = acquired.image_index() as usize;
                    ensure!(acquired.generation() == 7 && acquired.title_slot() == title_slot);
                    ensure!(!acquired.suboptimal());
                    ensure!(
                        output.present(acquired).is_err(),
                        "present before submit was accepted"
                    );
                    ensure!(output.acquire(&mut commands, key, 0, 0).is_err());
                    if let Some(last) = last {
                        ensure!(
                            output.abandon(last).is_err(),
                            "prior output lease was accepted"
                        );
                    }
                    if epoch == 9 {
                        output.abandon(acquired)?;
                        commands.abort(key)?;
                        ensure!(
                            output.acquire(&mut commands, key, 0, 0)? == AcquireResult::Recreate
                        );
                        break;
                    }
                    ensure!(
                        output
                            .submit(&mut commands, acquired, vk::PipelineStageFlags::empty(), None)
                            .is_err()
                    );
                    if seen[index] {
                        reused = true;
                        ensure!(acquired.old_layout() == vk::ImageLayout::PRESENT_SRC_KHR);
                    } else {
                        ensure!(acquired.old_layout() == vk::ImageLayout::UNDEFINED);
                    }
                    seen[index] = true;
                    let image = images[index];
                    let command = recording.command_buffer();
                    let range = vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .level_count(1)
                        .layer_count(1);
                    let base = vk::ImageMemoryBarrier::default()
                        .image(image)
                        .subresource_range(range)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
                    let transfer = base
                        .old_layout(acquired.old_layout())
                        .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                        .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE);
                    device.cmd_pipeline_barrier(
                        command,
                        vk::PipelineStageFlags::TRANSFER,
                        vk::PipelineStageFlags::TRANSFER,
                        vk::DependencyFlags::empty(),
                        &[],
                        &[],
                        &[transfer],
                    );
                    device.cmd_clear_color_image(
                        command,
                        image,
                        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                        &vk::ClearColorValue {
                            float32: [0.2, 0.1 * epoch as f32, 0.6, 1.0],
                        },
                        &[range],
                    );
                    let present = base
                        .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                        .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE);
                    device.cmd_pipeline_barrier(
                        command,
                        vk::PipelineStageFlags::TRANSFER,
                        vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                        vk::DependencyFlags::empty(),
                        &[],
                        &[],
                        &[present],
                    );
                    let receipt =
                        output.submit(&mut commands, acquired, vk::PipelineStageFlags::TRANSFER, None)?;
                    ensure!(receipt.key() == key);
                    ensure!(output.present(acquired)? == PresentResult::Presented);
                    ensure!(output.present(acquired).is_err());
                    last = Some(acquired);
                }
                ensure!(
                    reused,
                    "probe never reacquired a previously presented image"
                );
                Ok(())
            })();
            // Close any live lease on a failed assertion before destroying its handles.
            if let Some(lease) = &output.active {
                output.abandon(lease.acquired)?;
            }
            if let Some(recording) = commands.active() {
                commands.abort(recording.key())?;
            }
            let retirement = output.retire(&mut commands, 5_000_000_000);
            if !matches!(retirement, Ok(Retirement::Ready)) {
                // Preserve ownership on an unexpected WSI/driver failure in the test.
                std::mem::forget(output);
                std::mem::forget(commands);
                std::mem::forget(wsi);
                std::mem::forget(window);
                anyhow::bail!(
                    "WSI probe did not retire safely: {retirement:?}; probe result {run:?}"
                );
            }
            output.confirm_external_presentation_retired()?;
            run?;
        }
        Ok(())
    }
}
