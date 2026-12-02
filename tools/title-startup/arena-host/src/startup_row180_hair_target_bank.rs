//! Detached Vulkan owner for retail ELF 040B98F0, hair mode 1 only.
//!
//! Evidence: docs/ps5-row180-hair-resource-tails.md §A and the stock PE
//! instructions at ELF 040B9925–040B9C62. Not an installer or guest ABI.
//! This bank has no GPU-facing accessor: creation does not establish a clear,
//! first access, descriptor namespace, transient reuse, or a last-use receipt.

use super::{AttachmentSpec, OwnedAttachment, OwnedImageView, StartupClear};
use crate::startup_font_atlas::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

pub(crate) const INITIAL_CALL: u32 = 0x0647_e376;
pub(crate) const RECREATE_CALL: u32 = 0x0647_e963;
const SHELL_RVA: usize = 0x0bef_ffe8 + 0x10000;
pub(crate) const GUEST_SLOTS: [u8; 13] = [
    0x00, 0x08, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38, 0x40, 0x48, 0x50, 0x58, 0x60,
];

#[derive(Clone, Copy)]
struct ImagePlan {
    root: u8,
    alias: Option<u8>,
    extent: [u16; 2],
    engine_format: u8,
    option: u8,
    flags: u8,
    key: u32,
}

impl ImagePlan {
    fn spec(self) -> AttachmentSpec {
        let (format, clear) = if self.engine_format == 0x11 {
            (vk::Format::R32G32_UINT, StartupClear::UintColor([0; 4]))
        } else {
            (vk::Format::R8_UNORM, StartupClear::Color([0.0; 4]))
        };
        let mut usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT;
        if self.flags == 0xa8 {
            usage |= vk::ImageUsageFlags::STORAGE;
        }
        AttachmentSpec {
            extent: vk::Extent2D {
                width: u32::from(self.extent[0]),
                height: u32::from(self.extent[1]),
            },
            format,
            usage,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            clear,
        }
    }
}

#[derive(Clone, Copy)]
struct BufferPlan {
    root: u8,
    alias: u8,
    elements: u32,
    tag: u8,
    flags: u8,
    // None denotes the fixed kind-1 factory; the keyed factory has no kind argument here.
    key: Option<u32>,
}

impl BufferPlan {
    fn bytes(self) -> vk::DeviceSize {
        u64::from(self.elements) * 4
    }
}

struct BankPlan {
    images: [ImagePlan; 3],
    buffers: [BufferPlan; 4],
}

impl BankPlan {
    fn new(width: u32, height: u32) -> Result<Self> {
        // Stock shifts are logical and both IMULs keep the low dword. Only
        // texture descriptors truncate to u16; the buffer recipes use the dwords.
        let tw = width.wrapping_add(15) >> 4;
        let th = height.wrapping_add(15) >> 4;
        let large = [width as u16, height as u16];
        let tiles = [tw as u16, th as u16];
        let segments = (width.wrapping_mul(2).wrapping_add(6) & !7)
            .wrapping_mul(height.wrapping_add(7) >> 3)
            .wrapping_add(8);
        let tile_elements = tw.wrapping_mul(th);
        ensure!(
            !large.contains(&0) && !tiles.contains(&0) && segments != 0 && tile_elements != 0,
            "zero dimension/range in row 180 hair targets: {width}x{height}"
        );
        // The keyed factory also does count × stride in a dword (0386BF0F).
        // Refuse a wrapped byte range rather than allocate a different range.
        ensure!(
            segments.checked_mul(4).is_some() && tile_elements.checked_mul(4).is_some(),
            "row 180 hair buffer byte range overflows the stock dword"
        );
        let large_key = 0x002c_0020;
        let tile_key = 0x0094_0020;
        Ok(Self {
            images: [
                ImagePlan {
                    root: 0x00,
                    alias: Some(0x08),
                    extent: large,
                    engine_format: 0x11,
                    option: 0x13,
                    flags: 0xa8,
                    key: large_key,
                },
                ImagePlan {
                    root: 0x30,
                    alias: Some(0x38),
                    extent: tiles,
                    engine_format: 0x3d,
                    option: 0x13,
                    flags: 0xa8,
                    key: tile_key,
                },
                ImagePlan {
                    root: 0x40,
                    alias: None,
                    extent: tiles,
                    engine_format: 0x3d,
                    option: 0x03,
                    flags: 0x28,
                    key: tile_key,
                },
            ],
            buffers: [
                BufferPlan {
                    root: 0x10,
                    alias: 0x18,
                    elements: segments,
                    tag: 0x2d,
                    flags: 0x88,
                    key: Some(large_key),
                },
                BufferPlan {
                    root: 0x20,
                    alias: 0x28,
                    elements: 64,
                    tag: 0x27,
                    flags: 0x90,
                    key: None,
                },
                BufferPlan {
                    root: 0x48,
                    alias: 0x50,
                    elements: tile_elements,
                    tag: 0x2d,
                    flags: 0x88,
                    key: Some(tile_key),
                },
                BufferPlan {
                    root: 0x58,
                    alias: 0x60,
                    elements: 8,
                    tag: 0x27,
                    flags: 0x90,
                    key: None,
                },
            ],
        })
    }
}

struct ImageTarget {
    // Explicit alias drops before the image's inline view and backing.
    alias: Option<OwnedImageView>,
    root: OwnedAttachment,
    plan: ImagePlan,
}

struct BufferAlias {
    // Full raw view {0, UINT_MAX, 0}, resolved to a byte range of this pair's
    // backing. It is not a typed VkBufferView or a second buffer allocation.
    request: [u32; 3],
    bytes: vk::DeviceSize,
}

struct BufferTarget {
    alias: BufferAlias,
    root: OwnedBuffer,
    plan: BufferPlan,
}

struct HairTargetBank {
    // Stock construction order. No slot is visible until all succeed.
    full: ImageTarget,
    segments: BufferTarget,
    fixed64: BufferTarget,
    tiled: ImageTarget,
    tiled_separate: ImageTarget,
    tile_records: BufferTarget,
    fixed8: BufferTarget,
}

impl HairTargetBank {
    /// # Safety
    /// `physical` belongs to `instance`; `device` was created for it and must
    /// outlive the returned allocation. Allocates only, and records no work.
    unsafe fn allocate(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        plan: BankPlan,
    ) -> Result<Self> {
        // SAFETY: handles are paired and live by the caller's contract.
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let image = |plan: ImagePlan| -> Result<_> {
            let root = unsafe {
                OwnedAttachment::create_with_view_usage(
                    instance,
                    physical,
                    device,
                    plan.spec(),
                    vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT,
                )
            }
            .with_context(|| format!("allocate hair image +{:02x}", plan.root))?;
            // Same-image, one-subresource identity view; neither engine format
            // is on the backing-format override list. The stock alias begins
            // {2,0,15,0}, then 0xFFF and a zero tail.
            let alias = plan
                .alias
                .map(|slot| {
                    unsafe { OwnedImageView::create(&root, vk::ImageUsageFlags::STORAGE) }
                        .with_context(|| format!("allocate hair image alias +{slot:02x}"))
                })
                .transpose()?;
            Ok(ImageTarget { alias, root, plan })
        };
        let buffer = |plan: BufferPlan| -> Result<_> {
            let bytes = plan.bytes();
            // Allocation capability only, not a binding or proof that the
            // selected pass can use a storage-buffer descriptor. No seed data.
            let root = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    bytes,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )
            }
            .with_context(|| format!("allocate hair buffer +{:02x}", plan.root))?;
            let alias = BufferAlias {
                request: [0, u32::MAX, 0],
                bytes,
            };
            Ok(BufferTarget { alias, root, plan })
        };
        let [full, tiled, tiled_separate] = plan.images;
        let [segments, fixed64, tile_records, fixed8] = plan.buffers;
        Ok(Self {
            full: image(full)?,
            segments: buffer(segments)?,
            fixed64: buffer(fixed64)?,
            tiled: image(tiled)?,
            tiled_separate: image(tiled_separate)?,
            tile_records: buffer(tile_records)?,
            fixed8: buffer(fixed8)?,
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) struct HairTargetCall {
    pub(crate) site: u32,
    pub(crate) image_base: usize,
    pub(crate) shell: usize,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) ordinals: [u32; 3],
    pub(crate) mode: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HairTargetDisposition {
    Stock,
    // Native metadata mirrors shell +7C, but there are no guest root/alias
    // publications. This is not permission to rejoin an unguarded consumer.
    Native { mode: u8 },
}

/// Embed in the Vulkan device owner; drop before destroying that device.
/// No guest objects, frame recording or native recreation are exposed here.
#[derive(Default)]
pub(crate) struct HairTargetBankOwner {
    native: Option<(usize, HairTargetBank)>,
}

impl HairTargetBankOwner {
    /// # Safety
    /// The Vulkan handles must be paired and remain live until this owner is
    /// dropped. The caller serializes the 13-cell snapshot with guest writes.
    /// Until all readers are lowered, guard every stock read/retirement of
    /// the hair shell (not just known direct RIP references), or leave stock
    /// startup unchanged. `Err` at an admitted cut must stop, not fall back.
    pub(crate) unsafe fn prepare(
        &mut self,
        call: HairTargetCall,
        guest_slots: [usize; GUEST_SLOTS.len()],
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
    ) -> Result<HairTargetDisposition> {
        self.prepare_with(call, guest_slots, |plan| unsafe {
            HairTargetBank::allocate(instance, physical, device, plan)
        })
    }

    fn prepare_with(
        &mut self,
        call: HairTargetCall,
        guest_slots: [usize; GUEST_SLOTS.len()],
        allocate: impl FnOnce(BankPlan) -> Result<HairTargetBank>,
    ) -> Result<HairTargetDisposition> {
        if !matches!(call.site, INITIAL_CALL | RECREATE_CALL) {
            self.guard_stock_access(call.shell, call.site)?;
            return Ok(HairTargetDisposition::Stock); // Includes the mode-0 mirror wrapper.
        }
        ensure!(
            call.image_base != 0 && call.image_base.checked_add(SHELL_RVA) == Some(call.shell),
            "row 180 hair target shell mismatch"
        );
        ensure!(
            call.mode == 1 && call.ordinals == [0x20, 0x2c, 0x94],
            "row 180 hair target recipe mismatch"
        );
        if call.site == RECREATE_CALL || self.native.is_some() {
            bail!(
                "row 180 hair target recreation is not lowered at {:08X}",
                call.site
            );
        }
        if guest_slots.iter().any(|&slot| slot != 0) {
            // Never replace a stock allocation or try to retire one here.
            return Ok(HairTargetDisposition::Stock);
        }
        let bank = allocate(BankPlan::new(call.width, call.height)?)?;
        self.native = Some((call.shell, bank));
        Ok(HairTargetDisposition::Native { mode: call.mode })
    }

    /// Guard stock first use before any slot or mode load, including the
    /// attachment path 011EA2A0, dispatch 030F5C43, and teardown 0647E4A0.
    /// The caller still needs full reader coverage before installing the cut.
    pub(crate) fn guard_stock_access(&self, shell: usize, site: u32) -> Result<()> {
        if let Some((owned_shell, _)) = &self.native {
            ensure!(
                *owned_shell != shell,
                "stock access to guarded row 180 hair target bank at {site:08X}"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn initial_call() -> HairTargetCall {
        let image_base = 0x003f_0000;
        HairTargetCall {
            site: INITIAL_CALL,
            image_base,
            shell: image_base + SHELL_RVA,
            width: 1921,
            height: 1081,
            ordinals: [0x20, 0x2c, 0x94],
            mode: 1,
        }
    }

    #[test]
    fn mode_one_uses_unrounded_input_and_stock_dword_arithmetic() {
        let plan = BankPlan::new(1921, 1081).unwrap();
        assert_eq!(
            plan.images.map(|image| image.extent),
            [[1921, 1081], [121, 68], [121, 68]]
        );
        assert_eq!(
            plan.buffers.map(|buffer| buffer.bytes()),
            [2_093_344, 256, 32_912, 32]
        );
        assert_eq!(
            plan.images
                .map(|image| (image.root, image.alias, image.key)),
            [
                (0, Some(8), 0x002c_0020),
                (0x30, Some(0x38), 0x0094_0020),
                (0x40, None, 0x0094_0020)
            ]
        );
        assert_eq!(
            plan.buffers
                .map(|buffer| (buffer.root, buffer.alias, buffer.tag)),
            [
                (0x10, 0x18, 0x2d),
                (0x20, 0x28, 0x27),
                (0x48, 0x50, 0x2d),
                (0x58, 0x60, 0x27)
            ]
        );
        assert_eq!(BankPlan::new(65_537, 9).unwrap().images[0].extent, [1, 9]);
        let wrapped = BankPlan::new(65_535, 262_145).unwrap();
        assert_eq!(wrapped.images[0].extent, [65_535, 1]);
        assert_eq!(wrapped.buffers[0].elements, 131_080);
        assert!(BankPlan::new(65_536, 9).is_err());
        assert!(BankPlan::new(65_535, 65_535).is_err());
    }

    #[test]
    fn stock_mode_zero_and_preexisting_cells_do_not_allocate() -> Result<()> {
        let mut owner = HairTargetBankOwner::default();
        let call = initial_call();
        let untouched = |_: BankPlan| panic!("stock path attempted a native allocation");
        let mirror = HairTargetCall {
            site: 0x040b_98d4,
            shell: call.image_base + 0x10000 + 0x0bf0_c2d0,
            mode: 0,
            ..call
        };
        assert_eq!(
            owner.prepare_with(mirror, [0; 13], untouched)?,
            HairTargetDisposition::Stock
        );
        for index in 0..GUEST_SLOTS.len() {
            let mut cells = [0; 13];
            cells[index] = 1;
            assert_eq!(
                owner.prepare_with(call, cells, untouched)?,
                HairTargetDisposition::Stock
            );
        }
        owner.guard_stock_access(call.shell, 0x011e_a2a0)?;
        Ok(())
    }

    #[test]
    fn invalid_admission_and_failed_allocation_publish_nothing() -> Result<()> {
        let mut owner = HairTargetBankOwner::default();
        let call = initial_call();
        let untouched = |_: BankPlan| panic!("invalid path attempted a native allocation");
        for invalid in [
            HairTargetCall { shell: 0, ..call },
            HairTargetCall { mode: 0, ..call },
            HairTargetCall {
                ordinals: [0x94, 0x2c, 0x20],
                ..call
            },
            HairTargetCall { width: 0, ..call },
            HairTargetCall {
                site: RECREATE_CALL,
                ..call
            },
        ] {
            assert!(owner.prepare_with(invalid, [0; 13], untouched).is_err());
        }
        assert!(
            owner
                .prepare_with(call, [0; 13], |_| bail!("injected device failure"))
                .is_err()
        );
        assert!(owner.native.is_none());
        owner.guard_stock_access(call.shell, 0x0647_e4a0)?;
        Ok(())
    }

    #[test]
    #[ignore = "requires a Vulkan device"]
    fn device_allocates_complete_bank_without_exposing_first_use() -> Result<()> {
        // No surface, queues submitted, title data or title startup.
        let entry = unsafe { ash::Entry::load() }?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )
        }?;
        let result = (|| -> Result<()> {
            let physical = unsafe { instance.enumerate_physical_devices() }?
                .into_iter()
                .next()
                .context("no Vulkan physical device")?;
            let props = unsafe { instance.get_physical_device_properties(physical) };
            eprintln!(
                "Vulkan test device: {}",
                props.device_name_as_c_str()?.to_string_lossy()
            );
            let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
                .iter()
                .position(|q| {
                    q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                })
                .context("no Vulkan graphics family")? as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let device = unsafe {
                instance.create_device(
                    physical,
                    &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                    None,
                )
            }?;
            let result = check_device_bank(
                &instance,
                physical,
                &device,
                props.limits.max_image_dimension2_d,
            );
            unsafe { device.destroy_device(None) };
            result
        })();
        unsafe { instance.destroy_instance(None) };
        result
    }

    fn check_device_bank(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        max_image_2d: u32,
    ) -> Result<()> {
        let mut owner = HairTargetBankOwner::default();
        let call = initial_call();
        if max_image_2d < u32::from(u16::MAX) {
            // Fail the fifth backing after the first four allocations and
            // their aliases; error must not publish the earlier objects.
            let err = owner
                .prepare_with(call, [0; 13], |mut plan| {
                    plan.images[2].extent[0] = u16::MAX;
                    unsafe { HairTargetBank::allocate(instance, physical, device, plan) }
                })
                .unwrap_err();
            assert!(err.to_string().contains("+40"));
            assert!(owner.native.is_none());
        }
        assert_eq!(
            unsafe { owner.prepare(call, [0; 13], instance, physical, device) }?,
            HairTargetDisposition::Native { mode: 1 }
        );
        let (_, bank) = owner
            .native
            .as_ref()
            .context("missing bank after allocation")?;
        let images = [&bank.full, &bank.tiled, &bank.tiled_separate];
        assert_eq!(
            images.map(|target| target.root.spec.format),
            [
                vk::Format::R32G32_UINT,
                vk::Format::R8_UNORM,
                vk::Format::R8_UNORM
            ]
        );
        assert_eq!(images.map(|target| target.plan.option), [0x13, 0x13, 0x03]);
        assert_eq!(
            images.map(|target| target.plan.alias),
            [Some(8), Some(0x38), None]
        );
        assert_eq!(
            images.map(|target| target.alias.is_some()),
            [true, true, false]
        );
        assert_ne!(bank.tiled.root.image, bank.tiled_separate.root.image);
        for target in images {
            assert_ne!(target.root.image, vk::Image::null());
            if let Some(alias) = &target.alias {
                assert_ne!(alias.view, vk::ImageView::null());
                assert_ne!(alias.view, target.root.view);
            }
        }
        let buffers = [
            &bank.segments,
            &bank.fixed64,
            &bank.tile_records,
            &bank.fixed8,
        ];
        let handles = buffers.map(|target| target.root.handle());
        assert!(handles.iter().all(|&buffer| buffer != vk::Buffer::null()));
        assert_eq!(
            handles
                .into_iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            4
        );
        assert_eq!(
            buffers.map(|target| target.alias.bytes),
            [2_093_344, 256, 32_912, 32]
        );
        assert_eq!(
            buffers.map(|target| target.plan.flags),
            [0x88, 0x90, 0x88, 0x90]
        );
        assert_eq!(
            buffers.map(|target| target.plan.key),
            [Some(0x002c_0020), None, Some(0x0094_0020), None]
        );
        for target in buffers {
            assert_eq!(target.alias.request, [0, u32::MAX, 0]);
        }
        for site in [0x011e_a2a0, 0x030f_5c43, 0x0647_e4a0] {
            assert!(owner.guard_stock_access(call.shell, site).is_err());
        }
        owner.guard_stock_access(call.shell + 0x100, 0x011e_a2a0)?;
        for site in [RECREATE_CALL, INITIAL_CALL, 0x040b_98d4] {
            let second_call = HairTargetCall { site, ..call };
            assert!(
                owner
                    .prepare_with(second_call, [0; 13], |_| panic!(
                        "replacement attempted allocation"
                    ))
                    .is_err()
            );
        }
        let (_, bank) = owner.native.as_ref().context("guard discarded the bank")?;
        assert_eq!(bank.segments.root.handle(), handles[0]);
        Ok(())
    }
}
