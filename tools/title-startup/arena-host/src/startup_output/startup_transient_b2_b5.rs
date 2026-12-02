//! Nine transient records produced by ELF 0532D630 for the B2–B5 passes.
//! Realize the established attachment outputs at the original factory stores.

use super::SCENE_TARGETS;
use super::effect_bridge;
use super::startup_transient_transition::{TransientViews, publish_transient_texture};
use crate::renderer_memory::with_startup_device;
use crate::startup_targets::{
    AttachmentBinding, SceneAttachment, SceneTargetBatch, TransientSampledView,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

const DYNAMIC_KEY: u32 = 0x0d90_a8d1;
const FIXED_KEY: u32 = 0x625d_e99a;
const SCENE_TAIL_PRIMARY: usize = 0x0cd5_e250; // PE RVA.
const SCENE_TAIL_OWNER: usize = 17;
const MODE: usize = 0x0e39_4158;
const COLOR_FACTORY: u32 = 0x0532_d7f5;
const COMPANION_FACTORY: u32 = 0x0532_d82a;
const OPTIONAL_FACTORY: u32 = 0x0532_d873;
const DEPTH_FACTORY: u32 = 0x0532_d8e0;
const SECOND_ATTACHMENT_FACTORY: u32 = 0x0532_d96c;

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
            ensure!(
                !image.is_null() && unsafe { image.add(MODE).read() } == 0,
                "B2–B5 mode-one rebuild requires a contents-preservation contract"
            );
            ensure!(
                prior == 0,
                "B2–B5 replacement requires the original retirement edge"
            );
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
            DEPTH_FACTORY
        } else {
            u32::try_from(view_or_factory)?
        };
        let expected = match factory {
            COLOR_FACTORY | SECOND_ATTACHMENT_FACTORY => [1, 0, 1, 0x57, 0xff, 0, 1, 0, 0, 3],
            COMPANION_FACTORY => [1, 0, 1, 0x57, 0xff, 0, 1, 1, 0, 0],
            OPTIONAL_FACTORY => [1, 0, 1, 0x57, 0xff, 0, 1, 0, 0, 0],
            DEPTH_FACTORY => [1, 0, 1, 0x14, 0xff, 0, 1, 1, 0, 2],
            _ => anyhow::bail!("unexpected B2–B5 factory witness"),
        };
        ensure!(fields[4..] == expected, "B2–B5 factory recipe changed");
        let zero = if depth {
            unsafe { clear.cast::<u64>().read_unaligned() == 0 }
        } else {
            unsafe { clear.cast::<[u32; 4]>().read_unaligned() == [0; 4] }
        };
        ensure!(zero, "B2–B5 factory clear recipe changed");
        let extent = super::scene_extent(&fields);
        ensure!(
            extent.width != 0
                && extent.height != 0
                && (key != FIXED_KEY || (extent.width, extent.height) == (0x03e2, 0x0270)),
            "B2–B5 factory extent changed"
        );
        let (backing, id, recipe) = unsafe { check_publication(entry, wrapper) }?;
        ensure!(
            factory == recipe.factory_elf,
            "B2–B5 factory and stock identity differ"
        );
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
            let sampled = matches!(
                factory,
                DEPTH_FACTORY | COMPANION_FACTORY | SECOND_ATTACHMENT_FACTORY
            )
            .then(|| unsafe { primary.create_transient_sampled_view() })
            .transpose()?;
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
            "SkylineVice retained B2–B5 transient {id:02x} {}x{}",
            extent.width, extent.height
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
            .add(SCENE_TAIL_PRIMARY)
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

const fn recipe(
    fixed: bool,
    factory_elf: u32,
    entry_offset: u8,
    span: [u16; 2],
    geometry: [u8; 3],
) -> RecordRecipe {
    RecordRecipe {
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

const RECORDS: [RecordRecipe; 9] = [
    recipe(true, 0x0532_d7f5, 0x18, [0xb2, 0xb3], [0x57, 0xa8, 3]),
    recipe(true, 0x0532_d82a, 0x40, [0xb3, 0xb3], [0x57, 0x28, 0]),
    recipe(true, 0x0532_d8e0, 0x30, [0xb2, 0xb3], [0x14, 0x48, 2]),
    recipe(true, 0x0532_d96c, 0x48, [0xb3, 0xb3], [0x57, 0x28, 3]),
    recipe(false, 0x0532_d7f5, 0x18, [0xb4, 0xb5], [0x57, 0xa8, 3]),
    recipe(false, 0x0532_d82a, 0x40, [0xb5, 0xb5], [0x57, 0x28, 0]),
    recipe(false, 0x0532_d873, 0x20, [0xb4, 0xb5], [0x57, 0x28, 0]),
    recipe(false, 0x0532_d8e0, 0x30, [0xb4, 0xb5], [0x14, 0x48, 2]),
    recipe(false, 0x0532_d96c, 0x48, [0xb5, 0xb5], [0x57, 0x28, 3]),
];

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
    let (backing, id, recipe) = unsafe { check_publication(entry, wrapper) }?;
    ensure!(
        factory_elf == recipe.factory_elf && owner.backing == backing.addr(),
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
    match id {
        1 | 5 | 7 => ensure!(
            owner.views.attachment.is_some(),
            "stock transient {id:#x} has no attachment for the particle context"
        ),
        2 | 3 | 4 | 6 | 8 | 9 => ensure!(
            owner.views.attachment.is_some() && owner.views.sampled.is_some(),
            "stock transient {id:#x} requires separate attachment and sampled views"
        ),
        _ => unreachable!("checked publication admits IDs 01 through 09"),
    }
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
    }
}

unsafe fn check_publication(
    entry: *const u8,
    wrapper: *const u8,
) -> Result<(*const u8, u16, &'static RecordRecipe)> {
    ensure!(
        !entry.is_null() && !wrapper.is_null(),
        "missing stock transient publication"
    );
    let backing = unsafe { wrapper.add(8).cast::<*const u8>().read_unaligned() };
    ensure!(!backing.is_null(), "missing stock transient backing");
    let [kind, id] = unsafe { backing.add(0x10).cast::<[u16; 2]>().read_unaligned() };
    ensure!(kind == 0x0981, "unexpected stock transient kind");
    let recipe = id
        .checked_sub(1)
        .and_then(|index| RECORDS.get(usize::from(index)))
        .context("unexpected stock transient identity")?;
    let key = unsafe { entry.cast::<u32>().read_unaligned() };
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
