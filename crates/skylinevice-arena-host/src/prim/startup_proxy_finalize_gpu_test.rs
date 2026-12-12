//! Mounted meshlet_culling pass 19. Exercise the same lowering used by the title.
use super::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result};
use ash::{Entry, vk};
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use sv_effects::startup_effect_db::{MountedMember, decode_mode_one};
use sv_shader::{Comp, DescKind, Lowered};

fn mounted_stage() -> Result<Lowered> {
    let mut rpf = sv_core::dump::open_shaders_rpf()
        .context("set SKYLINEVICE_DUMP or SKYLINEVICE_SHADERS_RPF")?;
    rpf.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0e90_0dbf];
    rpf.read_exact(&mut bytes)?;
    let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let catalog = decode_mode_one(
        MountedMember {
            expected_path: path,
            opened_path: path,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes,
    )?;
    let db = EffectReadiness::build_for_effect(Arc::new(catalog), false, "meshlet_culling")?;
    let pass = db
        .effect("meshlet_culling")
        .context("missing meshlet_culling")?
        .passes
        .get(19)
        .context("missing pass 19")?;
    assert_eq!(pass.ordinal, 19);
    let id = StageId {
        family: 5,
        ordinal: 671,
    };
    assert!(matches!(pass.stages,PassStages::Compute(selected) if selected==id));
    let lowered = super::lower_pass_stage(&db, &pass.stages, id)?;
    assert_eq!(lowered.descriptors.len(), 3);
    for (binding, kind) in [
        DescKind::TexelBuffer {
            storage: false,
            comp: Comp::Uint,
        },
        DescKind::TexelBuffer {
            storage: true,
            comp: Comp::Uint,
        },
        DescKind::StorageBuffer,
    ]
    .into_iter()
    .enumerate()
    {
        let desc = &lowered.descriptors[binding];
        assert_eq!((desc.set, desc.binding), (0, binding as u32));
        assert_eq!(desc.kind, kind);
    }
    Ok(lowered)
}

const LIST: usize = 1024;
const ARGS: usize = 2048;
const ACTIVE: usize = 65;

fn input_words() -> Vec<u32> {
    let mut words = vec![0; 3072];
    for n in 0..=ACTIVE {
        let row = 100 - n;
        words[n] = row as u32 | ((n as u32 % 8) << 29);
        words[LIST + row] = [0x8000_0007, 0, 0x1234, 0xffff_ffff, 0x7fff_ffff][n % 5];
        words[ARGS + row * 4] = match n {
            0 => 150_000,
            10 => 0,
            _ => 129,
        };
        words[ARGS + row * 4 + 1] = 1;
    }
    words
}

fn verify_rows(initial: &[u32], actual: &[u32]) {
    let mut expected = initial.to_vec();
    for n in 0..ACTIVE {
        let row = 100 - n;
        let original = initial[LIST + row];
        let arg = ARGS + row * 4;
        let count = initial[arg].min(131_071);
        let selection = if original & 0x8000_0000 != 0 {
            original & 0x7fff
        } else {
            0x7fff
        };
        expected[LIST + row] = (count << 15) | selection;
        expected[arg..arg + 4].copy_from_slice(&[count.div_ceil(1 << (n % 8)), 1, 0, 0]);
    }
    // The second workgroup must stop before lane 65, including its nonzero count.
    for n in 0..=ACTIVE {
        let row = 100 - n;
        let arg = ARGS + row * 4;
        assert_eq!(actual[LIST + row], expected[LIST + row], "list lane {n}");
        assert_eq!(
            &actual[arg..arg + 4],
            &expected[arg..arg + 4],
            "args lane {n}"
        );
    }
    assert!(actual == expected, "input or unselected rows changed");
}

#[test]
#[ignore = "requires mounted PS5 shaders and a Vulkan 1.3 compute device"]
fn meshlet_culling_finalize_gpu() -> Result<()> {
    let lowered = mounted_stage()?;
    unsafe {
        let entry = Entry::load()?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = entry.create_instance(
            &vk::InstanceCreateInfo::default().application_info(&app),
            None,
        )?;
        let physical_devices = instance.enumerate_physical_devices()?;
        let selected = physical_devices.into_iter().find_map(|physical| {
            let features = instance.get_physical_device_features(physical);
            let format =
                instance.get_physical_device_format_properties(physical, vk::Format::R32_UINT);
            if instance
                .get_physical_device_properties(physical)
                .api_version
                < vk::API_VERSION_1_3
                || features.shader_storage_image_read_without_format == 0
                || features.shader_storage_image_write_without_format == 0
                || !format.buffer_features.contains(
                    vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER
                        | vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER,
                )
            {
                return None;
            }
            instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|features| features.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .map(|family| (physical, family as u32))
        });
        let (physical, family) = selected
            .context("no Vulkan 1.3 compute queue supporting formatless R32_UINT texel I/O")?;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.])];
        let features = vk::PhysicalDeviceFeatures::default()
            .shader_storage_image_read_without_format(true)
            .shader_storage_image_write_without_format(true);
        let device = instance.create_device(
            physical,
            &vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_features(&features),
            None,
        )?;

        let types = [
            vk::DescriptorType::UNIFORM_TEXEL_BUFFER,
            vk::DescriptorType::STORAGE_TEXEL_BUFFER,
            vk::DescriptorType::STORAGE_BUFFER,
        ];
        let cs = vk::ShaderStageFlags::COMPUTE;
        let bindings: Vec<_> = types
            .iter()
            .enumerate()
            .map(|(n, &t)| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(n as _)
                    .descriptor_count(1)
                    .descriptor_type(t)
                    .stage_flags(cs)
            })
            .collect();
        let set_layout = device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
            None,
        )?;
        let layout = device.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default()
                .set_layouts(&[set_layout])
                .push_constant_ranges(&[vk::PushConstantRange {
                    stage_flags: cs,
                    offset: 0,
                    size: 24,
                }]),
            None,
        )?;
        let pool = device.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&types.map(|ty| vk::DescriptorPoolSize {
                    ty,
                    descriptor_count: 1,
                })),
            None,
        )?;
        let sets = device.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(pool)
                .set_layouts(&[set_layout]),
        )?;

        let module = device.create_shader_module(
            &vk::ShaderModuleCreateInfo::default().code(&lowered.spirv),
            None,
        )?;
        let pipe = device
            .create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .layout(layout)
                    .stage(
                        vk::PipelineShaderStageCreateInfo::default()
                            .stage(cs)
                            .module(module)
                            .name(c"main"),
                    )],
                None,
            )
            .map_err(|(_, err)| err)?[0];
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
            | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER;

        // Three 4 KiB regions share one coherent allocation.
        let buffer = device.create_buffer(
            &vk::BufferCreateInfo::default().size(12288).usage(usage),
            None,
        )?;
        let req = device.get_buffer_memory_requirements(buffer);
        let props = instance.get_physical_device_memory_properties(physical);
        let memory_type = (0..props.memory_type_count)
            .find(|&n| {
                req.memory_type_bits & (1 << n) != 0
                    && props.memory_types[n as usize].property_flags.contains(
                        vk::MemoryPropertyFlags::HOST_COHERENT
                            | vk::MemoryPropertyFlags::HOST_VISIBLE,
                    )
            })
            .context("no coherent host memory for proxy fixture")?;
        let mem = device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(memory_type),
            None,
        )?;
        device.bind_buffer_memory(buffer, mem, 0)?;
        let ptr = device.map_memory(mem, 0, 12288, vk::MemoryMapFlags::empty())? as *mut u32;
        let initial = input_words();
        std::ptr::copy_nonoverlapping(initial.as_ptr(), ptr, initial.len());
        let view = |off| {
            device.create_buffer_view(
                &vk::BufferViewCreateInfo::default()
                    .buffer(buffer)
                    .offset(off)
                    .range(4096)
                    .format(vk::Format::R32_UINT),
                None,
            )
        };
        let views = [view(0)?, view(4096)?];
        let info = [vk::DescriptorBufferInfo {
            buffer: buffer,
            offset: 8192,
            range: 4096,
        }];
        let write = |n: usize| {
            vk::WriteDescriptorSet::default()
                .dst_set(sets[0])
                .dst_binding(n as _)
                .descriptor_type(types[n])
        };
        device.update_descriptor_sets(
            &[
                write(0).texel_buffer_view(&views[..1]),
                write(1).texel_buffer_view(&views[1..]),
                write(2).buffer_info(&info),
            ],
            &[],
        );

        let command_pool = device.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(family),
            None,
        )?;
        let command = device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(command_pool)
                .command_buffer_count(1),
        )?[0];
        device.begin_command_buffer(command, &vk::CommandBufferBeginInfo::default())?;
        let bind_point = vk::PipelineBindPoint::COMPUTE;
        device.cmd_bind_pipeline(command, bind_point, pipe);
        device.cmd_bind_descriptor_sets(command, bind_point, layout, 0, &sets, &[]);
        // User scalars, active lane count, 16-byte argument rows and two dword views.
        let push = [0u32, 0, 65, 16, 4, 4];
        device.cmd_push_constants(
            command,
            layout,
            cs,
            0,
            std::slice::from_raw_parts(push.as_ptr() as *const u8, 24),
        );
        device.cmd_dispatch(command, 2, 1, 1);
        device.cmd_pipeline_barrier(
            command,
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::PipelineStageFlags::HOST,
            vk::DependencyFlags::empty(),
            &[vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ)],
            &[],
            &[],
        );
        device.end_command_buffer(command)?;
        let queue = device.get_device_queue(family, 0);
        device.queue_submit(
            queue,
            &[vk::SubmitInfo::default().command_buffers(&[command])],
            vk::Fence::null(),
        )?;
        device.queue_wait_idle(queue)?;

        let actual = std::slice::from_raw_parts(ptr, initial.len()).to_vec();
        device.unmap_memory(mem);
        device.destroy_command_pool(command_pool, None);
        device.destroy_descriptor_pool(pool, None);
        for v in views {
            device.destroy_buffer_view(v, None)
        }
        device.destroy_buffer(buffer, None);
        device.free_memory(mem, None);
        device.destroy_pipeline(pipe, None);
        device.destroy_shader_module(module, None);
        device.destroy_pipeline_layout(layout, None);
        device.destroy_descriptor_set_layout(set_layout, None);
        device.destroy_device(None);
        instance.destroy_instance(None);
        verify_rows(&initial, &actual);
    }
    Ok(())
}
