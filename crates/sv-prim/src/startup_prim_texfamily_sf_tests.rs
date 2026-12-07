//! r78: Scaleform materialize targets (engine 0x41 / 0x57 at `01A1B2FE`) on the RTX GPU.
//! Included from `startup_prim_texfamily.rs` as a child module (private items visible).
use super::*;
use crate::test_device::{Dev, MESSAGES, dev};
use std::sync::atomic::Ordering;

fn desc(fmt: u8, w: u16, h: u16) -> Desc {
    Desc { w, h, cnt: 1, kind: 1, fmt, tile: 0xff, samples: 0, mips: 1, f11: 0, f13: 0 }
}

fn whole() -> ViewRange {
    ViewRange { view_type: vk::ImageViewType::TYPE_2D, first_mip: 0, mips: 1, first_layer: 0, layers: 1 }
}

#[test]
fn lane_mapping_is_the_shared_table() {
    let (bgra, r) = scaleform_lane_format(0x57).unwrap();
    assert_eq!((bgra.format, r), (vk::Format::B8G8R8A8_UNORM, AttachmentRoute::Identity));
    assert!(is_identity(bgra.swizzle));
    let (a8, r) = scaleform_lane_format(0x41).unwrap();
    assert_eq!((a8.format, r), (vk::Format::R8_UNORM, AttachmentRoute::AlphaToRed));
    let z = vk::ComponentSwizzle::ZERO;
    assert_eq!([a8.swizzle.r, a8.swizzle.g, a8.swizzle.b, a8.swizzle.a], [z, z, z, vk::ComponentSwizzle::R]);
    assert!(scaleform_lane_format(0x1c).is_none());
    // Outside the materialize arm the generic owner keeps refusing both codes.
    assert!(scaleform_target_format(0x41).is_none());
    let lane = ScaleformLane::enter();
    assert!(scaleform_target_format(0x41).is_some());
    drop(lane);
    assert!(scaleform_target_format(0x57).is_none());
}

#[test]
fn scaleform_targets_are_sampled_and_renderable_with_engine_byte_order() {
    let _queue = crate::test_device::serial();
    let d = dev();
    let (inst, phys, device) = (&d.instance, d.physical, &d.device);
    // Without the lane: still refused (unchanged behaviour for every other caller).
    assert!(make_image_on_device(inst, phys, device, &desc(0x41, 64, 32), false, None).unwrap().is_none());
    let lane = ScaleformLane::enter();
    let a8 = make_image_on_device(inst, phys, device, &desc(0x41, 64, 32), false, None).unwrap().expect("A8 target");
    let bgra = make_image_on_device(inst, phys, device, &desc(0x57, 64, 64), false, None).unwrap().expect("BGRA target");
    drop(lane);
    for (img, fmt, route) in [
        (&a8, vk::Format::R8_UNORM, AttachmentRoute::AlphaToRed),
        (&bgra, vk::Format::B8G8R8A8_UNORM, AttachmentRoute::Identity),
    ] {
        assert_eq!((img.format, img.attachment_route), (fmt, route));
        assert!(img.usage.contains(
            vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::TRANSFER_DST
                | vk::ImageUsageFlags::TRANSFER_SRC
        ));
        assert!(make_view(img, whole(), Role::Sampled, None).unwrap().is_some(), "{fmt:?} sampled view");
        assert!(make_view(img, whole(), Role::ColorAttachment, None).unwrap().is_some(), "{fmt:?} identity attachment view");
    }
    // Engine 0x57 = logical RGBA over BGRA memory: clear (0.2,0.4,0.6,0.8) stores B,G,R,A bytes.
    let bytes = unsafe { clear_and_read(d, &bgra, [0.2, 0.4, 0.6, 0.8], 4) };
    assert_eq!(&bytes[..4], &[153, 102, 51, 204]);
    let bytes = unsafe { clear_and_read(d, &a8, [0.8, 0.0, 0.0, 0.0], 1) };
    assert_eq!(bytes[0], 204);
    let n = MESSAGES.load(Ordering::SeqCst);
    eprintln!("validation layer {}: {n} warnings/errors", if d.validation { "enabled" } else { "not installed" });
    assert_eq!(n, 0);
}

/// vkCmdClearColorImage then copy texel (0,0) back, synchronization2 barriers:
/// UNDEFINED -> TRANSFER_DST_OPTIMAL (clear) -> TRANSFER_SRC_OPTIMAL (copy) -> host read.
unsafe fn clear_and_read(d: &Dev, img: &NativeImage, color: [f32; 4], len: u64) -> Vec<u8> {
    unsafe {
        let dev = &d.device;
        let buf = dev
            .create_buffer(&vk::BufferCreateInfo::default().size(len.max(4)).usage(vk::BufferUsageFlags::TRANSFER_DST), None)
            .unwrap();
        let req = dev.get_buffer_memory_requirements(buf);
        let props = d.instance.get_physical_device_memory_properties(d.physical);
        let want = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let index = (0..props.memory_type_count)
            .find(|&i| req.memory_type_bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(want))
            .unwrap();
        let mem = dev
            .allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None)
            .unwrap();
        dev.bind_buffer_memory(buf, mem, 0).unwrap();
        let pool = dev.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(0), None).unwrap();
        let cmd = dev
            .allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )
            .unwrap()[0];
        dev.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default()).unwrap();
        let range = vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: 0,
            level_count: 1,
            base_array_layer: 0,
            layer_count: 1,
        };
        let to_dst = [vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::NONE)
            .src_access_mask(vk::AccessFlags2::NONE)
            .dst_stage_mask(vk::PipelineStageFlags2::CLEAR)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .image(img.image)
            .subresource_range(range)];
        dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&to_dst));
        dev.cmd_clear_color_image(
            cmd,
            img.image,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &vk::ClearColorValue { float32: color },
            &[range],
        );
        let to_src = [vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::CLEAR)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .image(img.image)
            .subresource_range(range)];
        dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&to_src));
        dev.cmd_copy_image_to_buffer(
            cmd,
            img.image,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            buf,
            &[vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                })
                .image_extent(vk::Extent3D { width: 1, height: 1, depth: 1 })],
        );
        let to_host = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)];
        dev.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&to_host));
        dev.end_command_buffer(cmd).unwrap();
        let fence = dev.create_fence(&vk::FenceCreateInfo::default(), None).unwrap();
        let cmds = [cmd];
        dev.queue_submit(dev.get_device_queue(0, 0), &[vk::SubmitInfo::default().command_buffers(&cmds)], fence).unwrap();
        dev.wait_for_fences(&[fence], true, u64::MAX).unwrap();
        let mapped = dev.map_memory(mem, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).unwrap();
        let out = std::slice::from_raw_parts(mapped.cast::<u8>(), len as usize).to_vec();
        dev.unmap_memory(mem);
        dev.destroy_fence(fence, None);
        dev.destroy_command_pool(pool, None);
        dev.destroy_buffer(buf, None);
        dev.free_memory(mem, None);
        out
    }
}
