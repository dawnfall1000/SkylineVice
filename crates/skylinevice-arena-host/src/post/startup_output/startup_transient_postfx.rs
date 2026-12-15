//! Value and ownership checks for the mixed postfx planner bank, IDs 0x13–0x23.

use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_prim_keyedtarget::planner_node;
use crate::startup_output::startup_transient_transition::TransientTexture;
use crate::startup_output::startup_transient_transition::TransientViews;
use crate::startup_output::startup_transient_transition::acquire_transient_texture;
use crate::startup_output::startup_transient_transition::{publish_transient_texture, publish_transient_texture_native};
use crate::startup_output::startup_transient_transition::retire_transient_texture;
use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::startup_default_textures::DefaultTexture;
use crate::startup_postfx_lut_resources::{LutVolumeSpec, create_lut_volume};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

static OWNER_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| (sv_core::sym!("ArenaAttachGlobal550") + 0x10000));
static MODE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTransientRendererMode") + 0x10000);
const KIND: u16 = 0x0981;
const FIRST_ID: u16 = 0x13;
const SCRATCH_COUNT: usize = 4;
const VOLUME_WRITE_ALIAS_BASE: usize = 0x97f0;
static RECREATE_SITE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ResizeRetailPostfxScratchBankCall"));

#[derive(Clone, Copy)]
struct Record {
    slot: usize,
    first_pass: u16,
    last_pass: u16,
    format: u8,
}

const fn volume(slot: usize, first_pass: u16, last_pass: u16) -> Record {
    Record {
        slot,
        first_pass,
        last_pass,
        format: 0x0a,
    }
}

// Original receiver +0x9858 scratch family (0386AA00), then the distinct
// receiver +0x9788 volume family (0398B0A0). Index by the receiver slot, not
// the live allocator ID. The keyed factory receives these exact intervals.
// Equal geometry or intervals permit no resource sharing.
const RECORDS: [Record; 0x11] = [
    Record {
        slot: 0x9858,
        first_pass: 0x9c,
        last_pass: 0xa4,
        format: 0x57,
    },
    Record {
        slot: 0x9860,
        first_pass: 0x9c,
        last_pass: 0xa4,
        format: 0x57,
    },
    Record {
        slot: 0x9868,
        first_pass: 0xae,
        last_pass: 0xae,
        format: 0x57,
    },
    Record {
        slot: 0x9870,
        first_pass: 0xb9,
        last_pass: 0xb9,
        format: 0x57,
    },
    volume(0x9788, 0x9c, 0xa4),
    volume(0x9790, 0x9c, 0xa4),
    volume(0x9798, 0x9c, 0xa4),
    volume(0x97a0, 0x9c, 0xa4),
    volume(0x97a8, 0x9c, 0xa4),
    volume(0x97b0, 0x9c, 0xa4),
    volume(0x97b8, 0x9c, 0xa4),
    volume(0x97c0, 0x9c, 0xa4),
    volume(0x97c8, 0xae, 0xae),
    volume(0x97d0, 0xb7, 0xb7),
    volume(0x97d8, 0x9c, 0xa4),
    volume(0x97e0, 0xae, 0xae),
    volume(0x97e8, 0xb7, 0xb7),
];

pub(crate) struct PostfxBankOwner {
    pub image: vk::Image,
    /// Full native image geometry supplied by the actual allocation owner.
    pub extent: vk::Extent3D,
    /// Original engine format, including its channel-routing identity.
    pub engine_format: u8,
    pub views: TransientViews,
    pub image_flags: vk::ImageCreateFlags,
    pub image_usage: vk::ImageUsageFlags,
    pub lease: Arc<dyn Send + Sync>,
}

struct Published {
    backing: usize,
    extent: vk::Extent3D,
    allocator_id: u16,
    writable_alias: usize,
    image: vk::Image,
    storage: Option<vk::ImageView>,
    lease: std::sync::Weak<dyn Send + Sync>,
}

struct Bank {
    image: usize,
    receiver: usize,
    records: [Option<Published>; RECORDS.len()],
}

static BANK: Mutex<Option<Bank>> = Mutex::new(None);

#[test]
fn writable_lut_requires_the_live_bank_slot_and_allocation() {
    use ash::vk::Handle;
    let mut t = TransientTexture {
        id: 0x47,
        allocation_generation: 73,
        first_pass: 0x9c,
        last_pass: 0xa4,
        image: vk::Image::from_raw(17),
        views: TransientViews {
            sampled: Some(vk::ImageView::from_raw(19)),
            storage: Some(vk::ImageView::from_raw(20)),
            attachment: None,
        },
        g4_mips: None,
        storage_alias: None,
        image_flags: vk::ImageCreateFlags::empty(),
        image_usage: vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED,
        origin: std::panic::Location::caller(),
        lease: Arc::new(()),
    };
    let mut bank = Bank { image: 1, receiver: 2, records: std::array::from_fn(|_| None) };
    let extent = LutVolumeSpec::Primary.extent();
    bank.records[SCRATCH_COUNT] = Some(Published {
        backing: 3, extent, allocator_id: 0x47, writable_alias: 4,
        image: t.image, storage: t.views.storage, lease: Arc::downgrade(&t.lease),
    });
    assert_eq!(bank.writable_volume(1, 3, 4, &t).unwrap(), extent);
    for (image, backing, alias) in [(2, 3, 4), (1, 2, 4), (1, 3, 5)] {
        assert!(bank.writable_volume(image, backing, alias, &t).is_err());
    }
    bank.records.swap(0, SCRATCH_COUNT);
    assert!(bank.writable_volume(1, 3, 4, &t).is_err());
    bank.records.swap(0, SCRATCH_COUNT);
    t.id = 0x48;
    assert!(bank.writable_volume(1, 3, 4, &t).is_err());
    t.id = 0x47;
    t.views.storage = t.views.sampled;
    assert!(bank.writable_volume(1, 3, 4, &t).is_err());
    t.views.storage = Some(vk::ImageView::from_raw(20));
    t.image = vk::Image::from_raw(18);
    assert!(bank.writable_volume(1, 3, 4, &t).is_err());
    t.image = vk::Image::from_raw(17);
    t.lease = Arc::new(());
    assert!(bank.writable_volume(1, 3, 4, &t).is_err());
}

impl Bank {
    fn writable_volume(&self, image: usize, backing: usize, alias: usize, t: &TransientTexture) -> Result<vk::Extent3D> {
        ensure!(self.image == image && alias != 0, "missing postfx LUT bank or writable alias");
        // The title allocates IDs dynamically (city3 starts at 0x47). FIRST_ID indexes
        // the static receiver layout only. Never subtract it from a live allocator ID.
        let (index, published) = self.records.iter().enumerate().skip(SCRATCH_COUNT)
            .filter_map(|(index, record)| record.as_ref().map(|record| (index, record)))
            .find(|(_, record)| record.backing == backing && record.writable_alias == alias)
            .context("writable alias and backing do not identify a published LUT volume")?;
        let slot = RECORDS[index];
        ensure!(
            published.allocator_id == t.id && (slot.first_pass, slot.last_pass) == (t.first_pass, t.last_pass)
                && published.extent == LutVolumeSpec::Primary.extent()
                && published.image == t.image && published.storage.is_some() && published.storage == t.views.storage
                && published.lease.ptr_eq(&Arc::downgrade(&t.lease)),
            "postfx LUT slot {:#x} no longer owns transient ID {:#x} and its writable view", slot.slot, t.id
        );
        Ok(published.extent)
    }
}

pub(crate) fn writable_volume_extent(image: usize, backing: usize, alias: usize, t: &TransientTexture) -> Result<vk::Extent3D> {
    let bank = BANK.lock().map_err(|_| anyhow::anyhow!("postfx transient bank lock poisoned"))?;
    bank.as_ref().context("missing live postfx bank")?.writable_volume(image, backing, alias, t)
}

unsafe fn read<T: Copy>(pointer: *const u8, offset: usize) -> T {
    unsafe { pointer.add(offset).cast::<T>().read_unaligned() }
}

unsafe fn title_extent(backing: *const u8) -> vk::Extent3D {
    unsafe {
        vk::Extent3D {
            width: u32::from(read::<u16>(backing, 0x38)),
            height: u32::from(read::<u16>(backing, 0x3a)),
            depth: u32::from(read::<u16>(backing, 0x3c)),
        }
    }
}

/// Returns the owner and the image's actual usage (r306: the first-init registration needs it;
/// the published `image_usage` stays empty as before).
fn create_scratch(extent: vk::Extent3D) -> Result<(PostfxBankOwner, vk::ImageUsageFlags)> {
    with_startup_device(|instance, physical, device| {
        // The native BGRA format incorporates the retail 0x57 B/G/R/A
        // channel ordering and supports identity attachment mappings.
        let format = vk::Format::B8G8R8A8_UNORM;
        let mut usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT;
        // r306: TRANSFER_DST for the frame-begin first-init clear, only where the format supports
        // it for optimal tiling (format validation below unchanged; otherwise the drain clears
        // through a one-time dynamic rendering instance).
        // SAFETY: `physical` is the device's own physical device.
        if unsafe { instance.get_physical_device_format_properties(physical, format) }
            .optimal_tiling_features
            .contains(vk::FormatFeatureFlags::TRANSFER_DST)
        {
            usage |= vk::ImageUsageFlags::TRANSFER_DST;
        }
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(extent)
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let limits = unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                format,
                info.image_type,
                info.tiling,
                usage,
                info.flags,
            )
        }
        .context("unsupported native postfx scratch format")?;
        ensure!(
            extent.width <= limits.max_extent.width && extent.height <= limits.max_extent.height,
            "postfx scratch extent exceeds device limits"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let view = vk::ImageViewCreateInfo::default()
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            });
        let owner =
            Arc::new(unsafe { DefaultTexture::create_sampled(device, &memory, &info, view) }?);
        Ok((PostfxBankOwner {
            image: owner.image(),
            extent,
            engine_format: 0x57,
            views: TransientViews {
                sampled: Some(owner.sampled_view()),
                storage: None,
                attachment: Some(owner.sampled_view()),
            },
            image_flags: vk::ImageCreateFlags::empty(),
            image_usage: vk::ImageUsageFlags::empty(),
            lease: owner,
        }, usage))
    })
}

/// r306: a scratch target receives no initial data; queue its first initialisation (zero, the
/// stock scratch has no creation clear) for the next frame begin, before any scope reads it.
fn register_fresh_scratch(image: usize, owner: &PostfxBankOwner, usage: vk::ImageUsageFlags) -> Result<()> {
    crate::startup_reader_chokes::register_fresh_target(
        crate::startup_reader_chokes::FreshTarget {
            owner: "postfx scratch",
            image_base: image,
            image: owner.image,
            image_type: vk::ImageType::TYPE_2D,
            format: vk::Format::B8G8R8A8_UNORM,
            extent: owner.extent,
            range: vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
            usage,
            clear: None,
        },
        &owner.lease,
    )
}

fn create_volume(stock_writable: bool) -> Result<PostfxBankOwner> {
    // Same geometry as the primary LUT recipe, with independent storage in
    // each stock slot. The primary at receiver+0x9ec8 has a different owner.
    let owner =
        create_lut_volume(LutVolumeSpec::Primary)?.context("postfx bank LUT allocation refused")?;
    Ok(PostfxBankOwner {
        image: owner.image(),
        extent: owner.spec().extent(),
        engine_format: 0x0a,
        views: TransientViews {
            sampled: Some(owner.sampled_view()),
            storage: stock_writable.then(|| owner.storage_view()).flatten(),
            attachment: None,
        },
        image_flags: owner.image_flags(),
        image_usage: owner.image_usage(),
        lease: owner,
    })
}

/// # Safety
/// At 0274E676, 0274E68C or 0649243E the original producer has initialized
/// the selected receiver bank. All populated slots must remain readable.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_postfx_transient_bank(
    image: *const u8,
    receiver: *const u8,
    volumes: u32,
) -> u32 {
    effect_bridge_result("publish postfx transient bank", || {
        ensure!(
            !image.is_null() && !receiver.is_null(),
            "missing postfx receiver"
        );
        let published = unsafe { read::<usize>(image, (*OWNER_RVA)) };
        let mode = unsafe { read::<u8>(image, (*MODE_RVA)) };
        if published != receiver.addr() || mode != 0 {
            sv_core::startup_guard_log::observe_once("postfx bank creation", u64::from(volumes) << 8 | u64::from(mode), || {
                format!("postfx bank {volumes} on {receiver:p} (published {published:#x}) in transient mode {mode}; native bank published")
            });
        }
        let range = match volumes {
            0 => 0..SCRATCH_COUNT,
            1 => SCRATCH_COUNT..RECORDS.len(),
            _ => anyhow::bail!("unknown postfx bank"),
        };
        let mut slot = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("postfx transient bank lock poisoned"))?;
        if let Some(stale) = slot.as_mut().filter(|bank| (bank.image, bank.receiver) != (image.addr(), receiver.addr())) {
            // A new receiver without the teardown edge: retire the old lookups; recordings keep their leases.
            sv_core::startup_guard_log::observe_once("postfx bank receiver replaced", receiver.addr() as u64, || {
                format!("postfx bank for {receiver:p}, previous bank belonged to {:#x}; previous native records retired", stale.receiver)
            });
            for record in stale.records.iter_mut() {
                if let Some(old) = record.take() {
                    retire_transient_texture(image, old.backing)?;
                }
            }
            *slot = None;
        }
        let bank = slot.get_or_insert_with(|| Bank {
            image: image.addr(),
            receiver: receiver.addr(),
            records: std::array::from_fn(|_| None),
        });
        let mut prepared = Vec::new();
        for index in range {
            let record = RECORDS[index];
            let id = FIRST_ID + index as u16;
            let wrapper = unsafe { read::<*const u8>(receiver, record.slot) };
            if wrapper.is_null() {
                prepared.push((index, None));
                continue;
            }
            let (_, backing) = unsafe { check_record(image, receiver, id, wrapper) }?;
            let extent = unsafe { title_extent(backing) };
            ensure!(
                unsafe { read::<u8>(backing, 0x3e) } == if volumes == 0 { 1 } else { 3 }
                    && unsafe { read::<u8>(backing, 0x3f) } == record.format
                    && unsafe { read::<u8>(backing, 0x41) } == 0
                    && unsafe { read::<u8>(backing, 0x42) } == 1,
                "unsupported postfx texture geometry or sampling for ID {id:#x}"
            );
            // check_record validated the nonzero allocator ID at backing+12.
            let allocator_id = unsafe { read::<u16>(backing, 0x12) };
            let writable_alias = if volumes == 0 {
                0
            } else {
                let alias = unsafe { read::<*const u8>(receiver, VOLUME_WRITE_ALIAS_BASE + 8 * (index - SCRATCH_COUNT)) };
                ensure!(
                    alias.is_null() || unsafe { read::<*const u8>(alias, 8) } == backing,
                    "postfx LUT ID {id:#x} writable view has another backing"
                );
                alias.addr()
            };
            if bank.records[index]
                .as_ref()
                .is_some_and(|old| old.backing == backing.addr() && old.extent == extent
                    && old.allocator_id == allocator_id && old.writable_alias == writable_alias)
            {
                continue;
            }
            let owner = if volumes == 0 {
                ensure!(
                    extent.width != 0 && extent.height != 0 && extent.depth == 1,
                    "invalid title postfx scratch extent for ID {id:#x}"
                );
                let (owner, usage) = create_scratch(extent)?;
                register_fresh_scratch(image.addr(), &owner, usage)?;
                owner
            } else {
                create_volume(writable_alias != 0)?
            };
            let publication = Published {
                backing: backing.addr(),
                extent,
                allocator_id,
                writable_alias,
                image: owner.image,
                storage: owner.views.storage,
                lease: Arc::downgrade(&owner.lease),
            };
            prepared.push((index, Some((wrapper, publication, owner))));
        }
        for (index, replacement) in prepared {
            if let Some(old) = &bank.records[index] {
                retire_transient_texture(image, old.backing)?;
                bank.records[index] = None;
            }
            if let Some((wrapper, publication, owner)) = replacement {
                let id = FIRST_ID + index as u16;
                unsafe { publish_postfx_bank_texture(image, receiver, id, wrapper, owner) }?;
                bank.records[index] = Some(publication);
            }
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// Runs before the stock receiver starts destroying wrappers.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_postfx_transient_bank(
    image: *const u8,
    receiver: usize,
) -> u32 {
    effect_bridge_result("retire postfx transient bank", || {
        let mut slot = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("postfx transient bank lock poisoned"))?;
        if let Some(bank) = slot.as_mut() {
            if bank.receiver != receiver {
                // Another receiver is torn down: the native bank belongs to the live one.
                let native = bank.receiver;
                sv_core::startup_guard_log::observe_once("postfx bank teardown of another receiver", receiver as u64, || {
                    format!("postfx bank teardown for {receiver:#x}, native bank belongs to {native:#x}; kept")
                });
                return Ok(1);
            }
            for record in &mut bank.records {
                if let Some(old) = record {
                    retire_transient_texture(image, old.backing)?;
                    *record = None;
                }
            }
            *slot = None;
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// # Safety
/// Selected engine clauses pass the mapped title and its live guest wrapper
/// (the receiver itself at the recreate cut).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_guard_postfx_transient_use(
    image: *const u8,
    operand: usize,
    site: u32,
) -> u32 {
    effect_bridge_result("guard selected postfx transient use", || {
        ensure!(!image.is_null(), "missing title image");
        let mode = unsafe { read::<u8>(image, (*MODE_RVA)) };
        let receiver = unsafe { read::<*const u8>(image, (*OWNER_RVA)) };
        let mut record_slot = None;
        if mode != 0 && operand != 0 && !receiver.is_null() && site != (*RECREATE_SITE as u32) {
            record_slot = RECORDS.iter().find_map(|record| {
                (unsafe { read::<usize>(receiver, record.slot) } == operand).then_some(record.slot)
            });
            // LUT bake can receive the distinct writable alias. Match the
            // exact installed alias cell and the published native backing.
            // Never dereference a caller's unrelated operand.
            if record_slot.is_none() && site == (sv_core::sym!("ReadRetailPostfxLutBakeTargetView") as u32) {
                let banks = BANK
                    .lock()
                    .map_err(|_| anyhow::anyhow!("postfx transient bank lock poisoned"))?;
                if let Some(bank) = banks.as_ref().filter(|bank| {
                    (bank.image, bank.receiver) == (image.addr(), receiver.addr())
                }) {
                    record_slot = bank.records.iter().enumerate().skip(SCRATCH_COUNT).find_map(
                        |(index, published)| {
                            let published = published.as_ref()?;
                            let alias = VOLUME_WRITE_ALIAS_BASE + 8 * (index - SCRATCH_COUNT);
                            if unsafe { read::<usize>(receiver, alias) } != operand {
                                return None;
                            }
                            (unsafe { read::<usize>(operand as *const u8, 8) } == published.backing)
                                .then_some(alias)
                        },
                    );
                }
            }
        }
        if crate::startup_witness_trace::enabled()
            && crate::startup_witness_trace::first(
                "postfx_guard",
                (u64::from(site) << 32) | (u64::from(mode) << 24) | record_slot.unwrap_or(0) as u64,
            )
        {
            crate::startup_witness_trace::emit("g4", site, "postfx_transient_guard", format_args!(
                "mode={mode} receiver={receiver:p} operand={operand:#x} bank_slot={:#x}", record_slot.unwrap_or(0)));
        }
        ensure!(site != (*RECREATE_SITE as u32), "postfx transient resize needs a native bank replacement");
        ensure!(record_slot.is_none(), "selected postfx transient use requires the native pass recorder");
        Ok(1)
    })
    .unwrap_or(2)
}

/// Publish the exact existing allocation associated with this title slot.
/// Views and content remain with the originating engine owner. The planner
/// retains the same lease and handles its original synchronization interval.
///
/// # Safety
/// The caller is the checked producer after the original CPU store, with the
/// pinned mapped image and live receiver, wrapper and backing objects.
pub(crate) unsafe fn publish_postfx_bank_texture(
    image: *const u8,
    receiver: *const u8,
    id: u16,
    wrapper: *const u8,
    owner: PostfxBankOwner,
) -> Result<()> {
    let (record, backing) = unsafe { check_record(image, receiver, id, wrapper) }?;
    // This proves the allocation contract, not the later pass binding.
    // In particular 0386AB48 stores its B9-only result in receiver+0x9870.
    let key = (u32::from(record.last_pass) << 16) | u32::from(record.first_pass);
    unsafe { planner_node(backing.addr(), key) }
        .with_context(|| format!("postfx bank slot {:#x} planner interval changed", record.slot))?;
    ensure!(
        owner.image != vk::Image::null(),
        "missing postfx native image"
    );
    ensure!(
        owner.engine_format == record.format,
        "postfx bank ID {id:02x} native format differs from the original"
    );
    let title_extent = unsafe {
        let dim = |offset| u32::from(backing.add(offset).cast::<u16>().read_unaligned());
        vk::Extent3D {
            width: dim(0x38),
            height: dim(0x3a),
            depth: dim(0x3c),
        }
    };
    if record.format == 0x0a {
        // 0398B1FA..0398B20F sets all three dimensions to 0x21.
        ensure!(
            title_extent
                == (vk::Extent3D {
                    width: 33,
                    height: 33,
                    depth: 33
                }),
            "unexpected title postfx LUT geometry for ID {id:02x}"
        );
        ensure!(
            owner.views.sampled.is_some(),
            "postfx LUT ID {id:02x} needs the existing sampled view"
        );
    } else {
        ensure!(
            title_extent.width != 0 && title_extent.height != 0 && title_extent.depth == 1,
            "invalid title postfx scratch extent for ID {id:02x}"
        );
        ensure!(
            owner.views.sampled.is_some() && owner.views.attachment.is_some(),
            "postfx scratch ID {id:02x} needs the existing sampled and attachment views"
        );
    }
    ensure!(
        owner.extent == title_extent,
        "postfx bank ID {id:02x} native extent differs from the title"
    );
    unsafe {
        publish_transient_texture_native(
            image,
            backing.addr(),
            record.first_pass,
            record.last_pass,
            owner.image,
            owner.views,
            owner.lease,
            None,
            None,
            owner.image_flags,
            owner.image_usage,
        )
    }
}

/// Resolve the native resource selected by an engine consumer. The frame must
/// retain the returned lease through submission completion.
///
/// # Safety
/// The caller supplies the live receiver and wrapper from the selected engine
/// operation, and its actual pass.
pub(crate) unsafe fn acquire_postfx_bank_texture(
    image: *const u8,
    receiver: *const u8,
    id: u16,
    wrapper: *const u8,
    pass: u16,
) -> Result<TransientTexture> {
    let (_, backing) = unsafe { check_record(image, receiver, id, wrapper) }?;
    unsafe { acquire_transient_texture(image, backing.addr(), pass) }
}

/// Capture the old identity before stock destroys or replaces a wrapper.
/// This value can still retire the planner publication if the original
/// resource was already removed. GPU submissions keep their own leases.
#[must_use]
pub(crate) struct PostfxBankRetirement {
    image: usize,
    backing: usize,
}

impl PostfxBankRetirement {
    pub(crate) fn retire(self) -> Result<()> {
        retire_transient_texture(self.image as *const u8, self.backing)
    }
}

/// # Safety
/// The caller is on the checked destructor/recreation branch and the old
/// wrapper and descriptor must still be readable through this call.
pub(crate) unsafe fn capture_postfx_bank_retirement(
    image: *const u8,
    receiver: *const u8,
    id: u16,
    wrapper: *const u8,
) -> Result<PostfxBankRetirement> {
    let (_, backing) = unsafe { check_record(image, receiver, id, wrapper) }?;
    Ok(PostfxBankRetirement {
        image: image.addr(),
        backing: backing.addr(),
    })
}

unsafe fn check_record(
    image: *const u8,
    receiver: *const u8,
    id: u16,
    wrapper: *const u8,
) -> Result<(Record, *const u8)> {
    ensure!(
        !image.is_null() && !receiver.is_null() && !wrapper.is_null(),
        "missing postfx bank producer operands"
    );
    let index = id.checked_sub(0x13).context("not a postfx bank ID")?;
    let record = *RECORDS
        .get(usize::from(index))
        .context("not a postfx bank ID")?;
    let published_receiver = unsafe { image.add((*OWNER_RVA)).cast::<usize>().read_unaligned() };
    if published_receiver != receiver.addr() {
        sv_core::startup_guard_log::observe_once("postfx bank record receiver", published_receiver as u64, || {
            format!("postfx bank record on {receiver:p}, published receiver is {published_receiver:#x}; the live receiver's slot is used")
        });
    }
    let published_wrapper = unsafe { receiver.add(record.slot).cast::<usize>().read_unaligned() };
    ensure!(
        published_wrapper == wrapper.addr(),
        "unexpected postfx wrapper for ID {id:02x}"
    );
    let backing = unsafe { wrapper.add(8).cast::<*const u8>().read_unaligned() };
    ensure!(!backing.is_null(), "missing postfx backing for ID {id:02x}");
    let (kind, actual_id, format) = unsafe {
        (
            backing.add(0x10).cast::<u16>().read_unaligned(),
            backing.add(0x12).cast::<u16>().read_unaligned(),
            wrapper.add(0x13).read(),
        )
    };
    ensure!(
        kind == KIND && actual_id != 0 && format == record.format,
        "postfx bank ID {id:02x} has unexpected type, identity or format"
    );
    Ok((record, backing))
}
