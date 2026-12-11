use super::*;
use crate::startup_frame_commands::FrameCommands;
use std::io::{Read, Seek, SeekFrom};
use sv_effects::{
    startup_effect_db::{decode_mode_one, decode_mode_zero, MountedMember},
    startup_effect_readiness::EffectReadiness,
    startup_effect_semantics::prepare_effect_semantics,
    startup_full_effects::FullEffectCatalog,
};

fn mounted() -> Result<(Declaration, EffectSemantics)> {
    let mut rpf = sv_core::dump::open_shaders_rpf()
        .context("set SKYLINEVICE_DUMP (and SKYLINEVICE_PKGFS_INDEX for a package) or SKYLINEVICE_SHADERS_RPF")?;
    let mut read = |offset, len| -> Result<Vec<u8>> {
        rpf.seek(SeekFrom::Start(offset))?;
        let mut bytes = vec![0; len];
        rpf.read_exact(&mut bytes)?;
        Ok(bytes)
    };
    let init = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
    let full = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let member = |path, logical_len| MountedMember {
        expected_path: path,
        opened_path: path,
        logical_len,
        extended_stages: false,
    };
    let initial = Arc::new(decode_mode_zero(
        member(init, 0x1a433c),
        read(0x0e980000, 0x1a433c)?.into(),
    )?);
    let semantics = prepare_effect_semantics(&initial, "im")?;
    let ready = Arc::new(EffectReadiness::build_for_effect(initial, false, "im")?);
    let full = Arc::new(decode_mode_one(
        member(full, 0x0e900dbf),
        read(0x40000, 0x0e900dbf)?,
    )?);
    let full = FullEffectCatalog::<()>::prepare(ready, full, semantics, false)?;
    Ok((
        Declaration::prepare(full.prepare_effect(EFFECT)?, full.semantics())?,
        full.semantics().clone(),
    ))
}

#[test]
fn spline_bake_constant_record_and_dispatch() -> Result<()> {
    let normalization = [0, 0, 0, 0x3f, 0, 0, 0, 0xc0];
    for (n, segments) in [(2, 64), (3, 96), (4, 128)] {
        let (bytes, groups, len) = parameters(4096, n, normalization)?;
        assert_eq!(
            bytes,
            [1, 8, 0x80, 0x39, 0, 0x10, 0, 0, 0, 0, 0, 0x3f, 0, 0, 0, 0xc0]
        );
        assert_eq!(groups, [32, 1, 1]);
        assert_eq!(len, segments);
    }
    assert!(parameters(0, 2, normalization).is_err());
    assert!(parameters(4096, 5, normalization).is_err());
    Ok(())
}

#[test]
fn spline_bake_mounted_binder_all_variations() -> Result<()> {
    let (mut declaration, registry) = mounted()?;
    for n in 2..=4 {
        for variation in 0..2 {
            plan(&declaration, &registry, n, variation, Default::default())
                .with_context(|| format!("spline segments={n} variation={variation}"))?;
        }
    }
    declaration.semantics[2] = None;
    let error = plan(&declaration, &registry, 2, 0, Default::default())
        .err()
        .context("plan accepted missing LUT")?;
    assert!(format!("{error:#}").contains("missing spline binding"));
    Ok(())
}

// Captured stock request wire format: 64 segment bytes, 8 normalization bytes,
// then one byte for the selected variation. No invented oracle; pair it with the
// completed stock dispatch's linear 4096-element R32_SFLOAT readback.
#[test]
#[ignore = "requires Vulkan 1.3 and the matched stock request and LUT captures"]
fn spline_bake_stock_request_readback() -> Result<()> {
    let read = |key| -> Result<Vec<u8>> {
        Ok(std::fs::read(
            std::env::var_os(key).with_context(|| format!("missing {key}"))?,
        )?)
    };
    let request = read("SKYLINEVICE_SPLINE_STOCK_REQUEST")?;
    let expected = read("SKYLINEVICE_SPLINE_STOCK_LUT")?;
    ensure!(
        request.len() == 73 && request[72] <= 1,
        "expected stock two-segment request (73 bytes)"
    );
    ensure!(
        expected.len() == WIDTH as usize * 4,
        "expected stock linear R32_SFLOAT LUT"
    );
    let (declaration, registry) = mounted()?;
    let plan = plan(
        &declaration,
        &registry,
        2,
        request[72] as usize,
        Default::default(),
    )?;
    let (constants, groups, bytes) = parameters(WIDTH, 2, request[64..72].try_into()?)?;
    unsafe {
        let entry = ash::Entry::load()?;
        let instance = entry.create_instance(
            &vk::InstanceCreateInfo::default()
                .application_info(&vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3)),
            None,
        )?;
        let result = (|| {
            let (phys, family) = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find_map(|p| {
                    instance
                        .get_physical_device_queue_family_properties(p)
                        .into_iter()
                        .position(|q| {
                            q.queue_flags
                                .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                        })
                        .map(|i| (p, i as u32))
                })
                .context("no graphics/compute queue")?;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let features = instance.get_physical_device_features(phys);
            let core = vk::PhysicalDeviceFeatures::default()
                .shader_storage_image_read_without_format(
                    features.shader_storage_image_read_without_format == vk::TRUE,
                )
                .shader_storage_image_write_without_format(
                    features.shader_storage_image_write_without_format == vk::TRUE,
                );
            check_format(&plan, core, format_features(&instance, phys))?;
            let mut sync = vk::PhysicalDeviceVulkan13Features::default()
                .synchronization2(true)
                .maintenance4(true);
            let device = instance.create_device(
                phys,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_features(&core)
                    .push_next(&mut sync),
                None,
            )?;
            let image_base = 0x107000;
            let result = (|| {
                let mem = instance.get_physical_device_memory_properties(phys);
                let lut = super::super::create_lut_on(
                    &instance,
                    phys,
                    &device,
                    &mut Default::default(),
                    vk::ImageUsageFlags::TRANSFER_SRC,
                )?
                .context("fixture LUT allocation refused")?;
                let mut readback = OwnedBuffer::allocate(
                    &device,
                    &mem,
                    expected.len() as u64,
                    vk::BufferUsageFlags::TRANSFER_DST,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )?;
                let mut commands =
                    FrameCommands::new(&device, device.get_device_queue(family, 0), family)?;
                let active = commands
                    .begin(0)?
                    .context("fixture recording unavailable")?;
                let key = active.key();
                let mut rec = Recording {
                    device: &device,
                    command: active.command_buffer(),
                    frame: key.generation(),
                    key: Some(key),
                    dynamic_rendering: false,
                    retain: &mut |lease| commands.retain(key, lease),
                };
                record(
                    &mut rec,
                    image_base,
                    &mem,
                    lut.clone(),
                    &plan,
                    &constants,
                    &request[..bytes],
                    groups,
                )?;
                let src = NativeBinding::Image {
                    owner: "spline fixture", dimensions: (1, 1),
                    role: ImageRole::Sampled,
                    image: lut.image(),
                    view: lut.sampled_view(),
                    format: vk::Format::R32_SFLOAT,
                    extent: EXTENT,
                    usage: vk::ImageUsageFlags::TRANSFER_SRC,
                    range: lut.range(),
                    clear: None,
                    lease: lut.clone(),
                };
                chokes::use_image(&mut rec, image_base, &src, ImageUse::TransferSrc)?;
                device.cmd_copy_image_to_buffer(
                    rec.command,
                    lut.image(),
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    readback.handle(),
                    &[vk::BufferImageCopy::default()
                        .image_extent(EXTENT)
                        .image_subresource(
                            vk::ImageSubresourceLayers::default()
                                .aspect_mask(vk::ImageAspectFlags::COLOR)
                                .layer_count(1),
                        )],
                );
                device.cmd_pipeline_barrier2(
                    rec.command,
                    &vk::DependencyInfo::default().memory_barriers(&[vk::MemoryBarrier2::default(
                    )
                    .src_stage_mask(vk::PipelineStageFlags2::COPY)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                    .dst_access_mask(vk::AccessFlags2::HOST_READ)]),
                );
                let submitted = commands.submit(key, vk::SubmitInfo::default())?;
                ensure!(
                    commands.wait_complete(submitted, u64::MAX)?,
                    "spline fixture fence did not retire"
                );
                let ptr = readback.map_coherent()?;
                let actual = std::slice::from_raw_parts(ptr, expected.len());
                if let Some(i) = actual
                    .chunks_exact(4)
                    .zip(expected.chunks_exact(4))
                    .position(|(a, b)| a != b)
                {
                    anyhow::bail!(
                        "spline texel {i}: native {:02x?} != stock {:02x?}",
                        &actual[i * 4..i * 4 + 4],
                        &expected[i * 4..i * 4 + 4]
                    );
                }
                Ok(())
            })();
            let _ = device.device_wait_idle();
            device.destroy_device(None);
            chokes::retire_image(image_base)?;
            result
        })();
        instance.destroy_instance(None);
        result
    }
}
