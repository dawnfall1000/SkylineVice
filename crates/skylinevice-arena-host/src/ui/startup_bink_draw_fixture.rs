//! Opt-in hardware fixture using the mounted PS5 FXDB, not a surrogate shader.
use super::*;
use crate::startup_fixed_state_presets::{
    RETAIL_DEPTH_ONLY_DEFAULTS, RETAIL_RASTER_DEFAULTS, StartupSamplerAndBlend,
};
use crate::stream_upload::{UploadLimits, UploadQueue};
use sv_effects::{
    startup_effect_db::{MountedMember, decode_mode_zero},
    startup_effect_semantics::prepare_effect_semantics,
};
use sv_frame::FrameCommands;
use sv_vkcore::{
    startup_default_textures::{
        SampledDefaultTextureInput, SampledDefaultTextureShape, upload_sampled_default_textures,
    },
    vk_targets::{AttachmentSpec, OwnedAttachment, StartupClear},
    vk_upload::ImageUploadContext,
};

fn mounted() -> Result<(BinkEffect, DrawPasses)> {
    let bytes: Arc<[u8]> = std::fs::read(
        std::env::var_os("SKYLINEVICE_BINK_FXDB")
            .context("set SKYLINEVICE_BINK_FXDB to the mounted init FXDB")?,
    )?
    .into();
    let path = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
    let catalog = Arc::new(
        decode_mode_zero(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )
        .map_err(|e| anyhow::anyhow!("{e:?}"))?,
    );
    let semantics = prepare_effect_semantics(&catalog, "im")?;
    let ready = EffectReadiness::build_for_effect(catalog, false, "rage_bink")?;
    let effect = BinkEffect::prepare(&ready, &semantics)?.context("absent Bink effect")?;
    let passes = DrawPasses::prepare(&ready, &effect)?;
    Ok((effect, passes))
}

#[test]
#[ignore = "requires an extracted local retail FXDB and a Vulkan 1.3 device"]
fn mounted_bink_draw_matches_cpu() -> Result<()> {
    let (effect, mut passes) = mounted()?;
    unsafe {
        let entry = ash::Entry::load()?;
        let inst = entry.create_instance(
            &vk::InstanceCreateInfo::default()
                .application_info(&vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3)),
            None,
        )?;
        let result = (|| {
            let (phys, family) = inst
                .enumerate_physical_devices()?
                .into_iter()
                .find_map(|p| {
                    inst.get_physical_device_queue_family_properties(p)
                        .into_iter()
                        .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                        .map(|q| (p, q as u32))
                })
                .context("no graphics queue")?;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let device = inst.create_device(
                phys,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .push_next(
                        &mut vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true),
                    )
                    .push_next(
                        &mut vk::PhysicalDeviceVulkan13Features::default()
                            .dynamic_rendering(true)
                            .synchronization2(true),
                    ),
                None,
            )?;
            let context = ImageUploadContext {
                instance: &inst,
                physical_device: phys,
                device: &device,
                graphics_queue: device.get_device_queue(family, 0),
                graphics_family: family,
            };
            // Drop all pipeline-cache/device leases before destroying the device.
            let result = pixels(&context, &effect, &mut passes);
            drop(passes);
            device.destroy_device(None);
            result
        })();
        inst.destroy_instance(None);
        result
    }
}

const RANGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};

// HBINK+0x60..0x9f when the range flag is clear (ELF 09D119B0).
// PS80 0x0b8..0x100: clamp Y at zero, add Cr and Cb to the bias,
// then apply the interpolated vertex tint. The fixture uses white tint.
const MATRIX: [u32; 16] = [
    0x3fcc4300, 0xbf504000, 0, 0, 0, 0xbec86c00, 0x40012400, 0, 0xbf5f353c, 0x3f0822e3, 0xbf8aff1f,
    0x3f800000, 0x3f950200, 0x3f950200, 0x3f950200, 0,
];

fn expected([y, cr, cb]: [u8; 3]) -> [u8; 4] {
    let [y, cr, cb] = [y, cr, cb].map(|x| f32::from(x) / 255.0);
    let m = MATRIX.map(f32::from_bits);
    let rgb = std::array::from_fn::<_, 3, _>(|i| {
        (m[12 + i] * y + m[i] * cr + m[4 + i] * cb + m[8 + i]).clamp(0.0, 1.0)
    });
    [rgb[0], rgb[1], rgb[2], 1.0].map(|x| (255.0 * x).round() as u8)
}

unsafe fn pixels(
    context: &ImageUploadContext<'_>,
    effect: &BinkEffect,
    passes: &mut DrawPasses,
) -> Result<()> {
    let ImageUploadContext {
        instance,
        physical_device: physical,
        device,
        graphics_queue: queue,
        graphics_family: family,
    } = *context;
    let (w, h) = (8usize, 8usize);
    let extent = vk::Extent2D {
        width: w as u32,
        height: h as u32,
    };
    let rgba = vk::Format::R8G8B8A8_UNORM;
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    let make = |role, format, usage, extent: vk::Extent2D| -> Result<NativeBinding> {
        let owner = Arc::new(unsafe {
            OwnedAttachment::create(
                instance,
                physical,
                device,
                AttachmentSpec {
                    extent,
                    format,
                    usage,
                    samples: vk::SampleCountFlags::TYPE_1,
                    range: RANGE,
                    clear: StartupClear::Color([0.0; 4]),
                },
            )?
        });
        Ok(NativeBinding::Image {
            owner: "bink_fixture", dimensions: (1, 1),
            role,
            image: owner.image,
            view: owner.view,
            format,
            extent: vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            },
            usage,
            range: RANGE,
            clear: None,
            lease: owner,
        })
    };
    // Reproduce the movie's actual image/view pair: raw clear of the sRGB
    // backing would encode the fixture's fractional RGB values incorrectly.
    let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC;
    let spec = AttachmentSpec {
        extent,
        format: vk::Format::R8G8B8A8_SRGB,
        usage,
        samples: vk::SampleCountFlags::TYPE_1,
        range: RANGE,
        clear: StartupClear::Color([0.0; 4]),
    };
    let formats = [rgba, spec.format];
    let flags = vk::ImageCreateFlags::MUTABLE_FORMAT;
    let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
    let mut support = vk::ImageFormatProperties2::default();
    unsafe {
        instance.get_physical_device_image_format_properties2(
            physical,
            &vk::PhysicalDeviceImageFormatInfo2::default()
                .format(spec.format)
                .ty(vk::ImageType::TYPE_2D)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(usage)
                .flags(flags)
                .push_next(&mut list),
            &mut support,
        )?;
    }
    let owner = Arc::new(unsafe {
        OwnedAttachment::allocate(
            instance,
            physical,
            device,
            spec,
            vk::ImageUsageFlags::COLOR_ATTACHMENT,
            &spec.image_info().flags(flags).push_next(&mut list),
            support.image_format_properties,
        )?
    });
    struct Alias(ash::Device, vk::ImageView, Arc<OwnedAttachment>);
    impl Drop for Alias {
        fn drop(&mut self) {
            unsafe { self.0.destroy_image_view(self.1, None) };
        }
    }
    let view = unsafe {
        device.create_image_view(
            &vk::ImageViewCreateInfo::default()
                .image(owner.image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(rgba)
                .subresource_range(RANGE),
            None,
        )?
    };
    let alias = Arc::new(Alias(device.clone(), view, owner));
    let target = NativeBinding::Image {
        owner: "bink_fixture_mutable_target", dimensions: (1, 1),
        role: ImageRole::Color,
        image: alias.2.image,
        view,
        format: rgba,
        extent: vk::Extent3D {
            width: extent.width,
            height: extent.height,
            depth: 1,
        },
        usage,
        range: RANGE,
        clear: None,
        lease: alias,
    };
    let NativeBinding::Image {
        image: output,
        view,
        ..
    } = target
    else {
        unreachable!()
    };
    let lut_owner = Arc::new(
        unsafe {
            upload_sampled_default_textures(
                context,
                &[SampledDefaultTextureInput {
                    format: rgba,
                    extent: vk::Extent3D {
                        width: 1,
                        height: 1,
                        depth: 1,
                    },
                    shape: SampledDefaultTextureShape::D3,
                    pixels: &[255; 4],
                }],
            )?
            .wait()?
        }
        .pop()
        .context("missing white LUT fixture")?,
    );
    let lut = NativeBinding::Image {
        owner: "bink_fixture_white_lut", dimensions: (1, 1),
        role: ImageRole::Sampled,
        image: lut_owner.image(),
        view: lut_owner.sampled_view(),
        format: rgba,
        extent: vk::Extent3D {
            width: 1,
            height: 1,
            depth: 1,
        },
        usage: vk::ImageUsageFlags::SAMPLED,
        range: RANGE,
        clear: None,
        lease: lut_owner,
    };
    let queue_owner = unsafe {
        UploadQueue::new(
            instance,
            physical,
            device,
            queue,
            family,
            UploadLimits {
                bytes: 1024 * 1024,
                leases: 16,
                batches: 1,
                copies_per_batch: 4,
            },
        )?
    };
    let arena = queue_owner.arena();
    let mut commands = unsafe { FrameCommands::new(device, queue, family)? };
    let views = BinkPassViews::prepare(
        effect,
        0,
        StartupSamplerAndBlend::new().blends[1],
        RETAIL_DEPTH_ONLY_DEFAULTS[6],
        RETAIL_RASTER_DEFAULTS[1],
    );
    let mut bindings = std::array::from_fn(|_| None);
    let mut uploads = Vec::new();
    let samples = [144, 156, 100];
    for (i, sample) in samples.into_iter().enumerate() {
        let (width, height) = if i == 0 { (w, h) } else { (w / 2, h / 2) };
        let binding = make(
            ImageRole::Sampled,
            vk::Format::R8_UNORM,
            vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED,
            vk::Extent2D {
                width: width as u32,
                height: height as u32,
            },
        )?;
        let pitch = width + 4;
        let mut padded = vec![0xee; pitch * height];
        for row in padded.chunks_exact_mut(pitch) {
            row[..width].fill(sample);
        }
        let bytes = width * height;
        let mut lease = arena.reserve(bytes, 4)?;
        unsafe {
            frames::copy_rows(
                &padded,
                std::slice::from_raw_parts_mut(lease.as_mut_ptr().cast(), bytes),
                width,
                pitch,
                height,
            )?;
        }
        uploads.push(frames::PlaneUpload {
            binding: binding.clone(),
            bytes,
            staging: Arc::new(unsafe { lease.assume_filled() }),
        });
        bindings[i] = Some(binding);
    }
    let mut video_words = [0_u32; 40];
    video_words[..16].copy_from_slice(&MATRIX);
    video_words[24..28].fill(1.0f32.to_bits());
    // +0x80 is the stock movie brightness floor (PS80 v_max); the
    // synthetic movie uses zero so all three decoded samples contribute.
    video_words[36] = 1.0f32.to_bits();
    let video: [u8; 160] = video_words
        .map(u32::to_le_bytes)
        .as_flattened()
        .try_into()?;
    let mut transform = [0f32; 16];
    for i in [0, 5, 10, 15] {
        transform[i] = 1.0;
    }
    let mut camera = [0f32; 104];
    camera[88..104].copy_from_slice(&transform);
    let matrix = |data: &[f32]| -> Result<BufferSlice> {
        let bytes: Vec<_> = data.iter().flat_map(|x| x.to_le_bytes()).collect();
        owned_bytes(
            device,
            &memory,
            &bytes,
            vk::BufferUsageFlags::STORAGE_BUFFER,
        )
    };
    let region = vk::Rect2D::default().extent(extent);
    let viewport = vk::Viewport::default()
        .width(w as f32)
        .height(h as f32)
        .max_depth(1.0);
    let mut vertices = Vec::new();
    for (x, y, u, v) in [
        (-1.0f32, -1.0f32, 0.0f32, 0.0f32),
        (-1.0, 1.0, 0.0, 1.0),
        (1.0, -1.0, 1.0, 0.0),
        (1.0, 1.0, 1.0, 1.0),
    ] {
        vertices.extend(
            [
                x.to_le_bytes(),
                y.to_le_bytes(),
                [0; 4],
                [255; 4],
                u.to_le_bytes(),
                v.to_le_bytes(),
            ]
            .into_iter()
            .flatten(),
        );
    }
    let draw = passes.passes[0].build(
        device,
        &memory,
        Lane::Offscreen,
        rgba,
        vk::Format::UNDEFINED,
        viewport,
        vk::Rect2D::default().extent(vk::Extent2D {
            width: extent.width - 1,
            height: extent.height,
        }),
        &views,
        15,
        &vertices,
        matrix(&transform)?,
        matrix(&camera)?,
        &video,
        &bindings,
        &lut,
    )?;
    let mut readback = unsafe {
        crate::vk_buffers::OwnedBuffer::allocate(
            device,
            &memory,
            (w * h * 4) as u64,
            vk::BufferUsageFlags::TRANSFER_DST,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?
    };
    let active = commands.begin(1)?.context("no fixture command slot")?;
    let key = active.key();
    let cmd = active.command_buffer();
    let image_base = std::ptr::addr_of!(commands).addr();
    {
        let NativeBinding::Image {
            image: lut_image, ..
        } = lut
        else {
            unreachable!()
        };
        chokes::adopt_layout(
            image_base,
            lut_image,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
        )?;
        let mut rec = Recording {
            device,
            command: cmd,
            frame: key.generation(),
            key: Some(key),
            dynamic_rendering: true,
            retain: &mut |lease| commands.retain(key, lease),
        };
        for p in &uploads {
            frames::record_upload(&mut rec, image_base, p)?;
        }
        unsafe {
            draws::prepare_reads(&mut rec, image_base, &draw)?;
        }
        chokes::begin_color_image_attachment(&mut rec, image_base, &target)?;
        let infos = [color_attachment(view, Some([0.25, 0.5, 0.75, 0.0]))];
        unsafe {
            device.cmd_begin_rendering(
                cmd,
                &vk::RenderingInfo::default()
                    .layer_count(1)
                    .render_area(region)
                    .color_attachments(&infos),
            );
            let draw_result = draws::record_in_scope(&mut rec, &draw);
            device.cmd_end_rendering(cmd);
            draw_result?;
        }
        chokes::use_image(&mut rec, image_base, &target, ImageUse::TransferSrc)?;
        unsafe {
            device.cmd_copy_image_to_buffer(
                cmd,
                output,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                readback.handle(),
                &[vk::BufferImageCopy::default()
                    .image_extent(vk::Extent3D {
                        width: w as u32,
                        height: h as u32,
                        depth: 1,
                    })
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(RANGE.aspect_mask)
                            .layer_count(1),
                    )],
            );
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::TRANSFER)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                    .dst_access_mask(vk::AccessFlags2::HOST_READ)]),
            );
        }
    }
    drop(uploads);
    let receipt = unsafe { commands.submit(key, vk::SubmitInfo::default())? };
    ensure!(
        commands.wait_complete(receipt, u64::MAX)?,
        "Bink fixture fence did not retire"
    );
    let address = unsafe { readback.map_coherent()? };
    let data = unsafe { std::slice::from_raw_parts(address, w * h * 4) };
    let expected = expected(samples);
    eprintln!("Bink fixture: pixel={:?} CPU={expected:?}", &data[..4]);
    let clear = [64, 128, 191, 0];
    for (i, pixel) in data.chunks_exact(4).enumerate() {
        let want = if i % w == w - 1 { clear } else { expected };
        ensure!(
            pixel.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1),
            "Bink pixel {i} is {pixel:?}, expected {want:?}"
        );
    }
    eprintln!(
        "Bink fixture: clear-only pixel={:?} expected={clear:?}",
        &data[(w - 1) * 4..w * 4]
    );
    Ok(())
}
