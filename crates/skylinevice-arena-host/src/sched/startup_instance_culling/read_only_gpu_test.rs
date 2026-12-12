//! CS619 descriptor validation and offscreen CS621 readback. Requires the local retail dump, a discrete
//! Vulkan 1.3 device and the Khronos validation layer. Run this ignored test
//! alone because shader lowering uses a process-wide float control setting.

use super::prop_pipeline::{self, WorkRecords};
use super::read_items::{Addresses, encode};
use anyhow::{Context, Result, ensure};
use ash::{Device, Entry, Instance, vk};
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages};

struct RestoreFlush(bool);

impl Drop for RestoreFlush {
    fn drop(&mut self) {
        sv_shader::builder::set_device_fp32_denorm_flush(self.0);
    }
}

fn mounted_effect() -> Result<EffectReadiness> {
    let mut file = sv_core::dump::open_shaders_rpf()?;
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0e90_0dbf];
    file.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let db = decode_mode_one(
        MountedMember {
            expected_path: path,
            opened_path: path,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes,
    )
    .map_err(|e| anyhow::anyhow!("decode mounted FXDB: {e:?}"))?;
    EffectReadiness::build_for_effect(Arc::new(db), false, "InstanceCulling")
        .map_err(|e| anyhow::anyhow!("InstanceCulling at {:#x}: {:?}", e.offset, e.reason))
}

fn mounted_shader(
    ready: &EffectReadiness,
    flush: bool,
    pass_index: usize,
    ordinal: u32,
    expected_hash: u64,
) -> Result<sv_shader::Lowered> {
    let pass = ready
        .effect("InstanceCulling")
        .context("missing InstanceCulling")?
        .passes
        .get(pass_index)
        .with_context(|| format!("missing InstanceCulling pass {pass_index}"))?;
    let PassStages::Compute(id) = &pass.stages else {
        anyhow::bail!("pass {pass_index} is not compute")
    };
    ensure!(
        id.family == 5 && id.ordinal == ordinal,
        "unexpected mounted stage {id:?}"
    );
    let input = sv_shader::fxdb::pass_stage_input(ready, &pass.stages, *id)?;
    let hash = sv_shader::fnv1a64(input.code);
    ensure!(
        hash == expected_hash,
        "unexpected CS{ordinal} code hash {hash:#018x}"
    );
    let _restore = RestoreFlush(sv_shader::builder::device_fp32_denorm_flush());
    sv_shader::builder::set_device_fp32_denorm_flush(flush);
    sv_shader::lower(&input, &sv_shader::Options::default())
}

const BYTES: usize = 4096;
const PUSH: [u32; 9] = [0, 0, 0, 0, 0, 0, 0, 4, 16];
const GROUPS: [u32; 3] = [1, 1, 1];
const NAMES: [&str; 8] = [
    "work list",
    "read blob",
    "read blob array[0]",
    "writable",
    "counter",
    "selection",
    "work records",
    "strides",
];
// Set 0 binding 2 is a one-element runtime array aliasing binding 1.
const BUFFER: [usize; 8] = [0, 1, 1, 2, 3, 4, 5, 6];
type Block = [u32; BYTES / 4];

type Blocks = [Block; 7];

fn fixture(detailed: bool) -> Result<(Blocks, Blocks)> {
    const MAX: u32 = u32::MAX;
    const ITEM: u32 = 92;
    const PHASE: u32 = 256;
    const CONSTANTS: u32 = 1280;
    const DIRECT: u32 = 1536;
    const TRIPLES: u32 = 1792;
    const ROW: u32 = 64;
    let mut blocks = [[0; BYTES / 4]; 7];
    let [work, blob, writable, counter, _, _, strides] = &mut blocks;
    let put = |buf: &mut Block, offset: u32, values: &[u32]| {
        let start = (offset / 4) as usize;
        buf[start..start + values.len()].copy_from_slice(values);
    };
    put(work, 0, &[ITEM]);
    let (base, flags, lanes, triple) = if detailed {
        (3u32, 10, 4, [1, 0x0300_0002, 65])
    } else {
        (0u32, 8, 1, [0, 1, 0])
    };
    let record = encode(
        &[0, 1, 1, 0, 64, base, 1, 0],
        &[2, 0, 1, lanes],
        &[256, MAX, MAX, MAX, MAX],
        Addresses {
            worker: PHASE,
            shared: PHASE,
            constants: CONSTANTS,
            rows: ROW,
            mask: MAX,
            direct: DIRECT,
            counts: MAX,
            triples: TRIPLES,
            arguments: 0,
        },
    )?;
    put(blob, ITEM, &record);
    put(blob, PHASE + 0x114, &[flags]);
    put(blob, CONSTANTS + 0x48, &[(-1.0f32).to_bits(); 4]);
    put(blob, CONSTANTS + 0x68, &[0, 1, 1, 1, 1, 0, 1, 1, base]);
    put(
        blob,
        DIRECT + 0x30,
        &[1.0f32.to_bits(), 0, 1.0f32.to_bits()],
    );
    put(blob, TRIPLES, &triple);
    put(writable, 0, &[0, 1, 0, 0]);
    put(writable, ROW, &[3, 0, 0, 0, 0, 0]);
    put(counter, 0, &[0, 1, 1]);
    put(strides, 0, &[1, 4]);
    // Reference readbacks: world63w_dispatch and world63w_detail2. Start
    // from every uploaded dword so stray writes outside these spans also fail.
    let mut expected = blocks;
    let [_, _, writable, counter, selection, records, _] = &mut expected;
    for lane in 0..lanes {
        put(writable, ROW + lane * 24 + 4, &[1]);
        put(writable, 256 + lane * 4, &[0xffff_0000]);
        if detailed {
            let index = base + lane;
            selection[index as usize] = 65;
            for part in 0..2 {
                put(
                    records,
                    (lane * 2 + part) * 16,
                    &[0x0060_0001, index << 22, 0x60, part * 64],
                );
            }
        }
    }
    if detailed {
        counter[0] = 2 * lanes;
    } else {
        writable[0] = 1;
    }
    Ok((blocks, expected))
}

// Keep the production binding alive through queue completion, even on errors.
struct Resources<'a> {
    buffers: Vec<vk::Buffer>,
    allocations: Vec<vk::DeviceMemory>,
    bound: Vec<prop_pipeline::Bound>,
    commands: vk::CommandPool,
    image: vk::Image,
    image_memory: vk::DeviceMemory,
    view: vk::ImageView,
    device: &'a Device,
}

impl Drop for Resources<'_> {
    fn drop(&mut self) {
        let device = self.device;
        // SAFETY: this test owns the device. Release command buffers and
        // descriptor owners before their resources, including on early errors.
        unsafe {
            let _ = device.device_wait_idle();
            device.destroy_command_pool(self.commands, None);
            self.bound.clear();
            device.destroy_image_view(self.view, None);
            device.destroy_image(self.image, None);
            device.free_memory(self.image_memory, None);
            for &buffer in &self.buffers {
                device.destroy_buffer(buffer, None);
            }
            for &allocation in &self.allocations {
                device.free_memory(allocation, None);
            }
            device.destroy_device(None);
        }
    }
}

unsafe fn create_sampled_image(
    dev: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    r: &mut Resources<'_>,
) -> Result<()> {
    // SAFETY: new handles are immediately tracked for cleanup. CS619 only
    // creates descriptors here, so no command accesses the undefined pixels.
    unsafe {
        let format = vk::Format::R32_SFLOAT;
        r.image = dev.create_image(
            &vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(vk::Extent3D {
                    width: 4,
                    height: 4,
                    depth: 1,
                })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(vk::ImageUsageFlags::SAMPLED),
            None,
        )?;
        let req = dev.get_image_memory_requirements(r.image);
        let ty = (0..memory.memory_type_count)
            .find(|&i| {
                req.memory_type_bits & (1 << i) != 0
                    && memory.memory_types[i as usize]
                        .property_flags
                        .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            })
            .context("no device-local memory for CS619 sampled image")?;
        r.image_memory = dev.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(ty),
            None,
        )?;
        dev.bind_image_memory(r.image, r.image_memory, 0)?;
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        r.view = dev.create_image_view(
            &vk::ImageViewCreateInfo::default()
                .image(r.image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format)
                .subresource_range(range),
            None,
        )?;
    }
    Ok(())
}

unsafe fn run(instance: &Instance) -> Result<()> {
    // SAFETY: the live instance and its selected device outlive all resources.
    unsafe {
        let physical = instance
            .enumerate_physical_devices()?
            .into_iter()
            .find(|&p| {
                instance.get_physical_device_properties(p).device_type
                    == vk::PhysicalDeviceType::DISCRETE_GPU
            })
            .context("no discrete Vulkan GPU")?;
        let props = instance.get_physical_device_properties(physical);
        println!(
            "CS621 main device={:?} groups={GROUPS:?} local=[64,1,1] push={PUSH:?}",
            props.device_name_as_c_str()?
        );
        let mut fp = vk::PhysicalDeviceFloatControlsProperties::default();
        instance.get_physical_device_properties2(
            physical,
            &mut vk::PhysicalDeviceProperties2::default().push_next(&mut fp),
        );
        let flush = fp.shader_denorm_flush_to_zero_float32 != 0;
        let family = instance
            .get_physical_device_queue_family_properties(physical)
            .iter()
            .position(|q| q.queue_flags.contains(vk::QueueFlags::COMPUTE))
            .context("no compute queue")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let features = vk::PhysicalDeviceFeatures::default()
            .shader_image_gather_extended(true)
            .shader_storage_buffer_array_dynamic_indexing(true);
        let mut features12 = vk::PhysicalDeviceVulkan12Features::default()
            .runtime_descriptor_array(true)
            .descriptor_binding_partially_bound(true)
            .shader_storage_buffer_array_non_uniform_indexing(true)
            .shader_sampled_image_array_non_uniform_indexing(true);
        let device = instance.create_device(
            physical,
            &vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_features(&features)
                .push_next(&mut features12),
            None,
        )?;
        let memory = instance.get_physical_device_memory_properties(physical);
        let mut r = Resources {
            device: &device,
            buffers: Vec::new(),
            allocations: Vec::new(),
            bound: Vec::new(),
            commands: vk::CommandPool::null(),
            image: vk::Image::null(),
            image_memory: vk::DeviceMemory::null(),
            view: vk::ImageView::null(),
        };
        dispatch(&device, &memory, family, &mut r, &props.limits, flush)
    }
}

unsafe fn dispatch(
    dev: &Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    family: u32,
    r: &mut Resources<'_>,
    limits: &vk::PhysicalDeviceLimits,
    flush: bool,
) -> Result<()> {
    // SAFETY: each buffer uses its queried requirements. All executions are
    // serialized by queue_wait_idle, with no mapped host access while pending.
    unsafe {
        let ready = mounted_effect()?;
        create_sampled_image(dev, memory, r)?;
        for _ in 0..7 {
            let buffer = dev.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(BYTES as u64)
                    .usage(vk::BufferUsageFlags::STORAGE_BUFFER),
                None,
            )?;
            r.buffers.push(buffer);
            let req = dev.get_buffer_memory_requirements(buffer);
            let flags =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let ty = (0..memory.memory_type_count)
                .find(|&i| {
                    req.memory_type_bits & (1 << i) != 0
                        && memory.memory_types[i as usize]
                            .property_flags
                            .contains(flags)
                })
                .context("no coherent host-visible storage memory")?;
            let allocation = dev.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(ty),
                None,
            )?;
            r.allocations.push(allocation);
            dev.bind_buffer_memory(buffer, allocation, 0)?;
        }
        let stage = vk::ShaderStageFlags::COMPUTE;
        let push = PUSH.map(u32::to_le_bytes).concat();
        r.commands = dev.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(family),
            None,
        )?;
        // A separate command buffer per layout. Only the fully bound layout
        // is resubmitted, and only after its previous execution has completed.
        for mode in [WorkRecords::Bound, WorkRecords::Unused] {
            let omitted = matches!(mode, WorkRecords::Unused);
            let mut buffers = BUFFER.map(|i| r.buffers[i]);
            if omitted {
                // A zero-ID triple bypasses the work-record stores. Keep the
                // original allocation as an untouched readback control.
                buffers[6] = vk::Buffer::null();
            }
            let sources = [buffers[1]];
            let pipeline = prop_pipeline::pipeline(dev, limits, 1, mode, || {
                mounted_shader(&ready, flush, 2, 621, 0x0a17_04d6_bc4a_1989)
            })?;
            // Keep both same-count variants live to expose cross-stage cache collisions.
            let sampled = prop_pipeline::pipeline619(dev, limits, 1, 1, mode, || {
                mounted_shader(&ready, flush, 0, 619, 0x81ce_f02d_99e1_1681)
            })?;
            ensure!(
                !Arc::ptr_eq(&pipeline, &sampled),
                "CS619 and CS621 shared a pipeline"
            );
            let mut singles = [buffers[1]; 12];
            singles[2] = vk::Buffer::null();
            singles[4] = vk::Buffer::null();
            singles[9] = buffers[6];
            r.bound.push(prop_pipeline::bind619(
                dev,
                sampled,
                singles,
                &sources,
                &[r.view],
            )?);
            println!("CS619 sampled descriptor validated for {mode:?}");
            r.bound
                .push(prop_pipeline::bind(dev, pipeline, buffers, &sources)?);
            let bound = r.bound.last().context("missing CS621 binding")?;
            let commands = dev.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(r.commands)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?;
            let cmd = commands[0];
            dev.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default())?;
            let compute = vk::PipelineBindPoint::COMPUTE;
            dev.cmd_bind_pipeline(cmd, compute, bound.pipeline.handle);
            dev.cmd_bind_descriptor_sets(cmd, compute, bound.pipeline.layout, 0, &[bound.set], &[]);
            dev.cmd_push_constants(cmd, bound.pipeline.layout, stage, 0, &push);
            // Queue submission makes the completed coherent host writes visible.
            dev.cmd_dispatch(cmd, GROUPS[0], GROUPS[1], GROUPS[2]);
            let barrier = vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ);
            dev.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[barrier],
                &[],
                &[],
            );
            dev.end_command_buffer(cmd)?;
            let queue = dev.get_device_queue(family, 0);
            let cases: &[bool] = if omitted { &[false] } else { &[false, true] };
            for &detailed in cases {
                let (before, expected) = fixture(detailed)?;
                for (&allocation, block) in r.allocations.iter().zip(&before) {
                    let ptr =
                        dev.map_memory(allocation, 0, BYTES as u64, vk::MemoryMapFlags::empty())?;
                    std::ptr::copy_nonoverlapping(block.as_ptr(), ptr.cast::<u32>(), block.len());
                    dev.unmap_memory(allocation);
                }
                dev.queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().command_buffers(&commands)],
                    vk::Fence::null(),
                )?;
                dev.queue_wait_idle(queue)?;

                for (binding, slot) in BUFFER.into_iter().enumerate() {
                    let allocation = r.allocations[slot];
                    let ptr =
                        dev.map_memory(allocation, 0, BYTES as u64, vk::MemoryMapFlags::empty())?;
                    let mut after = [0u32; BYTES / 4];
                    std::ptr::copy_nonoverlapping(
                        ptr.cast::<u32>(),
                        after.as_mut_ptr(),
                        after.len(),
                    );
                    dev.unmap_memory(allocation);
                    for (i, (&want, actual)) in expected[slot].iter().zip(after).enumerate() {
                        ensure!(
                            actual == want,
                            "CS621 detailed={detailed} omitted={omitted} binding {binding} {} byte {:#x}: expected {want:#010x}, got {actual:#010x}",
                            NAMES[binding],
                            i * 4
                        );
                    }
                }
            }
        }
        Ok(())
    }
}

#[test]
#[ignore = "requires a mounted retail dump, discrete Vulkan GPU and validation layer"]
fn mounted_cull_621_writes_native_ranges() -> Result<()> {
    // SAFETY: the loader and instance remain live through device cleanup.
    unsafe {
        let entry = Entry::load()?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let layers = [c"VK_LAYER_KHRONOS_validation".as_ptr()];
        let instance = entry.create_instance(
            &vk::InstanceCreateInfo::default()
                .application_info(&app)
                .enabled_layer_names(&layers),
            None,
        )?;
        let result = run(&instance);
        instance.destroy_instance(None);
        result
    }
}
