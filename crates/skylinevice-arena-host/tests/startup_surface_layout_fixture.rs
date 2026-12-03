#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code)]
#[path = "../src/stream/startup_surface_layout.rs"]
mod layout;
#[path = "../src/stream/startup_txd_layout.rs"]
mod old_txd;
use anyhow::{Context, Result, anyhow};
use ash::{Entry, vk};
use layout::{DETILE_SPIRV, SourceDesc, SurfaceLayout};
use std::{ffi::CStr, io::Cursor};

#[test]
fn rtx5080_tiled_to_optimal_image_readback() -> Result<()> {
    unsafe { replay() }
}

#[test]
fn recorded_mode5_thin_layout_matches_legacy() -> Result<()> {
    let inventory = std::env::var_os("SKYLINEVICE_TXD_INVENTORY")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("target/ps5-txd-frontier-inventory.tsv"));
    let text = std::fs::read_to_string(inventory)?;
    let mut count = 0;
    for row in text.lines().skip(1) {
        let fields: Vec<_> = row.split('\t').collect();
        let field = |i: usize| -> Result<u32> {
            Ok(u32::from_str_radix(
                fields[i].strip_prefix("0x").unwrap_or(fields[i]),
                if fields[i].starts_with("0x") { 16 } else { 10 },
            )?)
        };
        let kind = field(10)? as u8;
        let mode = field(16)? as u8;
        if !matches!(kind, 1 | 2) || mode != 5 {
            continue;
        }
        let hw = field(13)? as u8;
        let footprint = field(18)? as usize;
        let [w, h, layers, levels] = [field(7)?, field(8)?, field(9)?, field(11)?];
        let (b, block_texels) =
            layout::txd_storage_geometry(hw).context("unexpected source format")?;
        let old = old_txd::plan_txd_layout(old_txd::TxdSourceDesc {
            kind,
            hw_format: hw,
            tile_mode: mode,
            width: w,
            height: h,
            depth_or_layers: layers,
            mip_levels: levels,
            footprint,
        })
        .map_err(|e| anyhow!(e))?;
        let new = SurfaceLayout::plan(SourceDesc {
            extent: [w, h],
            layers,
            levels,
            mode,
            block_texels,
            block_bytes: b,
            base_xor_bytes: 0,
            expected_bytes: footprint as u64,
        })
        .map_err(|e| anyhow!(e))?;
        let key = layout::SurfaceKey {
            image: 300,
            backing: count + 1,
            generation: 0,
        };
        let lease = layout::SourceLease::new(key, new).map_err(|e| anyhow!(e))?;
        let new = layout::resolve(key).context("TXD source lease not published")?;
        let src: Vec<u8> = (0..footprint)
            .map(|i| ((i * 181 + (i >> 5) * 29 + (i >> 13) * 53) % 251) as u8)
            .collect();
        for (i, (a, b)) in old.mips.iter().zip(&new.levels).enumerate() {
            assert_eq!(b.extent, [a.extent[0], a.extent[1]]);
            assert_eq!(b.source_offset, a.source_offset as u64);
            assert_eq!(b.source_row_pitch, a.source_pitch_bytes as u64);
            assert_eq!(
                b.tail_origin,
                a.tail_origin.map(|pair| pair.map(|axis| axis as u32))
            );
            let mut expected = vec![0; a.tight_layer_bytes];
            let mut output = vec![0; a.tight_layer_bytes];
            let level = i as u32;
            old.detile_mip(&src, level, layers - 1, 1, &mut expected)
                .map_err(|e| anyhow!(e))?;
            lease
                .plan
                .detile_layers(level, layers - 1, 1, &src, &mut output)
                .map_err(|e| anyhow!(e))?;
            assert_eq!(output, expected, "inventory record {} mip {i}", fields[6]);
        }
        drop(lease);
        assert!(layout::resolve(key).is_none());
        count += 1;
    }
    assert!(count >= 28);
    println!(
        "{count} inventoried mode-5 thin layouts and synthetic payloads matched the existing TXD oracle"
    );
    Ok(())
}

#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn replay() -> Result<()> {
    use vk::{
        AccessFlags as A, BufferUsageFlags as B, ImageLayout as L, MemoryPropertyFlags as M,
        PipelineStageFlags as S,
    };
    let entry = Entry::load()?;
    let inst = entry.create_instance(
        &vk::InstanceCreateInfo::default()
            .application_info(&vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1)),
        None,
    )?;
    let physical = inst
        .enumerate_physical_devices()?
        .into_iter()
        .find(|&p| {
            CStr::from_ptr(inst.get_physical_device_properties(p).device_name.as_ptr())
                .to_string_lossy()
                .contains("RTX 5080")
        })
        .context("RTX 5080 not present")?;
    let format = vk::Format::R8G8B8A8_UNORM;
    let checked = inst.get_physical_device_format_properties(physical, format);
    assert!(
        checked
            .optimal_tiling_features
            .contains(vk::FormatFeatureFlags::TRANSFER_SRC | vk::FormatFeatureFlags::TRANSFER_DST)
    );
    let props = inst.get_physical_device_memory_properties(physical);
    let family = inst
        .get_physical_device_queue_family_properties(physical)
        .iter()
        .position(|q| {
            q.queue_flags
                .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
        })
        .context("graphics + compute queue")? as u32;
    let dev = inst.create_device(
        physical,
        &vk::DeviceCreateInfo::default()
            .queue_create_infos(&[vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])]),
        None,
    )?;
    let queue = dev.get_device_queue(family, 0);
    let memory = |req: vk::MemoryRequirements, flags: M| -> Result<_> {
        let i = (0..props.memory_type_count)
            .find(|&i| {
                (req.memory_type_bits & (1 << i)) != 0
                    && props.memory_types[i as usize]
                        .property_flags
                        .contains(flags)
            })
            .context("matching memory")?;
        Ok(dev.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(i),
            None,
        )?)
    };
    let make_buffer = |size, usage, flags| -> Result<_> {
        let b = dev.create_buffer(
            &vk::BufferCreateInfo::default().size(size).usage(usage),
            None,
        )?;
        let m = memory(dev.get_buffer_memory_requirements(b), flags)?;
        dev.bind_buffer_memory(b, m, 0)?;
        Ok((b, m))
    };
    let bindings = [0, 1].map(|i| {
        vk::DescriptorSetLayoutBinding::default()
            .binding(i)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::COMPUTE)
    });
    let setlayout = dev.create_descriptor_set_layout(
        &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
        None,
    )?;
    let pl = dev.create_pipeline_layout(
        &vk::PipelineLayoutCreateInfo::default()
            .set_layouts(&[setlayout])
            .push_constant_ranges(&[vk::PushConstantRange {
                stage_flags: vk::ShaderStageFlags::COMPUTE,
                offset: 0,
                size: 128,
            }]),
        None,
    )?;
    let words = ash::util::read_spv(&mut Cursor::new(DETILE_SPIRV))?;
    let shader =
        dev.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None)?;
    let pipe = dev
        .create_compute_pipelines(
            vk::PipelineCache::null(),
            &[vk::ComputePipelineCreateInfo::default().layout(pl).stage(
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::COMPUTE)
                    .module(shader)
                    .name(c"main"),
            )],
            None,
        )
        .map_err(|(_, e)| anyhow!("create detile pipeline: {e}"))?[0];
    let pool = dev.create_descriptor_pool(
        &vk::DescriptorPoolCreateInfo::default()
            .max_sets(1)
            .pool_sizes(&[vk::DescriptorPoolSize {
                ty: vk::DescriptorType::STORAGE_BUFFER,
                descriptor_count: 2,
            }]),
        None,
    )?;
    let set = dev.allocate_descriptor_sets(
        &vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(pool)
            .set_layouts(&[setlayout]),
    )?[0];
    let cp = dev.create_command_pool(
        &vk::CommandPoolCreateInfo::default().queue_family_index(family),
        None,
    )?;
    let cb = dev.allocate_command_buffers(
        &vk::CommandBufferAllocateInfo::default()
            .command_pool(cp)
            .command_buffer_count(1),
    )?[0];
    let host = M::HOST_VISIBLE | M::HOST_COHERENT;
    // Skinny microtiles, multi-macrotile 64K standard and two XOR equations,
    // irregular dimensions, nonzero slice and nonzero shifted XOR.
    for (mode, w, h, footprint, xor, layers) in [
        (1, 19, 21, 2304, 0, 1),
        (9, 131, 129, 262144, 0, 1),
        (24, 131, 129, 524288, 0x5600, 2),
        (27, 131, 129, 524288, 0x5600, 2),
    ] {
        let desc = SourceDesc {
            extent: [w, h],
            layers,
            levels: 1,
            mode,
            block_texels: [1, 1],
            block_bytes: 4,
            base_xor_bytes: xor,
            expected_bytes: footprint,
        };
        let layout = SurfaceLayout::plan(desc).map_err(|s| anyhow!("{s}, mode {mode}"))?;
        let size = layout.levels[0].tight_bytes;
        let src: Vec<u8> = (0..footprint)
            .map(|i| ((i * 181 + (i >> 5) * 29 + (i >> 13) * 53) % 251) as u8)
            .collect();
        let mut expected = vec![0; size as usize];
        layout
            .detile(0, layers - 1, &src, &mut expected)
            .map_err(|e| anyhow!(e))?;
        let (ub, um) = make_buffer(footprint, B::STORAGE_BUFFER, host)?;
        let (tb, tm) = make_buffer(size, B::STORAGE_BUFFER | B::TRANSFER_SRC, M::DEVICE_LOCAL)?;
        let (rb, rm) = make_buffer(size, B::TRANSFER_DST, host)?;
        let ptr = dev.map_memory(um, 0, footprint, vk::MemoryMapFlags::empty())?;
        std::ptr::copy_nonoverlapping(src.as_ptr(), ptr.cast(), src.len());
        dev.unmap_memory(um);
        let infos = [ub, tb].map(|b| {
            [vk::DescriptorBufferInfo::default()
                .buffer(b)
                .range(vk::WHOLE_SIZE)]
        });
        let writes = [0, 1].map(|i| {
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(i)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .buffer_info(&infos[i as usize])
        });
        dev.update_descriptor_sets(&writes, &[]);
        let extent = vk::Extent3D {
            width: w,
            height: h,
            depth: 1,
        };
        let img = dev.create_image(
            &vk::ImageCreateInfo::default()
                .format(format)
                .extent(extent)
                .image_type(vk::ImageType::TYPE_2D)
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST),
            None,
        )?;
        let im = memory(dev.get_image_memory_requirements(img), M::DEVICE_LOCAL)?;
        dev.bind_image_memory(img, im, 0)?;
        dev.begin_command_buffer(
            cb,
            &vk::CommandBufferBeginInfo::default()
                .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
        )?;
        dev.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, pipe);
        dev.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, pl, 0, &[set], &[]);
        let push = layout.gpu_push(0, layers - 1).map_err(|e| anyhow!(e))?;
        // Force chunking on a small fixture so word_start is exercised.
        layout::record_detile(&dev, cb, pl, push, 7).map_err(|e| anyhow!(e))?;
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        let barrier = |old, new, src, dst| {
            vk::ImageMemoryBarrier::default()
                .image(img)
                .subresource_range(range)
                .old_layout(old)
                .new_layout(new)
                .src_access_mask(src)
                .dst_access_mask(dst)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        };
        dev.cmd_pipeline_barrier(
            cb,
            S::COMPUTE_SHADER,
            S::TRANSFER,
            vk::DependencyFlags::empty(),
            &[vk::MemoryBarrier::default()
                .src_access_mask(A::SHADER_WRITE)
                .dst_access_mask(A::TRANSFER_READ)],
            &[],
            &[barrier(
                L::UNDEFINED,
                L::TRANSFER_DST_OPTIMAL,
                A::empty(),
                A::TRANSFER_WRITE,
            )],
        );
        let region = [vk::BufferImageCopy::default()
            .image_extent(extent)
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )];
        dev.cmd_copy_buffer_to_image(cb, tb, img, L::TRANSFER_DST_OPTIMAL, &region);
        dev.cmd_pipeline_barrier(
            cb,
            S::TRANSFER,
            S::TRANSFER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[barrier(
                L::TRANSFER_DST_OPTIMAL,
                L::TRANSFER_SRC_OPTIMAL,
                A::TRANSFER_WRITE,
                A::TRANSFER_READ,
            )],
        );
        dev.cmd_copy_image_to_buffer(cb, img, L::TRANSFER_SRC_OPTIMAL, rb, &region);
        dev.cmd_pipeline_barrier(
            cb,
            S::TRANSFER,
            S::HOST,
            vk::DependencyFlags::empty(),
            &[vk::MemoryBarrier::default()
                .src_access_mask(A::TRANSFER_WRITE)
                .dst_access_mask(A::HOST_READ)],
            &[],
            &[],
        );
        dev.end_command_buffer(cb)?;
        dev.queue_submit(
            queue,
            &[vk::SubmitInfo::default().command_buffers(&[cb])],
            vk::Fence::null(),
        )?;
        dev.queue_wait_idle(queue)?;
        let ptr = dev.map_memory(rm, 0, size, vk::MemoryMapFlags::empty())?;
        let output = std::slice::from_raw_parts::<u8>(ptr.cast(), size as usize);
        let mismatch = output.iter().zip(&expected).position(|(a, b)| a != b);
        dev.unmap_memory(rm);
        dev.reset_command_pool(cp, vk::CommandPoolResetFlags::empty())?;
        dev.destroy_image(img, None);
        dev.free_memory(im, None);
        for (b, m) in [(ub, um), (tb, tm), (rb, rm)] {
            dev.destroy_buffer(b, None);
            dev.free_memory(m, None);
        }
        assert_eq!(mismatch, None, "mode {mode} native image mismatch");
        println!("RTX 5080 mode {mode}: {size} bytes matched after optimal image readback");
    }
    dev.destroy_command_pool(cp, None);
    dev.destroy_descriptor_pool(pool, None);
    dev.destroy_pipeline(pipe, None);
    dev.destroy_shader_module(shader, None);
    dev.destroy_pipeline_layout(pl, None);
    dev.destroy_descriptor_set_layout(setlayout, None);
    dev.destroy_device(None);
    inst.destroy_instance(None);
    Ok(())
}
