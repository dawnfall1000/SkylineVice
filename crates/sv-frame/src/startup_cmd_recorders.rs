//! Native command/submit primitives for engine-owned operations, never PM4.
//!
//! The unresolved retail ingress sites in target/handoff-cmd-recorders.md do
//! not construct these items yet. The native primary already records directly
//! into FrameCommands and can use the lane-0 submission path below.

use crate::startup_frame_commands::{FrameCommands, FrameGeneration, SubmittedFrame};
use crate::startup_frame_completion::{
    CompletionLedger, GpuStamp, PUBLISHED_LANES, join, split, with_ledger,
};
use anyhow::{Result, ensure};
use ash::{Device, vk};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

// ELF VAs E3BF118, E3BEEF8, E3BED00, respectively, plus PE delta 0x10000.
static LABEL_BASE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("ReaderDeferredSkylineviceReaderDeferredRangesImageOperand1") + 0x10000));
static AGGREGATE_RING: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("CmdRecordersGlobal0E3BEEF8") + 0x10000));
static LAST_STAMP: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("CmdRecordersGlobal0E3BED00") + 0x10000));
static STORAGE_LIST_TAIL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("CmdRecordersGlobal0E3BEDB0") + 0x10000));

/// The stock device replacement must still initialize the *CPU* stamp array.
/// Does not allocate a label array or initialize any console command pool.
/// # Safety
/// Once during device startup with the expected live image, before any guest
/// stamp readers or producers start. Cold-idempotent, not a device reset.
pub unsafe fn initialize_engine_stamps(image: *mut u8) -> Result<()> {
    ensure!(
        !image.is_null(),
        "missing title image for completion stamps"
    );
    ensure!(
        unsafe { image.add((*LABEL_BASE)).cast::<u64>().read_unaligned() } == 0,
        "legacy labels own the stamp initialization"
    );
    let base = unsafe { image.add((*LAST_STAMP)).cast::<u64>() };
    ensure!(base.is_aligned(), "misaligned engine stamp array");
    let cells = unsafe { std::slice::from_raw_parts_mut(base, PUBLISHED_LANES) };
    if cells
        .iter()
        .copied()
        .eq((0..PUBLISHED_LANES).map(|lane| join(lane, 0)))
    {
        return Ok(());
    }
    ensure!(
        cells.iter().all(|&stamp| stamp == 0),
        "engine stamps already active"
    );
    for (lane, stamp) in cells.iter_mut().enumerate() {
        *stamp = join(lane, 0);
    }
    Ok(())
}

/// A guard only: no console work is claimed, issued, decoded or skipped.
/// `kind`: 0 = DCB span, 1 = aggregate ACB insertion, 2 = aggregate no-payload
/// finalization (still needs the stock ring and retirement state).
///
/// # Safety
/// `image` must be the live mapped retail image.
pub unsafe fn cmd_recorder_guard(
    image: *const u8,
    kind: u32,
    value: u32,
) -> u32 {
    if image.is_null() || kind > 2 {
        return 2;
    }
    let read = |rva| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
    if read((*LABEL_BASE)) != 0 {
        return 0;
    }
    match kind {
        // Empty spans also reach the stock retirement-list tail; the native
        // device does not manufacture this CPU/console storage list.
        0 if value == 0 && read((*STORAGE_LIST_TAIL)) != 0 => 0,
        1 | 2 if read((*AGGREGATE_RING)) != 0 => 0, // Preserve existing ring ownership.
        _ => {
            let _ = std::io::Write::write_fmt(
                &mut std::io::stderr(),
                format_args!(
                    "SkylineVice unlowered command recorder: kind {kind}, span dwords/lane {value:#x}\n"
                ),
            );
            2
        }
    }
}

/// Existing WSI binary waits/signals. This API deliberately doesn't rewrite
/// arbitrary SubmitInfo pNext chains or reinterpret existing timeline waits.
#[derive(Default)]
pub struct BinarySync<'a> {
    pub waits: &'a [vk::Semaphore],
    pub stages: &'a [vk::PipelineStageFlags],
    pub signals: &'a [vk::Semaphore],
}

impl BinarySync<'_> {
    pub(crate) fn with_timeline<T>(
        &self,
        stamp: GpuStamp,
        submit: impl FnOnce(vk::SubmitInfo<'_>) -> Result<T>,
    ) -> Result<T> {
        let mut signals = self.signals.to_vec();
        signals.push(stamp.semaphore);
        let waits = vec![0; self.waits.len()];
        let mut values = vec![0; self.signals.len()];
        values.push(stamp.value);
        let mut timeline = vk::TimelineSemaphoreSubmitInfo::default()
            .wait_semaphore_values(&waits)
            .signal_semaphore_values(&values);
        submit(
            vk::SubmitInfo::default()
                .wait_semaphores(self.waits)
                .wait_dst_stage_mask(self.stages)
                .signal_semaphores(&signals)
                .push_next(&mut timeline),
        )
    }
}

fn submit_published_lane<T>(
    ledger: &mut CompletionLedger,
    published: &AtomicU64,
    lane: usize,
    sync: BinarySync<'_>,
    submit: impl FnOnce(vk::SubmitInfo<'_>) -> Result<T>,
) -> Result<T> {
    ensure!(
        lane < PUBLISHED_LANES,
        "no engine publication slot for lane {lane}"
    );
    ensure!(
        sync.waits.len() == sync.stages.len(),
        "binary wait/stage count mismatch"
    );
    let previous = published.load(Ordering::Acquire);
    ensure!(
        split(previous).0 == lane,
        "engine stamp {previous:#x} is not lane {lane}"
    );
    let (stamp, result) =
        ledger.submit_gpu_after(previous, |stamp| sync.with_timeline(stamp, submit))?;
    // Queue acceptance, not WSI presentation, is the publication point.
    published.store(stamp.stamp, Ordering::Release);
    Ok(result)
}

fn validate_engine_lane(image: *mut u8, lane: usize) -> Result<()> {
    ensure!(
        !image.is_null() && lane < PUBLISHED_LANES,
        "invalid command submission owner"
    );
    ensure!(
        !(8..=12).contains(&lane),
        "aggregate ticket lane {lane} needs a logical-to-physical completion map"
    );
    Ok(())
}

/// Signal the engine lane from the actual FrameCommands submission. The slot's
/// ordinary fence and WSI semaphores remain in use. An empty sync is allowed on
/// a native offscreen/compute submission with no external waits. Retail's
/// aggregate ticket lanes 8–12 require a separate mapping and are refused.
///
/// # Safety
/// `image` is the live mapped image with stock-initialized E3BED00. Exclusive
/// native producer ownership of `lane` is required: do not race stock stamp
/// writers or use another queue on the same lane. The caller must take the
/// renderer queue lock *before* entering this function and meet FrameCommands
/// and Vulkan queue/WSI contracts. `sync` semaphores are all binary and distinct
/// from the ledger timelines. The ledger admits only the concrete frame submit
/// under its existing queue-acceptance transaction, not user callbacks.
pub unsafe fn submit_engine_lane(
    image: *mut u8,
    lane: usize,
    sync: BinarySync<'_>,
    commands: &mut FrameCommands,
    frame: FrameGeneration,
) -> Result<SubmittedFrame> {
    validate_engine_lane(image, lane)?;
    let labels = unsafe { image.add((*LABEL_BASE)).cast::<u64>().read_unaligned() };
    ensure!(labels == 0, "legacy labels own engine lane {lane}");
    let address = unsafe { image.add((*LAST_STAMP) + 8 * lane).cast::<u64>() };
    ensure!(address.is_aligned(), "misaligned engine stamp");
    let publication = unsafe { AtomicU64::from_ptr(address) };
    with_ledger(|ledger| {
        let submitted = submit_published_lane(ledger, publication, lane, sync, |info| unsafe {
            commands.submit_unstamped(frame, info)
        })?;
        // Z2: the lane stamp signalled by this same submission is the frame's
        // completion stamp; its retained owners move to the ledger under the
        // same lock, before any other thread can observe the submission.
        commands.hand_off(ledger, frame, publication.load(Ordering::Acquire));
        Ok(submitted)
    })
}

/// Submit the current native graphics prefix and publish its lane-0 receipt.
/// Unlike a final submit, this leaves the frame generation and leases intact.
/// # Safety
/// Same queue and image rules as `submit_engine_lane`. `sync` must not signal
/// the WSI present semaphore; the same image is still owned by the frame.
pub unsafe fn submit_engine_segment(
    image: *mut u8,
    sync: BinarySync<'_>,
    commands: &mut FrameCommands,
    frame: FrameGeneration,
) -> Result<u64> {
    validate_engine_lane(image, 0)?;
    ensure!(unsafe { image.add((*LABEL_BASE)).cast::<u64>().read_unaligned() } == 0,
        "legacy labels own the graphics segment");
    let address = unsafe { image.add((*LAST_STAMP)).cast::<u64>() };
    ensure!(address.is_aligned(), "misaligned engine stamp");
    let publication = unsafe { AtomicU64::from_ptr(address) };
    with_ledger(|ledger| {
        submit_published_lane(ledger, publication, 0, sync, |info| unsafe {
            commands.submit_segment(frame, info)
        })?;
        Ok(publication.load(Ordering::Acquire))
    })
}

/// Call only after native submissions are quiescent and while the device is live.
pub unsafe fn release_engine_timelines() -> Result<()> {
    with_ledger(|ledger| unsafe { ledger.release_timelines() })
}

#[derive(Clone, Copy)]
pub struct BufferRange {
    pub buffer: vk::Buffer,
    pub buffer_size: u64,
    pub usage: vk::BufferUsageFlags,
    pub offset: u64,
    pub size: u64,
}

impl BufferRange {
    fn end(self, usage: vk::BufferUsageFlags) -> Result<u64> {
        ensure!(
            self.buffer != vk::Buffer::null() && self.size != 0 && self.usage.contains(usage),
            "missing native buffer, nonempty range or required usage"
        );
        let end = self
            .offset
            .checked_add(self.size)
            .filter(|end| *end <= self.buffer_size)
            .ok_or_else(|| anyhow::anyhow!("native buffer range out of bounds"))?;
        Ok(end)
    }
}

/// Inputs come from a verified engine producer and native resource/pipeline
/// owners. Render-target clears and actual image layout transitions stay with
/// the attachment/texture owner; this enum is for out-of-rendering work only.
pub enum Work<'a> {
    Dispatch {
        pipeline: vk::Pipeline,
        layout: vk::PipelineLayout,
        sets_from_zero: &'a [vk::DescriptorSet],
        groups: [u32; 3],
        group_limits: [u32; 3],
    },
    ClearBuffer {
        dst: BufferRange,
        word: u32,
    },
    CopyBuffer {
        src: BufferRange,
        dst: BufferRange,
    },
    Barrier(vk::MemoryBarrier2<'static>),
}

impl Work<'_> {
    fn validate(&self) -> Result<()> {
        match *self {
            Self::Dispatch {
                pipeline,
                layout,
                sets_from_zero,
                groups,
                group_limits,
            } => {
                ensure!(
                    pipeline != vk::Pipeline::null() && layout != vk::PipelineLayout::null(),
                    "missing native compute pipeline/layout"
                );
                ensure!(
                    sets_from_zero
                        .iter()
                        .all(|&set| set != vk::DescriptorSet::null()),
                    "missing compute descriptor set"
                );
                ensure!(
                    groups
                        .into_iter()
                        .zip(group_limits)
                        .all(|(n, max)| n <= max),
                    "dispatch group count exceeds native limits"
                );
            }
            Self::ClearBuffer { dst, .. } => {
                dst.end(vk::BufferUsageFlags::TRANSFER_DST)?;
                ensure!(
                    dst.offset % 4 == 0 && dst.size % 4 == 0,
                    "unaligned native buffer fill"
                );
            }
            Self::CopyBuffer { src, dst } => {
                let a = src.end(vk::BufferUsageFlags::TRANSFER_SRC)?;
                let b = dst.end(vk::BufferUsageFlags::TRANSFER_DST)?;
                ensure!(src.size == dst.size, "native buffer copy sizes differ");
                ensure!(
                    src.buffer != dst.buffer || a <= dst.offset || b <= src.offset,
                    "overlapping native buffer copy"
                );
            }
            Self::Barrier(barrier) => {
                ensure!(
                    barrier.p_next.is_null(),
                    "native memory barrier must not carry a pNext chain"
                );
            }
        }
        Ok(())
    }
}

/// Append a fully validated native work list to one active generation. Keep
/// every backing alive through abort or the slot fence. Unsupported work is
/// rejected before emitting *any* work from this list.
///
/// # Safety
/// The queue and command buffer are exclusively owned and support all stages
/// in this batch (including compute for Dispatch); dynamic rendering is not
/// active. All resources are live, belong to device, and are covered by owners
/// (including descriptors/pipeline and bound memory). Copy ranges across
/// distinct handles must not alias. Pipeline, descriptors with no dynamic
/// offsets, push constants/state, resource layout, and memory dependencies
/// must match the verified pass. Barrier masks must be valid for the queue.
pub unsafe fn record_engine_work(
    device: &Device,
    commands: &mut FrameCommands,
    generation: FrameGeneration,
    work: &[Work<'_>],
    owners: &[Arc<dyn Send + Sync>],
) -> Result<()> {
    let frame = commands
        .active()
        .filter(|frame| frame.key() == generation)
        .ok_or_else(|| anyhow::anyhow!("missing or stale native recording"))?;
    for item in work {
        item.validate()?;
    }
    for owner in owners {
        commands.retain(generation, owner.clone())?;
    }
    let cb = frame.command_buffer();
    for item in work {
        unsafe {
            match *item {
                Work::Dispatch {
                    pipeline,
                    layout,
                    sets_from_zero,
                    groups: [x, y, z],
                    ..
                } => {
                    device.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, pipeline);
                    if !sets_from_zero.is_empty() {
                        device.cmd_bind_descriptor_sets(
                            cb,
                            vk::PipelineBindPoint::COMPUTE,
                            layout,
                            0,
                            sets_from_zero,
                            &[],
                        );
                    }
                    device.cmd_dispatch(cb, x, y, z);
                }
                Work::ClearBuffer { dst, word } => {
                    device.cmd_fill_buffer(cb, dst.buffer, dst.offset, dst.size, word)
                }
                Work::CopyBuffer { src, dst } => device.cmd_copy_buffer(
                    cb,
                    src.buffer,
                    dst.buffer,
                    &[vk::BufferCopy::default()
                        .src_offset(src.offset)
                        .dst_offset(dst.offset)
                        .size(src.size)],
                ),
                Work::Barrier(barrier) => device.cmd_pipeline_barrier2(
                    cb,
                    &vk::DependencyInfo::default().memory_barriers(&[barrier]),
                ),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_frame_completion::join;
    use anyhow::Context;
    use ash::{Entry, Instance};

    #[test]
    fn stamp_bootstrap_and_recorder_guard_need_real_owners() -> Result<()> {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn VirtualAlloc(address: *mut u8, size: usize, flags: u32, protect: u32) -> *mut u8;
            fn VirtualFree(address: *mut u8, size: usize, flags: u32) -> i32;
        }
        struct Mapping(*mut u8);
        impl Drop for Mapping {
            fn drop(&mut self) {
                unsafe {
                    VirtualFree(self.0, 0, 0x8000);
                }
            }
        }
        unsafe {
            let image = VirtualAlloc(std::ptr::null_mut(), (*LABEL_BASE) + 0x1000, 0x2000, 4);
            ensure!(!image.is_null(), "reserve synthetic image");
            let _mapping = Mapping(image);
            let page = image.add((*LAST_STAMP) & !0xfff);
            ensure!(
                VirtualAlloc(page, 0x2000, 0x1000, 4) == page,
                "commit stamp/label pages"
            );
            initialize_engine_stamps(image)?;
            initialize_engine_stamps(image)?; // idempotent while cold
            let cell = |offset| image.add(offset).cast::<u64>();
            for lane in 0..PUBLISHED_LANES {
                assert_eq!(cell((*LAST_STAMP) + 8 * lane).read(), join(lane, 0));
            }
            cell((*LAST_STAMP) + 8 * 8).write(join(8, 1));
            assert!(initialize_engine_stamps(image).is_err());
            assert_eq!(cell((*LAST_STAMP) + 8 * 8).read(), join(8, 1));
            let guard = |kind, value| cmd_recorder_guard(image, kind, value);
            assert_eq!(guard(0, 0), 2); // no retirement-list tail
            cell((*STORAGE_LIST_TAIL)).write(1);
            assert_eq!(guard(0, 0), 0);
            assert_eq!(guard(0, 7), 2);
            assert_eq!(guard(1, 8), 2);
            assert_eq!(guard(2, 12), 2);
            cell((*AGGREGATE_RING)).write(1);
            assert_eq!(guard(1, 8), 0);
            assert_eq!(guard(2, 12), 0);
            for lane in 8..=12 {
                let error = validate_engine_lane(image, lane).unwrap_err();
                assert!(error.to_string().contains("logical-to-physical"));
            }
            cell((*LABEL_BASE)).write(1);
            assert_eq!(guard(0, 7), 0);
        }
        Ok(())
    }

    struct Gpu {
        _entry: Entry,
        instance: Instance,
        device: Option<Device>,
        buffer: vk::Buffer,
        memory: vk::DeviceMemory,
        shader: vk::ShaderModule,
        layout: vk::PipelineLayout,
        pipeline: vk::Pipeline,
        binary: [vk::Semaphore; 2],
    }

    impl Drop for Gpu {
        fn drop(&mut self) {
            unsafe {
                if let Some(device) = &self.device {
                    let _ = device.device_wait_idle();
                    for semaphore in self.binary {
                        device.destroy_semaphore(semaphore, None);
                    }
                    device.destroy_pipeline(self.pipeline, None);
                    device.destroy_pipeline_layout(self.layout, None);
                    device.destroy_shader_module(self.shader, None);
                    device.destroy_buffer(self.buffer, None);
                    device.free_memory(self.memory, None);
                    device.destroy_device(None);
                }
                self.instance.destroy_instance(None);
            }
        }
    }

    // Fixture-only SPIR-V: GLCompute main(), LocalSize(1,1,1), empty body.
    const EMPTY_COMPUTE: &[u32] = &[
        0x07230203, 0x00010000, 0, 5, 0, 0x00020011, 1, // OpCapability Shader
        0x0003000e, 0, 1, // OpMemoryModel Logical GLSL450
        0x0005000f, 5, 1, 0x6e69616d, 0, // OpEntryPoint GLCompute %1 "main"
        0x00060010, 1, 17, 1, 1, 1, // OpExecutionMode %1 LocalSize
        0x00020013, 2, // %2 = OpTypeVoid
        0x00030021, 3, 2, // %3 = OpTypeFunction %2
        0x00050036, 2, 1, 0, 3, // %1 = OpFunction %2 None %3
        0x000200f8, 4,          // %4 = OpLabel
        0x000100fd, // OpReturn
        0x00010038, // OpFunctionEnd
    ];

    #[test]
    fn rtx_5080_typed_work_and_engine_timelines() -> Result<()> {
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let mut gpu = Gpu {
                _entry: entry,
                instance,
                device: None,
                buffer: vk::Buffer::null(),
                memory: vk::DeviceMemory::null(),
                shader: vk::ShaderModule::null(),
                layout: vk::PipelineLayout::null(),
                pipeline: vk::Pipeline::null(),
                binary: [vk::Semaphore::null(); 2],
            };
            let (phys, props) = gpu
                .instance
                .enumerate_physical_devices()?
                .into_iter()
                .find_map(|phys| {
                    let props = gpu.instance.get_physical_device_properties(phys);
                    props
                        .device_name_as_c_str()
                        .ok()?
                        .to_string_lossy()
                        .contains("RTX 5080")
                        .then_some((phys, props))
                })
                .context("RTX 5080 required for device fixture")?;
            eprintln!(
                "command work fixture: {}",
                props.device_name_as_c_str()?.to_string_lossy()
            );
            let family = gpu
                .instance
                .get_physical_device_queue_family_properties(phys)
                .iter()
                .position(|q| {
                    q.queue_count > 0
                        && q.queue_flags
                            .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                })
                .context("no graphics+compute queue")? as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut f12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
            let mut f13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
            gpu.device = Some(
                gpu.instance.create_device(
                    phys,
                    &vk::DeviceCreateInfo::default()
                        .queue_create_infos(&queues)
                        .push_next(&mut f12)
                        .push_next(&mut f13),
                    None,
                )?,
            );
            let device = gpu.device.as_ref().unwrap();
            let queue = device.get_device_queue(family, 0);
            for semaphore in &mut gpu.binary {
                *semaphore = device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
            }
            let usage = vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::TRANSFER_SRC;
            gpu.buffer = device
                .create_buffer(&vk::BufferCreateInfo::default().size(16).usage(usage), None)?;
            let req = device.get_buffer_memory_requirements(gpu.buffer);
            let mem = gpu.instance.get_physical_device_memory_properties(phys);
            let coherent =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let kind = (0..mem.memory_type_count)
                .find(|&i| {
                    (req.memory_type_bits & (1 << i)) != 0
                        && mem.memory_types[i as usize]
                            .property_flags
                            .contains(coherent)
                })
                .context("no coherent fixture memory")?;
            gpu.memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(kind),
                None,
            )?;
            device.bind_buffer_memory(gpu.buffer, gpu.memory, 0)?;
            let ptr = device.map_memory(gpu.memory, 0, 16, vk::MemoryMapFlags::empty())?;
            ptr.cast::<u8>().write_bytes(0, 16);
            device.unmap_memory(gpu.memory);
            gpu.layout =
                device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)?;
            gpu.shader = device.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(EMPTY_COMPUTE),
                None,
            )?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(gpu.shader)
                .name(std::ffi::CStr::from_bytes_with_nul(b"main\0")?);
            gpu.pipeline = device
                .create_compute_pipelines(
                    sv_vkcore::pipeline_cache::handle(&device),
                    &[vk::ComputePipelineCreateInfo::default()
                        .stage(stage)
                        .layout(gpu.layout)],
                    None,
                )
                .map_err(|(made, e)| {
                    for p in made {
                        device.destroy_pipeline(p, None);
                    }
                    e
                })?[0];

            let mut ledger = CompletionLedger::default();
            ledger.install_timelines(device)?;
            let checked = (|| -> Result<()> {
                let mut commands = FrameCommands::new(device, queue, family)?;
                let key = commands.begin(0)?.context("first recording")?.key();
                let src = BufferRange {
                    buffer: gpu.buffer,
                    buffer_size: 16,
                    usage,
                    offset: 0,
                    size: 4,
                };
                let dst = BufferRange { offset: 8, ..src };
                let fill = |dst, word| Work::ClearBuffer { dst, word };
                let owners: [Arc<dyn Send + Sync>; 1] = [Arc::new(())];
                let weak = Arc::downgrade(&owners[0]);
                assert!(
                    record_engine_work(
                        device,
                        &mut commands,
                        key,
                        &[
                            fill(BufferRange { offset: 4, ..src }, 0xBAD),
                            fill(BufferRange { offset: 15, ..src }, 0),
                        ],
                        &owners
                    )
                    .is_err()
                );
                let xfer = vk::PipelineStageFlags2::ALL_TRANSFER;
                let write = vk::AccessFlags2::TRANSFER_WRITE;
                let barrier = |stage, access| {
                    Work::Barrier(
                        vk::MemoryBarrier2::default()
                            .src_stage_mask(xfer)
                            .src_access_mask(write)
                            .dst_stage_mask(stage)
                            .dst_access_mask(access),
                    )
                };
                record_engine_work(
                    device,
                    &mut commands,
                    key,
                    &[
                        fill(src, 0x1337cafe),
                        Work::Dispatch {
                            pipeline: gpu.pipeline,
                            layout: gpu.layout,
                            sets_from_zero: &[],
                            groups: [1, 1, 1],
                            group_limits: props.limits.max_compute_work_group_count,
                        },
                        barrier(xfer, vk::AccessFlags2::TRANSFER_READ),
                        Work::CopyBuffer { src, dst },
                        barrier(vk::PipelineStageFlags2::HOST, vk::AccessFlags2::HOST_READ),
                    ],
                    &owners,
                )?;
                drop(owners);
                assert!(weak.upgrade().is_some());

                let last = AtomicU64::new(0);
                let refuse =
                    submit_published_lane(&mut ledger, &last, 0, BinarySync::default(), |_| {
                        anyhow::bail!("mock rejected queue submit")
                    });
                assert!(matches!(refuse, Err::<(), _>(_)));
                assert_eq!(last.load(Ordering::Acquire), 0);
                assert_eq!(ledger.is_complete(1)?, None);
                let mismatched = AtomicU64::new(5);
                assert!(
                    submit_published_lane::<()>(
                        &mut ledger,
                        &mismatched,
                        0,
                        BinarySync::default(),
                        |_| panic!("mismatch submitted")
                    )
                    .is_err()
                );

                let (available, rendered) = (gpu.binary[0], gpu.binary[1]);
                device.queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().signal_semaphores(&[available])],
                    vk::Fence::null(),
                )?;
                let submitted = submit_published_lane(
                    &mut ledger,
                    &last,
                    0,
                    BinarySync {
                        waits: &[available],
                        stages: &[vk::PipelineStageFlags::ALL_COMMANDS],
                        signals: &[rendered],
                    },
                    |sync| commands.submit(key, sync),
                )?;
                assert_eq!(last.load(Ordering::Acquire), 1);
                device.queue_submit(
                    queue,
                    &[vk::SubmitInfo::default()
                        .wait_semaphores(&[rendered])
                        .wait_dst_stage_mask(&[vk::PipelineStageFlags::ALL_COMMANDS])],
                    vk::Fence::null(),
                )?;
                assert!(commands.wait_complete(submitted, 5_000_000_000)?);
                assert_eq!(ledger.is_complete(1)?, Some(true));
                assert!(weak.upgrade().is_none());
                assert!(record_engine_work(device, &mut commands, key, &[], &[]).is_err());
                let ptr = device.map_memory(gpu.memory, 0, 16, vk::MemoryMapFlags::empty())?;
                let words = ptr.cast::<[u32; 4]>().read();
                device.unmap_memory(gpu.memory);
                assert_eq!(words, [0x1337cafe, 0, 0x1337cafe, 0]);

                for lane in 8..=12 {
                    let last = AtomicU64::new(join(lane, 0));
                    assert_eq!(ledger.issue_empty(lane, 1)?, join(lane, 1));
                    last.store(join(lane, 1), Ordering::Release);
                    let frame = commands
                        .begin(lane as u32)?
                        .context("native offscreen recording")?;
                    record_engine_work(
                        device,
                        &mut commands,
                        frame.key(),
                        &[Work::Dispatch {
                            pipeline: gpu.pipeline,
                            layout: gpu.layout,
                            sets_from_zero: &[],
                            groups: [1, 1, 1],
                            group_limits: props.limits.max_compute_work_group_count,
                        }],
                        &[],
                    )?;
                    let receipt = submit_published_lane(
                        &mut ledger,
                        &last,
                        lane,
                        BinarySync::default(),
                        |sync| commands.submit(frame.key(), sync),
                    )?;
                    assert_eq!(last.load(Ordering::Acquire), join(lane, 2));
                    assert!(commands.wait_complete(receipt, 5_000_000_000)?);
                    assert_eq!(ledger.is_complete(join(lane, 2))?, Some(true));
                }
                Ok(())
            })();
            let cleanup = ledger.release_timelines();
            checked?;
            cleanup?;
        }
        Ok(())
    }
}
