//! Nine transient records produced by ELF 0532D630 for the B2–B5 passes.
//! Realize the established attachment outputs at the original factory stores.

use sv_frame::startup_scene_registry::SCENE_TARGETS;
use sv_core::startup_guard_log::effect_bridge;
use crate::startup_output::startup_transient_transition::TransientViews;
use crate::startup_output::startup_transient_transition::publish_transient_texture;
use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::startup_targets::{SceneAttachment, SceneTargetBatch, TransientSampledView};
use sv_vkcore::vk_targets::AttachmentBinding;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

const DYNAMIC_KEY: u32 = 0x0d90_a8d1;
const FIXED_KEY: u32 = 0x625d_e99a;
static SCENE_TAIL_PRIMARY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailSceneTailPrimaryColorTarget") + 0x10000);
const SCENE_TAIL_OWNER: usize = 17;
static MODE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTransientRendererMode") + 0x10000);
static COLOR_FACTORY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CreateRetailB2B5FirstColorResource"));
static COMPANION_FACTORY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TransientB2B5TransientB2B5Anchor10"));
static OPTIONAL_FACTORY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TransientB2B5TransientB2B5Anchor11"));
static DEPTH_FACTORY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TransientB2B5TransientB2B5Anchor12"));
static SECOND_ATTACHMENT_FACTORY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("TransientB2B5TransientB2B5Anchor13"));

struct NativeAttachment {
    // Drop the sampled alias before the root. Both share the planner lease.
    sampled: Option<TransientSampledView>,
    primary: SceneAttachment,
}

/// # Safety
/// Called before the original factory with its still-live prior output.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_check_b2_b5_transient_create(
    image: *const u8,
    hash: u32,
    prior: usize,
) -> bool {
    effect_bridge("B2–B5 transient create", || {
        if matches!(hash, FIXED_KEY | DYNAMIC_KEY) {
            ensure!(!image.is_null(), "missing B2–B5 title image");
            // The publication after the factory replaces the native record of a recreated backing;
            // previous contents are not carried into the new native image.
            let mode = unsafe { image.add(*MODE).read() };
            if mode != 0 || prior != 0 {
                sv_core::startup_guard_log::observe_once("B2–B5 transient create", u64::from(hash) << 8 | u64::from(mode), || {
                    format!("B2–B5 factory {hash:#x} in transient mode {mode} over prior output {prior:#x}; admitted")
                });
            }
        }
        Ok(())
    })
}

/// # Safety
/// The byte-checked bridge passes the original entry, factory descriptor,
/// clear metadata and post-store output. The stock allocator and its null
/// behavior run first. The ordinary planner unlink retires the real key.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_b2_b5_transient_attachment(
    image: *const u8,
    entry: *const u8,
    wrapper: *const u8,
    view_or_factory: usize,
    description: *const [u8; 14],
    clear: *const u8,
) -> bool {
    effect_bridge("B2–B5 attachment publication", || {
        let key = unsafe { entry.cast::<u32>().read_unaligned() };
        if !matches!(key, FIXED_KEY | DYNAMIC_KEY) || wrapper.is_null() {
            return Ok(());
        }
        let fields = unsafe { description.read_unaligned() };
        let depth = fields[7] == 0x14;
        // The depth cut supplies the title's separate sampled wrapper. The
        // color cuts identify the exact factory instead.
        let sampled = view_or_factory as *const u8;
        if depth && sampled.is_null() {
            return Ok(()); // Original sampled factory null.
        }
        let factory = if depth {
            *DEPTH_FACTORY as u32
        } else {
            u32::try_from(view_or_factory)?
        };
        let f = factory as usize;
        let expected = if f == *COLOR_FACTORY || f == *SECOND_ATTACHMENT_FACTORY {
            [1, 0, 1, 0x57, 0xff, 0, 1, 0, 0, 3]
        } else if f == *COMPANION_FACTORY {
            [1, 0, 1, 0x57, 0xff, 0, 1, 1, 0, 0]
        } else if f == *OPTIONAL_FACTORY {
            [1, 0, 1, 0x57, 0xff, 0, 1, 0, 0, 0]
        } else if f == *DEPTH_FACTORY {
            [1, 0, 1, 0x14, 0xff, 0, 1, 1, 0, 2]
        } else {
            anyhow::bail!("unexpected B2–B5 factory witness")
        };
        ensure!(fields[4..] == expected, "B2–B5 factory recipe changed");
        let zero = if depth {
            unsafe { clear.cast::<u64>().read_unaligned() == 0 }
        } else {
            unsafe { clear.cast::<[u32; 4]>().read_unaligned() == [0; 4] }
        };
        ensure!(zero, "B2–B5 factory clear recipe changed");
        let extent = sv_frame::startup_scene_registry::scene_extent(&fields);
        ensure!(extent.width != 0 && extent.height != 0, "empty B2–B5 factory extent");
        if key == FIXED_KEY && (extent.width, extent.height) != (0x03e2, 0x0270) {
            // The native attachment is created with the live extent.
            sv_core::startup_guard_log::observe_once("B2–B5 fixed extent", u64::from(extent.width) << 32 | u64::from(extent.height), || {
                format!("B2–B5 fixed-key target is {}x{} (retail 994x624); created at the live extent", extent.width, extent.height)
            });
        }
        // Identity is the title's own (hash key, factory) pair. The backing's
        // registry ID is a free-list index from 01BCB3A0 and depends on
        // allocation and retirement order, so it is not part of the identity.
        let (backing, id, recipe) = unsafe { check_publication(entry, wrapper, factory) }?;
        if depth {
            let sampled_backing = unsafe { sampled.add(8).cast::<*const u8>().read_unaligned() };
            ensure!(
                sampled_backing == backing,
                "B2–B5 sampled view changed backing"
            );
        }
        let owner = with_startup_device(|instance, physical, device| {
            let primary = unsafe {
                SceneAttachment::create_b2_b5_transient(instance, physical, device, extent, depth)
            }?;
            // The final particle bind reads the stock backing's default
            // sampled view for both independent color targets.
            // Every B2-B5 image is created SAMPLED. The planner records a sampled view
            // request on the color and optional targets as well (row 252 F08 views on
            // the 0x57 ordinals 1/5/7 were refused "prebound image lacks SAMPLED"
            // because only the other six published one).
            let sampled = Some(unsafe { primary.create_transient_sampled_view() }?);
            Ok(Arc::new(NativeAttachment { primary, sampled }))
        })?;
        let binding = owner.primary.binding();
        let views = TransientViews {
            attachment: Some(*binding.view),
            sampled: owner.sampled.as_ref().map(TransientSampledView::handle),
            storage: None,
        };
        unsafe {
            publish_record(
                image,
                factory,
                entry,
                wrapper,
                NativeRecord {
                    backing: backing.addr(),
                    image: *binding.image,
                    extent,
                    engine_format: fields[7],
                    views,
                    lease: owner,
                },
            )
        }?;
        eprintln!(
            "SkylineVice retained B2–B5 transient {:02x} (stock ID {id:02x}) {}x{}",
            recipe.ordinal, extent.width, extent.height
        );
        Ok(())
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Lookup {
    ThreeOut, // ELF 0532DB36 replaces the second output.
    Particle, // ELF 025D2904 replaces tuple +0x10.
}

#[derive(Clone)]
pub(crate) struct SceneTailOverride(Arc<SceneTargetBatch>);

impl SceneTailOverride {
    /// Hold this lease in the consuming frame through its fence. The
    /// override retains its existing renderer lifetime independently.
    pub(crate) fn primary(&self) -> AttachmentBinding<'_> {
        self.0.targets()[0].primary()
    }
}

/// Resolve only the substitution selected by the stock hash lookup. The
/// caller supplies the title result from the corresponding output, after the
/// stock lookup returns success, and the consuming frame's output generation.
/// This lease is never a physical backing registration for planner ID 07.
///
/// # Safety
/// `image` identifies the live title image whose scene-tail slot the stock
/// lookup read. The title must retain that image during this call.
pub(crate) unsafe fn scene_tail_override(
    image: *const u8,
    generation: u64,
    lookup: Lookup,
    hash: u32,
    result_token: usize,
) -> Result<Option<SceneTailOverride>> {
    if hash != DYNAMIC_KEY {
        return Ok(None);
    }
    ensure!(
        !image.is_null() && result_token != 0,
        "missing scene-tail lookup output at {lookup:?}"
    );
    let title_token = unsafe {
        image
            .add(*SCENE_TAIL_PRIMARY)
            .cast::<usize>()
            .read_unaligned()
    };
    let owners = SCENE_TARGETS
        .lock()
        .ok()
        .context("scene target owner poisoned")?;
    let owner = owners[SCENE_TAIL_OWNER]
        .as_ref()
        .context("scene-tail target is unavailable")?;
    ensure!(
        result_token == title_token
            && owner.publication[0] == title_token
            && owner.output_generation == generation,
        "scene-tail lookup output no longer matches the native renderer generation at {lookup:?}",
    );
    let binding = owner.target.targets()[0].primary();
    ensure!(
        binding.samples == vk::SampleCountFlags::TYPE_1
            && binding.range.aspect_mask == vk::ImageAspectFlags::COLOR
            && binding.range.level_count == 1
            && binding.range.layer_count == 1,
        "scene-tail lookup target changed geometry",
    );
    Ok(Some(SceneTailOverride(Arc::clone(&owner.target))))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RecordRecipe {
    /// 1-based position in the title's record order. Not the registry ID.
    pub ordinal: u8,
    pub key: u32,
    pub factory_elf: u32,
    // Offset from the start of the hash entry, including the bucket tag area.
    pub entry_offset: u8,
    pub first_pass: u16,
    pub last_pass: u16,
    pub engine_format: u8,
    pub usage: u8,
    pub option_byte: u8,
}

fn recipe(
    ordinal: u8,
    fixed: bool,
    factory_elf: u32,
    entry_offset: u8,
    span: [u16; 2],
    geometry: [u8; 3],
) -> RecordRecipe {
    RecordRecipe {
        ordinal,
        key: if fixed { FIXED_KEY } else { DYNAMIC_KEY },
        factory_elf,
        entry_offset,
        first_pass: span[0],
        last_pass: span[1],
        engine_format: geometry[0],
        usage: geometry[1],
        option_byte: geometry[2],
    }
}

static RECORDS: std::sync::LazyLock<[RecordRecipe; 9]> = std::sync::LazyLock::new(|| {
    let (color, companion, optional, depth, second) = (
        *COLOR_FACTORY as u32,
        *COMPANION_FACTORY as u32,
        *OPTIONAL_FACTORY as u32,
        *DEPTH_FACTORY as u32,
        *SECOND_ATTACHMENT_FACTORY as u32,
    );
    [
        recipe(1, true, color, 0x18, [0xb2, 0xb3], [0x57, 0xa8, 3]),
        recipe(2, true, companion, 0x40, [0xb3, 0xb3], [0x57, 0x28, 0]),
        recipe(3, true, depth, 0x30, [0xb2, 0xb3], [0x14, 0x48, 2]),
        recipe(4, true, second, 0x48, [0xb3, 0xb3], [0x57, 0x28, 3]),
        recipe(5, false, color, 0x18, [0xb4, 0xb5], [0x57, 0xa8, 3]),
        recipe(6, false, companion, 0x40, [0xb5, 0xb5], [0x57, 0x28, 0]),
        recipe(7, false, optional, 0x20, [0xb4, 0xb5], [0x57, 0x28, 0]),
        recipe(8, false, depth, 0x30, [0xb4, 0xb5], [0x14, 0x48, 2]),
        recipe(9, false, second, 0x48, [0xb5, 0xb5], [0x57, 0x28, 3]),
    ]
});

/// Resolve a record by the title's hash key and factory ELF address.
pub(crate) fn recipe_for(key: u32, factory_elf: u32) -> Option<&'static RecordRecipe> {
    RECORDS
        .iter()
        .find(|recipe| recipe.key == key && recipe.factory_elf == factory_elf)
}

/// Validate a planner record whose identity is already known to be the
/// 1-based record ordinal. Registry IDs are allocation-order dependent and
/// must be translated to an ordinal through the stock entry first.
///
/// Validate the mode-one planner's observed record identity and span before
/// reporting a missing native owner. The spans are inclusive and come from
/// the actual title list. In particular a B5-only record stays distinct from a
/// B4–B5 record, even if its description matches one allocated earlier.
pub(crate) fn record_recipe(
    id: u16,
    first_pass: u16,
    last_pass: u16,
) -> Result<Option<RecordRecipe>> {
    let Some(recipe) = id
        .checked_sub(1)
        .and_then(|index| RECORDS.get(usize::from(index)))
    else {
        return Ok(None);
    };
    ensure!(
        (first_pass, last_pass) == (recipe.first_pass, recipe.last_pass),
        "stock transient {id:#x} span changed to {first_pass:#x}–{last_pass:#x}",
    );
    Ok(Some(*recipe))
}

/// From the native resource owner of the actual stock generation. The
/// owner's lease covers the image and all supplied views.
pub(crate) struct NativeRecord {
    pub(crate) backing: usize,
    pub(crate) image: vk::Image,
    pub(crate) extent: vk::Extent2D,
    pub(crate) engine_format: u8,
    pub(crate) views: TransientViews,
    pub(crate) lease: Arc<dyn Send + Sync>,
}

/// Publish an existing backing after its exact entry store in 0532D630.
///
/// # Safety
/// The byte-checked caller supplies the live return from the factory and its
/// matched hash entry. The entry points at the key word, then +8 at the
/// first output. The originating native owner supplies `owner` only after
/// verifying that the physical resource belongs to this stock backing.
pub(crate) unsafe fn publish_record(
    image: *const u8,
    factory_elf: u32,
    entry: *const u8,
    wrapper: *const u8,
    owner: NativeRecord,
) -> Result<()> {
    let (backing, id, recipe) = unsafe { check_publication(entry, wrapper, factory_elf) }?;
    ensure!(
        owner.backing == backing.addr(),
        "stock transient {id:#x} native owner disagrees with the producer"
    );
    let [width, height, layers] = unsafe { backing.add(0x38).cast::<[u16; 3]>().read_unaligned() };
    ensure!(
        width != 0
            && height != 0
            && layers == 1
            && owner.extent
                == vk::Extent2D {
                    width: width.into(),
                    height: height.into()
                }
            && owner.engine_format == recipe.engine_format,
        "stock transient {id:#x} native geometry differs from the backing"
    );
    match recipe.ordinal {
        1 | 5 | 7 => ensure!(
            owner.views.attachment.is_some() && owner.views.sampled.is_some(),
            "stock transient {id:#x} has no attachment or sampled view for the particle context"
        ),
        2 | 3 | 4 | 6 | 8 | 9 => ensure!(
            owner.views.attachment.is_some() && owner.views.sampled.is_some(),
            "stock transient {id:#x} requires separate attachment and sampled views"
        ),
        _ => unreachable!("record table has nine ordinals"),
    }
    let depth = owner.engine_format == 0x14;
    unsafe {
        publish_transient_texture(
            image,
            backing.addr(),
            recipe.first_pass,
            recipe.last_pass,
            owner.image,
            owner.views,
            owner.lease,
        )
    }?;
    if depth {
        // The image is depth-only although its engine code maps to a depth/stencil format.
        crate::startup_output::startup_transient_transition::declare_transient_image_format(
            image,
            backing.addr(),
            SceneAttachment::B2_B5_DEPTH_FORMAT,
        )?;
    }
    Ok(())
}

unsafe fn check_publication(
    entry: *const u8,
    wrapper: *const u8,
    factory_elf: u32,
) -> Result<(*const u8, u16, &'static RecordRecipe)> {
    ensure!(
        !entry.is_null() && !wrapper.is_null(),
        "missing stock transient publication"
    );
    let backing = unsafe { wrapper.add(8).cast::<*const u8>().read_unaligned() };
    ensure!(!backing.is_null(), "missing stock transient backing");
    let [kind, id] = unsafe { backing.add(0x10).cast::<[u16; 2]>().read_unaligned() };
    ensure!(kind == 0x0981 && id != 0, "unexpected stock transient kind");
    let key = unsafe { entry.cast::<u32>().read_unaligned() };
    let recipe = recipe_for(key, factory_elf)
        .with_context(|| format!("unexpected stock transient identity {key:#x}/{factory_elf:#x}"))?;
    let slot = unsafe {
        entry
            .add(usize::from(recipe.entry_offset - 0x10))
            .cast::<*const u8>()
            .read_unaligned()
    };
    ensure!(
        key == recipe.key && slot == wrapper,
        "stock transient {id:#x} entry changed"
    );
    Ok((backing, id, recipe))
}

#[cfg(test)]
mod refusal_tests {
    use super::*;

    #[test]
    fn fixed_companion_resolves_by_factory_not_allocator_id_four() {
        let mut backing = [0u8; 0x48];
        backing[0x0e..0x10].copy_from_slice(&0x28u16.to_le_bytes());
        backing[0x10..0x12].copy_from_slice(&0x0981u16.to_le_bytes());
        backing[0x12..0x14].copy_from_slice(&4u16.to_le_bytes());
        let fields = [0xe2, 3, 0x70, 2, 1, 0, 1, 0x57, 0xff, 0, 1, 1, 0, 0];
        backing[0x38..0x46].copy_from_slice(&fields);
        let mut wrapper = [0usize; 3];
        wrapper[1] = backing.as_ptr().addr();
        let wrapper = wrapper.as_ptr().cast::<u8>();
        let mut entry = [0usize; 8];
        entry[0] = FIXED_KEY as usize;
        entry[6] = wrapper.addr(); // entry+0x30: companion; entry+0x38 is distinct.
        let (_, id, recipe) = unsafe {
            check_publication(entry.as_ptr().cast(), wrapper, *COMPANION_FACTORY as u32)
        }
        .unwrap();
        assert_eq!(id, 4);
        assert_eq!(recipe.factory_elf, *COMPANION_FACTORY as u32);
        assert_eq!((recipe.first_pass, recipe.last_pass), (0xb3, 0xb3));
    }

    #[test]
    fn fixed_optional_null_store_does_not_read_factory_description() {
        let key = FIXED_KEY;
        let accepted = unsafe {
            // ELF 0532D83E/848 skips the factory and passes null to the
            // common store at 0532D889. No descriptor/clear read is needed.
            skylinevice_publish_b2_b5_transient_attachment(
                std::ptr::null(),
                std::ptr::from_ref(&key).cast(),
                std::ptr::null(),
                *OPTIONAL_FACTORY,
                std::ptr::null(),
                std::ptr::null(),
            )
        };
        assert!(accepted);
    }
}

#[cfg(test)]
mod survey_stop_r3_1_tests {
    use super::*;

    #[test]
    fn recipes_resolve_by_key_and_factory_with_unique_ordinals() {
        let mut seen = [false; 10];
        for recipe in RECORDS.iter() {
            let found = recipe_for(recipe.key, recipe.factory_elf).unwrap();
            assert_eq!(found.ordinal, recipe.ordinal);
            assert!(!std::mem::replace(&mut seen[usize::from(recipe.ordinal)], true));
        }
        assert!(recipe_for(FIXED_KEY, *OPTIONAL_FACTORY as u32).is_none());
        assert!(recipe_for(0, *COLOR_FACTORY as u32).is_none());
    }

    #[test]
    fn companion_publication_accepts_any_nonzero_registry_id() {
        // Stop r3-1: the companion of the fixed record got stock ID 4.
        for stock_id in [2u16, 4, 0x11] {
            let mut backing = [0u8; 0x40];
            backing[0x10..0x12].copy_from_slice(&0x0981u16.to_le_bytes());
            backing[0x12..0x14].copy_from_slice(&stock_id.to_le_bytes());
            let mut wrapper = [0u8; 0x10];
            wrapper[8..16].copy_from_slice(&(backing.as_ptr() as usize).to_le_bytes());
            let mut entry = [0u8; 0x60];
            entry[..4].copy_from_slice(&FIXED_KEY.to_le_bytes());
            // R15 - 8 is the entry; the companion slot is R15 + 0x28.
            entry[0x30..0x38].copy_from_slice(&(wrapper.as_ptr() as usize).to_le_bytes());
            let (b, id, recipe) = unsafe {
                check_publication(entry.as_ptr(), wrapper.as_ptr(), *COMPANION_FACTORY as u32)
            }
            .unwrap();
            assert_eq!((b, id, recipe.ordinal), (backing.as_ptr(), stock_id, 2));
            // Wrong factory, wrong slot or zero ID still fail.
            assert!(unsafe { check_publication(entry.as_ptr(), wrapper.as_ptr(), *DEPTH_FACTORY as u32) }.is_err());
            backing[0x12..0x14].fill(0);
            assert!(unsafe {
                check_publication(entry.as_ptr(), wrapper.as_ptr(), *COMPANION_FACTORY as u32)
            }
            .is_err());
        }
    }
}
