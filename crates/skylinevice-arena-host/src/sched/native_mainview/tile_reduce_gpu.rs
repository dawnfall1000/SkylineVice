//! Offscreen execution of the mounted CS2706. Verify both material planes
//! and all 480 indirect dwords after the same submission completes.
use super::tile_formats;
use crate::{
    startup_deferred_tiled_vk::{Binding, Resource, StageBindings, TiledPipeline},
    startup_effect_readiness::PassStages,
    startup_reader_chokes::{Lease, Recording},
};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::sync::Arc;
use sv_shader::{Comp, DescKind, ImageDim, Lowered, ResourcePath};
use sv_vkcore::{
    vk_buffers::OwnedBuffer,
    vk_memory,
    vk_targets::{AttachmentSpec, OwnedAttachment, StartupClear},
};

// The input images include poisoned padding beyond F11's logical extent.
// An unclamped read would make bit 28 and group 3 leak into the last cells.
const WIDTH: usize = 17;
const HEIGHT: usize = 10;
const X: usize = WIDTH.div_ceil(8);
const Y: usize = HEIGHT.div_ceil(8);
const PIXELS: usize = X * Y * 64;

fn fixture() -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut masks = [0u32; PIXELS];
    let mut groups = [0u8; PIXELS];
    for y in 0..Y * 8 {
        for x in 0..X * 8 {
            if x >= WIDTH || y >= HEIGHT {
                masks[y * X * 8 + x] = 1 << 28;
                groups[y * X * 8 + x] = 8;
            }
        }
    }
    // Different lanes supply different bits. The two cross terms for
    // cell zero must also be activated. Cell one is deliberately empty.
    for (x, y, mask, group) in [
        (0, 0, 1, 1),
        (7, 7, 1 << 20, 2),
        (16, 6, 1 << 9, 4),
        (2, 9, 1 << 8, 2),
        (15, 8, 1 << 24, 1),
        (16, 9, 1 << 29, 8),
    ] {
        masks[y * X * 8 + x] = mask;
        groups[y * X * 8 + x] = group;
    }
    let inputs = [masks.map(u32::to_le_bytes).concat(), groups.to_vec()].concat();
    let reduced = [
        [1u32 | (1 << 20), 0, 1 << 9, 1 << 8, 1 << 24, 1 << 29]
            .map(u32::to_le_bytes)
            .concat(),
        vec![3, 0, 4, 2, 1, 8],
    ]
    .concat();
    let mut args = Vec::new();
    for index in 0..120u32 {
        // Distinct firstVertex and firstInstance expose collateral writes.
        args.extend(
            [18, 0, 0x51000000 + index, 0x52000000 + index]
                .map(u32::to_le_bytes)
                .concat(),
        );
    }
    let mut expected = args.clone();
    for index in [0, 20, 30, 50, 69, 38, 24, 119] {
        expected[index * 16 + 4..index * 16 + 8].copy_from_slice(&1u32.to_le_bytes());
    }
    (inputs, reduced, args, expected)
}

fn mounted() -> Result<Lowered> {
    let db = tile_formats::retail::mounted_effect()?;
    let pass = db
        .effect("tiled_lighting")
        .and_then(|e| e.pass(1, 3))
        .context("missing material reduction")?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("material reduction is not compute")
    };
    ensure!(
        (id.family, id.ordinal) == (5, 2706),
        "unexpected pass {id:?}"
    );
    let input = sv_shader::fxdb::pass_stage_input(&db, &pass.stages, id)?;
    ensure!(
        sv_shader::fnv1a64(input.code) == 0x69e4b997289c5eb0,
        "changed CS2706 code"
    );
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    tile_formats::reduction(&mut hints);
    let shader = sv_shader::lower_with_reflection(&input, &Default::default(), &hints)?;
    tile_formats::verify(&shader.descriptors, true)?;
    ensure!(
        shader.descriptors.len() == 6 && shader.workgroup == Some([8, 8, 1]),
        "unexpected CS2706 interface {:?}",
        shader.workgroup
    );
    Ok(shader)
}

struct Fixture {
    device: Device,
    pool: vk::CommandPool,
    fence: vk::Fence,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_command_pool(self.pool, None);
            vk_memory::retire_device(&self.device);
            self.device.destroy_device(None);
        }
    }
}

#[test]
#[ignore = "requires local retail FXDB and a physical Vulkan 1.3 GPU"]
fn mounted_cs2706_reduces_ragged_masks_and_activates_draws() -> Result<()> {
    let (inputs, reduced, initial, expected) = fixture();
    run_reduction(
        mounted,
        [WIDTH as u32, HEIGHT as u32],
        &inputs,
        &reduced,
        Some((&initial, &expected)),
    )
}

/// Both mounted reductions use the same F11 extent pair and 8x8 grid.
/// Only the material variant publishes indirect records.
pub(super) fn run_reduction(
    load: fn() -> Result<Lowered>,
    extent: [u32; 2],
    inputs: &[u8],
    reduced: &[u8],
    arguments: Option<(&[u8], &[u8])>,
) -> Result<()> {
    let entry = unsafe { ash::Entry::load()? };
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
    let instance = unsafe {
        entry.create_instance(
            &vk::InstanceCreateInfo::default().application_info(&app),
            None,
        )?
    };
    let result = run(&instance, load, extent, inputs, reduced, arguments);
    unsafe { instance.destroy_instance(None) };
    result
}

fn run(
    instance: &Instance,
    load: fn() -> Result<Lowered>,
    [width, height]: [u32; 2],
    inputs: &[u8],
    reduced: &[u8],
    arguments: Option<(&[u8], &[u8])>,
) -> Result<()> {
    let (physical, family) = unsafe { instance.enumerate_physical_devices()? }
        .into_iter()
        .find_map(|p| unsafe {
            let props = instance.get_physical_device_properties(p);
            if props.api_version < vk::API_VERSION_1_3
                || !matches!(
                    props.device_type,
                    vk::PhysicalDeviceType::DISCRETE_GPU | vk::PhysicalDeviceType::INTEGRATED_GPU
                )
            {
                return None;
            }
            instance
                .get_physical_device_queue_family_properties(p)
                .iter()
                .position(|f| {
                    f.queue_flags
                        .contains(vk::QueueFlags::COMPUTE | vk::QueueFlags::GRAPHICS)
                })
                .map(|i| (p, i as u32))
        })
        .context("requires Vulkan 1.3 GPU")?;
    let mut fp = vk::PhysicalDeviceFloatControlsProperties::default();
    unsafe {
        instance.get_physical_device_properties2(
            physical,
            &mut vk::PhysicalDeviceProperties2::default().push_next(&mut fp),
        )
    };
    // Both ignored tests can be selected in one run.
    static LOWER: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = LOWER.lock().unwrap_or_else(|e| e.into_inner());
    let previous = sv_shader::builder::device_fp32_denorm_flush();
    sv_shader::builder::set_device_fp32_denorm_flush(fp.shader_denorm_flush_to_zero_float32 != 0);
    let lowered = load();
    sv_shader::builder::set_device_fp32_denorm_flush(previous);
    drop(guard);
    let shader = &lowered?;
    let queues = [vk::DeviceQueueCreateInfo::default()
        .queue_family_index(family)
        .queue_priorities(&[1.0])];
    let mut features13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
    let features = unsafe { instance.get_physical_device_features(physical) };
    let create = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queues)
        .enabled_features(&features)
        .push_next(&mut features13);
    let mut gpu = Fixture {
        device: unsafe { instance.create_device(physical, &create, None)? },
        pool: vk::CommandPool::null(),
        fence: vk::Fence::null(),
    };
    let device = &gpu.device;
    let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
    vk_memory::register_device(device, &limits, vk::API_VERSION_1_3);
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    let queue = unsafe { device.get_device_queue(family, 0) };
    gpu.pool = unsafe {
        device.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(family),
            None,
        )?
    };
    gpu.fence = unsafe { device.create_fence(&vk::FenceCreateInfo::default(), None)? };
    let commands = unsafe {
        device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(gpu.pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1),
        )?
    };
    let command = commands[0];
    let pipeline = TiledPipeline::build(
        instance,
        physical,
        device,
        &features,
        std::slice::from_ref(shader),
        None,
    )?;
    let grid = [width.div_ceil(8), height.div_ceil(8), 1];
    let cells = grid[0] as usize * grid[1] as usize;
    let mut constants = [0u8; 0xe0];
    constants[0x10..0x20].copy_from_slice(
        &[grid[0], grid[1], width, height]
            .map(u32::to_le_bytes)
            .concat(),
    );
    let host = |bytes: &[u8], usage| -> Result<OwnedBuffer> {
        let mut b = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                bytes.len() as u64,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?
        };
        unsafe { b.write_full(bytes)? };
        Ok(b)
    };
    use vk::{BufferUsageFlags as B, ImageLayout as Layout, ImageUsageFlags as I};
    let upload = host(inputs, B::TRANSFER_SRC)?;
    let mut readback = host(&vec![0xcc; reduced.len()], B::TRANSFER_DST)?;
    let common = Arc::new(host(&constants, B::STORAGE_BUFFER)?);
    let args = if let Some((initial, expected)) = arguments {
        ensure!(
            initial.len() == 1920 && expected.len() == initial.len(),
            "invalid argument fixture"
        );
        let mut b = host(initial, B::STORAGE_BUFFER | B::INDIRECT_BUFFER)?;
        let mapped = unsafe { b.map_coherent()? };
        Some((Arc::new(b), mapped, expected))
    } else {
        None
    };
    let range = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1);
    let mut planes = Vec::new();
    // City32b identified USER2+20 as the sampled mask and USER2+0 as
    // the group texture. Storage ordering is mask first, then group.
    let (offsets, formats, comp, clear): (&[u32], &[vk::Format], _, _) = match shader.key.ordinal {
        2706 if args.is_some() => (
            &[0x20, 0, 0x50, 0x70],
            &[vk::Format::R32_UINT, vk::Format::R8_UINT],
            Comp::Uint,
            StartupClear::UintColor([0xff; 4]),
        ),
        2708 if args.is_none() => (
            &[0, 0x20],
            &[vk::Format::R8_UNORM],
            Comp::Float,
            StartupClear::Color([0.5; 4]),
        ),
        other => bail!("invalid reduction fixture for CS{other}"),
    };
    let pair_count = formats.len();
    let bytes = if pair_count == 2 { 5 } else { 1 };
    ensure!(
        cells > 0 && inputs.len() == cells * 64 * bytes && reduced.len() == cells * bytes,
        "wrong reduction data size for grid {grid:?}"
    );
    for i in 0..offsets.len() {
        let scale = if i < pair_count { 8 } else { 1 };
        let spec = AttachmentSpec {
            extent: vk::Extent2D {
                width: grid[0] * scale,
                height: grid[1] * scale,
            },
            format: formats[i % pair_count],
            usage: I::TRANSFER_DST
                | if i < pair_count {
                    I::SAMPLED
                } else {
                    I::STORAGE | I::TRANSFER_SRC
                },
            samples: vk::SampleCountFlags::TYPE_1,
            range,
            clear,
        };
        planes.push(Arc::new(unsafe {
            OwnedAttachment::create(instance, physical, device, spec)?
        }));
    }

    let f11 = ResourcePath {
        user_sgpr: 0,
        chain: vec![(0x1288, false)],
        byte: 0,
        dynamic: false,
    };
    let indirect = ResourcePath::user(2, 0x40);
    let mut bindings = Vec::new();
    for d in &shader.descriptors {
        let (resource, lease): (Resource, Lease) = if let Some(i) = offsets
            .iter()
            .position(|&at| d.source == ResourcePath::user(2, at))
        {
            let p = &planes[i];
            (
                Resource::Image {
                    info: vk::DescriptorImageInfo::default()
                        .image_view(p.view)
                        .image_layout(if i < pair_count {
                            Layout::SHADER_READ_ONLY_OPTIMAL
                        } else {
                            Layout::GENERAL
                        }),
                    format: p.spec.format,
                    comp,
                    dim: ImageDim::D2,
                    arrayed: false,
                    multisampled: false,
                    storage: i >= pair_count,
                    mip_count: 1,
                },
                p.clone(),
            )
        } else {
            ensure!(
                d.kind == DescKind::StorageBuffer,
                "unexpected descriptor {d:?}"
            );
            let b = if d.source == f11 && !d.writable {
                &common
            } else if d.source == indirect && d.writable {
                &args.as_ref().context("missing argument fixture")?.0
            } else {
                bail!("unexpected buffer {d:?}")
            };
            (
                Resource::Buffer(
                    vk::DescriptorBufferInfo::default()
                        .buffer(b.handle())
                        .range(b.size()),
                ),
                b.clone(),
            )
        };
        bindings.push(Binding {
            binding: d.binding,
            source: d.source.clone(),
            resource,
            lease,
        });
    }
    let mut push = vec![0; shader.push.dwords as usize];
    ensure!(
        shader.descriptors.iter().any(|d| d.source == f11),
        "missing F11"
    );
    for field in &shader.push.fields {
        if field.name == "user" {
            continue;
        }
        let args_id = shader
            .descriptors
            .iter()
            .find(|d| d.source == indirect)
            .context("missing arguments")?
            .binding;
        ensure!(
            field.dwords == 1 && field.name == format!("buffer_stride_{args_id}"),
            "unexpected push field {field:?}"
        );
        push[field.at as usize] = 4;
    }
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &bindings,
        push: &push,
    }])?;
    use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
    let barrier = |plane: &OwnedAttachment, old, new, src, dst| {
        let stages = S::ALL_TRANSFER | S::COMPUTE_SHADER;
        let barriers = [vk::ImageMemoryBarrier2::default()
            .image(plane.image)
            .subresource_range(range)
            .old_layout(old)
            .new_layout(new)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .src_stage_mask(stages)
            .dst_stage_mask(stages)
            .src_access_mask(src)
            .dst_access_mask(dst)];
        unsafe {
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&barriers),
            )
        };
    };
    let transfer = |p: &OwnedAttachment, offset: usize| {
        vk::BufferImageCopy::default()
            .buffer_offset(offset as u64)
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_extent(vk::Extent3D {
                width: p.spec.extent.width,
                height: p.spec.extent.height,
                depth: 1,
            })
    };
    let mut leases = Vec::new();
    let mut retain = |lease: Lease| {
        leases.push(lease);
        Ok(())
    };
    let mut rec = Recording {
        device,
        command,
        frame: 1,
        key: None,
        dynamic_rendering: false,
        retain: &mut retain,
    };
    // SAFETY: all resources and descriptor leases stay alive until the fence.
    // On a wait failure, drain the device before returning the error.
    unsafe {
        device.begin_command_buffer(command, &vk::CommandBufferBeginInfo::default())?;
        for (i, p) in planes.iter().enumerate() {
            let dest = Layout::TRANSFER_DST_OPTIMAL;
            barrier(p, Layout::UNDEFINED, dest, A::NONE, A::TRANSFER_WRITE);
            if i < pair_count {
                device.cmd_copy_buffer_to_image(
                    command,
                    upload.handle(),
                    p.image,
                    dest,
                    &[transfer(p, i * cells * 64 * 4)],
                );
                barrier(
                    p,
                    dest,
                    Layout::SHADER_READ_ONLY_OPTIMAL,
                    A::TRANSFER_WRITE,
                    A::SHADER_SAMPLED_READ,
                );
            } else {
                device.cmd_clear_color_image(
                    command,
                    p.image,
                    dest,
                    &clear.as_vulkan().color,
                    &[range],
                );
                barrier(
                    p,
                    dest,
                    Layout::GENERAL,
                    A::TRANSFER_WRITE,
                    A::SHADER_STORAGE_WRITE,
                );
            }
        }
        prepared.validate_dispatch(&rec, grid)?;
        prepared.dispatch(&mut rec, grid)?;
        for (i, p) in planes[pair_count..].iter().enumerate() {
            let source = Layout::TRANSFER_SRC_OPTIMAL;
            barrier(
                p,
                Layout::GENERAL,
                source,
                A::SHADER_STORAGE_WRITE | A::TRANSFER_WRITE,
                A::TRANSFER_READ,
            );
            device.cmd_copy_image_to_buffer(
                command,
                p.image,
                source,
                readback.handle(),
                &[transfer(p, i * cells * 4)],
            );
        }
        let host_read = [vk::MemoryBarrier2::default()
            .src_stage_mask(S::ALL_TRANSFER | S::COMPUTE_SHADER)
            .src_access_mask(A::TRANSFER_WRITE | A::SHADER_STORAGE_WRITE)
            .dst_stage_mask(S::HOST)
            .dst_access_mask(A::HOST_READ)];
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().memory_barriers(&host_read),
        );
        device.end_command_buffer(command)?;
        device.queue_submit(
            queue,
            &[vk::SubmitInfo::default().command_buffers(&commands)],
            gpu.fence,
        )?;
        if let Err(e) = device.wait_for_fences(&[gpu.fence], true, 30_000_000_000) {
            let _ = device.device_wait_idle();
            return Err(e.into());
        }
    }
    let mut errors = Vec::new();
    let mut check = |name: &str, actual: &[u8], want: &[u8]| {
        if let Some(i) = actual.iter().zip(want).position(|(a, b)| a != b) {
            errors.push(format!(
                "{name} byte {i:#x}: got {:#04x} expected {:#04x}",
                actual[i], want[i]
            ));
        }
    };
    // SAFETY: these coherent allocations have no outstanding device users.
    let pixels = unsafe { std::slice::from_raw_parts(readback.map_coherent()?, reduced.len()) };
    if let Some((_, arg_bytes, expected)) = &args {
        check("mask", &pixels[..4 * cells], &reduced[..4 * cells]);
        check("groups", &pixels[4 * cells..], &reduced[4 * cells..]);
        let commands = unsafe { std::slice::from_raw_parts(*arg_bytes, expected.len()) };
        check("indirect", commands, expected);
    } else {
        check("auxiliary", pixels, reduced);
    }
    if !unsafe { common.readback_matches(&constants)? } {
        errors.push("F11 changed".into());
    }
    ensure!(
        errors.is_empty(),
        "CS{} readback {}",
        shader.key.ordinal,
        errors.join("; ")
    );
    Ok(())
}
