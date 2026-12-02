use crate::gpu::{Buffer, GpuContext};
use anyhow::{Context, Result, bail, ensure};
use ash::{khr, vk};
use std::{io::Cursor, mem::size_of, ptr, slice};

// The first four vertices at RVA 0x63dd350 and first six indices at 0x63dd3b0
// are passed by the startup quad producer (0x325d620) to its buffer factories.
const QUAD_VERTICES: [[f32; 3]; 4] = [[-1., 0., -1.], [1., 0., -1.], [1., 0., 1.], [-1., 0., 1.]];
const QUAD_INDICES: [u16; 6] = [0, 1, 2, 2, 3, 0];

/// Lower the untransformed indexed triangle rows built at RVA 0x5c0c3b0.
/// The resolver returns a Vulkan address for the entire requested engine range.
/// Each returned range must stay resident until the build fence signals.
pub fn unit_triangle_geometry(
    row: &[u8; 48],
    mut resolve: impl FnMut(u64, u64) -> Result<vk::DeviceAddress>,
) -> Result<(vk::AccelerationStructureGeometryKHR<'static>, u32)> {
    let word = |i| u32::from_le_bytes(row[i..i + 4].try_into().unwrap());
    let pointer = |i| u64::from_le_bytes(row[i..i + 8].try_into().unwrap());
    ensure!(
        word(0) & 1 != 0 && word(0) & !3 == 0,
        "unsupported triangle row flags"
    );
    ensure!(
        pointer(40) == 0 && row[24] == 6,
        "expected unit geometry with float3 positions"
    );
    let (index_type, index_size) = match row[25] {
        57 => (vk::IndexType::UINT16, 2u64),
        42 => (vk::IndexType::UINT32, 4u64),
        value => bail!("unsupported unit geometry index format {value}"),
    };
    let stride = u64::from(u16::from_le_bytes([row[26], row[27]]));
    let vertices = word(28);
    let indices = word(32);
    ensure!(
        (12..=0x7fff).contains(&stride) && stride.is_multiple_of(4),
        "invalid position stride"
    );
    ensure!(
        vertices > 0 && indices > 0 && indices.is_multiple_of(3),
        "invalid unit geometry counts"
    );
    let start = pointer(8)
        .checked_add(u64::from(word(36)))
        .context("position address overflow")?;
    let pos = resolve(start, (u64::from(vertices) - 1) * stride + 12)?;
    let idx = resolve(pointer(16), u64::from(indices) * index_size)?;
    ensure!(
        pos != 0 && idx != 0 && pos.is_multiple_of(4) && idx.is_multiple_of(index_size),
        "invalid resolved build-input addresses"
    );
    let triangles = vk::AccelerationStructureGeometryTrianglesDataKHR::default()
        .vertex_format(vk::Format::R32G32B32_SFLOAT)
        .vertex_data(vk::DeviceOrHostAddressConstKHR {
            device_address: pos,
        })
        .index_data(vk::DeviceOrHostAddressConstKHR {
            device_address: idx,
        })
        .max_vertex(vertices - 1)
        .vertex_stride(stride)
        .index_type(index_type);
    let flags = if word(0) & 2 != 0 {
        vk::GeometryFlagsKHR::OPAQUE
    } else {
        vk::GeometryFlagsKHR::empty()
    };
    Ok((
        vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
            .geometry(vk::AccelerationStructureGeometryDataKHR { triangles })
            .flags(flags),
        indices / 3,
    ))
}

struct Probe<'a> {
    gpu: &'a GpuContext,
    accel: khr::acceleration_structure::Device,
    ray: khr::ray_tracing_pipeline::Device,
    buffers: Vec<Buffer>,
    structures: Vec<vk::AccelerationStructureKHR>,
    shaders: Vec<vk::ShaderModule>,
    set_layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
}

impl Drop for Probe<'_> {
    fn drop(&mut self) {
        let d = &self.gpu.device;
        unsafe {
            d.destroy_pipeline(self.pipeline, None);
            d.destroy_pipeline_layout(self.layout, None);
            d.destroy_descriptor_pool(self.pool, None);
            d.destroy_descriptor_set_layout(self.set_layout, None);
            for &shader in &self.shaders {
                d.destroy_shader_module(shader, None);
            }
            for &structure in self.structures.iter().rev() {
                self.accel.destroy_acceleration_structure(structure, None);
            }
        }
    }
}

impl Probe<'_> {
    // Inputs are the pre-build producer streams. Vulkan sizes the destination
    // and scratch independently for each geometry and instance build.
    fn record_build(
        &mut self,
        cmd: vk::CommandBuffer,
        ty: vk::AccelerationStructureTypeKHR,
        geometry: vk::AccelerationStructureGeometryKHR,
        count: u32,
        scratch_alignment: u64,
    ) -> Result<vk::AccelerationStructureKHR> {
        use vk::BufferUsageFlags as Usage;
        let geometries = [geometry];
        let build = vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(ty)
            .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
            .flags(vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE)
            .geometries(&geometries);
        let mut sizes = vk::AccelerationStructureBuildSizesInfoKHR::default();
        unsafe {
            self.accel.get_acceleration_structure_build_sizes(
                vk::AccelerationStructureBuildTypeKHR::DEVICE,
                &build,
                &[count],
                &mut sizes,
            );
            let storage = self.gpu.buffer(
                sizes.acceleration_structure_size,
                Usage::ACCELERATION_STRUCTURE_STORAGE_KHR | Usage::SHADER_DEVICE_ADDRESS,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            let dst = self.accel.create_acceleration_structure(
                &vk::AccelerationStructureCreateInfoKHR::default()
                    .ty(ty)
                    .size(sizes.acceleration_structure_size)
                    .buffer(storage.handle),
                None,
            )?;
            self.buffers.push(storage);
            self.structures.push(dst);
            let scratch = self.gpu.buffer(
                sizes.build_scratch_size + scratch_alignment - 1,
                Usage::STORAGE_BUFFER | Usage::SHADER_DEVICE_ADDRESS,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?;
            let build =
                build
                    .dst_acceleration_structure(dst)
                    .scratch_data(vk::DeviceOrHostAddressKHR {
                        device_address: scratch.address().next_multiple_of(scratch_alignment),
                    });
            let range =
                [vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(count)];
            self.buffers.push(scratch);
            self.accel
                .cmd_build_acceleration_structures(cmd, &[build], &[&range]);
            Ok(dst)
        }
    }

    fn pipeline(
        &mut self,
        scene: vk::AccelerationStructureKHR,
        result: vk::Buffer,
    ) -> Result<vk::DescriptorSet> {
        let d = &self.gpu.device;
        let types = [
            vk::DescriptorType::ACCELERATION_STRUCTURE_KHR,
            vk::DescriptorType::STORAGE_BUFFER,
        ];
        let binding = |i: usize| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(i as u32)
                .descriptor_count(1)
                .descriptor_type(types[i])
                .stage_flags(vk::ShaderStageFlags::RAYGEN_KHR)
        };
        let bindings = [binding(0), binding(1)];
        unsafe {
            self.set_layout = d.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            let sizes =
                types.map(|ty| vk::DescriptorPoolSize::default().ty(ty).descriptor_count(1));
            self.pool = d.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&sizes),
                None,
            )?;
            let layouts = [self.set_layout];
            let set = d.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(self.pool)
                    .set_layouts(&layouts),
            )?[0];
            let scenes = [scene];
            let mut scene_write = vk::WriteDescriptorSetAccelerationStructureKHR::default()
                .acceleration_structures(&scenes);
            let output = [vk::DescriptorBufferInfo::default().buffer(result).range(16)];
            let writes = [
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(0)
                    .descriptor_type(types[0])
                    .descriptor_count(1)
                    .push_next(&mut scene_write),
                vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(1)
                    .descriptor_type(types[1])
                    .buffer_info(&output),
            ];
            d.update_descriptor_sets(&writes, &[]);
            self.layout = d.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts),
                None,
            )?;
            let shaders: [(vk::ShaderStageFlags, &[u8]); 3] = [
                (
                    vk::ShaderStageFlags::RAYGEN_KHR,
                    include_bytes!(concat!(env!("OUT_DIR"), "/ray.rgen.spv")),
                ),
                (
                    vk::ShaderStageFlags::MISS_KHR,
                    include_bytes!(concat!(env!("OUT_DIR"), "/ray.rmiss.spv")),
                ),
                (
                    vk::ShaderStageFlags::CLOSEST_HIT_KHR,
                    include_bytes!(concat!(env!("OUT_DIR"), "/ray.rchit.spv")),
                ),
            ];
            let mut stages = Vec::new();
            for (stage, bytes) in shaders {
                let code = ash::util::read_spv(&mut Cursor::new(bytes))?;
                let module = d.create_shader_module(
                    &vk::ShaderModuleCreateInfo::default().code(&code),
                    None,
                )?;
                self.shaders.push(module);
                stages.push(
                    vk::PipelineShaderStageCreateInfo::default()
                        .stage(stage)
                        .module(module)
                        .name(c"main"),
                );
            }
            let group = vk::RayTracingShaderGroupCreateInfoKHR::default()
                .ty(vk::RayTracingShaderGroupTypeKHR::GENERAL)
                .general_shader(vk::SHADER_UNUSED_KHR)
                .closest_hit_shader(vk::SHADER_UNUSED_KHR)
                .any_hit_shader(vk::SHADER_UNUSED_KHR)
                .intersection_shader(vk::SHADER_UNUSED_KHR);
            let groups = [
                group.general_shader(0),
                group.general_shader(1),
                group
                    .ty(vk::RayTracingShaderGroupTypeKHR::TRIANGLES_HIT_GROUP)
                    .closest_hit_shader(2),
            ];
            let pipe = vk::RayTracingPipelineCreateInfoKHR::default()
                .stages(&stages)
                .groups(&groups)
                .layout(self.layout)
                .max_pipeline_ray_recursion_depth(1);
            self.pipeline = self
                .ray
                .create_ray_tracing_pipelines(Default::default(), Default::default(), &[pipe], None)
                .map_err(|(partial, err)| {
                    for handle in partial {
                        d.destroy_pipeline(handle, None);
                    }
                    err
                })?[0];
            Ok(set)
        }
    }

    fn shader_table(
        &mut self,
        props: &vk::PhysicalDeviceRayTracingPipelinePropertiesKHR,
    ) -> Result<[vk::StridedDeviceAddressRegionKHR; 3]> {
        let size = u64::from(props.shader_group_handle_size);
        let stride = size.next_multiple_of(props.shader_group_handle_alignment.into());
        let align = u64::from(props.shader_group_base_alignment);
        let spacing = stride.next_multiple_of(align);
        let table = self.gpu.buffer(
            3 * spacing + align - 1,
            vk::BufferUsageFlags::SHADER_BINDING_TABLE_KHR
                | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        let handles = unsafe {
            self.ray.get_ray_tracing_shader_group_handles(
                self.pipeline,
                0,
                3,
                (3 * size) as usize,
            )?
        };
        let first = table.address().next_multiple_of(align);
        let mut bytes = vec![0u8; table.size as usize];
        let mut regions = [vk::StridedDeviceAddressRegionKHR::default(); 3];
        for (i, region) in regions.iter_mut().enumerate() {
            let address = first + i as u64 * spacing;
            let offset = (address - table.address()) as usize;
            bytes[offset..offset + size as usize]
                .copy_from_slice(&handles[i * size as usize..(i + 1) * size as usize]);
            *region = vk::StridedDeviceAddressRegionKHR {
                device_address: address,
                stride,
                size: stride,
            };
        }
        table.write(&bytes)?;
        self.buffers.push(table);
        Ok(regions)
    }
}

fn barrier(
    d: &ash::Device,
    cmd: vk::CommandBuffer,
    src: vk::PipelineStageFlags2,
    written: vk::AccessFlags2,
    dst: vk::PipelineStageFlags2,
    read: vk::AccessFlags2,
) {
    let barriers = [vk::MemoryBarrier2::default()
        .src_stage_mask(src)
        .src_access_mask(written)
        .dst_stage_mask(dst)
        .dst_access_mask(read)];
    unsafe {
        d.cmd_pipeline_barrier2(
            cmd,
            &vk::DependencyInfo::default().memory_barriers(&barriers),
        );
    }
}

pub fn verify(gpu: &GpuContext) -> Result<()> {
    use vk::{AccessFlags2 as Access, BufferUsageFlags as Usage, PipelineStageFlags2 as Stage};
    let d = &gpu.device;
    let mut probe = Probe {
        gpu,
        accel: khr::acceleration_structure::Device::new(&gpu.instance, d),
        ray: khr::ray_tracing_pipeline::Device::new(&gpu.instance, d),
        buffers: vec![],
        structures: vec![],
        shaders: vec![],
        set_layout: Default::default(),
        pool: Default::default(),
        layout: Default::default(),
        pipeline: Default::default(),
    };
    let mut rt_props = vk::PhysicalDeviceRayTracingPipelinePropertiesKHR::default();
    let mut as_props = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
    unsafe {
        gpu.instance.get_physical_device_properties2(
            gpu.physical,
            &mut vk::PhysicalDeviceProperties2::default()
                .push_next(&mut rt_props)
                .push_next(&mut as_props),
        );
        let align = u64::from(as_props.min_acceleration_structure_scratch_offset_alignment);
        let build_input =
            Usage::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR | Usage::SHADER_DEVICE_ADDRESS;
        let vertices = gpu.buffer(48, build_input, vk::MemoryPropertyFlags::HOST_VISIBLE)?;
        let indices = gpu.buffer(12, build_input, vk::MemoryPropertyFlags::HOST_VISIBLE)?;
        let vertex_bytes: Vec<_> = QUAD_VERTICES
            .iter()
            .flatten()
            .flat_map(|x| x.to_ne_bytes())
            .collect();
        let index_bytes: Vec<_> = QUAD_INDICES.iter().flat_map(|x| x.to_ne_bytes()).collect();
        vertices.write(&vertex_bytes)?;
        indices.write(&index_bytes)?;
        // Recreate the producer row with synthetic engine addresses for this probe.
        let mut row = [0; 48];
        row[0] = 1;
        row[8..16].copy_from_slice(&0x1000u64.to_le_bytes());
        row[16..24].copy_from_slice(&0x2000u64.to_le_bytes());
        row[24..28].copy_from_slice(&[6, 57, 12, 0]);
        row[28..32].copy_from_slice(&4u32.to_le_bytes());
        row[32..36].copy_from_slice(&6u32.to_le_bytes());
        let (geo, primitive_count) = unit_triangle_geometry(&row, |source, size| match source {
            0x1000 if size == vertices.size => Ok(vertices.address()),
            0x2000 if size == indices.size => Ok(indices.address()),
            _ => bail!("unexpected unit quad input {source:#x} of {size} bytes"),
        })?;
        let output = gpu.buffer(
            16,
            Usage::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?;
        output.write(&[0; 16])?;
        gpu.submit(|cmd| {
            let blas = probe.record_build(
                cmd,
                vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL,
                geo,
                primitive_count,
                align,
            )?;
            let blas_addr = probe.accel.get_acceleration_structure_device_address(
                &vk::AccelerationStructureDeviceAddressInfoKHR::default()
                    .acceleration_structure(blas),
            );
            let instance = vk::AccelerationStructureInstanceKHR {
                transform: vk::TransformMatrixKHR {
                    matrix: [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.],
                },
                instance_custom_index_and_mask: vk::Packed24_8::new(7, 1),
                instance_shader_binding_table_record_offset_and_flags: vk::Packed24_8::new(
                    0,
                    vk::GeometryInstanceFlagsKHR::TRIANGLE_FACING_CULL_DISABLE.as_raw() as u8,
                ),
                acceleration_structure_reference: vk::AccelerationStructureReferenceKHR {
                    device_handle: blas_addr,
                },
            };
            let instance_size = size_of::<vk::AccelerationStructureInstanceKHR>();
            let instances = gpu.buffer(
                instance_size as u64 + 15,
                build_input,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?;
            let address = instances.address().next_multiple_of(16);
            // VkAccelerationStructureInstanceKHR is a fully initialized 64-byte Vulkan ABI record.
            let bytes = slice::from_raw_parts(ptr::from_ref(&instance).cast(), instance_size);
            let offset = (address - instances.address()) as usize;
            let mut aligned = vec![0; offset + instance_size];
            aligned[offset..].copy_from_slice(bytes);
            instances.write(&aligned)?;
            probe.buffers.push(instances);
            let rows = vk::AccelerationStructureGeometryInstancesDataKHR::default().data(
                vk::DeviceOrHostAddressConstKHR {
                    device_address: address,
                },
            );
            let geo = vk::AccelerationStructureGeometryKHR::default()
                .geometry_type(vk::GeometryTypeKHR::INSTANCES)
                .geometry(vk::AccelerationStructureGeometryDataKHR { instances: rows });
            barrier(
                d,
                cmd,
                Stage::ACCELERATION_STRUCTURE_BUILD_KHR,
                Access::ACCELERATION_STRUCTURE_WRITE_KHR,
                Stage::ACCELERATION_STRUCTURE_BUILD_KHR,
                Access::ACCELERATION_STRUCTURE_READ_KHR,
            );
            let tlas = probe.record_build(
                cmd,
                vk::AccelerationStructureTypeKHR::TOP_LEVEL,
                geo,
                1,
                align,
            )?;
            barrier(
                d,
                cmd,
                Stage::ACCELERATION_STRUCTURE_BUILD_KHR,
                Access::ACCELERATION_STRUCTURE_WRITE_KHR,
                Stage::RAY_TRACING_SHADER_KHR,
                Access::ACCELERATION_STRUCTURE_READ_KHR,
            );
            let set = probe.pipeline(tlas, output.handle)?;
            let [raygen, miss, hit] = probe.shader_table(&rt_props)?;
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::RAY_TRACING_KHR, probe.pipeline);
            d.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::RAY_TRACING_KHR,
                probe.layout,
                0,
                &[set],
                &[],
            );
            probe
                .ray
                .cmd_trace_rays(cmd, &raygen, &miss, &hit, &Default::default(), 4, 1, 1);
            barrier(
                d,
                cmd,
                Stage::RAY_TRACING_SHADER_KHR,
                Access::SHADER_WRITE,
                Stage::HOST,
                Access::HOST_READ,
            );
            Ok(())
        })?;
        let mut bytes = [0; 16];
        output.read(&mut bytes)?;
        let values = [0, 4, 8, 12].map(|i| u32::from_ne_bytes(bytes[i..i + 4].try_into().unwrap()));
        ensure!(
            values == [7 << 16, (7 << 16) | 1, 0xfffffffe, 0xfffffffe],
            "unexpected unit quad ray results {values:x?}"
        );
    }
    Ok(())
}
