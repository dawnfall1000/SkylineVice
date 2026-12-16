//! S1 LP glue in the primitive owners (spec
//! `docs/engine/native-renderer-spec/S1/spec.md` 1.2-1.3, contracts RL1-RL3).
//!
//! ELF VAs; PE RVA = VA + 0x10000.
//!
//! * [`retire_object`]: the one retire fan-out at the existing `002F2630`
//!   entry cut (`skylinevice_prim_texfamily_free` which 1). It unpublishes the
//!   object from every native owner map synchronously (count/stride shells,
//!   grid roots, ambient shells, texfamily backings) and purges its pending
//!   first-init entry. The Vulkan objects die in the lease `Drop` when the last
//!   recording that retained them completes; the tracker forgets a lease-owned
//!   VkImage there, not here.
//! * [`console_storage_bridge`]: the cut of the console storage branch of
//!   `ReleaseRetailBufferRoot 00C95770` (at 00C957FA) and
//!   `ReleaseTextureBackingReference 00C87990` (at 00C87A17), plus the identical
//!   arms at 002F2164 / 01BCBD6D / 040D425A / 0330C5BA, which free
//!   `+0x18` storage either into the command-segment owner release list
//!   (`[[rec+64]+0x12180]`) or through `RenderConfigurationBucketAllocator`
//!   vtable slot 2. Status: 0 replay stock, 1 skip both console arms (rejoin
//!   00C9582C / 00C87A49 / 002F2196 / 01BCBFD3 / 040D4522 / 0330C5EE),
//!   2 named refusal (focused UD2).
//!   The default typed grid arm at 002F0C1C rejoins at 002F0C4E.
//!   Its owned storage must follow the bucket release or refuse.
//!   The prior color backing at 01BC7EFE uses the texture reuse decision.
//!   Skipping native release rejoins registration at 01BC811E.
//!   At 03E935C2 the caller has already retired the native lease. Replay
//!   the guest bucket tail call at 03E935F1 or refuse the unsafe release.

use std::collections::HashSet;
use std::sync::Mutex;
use sv_frame::lifetime::{
    ConsoleStorage, ConsoleStorageInputs, bucket_allocator_index, console_storage_decision,
};

/// What the retire fan-out found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RetireReport {
    pub texfamily_backing: bool,
    pub first_init_purged: usize,
    /// A release of an object retired before and not re-published.
    pub repeated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetireKind {
    /// `002F2630 DestroyRetailResourceRegistrationAndAttachedView` (and its inlined copies).
    Registration,
}

/// Objects retired at least once whose address no owner re-published since (diagnostics).
static RETIRED: Mutex<Option<HashSet<(usize, usize)>>> = Mutex::new(None);
const RETIRED_CAP: usize = 1 << 16;

/// S1 1.3.1 retire: unpublish from every owner, purge the first-init queue, drop the
/// registry `Arc`s. Idempotent; never waits.
pub fn retire_object(image: usize, ptr: usize, kind: RetireKind) -> RetireReport {
    let RetireKind::Registration = kind;
    let mut report = RetireReport::default();
    if ptr == 0 {
        return report;
    }
    crate::startup_prim_misc::retire_count_store(image, ptr); // s686: stock count/stride shell
    crate::host_services::grid_root_retire_post_shell(image, ptr);
    crate::startup_prim_typedgrid::retire_ambient_shell(image, ptr);
    if let Some(backing) = crate::startup_prim_texfamily::resolve_backing(image, ptr) {
        report.first_init_purged = crate::startup_reader_chokes::purge_first_init(image, backing.image.image);
    }
    report.texfamily_backing = crate::startup_prim_texfamily::retire_backing(image, ptr);
    let mut retired = RETIRED.lock().unwrap_or_else(|e| e.into_inner());
    let set = retired.get_or_insert_with(HashSet::new);
    if report.texfamily_backing {
        if set.len() >= RETIRED_CAP {
            set.clear();
        }
        set.insert((image, ptr));
    } else if set.contains(&(image, ptr)) {
        report.repeated = true;
        sv_core::startup_guard_log::observe_once("lease double release", ptr as u64, || {
            format!("object {ptr:#x} reached 002F2630 again after its native lease was retired")
        });
    }
    report
}

/// A creating owner re-published `ptr` (clears the double-release diagnostic).
pub fn note_published(image: usize, ptr: usize) {
    if let Some(set) = RETIRED.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        set.remove(&(image, ptr));
    }
}

// ---------------------------------------------------- console storage branch

/// `true` when a native primitive owner owns the object at `ptr`.
pub type NativeObjectProbe = fn(usize, usize) -> bool;
static PROBES: Mutex<Vec<NativeObjectProbe>> = Mutex::new(Vec::new());

pub fn register_native_object_probe(probe: NativeObjectProbe) {
    let mut all = PROBES.lock().unwrap_or_else(|e| e.into_inner());
    if !all.iter().any(|p| *p as usize == probe as usize) {
        all.push(probe);
    }
}

pub fn is_native_object(image: usize, ptr: usize) -> bool {
    if crate::startup_prim_texfamily::resolve_backing(image, ptr).is_some() {
        return true;
    }
    let probes = PROBES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    probes.into_iter().any(|p| p(image, ptr))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleSite {
    /// 00C957FA in `ReleaseRetailBufferRoot`.
    BufferRoot,
    /// 00C87A17 in `ReleaseTextureBackingReference`.
    TextureBackingReference,
    /// 002F2164 in `DestroyRetailBufferWithOwnedVertexLayout`.
    BufferWithVertexLayout,
    /// 01BCBD6D, existing-object arm of `CreateRetailTextureBacking`.
    TextureBackingReuse,
    /// 040D425A, existing-object arm of `InitTransientTextureBackingNode`.
    TransientTextureBackingReuse,
    /// 0330C5BA in the shared nondeleting buffer cleanup at 0330C590.
    CameraConstantRecordBacking,
    /// 0386BC5A before the keyed buffer factory replaces the prior record.
    KeyedBufferPrior,
    /// 002F0C1C in `DestroyRetailTypedGridRootDefault` after entry retirement.
    TypedGridDefault,
    /// 01BC7EFE in 01BC7E10, after the +0x18 null and +0x10 mask 4 checks.
    ColorBackingPrior,
    /// 03E935C2 in `RemoveTransientPhysicalBackingRequest` after unlink.
    UnlinkedBacking,
}

pub const STOCK: u32 = 0;
pub const SKIP: u32 = 1;
pub const REFUSE: u32 = 2;

fn pe(image: usize, elf: usize) -> usize {
    image + elf + 0x10000
}

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

/// Inputs of the decision, read at the branch.
///
/// # Safety
/// `image` is the mapped title; `obj` is the live object held in RBX
/// (R12 at 040D425A, RDI at 0330C5BA and 03E935C2).
pub unsafe fn read_console_storage_inputs(image: usize, obj: usize) -> ConsoleStorageInputs {
    unsafe {
        let flags: u16 = rd(obj + 0x10);
        let base = sv_core::sym!("RendererLegacyStorageBaseInput");
        let bucket = sv_core::sym!("RenderConfigurationBucketAllocator");
        ConsoleStorageInputs {
            flags,
            storage: rd(obj + 0x18),
            pool_base: rd(pe(image, base)),
            // RendererLegacyStorageOffsetInput 0E3BEDA8 = base + 0x18 (00C95804 / 00C87A21 cmp).
            pool_len: rd(pe(image, base + 0x18)),
            // 00C95816/0C9581F: flags & 2 ? [0E7911B0] : [0E7911C0].
            allocator: rd(pe(image, bucket + 0x10 * bucket_allocator_index(flags))),
            native: is_native_object(image, obj),
        }
    }
}

pub fn console_storage_status(site: ConsoleSite, obj: usize, mut inputs: ConsoleStorageInputs) -> u32 {
    if matches!(site, ConsoleSite::KeyedBufferPrior | ConsoleSite::TypedGridDefault | ConsoleSite::UnlinkedBacking) {
        // A keyed VkBuffer lease does not identify the guest +0x18 allocation.
        // Native grid creators clear flags & 4, and 002F0BE0 already retires
        // the grid root before reaching this owned-storage arm. Likewise,
        // 03E93563 retires the native lease before replay into 03E935A0.
        // A record match cannot suppress the guest bucket release here.
        inputs.native = false;
    }
    match console_storage_decision(inputs) {
        ConsoleStorage::Stock => STOCK,
        ConsoleStorage::SkipNative => {
            // Creators must not write flags & 4 on native objects (S1 1.3.5); log the owner bug once.
            sv_core::startup_guard_log::observe_once("native object with console storage flag", obj as u64, || {
                format!("{site:?}: native object {obj:#x} carries flags {:#06x} (bit 2) with +0x18 {:#x}: console free skipped", inputs.flags, inputs.storage)
            });
            SKIP
        }
        ConsoleStorage::Refuse(why) => {
            eprintln!("SkylineVice {site:?} release of {obj:#x} (flags {:#06x}, +0x18 {:#x}) refused: {why}", inputs.flags, inputs.storage);
            REFUSE
        }
    }
}

/// `skylinevice_prim_texfamily_free` selectors 6 through 15 handle releases and storage replacement.
///
/// # Safety
/// As [`read_console_storage_inputs`].
pub unsafe fn console_storage_bridge(image: usize, site: ConsoleSite, obj: usize) -> u32 {
    if obj == 0 {
        return REFUSE;
    }
    let inputs = unsafe { read_console_storage_inputs(image, obj) };
    console_storage_status(site, obj, inputs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lp11_status_codes_follow_the_decision() {
        let base = ConsoleStorageInputs { flags: 4, storage: 0x9000, allocator: 0x1, ..Default::default() };
        assert_eq!(console_storage_status(ConsoleSite::BufferRoot, 1, base), STOCK);
        let pool = ConsoleStorageInputs { pool_base: 0x8000, pool_len: 0x2000, ..base };
        assert_eq!(console_storage_status(ConsoleSite::BufferRoot, 1, pool), REFUSE);
        assert_eq!(console_storage_status(ConsoleSite::TextureBackingReference, 1, ConsoleStorageInputs { native: true, ..pool }), SKIP);
        assert_eq!(console_storage_status(ConsoleSite::TextureBackingReference, 1, ConsoleStorageInputs { allocator: 0, ..base }), REFUSE);
        assert_eq!(console_storage_status(ConsoleSite::BufferWithVertexLayout, 1, base), STOCK);
        assert_eq!(console_storage_status(ConsoleSite::BufferWithVertexLayout, 1, pool), REFUSE);
        assert_eq!(console_storage_status(ConsoleSite::BufferWithVertexLayout, 1, ConsoleStorageInputs { native: true, ..pool }), SKIP);
        assert_eq!(unsafe { console_storage_bridge(0, ConsoleSite::BufferRoot, 0) }, REFUSE);
    }

    #[test]
    fn keyed_prior_object_identity_cannot_suppress_guest_release() {
        let site = ConsoleSite::KeyedBufferPrior;
        let bucket = ConsoleStorageInputs {
            flags: 4, storage: 0x9000, allocator: 1, native: true, ..Default::default()
        };
        assert_eq!(console_storage_status(site, 1, bucket), STOCK);
        assert_eq!(console_storage_status(site, 1, ConsoleStorageInputs { storage: 0, ..bucket }), STOCK);
        assert_eq!(console_storage_status(site, 1, ConsoleStorageInputs { allocator: 0, ..bucket }), REFUSE);
        let pool = ConsoleStorageInputs { pool_base: 0x8000, pool_len: 0x2000, ..bucket };
        assert_eq!(console_storage_status(site, 1, pool), REFUSE);
    }

    #[test]
    fn typed_grid_default_replays_owned_bucket_even_with_a_native_record() {
        let site = ConsoleSite::TypedGridDefault;
        for native in [true, false] {
            for flags in [4, 6] {
                let bucket = ConsoleStorageInputs {
                    flags, storage: 0x9000, allocator: 1, native, ..Default::default()
                };
                assert_eq!(console_storage_status(site, 1, bucket), STOCK);
                assert_eq!(console_storage_status(site, 1, ConsoleStorageInputs { allocator: 0, ..bucket }), REFUSE);
                let pool = ConsoleStorageInputs { pool_base: 0x8000, pool_len: 0x2000, ..bucket };
                assert_eq!(console_storage_status(site, 1, pool), REFUSE);
                assert_eq!(console_storage_status(site, 1, ConsoleStorageInputs { flags: flags & !4, ..pool }), STOCK);
                assert_eq!(console_storage_status(site, 1, ConsoleStorageInputs { storage: 0, ..pool }), STOCK);
            }
        }
    }

    #[test]
    fn unlinked_backing_keeps_guest_bucket_release_after_lease_retirement() {
        let site = ConsoleSite::UnlinkedBacking;
        for flags in [4, 6] {
            let bucket = ConsoleStorageInputs {
                flags, storage: 0x9000, allocator: 1, native: true, ..Default::default()
            };
            assert_eq!(console_storage_status(site, 1, bucket), STOCK);
            assert_eq!(console_storage_status(site, 1, ConsoleStorageInputs { allocator: 0, ..bucket }), REFUSE);
            let pool = ConsoleStorageInputs { pool_base: 0x8000, pool_len: 0x2000, ..bucket };
            assert_eq!(console_storage_status(site, 1, pool), REFUSE);
            assert_eq!(console_storage_status(site, 1, ConsoleStorageInputs { flags: flags & !4, ..pool }), STOCK);
            assert_eq!(console_storage_status(site, 1, ConsoleStorageInputs { storage: 0, allocator: 0, ..pool }), STOCK);
        }
    }

    #[test]
    fn color_prior_matches_texture_reuse_for_both_bucket_choices() {
        for flags in [4, 6] {
            let bucket = ConsoleStorageInputs {
                flags, storage: 0x9000, allocator: 1, ..Default::default()
            };
            let pool = ConsoleStorageInputs { pool_base: 0x8000, pool_len: 0x2000, ..bucket };
            for (inputs, expected) in [
                (bucket, STOCK),
                (ConsoleStorageInputs { allocator: 0, ..bucket }, REFUSE),
                (pool, REFUSE),
                (ConsoleStorageInputs { native: true, ..bucket }, SKIP),
                (ConsoleStorageInputs { native: true, ..pool }, SKIP),
                (ConsoleStorageInputs { storage: 0, native: true, ..bucket }, STOCK),
                (ConsoleStorageInputs { flags: flags & !4, native: true, ..pool }, STOCK),
            ] {
                for site in [ConsoleSite::ColorBackingPrior, ConsoleSite::TextureBackingReuse] {
                    assert_eq!(console_storage_status(site, 1, inputs), expected, "{site:?} flags={flags}");
                }
            }
        }
    }

    #[test]
    fn inline_storage_sites_share_the_lifetime_decision() {
        let base = ConsoleStorageInputs { flags: 4, storage: 0x9000, allocator: 1, ..Default::default() };
        for site in [ConsoleSite::BufferWithVertexLayout, ConsoleSite::TextureBackingReuse,
                     ConsoleSite::TransientTextureBackingReuse, ConsoleSite::CameraConstantRecordBacking] {
            assert_eq!(console_storage_status(site, 1, base), STOCK);
            let pool = ConsoleStorageInputs { pool_base: 0x8000, pool_len: 0x2000, ..base };
            assert_eq!(console_storage_status(site, 1, pool), REFUSE);
            assert_eq!(console_storage_status(site, 1, ConsoleStorageInputs { native: true, ..pool }), SKIP);
            assert_eq!(console_storage_status(site, 1, ConsoleStorageInputs { allocator: 0, ..base }), REFUSE);
            assert_eq!(unsafe { console_storage_bridge(0, site, 0) }, REFUSE);
        }
    }

    #[test]
    fn lp7_retire_purges_the_first_init_queue_and_repeats_are_noted() {
        use crate::startup_reader_chokes::{FreshTarget, Lease, pending_count, purge_first_init, register_fresh_target};
        use ash::vk;
        use std::sync::Arc;
        let base = 0x6_6600_0000usize;
        let image: vk::Image = vk::Handle::from_raw(0x66_0001);
        let lease: Lease = Arc::new(0u32);
        let target = FreshTarget {
            owner: "test",
            image_base: base,
            image,
            image_type: vk::ImageType::TYPE_2D,
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D { width: 4, height: 4, depth: 1 },
            range: vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 },
            usage: vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED,
            clear: None,
        };
        register_fresh_target(target, &lease).unwrap();
        assert_eq!(pending_count(base), 1);
        assert_eq!(purge_first_init(base, image), 1);
        assert_eq!(pending_count(base), 0);
        assert_eq!(purge_first_init(base, image), 0);
        // An object no owner knows: nothing retired, not a repeat.
        let report = retire_object(base, 0x1234_5670, RetireKind::Registration);
        assert_eq!(report, RetireReport::default());
        // Diagnostics of a repeated release.
        RETIRED.lock().unwrap().get_or_insert_with(HashSet::new).insert((base, 0x1234_5680));
        assert!(retire_object(base, 0x1234_5680, RetireKind::Registration).repeated);
        note_published(base, 0x1234_5680);
        assert!(!retire_object(base, 0x1234_5680, RetireKind::Registration).repeated);
    }
}
