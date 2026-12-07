#![allow(dead_code)]

use ash::vk;
use sv_vkcore::vk_formats::*;
use vk::{FormatFeatureFlags as F, ImageUsageFlags as U};

#[test]
fn all_128_modes_and_selectors_match_retail_census() {
    let tsv_path = std::env::var_os("SKYLINEVICE_FORMAT_CENSUS")
        .unwrap_or_else(|| "target/census/row252-formats.tsv".into());
    let tsv = std::fs::read_to_string(tsv_path).unwrap();
    let mut seen = [false; 128];
    let mut mapped = 0;
    for row in tsv
        .lines()
        .skip(1)
        .map(|s| s.split('\t').collect::<Vec<_>>())
    {
        if row[0] != "engine-format" {
            continue;
        }
        let c = u8::from_str_radix(row[1], 16).unwrap();
        assert!(!std::mem::replace(&mut seen[usize::from(c)], true));
        let result = engine_format_to_vk(c, 0);
        assert_eq!(result.is_some(), row[2] == "base+view", "{c:02x}");
        if let Some(result) = result {
            mapped += 1;
            let expected = row[9].split([' ', ';']).next().unwrap();
            assert_eq!(
                format!("VK_FORMAT_{:?}", result.format),
                expected,
                "{c:02x}"
            );
            let stride: u32 = row[7].parse().unwrap();
            let block = if expected.starts_with("VK_FORMAT_BC") {
                4
            } else {
                1
            };
            assert_eq!(
                (
                    result.block_extent.width,
                    result.block_extent.height,
                    result.block_extent.depth
                ),
                (block, block, 1)
            );
            let bytes = if c == 0x14 {
                4
            } else {
                stride * block * block / 8
            };
            assert_eq!(result.bytes_per_block, bytes, "{c:02x}");
            assert_eq!(result.aspect, vk::ImageAspectFlags::COLOR);
            assert_eq!(result.required_features, F::SAMPLED_IMAGE);
        }
        for mode in 1..=u8::MAX {
            let supported = matches!((mode, c), (1, 0x14 | 0x28 | 0x37 | 0x76) | (2, 0x14 | 0x76));
            assert_eq!(
                engine_format_to_vk(c, mode).is_some(),
                supported,
                "{c:02x}/{mode:02x}"
            );
        }
    }
    assert!(seen.into_iter().all(|v| v));
    for c in 128..=u8::MAX {
        assert!(engine_format_to_vk(c, 0).is_none());
    }
    println!("128 census selectors; {mapped} base image encodings");
}

#[test]
fn transient_sampled_recipe_uses_the_actual_3d_selector() {
    use vk::{ComponentSwizzle as S, Format as F};
    let default = sampled_recipe_format_to_vk(0x3d, 2).unwrap();
    assert_eq!(default.format, F::R8_UNORM);
    assert_eq!(
        [
            default.swizzle.r,
            default.swizzle.g,
            default.swizzle.b,
            default.swizzle.a
        ],
        [S::IDENTITY; 4]
    );
    assert!(sampled_recipe_format_to_vk(0x3d, 0x204).is_some());
    for selector in [0, 1, 3, 0x1_0204, u32::MAX] {
        assert!(sampled_recipe_format_to_vk(0x3d, selector).is_none());
    }
    assert_eq!(
        sampled_recipe_format_to_vk(0x57, 0).unwrap().swizzle.r,
        S::B
    );
}

#[test]
fn lane_plane_shape_and_hard_rejections() {
    use vk::{ComponentSwizzle as S, ImageAspectFlags as A, ImageViewType as V};
    for (code, lanes) in [
        (0x03, [S::IDENTITY; 4]),
        (0x0a, [S::IDENTITY; 4]),
        (0x1a, [S::IDENTITY; 4]),
        (0x15, [S::B, S::G, S::R, S::A]),
        (0x55, [S::IDENTITY; 4]),
        (0x56, [S::IDENTITY; 4]),
        (0x57, [S::B, S::G, S::R, S::A]),
        (0x5b, [S::B, S::G, S::R, S::A]),
        (0x41, [S::ZERO, S::ZERO, S::ZERO, S::R]),
        (0x73, [S::G, S::R, S::A, S::B]),
        (0x7f, [S::G, S::G, S::G, S::R]),
    ] {
        let m = engine_format_to_vk(code, 0).unwrap().swizzle;
        assert_eq!([m.r, m.g, m.b, m.a], lanes, "{code:02x}");
    }
    let depth = engine_format_to_vk(0x14, 1).unwrap();
    let stencil = engine_format_to_vk(0x14, 2).unwrap();
    let att = engine_depth_attachment_to_vk(0x14).unwrap();
    assert_eq!(depth.aspect, A::DEPTH);
    assert_eq!(stencil.aspect, A::STENCIL);
    assert_eq!(att.aspect, A::DEPTH | A::STENCIL);
    assert_eq!(depth.format, att.format);
    assert_eq!(stencil.format, att.format);
    assert!(engine_depth_attachment_to_vk(0x29).is_none());
    assert_eq!(engine_view_type_to_vk(0, 0, 1), Some(V::TYPE_1D));
    assert_eq!(engine_view_type_to_vk(3, 0, 1), Some(V::TYPE_1D_ARRAY));
    assert_eq!(engine_view_type_to_vk(0, 1, 1), Some(V::TYPE_2D));
    assert_eq!(engine_view_type_to_vk(6, 1, 1), Some(V::TYPE_2D_ARRAY));
    assert_eq!(engine_view_type_to_vk(8, 2, 6), Some(V::CUBE));
    assert_eq!(engine_view_type_to_vk(8, 2, 12), Some(V::CUBE_ARRAY));
    assert_eq!(engine_view_type_to_vk(0, 3, 1), Some(V::TYPE_3D));
    assert_eq!(engine_view_type_to_vk(8, 1, 6), None);
    assert_eq!(engine_view_type_to_vk(0, 2, 5), None);
    assert_eq!(engine_view_type_to_vk(7, 1, 1), None);
    assert_eq!(
        engine_format_to_vk(0x3d, 0)
            .unwrap()
            .check_optimal_features(F::SAMPLED_IMAGE, U::STORAGE, F::empty()),
        Err(EngineFormatError::MissingOptimalFeatures(F::STORAGE_IMAGE))
    );
    assert_eq!(
        engine_format_to_vk(0x41, 0)
            .unwrap()
            .check_optimal_features(F::SAMPLED_IMAGE | F::STORAGE_IMAGE, U::STORAGE, F::empty()),
        Err(EngineFormatError::NonIdentityComponents)
    );
}

#[test]
fn packed_73_round_trips_every_texel_through_the_sampled_view_route() {
    use vk::ComponentSwizzle as S;
    let m = engine_format_to_vk(0x73, 0).unwrap();
    assert_eq!(m.format, vk::Format::B4G4R4A4_UNORM_PACK16);
    assert_eq!(m.bytes_per_block, 2);
    // Decode the ELF route independently: four packed 3-bit selectors,
    // 4..7 pick source nibble 0..3, in order from low bits to high.
    let selectors = [0, 3, 6, 9].map(|shift| (0xf2eu16 >> shift & 7) - 4);
    // Vulkan B4G4R4A4 places R/G/B/A at bit 4/8/12/0, respectively.
    let view_shifts = [m.swizzle.r, m.swizzle.g, m.swizzle.b, m.swizzle.a].map(|lane| match lane {
        S::R => 4,
        S::G => 8,
        S::B => 12,
        S::A => 0,
        _ => panic!("expected a permutation, got {lane:?}"),
    });
    let decode = |packed: u16| view_shifts.map(|shift| (packed >> shift) & 0xf);
    let encode = |rgba: [u16; 4]| {
        u16::from_le_bytes(
            rgba.into_iter()
                .zip(view_shifts)
                .fold(0u16, |word, (value, shift)| word | (value << shift))
                .to_le_bytes(),
        )
    };
    assert_eq!(decode(u16::from_le_bytes([0x21, 0x43])), [3, 2, 1, 4]);
    for word in 0..=u16::MAX {
        let expected = selectors.map(|nibble| (word >> (4 * nibble)) & 0xf);
        assert_eq!(decode(word), expected);
        assert_eq!(encode(expected), word);
    }
}

#[test]
#[ignore = "requires a live RTX 5080; run explicitly"]
fn rtx5080_format_features_and_device_images() {
    unsafe { probe_device() };
}

unsafe fn probe_device() {
    let entry = unsafe { ash::Entry::load().expect("Vulkan loader") };
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
    let instance = unsafe {
        entry
            .create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )
            .unwrap()
    };
    let (physical, props) = unsafe { instance.enumerate_physical_devices().unwrap() }
        .into_iter()
        .map(|p| (p, unsafe { instance.get_physical_device_properties(p) }))
        .find(|(_, p)| {
            p.device_name_as_c_str()
                .unwrap()
                .to_string_lossy()
                .contains("RTX 5080")
        })
        .expect("RTX 5080 not found");
    let queue_family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
        .iter()
        .position(|q| q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
        .unwrap() as u32;
    let physical_features = unsafe { instance.get_physical_device_features(physical) };
    assert_eq!(physical_features.texture_compression_bc, vk::TRUE);
    let enabled = vk::PhysicalDeviceFeatures::default()
        .texture_compression_bc(true)
        .image_cube_array(physical_features.image_cube_array == vk::TRUE)
        .shader_storage_image_extended_formats(
            physical_features.shader_storage_image_extended_formats == vk::TRUE,
        );
    let queues = [vk::DeviceQueueCreateInfo::default()
        .queue_family_index(queue_family)
        .queue_priorities(&[1.0])];
    let device = unsafe {
        instance
            .create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_features(&enabled),
                None,
            )
            .unwrap()
    };
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    println!(
        "device\t{}\tVulkan {}.{}.{}\tdriver={:#x}\textendedStorage={}",
        props.device_name_as_c_str().unwrap().to_string_lossy(),
        vk::api_version_major(props.api_version),
        vk::api_version_minor(props.api_version),
        vk::api_version_patch(props.api_version),
        props.driver_version,
        enabled.shader_storage_image_extended_formats
    );
    println!(
        "selector\tmode\tformat\toptimal\tsampled\tstorage\tcolor\tdepth\tblit_src\tblit_dst\tsample_view\tstorage_view\tcolor_view\tdepth_view"
    );
    // These are explicit hard errors on this device/driver, not discarded tests.
    let mut unsupported_base = Vec::new();
    let mut failures = Vec::new();
    let mut created = 0;
    for code in 0..128 {
        for mode in 0..=3 {
            let m = if mode == 3 {
                engine_depth_attachment_to_vk(code)
            } else {
                engine_format_to_vk(code, mode)
            };
            let Some(m) = m else { continue };
            let available =
                unsafe { instance.get_physical_device_format_properties(physical, m.format) }
                    .optimal_tiling_features;
            let mut views = Vec::new();
            for usage in [
                U::SAMPLED,
                U::STORAGE,
                U::COLOR_ATTACHMENT,
                U::DEPTH_STENCIL_ATTACHMENT,
            ] {
                // A combined-aspect view is for attachments only; single depth/stencil views are sampled separately.
                let eligible = if mode == 3 {
                    usage == U::DEPTH_STENCIL_ATTACHMENT
                } else if mode == 0 {
                    usage != U::DEPTH_STENCIL_ATTACHMENT
                } else {
                    usage == U::SAMPLED
                };
                if !eligible {
                    views.push("not_applicable".to_owned());
                    continue;
                }
                match m.check_optimal_features(available, usage, F::empty()) {
                    Err(e) => {
                        if usage == U::SAMPLED || mode == 3 {
                            unsupported_base.push((code, mode));
                        }
                        views.push(format!("reject:{e:?}"));
                    }
                    Ok(()) => match unsafe {
                        create_view(&instance, physical, &device, &memory, m, usage, m.view_type)
                    } {
                        Ok(()) => {
                            created += 1;
                            views.push("created".to_owned());
                        }
                        Err(e) => {
                            failures.push(format!("{code:02x}/{mode:02x} {usage:?}: {e}"));
                            views.push(e);
                        }
                    },
                }
            }
            let supported = [
                F::SAMPLED_IMAGE,
                F::STORAGE_IMAGE,
                F::COLOR_ATTACHMENT,
                F::DEPTH_STENCIL_ATTACHMENT,
                F::BLIT_SRC,
                F::BLIT_DST,
            ]
            .map(|f| u8::from(available.contains(f)));
            println!(
                "{code:02X}\t{}\t{:?}\t{:#x}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                if mode == 3 {
                    "depth-attachment".into()
                } else {
                    format!("{mode:02X}")
                },
                m.format,
                available.as_raw(),
                supported[0],
                supported[1],
                supported[2],
                supported[3],
                supported[4],
                supported[5],
                views.join("\t")
            );
        }
    }
    use vk::ImageViewType as V;
    for shape in [
        V::TYPE_1D,
        V::TYPE_1D_ARRAY,
        V::TYPE_2D_ARRAY,
        V::CUBE,
        V::CUBE_ARRAY,
        V::TYPE_3D,
    ] {
        let m = engine_format_to_vk(0x1c, 0).unwrap();
        if let Err(e) =
            unsafe { create_view(&instance, physical, &device, &memory, m, U::SAMPLED, shape) }
        {
            failures.push(format!("shape {shape:?}: {e}"));
        }
    }
    // Exact usage sets at the r19 refusal sites, not just individual feature bits.
    for (code, usage) in [
        (0x23, U::SAMPLED | U::STORAGE),          // G4 01BC74B0/FA flags 0x88
        (0x38, U::SAMPLED | U::STORAGE),          // G4 01BC787C flags 0x88
        (0x1d, U::SAMPLED | U::COLOR_ATTACHMENT), // G4 0386B3CB flags 0x28
        (0x73, U::SAMPLED | U::TRANSFER_DST),     // sampled-only subset of 041EB2F5
    ] {
        let m = engine_format_to_vk(code, 0).unwrap();
        let available =
            unsafe { instance.get_physical_device_format_properties(physical, m.format) }
                .optimal_tiling_features;
        m.check_optimal_features(available, usage, F::empty())
            .unwrap();
        unsafe { create_view(&instance, physical, &device, &memory, m, usage, m.view_type) }
            .unwrap_or_else(|e| panic!("r19 selector {code:#x} {usage:?}: {e}"));
        println!("r19 {code:#x} {usage:?} {available:?}: created");
    }
    let packed = engine_format_to_vk(0x73, 0).unwrap();
    let attachment_usage = U::SAMPLED | U::TRANSFER_DST | U::COLOR_ATTACHMENT;
    let available =
        unsafe { instance.get_physical_device_format_properties(physical, packed.format) }
            .optimal_tiling_features;
    let validation = packed.check_optimal_features(available, attachment_usage, F::empty());
    assert_eq!(
        validation,
        if available.contains(F::COLOR_ATTACHMENT) {
            Err(EngineFormatError::NonIdentityComponents)
        } else {
            Err(EngineFormatError::MissingOptimalFeatures(
                F::COLOR_ATTACHMENT,
            ))
        },
    );
    let attachment_properties = unsafe {
        instance.get_physical_device_image_format_properties(
            physical,
            packed.format,
            vk::ImageType::TYPE_2D,
            vk::ImageTiling::OPTIMAL,
            attachment_usage,
            vk::ImageCreateFlags::empty(),
        )
    };
    if !available.contains(F::COLOR_ATTACHMENT) {
        assert_eq!(
            attachment_properties.unwrap_err(),
            vk::Result::ERROR_FORMAT_NOT_SUPPORTED
        );
    }
    println!("r19 0x73 {attachment_usage:?}: {validation:?}; image: {attachment_properties:?}");
    unsafe {
        device.destroy_device(None);
        instance.destroy_instance(None);
    }
    println!("created={created}; unsupported required format/mode={unsupported_base:02x?}");
    assert!(failures.is_empty(), "{failures:#?}");
    // Observed hard rejects on driver 621.40. A newer driver may support
    // these exact formats; then the loop must create them successfully.
    assert!(
        unsupported_base
            .iter()
            .all(|&(c, m)| m == 0 && matches!(c, 0x06..=0x08 | 0x16)),
        "{unsupported_base:02x?}"
    );
    assert!(created > 0);
}

unsafe fn create_view(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    memory_props: &vk::PhysicalDeviceMemoryProperties,
    m: EngineVkFormat,
    usage: U,
    view_type: vk::ImageViewType,
) -> Result<(), String> {
    use vk::{ImageType as I, ImageViewType as V};
    let (kind, layers, flags, height, depth) = match view_type {
        V::TYPE_1D => (I::TYPE_1D, 1, vk::ImageCreateFlags::empty(), 1, 1),
        V::TYPE_1D_ARRAY => (I::TYPE_1D, 2, vk::ImageCreateFlags::empty(), 1, 1),
        V::TYPE_2D => (I::TYPE_2D, 1, vk::ImageCreateFlags::empty(), 8, 1),
        V::TYPE_2D_ARRAY => (I::TYPE_2D, 2, vk::ImageCreateFlags::empty(), 8, 1),
        V::CUBE => (I::TYPE_2D, 6, vk::ImageCreateFlags::CUBE_COMPATIBLE, 8, 1),
        V::CUBE_ARRAY => (I::TYPE_2D, 12, vk::ImageCreateFlags::CUBE_COMPATIBLE, 8, 1),
        V::TYPE_3D => (I::TYPE_3D, 1, vk::ImageCreateFlags::empty(), 8, 8),
        _ => return Err("unhandled fixture view type".into()),
    };
    let tiling = vk::ImageTiling::OPTIMAL;
    let extent = vk::Extent3D {
        width: 8,
        height,
        depth,
    };
    let limits = unsafe {
        instance.get_physical_device_image_format_properties(
            physical, m.format, kind, tiling, usage, flags,
        )
    }
    .map_err(|e| format!("image properties {e:?}"))?;
    if limits.max_array_layers < layers
        || limits.max_extent.width < 8
        || limits.max_extent.height < height
        || limits.max_extent.depth < depth
        || !limits.sample_counts.contains(vk::SampleCountFlags::TYPE_1)
    {
        return Err("image tuple outside device limits".into());
    }
    let image = unsafe {
        device.create_image(
            &vk::ImageCreateInfo::default()
                .flags(flags)
                .image_type(kind)
                .format(m.format)
                .extent(extent)
                .mip_levels(1)
                .array_layers(layers)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(tiling)
                .usage(usage),
            None,
        )
    }
    .map_err(|e| format!("create image {e:?}"))?;
    let mut memory = vk::DeviceMemory::null();
    let result = (|| {
        let req = unsafe { device.get_image_memory_requirements(image) };
        let mem_type = (0..memory_props.memory_type_count)
            .find(|&i| {
                req.memory_type_bits & (1 << i) != 0
                    && memory_props.memory_types[i as usize]
                        .property_flags
                        .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            })
            .ok_or_else(|| "no device local memory type".to_owned())?;
        memory = unsafe {
            device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(mem_type),
                None,
            )
        }
        .map_err(|e| format!("memory allocation {e:?}"))?;
        unsafe { device.bind_image_memory(image, memory, 0) }
            .map_err(|e| format!("bind image {e:?}"))?;
        let view = unsafe {
            device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(view_type)
                    .format(m.format)
                    .components(m.swizzle)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(m.aspect)
                            .level_count(1)
                            .layer_count(layers),
                    ),
                None,
            )
        }
        .map_err(|e| format!("create view {e:?}"))?;
        unsafe {
            device.destroy_image_view(view, None);
        }
        Ok(())
    })();
    unsafe {
        device.destroy_image(image, None);
        if memory != vk::DeviceMemory::null() {
            device.free_memory(memory, None);
        }
    }
    result
}

#[test]
fn d16_stencil_plane_has_combined_storage_and_uint_view() {
    use ash::vk::{Format as F, ImageAspectFlags as A};
    let stencil = engine_format_to_vk(0x76, 2).unwrap();
    let depth = engine_format_to_vk(0x76, 1).unwrap();
    let attachment = engine_depth_attachment_to_vk(0x76).unwrap();
    assert_eq!(stencil.format, F::D16_UNORM_S8_UINT);
    assert_eq!(stencil.aspect, A::STENCIL);
    assert_eq!(depth.aspect, A::DEPTH);
    assert_eq!(attachment.aspect, A::DEPTH | A::STENCIL);
    let widened = widen_d16_stencil(stencil).unwrap();
    assert_eq!(widened.format, F::D32_SFLOAT_S8_UINT);
    assert_eq!(widened.aspect, A::STENCIL);
    assert!(engine_format_to_vk(0x37, 2).is_none());
}
