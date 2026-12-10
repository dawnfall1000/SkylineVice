#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code)]
use crate::startup_rt_scene::{
    BakedTriangleAttributes, Completion, Geometry, GeometryKey, Mutability, Registry, SceneInstance,
    SceneKey,
};
use sv_vkcore::vk_device::RayTracingCaps;
use sv_vkcore::vk_upload_ring::{UploadLimits, UploadQueue};
use anyhow::{Context, Result, ensure};
use ash::{Entry, khr, vk};

#[test]
#[ignore = "requires RTX 5080 and locally compiled fixture shader"]
fn rtx_scene() -> Result<()> {
    let spv = std::env::var("SKYLINEVICE_RT_FIXTURE_SPV")
        .context("compile shader with test_ps5_rt_scene.py --vulkan")?;
    unsafe { run(&ash::util::read_spv(&mut std::fs::File::open(spv)?)?) }
}

unsafe fn run(code: &[u32]) -> Result<()> {
    unsafe {
        let entry = Entry::load()?;
        let inst = entry.create_instance(
            &vk::InstanceCreateInfo::default()
                .application_info(&vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3)),
            None,
        )?;
        let physical = inst
            .enumerate_physical_devices()?
            .into_iter()
            .find(|&p| {
                inst.get_physical_device_properties(p)
                    .device_name_as_c_str()
                    .is_ok_and(|s| s.to_bytes().windows(8).any(|x| x == b"RTX 5080"))
            })
            .context("RTX 5080 unavailable")?;
        println!(
            "{}",
            inst.get_physical_device_properties(physical)
                .device_name_as_c_str()?
                .to_str()?
        );
        let family = inst
            .get_physical_device_queue_family_properties(physical)
            .iter()
            .position(|f| {
                f.queue_flags
                    .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
            })
            .context("no graphics/compute queue")? as u32;
        let mut acc = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default()
            .acceleration_structure(true);
        let mut rq = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
        let mut v12 = vk::PhysicalDeviceVulkan12Features::default()
            .timeline_semaphore(true)
            .buffer_device_address(true);
        let mut v13 = vk::PhysicalDeviceVulkan13Features::default()
            .synchronization2(true)
            .maintenance4(true);
        let names = [
            khr::acceleration_structure::NAME.as_ptr(),
            khr::deferred_host_operations::NAME.as_ptr(),
            khr::ray_query::NAME.as_ptr(),
        ];
        let dev = inst.create_device(
            physical,
            &vk::DeviceCreateInfo::default()
                .enabled_extension_names(&names)
                .queue_create_infos(&[vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(family)
                    .queue_priorities(&[1.0])])
                .push_next(&mut acc)
                .push_next(&mut rq)
                .push_next(&mut v12)
                .push_next(&mut v13),
            None,
        )?;
        let queue = dev.get_device_queue(family, 0);
        let pool = dev.create_command_pool(
            &vk::CommandPoolCreateInfo::default()
                .queue_family_index(family)
                .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
            None,
        )?;
        let cmd = dev.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(pool)
                .command_buffer_count(1),
        )?[0];
        let timeline = dev.create_semaphore(
            &vk::SemaphoreCreateInfo::default().push_next(
                &mut vk::SemaphoreTypeCreateInfo::default()
                    .semaphore_type(vk::SemaphoreType::TIMELINE),
            ),
            None,
        )?;
        let mut upload = UploadQueue::new(
            &inst,
            physical,
            &dev,
            queue,
            family,
            UploadLimits {
                bytes: 1 << 20,
                leases: 16,
                batches: 2,
                copies_per_batch: 16,
            },
        )?;
        let mut registry = Registry::new(
            &inst,
            physical,
            &dev,
            RayTracingCaps::query(&inst, physical),
            Completion::Timeline(timeline),
            2,
        )?;
        let output = dev.create_buffer(
            &vk::BufferCreateInfo::default()
                .size(64)
                .usage(vk::BufferUsageFlags::STORAGE_BUFFER),
            None,
        )?;
        let req = dev.get_buffer_memory_requirements(output);
        let props = inst.get_physical_device_memory_properties(physical);
        let ty = (0..props.memory_type_count)
            .find(|&i| {
                (req.memory_type_bits & (1 << i)) != 0
                    && props.memory_types[i as usize].property_flags.contains(
                        vk::MemoryPropertyFlags::HOST_VISIBLE
                            | vk::MemoryPropertyFlags::HOST_COHERENT,
                    )
            })
            .context("no coherent readback memory")?;
        let backing = dev.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(ty),
            None,
        )?;
        dev.bind_buffer_memory(output, backing, 0)?;
        let mapped = dev
            .map_memory(backing, 0, 64, vk::MemoryMapFlags::empty())?
            .cast::<u32>();
        let as_ty = vk::DescriptorType::ACCELERATION_STRUCTURE_KHR;
        let buf_ty = vk::DescriptorType::STORAGE_BUFFER;
        let bindings = [as_ty, buf_ty, buf_ty, buf_ty].map(|ty| {
            vk::DescriptorSetLayoutBinding::default()
                .descriptor_type(ty)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let bindings = std::array::from_fn::<_, 4, _>(|i| bindings[i].binding(i as u32));
        let layout = dev.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
            None,
        )?;
        let sizes = [
            vk::DescriptorPoolSize::default()
                .ty(as_ty)
                .descriptor_count(1),
            vk::DescriptorPoolSize::default()
                .ty(buf_ty)
                .descriptor_count(3),
        ];
        let dpool = dev.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .max_sets(1)
                .pool_sizes(&sizes),
            None,
        )?;
        let set = dev.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(dpool)
                .set_layouts(&[layout]),
        )?[0];
        let pipeline_layout = dev.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default().set_layouts(&[layout]),
            None,
        )?;
        let shader =
            dev.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(code), None)?;
        let pipeline = dev
            .create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .layout(pipeline_layout)
                    .stage(
                        vk::PipelineShaderStageCreateInfo::default()
                            .stage(vk::ShaderStageFlags::COMPUTE)
                            .module(shader)
                            .name(c"main"),
                    )],
                None,
            )
            .map_err(|(_, e)| e)?[0];

        let key = GeometryKey {
            object: 1,
            generation: 1,
        };
        let static_key = GeometryKey {
            object: 2,
            generation: 1,
        };
        let base = [[-1., -1., 0.], [1., -1., 0.], [0., 1., 0.]];
        let topology = [[0, 1, 2]];
        let proxy = [
            [-1., -1., 0.],
            [1., -1., 0.],
            [0., 1., 0.],
            [2., -1., 0.],
            [4., -1., 0.],
            [3., 1., 0.],
        ];
        let proxy_topology = [[0, 1, 2], [3, 4, 5], [0, 1, 5000]];
        for (frame_num, z) in [(1, 0.), (2, 1.), (3, 1.), (4, 1.)] {
            let vertices = base.map(|[x, y, _]| [x, y, z]);
            let geom = [
                Geometry {
                    key,
                    revision: frame_num.min(2),
                    positions: &vertices,
                    triangles: &topology,
                    mutability: Mutability::Deformed,
                    opaque: true,
                    material: 11,
                    baked: None,
                },
                Geometry {
                    key: static_key,
                    revision: 1,
                    positions: &proxy,
                    triangles: &proxy_topology,
                    mutability: Mutability::Static,
                    opaque: false,
                    material: 12,
                    baked: Some(BakedTriangleAttributes {
                        opaque: &[true, false, false],
                        source_primitives: &[92, 76, 108],
                        source_geometries: &[1, 2, 3],
                    }),
                },
            ];
            let instance = |geometry, z, id, mask, material, opacity| SceneInstance {
                geometry,
                rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., z]],
                id,
                mask,
                material,
                flags: vk::GeometryInstanceFlagsKHR::TRIANGLE_FACING_CULL_DISABLE | opacity,
            };
            let scene = [
                instance(key, 2., 17, 1, 101, vk::GeometryInstanceFlagsKHR::empty()),
                instance(
                    static_key,
                    4.,
                    23,
                    2,
                    202,
                    vk::GeometryInstanceFlagsKHR::FORCE_OPAQUE,
                ),
            ];
            dev.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())?;
            dev.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let scene_key = SceneKey {
                owner: key,
                frame: frame_num,
            };
            if frame_num == 1 {
                // A budget of one BLAS operation builds the first geometry and defers the
                // second together with its instance; nothing is committed from this attempt.
                registry.set_work_budget(1, 64 << 20)?;
                let partial = registry.record(
                    scene_key,
                    cmd,
                    &mut upload,
                    &geom,
                    &scene,
                    vk::PipelineStageFlags2::COMPUTE_SHADER,
                )?;
                ensure!(
                    partial.deferred().geometries == [static_key]
                        && partial.deferred().instances == 1
                        && partial.stats().blas_built == 1
                        && partial.stats().instances == 1,
                    "BLAS work budget not deferred: {:?} {:?}",
                    partial.deferred(),
                    partial.stats()
                );
                // Discard: the command buffer is reset before the frame's objects are dropped.
                dev.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())?;
                drop(partial);
                dev.begin_command_buffer(
                    cmd,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )?;
                registry.set_work_budget(64, 64 << 20)?;
            }
            let frame = registry.record(
                scene_key,
                cmd,
                &mut upload,
                if frame_num == 4 { &[] } else { &geom },
                if frame_num == 4 { &[] } else { &scene },
                vk::PipelineStageFlags2::COMPUTE_SHADER,
            )?;
            ensure!(frame.deferred().geometries.is_empty(), "work deferred within budget");
            println!("frame {frame_num} stats: {:?}", frame.stats());
            let trace = frame.trace();
            let tlas = [trace.tlas];
            let mut as_info = vk::WriteDescriptorSetAccelerationStructureKHR::default()
                .acceleration_structures(&tlas);
            let infos = [
                [vk::DescriptorBufferInfo::default().buffer(output).range(64)],
                [trace.instances],
                [trace.geometries],
            ];
            let mut as_write = vk::WriteDescriptorSet::default()
                .dst_set(set)
                .descriptor_type(as_ty)
                .push_next(&mut as_info);
            as_write.descriptor_count = 1;
            let write = |i: usize| {
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(i as u32 + 1)
                    .descriptor_type(buf_ty)
                    .buffer_info(&infos[i])
            };
            dev.update_descriptor_sets(&[as_write, write(0), write(1), write(2)], &[]);
            dev.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, pipeline);
            dev.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                pipeline_layout,
                0,
                &[set],
                &[],
            );
            dev.cmd_dispatch(cmd, 4, 1, 1);
            dev.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                    .src_access_mask(vk::AccessFlags2::SHADER_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                    .dst_access_mask(vk::AccessFlags2::HOST_READ)]),
            );
            dev.end_command_buffer(cmd)?;
            dev.queue_submit2(
                queue,
                &[vk::SubmitInfo2::default()
                    .command_buffer_infos(&[
                        vk::CommandBufferSubmitInfo::default().command_buffer(cmd)
                    ])
                    .signal_semaphore_infos(&[vk::SemaphoreSubmitInfo::default()
                        .semaphore(timeline)
                        .value(frame_num)
                        .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)])],
                vk::Fence::null(),
            )?;
            registry.commit(frame, frame_num);
            let sizes = registry
                .geometry_size(static_key)
                .context("static mesh lost")?;
            println!("frame {frame_num} static allocation/build/update: {sizes:?}");
            dev.wait_semaphores(
                &vk::SemaphoreWaitInfo::default()
                    .semaphores(&[timeline])
                    .values(&[frame_num]),
                u64::MAX,
            )?;
            let data = std::slice::from_raw_parts(mapped, 16);
            println!("frame {frame_num}: {data:?}");
            let miss = [0, u32::MAX, 0, 0];
            if frame_num == 4 {
                ensure!(data == miss.repeat(4), "empty TLAS returned a hit");
            } else {
                ensure!(
                    (f32::from_bits(data[0]) - (2. + z)).abs() < 0.0001
                        && data[1..4] == [17, 101, 11000],
                    "wrong deformed hit"
                );
                ensure!(
                    (f32::from_bits(data[4]) - 4.).abs() < 0.0001 && data[5..8] == [23, 202, 12192],
                    "wrong static hit"
                );
                ensure!(data[8..12] == miss, "mask failed to reject hit");
                ensure!(
                    (f32::from_bits(data[12]) - 4.).abs() < 0.0001
                        && data[13..16] == [23, 202, 12276],
                    "wrong nonopaque proxy hit or remapped primitive id"
                );
            }
        }
        registry.evict(key);
        registry.evict(static_key);
        registry.collect()?;
        drop(registry);
        drop(upload);
        // Registry buffers are sub-allocated: release the allocator's blocks before the device.
        ensure!(sv_vkcore::vk_memory::retire_device(&dev) == 0, "RT allocations outlived the registry");
        dev.destroy_pipeline(pipeline, None);
        dev.destroy_shader_module(shader, None);
        dev.destroy_pipeline_layout(pipeline_layout, None);
        dev.destroy_descriptor_pool(dpool, None);
        dev.destroy_descriptor_set_layout(layout, None);
        dev.unmap_memory(backing);
        dev.destroy_buffer(output, None);
        dev.free_memory(backing, None);
        dev.destroy_semaphore(timeline, None);
        dev.destroy_command_pool(pool, None);
        dev.destroy_device(None);
        inst.destroy_instance(None);
        Ok(())
    }
}
