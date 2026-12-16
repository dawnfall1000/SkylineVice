//! Reader-choke arm for the packed tinted-shadow scene target (ELF `0BF1A400` / `0BF1A408`).
//!
//! The title keeps three CPU engine objects for this target (`PackedSceneRecord` primary,
//! the inline sampled view at `backing+0x28`, the writable companion; see
//! `sv-frame::startup_scene_registry`). Stock consumers copy these pointers into the
//! console tables (colour-target table `ctx+0x124D0`, sampled/storage slot tables
//! `ctx+0x40` / `ctx+0x39C0`) and later read the console words behind them. The native
//! resource is keyed by the object's address, so this arm answers the shared choke
//! (`startup_reader_chokes::probe`) from identity alone, before any guest memory is read:
//!
//! * primary + body read (SELECT / RT-EMIT / current_targets): colour attachment on the
//!   shared A1R5G5B5 backing, with the engine's creation clear when the backing flags ask;
//! * sampled view + descriptor read (the `931DF9` sampled slot, COPY through `backing+0x28`):
//!   sampled image on the same view;
//! * companion + descriptor read (the `92FE51` / `9304D9` storage slot): the R16_UINT
//!   writable view of the same image;
//! * anything else about a packed object (primary read as a descriptor, a table entry for a
//!   retired scene) is an error, never stock: stock would read zero console words.

use crate::startup_reader_chokes::{Field, ImageRole, Lease, NativeBinding};
use crate::startup_scene_registry::{PackedLookup, PackedPart, lookup_packed};
use anyhow::{Result, bail};
use ash::vk;
use sv_vkcore::startup_targets::StartupClear;

/// `None` = not a packed scene object (continue with the other owners).
pub(crate) fn resolve(record: usize, field: Field) -> Result<Option<NativeBinding>> {
    let lease = match lookup_packed(record)? {
        PackedLookup::Unknown => return Ok(None),
        PackedLookup::Retired => bail!("retired packed scene identity {record:#x} reached a reader"),
        PackedLookup::Live(lease) => lease,
    };
    let target = &lease.target;
    let primary = target.primary();
    let range = primary.range;
    let extent = vk::Extent3D { width: primary.extent.width, height: primary.extent.height, depth: 1 };
    let usage = target.image_usage();
    let (role, view, format, clear) = match (lease.part, field) {
        (PackedPart::Primary, Field::Body) => {
            let clear = match primary.clear {
                StartupClear::Color(value) if lease.flags & 0x60 != 0 => Some(value),
                _ => None,
            };
            (ImageRole::Color, *primary.view, primary.format, clear)
        }
        (PackedPart::Sampled, Field::Descriptor) => (ImageRole::Sampled, *primary.view, primary.format, None),
        (PackedPart::Companion, Field::Descriptor) => {
            (ImageRole::Sampled, *target.storage_identity(), target.storage_format(), None)
        }
        (part, _) => bail!("packed scene {part:?} {record:#x} read through the wrong field"),
    };
    let owner: &'static str = "packed-scene";
    Ok(Some(NativeBinding::Image {
        owner, dimensions: (range.level_count, range.layer_count),
        role,
        image: *primary.image,
        view,
        format,
        extent,
        usage,
        range,
        clear,
        lease: target.clone() as Lease,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_reader_chokes as chokes;
    use crate::startup_scene_registry::{PACKED_SCENE, PackedVtables, PublishedPackedScene};
    use sv_vkcore::startup_targets::{PackedSceneTarget, StartupClear, TitleAttachmentDesc};

    const IMAGE: usize = 0x7000_0000;

    fn put<T: Copy>(buffer: &mut [u8], offset: usize, value: T) {
        unsafe { buffer.as_mut_ptr().add(offset).cast::<T>().write_unaligned(value) };
    }

    /// Fixture for every choke consumer of the colour-target table cache that was walked:
    /// the table entry (`ctx+0x124D0+8*slot`, count `ctx+0x1251C`) is the primary record;
    /// SELECT/RT-EMIT/current_targets resolve it through the shared probe by identity.
    #[test]
    fn packed_scene_resolves_through_the_shared_choke_rtx() -> Result<()> {
        use std::ffi::CStr;
        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
        let instance =
            unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)? };
        let devices = unsafe { instance.enumerate_physical_devices()? };
        let physical = *devices
            .iter()
            .find(|p| {
                let props = unsafe { instance.get_physical_device_properties(**p) };
                unsafe { CStr::from_ptr(props.device_name.as_ptr()) }.to_string_lossy().contains("RTX 5080")
            })
            .or(devices.first())
            .ok_or_else(|| anyhow::anyhow!("no Vulkan device"))?;
        let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            .iter()
            .position(|q| q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .ok_or_else(|| anyhow::anyhow!("no graphics queue"))? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
        let device = unsafe {
            instance.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queues), None)?
        };

        let mut fields = [0u8; 14];
        fields[0..2].copy_from_slice(&2560u16.to_le_bytes());
        fields[2..4].copy_from_slice(&1440u16.to_le_bytes());
        fields[4..6].copy_from_slice(&1u16.to_le_bytes());
        fields[6..10].copy_from_slice(&0x00ff_5601u32.to_le_bytes());
        fields[10] = 1;
        let description = TitleAttachmentDesc {
            extent: vk::Extent2D { width: 2560, height: 1440 },
            layers: 1,
            kind: fields[6],
            format: fields[7],
            layout_request: fields[8],
            sample_mode: fields[9],
            mip_levels: fields[10],
            options: 0,
            option_byte: 0,
            usage_flags: 0xa8,
            clear: StartupClear::Color([1.0; 4]),
        };
        let target = unsafe { PackedSceneTarget::create(&instance, physical, &device, description)? };
        let inputs = (fields, 0xa8, [1.0f32; 4].map(f32::to_bits), 0);
        let vtables = PackedVtables::from_image(IMAGE);
        let published = PublishedPackedScene::new(1, inputs, target, &vtables);
        let (primary, companion) = (published.publication[0], published.publication[1]);
        let sampled = published.backing.sampled_view_address();
        let backing = published.backing.address();
        *PACKED_SCENE.lock().unwrap() = Some(published);
        crate::startup_sched_reader_hooks::register();

        // MV-14 B492 must select the sampled view, even though its R16_UINT
        // companion passes through the same shared descriptor resolver.
        use crate::native_mainview::packed_sample;
        let tiled = packed_sample(primary, backing, sampled)?;
        assert!(packed_sample(primary, backing, companion).is_err());
        assert!(packed_sample(companion, backing, sampled).is_err());
        assert!(packed_sample(primary, backing + 8, sampled).is_err());

        // Identity arms.
        let color = resolve(primary, Field::Body)?.expect("primary resolves");
        let NativeBinding::Image { role, format, extent, usage, clear, .. } = &color else { panic!() };
        assert_eq!(*role, ImageRole::Color);
        assert_eq!(*format, vk::Format::A1R5G5B5_UNORM_PACK16);
        assert_eq!((extent.width, extent.height), (2560, 1440));
        assert!(usage.contains(vk::ImageUsageFlags::TRANSFER_DST), "creation clear needs TRANSFER_DST");
        assert_eq!(*clear, Some([1.0; 4]));
        assert!(resolve(primary, Field::Descriptor).is_err(), "primary is not a descriptor slot value");
        let NativeBinding::Image { role, format, clear, .. } =
            resolve(sampled, Field::Descriptor)?.expect("sampled view resolves")
        else {
            panic!()
        };
        assert_eq!((role, format, clear), (ImageRole::Sampled, vk::Format::A1R5G5B5_UNORM_PACK16, None));
        assert!(resolve(sampled, Field::Body).is_err());
        let NativeBinding::Image { role, format, view, usage, .. } =
            resolve(companion, Field::Descriptor)?.expect("companion resolves")
        else {
            panic!()
        };
        assert_eq!((role, format), (ImageRole::Sampled, vk::Format::R16_UINT));
        assert!(usage.contains(vk::ImageUsageFlags::STORAGE));
        {
            let owner = PACKED_SCENE.lock().unwrap();
            assert_eq!(view, *owner.as_ref().unwrap().target.storage_identity());
        }
        assert!(resolve(primary + 1, Field::Body)?.is_none());

        // The shared choke, through the registered early resolver.
        assert!(chokes::resolve_attachment(IMAGE, primary).is_some());
        assert!(chokes::resolve_binding(IMAGE, companion)?.is_some());
        assert!(chokes::resolve_binding(IMAGE, sampled)?.is_some());
        let mut ctx = vec![0u8; 0x12600];
        put(&mut ctx, 0x124d0 + 8, primary); // 644E7A5: second attachment
        put(&mut ctx, 0x1251c, 2u32);
        let targets = unsafe { chokes::current_targets(IMAGE, ctx.as_ptr().addr()) }?;
        assert!(targets.color[0].is_none() && targets.color[1].as_ref().is_some_and(|(v, _)| *v == primary));
        // RT-EMIT (12A4D5) takes the native arm: no console register list is emitted.
        let status = unsafe {
            chokes::emit_target(IMAGE, chokes::SITE_RT_COLOR, primary, 1, ctx.as_ptr().addr())
        }?;
        assert_eq!(status, chokes::NATIVE);

        // Retirement with leases outstanding (the table state above, `color`): the Vulkan
        // objects stay alive through them, and the stale identity is an error, not stock.
        let published = PACKED_SCENE.lock().unwrap().take().unwrap();
        published.retire();
        assert!(resolve(primary, Field::Body).is_err());
        assert!(chokes::resolve_attachment(IMAGE, primary).is_none());
        chokes::retire_image(IMAGE)?;
        assert!(packed_sample(primary, backing, sampled).is_err());
        assert!(matches!((&tiled, &color), (
            NativeBinding::Image { image, view, lease, .. },
            NativeBinding::Image { image: other, view: rt, lease: held, .. }
        ) if image == other && view == rt && std::sync::Arc::ptr_eq(lease, held)));
        drop((color, targets, tiled));
        unsafe {
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        Ok(())
    }
}
