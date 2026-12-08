//! Tests of the UI video frame-texture quad owner.

use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use ash::vk;

use super::*;
use crate::startup_effect_db::{MountedMember, decode_mode_zero};
use crate::startup_effect_readiness::EffectReadiness;
use crate::startup_output::startup_bink_script_effect::{BINK_SCRIPT_VERTEX_WORDS, BinkScriptOutputFormats, recipe_order};

fn fixture_fxdb() -> Option<std::path::PathBuf> {
    std::env::var_os("SKYLINEVICE_UI_FIXTURE_FXDB").map(Into::into).or_else(|| {
        let default = std::path::PathBuf::from("D:/SkylineVice/target/ps5-fxdb-mounted-input.bin");
        default.exists().then_some(default)
    })
}

fn readiness(path: &std::path::Path) -> Result<EffectReadiness> {
    let bytes = std::fs::read(path)?;
    let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
    let catalog = decode_mode_zero(
        MountedMember { expected_path: name, opened_path: name, logical_len: bytes.len(), extended_stages: false },
        bytes.into(),
    )?;
    Ok(EffectReadiness::build_for_effect(Arc::new(catalog), false, EFFECT)?)
}

#[test]
fn hdr_bump_applies_only_to_low_selectors() {
    // 081A8B6F: cmp r14b,3 / ja; then HDR == 1 and secondary != 0.
    assert_eq!(effective_recipe(1, true, true), 5);
    assert_eq!(effective_recipe(3, true, true), 7);
    assert_eq!(effective_recipe(1, true, false), 1);
    assert_eq!(effective_recipe(1, false, true), 1);
    // 051D993F passes 9 + 4*selector; neither is bumped.
    assert_eq!(effective_recipe(9, true, true), 9);
    assert_eq!(effective_recipe(13, true, true), 13);
}

#[test]
fn recipe_slots_follow_the_table_gap() {
    assert_eq!(recipe_index(9).unwrap(), 9);
    assert_eq!(recipe_index(13).unwrap(), 12);
    assert!(recipe_index(12).unwrap_err().to_string().contains("0CD4CF60"));
    assert!(recipe_index(14).is_err());
    // The native bank keeps the stock pass of every slot: v & 3.
    let recipes = recipe_order(BinkScriptOutputFormats { policy_format: 0x1c, final_format: 0x1c });
    for slot in (0u8..=11).chain([13]) {
        let index = recipe_index(slot).unwrap();
        assert_eq!(recipes[index].pass_variation, slot & 3, "slot {slot}");
        // Byte +31 of the key: 0x14 (D32S8) except recipes 8..11.
        assert_eq!(recipe_depth_format(index).is_some(), recipes[index].option_bits == 0x14, "slot {slot}");
    }
    assert_eq!(recipe_depth_format(recipe_index(9).unwrap()), None);
    assert_eq!(recipe_depth_format(recipe_index(13).unwrap()), Some(0x14));
}

#[test]
fn declaration_words_decode_to_the_rectangle_layout() {
    let elements = decode_declaration(&BINK_SCRIPT_VERTEX_WORDS).unwrap();
    assert_eq!(
        elements,
        [
            DeclElement { semantic: 0, engine_format: 0x06, offset: 0 },
            DeclElement { semantic: 24, engine_format: 0x1c, offset: 12 },
            DeclElement { semantic: 28, engine_format: 0x10, offset: 16 },
        ]
    );
    assert!(decode_declaration(&[0x6001_8e07]).is_err(), "usage/index must name the semantic");
}

#[test]
fn quad_vertices_match_the_stock_writer() {
    let corners = [[1.0, 2.0], [1.0, 8.0], [5.0, 2.0], [5.0, 8.0]];
    let bytes = quad_vertices(corners, 0x80ff_ffff);
    let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let u = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let uv = [[0.0, 1.0], [0.0, 0.0], [1.0, 1.0], [1.0, 0.0]];
    for i in 0..4 {
        let r = i * VERTEX_STRIDE;
        assert_eq!([f(r), f(r + 4)], corners[i]);
        assert_eq!(u(r + 8), 0, "z");
        assert_eq!(u(r + 12), 0x80ff_ffff, "colour");
        assert_eq!([f(r + 16), f(r + 20)], uv[i]);
    }
}

#[test]
fn layer_colour_saturates_like_vcvttss2si() {
    assert_eq!(layer_color(1.0), 0xffff_ffff);
    assert_eq!(layer_color(0.5), 0x7fff_ffff); // trunc(127.5)
    assert_eq!(layer_color(2.0), 0xffff_ffff);
    assert_eq!(layer_color(-1.0), 0x00ff_ffff);
    assert_eq!(layer_color(f32::NAN), 0x00ff_ffff);
    assert_eq!(layer_color(1e30), 0x00ff_ffff); // integer indefinite is negative
}

fn entry(hash: u32, flags: u8, texture: usize, fallback: Option<u8>) -> [u8; BANK_STRIDE] {
    let mut bytes = [0u8; BANK_STRIDE];
    bytes[0..4].copy_from_slice(&hash.to_le_bytes());
    bytes[0x48..0x50].copy_from_slice(&texture.to_le_bytes());
    bytes[0x75] = flags;
    if let Some(selector) = fallback {
        bytes[0x77] = 0x80;
        bytes[0x78] = selector;
    }
    bytes
}

#[test]
fn bank_selection_follows_051d9868() {
    let defaults = [0xd0, 0xd8];
    let banks = vec![(0x100, entry(7, 0, 0x5000, None)), (0x200, entry(0x5407_14f3, 0, 0x6000, None))];
    assert_eq!(select_texture(0x5407_14f3, banks.clone(), defaults), Some((0x200, 0x6000)));
    assert_eq!(select_texture(0, banks.clone(), defaults), None, "hash 0 skips the draw");
    assert_eq!(select_texture(9, banks, defaults), None);
    // Flags 0xC hide the texture; the sign of +0x77 then selects a default colour.
    assert_eq!(select_texture(7, [(0x100, entry(7, 4, 0x5000, None))], defaults), None);
    assert_eq!(select_texture(7, [(0x100, entry(7, 8, 0x5000, Some(0)))], defaults), Some((0x100, 0xd0)));
    assert_eq!(select_texture(7, [(0x100, entry(7, 0, 0, Some(1)))], defaults), Some((0x100, 0xd8)));
    assert_eq!(select_texture(7, [(0x100, entry(7, 0, 0, Some(2)))], defaults), None);
    assert_eq!(select_texture(7, [(0x100, entry(7, 0, 0, Some(1)))], [0xd0, 0]), None);
}

#[test]
fn entry_save_areas_decode_the_engine_call() {
    // GPR area as `_SAVE` leaves it; YMM n at 32 * n.
    let image = 0x1_4000_0000usize;
    let mut gprs = [0u64; 0x100 / 8];
    gprs[saved::RDI / 8] = 0xffff_ff0d; // only DIL is the selector
    gprs[saved::RSI / 8] = 0x1234_5678_80ff_ffff;
    gprs[saved::RDX / 8] = 0xdead_0000;
    gprs[saved::RETURN / 8] = (image + SHIFT + 0x051d_9944) as u64;
    let mut vectors = [0u8; 32 * 4];
    for n in 0..4 {
        vectors[32 * n..32 * n + 4].copy_from_slice(&(n as f32).to_le_bytes());
        vectors[32 * n + 4..32 * n + 8].copy_from_slice(&(10.0 + n as f32).to_le_bytes());
        vectors[32 * n + 8..32 * n + 12].copy_from_slice(&f32::NAN.to_le_bytes()); // upper lanes ignored
    }
    let call = unsafe { read_call(image as *const u8, gprs.as_ptr(), vectors.as_ptr()) };
    assert_eq!(call.selector, 0x0d);
    assert_eq!(call.color, 0x80ff_ffff);
    assert_eq!(call.texture, 0xdead_0000);
    assert_eq!(call.corners, [[0.0, 10.0], [1.0, 11.0], [2.0, 12.0], [3.0, 13.0]]);
    assert_eq!(call.return_elf, 0x051d_9944);
}

#[test]
fn callers_are_identified_by_their_return_words() {
    assert_eq!(caller(sv_core::sym!("ReturnRetailUiVideoFrameTextureDraw")).unwrap(), Caller::UiVideoLayer);
    assert_eq!(caller(sv_core::sym!("ReturnRetailScriptDefaultTextureQuad")).unwrap(), Caller::ScriptDefaultTexture);
    assert_eq!(sv_core::sym!("ReturnRetailUiVideoFrameTextureDraw"), 0x051d_9944);
    assert_eq!(sv_core::sym!("ReturnRetailScriptDefaultTextureQuad"), 0x06e3_a5b1);
    assert!(caller(0x051d_9943).is_err());
}

#[test]
fn only_pass_one_is_admitted_and_it_links_the_three_engine_fields() -> Result<()> {
    let Some(path) = fixture_fxdb() else {
        eprintln!("bink_script_im route skipped: no mounted FXDB");
        return Ok(());
    };
    let ready = readiness(&path)?;
    for variation in [0, 2, 3] {
        let error = BinkScriptQuadRoute::prepare(&ready, variation, &BINK_SCRIPT_VERTEX_WORDS).err().context("unadmitted pass")?;
        assert!(error.to_string().contains("no admitted caller"), "{error:#}");
    }
    let route = BinkScriptQuadRoute::prepare(&ready, 1, &BINK_SCRIPT_VERTEX_WORDS)?;
    let mut kinds: Vec<_> = route.plan.bindings.iter().map(|b| (b.ty, b.slot.map(|s| (s.table, s.slot)), b.immutable.is_some())).collect();
    kinds.sort_by_key(|k| format!("{k:?}"));
    eprintln!("bink_script_im pass 1 bindings: {kinds:?}");
    assert!(kinds.contains(&(vk::DescriptorType::SAMPLED_IMAGE, Some((Table::B, SOURCE)), false)));
    assert!(kinds.contains(&(vk::DescriptorType::STORAGE_BUFFER, Some((Table::A, TRANSFORM)), false)));
    assert!(kinds.contains(&(vk::DescriptorType::STORAGE_BUFFER, Some((Table::F, PROJECTION)), false)));
    assert!(kinds.iter().any(|k| k.2), "PS 1-84 static sampler");
    assert_eq!(route.attrs.len(), 3);
    Ok(())
}

// ------------------------------------------------------------ Vulkan fixture

fn srgb_decode(byte: u8) -> f32 {
    let c = f32::from(byte) / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// PS 1-84 `00098..00130`: 12.92*c, or 1.055*c^(1/2.4) - 0.055 above 0x3B4D2E1C.
fn ps84_encode(c: f32) -> f32 {
    if c > f32::from_bits(0x3b4d_2e1c) { 1.055 * c.powf(1.0 / 2.4) - 0.055 } else { 12.92 * c }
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

/// Draws a known 4x4 sRGB texture through the lowered `bink_script_im` pass 1
/// (VS 0-3 / PS 1-84, the binder plan and the owner's recording path) onto an
/// 8x8 RGBA8 target and compares every pixel with a CPU reference of the
/// stock program: sRGB view decode, vertex colour multiply, PS sRGB encode,
/// SRC_ALPHA/ONE_MINUS_SRC_ALPHA blend over the prior target content.
/// r105: the recipe's keyed depth must equal the bound pass's depth (GPU-free).
#[test]
fn recipe_depth_follows_the_bound_pass() {
    let d32s8 = Some(vk::Format::D32_SFLOAT_S8_UINT);
    // Recipe slot 13 (index 12, the title's selector 13 from 051D9200) keys 0x14.
    let index = recipe_index(13).unwrap();
    assert_eq!(recipe_depth_agreement(13, index, d32s8).unwrap(), vk::Format::D32_SFLOAT_S8_UINT);
    let err = recipe_depth_agreement(13, index, None).unwrap_err().to_string();
    assert!(err.contains("recipe 13") && err.contains("D32_SFLOAT_S8_UINT") && err.contains("depth None"), "{err}");
    for recipe in 8u8..=11 {
        let index = recipe_index(recipe).unwrap();
        assert_eq!(recipe_depth_agreement(recipe, index, None).unwrap(), vk::Format::UNDEFINED);
        let err = recipe_depth_agreement(recipe, index, d32s8).unwrap_err().to_string();
        assert!(err.contains(&format!("recipe {recipe}")) && err.contains("None") && err.contains("D32_SFLOAT_S8_UINT"), "{err}");
    }
    // Recipes 0..=7 key 0x14 too.
    assert!(recipe_depth_agreement(0, 0, d32s8).is_ok());
}

/// r106: the regular selection is admitted; an explicit rebind to another
/// target is refused naming "explicit".
#[test]
fn quad_target_names_the_binding_source() {
    use super::super::composite::BoundSource;
    let (c, d) = (0x10_0480_2ee0usize, 0x10_0427_d360usize);
    check_quad_target((c, d), BoundSource::RegularSelection, c, d).unwrap();
    check_quad_target((c, d), BoundSource::Explicit, c, d).unwrap();
    let err = check_quad_target((0x99, 0), BoundSource::Explicit, c, d).unwrap_err().to_string();
    assert!(err.contains("explicit rebind") && err.contains("0x99/0x0") && err.contains("0x100427d360"), "{err}");
    let err = check_quad_target((c, 0), BoundSource::RegularSelection, c, d).unwrap_err().to_string();
    assert!(err.contains("regular selection"), "{err}");
}

#[test]
fn lowered_pass_draws_the_source_texture_on_the_real_device() -> Result<()> {
    draw_fixture(false)
}

/// r105: the same quad recorded with a D32_SFLOAT_S8_UINT attachment bound (the
/// recipe-13 pass shape) and the pipeline naming it; the depth key is the
/// all-zero (no test, no write) state and the stencil reference 0xff (r105a log).
#[test]
fn lowered_pass_draws_with_the_regular_depth_bound() -> Result<()> {
    draw_fixture(true)
}

fn draw_fixture(with_depth: bool) -> Result<()> {
    let Some(path) = fixture_fxdb() else {
        eprintln!("bink_script_im Vulkan fixture skipped: no mounted FXDB");
        return Ok(());
    };
    let ready = readiness(&path)?;
    let mut route = BinkScriptQuadRoute::prepare(&ready, 1, &BINK_SCRIPT_VERTEX_WORDS)?;
    const W: u32 = 8;
    const T: u32 = 4;
    let texels: Vec<[u8; 4]> = (0..T * T)
        .map(|i| [(i * 17) as u8, (255 - i * 13) as u8, (40 + i * 9) as u8, (128 + i * 7) as u8])
        .collect();
    let prior = [0.25f32, 0.5, 0.75, 1.0];
    unsafe {
        let entry = ash::Entry::load()?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let mut gpu = Gpu {
            instance: entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?,
            device: None,
            objects: Vec::new(),
        };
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
        eprintln!(
            "bink_script_im Vulkan fixture: {}",
            instance.get_physical_device_properties(physical).device_name_as_c_str()?.to_string_lossy()
        );
        let mem = instance.get_physical_device_memory_properties(physical);
        let mut features13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true).synchronization2(true);
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
        gpu.device = Some(instance.create_device(
            physical,
            &vk::DeviceCreateInfo::default().queue_create_infos(&queues).push_next(&mut features13),
            None,
        )?);
        let device = gpu.device.clone().unwrap();
        let choose = |req: vk::MemoryRequirements, flags: vk::MemoryPropertyFlags| -> Result<vk::DeviceMemory> {
            let index = (0..mem.memory_type_count)
                .find(|&i| req.memory_type_bits & (1 << i) != 0 && mem.memory_types[i as usize].property_flags.contains(flags))
                .context("fixture memory type unavailable")?;
            Ok(device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None)?)
        };
        let range = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1);
        let make_image = |gpu: &mut Gpu, format, size: u32, usage| -> Result<(vk::Image, vk::ImageView)> {
            let image = device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D { width: size, height: size, depth: 1 })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(usage),
                None,
            )?;
            let memory = choose(device.get_image_memory_requirements(image), vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            device.bind_image_memory(image, memory, 0)?;
            let view = device.create_image_view(
                &vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(format).subresource_range(range),
                None,
            )?;
            gpu.objects.push(Box::new(move |d: &ash::Device| {
                d.destroy_image_view(view, None);
                d.destroy_image(image, None);
                d.free_memory(memory, None);
            }));
            Ok((image, view))
        };
        let make_buffer = |gpu: &mut Gpu, size: u64, usage| -> Result<(vk::Buffer, vk::DeviceMemory)> {
            let buffer = device.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None)?;
            let memory = choose(
                device.get_buffer_memory_requirements(buffer),
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            device.bind_buffer_memory(buffer, memory, 0)?;
            gpu.objects.push(Box::new(move |d: &ash::Device| {
                d.destroy_buffer(buffer, None);
                d.free_memory(memory, None);
            }));
            Ok((buffer, memory))
        };
        let (source, source_view) = make_image(
            &mut gpu,
            vk::Format::R8G8B8A8_SRGB,
            T,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
        )?;
        let (target, target_view) = make_image(
            &mut gpu,
            vk::Format::R8G8B8A8_UNORM,
            W,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        )?;
        let (staging, staging_memory) = make_buffer(&mut gpu, u64::from(T * T * 4), vk::BufferUsageFlags::TRANSFER_SRC)?;
        let (readback, readback_memory) = make_buffer(&mut gpu, u64::from(W * W * 4), vk::BufferUsageFlags::TRANSFER_DST)?;
        let mapped = device.map_memory(staging_memory, 0, u64::from(T * T * 4), vk::MemoryMapFlags::empty())?;
        std::ptr::copy_nonoverlapping(texels.as_flattened().as_ptr(), mapped.cast::<u8>(), texels.as_flattened().len());
        device.unmap_memory(staging_memory);

        // r105: the regular depth (engine 0x14 = D32_SFLOAT_S8_UINT), both planes.
        let ds_format = vk::Format::D32_SFLOAT_S8_UINT;
        let ds_range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL)
            .level_count(1)
            .layer_count(1);
        let depth = if with_depth {
            let features = instance.get_physical_device_format_properties(physical, ds_format).optimal_tiling_features;
            if !features.contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT) {
                eprintln!("bink_script_im depth fixture skipped: D32_SFLOAT_S8_UINT is not an attachment format here");
                return Ok(());
            }
            let image = device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(ds_format)
                    .extent(vk::Extent3D { width: W, height: W, depth: 1 })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT),
                None,
            )?;
            let memory = choose(device.get_image_memory_requirements(image), vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            device.bind_image_memory(image, memory, 0)?;
            let view = device.create_image_view(
                &vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(ds_format).subresource_range(ds_range),
                None,
            )?;
            gpu.objects.push(Box::new(move |d: &ash::Device| {
                d.destroy_image_view(view, None);
                d.destroy_image(image, None);
                d.free_memory(memory, None);
            }));
            Some((image, view))
        } else {
            None
        };
        let ds_access = AttachmentAccess {
            layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
            access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
        };

        let mut commands = crate::startup_frame_commands::FrameCommands::new(&device, device.get_device_queue(family, 0), family)?;
        let frame = commands.begin(8)?.context("fixture recording busy")?;
        let cb = frame.command_buffer();
        // The upload is the source's tracked producer.
        let to_dst = vk::ImageMemoryBarrier2::default()
            .image(source)
            .subresource_range(range)
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE);
        device.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&[to_dst]));
        device.cmd_copy_buffer_to_image(
            cb,
            staging,
            source,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &[vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1))
                .image_extent(vk::Extent3D { width: T, height: T, depth: 1 })],
        );
        let image_base = 0x7b1d_0000_0000usize;
        crate::startup_reader_chokes::adopt_layout(
            image_base,
            source,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::PipelineStageFlags2::COPY,
            vk::AccessFlags2::TRANSFER_WRITE,
        )?;
        // Prior UI content.
        let color = AttachmentAccess {
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            access: vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        };
        let undefined = AttachmentAccess {
            layout: vk::ImageLayout::UNDEFINED,
            stage: vk::PipelineStageFlags2::NONE,
            access: vk::AccessFlags2::NONE,
        };
        let extent = vk::Extent2D { width: W, height: W };
        let area = vk::Rect2D::default().extent(extent);
        let init = [rendering_attachment(target_view, color.layout)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: prior } })];
        record_load_scope(&device, cb, &[reuse_attachment(target, range, undefined, color)],
            &vk::RenderingInfo::default().layer_count(1).render_area(area).color_attachments(&init), || Ok(()))?;
        if let Some((ds_image, ds_view)) = depth {
            // The regular depth arrives cleared (far plane, stencil 0).
            let clear = rendering_attachment(ds_view, ds_access.layout)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .clear_value(vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 } });
            record_load_scope(&device, cb, &[reuse_attachment(ds_image, ds_range, undefined, ds_access)],
                &vk::RenderingInfo::default().layer_count(1).render_area(area).depth_attachment(&clear).stencil_attachment(&clear),
                || Ok(()))?;
        }

        // Owner inputs: identity camera blocks put clip = position; the
        // projection block carries its matrix at +0x160 as the camera owner does.
        let identity: Vec<u8> = (0..16).flat_map(|i| if i % 5 == 0 { 1.0f32 } else { 0.0 }.to_le_bytes()).collect();
        let mut transforms = [0u8; 0x80];
        transforms[..0x40].copy_from_slice(&identity);
        let mut projection = [0u8; 0x1e0];
        projection[0x160..0x1a0].copy_from_slice(&identity);
        let alpha = 0xc0u8;
        let vertices = quad_vertices([[-0.5, -0.5], [-0.5, 0.5], [0.5, -0.5], [0.5, 0.5]], (u32::from(alpha) << 24) | 0x00ff_ffff);
        let (viewport, scissor) = ui_rectangles([0.0, 0.0, W as f32, W as f32, 0.0, 1.0], [0, 0, W as i32, W as i32], extent, area)?;
        let blend = vk::PipelineColorBlendAttachmentState::default()
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::SRC_ALPHA)
            .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .alpha_blend_op(vk::BlendOp::ADD)
            .color_write_mask(vk::ColorComponentFlags::RGBA);
        let lease: Lease = Arc::new(());
        let source_binding = NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Sampled,
            image: source,
            view: source_view,
            format: vk::Format::R8G8B8A8_SRGB,
            extent: vk::Extent3D { width: T, height: T, depth: 1 },
            usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            range,
            clear: None,
            lease,
        };
        let draw = route.draw(&device, &mem, &QuadInputs {
            vertices: &vertices,
            transforms: &transforms,
            projection: &projection,
            source: &source_binding,
            color_format: vk::Format::R8G8B8A8_UNORM,
            depth_format: if with_depth { ds_format } else { vk::Format::UNDEFINED },
            depth_key: [0; 24],
            stencil_reference: 0xff,
            blend,
            blend_constants: [1.0; 4],
            cull: vk::CullModeFlags::NONE,
            front_face: vk::FrontFace::COUNTER_CLOCKWISE,
            viewport,
            scissor,
        })?;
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
            draws::prepare_reads(&mut rec, image_base, &draw)?;
            let attachment = [rendering_attachment(target_view, color.layout)];
            let mut scope = vk::RenderingInfo::default().layer_count(1).render_area(area).color_attachments(&attachment);
            let ds_info = depth.map(|(_, view)| rendering_attachment(view, ds_access.layout));
            let mut barriers = vec![reuse_attachment(target, range, color, color)];
            if let (Some((ds_image, _)), Some(info)) = (depth, ds_info.as_ref()) {
                // Combined depth/stencil: one view for both planes, as the UI scope binds it.
                scope = scope.depth_attachment(info).stencil_attachment(info);
                barriers.push(reuse_attachment(ds_image, ds_range, ds_access, ds_access));
            }
            record_load_scope(&device, cb, &barriers, &scope, || draws::record_in_scope(&mut rec, &draw))?;
        }
        commands.retain(frame.key(), Arc::new(retained))?;
        let copy = AttachmentAccess {
            layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            stage: vk::PipelineStageFlags2::COPY,
            access: vk::AccessFlags2::TRANSFER_READ,
        };
        device.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&[reuse_attachment(target, range, color, copy)]));
        device.cmd_copy_image_to_buffer(
            cb,
            target,
            copy.layout,
            readback,
            &[vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1))
                .image_extent(vk::Extent3D { width: W, height: W, depth: 1 })],
        );
        device.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)]));
        let submitted = commands.submit(frame.key(), vk::SubmitInfo::default())?;
        ensure!(commands.wait_complete(submitted, u64::MAX)?, "fixture GPU did not complete");
        let mapped = device.map_memory(readback_memory, 0, u64::from(W * W * 4), vk::MemoryMapFlags::empty())?;
        let pixels = std::slice::from_raw_parts(mapped.cast::<[u8; 4]>(), (W * W) as usize).to_vec();
        device.unmap_memory(readback_memory);
        drop(commands);
        let _ = crate::startup_reader_chokes::retire_image(image_base);
        let _ = route.route.retire_pipelines();

        // CPU reference.
        let mut worst = 0u8;
        for y in 0..W {
            for x in 0..W {
                // Flipped viewport: framebuffer row y is clip y = 1 - 2 (y + 0.5) / H.
                let cx = 2.0 * (x as f32 + 0.5) / W as f32 - 1.0;
                let cy = 1.0 - 2.0 * (y as f32 + 0.5) / W as f32;
                let dst = prior.map(|c| (c * 255.0).round() as u8);
                let want: [u8; 4] = if cx.abs() < 0.5 && cy.abs() < 0.5 {
                    // (x0,y0)=(-.5,-.5) has uv (0,1); (x0,y1)=(-.5,.5) has uv (0,0).
                    let u = cx + 0.5;
                    let v = 0.5 - cy;
                    let texel = texels[((v * T as f32) as u32 * T + (u * T as f32) as u32) as usize];
                    let a = f32::from(alpha) / 255.0;
                    let src_a = f32::from(texel[3]) / 255.0 * a;
                    let mut out = [0u8; 4];
                    for c in 0..3 {
                        let s = ps84_encode(srgb_decode(texel[c])).clamp(0.0, 1.0);
                        out[c] = ((s * src_a + prior[c] * (1.0 - src_a)) * 255.0).round() as u8;
                    }
                    out[3] = ((src_a * src_a + prior[3] * (1.0 - src_a)) * 255.0).round() as u8;
                    out
                } else {
                    dst
                };
                let got = pixels[(y * W + x) as usize];
                for c in 0..4 {
                    worst = worst.max(got[c].abs_diff(want[c]));
                }
                assert!(got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2), "pixel ({x},{y}): got {got:?}, want {want:?}");
            }
        }
        eprintln!("bink_script_im Vulkan fixture (depth {with_depth}): 64 pixels within {worst} of the CPU reference");
    }
    Ok(())
}
