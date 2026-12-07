//! RTX 5080 probe: 4444 candidates and every census engine format x usage.
//! Run: cargo test -p sv-vkcore --test vk_formats_usage_probe -- --include-ignored --nocapture
#![allow(dead_code)]
use ash::vk;
use sv_vkcore::vk_formats::*;
use vk::{FormatFeatureFlags as F, ImageUsageFlags as U};

pub fn physical(
    instance: &ash::Instance,
) -> (vk::PhysicalDevice, vk::PhysicalDeviceProperties) {
    unsafe { instance.enumerate_physical_devices().unwrap() }
        .into_iter()
        .map(|p| (p, unsafe { instance.get_physical_device_properties(p) }))
        .find(|(_, p)| {
            p.device_name_as_c_str().unwrap().to_string_lossy().contains("RTX 5080")
        })
        .expect("RTX 5080 not found")
}

fn can_create(
    instance: &ash::Instance,
    pd: vk::PhysicalDevice,
    format: vk::Format,
    usage: U,
) -> bool {
    unsafe {
        instance.get_physical_device_image_format_properties(
            pd,
            format,
            vk::ImageType::TYPE_2D,
            vk::ImageTiling::OPTIMAL,
            usage,
            vk::ImageCreateFlags::empty(),
        )
    }
    .is_ok()
}

#[test]
#[ignore = "requires a live RTX 5080"]
fn probe_4444_candidates_and_usage_matrix() {
    let entry = unsafe { ash::Entry::load().unwrap() };
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
    let instance = unsafe {
        entry
            .create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)
            .unwrap()
    };
    let (pd, props) = physical(&instance);
    println!(
        "device\t{}\tdriver={:#x}",
        props.device_name_as_c_str().unwrap().to_string_lossy(),
        props.driver_version
    );
    let mut f4444 = vk::PhysicalDevice4444FormatsFeaturesEXT::default();
    let mut f2 = vk::PhysicalDeviceFeatures2::default().push_next(&mut f4444);
    unsafe { instance.get_physical_device_features2(pd, &mut f2) };
    println!(
        "4444 features\tformatA4R4G4B4={}\tformatA4B4G4R4={}",
        f4444.format_a4r4g4b4, f4444.format_a4b4g4r4
    );
    println!("candidate\toptimal\tsampled\tcolor_att\tblend\tstorage\tblit_src\tblit_dst\ttransfer_dst\timg(S|C|T)");
    for fmt in [
        vk::Format::B4G4R4A4_UNORM_PACK16,
        vk::Format::R4G4B4A4_UNORM_PACK16,
        vk::Format::A4R4G4B4_UNORM_PACK16,
        vk::Format::A4B4G4R4_UNORM_PACK16,
        vk::Format::R5G5B5A1_UNORM_PACK16,
        vk::Format::B5G5R5A1_UNORM_PACK16,
        vk::Format::A1R5G5B5_UNORM_PACK16,
        vk::Format::R8G8B8A8_UNORM,
        vk::Format::B8G8R8A8_UNORM,
        vk::Format::R16_UINT,
        vk::Format::R16_UNORM,
    ] {
        let o = unsafe { instance.get_physical_device_format_properties(pd, fmt) }
            .optimal_tiling_features;
        println!(
            "{:?}\t{:#x}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            fmt,
            o.as_raw(),
            o.contains(F::SAMPLED_IMAGE) as u8,
            o.contains(F::COLOR_ATTACHMENT) as u8,
            o.contains(F::COLOR_ATTACHMENT_BLEND) as u8,
            o.contains(F::STORAGE_IMAGE) as u8,
            o.contains(F::BLIT_SRC) as u8,
            o.contains(F::BLIT_DST) as u8,
            o.contains(F::TRANSFER_DST) as u8,
            can_create(&instance, pd, fmt, U::SAMPLED | U::COLOR_ATTACHMENT | U::TRANSFER_DST) as u8,
        );
    }
    // Engine formats x the usage combos the keyed-target owner builds
    // (SAMPLED|TRANSFER_DST plus color / depth / storage), image-creation level.
    println!("matrix\tcode\tformat\tsampled\tcolor\tstorage\tdepth\tcolor+storage");
    let mut fails = Vec::new();
    for code in 0u8..128 {
        for (mode, role) in [(0u8, "color"), (3, "depthatt")] {
            let m = if mode == 3 { engine_depth_attachment_to_vk(code) } else { engine_format_to_vk(code, 0) };
            let Some(m) = m else { continue };
            let base = U::SAMPLED | U::TRANSFER_DST;
            let s = can_create(&instance, pd, m.format, base);
            let (c, st, d) = if mode == 3 {
                (false, false, can_create(&instance, pd, m.format, base | U::DEPTH_STENCIL_ATTACHMENT))
            } else {
                (
                    can_create(&instance, pd, m.format, base | U::COLOR_ATTACHMENT),
                    can_create(&instance, pd, m.format, base | U::STORAGE),
                    false,
                )
            };
            let cs = can_create(&instance, pd, m.format, base | U::COLOR_ATTACHMENT | U::STORAGE);
            println!(
                "matrix\t{code:02X}/{role}\t{:?}\t{}\t{}\t{}\t{}\t{}",
                m.format, s as u8, c as u8, st as u8, d as u8, cs as u8
            );
            if mode == 0 && !c { fails.push((code, "color")); }
            if mode == 0 && !st { fails.push((code, "storage")); }
            if mode == 3 && !d { fails.push((code, "depth")); }
            if !s { fails.push((code, "sampled")); }
        }
    }
    println!("FAILS {fails:02x?}");
    unsafe { instance.destroy_instance(None) };
}
