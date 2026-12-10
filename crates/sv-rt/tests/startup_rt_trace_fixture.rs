//! Standalone fixture for startup_rt_trace.rs on the real RTX device (no arena
//! wiring). Builds a synthetic BLAS/TLAS with raw Vulkan (the RT scene owner is
//! another module), runs the native ray-query tracer in both workgroup variants
//! plus a first-hit shadow mode, runs the denoiser, publishes into a native
//! R32G32B32A32_SFLOAT image, and compares every record with the CPU references.
//! Optional: verifies the SR table against the local mounted FXDB.
//!
//! rustc --edition 2024 -C opt-level=1 --extern ash=... --extern anyhow=... \
//!   tests/startup_rt_trace_fixture.rs -o <out>/startup_rt_trace_fixture.exe
#![allow(dead_code)]

use sv_effects::startup_effect_db;
use sv_rt::startup_rt_trace;

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Entry, Instance, khr, vk};
use startup_rt_trace::reference::{self, Blas, DenoiseCase, Instance as RefInstance};
use startup_rt_trace::*;

struct Gpu {
    _entry: Entry,
    instance: Instance,
    physical: vk::PhysicalDevice,
    device: Device,
    queue: vk::Queue,
    family: u32,
    mem: vk::PhysicalDeviceMemoryProperties,
    accel: khr::acceleration_structure::Device,
}

struct Buf {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    size: u64,
    ptr: *mut u8,
}

impl Gpu {
    unsafe fn new() -> Result<Self> {
        unsafe {
            let entry = Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?;
            let mut chosen = None;
            for p in instance.enumerate_physical_devices()? {
                let props = instance.get_physical_device_properties(p);
                if props.device_type == vk::PhysicalDeviceType::DISCRETE_GPU {
                    chosen = Some((p, props));
                    break;
                }
            }
            let (physical, props) = chosen.context("no discrete GPU")?;
            println!("device: {}", props.device_name_as_c_str()?.to_string_lossy());
            let exts = instance.enumerate_device_extension_properties(physical)?;
            for need in required_device_extensions() {
                ensure!(exts.iter().any(|e| e.extension_name_as_c_str().is_ok_and(|n| n == need)), "missing {need:?}");
            }
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::COMPUTE | vk::QueueFlags::TRANSFER))
                .context("no compute queue")? as u32;
            let prio = [1.0f32];
            let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&prio)];
            let ext_ptrs: Vec<_> = required_device_extensions().iter().map(|e| e.as_ptr()).collect();
            let mut bda = vk::PhysicalDeviceBufferDeviceAddressFeatures::default().buffer_device_address(true);
            let mut as_feat = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default().acceleration_structure(true);
            let mut rq = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
            let mut f12 = vk::PhysicalDeviceVulkan12Features::default().buffer_device_address(true);
            // `sr_trace_rayquery.spv` uses LocalSizeId (VUID-RuntimeSpirv-LocalSizeId-06434).
            let mut f13 = vk::PhysicalDeviceVulkan13Features::default().maintenance4(true);
            let _ = &mut bda;
            let info = vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_extension_names(&ext_ptrs)
                .push_next(&mut f12)
                .push_next(&mut f13)
                .push_next(&mut as_feat)
                .push_next(&mut rq);
            let device = instance.create_device(physical, &info, None)?;
            let queue = device.get_device_queue(family, 0);
            let mem = instance.get_physical_device_memory_properties(physical);
            let accel = khr::acceleration_structure::Device::new(&instance, &device);
            Ok(Self { _entry: entry, instance, physical, device, queue, family, mem, accel })
        }
    }

    unsafe fn buffer(&self, size: u64, usage: vk::BufferUsageFlags, host: bool) -> Result<Buf> {
        unsafe {
            let usage = usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;
            let buffer = self.device.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None)?;
            let req = self.device.get_buffer_memory_requirements(buffer);
            let want = if host {
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
            } else {
                vk::MemoryPropertyFlags::DEVICE_LOCAL
            };
            let ty = (0..self.mem.memory_type_count)
                .find(|&i| req.memory_type_bits & (1 << i) != 0 && self.mem.memory_types[i as usize].property_flags.contains(want))
                .context("memory type")?;
            let mut flags = vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
            let memory = self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(ty).push_next(&mut flags),
                None,
            )?;
            self.device.bind_buffer_memory(buffer, memory, 0)?;
            let ptr = if host { self.device.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?.cast() } else { std::ptr::null_mut() };
            Ok(Buf { buffer, memory, size, ptr })
        }
    }

    unsafe fn address(&self, b: &Buf) -> u64 {
        unsafe { self.device.get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(b.buffer)) }
    }

    unsafe fn host_buffer<T: Copy>(&self, data: &[T], usage: vk::BufferUsageFlags) -> Result<Buf> {
        unsafe {
            let bytes = std::mem::size_of_val(data) as u64;
            let b = self.buffer(bytes.max(16), usage, true)?;
            std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), b.ptr, bytes as usize);
            Ok(b)
        }
    }

    unsafe fn submit<F: FnOnce(vk::CommandBuffer) -> Result<()>>(&self, record: F) -> Result<()> {
        unsafe {
            let pool = self.device.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(self.family), None)?;
            let cb = self.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1),
            )?[0];
            self.device.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))?;
            record(cb)?;
            self.device.end_command_buffer(cb)?;
            let fence = self.device.create_fence(&vk::FenceCreateInfo::default(), None)?;
            let cbs = [cb];
            self.device.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&cbs)], fence)?;
            self.device.wait_for_fences(&[fence], true, u64::MAX)?;
            self.device.destroy_fence(fence, None);
            self.device.destroy_command_pool(pool, None);
            Ok(())
        }
    }
}

struct Accel {
    handle: vk::AccelerationStructureKHR,
    _buffer: Buf,
    address: u64,
}

unsafe fn build_blas(gpu: &Gpu, tris: &[[[f32; 3]; 3]]) -> Result<Accel> {
    unsafe {
        let verts: Vec<[f32; 3]> = tris.iter().flatten().copied().collect();
        let vb = gpu.host_buffer(&verts, vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR)?;
        let triangles = vk::AccelerationStructureGeometryTrianglesDataKHR::default()
            .vertex_format(vk::Format::R32G32B32_SFLOAT)
            .vertex_data(vk::DeviceOrHostAddressConstKHR { device_address: gpu.address(&vb) })
            .vertex_stride(12)
            .max_vertex(verts.len() as u32 - 1)
            .index_type(vk::IndexType::NONE_KHR);
        let geometry = [vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
            .flags(vk::GeometryFlagsKHR::OPAQUE)
            .geometry(vk::AccelerationStructureGeometryDataKHR { triangles })];
        let accel = build(gpu, vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL, &geometry, tris.len() as u32)?;
        Ok(accel)
    }
}

unsafe fn build(gpu: &Gpu, ty: vk::AccelerationStructureTypeKHR, geometry: &[vk::AccelerationStructureGeometryKHR], prims: u32) -> Result<Accel> {
    unsafe {
        let mut info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(ty)
            .flags(vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE)
            .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
            .geometries(geometry);
        let mut sizes = vk::AccelerationStructureBuildSizesInfoKHR::default();
        gpu.accel.get_acceleration_structure_build_sizes(vk::AccelerationStructureBuildTypeKHR::DEVICE, &info, &[prims], &mut sizes);
        let storage = gpu.buffer(sizes.acceleration_structure_size, vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR, false)?;
        let handle = gpu.accel.create_acceleration_structure(
            &vk::AccelerationStructureCreateInfoKHR::default().buffer(storage.buffer).size(sizes.acceleration_structure_size).ty(ty),
            None,
        )?;
        let scratch = gpu.buffer(sizes.build_scratch_size + 256, vk::BufferUsageFlags::STORAGE_BUFFER, false)?;
        let scratch_addr = (gpu.address(&scratch) + 255) & !255;
        info = info.dst_acceleration_structure(handle).scratch_data(vk::DeviceOrHostAddressKHR { device_address: scratch_addr });
        let range = [vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(prims)];
        gpu.submit(|cb| {
            gpu.accel.cmd_build_acceleration_structures(cb, &[info], &[&range]);
            Ok(())
        })?;
        let address = gpu.accel.get_acceleration_structure_device_address(
            &vk::AccelerationStructureDeviceAddressInfoKHR::default().acceleration_structure(handle),
        );
        Ok(Accel { handle, _buffer: storage, address })
    }
}

unsafe fn build_tlas(gpu: &Gpu, blas: &[Accel], inst: &[RefInstance]) -> Result<(Accel, Buf)> {
    unsafe {
        let raw: Vec<vk::AccelerationStructureInstanceKHR> = inst
            .iter()
            .map(|i| {
                let m = i.transform;
                vk::AccelerationStructureInstanceKHR {
                    transform: vk::TransformMatrixKHR { matrix: [m[0][0], m[0][1], m[0][2], m[0][3], m[1][0], m[1][1], m[1][2], m[1][3], m[2][0], m[2][1], m[2][2], m[2][3]] },
                    instance_custom_index_and_mask: vk::Packed24_8::new(i.custom_index, 0xff),
                    instance_shader_binding_table_record_offset_and_flags: vk::Packed24_8::new(0, (vk::GeometryInstanceFlagsKHR::TRIANGLE_FACING_CULL_DISABLE).as_raw() as u8),
                    acceleration_structure_reference: vk::AccelerationStructureReferenceKHR { device_handle: blas[i.blas].address },
                }
            })
            .collect();
        let ib = gpu.host_buffer(&raw, vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR)?;
        let instances = vk::AccelerationStructureGeometryInstancesDataKHR::default()
            .data(vk::DeviceOrHostAddressConstKHR { device_address: gpu.address(&ib) });
        let geometry = [vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::INSTANCES)
            .geometry(vk::AccelerationStructureGeometryDataKHR { instances })];
        let tlas = build(gpu, vk::AccelerationStructureTypeKHR::TOP_LEVEL, &geometry, raw.len() as u32)?;
        Ok((tlas, ib))
    }
}

unsafe fn run_oracle(gpu: &Gpu, cases: &Buf, out: &Buf, count: u32) -> Result<()> {
    unsafe {
        let d = &gpu.device;
        let spv: Vec<u32> = include_bytes!("../shaders/rt/sr_node_test_oracle.spv")
            .chunks_exact(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
            .collect();
        let module = d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&spv), None)?;
        let binds = [0u32, 1].map(|b| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(b)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let set_layout = d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&binds), None)?;
        let sets = [set_layout];
        let push = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::COMPUTE).size(4)];
        let layout = d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&sets).push_constant_ranges(&push), None)?;
        let stage = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main");
        let pipe = d
            .create_compute_pipelines(vk::PipelineCache::null(), &[vk::ComputePipelineCreateInfo::default().stage(stage).layout(layout)], None)
            .map_err(|(_, e)| e)?[0];
        let sizes = [vk::DescriptorPoolSize::default().ty(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(2)];
        let pool = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes), None)?;
        let set = d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&sets))?[0];
        let i0 = [vk::DescriptorBufferInfo { buffer: cases.buffer, offset: 0, range: vk::WHOLE_SIZE }];
        let i1 = [vk::DescriptorBufferInfo { buffer: out.buffer, offset: 0, range: vk::WHOLE_SIZE }];
        d.update_descriptor_sets(
            &[
                vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&i0),
                vk::WriteDescriptorSet::default().dst_set(set).dst_binding(1).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&i1),
            ],
            &[],
        );
        gpu.submit(|cb| {
            d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, pipe);
            d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, layout, 0, &[set], &[]);
            d.cmd_push_constants(cb, layout, vk::ShaderStageFlags::COMPUTE, 0, &count.to_le_bytes());
            d.cmd_dispatch(cb, count.div_ceil(64), 1, 1);
            Ok(())
        })?;
        d.destroy_descriptor_pool(pool, None);
        d.destroy_pipeline(pipe, None);
        d.destroy_pipeline_layout(layout, None);
        d.destroy_descriptor_set_layout(set_layout, None);
        d.destroy_shader_module(module, None);
        Ok(())
    }
}

fn rng(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*seed >> 40) as f32) / (1u64 << 24) as f32
}

fn view(gpu: &Gpu, tlas: &Accel) -> RtSceneView {
    let dummy = BufRange { buffer: vk::Buffer::null(), offset: 0, range: 0 };
    let _ = gpu;
    RtSceneView { generation: 1, tlas: tlas.handle, instance_table: dummy, geometry_table: dummy, instance_count: 4 }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("FIXTURE FAIL: {e:#}");
        std::process::exit(1);
    }
    println!("FIXTURE PASS");
}

fn run() -> Result<()> {
    unsafe {
        // Optional table validation against the locally mounted FXDB.
        if sv_core::dump::source().is_ok() || std::env::var_os(sv_core::dump::SHADERS_ENV).is_some() {
            if let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() {
                use std::io::{Read, Seek, SeekFrom};
                file.seek(SeekFrom::Start(0x40000))?;
                let mut bytes = vec![0; 0x0E90_0DBF];
                file.read_exact(&mut bytes)?;
                let p = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
                let catalog = startup_effect_db::decode_mode_one(
                    startup_effect_db::MountedMember { expected_path: p, opened_path: p, logical_len: bytes.len(), extended_stages: false },
                    bytes,
                )
                .map_err(|e| anyhow::anyhow!("{e:?}"))?;
                verify_catalog(&catalog)?;
                println!("table: 71 SR compute programs match the mounted dump");
            } else {
                println!("table: shaders.rpf not present, skipped");
            }
        }

        let gpu = Gpu::new()?;
        let mut kernels = SrKernels::new(&gpu.device)?;

        // Scene: BLAS 0 = 4 triangles (a fan + a quad half), BLAS 1 = 1 triangle.
        let a: Vec<[[f32; 3]; 3]> = vec![
            [[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]],
            [[-1.0, 1.1, 0.5], [1.0, 1.1, 0.5], [0.0, 2.6, 0.5]],
            [[-1.0, -2.5, 1.0], [1.0, -2.5, 1.0], [0.0, -1.2, 1.0]],
            [[1.2, -1.0, 0.25], [2.4, -1.0, 0.25], [1.8, 1.0, 0.25]],
            // Reversed winding relative to the others.
            [[-2.4, -0.8, 0.6], [-3.2, 0.6, 0.6], [-1.6, 0.6, 0.6]],
        ];
        let b: Vec<[[f32; 3]; 3]> = vec![[[-1.5, -1.0, 0.0], [1.5, -1.0, 0.0], [0.0, 1.5, 0.0]]];
        let blas_cpu = vec![Blas { triangles: a.clone() }, Blas { triangles: b.clone() }];
        let ident = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
        let moved = [[1.0, 0.0, 0.0, 5.0], [0.0, 1.0, 0.0, 0.5], [0.0, 0.0, 1.0, 0.0]];
        let (c, s) = (0.8f32, 0.6f32);
        let rotated = [[1.5 * c, -1.5 * s, 0.0, -6.0], [s, c, 0.0, 0.0], [0.0, 0.0, 2.0, 1.0]];
        let inst_cpu = vec![
            RefInstance { transform: ident, custom_index: 7, blas: 0 },
            RefInstance { transform: moved, custom_index: 9, blas: 0 },
            RefInstance { transform: rotated, custom_index: 11, blas: 1 },
            // Mirrored in x (negative determinant): flips the winding seen by the rays.
            RefInstance { transform: [[-1.0, 0.0, 0.0, -9.0], [0.0, 1.0, 0.0, 0.2], [0.0, 0.0, 1.0, -0.5]], custom_index: 13, blas: 0 },
        ];
        let blas_gpu = [build_blas(&gpu, &a)?, build_blas(&gpu, &b)?];
        let (tlas, _inst_buf) = build_tlas(&gpu, &blas_gpu, &inst_cpu)?;
        let scene = view(&gpu, &tlas);

        // Ray grid 64x40 from z = -5 with perspective spread and jitter.
        let (w, h) = (64u32, 40u32);
        let mut seed = 0x5eed_u64;
        let mut rays = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let u = (x as f32 + rng(&mut seed)) / w as f32 * 16.0 - 11.0;
                let v = (y as f32 + rng(&mut seed)) / h as f32 * 6.0 - 3.0;
                let target = [u, v, 0.37 + 0.01 * rng(&mut seed)];
                let origin = [0.3 * u * 0.1, 0.2 * v * 0.1, -5.0];
                let d = [target[0] - origin[0], target[1] - origin[1], target[2] - origin[2]];
                rays.push(Ray { origin, tmin: 0.001, direction: d, tmax: 100.0 });
            }
        }
        let n = rays.len() as u32;
        let ray_buf = gpu.host_buffer(&rays, vk::BufferUsageFlags::STORAGE_BUFFER)?;
        let hit_buf = gpu.buffer(u64::from(n) * 32, vk::BufferUsageFlags::STORAGE_BUFFER, true)?;
        let ranges = (
            BufRange { buffer: ray_buf.buffer, offset: 0, range: u64::from(n) * 32 },
            BufRange { buffer: hit_buf.buffer, offset: 0, range: u64::from(n) * 32 },
        );

        let mut variants_checked = 0;
        for (variant, width, flags) in [
            (TraceVariant::Grid8x4, w, RAY_FLAG_OPAQUE),
            (TraceVariant::Line32, n, RAY_FLAG_OPAQUE),
            (TraceVariant::Line32, n, RAY_FLAG_OPAQUE | RAY_FLAG_TERMINATE_ON_FIRST_HIT),
        ] {
            std::ptr::write_bytes(hit_buf.ptr, 0xAB, (n * 32) as usize);
            gpu.submit(|cb| kernels.record_trace(cb, &scene, variant, ranges.0, ranges.1, n, width, flags))?;
            kernels.reset_sets()?;
            let hits: &[Hit] = std::slice::from_raw_parts(hit_buf.ptr.cast(), n as usize);
            let shadow = flags & RAY_FLAG_TERMINATE_ON_FIRST_HIT != 0;
            let (mut hit_count, mut miss_count, mut bad) = (0, 0, 0);
            for (i, ray) in rays.iter().enumerate() {
                let want = reference::trace(&blas_cpu, &inst_cpu, ray, false);
                let got = hits[i];
                if shadow {
                    // First-hit mode: only occlusion is defined.
                    if ((got.kind & 1) != 0) != (want.kind != 0) {
                        bad += 1;
                    }
                } else if want.kind == 0 {
                    if got.kind != 0 || got.instance_custom_index != MISS_ID {
                        bad += 1;
                    }
                } else {
                    let tol = 1e-4 * want.t.abs().max(1.0);
                    if got.kind & 1 != 1
                        || (got.t - want.t).abs() > tol
                        || (got.u - want.u).abs() > 1e-3
                        || (got.v - want.v).abs() > 1e-3
                        || got.instance_custom_index != want.instance_custom_index
                        || got.primitive != want.primitive
                        || got.instance_id != want.instance_id
                        || got.geometry != 0
                    {
                        if bad < 5 {
                            eprintln!("ray {i}: got {got:?} want {want:?}");
                        }
                        bad += 1;
                    }
                }
                if want.kind == 0 { miss_count += 1 } else { hit_count += 1 }
            }
            println!("trace {variant:?} shadow={shadow}: {n} rays, {hit_count} hits, {miss_count} misses, {bad} mismatches");
            ensure!(bad == 0, "trace mismatches");
            ensure!(hit_count > 200 && miss_count > 200, "degenerate scene coverage");
            variants_checked += 1;
        }
        ensure!(variants_checked == 3);


        // Hit mapping: the RDNA2 triangle-node result for the (instance, primitive)
        // the ray query reported must map to the ray query's t and barycentrics.
        std::ptr::write_bytes(hit_buf.ptr, 0xAB, (n * 32) as usize);
        gpu.submit(|cb| kernels.record_trace(cb, &scene, TraceVariant::Grid8x4, ranges.0, ranges.1, n, w, RAY_FLAG_OPAQUE))?;
        kernels.reset_sets()?;
        let hits: &[Hit] = std::slice::from_raw_parts(hit_buf.ptr.cast(), n as usize);
        let (mut mapped, mut worst_t, mut worst_b) = (0, 0.0f32, 0.0f32);
        let mut face_rel = [[0u32; 2]; 2]; // [den > 0][front]
        for (i, ray) in rays.iter().enumerate() {
            let got = hits[i];
            if got.kind & 1 == 0 {
                continue;
            }
            let inst = &inst_cpu[got.instance_id as usize];
            let (o, d) = reference::object_ray(inst, ray);
            let tri = blas_cpu[inst.blas].triangles[got.primitive as usize];
            let r = reference::rdna2::triangle(tri, o, d);
            let (t, u, v) = reference::rdna2::map(r).context("node test missed a ray-query hit")?;
            worst_t = worst_t.max((t - got.t).abs() / got.t.abs().max(1.0));
            worst_b = worst_b.max((u - got.u).abs()).max((v - got.v).abs());
            face_rel[(r[1] > 0.0) as usize][((got.kind >> 1) & 1) as usize] += 1;
            mapped += 1;
        }
        { let mut per = [0u32; 8]; for x in hits { if x.kind & 1 == 1 { per[x.instance_id as usize] += 1; } } println!("hits per instance {per:?}"); }
        { let mut h = [0u32; 4]; for x in hits { h[(x.kind & 3) as usize] += 1; } println!("kind histogram {h:?}"); }
        println!("hit mapping: {mapped} ray-query hits re-derived from the RDNA2 node test; max rel t err {worst_t:.2e}, max barycentric err {worst_b:.2e}; (den>0, front) counts {face_rel:?}");
        ensure!(mapped > 300 && worst_t < 1e-3 && worst_b < 2e-3, "hit mapping differs");
        ensure!(face_rel[0][0] + face_rel[0][1] > 0 && face_rel[1][0] + face_rel[1][1] > 0 && face_rel[0][0] + face_rel[1][1] + face_rel[0][1] + face_rel[1][0] == mapped, "counts");
        ensure!((face_rel[0][0] + face_rel[1][1] == 0) || (face_rel[0][1] + face_rel[1][0] == 0), "front-face is not a function of the denominator sign");
        ensure!(face_rel[0][0] + face_rel[1][0] > 0 && face_rel[0][1] + face_rel[1][1] > 0, "fixture lacks both windings");

        // Oracle: GPU `precise` arithmetic against the CPU reference, bit for bit.
        {
            let mut cases: Vec<f32> = Vec::new();
            let mut push = |tri: [[f32; 3]; 3], o: [f32; 3], d: [f32; 3]| {
                for v in tri { cases.extend_from_slice(&v); }
                cases.extend_from_slice(&o);
                cases.extend_from_slice(&d);
                cases.push(0.0);
            };
            for _ in 0..4096 {
                let mut r3 = || [rng(&mut seed) * 4.0 - 2.0, rng(&mut seed) * 4.0 - 2.0, rng(&mut seed) * 4.0 - 2.0];
                let tri = [r3(), r3(), r3()];
                let o = r3();
                let tgt = r3();
                push(tri, o, [tgt[0] - o[0], tgt[1] - o[1], tgt[2] - o[2]]);
            }
            // Exact edge / vertex / axis cases on an integer grid.
            for tri in [[[0.0, 0.0, 1.0], [2.0, 0.0, 1.0], [0.0, 2.0, 1.0]], [[0.0, 0.0, -1.0], [0.0, 2.0, -1.0], [2.0, 0.0, -1.0]]] {
                for i in -3..=3 {
                    for j in -3..=3 {
                        for k in [1.0f32, -1.0, 2.0, 0.5] {
                            push(tri, [0.0, 0.0, 0.0], [i as f32 * 0.5 * k.abs(), j as f32 * 0.5 * k.abs(), k]);
                        }
                    }
                }
            }
            let count = (cases.len() / 16) as u32;
            let cb_buf = gpu.host_buffer(&cases, vk::BufferUsageFlags::STORAGE_BUFFER)?;
            let rb = gpu.buffer(u64::from(count) * 16, vk::BufferUsageFlags::STORAGE_BUFFER, true)?;
            run_oracle(&gpu, &cb_buf, &rb, count)?;
            let got: &[[f32; 4]] = std::slice::from_raw_parts(rb.ptr.cast(), count as usize);
            let (mut hit, mut miss, mut bad) = (0, 0, 0);
            for i in 0..count as usize {
                let c = &cases[i * 16..i * 16 + 15];
                let want = reference::rdna2::triangle([[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]], [c[9], c[10], c[11]], [c[12], c[13], c[14]]);
                if want[0].is_finite() { hit += 1 } else { miss += 1 }
                if (0..4).any(|k| want[k].to_bits() != got[i][k].to_bits()) {
                    if bad < 5 { eprintln!("case {i}: gpu {:?} cpu {:?}", got[i], want); }
                    bad += 1;
                }
            }
            println!("node-test oracle: {count} cases ({hit} hit / {miss} miss), {bad} bit mismatches GPU vs CPU");
            ensure!(bad == 0 && hit > 500 && miss > 500, "oracle mismatch");
        }

        // Denoise: 37x29 (non multiple of 8) noisy image with a depth edge.
        let (dw, dh) = (37usize, 29usize);
        let mut color = vec![[0.0f32; 4]; dw * dh];
        let mut depth = vec![0.0f32; dw * dh];
        let mut normal = vec![[0.0f32; 4]; dw * dh];
        let mut history = vec![[0.0f32; 4]; dw * dh];
        for y in 0..dh {
            for x in 0..dw {
                let i = y * dw + x;
                let left = x < 18;
                depth[i] = if left { 1.0 } else { 3.0 } + 0.01 * y as f32;
                normal[i] = if left { [0.0, 0.0, 1.0, 0.0] } else { [0.6, 0.0, 0.8, 0.0] };
                let base = if left { 0.2 } else { 0.8 };
                for k in 0..3 {
                    color[i][k] = base + 0.25 * (rng(&mut seed) - 0.5);
                    history[i][k] = base;
                }
                color[i][3] = 1.0;
                history[i][3] = 1.0;
            }
        }
        let params = DenoiseParams { width: dw as u32, height: dh as u32, radius: 2, step: 2, sigma_depth: 0.5, normal_power: 8.0, sigma_color: 0.4, temporal_alpha: 0.7 };
        let cbuf = gpu.host_buffer(&color, vk::BufferUsageFlags::STORAGE_BUFFER)?;
        let zbuf = gpu.host_buffer(&depth, vk::BufferUsageFlags::STORAGE_BUFFER)?;
        let nbuf = gpu.host_buffer(&normal, vk::BufferUsageFlags::STORAGE_BUFFER)?;
        let hbuf = gpu.host_buffer(&history, vk::BufferUsageFlags::STORAGE_BUFFER)?;
        let obuf = gpu.buffer((dw * dh * 16) as u64, vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_SRC, true)?;
        let r = |b: &Buf, bytes: usize| BufRange { buffer: b.buffer, offset: 0, range: bytes as u64 };
        let inputs = DenoiseInputs {
            color: r(&cbuf, dw * dh * 16),
            depth: r(&zbuf, dw * dh * 4),
            normal: r(&nbuf, dw * dh * 16),
            history: r(&hbuf, dw * dh * 16),
            out: r(&obuf, dw * dh * 16),
        };
        // Output image (native target stand-in) and readback buffer.
        let image = gpu.device.create_image(
            &vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .extent(vk::Extent3D { width: dw as u32, height: dh as u32, depth: 1 })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC)
                .initial_layout(vk::ImageLayout::UNDEFINED),
            None,
        )?;
        let req = gpu.device.get_image_memory_requirements(image);
        let ty = (0..gpu.mem.memory_type_count)
            .find(|&i| req.memory_type_bits & (1 << i) != 0 && gpu.mem.memory_types[i as usize].property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL))
            .context("image memory")?;
        let imem = gpu.device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(ty), None)?;
        gpu.device.bind_image_memory(image, imem, 0)?;
        let readback = gpu.buffer((dw * dh * 16) as u64, vk::BufferUsageFlags::TRANSFER_DST, true)?;
        gpu.submit(|cb| {
            kernels.record_denoise(cb, &inputs, &params)?;
            record_compute_barrier(&gpu.device, cb, vk::PipelineStageFlags::TRANSFER);
            record_publish_rgba32f(&gpu.device, cb, inputs.out, image, [dw as u32, dh as u32], vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_SRC_OPTIMAL)?;
            let region = [vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1))
                .image_extent(vk::Extent3D { width: dw as u32, height: dh as u32, depth: 1 })];
            gpu.device.cmd_copy_image_to_buffer(cb, image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, readback.buffer, &region);
            Ok(())
        })?;
        let want = reference::denoise(&DenoiseCase {
            color: &color,
            depth: &depth,
            normal: &normal,
            history: &history,
            width: dw,
            height: dh,
            radius: params.radius,
            step: params.step,
            sigma_depth: params.sigma_depth,
            normal_power: params.normal_power,
            sigma_color: params.sigma_color,
            temporal_alpha: params.temporal_alpha,
        });
        let direct: &[[f32; 4]] = std::slice::from_raw_parts(obuf.ptr.cast(), dw * dh);
        let published: &[[f32; 4]] = std::slice::from_raw_parts(readback.ptr.cast(), dw * dh);
        let mut worst = 0.0f32;
        let mut bad = 0;
        for i in 0..dw * dh {
            for k in 0..4 {
                let e = (direct[i][k] - want[i][k]).abs();
                worst = worst.max(e);
                if e > 2e-3 + 2e-3 * want[i][k].abs() {
                    bad += 1;
                }
                if direct[i][k].to_bits() != published[i][k].to_bits() {
                    bail!("publish copy differs at {i}.{k}");
                }
            }
        }
        // The filter must actually denoise: variance of the left half drops.
        let var = |v: &[[f32; 4]]| {
            let xs: Vec<f32> = (0..dh).flat_map(|y| (4..14).map(move |x| (y, x))).map(|(y, x)| v[y * dw + x][0]).collect();
            let m = xs.iter().sum::<f32>() / xs.len() as f32;
            xs.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / xs.len() as f32
        };
        let (vin, vout) = (var(&color), var(direct));
        println!("denoise {dw}x{dh}: max abs err vs CPU {worst:.2e}, {bad} outside tolerance; variance {vin:.2e} -> {vout:.2e}; image publish bit-exact");
        ensure!(bad == 0, "denoise mismatches");
        ensure!(vout < vin * 0.5, "denoiser did not reduce variance");

        // Registry keyed by engine object.
        publish(0x1000, 0xB3F4648, OutputKind::Hits, Published { range: ranges.1, scene_generation: 1, retire_after: 5 })?;
        ensure!(lookup(0x1000, 0xB3F4648, OutputKind::Hits).is_some() && lookup(0x1000, 0xB3F4650, OutputKind::Hits).is_none());
        ensure!(publish(0x1000, 0, OutputKind::Hits, Published { range: ranges.1, scene_generation: 1, retire_after: 5 }).is_err());
        ensure!(retire(4) == 0 && retire(5) == 1);
        println!("registry: keyed publish, lookup miss, null-object refusal, timeline retire ok");

        gpu.device.device_wait_idle()?;
        kernels.destroy();
        let _ = gpu.physical;
        let _ = &gpu.instance;
    }
    Ok(())
}
