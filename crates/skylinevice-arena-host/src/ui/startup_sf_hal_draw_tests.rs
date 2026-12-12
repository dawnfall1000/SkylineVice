//! Real-device fixtures of the 01A1FFA0 native draw (`native_draw`).
//!
//! Both menu pairs of the stock capture (`svtrace-stock2/cap-001-flip3000`) are
//! taken from the mounted FXDB by their stage identities, not by name:
//! * `scaleform_shaders_base2` VS 0-102 (`VBatchVertexEAlpha`, capture
//!   f2f6af20bb917844) + PS 1-119 (`FVertexEAlpha`, 44dbed3fe69fc2b4);
//! * VS 0-106 (`VBatchVertexCxformEAlpha`, 86f7ddcb5cce2701) + PS 1-127
//!   (`FVertexCxformEAlpha`, dd676f6833d36e5b).
//!
//! (The capture shader binaries equal the code bytes of those SGA programs.)
//! Each pass is lowered by sv-shader, joined with its FXDB link
//! (`link_graphics_pass`: user-data layout and pass-table keys) by the shared
//! binder, and drawn through `native_draw` + `record_in_scope` on the real
//! device with the stock capture's fixed state: R8G8B8A8_UNORM target, blend
//! SRC_ALPHA/ONE_MINUS_SRC_ALPHA (alpha ONE/ONE_MINUS_SRC_ALPHA), no
//! depth/stencil, no cull, Y-flipped viewport, the stride-16 Scaleform batch
//! layout (colour RGBA8 @0, factor RGBA8 @4, position RG32F @8; declaration
//! words as `0252B410` packs them, `startup_menu_vertex_decl`), UINT16 indices,
//! and the VS uniform rows as the pass-table F span (`00090520`).
//!
//! When `SKYLINEVICE_SF_BATCH_DUMP` names a stock probe capture of
//! `svtrace-sf5.probes` (events.jsonl + images/), the first menu batch is
//! replayed from its dumped bytes and compared with the stock image.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ash::vk;

use super::*;
use crate::startup_effect_db::{MountedMember, decode_mode_zero};
use crate::startup_effect_readiness::{EffectReadiness, PassReadiness, StageId};
use crate::startup_reader_chokes::{Lease, Recording};
use crate::startup_regular_pass::AttachmentAccess;
use super::super::{record_load_scope, rendering_attachment, reuse_attachment};

const EFFECT: &str = "scaleform_shaders_base2";
/// Stock capture blend slot 0 in the colour interner encoding (`blend_state`).
const STOCK_BLEND: [u8; 8] = [1, 5, 6, 1, 2, 6, 1, 0xf];
const NO_DEPTH: [u8; 24] = [0; 24];
const NO_CULL: [u8; 16] = [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0];

fn readiness(path: &std::path::Path) -> Result<EffectReadiness> {
    let bytes = std::fs::read(path)?;
    let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
    let catalog = decode_mode_zero(
        MountedMember { expected_path: name, opened_path: name, logical_len: bytes.len(), extended_stages: false },
        bytes.into(),
    )?;
    Ok(EffectReadiness::build_for_effect(Arc::new(catalog), false, EFFECT)?)
}

/// The 0x1005/0x100e batch declaration as the stock record holds it (stock probe
/// `sf_batch_dump`, record `[[[HAL+2578]+10]+10]`, flags 1, 3 words): semantic 24
/// (acolor) RGBA8 0x1c @0, 25 (afactor) RGBA8 0x1c @4, 0 (pos) RG32F 0x10 @8.
const STOCK_DECL_WORDS: [u32; 3] = [0x6000_0E06, 0x6400_8E0E, 0x0001_0800];

fn batch_declaration() -> menu::vertex_decl::Declaration {
    menu::vertex_decl::Declaration { flags: 1, words: STOCK_DECL_WORDS.to_vec() }
}

/// (technique, variation, pass) of the pass linking `vertex` + `fragment`.
fn find_pass<'a>(ready: &'a EffectReadiness, vertex: u32, fragment: u32) -> Result<(usize, usize, &'a PassReadiness)> {
    let entry = ready.effect(EFFECT).context("no scaleform_shaders_base2")?;
    for technique in &entry.techniques {
        for variation in 0..technique.passes.len() {
            let pass = entry.pass(technique.ordinal, variation).context("pass")?;
            if let PassStages::Graphics { vertex: v, fragment: Some(f), .. } = &pass.stages
                && *v == (StageId { family: 0, ordinal: vertex })
                && *f == (StageId { family: 1, ordinal: fragment })
            {
                return Ok((technique.ordinal, variation, pass));
            }
        }
    }
    anyhow::bail!("{EFFECT}: no pass links VS 0-{vertex} with PS 1-{fragment}")
}

struct Gpu {
    instance: ash::Instance,
    device: Option<ash::Device>,
    objects: Vec<Box<dyn FnOnce(&ash::Device)>>,
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            if let Some(device) = &self.device {
                let _ = device.device_wait_idle();
                for destroy in self.objects.drain(..).rev() {
                    destroy(device);
                }
                device.destroy_device(None);
            }
            self.instance.destroy_instance(None);
        }
    }
}

/// One batch to draw: vertex bytes (stride 16), UINT16 indices, the VS F span.
struct Replay {
    vertices: Vec<u8>,
    indices: Vec<u16>,
    rows: Vec<u8>,
    prior: [u8; 4],
}

/// Draw `replay` through the lowered pass and `native_draw`; returns the W x H target.
fn draw_batch(ready: &EffectReadiness, vertex: u32, fragment: u32, replay: &Replay, w: u32, h: u32) -> Result<Vec<[u8; 4]>> {
    draw_batch_with_depth(ready, vertex, fragment, replay, w, h, vk::Format::UNDEFINED)
}

/// As `draw_batch`; with a depth format the scope also attaches the selected depth
/// (and, for a combined format, the same view as its stencil attachment), and the
/// owner's pipeline names the same formats (r86: engine 0x14 = D32_SFLOAT_S8_UINT).
fn draw_batch_with_depth(ready: &EffectReadiness, vertex: u32, fragment: u32, replay: &Replay, w: u32, h: u32, depth_format: vk::Format) -> Result<Vec<[u8; 4]>> {
    let (technique, variation, _) = find_pass(ready, vertex, fragment)?;
    draw_selected(ready, EFFECT, technique, variation, replay, w, h, depth_format, None)
}

fn draw_selected(
    ready: &EffectReadiness,
    effect: &'static str,
    technique: usize,
    variation: usize,
    replay: &Replay,
    w: u32,
    h: u32,
    depth_format: vk::Format,
    stencil_wrap: Option<&mut Vec<u8>>,
) -> Result<Vec<[u8; 4]>> {
    let entry = ready.effect(effect).context("effect")?;
    let pass = entry.pass(technique, variation).context("selected Scaleform pass")?;
    let mut ids = HashMap::new();
    let link = crate::startup_native_pass_slots::link_graphics_pass(ready, entry, effect, pass.ordinal, &mut |class, hash| {
        let next = ids.len() as u16 + 1;
        *ids.entry((class, hash)).or_insert(next)
    })?;
    let user = binder::PassUserData::from_link_bytes(link.user)?;
    let slots = link.keys();
    let mut route: SvRoute<DrawKey> = SvRoute::from_pass(ready, effect, technique, variation, &pass.stages, Default::default())?;
    // The F span the VS reads (stage 0); the PS has no uniforms (stock psend -1).
    let programs: Vec<_> = route.stages.iter().map(binder::LoweredStage::program).collect();
    let plan = binder::plan(&user, &slots, &programs)?;
    let f_slots: Vec<_> = plan
        .bindings
        .iter()
        .filter_map(|b| b.slot.filter(|k| k.table == Table::F).map(|k| (k, b.stages)))
        .collect();
    // One F span, read by the VS only (the PS has no uniforms: stock psend -1).
    ensure!(
        f_slots.len() == 1 && f_slots[0].1 == vk::ShaderStageFlags::VERTEX,
        "{effect} technique {technique}: F slots {f_slots:?}"
    );
    let f_slots: Vec<_> = f_slots.into_iter().map(|(k, _)| k).collect();
    let constants = HashMap::from([((0u8, f_slots[0].slot), Arc::new(replay.rows.clone()))]);
    eprintln!(
        "sf-hal fixture: {effect} technique {technique} variation {variation} ({}), F slot {:?}, {} rows bytes",
        program_ids(&pass.stages),
        f_slots[0],
        replay.rows.len()
    );
    unsafe {
        let entry = ash::Entry::load()?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let mut gpu = Gpu { instance: entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?, device: None, objects: Vec::new() };
        let instance = gpu.instance.clone();
        let (physical, family) = instance
            .enumerate_physical_devices()?
            .into_iter()
            .find_map(|p| {
                instance
                    .get_physical_device_queue_family_properties(p)
                    .iter()
                    .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                    .map(|family| (p, family as u32))
            })
            .context("no Vulkan graphics device")?;
        let mem = instance.get_physical_device_memory_properties(physical);
        let mut features13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true).synchronization2(true);
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
        gpu.device = Some(instance.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queues).push_next(&mut features13), None)?);
        let device = gpu.device.clone().unwrap();
        let choose = |req: vk::MemoryRequirements, flags: vk::MemoryPropertyFlags| -> Result<vk::DeviceMemory> {
            let index = (0..mem.memory_type_count)
                .find(|&i| req.memory_type_bits & (1 << i) != 0 && mem.memory_types[i as usize].property_flags.contains(flags))
                .context("fixture memory type unavailable")?;
            Ok(device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None)?)
        };
        let objects = std::cell::RefCell::new(Vec::<Box<dyn FnOnce(&ash::Device)>>::new());
        let host_buffer = |bytes: &[u8], usage: vk::BufferUsageFlags| -> Result<(vk::Buffer, vk::DeviceMemory)> {
            let size = bytes.len().max(4) as u64;
            let buffer = device.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None)?;
            let memory = choose(device.get_buffer_memory_requirements(buffer), vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)?;
            device.bind_buffer_memory(buffer, memory, 0)?;
            if !bytes.is_empty() {
                let mapped = device.map_memory(memory, 0, size, vk::MemoryMapFlags::empty())?;
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped.cast::<u8>(), bytes.len());
                device.unmap_memory(memory);
            }
            objects.borrow_mut().push(Box::new(move |d: &ash::Device| {
                d.destroy_buffer(buffer, None);
                d.free_memory(memory, None);
            }));
            Ok((buffer, memory))
        };
        let lease: Lease = Arc::new(());
        let slice = |buffer| BufferSlice { buffer, offset: 0, range: vk::WHOLE_SIZE, lease: lease.clone() };
        let (vb, _) = host_buffer(&replay.vertices, vk::BufferUsageFlags::VERTEX_BUFFER)?;
        let index_bytes: Vec<u8> = replay.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let (ib, _) = host_buffer(&index_bytes, vk::BufferUsageFlags::INDEX_BUFFER)?;
        // RGBA8 ends on a four-byte boundary. A stencil-only copy packs one byte per pixel.
        let stencil_offset = w as usize * h as usize * 4;
        let mut readback_size = stencil_offset;
        let mut depth_key = NO_DEPTH;
        let mut depth_usage = vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED;
        let mut stencil_clear = 0;
        if stencil_wrap.is_some() {
            ensure!(depth_format == vk::Format::D32_SFLOAT_S8_UINT);
            depth_key[3..10].copy_from_slice(&[1, 0xff, 0xff, 1, 1, 7, 8]);
            depth_key[22] = 1;
            stencil_clear = 255;
            depth_usage |= vk::ImageUsageFlags::TRANSFER_SRC;
            readback_size += w as usize * h as usize;
        }
        let (readback, readback_memory) = host_buffer(&vec![0u8; readback_size], vk::BufferUsageFlags::TRANSFER_DST)?;
        let range = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1);
        let format = vk::Format::R8G8B8A8_UNORM; // stock RT fmt 10 / vk 37
        let target = device.create_image(
            &vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(vk::Extent3D { width: w, height: h, depth: 1 })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC),
            None,
        )?;
        let target_memory = choose(device.get_image_memory_requirements(target), vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        device.bind_image_memory(target, target_memory, 0)?;
        let view = device.create_image_view(&vk::ImageViewCreateInfo::default().image(target).view_type(vk::ImageViewType::TYPE_2D).format(format).subresource_range(range), None)?;
        objects.borrow_mut().push(Box::new(move |d: &ash::Device| {
            d.destroy_image_view(view, None);
            d.destroy_image(target, None);
            d.free_memory(target_memory, None);
        }));

        let depth_aspects = sv_vkcore::vk_formats::depth_aspects(depth_format);
        let depth_range = vk::ImageSubresourceRange::default().aspect_mask(depth_aspects).level_count(1).layer_count(1);
        let depth_target = if depth_format != vk::Format::UNDEFINED {
            let image = device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(depth_format)
                    .extent(vk::Extent3D { width: w, height: h, depth: 1 })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(depth_usage),
                None,
            )?;
            let memory = choose(device.get_image_memory_requirements(image), vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            device.bind_image_memory(image, memory, 0)?;
            let dview = device.create_image_view(&vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(depth_format).subresource_range(depth_range), None)?;
            objects.borrow_mut().push(Box::new(move |d: &ash::Device| {
                d.destroy_image_view(dview, None);
                d.destroy_image(image, None);
                d.free_memory(memory, None);
            }));
            Some((image, dview))
        } else {
            None
        };
        let extent = vk::Extent2D { width: w, height: h };
        // Stock viewport {x 0, y H, w W, h -H, 0..1}; scissor full target.
        let viewport = vk::Viewport { x: 0.0, y: h as f32, width: w as f32, height: -(h as f32), min_depth: 0.0, max_depth: 1.0 };
        let scissor = vk::Rect2D { offset: vk::Offset2D::default(), extent };
        let batch = Batch {
            ids: (1, 0, 0, 4),
            colour_slot: STOCK_BLEND,
            depth_key,
            raster_key: NO_CULL,
            context_mask: 0xf,
            stencil_reference: 0,
            declaration: batch_declaration(),
            stride: 16,
            color_format: format,
            depth_format,
            viewport,
            scissor,
            vertex: slice(vb),
            index: slice(ib),
            count: replay.indices.len() as u32,
            first_index: 0,
        };
        let mut no_bank = || -> Result<crate::startup_sf_publish::null_texture::SamplerBank> { anyhow::bail!("untextured fixture has no sampler bank") };
        let mut no_zero = |_: &sv_shader::DescKind| -> Result<crate::startup_reader_chokes::NativeBinding> { anyhow::bail!("untextured fixture has no zero slot") };
        let mut inputs = DrawInputs { image: 0, words: vec![], bank: &mut no_bank, zero: &mut no_zero };
        let (draw, blend) = native_draw(&mut route, &device, ready, &pass.stages, &user, &slots, &batch, &constants, None, &mut inputs, &mut |bytes| {
            let (buffer, _) = host_buffer(bytes, vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::UNIFORM_BUFFER)?;
            Ok(BufferSlice { buffer, offset: 0, range: bytes.len() as u64, lease: lease.clone() })
        })?;
        ensure!(blend.src_color_blend_factor == vk::BlendFactor::SRC_ALPHA && blend.dst_color_blend_factor == vk::BlendFactor::ONE_MINUS_SRC_ALPHA);

        let mut commands = crate::startup_frame_commands::FrameCommands::new(&device, device.get_device_queue(family, 0), family)?;
        let frame = commands.begin(8)?.context("fixture recording busy")?;
        let cb = frame.command_buffer();
        let color = AttachmentAccess {
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            access: vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        };
        let undefined = AttachmentAccess { layout: vk::ImageLayout::UNDEFINED, stage: vk::PipelineStageFlags2::NONE, access: vk::AccessFlags2::NONE };
        let area = vk::Rect2D::default().extent(extent);
        let prior = replay.prior.map(|c| f32::from(c) / 255.0);
        let init = [rendering_attachment(view, color.layout)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: prior } })];
        record_load_scope(&device, cb, &[reuse_attachment(target, range, undefined, color)],
            &vk::RenderingInfo::default().layer_count(1).render_area(area).color_attachments(&init), || Ok(()))?;
        let depth_access = AttachmentAccess {
            layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
            access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
        };
        let mut retained: Vec<Lease> = vec![];
        {
            let mut rec = Recording {
                device: &device,
                command: cb,
                frame: frame.key().generation(),
                key: Some(frame.key()),
                dynamic_rendering: true,
                retain: &mut |lease| {
                    retained.push(lease);
                    Ok(())
                },
            };
            draws::prepare_reads(&mut rec, 0x7b1d_0000_0000, &draw)?;
            let attachment = [rendering_attachment(view, color.layout)];
            let mut barriers = vec![reuse_attachment(target, range, color, color)];
            let depth_info = depth_target.map(|(image, dview)| {
                barriers.push(reuse_attachment(image, depth_range, undefined, depth_access));
                rendering_attachment(dview, depth_access.layout)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .clear_value(vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: 0.0, stencil: stencil_clear } })
            });
            let mut info = vk::RenderingInfo::default().layer_count(1).render_area(area).color_attachments(&attachment);
            if let Some(depth) = depth_info.as_ref() {
                info = info.depth_attachment(depth);
                if depth_aspects.contains(vk::ImageAspectFlags::STENCIL) {
                    info = info.stencil_attachment(depth);
                }
            }
            record_load_scope(&device, cb, &barriers, &info, || draws::record_in_scope(&mut rec, &draw))?;
        }
        commands.retain(frame.key(), Arc::new(retained))?;
        let copy = AttachmentAccess { layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL, stage: vk::PipelineStageFlags2::COPY, access: vk::AccessFlags2::TRANSFER_READ };
        let mut transfers = vec![reuse_attachment(target, range, color, copy)];
        if stencil_wrap.is_some() {
            transfers.push(reuse_attachment(depth_target.unwrap().0, depth_range, depth_access, copy));
        }
        device.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&transfers));
        device.cmd_copy_image_to_buffer(cb, target, copy.layout, readback, &[vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1))
            .image_extent(vk::Extent3D { width: w, height: h, depth: 1 })]);
        if stencil_wrap.is_some() {
            device.cmd_copy_image_to_buffer(cb, depth_target.unwrap().0, copy.layout, readback, &[vk::BufferImageCopy::default()
                .buffer_offset(stencil_offset as u64)
                .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::STENCIL).layer_count(1))
                .image_extent(vk::Extent3D { width: w, height: h, depth: 1 })]);
        }
        device.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)]));
        let submitted = commands.submit(frame.key(), vk::SubmitInfo::default())?;
        ensure!(commands.wait_complete(submitted, u64::MAX)?, "fixture GPU did not complete");
        let mapped = device.map_memory(readback_memory, 0, readback_size as u64, vk::MemoryMapFlags::empty())?;
        let pixels = std::slice::from_raw_parts(mapped.cast::<[u8; 4]>(), (w * h) as usize).to_vec();
        if let Some(stencil) = stencil_wrap {
            *stencil = std::slice::from_raw_parts(mapped.cast::<u8>().add(stencil_offset), readback_size - stencil_offset).to_vec();
        }
        device.unmap_memory(readback_memory);
        drop(commands);
        drop(draw);
        let _ = route.retire_pipelines();
        gpu.objects.extend(objects.into_inner());
        Ok(pixels)
    }
}

/// Asymmetric clip rectangle (x in [X0, X1], y in [Y0, Y1]) so a swapped
/// position row would move the coverage.
const X0: f32 = -0.5;
const X1: f32 = 0.25;
const Y0: f32 = -0.25;
const Y1: f32 = 0.75;

/// Two triangles covering the rectangle, one colour, factor (0, 0, batch 0, EAlpha).
fn quad(color: [u8; 4], ealpha: u8) -> (Vec<u8>, Vec<u16>) {
    let mut v = Vec::new();
    for (x, y) in [(X0, Y0), (X0, Y1), (X1, Y0), (X1, Y1)] {
        v.extend(color);
        v.extend([0u8, 0, 0, ealpha]);
        v.extend(x.to_le_bytes());
        v.extend(y.to_le_bytes());
    }
    (v, vec![0, 1, 2, 2, 1, 3])
}

/// r99: a complex-mesh-shaped batch: an `nx` x `ny` grid of cells (two
/// triangles each, shared vertices) over the same rectangle as `quad`, stride 16
/// (colour, factor, RG32F position), UINT16 indices. Stock's 12 complex draws
/// carry 2934..4503 indices; 37 x 20 cells give 4440.
fn grid(color: [u8; 4], ealpha: u8, nx: u16, ny: u16) -> (Vec<u8>, Vec<u16>) {
    let mut v = Vec::new();
    for j in 0..=ny {
        for i in 0..=nx {
            let x = X0 + (X1 - X0) * f32::from(i) / f32::from(nx);
            let y = Y0 + (Y1 - Y0) * f32::from(j) / f32::from(ny);
            v.extend(color);
            v.extend([0u8, 0, 0, ealpha]);
            v.extend(x.to_le_bytes());
            v.extend(y.to_le_bytes());
        }
    }
    let row = nx + 1;
    let mut idx = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let a = j * row + i;
            idx.extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
    (v, idx)
}

fn covered(x: u32, y: u32, w: u32) -> bool {
    let cx = 2.0 * (x as f32 + 0.5) / w as f32 - 1.0;
    let cy = 1.0 - 2.0 * (y as f32 + 0.5) / w as f32;
    (X0..X1).contains(&cx) && (Y0..Y1).contains(&cy)
}

/// SRC_ALPHA / ONE_MINUS_SRC_ALPHA colour, ONE / ONE_MINUS_SRC_ALPHA alpha.
fn blend(src: [f32; 4], dst: [u8; 4]) -> [u8; 4] {
    let d = dst.map(|c| f32::from(c) / 255.0);
    let a = src[3].clamp(0.0, 1.0);
    let mut out = [0u8; 4];
    for c in 0..3 {
        out[c] = ((src[c].clamp(0.0, 1.0) * a + d[c] * (1.0 - a)) * 255.0).round() as u8;
    }
    out[3] = ((a + d[3] * (1.0 - a)) * 255.0).round().min(255.0) as u8;
    out
}

fn compare(pixels: &[[u8; 4]], w: u32, inside: [u8; 4], outside: [u8; 4]) -> Result<u8> {
    let mut worst = 0u8;
    for y in 0..w {
        for x in 0..w {
            let want = if covered(x, y, w) { inside } else { outside };
            let got = pixels[(y * w + x) as usize];
            for c in 0..4 {
                worst = worst.max(got[c].abs_diff(want[c]));
            }
            ensure!(got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2), "pixel ({x},{y}): got {got:?}, want {want:?}");
        }
    }
    Ok(worst)
}

fn rows(values: &[[f32; 4]]) -> Vec<u8> {
    values.iter().flatten().flat_map(|f| f.to_le_bytes()).collect()
}

/// The non-batched shader uses factor.w for edge alpha. The stray green and
/// blue bytes of vertex 3 must contribute no colour to the second triangle.
#[test]
fn vertex_ealpha_keeps_factor_rgb_out_of_solid_color() -> Result<()> {
    check_vertex_ealpha(false)
}

#[test]
fn vertex_ealpha_stencil_wrap_increments_only_covered_pixels() -> Result<()> {
    check_vertex_ealpha(true)
}

fn check_vertex_ealpha(stencil_wrap: bool) -> Result<()> {
    let Some(path) = sv_core::dump::ui_fixture_fxdb_for_test() else {
        eprintln!("sf-hal Vulkan fixture skipped: no mounted FXDB");
        return Ok(());
    };
    const BASE: &str = "scaleform_shaders_base";
    const W: u32 = 16;
    let ready = full_readiness(&path)?;
    let entry = ready.effect(BASE).context("Scaleform base effect")?;
    let technique = entry.techniques.get(32).context("base technique 32")?;
    assert_eq!(&ready.catalog().bytes()[technique.name.clone()], b"SF_VertexEAlpha");
    let pass = entry.pass(32, 0).context("SF_VertexEAlpha pass")?;
    assert_eq!(program_ids(&pass.stages), "VS 0-54 / PS 1-119");
    let color = [32, 32, 44, 255];
    for alpha in [255, 128] {
        let (mut vertices, indices) = quad(color, alpha);
        vertices[3 * 16 + 4..3 * 16 + 8].copy_from_slice(&[0, 255, 235, alpha]);
        let replay = Replay {
            vertices,
            indices,
            rows: rows(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]]),
            prior: [180, 90, 12, 64],
        };
        let mut stencil = Vec::new();
        let depth = if stencil_wrap { vk::Format::D32_SFLOAT_S8_UINT } else { vk::Format::UNDEFINED };
        let pixels = draw_selected(&ready, BASE, 32, 0, &replay, W, W, depth, stencil_wrap.then_some(&mut stencil))?;
        if stencil_wrap {
            for y in 0..W {
                for x in 0..W {
                    let expected = if covered(x, y, W) { 0 } else { 255 };
                    assert_eq!(stencil[(y * W + x) as usize], expected, "stencil ({x},{y}) alpha {alpha}");
                }
            }
        }
        let mut src = color.map(|v| f32::from(v) / 255.0);
        src[3] *= f32::from(alpha) / 255.0;
        compare(&pixels, W, blend(src, replay.prior), replay.prior)
            .with_context(|| format!("SF_VertexEAlpha factor alpha {alpha}"))?;
    }
    Ok(())
}

/// VS 0-102 / PS 1-119 (VBatchVertexEAlpha / FVertexEAlpha). Rows per batch:
/// 2 (index z*510 + 0.1 / + 1.1, literals at code +0x208 / +0x200): position
/// x = dot(row0, (x, y, 0, 1)), y = dot(row1, ...). Output colour = vertex
/// colour with alpha * factor.w (EAlpha), blended over the prior content.
#[test]
fn batch_vertex_ealpha_pair_draws_through_the_owner_on_the_real_device() -> Result<()> {
    let Some(path) = sv_core::dump::ui_fixture_fxdb_for_test() else {
        eprintln!("sf-hal Vulkan fixture skipped: no mounted FXDB");
        return Ok(());
    };
    let ready = readiness(&path)?;
    let color = [200u8, 40, 90, 200];
    let ealpha = 192u8;
    let (vertices, indices) = quad(color, ealpha);
    let replay = Replay { vertices, indices, rows: rows(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]]), prior: [20, 60, 100, 255] };
    const W: u32 = 16;
    let pixels = draw_batch(&ready, 102, 119, &replay, W, W)?;
    let c = color.map(|v| f32::from(v) / 255.0);
    let src = [c[0], c[1], c[2], c[3] * f32::from(ealpha) / 255.0];
    let worst = compare(&pixels, W, blend(src, replay.prior), replay.prior)?;
    eprintln!("sf-hal fixture VS 0-102/PS 1-119: {} pixels within {worst} of the reference", W * W);
    Ok(())
}

/// r86: the same menu batch drawn inside a scope that also attaches the selected
/// regular depth as D32_SFLOAT_S8_UINT (depth and stencil attachment, one view): the
/// owner's pipeline names that format for both planes and the pixels are unchanged
/// (the menu depth key disables both tests).
#[test]
fn batch_vertex_pair_draws_with_the_combined_regular_depth_attached() -> Result<()> {
    let Some(path) = sv_core::dump::ui_fixture_fxdb_for_test() else {
        eprintln!("sf-hal Vulkan fixture skipped: no mounted FXDB");
        return Ok(());
    };
    let ready = readiness(&path)?;
    let color = [200u8, 40, 90, 200];
    let ealpha = 192u8;
    let (vertices, indices) = quad(color, ealpha);
    let replay = Replay { vertices, indices, rows: rows(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]]), prior: [20, 60, 100, 255] };
    const W: u32 = 16;
    let pixels = draw_batch_with_depth(&ready, 102, 119, &replay, W, W, vk::Format::D32_SFLOAT_S8_UINT)?;
    let c = color.map(|v| f32::from(v) / 255.0);
    let src = [c[0], c[1], c[2], c[3] * f32::from(ealpha) / 255.0];
    let worst = compare(&pixels, W, blend(src, replay.prior), replay.prior)?;
    eprintln!("sf-hal fixture with D32_SFLOAT_S8_UINT depth+stencil attached: {} pixels within {worst} of the reference", W * W);
    Ok(())
}

/// VS 0-106 / PS 1-127 (VBatchVertexCxformEAlpha / FVertexCxformEAlpha). Rows per
/// batch: 4 (index z*1020.04 + bias, literals at code +0x218 / +0x210 / +0x208 /
/// +0x200 = 0.1 / 1.1 / 2.1 / 3.1): row 0 Cxform add, row 1 Cxform mul, rows 2/3
/// position. Output colour = colour * mul + add, alpha * factor.w.
#[test]
fn batch_vertex_cxform_pair_draws_through_the_owner_on_the_real_device() -> Result<()> {
    let Some(path) = sv_core::dump::ui_fixture_fxdb_for_test() else {
        eprintln!("sf-hal Vulkan fixture skipped: no mounted FXDB");
        return Ok(());
    };
    let ready = readiness(&path)?;
    let color = [200u8, 40, 90, 200];
    let ealpha = 192u8;
    let (vertices, indices) = quad(color, ealpha);
    let add = [0.125f32, 0.25, 0.0, 0.0];
    let mul = [0.5f32, 1.0, 0.75, 1.0];
    let replay = Replay {
        vertices,
        indices,
        rows: rows(&[add, mul, [1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]]),
        prior: [20, 60, 100, 255],
    };
    const W: u32 = 16;
    let pixels = draw_batch(&ready, 106, 127, &replay, W, W)?;
    let c = color.map(|v| f32::from(v) / 255.0);
    let mut src = [0f32; 4];
    for i in 0..4 {
        src[i] = c[i] * mul[i] + add[i];
    }
    src[3] *= f32::from(ealpha) / 255.0;
    let worst = compare(&pixels, W, blend(src, replay.prior), replay.prior)?;
    eprintln!("sf-hal fixture VS 0-106/PS 1-127: {} pixels within {worst} of the reference", W * W);
    Ok(())
}

/// r99: technique 32 (VS 0-106 / PS 1-127, selector 0x100E) as the complex
/// meshes of kinds 4 and 9 draw it: one large stride-16 UINT16 batch through the
/// owner, same cxform rows and fixed state as the stock menu draw.
#[test]
fn complex_mesh_shaped_cxform_batch_draws_through_the_owner() -> Result<()> {
    let Some(path) = sv_core::dump::ui_fixture_fxdb_for_test() else {
        eprintln!("sf-hal complex-mesh fixture skipped: no mounted FXDB");
        return Ok(());
    };
    let ready = readiness(&path)?;
    let color = [32u8, 32, 44, 255];
    let ealpha = 255u8;
    let (vertices, indices) = grid(color, ealpha, 37, 20);
    ensure!(indices.len() == 4440 && vertices.len() / 16 == 38 * 21, "grid shape");
    let add = [0.0f32, 0.0, 0.0, 0.0];
    let mul = [1.0f32, 1.0, 1.0, 1.0];
    let replay = Replay {
        vertices,
        indices,
        rows: rows(&[add, mul, [1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]]),
        prior: [0, 0, 0, 0],
    };
    const W: u32 = 64;
    let pixels = draw_batch(&ready, 106, 127, &replay, W, W)?;
    let c = color.map(|v| f32::from(v) / 255.0);
    let worst = compare(&pixels, W, blend(c, replay.prior), replay.prior)?;
    eprintln!("sf-hal complex-mesh fixture VS 0-106/PS 1-127: 4440 indices, {} pixels within {worst} of the reference", W * W);
    Ok(())
}

/// Minimal field reader for one svtrace JSONL record (flat `"key": value` pairs).
fn json_field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let at = line.find(&format!("\"{key}\":"))? + key.len() + 3;
    let rest = line[at..].trim_start();
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    Some(rest[..end].trim().trim_matches('"'))
}

fn png_rgba(path: &std::path::Path) -> Result<(u32, u32, Vec<[u8; 4]>)> {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path)?));
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size().context("png size")?];
    let info = reader.next_frame(&mut buf)?;
    ensure!(info.color_type == png::ColorType::Rgba && info.bit_depth == png::BitDepth::Eight, "{path:?} is not RGBA8");
    let px = buf[..info.buffer_size()].chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
    Ok((info.width, info.height, px))
}

/// Replays the first menu batch of the stock r5 capture (`svtrace-sf5-hex.probes`,
/// probe `sf_batch_dump` at 01A21269: scalars + `idx` / `vtx0..6` / `cst` hex dumps)
/// through `native_draw` over the stock image before that draw, and compares the
/// whole 3840x2160 target with the stock image after it.
/// The 60-index menu batch of a `sf_batch_dump*` probe record (svtrace-sf5-hex /
/// probes-r93 field set): indices, stride-16 vertices and the VS F rows.
fn replay_from_dump(dump: &str) -> Result<(usize, usize, Replay)> {
    let value = |k: &str| -> Result<u64> {
        let v = json_field(dump, k).with_context(|| format!("dump has no {k}"))?;
        ensure!(v != "null", "dump value {k} unreadable");
        Ok(v.parse()?)
    };
    let hex = |k: &str| -> Result<Vec<u8>> {
        let v = json_field(dump, k).with_context(|| format!("dump has no {k}"))?;
        ensure!(v.len() % 2 == 0, "odd hex field {k}");
        (0..v.len()).step_by(2).map(|i| Ok(u8::from_str_radix(&v[i..i + 2], 16)?)).collect()
    };
    let count = value("count")? as usize;
    let vlen = value("vlen")? as usize;
    ensure!(value("stride")? == 16 && value("btype")? != 2 && value("ilen")? as usize == 2 * count, "not the stride-16 indexed batch");
    let words: Vec<u32> = (0..3).map(|k| value(&format!("dw{k}")).map(|v| v as u32)).collect::<Result<_>>()?;
    ensure!(words == STOCK_DECL_WORDS && value("dflags")? == 1 && value("dcount")? == 3, "declaration {words:08x?} changed");
    let index_bytes = hex("idx")?;
    ensure!(index_bytes.len() == 2 * count, "idx holds {} bytes for {count} indices", index_bytes.len());
    let indices: Vec<u16> = index_bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let mut vertices = Vec::new();
    for k in 0..7 {
        vertices.extend(hex(&format!("vtx{k}"))?);
    }
    ensure!(vertices.len() >= vlen && vlen % 16 == 0, "vertex dump {} < vlen {vlen}", vertices.len());
    vertices.truncate(vlen);
    ensure!(indices.iter().all(|&i| (i as usize) < vlen / 16), "index beyond the batch's vertices");
    let rows = hex("cst")?;
    ensure!(rows.len() == 32, "cst is {} bytes", rows.len());
    Ok((count, vlen, Replay { vertices, indices, rows, prior: [0, 0, 0, 0] }))
}

#[test]
fn stock_menu_batch_replays_through_the_owner() -> Result<()> {
    let Some(capture) = std::env::var_os("SKYLINEVICE_SF_BATCH_DUMP").map(std::path::PathBuf::from) else {
        eprintln!("sf-hal stock replay skipped: SKYLINEVICE_SF_BATCH_DUMP (stock r5 capture dir) not set");
        return Ok(());
    };
    let Some(path) = sv_core::dump::ui_fixture_fxdb_for_test() else { anyhow::bail!("stock replay needs the mounted FXDB") };
    let ready = readiness(&path)?;
    let events = std::fs::read_to_string(capture.join("events.jsonl"))?;
    let dump = events
        .lines()
        .find(|l| json_field(l, "name") == Some("sf_batch_dump") && l.contains("\"vals\""))
        .context("no sf_batch_dump probe record")?;
    let (count, vlen, replay) = replay_from_dump(dump)?;
    // The matching stock draw (VS 0-102, same count) and its before/after images.
    let draws: Vec<&str> = events.lines().filter(|l| json_field(l, "k") == Some("gpu.draw")).collect();
    let at = draws
        .iter()
        .position(|l| json_field(l, "count") == Some(&count.to_string()) && l.contains("f2f6af20bb917844"))
        .context("no stock VS 0-102 draw with the dumped count")?;
    let seq = |l: &str| json_field(l, "seq").unwrap_or("0").to_owned();
    ensure!(at > 0, "the dumped draw has no previous draw image");
    let (w, h, before) = png_rgba(&capture.join(format!("images/{}.png", seq(draws[at - 1]))))?;
    let (w2, h2, after) = png_rgba(&capture.join(format!("images/{}.png", seq(draws[at]))))?;
    ensure!((w, h) == (w2, h2), "image sizes differ");
    // The previous draw left the target transparent black (stock image), the
    // replay starts from the same content.
    ensure!(before.iter().all(|p| *p == [0, 0, 0, 0]), "stock prior content is not cleared; replay needs a seeded target");
    let drawn = draw_batch(&ready, 102, 119, &replay, w, h)?;
    let mut worst = 0u8;
    let mut differing = 0usize;
    for i in 0..(w * h) as usize {
        let d = (0..4).map(|c| drawn[i][c].abs_diff(after[i][c])).max().unwrap();
        worst = worst.max(d);
        if d > 1 {
            differing += 1;
        }
    }
    ensure!(worst <= 2, "native replay differs from the stock image: worst {worst}, {differing} pixels > 1");
    eprintln!("sf-hal stock replay: draw {} ({count} indices, {} vertices), {} pixels within {worst} of the stock image", seq(draws[at]), vlen / 16, w * h);
    Ok(())
}


// ------------------------------------------------------------------ r89
// The engine's material chain, replayed offline from the retail ELF bytes and
// the mounted FXDB, for every selector the menu batches use. A missing table
// entry, a wrong technique or an incomplete binder plan fails here, not in a boot.

const ELF: &str = "D:/SkylineVice/_decomp/ps5-retail/eboot.elf";
/// `01A23904`: jpt_1A2390B, selectors 0x1001..=0x10D8 (`lea eax,[rsi-1001h]`).
const SELECTOR_JUMPS: u64 = 0x09D5_EE00;
/// `01A239B0`: u32 effect row per key - 0x64 (span 0x349).
const EFFECT_ROWS: u64 = 0x09EB_BF90;
/// `01A24287`: u32 technique name hash per key (bound 0x3AD), looked up by
/// `0299AFC1..E3` in the effect's `+C80` hash array; the index is `entry.b8`.
const TECHNIQUE_KEYS: u64 = 0x09EB_9368;

struct Elf(Vec<u8>, Vec<(u64, u64, u64)>);
impl Elf {
    fn open() -> Option<Self> {
        let raw = std::fs::read(ELF).ok()?;
        let phoff = u64::from_le_bytes(raw[0x20..0x28].try_into().ok()?) as usize;
        let count = u16::from_le_bytes(raw[0x38..0x3a].try_into().ok()?) as usize;
        let loads = (0..count)
            .map(|i| &raw[phoff + 56 * i..phoff + 56 * (i + 1)])
            .filter(|h| u32::from_le_bytes(h[0..4].try_into().unwrap()) == 1)
            .map(|h| {
                let q = |o: usize| u64::from_le_bytes(h[o..o + 8].try_into().unwrap());
                (q(16), q(8), q(32)) // vaddr, offset, filesz
            })
            .collect();
        Some(Self(raw, loads))
    }
    fn bytes(&self, va: u64, n: usize) -> &[u8] {
        let (v, o, _) = self.1.iter().find(|(v, _, f)| (*v..v + f).contains(&va)).expect("file-backed VA");
        let at = (o + va - v) as usize;
        &self.0[at..at + n]
    }
    fn u32(&self, va: u64) -> u32 {
        u32::from_le_bytes(self.bytes(va, 4).try_into().unwrap())
    }
    /// `01A2390B`: the jump target must be `mov r12d, imm32` (41 BC imm32).
    fn key(&self, selector: u32) -> u32 {
        let index = u64::from(selector - 0x1001);
        let rel = self.u32(SELECTOR_JUMPS + 4 * index) as i32;
        let target = SELECTOR_JUMPS.wrapping_add_signed(i64::from(rel));
        let code = self.bytes(target, 6);
        assert_eq!(&code[..2], &[0x41, 0xbc], "selector {selector:#x}: jump target {target:#x} is not mov r12d");
        u32::from_le_bytes(code[2..6].try_into().unwrap())
    }
    fn row(&self, key: u32) -> u32 {
        key.checked_sub(0x64).filter(|i| *i <= 0x349).map_or(0, |i| self.u32(EFFECT_ROWS + 4 * u64::from(i)))
    }
}

/// The runtime readiness: the whole init FXDB, every effect (what
/// `startup_full_effect_mount::effect_readiness` hands the draw owner).
fn full_readiness(path: &std::path::Path) -> Result<EffectReadiness> {
    let bytes = std::fs::read(path)?;
    let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
    let catalog = decode_mode_zero(
        MountedMember { expected_path: name, opened_path: name, logical_len: bytes.len(), extended_stages: false },
        bytes.into(),
    )?;
    Ok(EffectReadiness::build(Arc::new(catalog), false)?)
}

/// Menu selectors at this screen (stock r14 material probe 0x1005/0x100D; capture
/// flip 3000: 1x VS 0-102/PS 1-119, 12x VS 0-106/PS 1-127), with the effect of
/// their HAL row (row 0 = scaleform_shaders_base, row 2 = scaleform_shaders_base2:
/// census r24-g10 join, r89a 'served scaleform_shaders_base2' from 01A23F66).
const MENU_SELECTORS: [(u32, u32, u32, &str, &str, u32, u32); 3] = [
    (0x1005, 0x20, 0, "scaleform_shaders_base", "SF_VertexEAlpha", 54, 119),
    (0x100d, 0xe0, 2, "scaleform_shaders_base2", "SF_BatchVertexEAlpha", 102, 119),
    (0x100e, 0xe8, 2, "scaleform_shaders_base2", "SF_BatchVertexCxformEAlpha", 106, 127),
];

#[test]
fn every_menu_selector_resolves_and_plans_from_the_engine_chain() -> Result<()> {
    let (Some(path), Some(elf)) = (sv_core::dump::ui_fixture_fxdb_for_test(), Elf::open()) else { return Ok(()) };
    let ready = full_readiness(&path)?;
    let bytes = ready.catalog().bytes();
    for (selector, key, row, effect, technique_name, vs, ps) in MENU_SELECTORS {
        assert_eq!(elf.key(selector), key, "selector {selector:#x}");
        assert_eq!(elf.row(key), row, "key {key:#x}");
        let hash = elf.u32(TECHNIQUE_KEYS + 4 * u64::from(key));
        let entry = ready.effect(effect).with_context(|| format!("{effect} not in the init FXDB"))?;
        // 0299AFCA: first technique whose name hash equals the key's.
        let technique = entry
            .techniques
            .iter()
            .find(|t| sv_effects::startup_effect_db::name_hash(&bytes[t.name.clone()]) == hash)
            .with_context(|| format!("{effect}: no technique hashes to {hash:08x} (key {key:#x})"))?;
        assert_eq!(&bytes[technique.name.clone()], technique_name.as_bytes());
        let first = technique.passes.start;
        // The draw owner's identity: the pass registry names (effect, pass ordinal).
        let (t, variation) = resolve_pass(&ready, effect, entry.ordinal, first, technique.ordinal, first)?;
        assert_eq!((t, variation), (technique.ordinal, 0));
        let pass = entry.pass(t, variation).context("pass")?;
        assert_eq!(program_ids(&pass.stages), format!("VS 0-{vs} / PS 1-{ps}"), "{effect} {technique_name}");
        // Linker output + lowered programs -> complete binder plan.
        let mut ids = HashMap::new();
        let link = crate::startup_native_pass_slots::link_graphics_pass(&ready, entry, effect, pass.ordinal, &mut |class, hash| {
            let next = ids.len() as u16 + 1;
            *ids.entry((class, hash)).or_insert(next)
        })?;
        let user = binder::PassUserData::from_link_bytes(link.user)?;
        let slots = link.keys();
        let route: SvRoute<DrawKey> = SvRoute::from_pass(&ready, effect, t, variation, &pass.stages, Default::default())?;
        let programs: Vec<_> = route.stages.iter().map(binder::LoweredStage::program).collect();
        let plan = binder::plan(&user, &slots, &programs).with_context(|| format!("{effect} {technique_name}"))?;
        plan.require_complete().with_context(|| format!("{effect} {technique_name}"))?;
        eprintln!(
            "r89 selector {selector:#x} key {key:#x} row {row} -> {effect} t{t}.{variation} {technique_name} {}: {} bindings, slots {slots:?}",
            program_ids(&pass.stages),
            plan.bindings.len()
        );
        // The stock menu draws bind no image or sampler (capture: tex [], samplers []).
        assert!(
            slots.iter().all(|k| k.table == Table::F),
            "{effect} {technique_name}: non-constant slot {slots:?}"
        );
    }
    Ok(())
}

/// r89a: the bound pass was base2 t24 (PS 1-119); an ordinal search over the
/// scaleform effects found base t24 (PS 1-111, a textured TexTG pass) first.
/// The registry identity must select base2, and a pass outside the material's
/// technique range must be refused.
#[test]
fn bound_pass_identity_is_not_a_technique_ordinal_search() -> Result<()> {
    let Some(path) = sv_core::dump::ui_fixture_fxdb_for_test() else { return Ok(()) };
    let ready = full_readiness(&path)?;
    let base = ready.effect("scaleform_shaders_base").context("base")?;
    let base2 = ready.effect("scaleform_shaders_base2").context("base2")?;
    let first_scaleform = ready
        .effects()
        .iter()
        .find(|e| ready.catalog().bytes()[e.name.clone()].starts_with(b"scaleform"))
        .context("no scaleform effect")?;
    assert_eq!(first_scaleform.ordinal, base.ordinal, "the old search's first candidate");
    let ordinal_hit = base.pass(24, 0).context("base t24")?;
    assert_eq!(program_ids(&ordinal_hit.stages), "VS 0-50 / PS 1-111");
    let t24 = base2.techniques.iter().find(|t| t.ordinal == 24).context("base2 t24")?;
    let (t, v) = resolve_pass(&ready, "scaleform_shaders_base2", base2.ordinal, t24.passes.start, 24, t24.passes.start)?;
    assert_eq!(program_ids(&base2.pass(t, v).context("pass")?.stages), "VS 0-102 / PS 1-119");
    assert!(resolve_pass(&ready, "scaleform_shaders_base", base2.ordinal, t24.passes.start, 24, t24.passes.start).is_err());
    assert!(resolve_pass(&ready, "scaleform_shaders_base2", base2.ordinal, t24.passes.start + 999, 24, t24.passes.start).is_err());
    assert!(resolve_pass(&ready, "scaleform_shaders_base2", base2.ordinal, t24.passes.start, 23, t24.passes.start).is_err());
    Ok(())
}

/// r93: replay the live 60-index menu batch dumped by `sf_batch_dump_r93`
/// (probes-r93.txt, site 01A21251, unpatched in both builds) through the owner
/// and compare it with the stock backdrop image (svtrace-stock2 flip 3000: draw
/// 112020 paints the cleared target 0x20202C opaque). Set
/// SKYLINEVICE_SF_BATCH_STOCK to that capture dir and SKYLINEVICE_SF_BATCH_DUMP_STOCK /
/// SKYLINEVICE_SF_BATCH_DUMP_OURS to the probes.jsonl files of each run.
#[test]
fn r93_dumped_menu_batch_replays_to_the_stock_backdrop() -> Result<()> {
    let Some(capture) = std::env::var_os("SKYLINEVICE_SF_BATCH_STOCK").map(std::path::PathBuf::from) else {
        eprintln!("r93 replay skipped: SKYLINEVICE_SF_BATCH_STOCK (svtrace-stock2/cap-001-flip3000) not set");
        return Ok(());
    };
    let Some(path) = sv_core::dump::ui_fixture_fxdb_for_test() else { anyhow::bail!("r93 replay needs the mounted FXDB") };
    let ready = readiness(&path)?;
    let (w, h, before) = png_rgba(&capture.join("images/112008.png"))?;
    let (_, _, after) = png_rgba(&capture.join("images/112020.png"))?;
    ensure!(before.iter().all(|p| *p == [0, 0, 0, 0]), "stock target before the backdrop is not cleared");
    let mut verdicts = Vec::new();
    for (label, var) in [("stock", "SKYLINEVICE_SF_BATCH_DUMP_STOCK"), ("ours", "SKYLINEVICE_SF_BATCH_DUMP_OURS")] {
        let Some(file) = std::env::var_os(var) else { continue };
        let probes = std::fs::read_to_string(&file)?;
        let dump = probes
            .lines()
            .find(|l| json_field(l, "name") == Some("sf_batch_dump_r93") && l.contains("\"vals\""))
            .with_context(|| format!("{label}: no sf_batch_dump_r93 record in {}", std::path::Path::new(&file).display()))?;
        let (count, vlen, replay) = replay_from_dump(dump)?;
        let drawn = draw_batch(&ready, 102, 119, &replay, w, h)?;
        // r94: Scaleform places its edge-AA fringe vertices in pixels of the
        // target the batch was tessellated for (stock 3840x2160, ours the
        // 1920x1080 regular target), so the outermost pixels of a full-screen
        // batch legitimately differ when ours is drawn at stock size. Split the
        // comparison into that fringe and the interior; the interior must match.
        const FRINGE: u32 = 4;
        let (mut worst, mut differing, mut fringe_worst, mut fringe_differing) = (0u8, 0usize, 0u8, 0usize);
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let d = (0..4).map(|c| drawn[i][c].abs_diff(after[i][c])).max().unwrap();
                if x < FRINGE || y < FRINGE || x >= w - FRINGE || y >= h - FRINGE {
                    fringe_worst = fringe_worst.max(d);
                    fringe_differing += usize::from(d > 1);
                } else {
                    worst = worst.max(d);
                    differing += usize::from(d > 1);
                }
            }
        }
        let centre = drawn[(h / 2 * w + w / 2) as usize];
        eprintln!(
            "r93 {label}: {count} indices, {} vertices, centre {centre:02x?} (stock {:02x?}), interior worst {worst} ({differing} pixels > 1), \
             {FRINGE}-pixel edge fringe worst {fringe_worst} ({fringe_differing} pixels > 1), rows {:02x?}",
            vlen / 16,
            after[(h / 2 * w + w / 2) as usize],
            &replay.rows
        );
        verdicts.push((label, worst));
    }
    ensure!(!verdicts.is_empty(), "set SKYLINEVICE_SF_BATCH_DUMP_STOCK and/or SKYLINEVICE_SF_BATCH_DUMP_OURS");
    for (label, worst) in verdicts {
        ensure!(worst <= 2, "{label}: the replayed live batch does not produce the stock backdrop inside the edge fringe (worst {worst})");
    }
    Ok(())
}

fn fake_binding(binding: u32, ty: vk::DescriptorType, source: binder::Source) -> binder::PlannedBinding {
    binder::PlannedBinding {
        binding,
        ty,
        stages: vk::ShaderStageFlags::FRAGMENT,
        slot: None,
        immutable: None,
        source,
        detail: sv_shader::BindingDetail::Single,
        kind: sv_shader::DescKind::StorageBuffer,
    }
}

fn fake_plan(bindings: Vec<binder::PlannedBinding>, values: Vec<(vk::ShaderStageFlags, u16)>) -> binder::BindPlan {
    binder::BindPlan::fixture(bindings, vec![], vec![], vec![], values)
}

fn images() -> Vec<binder::PlannedBinding> {
    let block = |field| binder::Source::Block { dword: 2, field, class: binder::Class::Image32 };
    vec![
        fake_binding(0, vk::DescriptorType::SAMPLED_IMAGE, block(6)),
        fake_binding(1, vk::DescriptorType::SAMPLED_IMAGE, block(2)),
    ]
}

fn bank_bindings() -> Vec<binder::PlannedBinding> {
    vec![
        fake_binding(2, vk::DescriptorType::SAMPLER, binder::Source::GlobalSamplers),
        fake_binding(3, vk::DescriptorType::STORAGE_BUFFER, binder::Source::GlobalSamplerCount),
    ]
}

/// A pass whose scalar user dwords start at `base` (`pass+0x56`) with `count` dwords.
fn value_user(base: u8, count: u8) -> binder::PassUserData {
    binder::PassUserData { value_range: Some((base, count)), ..Default::default() }
}

const BANK: crate::startup_sf_publish::null_texture::SamplerBank =
    crate::startup_sf_publish::null_texture::SamplerBank { manager: 0x5000, ids: [7, 8, 9, 10, 11, 12] };

/// r302 / r321: the plan kinds, read from the plan itself.
#[test]
fn textured_plan_kinds_are_read_from_the_plan() {
    const F: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
    const V: vk::ShaderStageFlags = vk::ShaderStageFlags::VERTEX;
    // the bank with any number of value dwords, in any stage, indexes it.
    for values in [vec![(F, 4)], vec![(F, 4), (F, 5)], vec![(V, 4)], vec![(F, 4), (V, 0)]] {
        assert_eq!(textured_kind(&fake_plan([images(), bank_bindings()].concat(), values)).unwrap(), TexturedKind::Sampler);
    }
    // no sampler binding: sampler-less, with or without scalar dwords (plain values).
    assert_eq!(textured_kind(&fake_plan(images(), vec![])).unwrap(), TexturedKind::SamplerLess);
    assert_eq!(textured_kind(&fake_plan(images(), vec![(F, 4)])).unwrap(), TexturedKind::SamplerLess);
    // set_ui_vertex_rows requires a fragment-only plan: one FRAGMENT stage, push_offset 0.
    let fragment_stage = binder::StagePlan {
        flags: F, remap: vec![], push_offset: 0, push_dwords: 0, user: vec![], user_at: 0, strides: vec![], meshlet_base: None,
    };
    let mut b = binder::BindPlan::fixture(images(), vec![], vec![fragment_stage], vec![], vec![(F, 4)]);
    b.set_sampler_less_textured().expect("scalar dwords are plain values of a sampler-less plan");
    assert!(b.set_sampler_less_textured().is_err(), "marked twice");
    b.set_ui_vertex_rows([0; 64]).expect("a sampler-less textured plan is a textured UI plan");
    assert!(fake_plan(images(), vec![]).set_ui_vertex_rows([0; 64]).is_err());
    let mut with_sampler = fake_plan([images(), vec![fake_binding(2, vk::DescriptorType::COMBINED_IMAGE_SAMPLER, binder::Source::Owner("x".into()))]].concat(), vec![(F, 4)]);
    assert!(with_sampler.set_sampler_less_textured().is_err());
    // (c) a sampler binding with no dword to index it is the one remaining refusal.
    for plan in [
        fake_plan([images(), bank_bindings()].concat(), vec![]),
        fake_plan([images(), vec![fake_binding(2, vk::DescriptorType::COMBINED_IMAGE_SAMPLER, binder::Source::Owner("x".into()))]].concat(), vec![]),
    ] {
        let e = textured_kind(&plan).unwrap_err().to_string();
        assert!(e.contains("no user value dword to index it") && e.contains("bindings (0 SAMPLED_IMAGE"), "{e}");
    }
    // a static (immutable) sampler needs no index.
    let fixed = fake_plan([images(), vec![fake_binding(2, vk::DescriptorType::SAMPLER, binder::Source::StaticSampler([0; 4]))]].concat(), vec![]);
    assert_eq!(textured_kind(&fixed).unwrap(), TexturedKind::SamplerLess);
}

/// r321 (G3): a multi-dword plan gets consecutive HAL words from the pass value base
/// (01A1FFA0.c:1562-1637); dwords outside the published words push 0 and are named.
#[test]
fn multi_dword_plan_takes_consecutive_hal_words() {
    const F: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
    const V: vk::ShaderStageFlags = vk::ShaderStageFlags::VERTEX;
    let plan = fake_plan(images(), vec![(F, 4), (F, 5), (V, 4), (F, 7), (F, 2)]);
    let words = [0x11, 0x22, 0x33];
    let mut calls = 0;
    let mut bank = || { calls += 1; Ok(BANK) };
    let out = user_values(&plan, &value_user(4, 4), &words, &TexturedKind::SamplerLess, &mut bank).unwrap();
    assert_eq!(calls, 0);
    assert_eq!(out.values.get(&(F, 4)), Some(&0x11));
    assert_eq!(out.values.get(&(F, 5)), Some(&0x22));
    assert_eq!(out.values.get(&(V, 4)), Some(&0x11), "stock publishes the same words to VS and PS");
    // dword 7 is word 3, past [HAL+9B60] = 3; dword 2 is below the base.
    assert_eq!((out.values.get(&(F, 7)), out.values.get(&(F, 2))), (Some(&0), Some(&0)));
    assert_eq!(out.unpublished, vec![(F, 7), (F, 2)]);
    assert!(out.samplers.is_empty() && out.bank.is_none());
    // a pass without a value range publishes nothing.
    let none = user_values(&plan, &binder::PassUserData::default(), &words, &TexturedKind::SamplerLess, &mut || Ok(BANK)).unwrap();
    assert_eq!(none.unpublished.len(), 5);
}

/// r321 (G3): in a bank plan every published word the bank holds is a sampler index
/// (kinds 9/10 store a second id, 08CF5660.c:28); other words stay plain values.
#[test]
fn bank_plan_samplers_are_the_words_the_bank_holds() {
    const F: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
    let mut plan = fake_plan([images(), bank_bindings()].concat(), vec![(F, 4), (F, 5), (F, 6)]);
    let words = [9, 12, 0xdead];
    let out = user_values(&plan, &value_user(4, 3), &words, &TexturedKind::Sampler, &mut || Ok(BANK)).unwrap();
    assert_eq!(out.samplers.iter().map(|(s, d, id, _)| (*s, *d, *id)).collect::<Vec<_>>(), vec![(F, 4, 9), (F, 5, 12)]);
    assert_eq!(out.values.get(&(F, 6)), Some(&0xdead));
    plan.set_bank_samplers(out.samplers.clone()).unwrap();
    // no published word is a bank id: named refusal.
    let plan = fake_plan([images(), bank_bindings()].concat(), vec![(F, 4)]);
    let e = format!("{:#}", user_values(&plan, &value_user(4, 2), &[0xdead, 0], &TexturedKind::Sampler, &mut || Ok(BANK)).unwrap_err());
    assert!(e.contains("carries a bank sampler id"), "{e}");
    // a missing bank owner is named only for a plan that indexes the bank.
    let e = format!("{:#}", user_values(&plan, &value_user(4, 2), &[9], &TexturedKind::Sampler, &mut || anyhow::bail!("no six-entry sampler-bank owner")).unwrap_err());
    assert!(e.contains("indexes the global sampler bank") && e.contains("no six-entry"), "{e}");
}

/// r321 (G4): a sampler-less plan never touches the sampler manager, with or without values.
#[test]
fn sampler_less_plan_never_touches_the_manager() {
    const F: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
    for values in [vec![], vec![(F, 4)]] {
        let plan = fake_plan(images(), values);
        let kind = textured_kind(&plan).unwrap();
        assert_eq!(kind, TexturedKind::SamplerLess);
        let mut bank = || -> Result<crate::startup_sf_publish::null_texture::SamplerBank> {
            panic!("a sampler-less plan resolved the sampler manager")
        };
        let out = user_values(&plan, &value_user(4, 2), &[9, 1], &kind, &mut bank).unwrap();
        assert!(out.bank.is_none() && out.samplers.is_empty());
    }
}
