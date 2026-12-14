//! Scene-target teardown at the engine's logical publication groups.
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_scene_registry::PACKED_SCENE;
use crate::startup_scene_registry::SCENE_ATTACHMENTS;
use crate::startup_scene_registry::SCENE_RW_MIPS;
use crate::startup_scene_registry::SCENE_STORAGE;
use crate::startup_scene_registry::SCENE_TARGETS;
use anyhow::{Context, Result, ensure};

// ELF publication cells, in native alias-before-root unpublish order.
static FULL_R8: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("g_retailSceneSecondR8UintWritableView"), sv_core::sym!("g_retailSceneSecondR8UintPrimary")]);
static RW_MIPS: std::sync::LazyLock<[usize; 3]> = std::sync::LazyLock::new(|| [sv_core::sym!("g_retailSceneWritableFloatMipZero"), sv_core::sym!("g_retailSceneWritableFloatMipOne"), sv_core::sym!("g_retailSceneWritableFloatMipBacking")]);
static BITFIELD: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("g_retailSceneTailBufferCompanion"), sv_core::sym!("g_retailSceneTailBuffer")]);
static DEPTH_ROOT: std::sync::LazyLock<[usize; 1]> = std::sync::LazyLock::new(|| [sv_core::sym!("TemporalReconstructionInputReference08")]);
static HALF: std::sync::LazyLock<[usize; 3]> = std::sync::LazyLock::new(|| [sv_core::sym!("ArenaAttachGlobal702"), sv_core::sym!("ArenaAttachGlobal703"), sv_core::sym!("ArenaAttachGlobal701")]);
// Writable companion, then primary record (stock retire order at 064E6D05).
static PACKED: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [sv_core::sym!("RetailPackedSceneColorWritableCompanion"), sv_core::sym!("RetailPackedSceneColorPrimary")]);

fn admitted<const N: usize>(actual: [usize; N], native: Option<[usize; N]>) -> Result<bool> {
    match native {
        None => {
            ensure!(
                actual == [0; N],
                "foreign scene release publication {actual:x?}"
            );
            Ok(false)
        }
        Some(native) => {
            ensure!(
                !native.contains(&0) && actual == native,
                "scene release publication mismatch: guest {actual:x?}, native {native:x?}"
            );
            Ok(true)
        }
    }
}

// Owner13: storage companion BF1A430 first, then sampled primary C042D08.
static REVEAL_SOURCE: std::sync::LazyLock<[usize; 2]> = std::sync::LazyLock::new(|| [
    sv_core::sym!("g_retailSceneFirstWritableFloatView"),
    sv_core::sym!("g_retailSceneFirstWritableFloatBacking"),
]);

/// Shared logical-withdrawal primitive. No strong-count/fence guess: the caller
/// drops only registry ownership; already encoded/submitted work retains its Arc.
/// `clear` runs only after exact validation, and while the registry lock is held.
fn unpublish_scene13<T>(
    owner: &mut Option<T>,
    actual: [usize; 2],
    publication: impl FnOnce(&T) -> [usize; 3],
    mut clear: impl FnMut(usize),
) -> Result<Option<T>> {
    let native = owner.as_ref().map(publication);
    if let Some(native) = native {
        ensure!(native[2] == 0, "scene13 unexpected extra alias");
    }
    if !admitted(actual, native.map(|p| [p[1], p[0]]))? {
        return Ok(None);
    }
    // 713E is the previous depth root, 719E writable, 71AA sampled primary.
    for cell in [DEPTH_ROOT[0], REVEAL_SOURCE[0], REVEAL_SOURCE[1]] {
        clear(cell);
    }
    Ok(owner.take())
}

struct Cells(*mut u8);
impl Cells {
    fn ptr(&self, elf: usize) -> *mut usize {
        // Exclusive scene teardown has been entered for this verified mapped image.
        unsafe { self.0.add(elf + 0x10000).cast() }
    }
    fn read<const N: usize>(&self, cells: [usize; N]) -> [usize; N] {
        cells.map(|cell| unsafe { self.ptr(cell).read_unaligned() })
    }
    fn clear(&self, cells: impl IntoIterator<Item = usize>) {
        for cell in cells {
            unsafe { self.ptr(cell).write_unaligned(0) };
        }
    }
}

fn retire(cells: Cells, site: u32) -> Result<bool> {
    match site {
        s if s == sv_core::sym!("SceneRetireCutsSite12") as u32 => {
            // ELF064E7137..71B1. Validate before mutating any cell. The first
            // skipped store (713E) is the PREVIOUS depth owner's BF1A428 clear:
            // preserve it before this group's writable-then-primary withdrawal.
            let mut owners = SCENE_TARGETS.lock().ok().context("scene target owners poisoned")?;
            let retired = unpublish_scene13(
                &mut owners[13], cells.read(*REVEAL_SOURCE), |o| o.publication,
                |cell| cells.clear([cell]),
            )?;
            let native = retired.is_some();
            // No Vulkan destruction under the registry lock. Outstanding leases
            // keep old views/image alive without keeping them acquirable.
            drop(owners);
            drop(retired);
            return Ok(native);
        }
        s if s == sv_core::sym!("ReadRetailSceneFullSizeTailGroupForRetirement") as u32 || s == sv_core::sym!("SceneRetireCutsAnchor9") as u32 => {
            let mut owners = SCENE_TARGETS
                .lock()
                .ok()
                .context("scene target owners poisoned")?;
            let (index, full) = if site == sv_core::sym!("ReadRetailSceneFullSizeTailGroupForRetirement") as u32 {
                (9, true)
            } else {
                (2, false)
            };
            let owner = &mut owners[index];
            // No draw/compute path currently acquires these Vulkan bindings.
            // Reject external leases rather than claiming they have completed.
            if let Some(record) = owner.as_ref() {
                ensure!(
                    std::sync::Arc::strong_count(&record.target) == 1,
                    "scene target still has an outstanding lease"
                );
            }
            if full {
                if !admitted(
                    cells.read(*FULL_R8),
                    owner.as_ref().map(|o| [o.publication[1], o.publication[0]]),
                )? {
                    return Ok(false);
                }
                cells.clear(*FULL_R8);
            } else {
                if !admitted(
                    cells.read(*HALF),
                    owner
                        .as_ref()
                        .map(|o| [o.publication[1], o.publication[2], o.publication[0]]),
                )? {
                    return Ok(false);
                }
                cells.clear(*HALF);
            }
            drop(owner.take());
        }
        s if s == sv_core::sym!("SceneRetireCutsAnchor13") as u32 => {
            // Packed tinted-shadow pair: companion then primary. Stock would hand
            // the native record to the engine allocator and virtual destructor.
            let mut owner = PACKED_SCENE
                .lock()
                .ok()
                .context("packed scene owner poisoned")?;
            if !admitted(
                cells.read(*PACKED),
                owner.as_ref().map(|o| [o.publication[1], o.publication[0]]),
            )? {
                return Ok(false);
            }
            // Recordings retain the target through `lookup_packed`; they keep the Vulkan
            // objects alive until their fence, so retirement does not wait for them.
            if let Some(published) = owner.take() {
                published.retire();
                cells.clear(*PACKED);
            }
        }
        s if s == sv_core::sym!("SceneRetireCutsAnchor3") as u32 => {
            let mut owner = SCENE_RW_MIPS
                .lock()
                .ok()
                .context("scene mip owner poisoned")?;
            let (root, tokens) = &mut *owner;
            ensure!(
                root.is_some() || *tokens == [0; 3],
                "stale scene mip tokens"
            );
            if !admitted(
                cells.read(*RW_MIPS),
                root.as_ref().map(|_| [tokens[1], tokens[2], tokens[0]]),
            )? {
                return Ok(false);
            }
            cells.clear(*RW_MIPS);
            *tokens = [0; 3];
            drop(root.take());
        }
        s if s == sv_core::sym!("ReadRetailSceneTailBufferCompanionForRetirement") as u32 => {
            let mut owner = SCENE_STORAGE
                .lock()
                .ok()
                .context("scene bitfield owner poisoned")?;
            if !admitted(
                cells.read(*BITFIELD),
                owner.as_ref().map(|o| [o.publication[1], o.publication[0]]),
            )? {
                return Ok(false);
            }
            cells.clear(*BITFIELD);
            drop(owner.take());
        }
        s if s == sv_core::sym!("SceneRetireCutsAnchor11") as u32 => {
            // r290: `[0BF1A428]` and its four alias cells hold stock texfamily records
            // (01BCA250 / 01BCA490 over the scene depth backing). The stock span releases
            // them (00C87990 backing reference, 003A4CA0 record free); the native scene
            // attachment 5 is keyed by the root record and dropped here by that key.
            let root = cells.read(*DEPTH_ROOT)[0];
            let mut owners = SCENE_ATTACHMENTS
                .lock()
                .ok()
                .context("scene attachment owners poisoned")?;
            let adopted = owners[5].as_ref().map(|owner| owner.target.binding().title);
            match adopted {
                Some(record) if record == root => drop(owners[5].take()),
                Some(record) => sv_core::startup_guard_log::observe_once(
                    "scene depth retire of an unadopted record", root as u64, || format!(
                        "SkylineVice scene retire 064E70D1: [0BF1A428] = {root:#x}, native scene attachment 5 keyed by {record:#x}; stock releases the cell")),
                None => {}
            }
            return Ok(false);
        }
        // r290: the alias group is stock records only; nothing native to release.
        s if s == sv_core::sym!("SceneRetireCutsAnchor7") as u32 => return Ok(false),
        _ => anyhow::bail!("unknown scene-retirement ELF site {site:#x}"),
    }
    Ok(true)
}

/// Returns 0 for the cold stock branch, 1 for matched native retirement,
/// and 2 for an ownership mismatch. Unknown tokens are never dereferenced.
///
/// # Safety
/// `image` is the PE base and the pinned stock scene teardown owns these cells
/// exclusively (startup/device quiescence excludes concurrent title stores).
/// Scene13 recordings retain acquisition leases through actual GPU completion;
/// logical withdrawal does not wait for them or claim completion. The device
/// must outlive all such leases. Other retirement groups keep their old rules.
pub unsafe fn retire_startup_scene_group(
    image: *mut u8,
    site: u32,
) -> u32 {
    effect_bridge_result("retire startup scene group", || {
        ensure!(!image.is_null(), "missing title image");
        Ok(u32::from(retire(Cells(image), site)?))
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene13_logical_unpublish_keeps_recording_lease_and_unrelated_owners() -> Result<()> {
        use std::sync::Arc;
        struct Model { publication: [usize; 3], keep: Arc<()> }
        let old = Arc::new(());
        let old_weak = Arc::downgrade(&old);
        let recording = Arc::clone(&old);
        let unrelated = Arc::new(());
        let mut owners: [Option<Model>; 27] = std::array::from_fn(|_| None);
        owners[12] = Some(Model { publication: [300, 400, 0], keep: unrelated.clone() });
        owners[13] = Some(Model { publication: [100, 200, 0], keep: old });
        let mut clear_order = Vec::new();
        // Failed admission cannot mutate the previous depth or either source cell.
        for actual in [[0, 0], [200, 0], [100, 200], [201, 100]] {
            assert!(unpublish_scene13(&mut owners[13], actual, |o| o.publication,
                |cell| clear_order.push(cell)).is_err());
            assert!(owners[13].is_some());
            assert!(clear_order.is_empty());
        }
        let retired = unpublish_scene13(&mut owners[13], [200, 100], |o| o.publication,
            |cell| clear_order.push(cell))?;
        assert_eq!(clear_order, [DEPTH_ROOT[0], REVEAL_SOURCE[0], REVEAL_SOURCE[1]]);
        assert!(owners[13].is_none());
        drop(retired);
        assert!(old_weak.upgrade().is_some(), "recording retains logically retired owner");
        assert_eq!(Arc::strong_count(&recording), 1);
        // Address-recycling model: replacement is a NEW Arc despite identical cells.
        let new = Arc::new(());
        owners[13] = Some(Model { publication: [100, 200, 0], keep: new.clone() });
        assert!(!Arc::ptr_eq(&recording, &owners[13].as_ref().unwrap().keep));
        assert!(Arc::ptr_eq(&new, &owners[13].as_ref().unwrap().keep));
        assert!(Arc::ptr_eq(&unrelated, &owners[12].as_ref().unwrap().keep));
        drop(recording); // Represents real completion in the lifetime model, NOT a GPU receipt.
        assert!(old_weak.upgrade().is_none());
        owners[13] = None;
        let mut touched = false;
        assert!(unpublish_scene13(&mut owners[13], [0, 0], |o| o.publication,
            |_| touched = true)?.is_none());
        assert!(!touched, "cold replay owns the original depth clear");
        assert!(unpublish_scene13(&mut owners[13], [200, 100], |o| o.publication,
            |_| touched = true).is_err());
        assert!(!touched);
        Ok(())
    }

    #[test]
    fn scene_retire_rejects_mixed_stale_or_foreign_slots() {
        assert!(!admitted([0, 0], None).unwrap());
        assert!(admitted([5, 6], Some([5, 6])).unwrap());
        for actual in [[0, 0], [5, 0], [6, 5], [7, 8]] {
            assert!(admitted(actual, Some([5, 6])).is_err());
        }
        assert!(admitted([5, 6], None).is_err());
        assert!(admitted([5, 0], Some([5, 0])).is_err());
    }

    /// r290: the reconstruction depth cells hold stock engine records. Anchor11 drops the native
    /// scene attachment 5 keyed by the record in `[0BF1A428]` and returns the stock branch (0);
    /// a foreign record is logged and stock still runs; Anchor7 (aliases) is always stock.
    /// GPU-free: the record attachment carries null handles and a unit lease.
    #[test]
    fn scene_depth_records_retire_through_stock() {
        use crate::startup_scene_registry::PublishedSceneAttachment;
        use ash::vk;
        use sv_vkcore::startup_targets::{RecordSceneAttachment, SceneAttachment, StartupClear};
        use sv_vkcore::vk_targets::AttachmentSpec;
        let mut pe = vec![0u8; 0x0d71_0000];
        let image = pe.as_mut_ptr();
        let root = *DEPTH_ROOT;
        let anchor11 = sv_core::sym!("SceneRetireCutsAnchor11") as u32;
        let anchor7 = sv_core::sym!("SceneRetireCutsAnchor7") as u32;
        let lease = std::sync::Arc::new(());
        let adopt = |record: usize| {
            let spec = AttachmentSpec {
                extent: vk::Extent2D { width: 1280, height: 720 },
                format: vk::Format::D32_SFLOAT_S8_UINT,
                usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                samples: vk::SampleCountFlags::TYPE_1,
                range: vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL)
                    .level_count(1)
                    .layer_count(1),
                clear: StartupClear::Depth(0.0),
            };
            let target = SceneAttachment::from_record(RecordSceneAttachment {
                record,
                image: vk::Image::null(),
                view: vk::ImageView::null(),
                sample_view: vk::ImageView::null(),
                spec,
                keep: lease.clone(),
            });
            SCENE_ATTACHMENTS.lock().unwrap()[5] = Some(PublishedSceneAttachment::new(1, [0; 14], target));
        };
        let publish = |value: usize| unsafe { Cells(image).ptr(root[0]).write_unaligned(value) };
        let bridge = |elf| unsafe { retire_startup_scene_group(image, elf) };

        // Matching record: native state dropped by key, stock releases the engine record.
        adopt(0x7000_1000);
        publish(0x7000_1000);
        assert_eq!(bridge(anchor11), 0);
        assert!(SCENE_ATTACHMENTS.lock().unwrap()[5].is_none());
        assert_eq!(std::sync::Arc::strong_count(&lease), 1);
        // The cell is the stock span's to clear (064E713E), not the bridge's.
        assert_eq!(Cells(image).read(*DEPTH_ROOT), [0x7000_1000]);
        // Aliases: stock records, stock release.
        assert_eq!(bridge(anchor7), 0);
        // Foreign record: logged once, stock continues, the native owner is kept.
        adopt(0x7000_2000);
        publish(0x7000_3000);
        assert_eq!(bridge(anchor11), 0);
        assert!(SCENE_ATTACHMENTS.lock().unwrap()[5].is_some());
        // Cold (no native owner, null cell): stock.
        SCENE_ATTACHMENTS.lock().unwrap()[5] = None;
        publish(0);
        assert_eq!(bridge(anchor11), 0);
        assert_eq!(bridge(anchor7), 0);
    }

    #[test]
    fn scene_retire_rtx_5080() -> Result<()> {
        use sv_vkcore::startup_scene_mips::{SceneMipChain, SceneMipShape};
        use crate::startup_scene_registry::{PublishedSceneStorage, PublishedSceneTarget};
        use sv_vkcore::startup_targets::{SceneTargetBatch, StartupClear, TitleAttachmentDesc};
        use sv_vkcore::vk_buffers::OwnedBuffer;
        use ash::vk;
        use std::{ffi::CStr, ptr, sync::Arc};

        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?
        };
        let physical = unsafe { instance.enumerate_physical_devices()? };
        let (physical, name) = physical
            .into_iter()
            .find_map(|p| {
                let properties = unsafe { instance.get_physical_device_properties(p) };
                let name = unsafe { CStr::from_ptr(properties.device_name.as_ptr()) }
                    .to_string_lossy()
                    .into_owned();
                name.contains("RTX 5080").then_some((p, name))
            })
            .context("RTX 5080 not found")?;
        let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            .iter()
            .position(|q| q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .context("no graphics queue")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let device = unsafe {
            instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                None,
            )?
        };
        let mut pe = vec![0u8; 0x0d71_0000];
        let image = pe.as_mut_ptr();
        let publish = |cells: &[usize], tokens: &[usize]| {
            assert_eq!(cells.len(), tokens.len());
            for (&cell, &token) in cells.iter().zip(tokens) {
                unsafe { Cells(image).ptr(cell).write_unaligned(token) };
            }
        };
        let bridge = |elf| unsafe { retire_startup_scene_group(image, elf) };
        let extent = vk::Extent2D {
            width: 32,
            height: 24,
        };
        let recipe = TitleAttachmentDesc {
            extent,
            layers: 1,
            kind: 1,
            format: 0x3d,
            layout_request: 0xff,
            sample_mode: 0,
            mip_levels: 1,
            options: 0,
            option_byte: 0,
            usage_flags: 0xa8,
            clear: StartupClear::Color([0.0; 4]),
        };
        for (index, site, desc) in [
            (9, sv_core::sym!("ReadRetailSceneFullSizeTailGroupForRetirement") as u32, recipe),
            (
                2,
                sv_core::sym!("SceneRetireCutsAnchor9") as u32,
                TitleAttachmentDesc {
                    format: 0x2a,
                    usage_flags: 0x88,
                    ..recipe
                },
            ),
        ] {
            let batch = Arc::new(unsafe {
                SceneTargetBatch::create(&instance, physical, &device, &[desc])?
            });
            let target = &batch.targets()[0];
            let tokens = [
                target.primary().title,
                target.companion().title,
                target
                    .sampled_companion()
                    .map_or(0, |v| v.title),
            ];
            let weak = Arc::downgrade(&batch);
            let lease = Arc::clone(&batch);
            SCENE_TARGETS.lock().unwrap()[index] = Some(Box::new(PublishedSceneTarget::new(
                1, ([0; 14], 0, [0; 4], 0), tokens, batch,
            )?));
            if index == 9 {
                publish(&*FULL_R8, &[tokens[1], tokens[0]]);
            } else {
                publish(&*HALF, &[tokens[1], tokens[2], tokens[0]]);
            }
            assert_eq!(bridge(site), 2);
            drop(lease);
            assert_eq!(bridge(site), 1);
            assert_eq!(bridge(site), 0);
            assert!(weak.upgrade().is_none());
        }
        {
            use crate::startup_scene_registry::acquire_writable_scene_mip;
            let mut mip = SCENE_RW_MIPS.lock().unwrap();
            let chain = unsafe {
                SceneMipChain::get_or_create_writable(
                    &mut mip.0,
                    &instance,
                    physical,
                    &device,
                    1,
                    SceneMipShape {
                        extent,
                        format: vk::Format::R32_SFLOAT,
                        levels: 2,
                    },
                )?
            };
            let tokens = [
                ptr::from_ref(chain.sampled_chain()).addr(),
                ptr::from_ref(&chain.storage_mips()[0]).addr(),
                ptr::from_ref(&chain.storage_mips()[1]).addr(),
            ];
            let shape = chain.shape();
            let repeat = |owner: &mut Option<Arc<SceneMipChain>>, generation, recipe| unsafe {
                SceneMipChain::get_or_create_writable(
                    owner, &instance, physical, &device, generation, recipe,
                )?.writable_publication()
            };
            assert_eq!(repeat(&mut mip.0, 1, shape)?, tokens);
            assert!(repeat(&mut mip.0, 2, shape).is_err());
            let mut changed = shape;
            changed.extent.width += 1;
            assert!(repeat(&mut mip.0, 1, changed).is_err());
            mip.1 = tokens;
            mip.1.swap(1, 2);
            drop(mip);
            assert!(acquire_writable_scene_mip(tokens[1]).is_err());
            SCENE_RW_MIPS.lock().unwrap().1 = tokens;
            assert!(acquire_writable_scene_mip(tokens[0])?.is_none());
            assert!(acquire_writable_scene_mip(0)?.is_none());
            let (lease, level) = acquire_writable_scene_mip(tokens[1])?.context("missing mip zero")?;
            assert_eq!(level, 0);
            let (second, level) = acquire_writable_scene_mip(tokens[2])?.context("missing mip one")?;
            assert_eq!(level, 1);
            assert!(Arc::ptr_eq(&lease, &second));
            let weak = Arc::downgrade(&lease);
            drop(second);
            publish(&*RW_MIPS, &[tokens[2], tokens[1], tokens[0]]);
            assert_eq!(bridge(sv_core::sym!("SceneRetireCutsAnchor3") as u32), 2);
            publish(&*RW_MIPS, &[tokens[1], tokens[2], tokens[0]]);
            assert_eq!(bridge(sv_core::sym!("SceneRetireCutsAnchor3") as u32), 1);
            assert_eq!(bridge(sv_core::sym!("SceneRetireCutsAnchor3") as u32), 0);
            assert!(acquire_writable_scene_mip(tokens[1])?.is_none());
            assert!(acquire_writable_scene_mip(tokens[2])?.is_none());
            assert_eq!(lease.writable_publication()?, tokens);
            drop(lease);
            assert!(weak.upgrade().is_none());
        }
        {
            let props = unsafe { instance.get_physical_device_memory_properties(physical) };
            let buffer = unsafe {
                OwnedBuffer::allocate(
                    &device,
                    &props,
                    256,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )?
            };
            let binding = vk::DescriptorBufferInfo::default()
                .buffer(buffer.handle())
                .range(256);
            let mut store = SCENE_STORAGE.lock().unwrap();
            let owner = store.insert(PublishedSceneStorage {
                generation: 1,
                count: 64,
                _buffer: Arc::new(buffer),
                binding,
                publication: [0; 2],
            });
            owner.publication = [
                ptr::from_ref(&owner._buffer).addr(),
                ptr::from_ref(&owner.binding).addr(),
            ];
            publish(&*BITFIELD, &[owner.publication[1], owner.publication[0]]);
            drop(store);
            assert_eq!(bridge(sv_core::sym!("ReadRetailSceneTailBufferCompanionForRetirement") as u32), 1);
            assert_eq!(bridge(sv_core::sym!("ReadRetailSceneTailBufferCompanionForRetirement") as u32), 0);
        }
        // Scene13 exercises the actual registry API over real images. No dispatch
        // or content receipt is invented: this is allocation/publication lifetime.
        {
            use crate::startup_scene_registry::{acquire_scene13_source, validate_scene13_source};
            use std::num::NonZeroU64;
            let generation = NonZeroU64::new(1).unwrap();
            let desc = TitleAttachmentDesc { format: 0x29, usage_flags: 0x88,
                option_byte: 0x10, ..recipe };
            let mut fields = [0u8; 14];
            fields[0..2].copy_from_slice(&(extent.width as u16).to_le_bytes());
            fields[2..4].copy_from_slice(&(extent.height as u16).to_le_bytes());
            fields[4..14].copy_from_slice(&[1, 0, 1, 0x29, 0xff, 0, 1, 0, 0, 0x10]);
            let create = || -> Result<_> {
                let batch = Arc::new(unsafe { SceneTargetBatch::create(&instance, physical, &device, &[desc])? });
                let target = &batch.targets()[0];
                let tokens = [target.primary().title, target.companion().title, 0];
                Ok(Box::new(PublishedSceneTarget::new(1, (fields, 0x88, [0; 4], 0), tokens, batch)?))
            };
            let owner = create()?;
            publish(&*REVEAL_SOURCE, &[owner.publication[1], owner.publication[0]]);
            let weak = Arc::downgrade(&owner.target);
            SCENE_TARGETS.lock().unwrap()[13] = Some(owner);
            let source = acquire_scene13_source(generation)?;
            let id = source.identity();
            let second = acquire_scene13_source(generation)?;
            assert_ne!(id.source_selection_publication, second.identity().source_selection_publication);
            assert_eq!(id.resource_publication, second.identity().resource_publication);
            drop(second);
            validate_scene13_source(&source, id)?;
            assert!(acquire_scene13_source(NonZeroU64::new(2).unwrap()).is_err());
            assert_eq!(source.primary().effective_usage, vk::ImageUsageFlags::SAMPLED);
            assert_eq!(source.storage().effective_usage, vk::ImageUsageFlags::STORAGE);
            assert_eq!(source.primary().image, source.storage().image);
            let recording = source.lease();
            assert!(Arc::ptr_eq(&recording, &weak.upgrade().unwrap()));
            publish(&*DEPTH_ROOT, &[0x1234]);
            // No mutation on mismatched alias, including the previous depth clear.
            publish(&*REVEAL_SOURCE, &[0, id.primary_token]);
            let site = sv_core::sym!("SceneRetireCutsSite12") as u32;
            assert_eq!(bridge(site), 2);
            assert_eq!(Cells(image).read(*DEPTH_ROOT), [0x1234]);
            publish(&*REVEAL_SOURCE, &[id.storage_token, id.primary_token]);
            assert_eq!(bridge(site), 1); // Must not refuse outstanding recording/source leases.
            assert_eq!(Cells(image).read(*DEPTH_ROOT), [0]);
            assert_eq!(Cells(image).read(*REVEAL_SOURCE), [0, 0]);
            assert!(SCENE_TARGETS.lock().unwrap()[13].is_none());
            assert!(acquire_scene13_source(generation).is_err());
            assert!(validate_scene13_source(&source, id).is_err());
            assert!(weak.upgrade().is_some());
            // A fresh creation is a separate image while the old recording lives.
            let replacement = create()?;
            let replacement_id = replacement.resource_publication();
            assert_ne!(replacement_id, id.resource_publication);
            publish(&*REVEAL_SOURCE, &[replacement.publication[1], replacement.publication[0]]);
            SCENE_TARGETS.lock().unwrap()[13] = Some(replacement);
            let new_source = acquire_scene13_source(generation)?;
            assert_ne!(source.primary().image, new_source.primary().image);
            assert_eq!(new_source.identity().resource_publication, replacement_id);
            assert!(validate_scene13_source(&source, id).is_err());
            validate_scene13_source(&new_source, new_source.identity())?;
            drop(source);
            assert!(weak.upgrade().is_some(), "recording alone retains the old allocation");
            drop(recording); // Fixture lease release; not an actual submitted completion witness.
            assert!(weak.upgrade().is_none());
            assert_eq!(bridge(site), 1);
            drop(new_source);
            assert_eq!(bridge(site), 0);
        }
        unsafe {
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        eprintln!(
            "{name}: released both target groups, two-mip chain, bitfield and scene13"
        );
        Ok(())
    }
}
