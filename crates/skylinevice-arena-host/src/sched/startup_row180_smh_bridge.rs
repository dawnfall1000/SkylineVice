//! Cold native SMH registry owner for row 180. No guest pool/effect pointers
//! are manufactured. The guest still owns its per-frame arena and its later
//! key-bank, phase and zero-mask work. See attach_ps5_row180_smh.py.

#[path = "startup_row180_smh_pool.rs"]
mod startup_row180_smh_pool;
#[path = "startup_row180_smh_registry.rs"]
mod startup_row180_smh_registry;

use crate::sched::effect_services::full_effects;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use startup_row180_smh_pool::{SmhInstancePool, SmhPoolError};
use startup_row180_smh_registry::SmhRegistry;
use std::io::Write;
use std::sync::{
    Mutex,
    atomic::{AtomicU8, Ordering},
};

// Hooks pass the staged PE module base; annotated global offsets are ELF VAs.
const PE_SHIFT: usize = 0x1_0000;
static CONFIG: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180SmhBridgeGlobal0E799608"));
const CAPACITY_KEY: u32 = 0xec72_813f;
static STOCK_POOL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180SmhBridgeGlobal0E676388"));
static STOCK_ALIASES: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180SmhBridgeGlobal0E6765F8"));
static STOCK_ALIAS_LEN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180SmhBridgeGlobal0E6765F4"));
static PHASE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180SmhBridgeGlobal0E67D849"));
static MIGRATION_BACKING: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180SmhBridgeGlobal0E676558"));
static MIGRATION_SLOTS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180SmhBridgeGlobal0E676560"));
static MIGRATION_LIVE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180SmhBridgeGlobal0E676568"));
static ACTIVE: std::sync::LazyLock<[usize; 3]> = std::sync::LazyLock::new(|| [sv_core::sym!("Row180SmhBridgeGlobal0E6765B4"), sv_core::sym!("Row180SmhBridgeImageGlobalsUsePeRvasWithoutTouchingElfOffsetDecoysImageOperand3"), sv_core::sym!("Row180SmhBridgeGlobal0E6765A4")]);

struct Owner {
    image: usize,
    _registry: SmhRegistry,
    pool: SmhInstancePool,
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

fn empty_capacity(pool: &SmhInstancePool, reported_active: u32) -> Result<u32, SmhPoolError> {
    let live_slots = pool.live_count();
    if reported_active != 0 || live_slots != 0 {
        return Err(SmhPoolError::NonEmpty {
            reported_active,
            live_slots,
        });
    }
    // Keep the stock frame arena allocation; maintain_empty() would allocate
    // a separate Rust scratch buffer that the guest cannot use.
    Ok(pool.capacity())
}

/// One-way publication until a real teardown is implemented. Used only by
/// byte-checked guest guards; zero is the untouched stock route.
#[unsafe(no_mangle)]
pub static skylinevice_row180_smh_native: AtomicU8 = AtomicU8::new(0);

// SAFETY: the installed cuts provide the pinned image and these offsets are
// mapped guest scalar fields. Registration/maintenance follow the title's
// scheduler phases; the lock serializes native operations, not guest writers.
unsafe fn read<T: Copy>(base: *const u8, offset: usize) -> T {
    unsafe { base.add(offset).cast::<T>().read_volatile() }
}

unsafe fn read_global<T: Copy>(image: *const u8, elf_va: usize) -> T {
    unsafe { read(image, elf_va + PE_SHIFT) }
}

unsafe fn write_global<T>(image: *mut u8, elf_va: usize, value: T) {
    unsafe { image.add(elf_va + PE_SHIFT).cast::<T>().write_volatile(value) };
}

/// Replay the read-only hashed config lookup in 03947560. Null config or bucket
/// storage is not a missing key; it is an invalid producer input.
unsafe fn configured_capacity(config: *const u8) -> Result<Option<i32>> {
    ensure!(!config.is_null(), "missing SMH config table");
    let buckets: u32 = unsafe { read(config, 0x10) };
    if buckets == 0 {
        return Ok(None);
    }
    let table: *const u8 = unsafe { read(config, 8) };
    ensure!(!table.is_null(), "missing SMH config buckets");
    let bucket = (CAPACITY_KEY % buckets) as usize;
    let mut node: *const u8 = unsafe { read(table, bucket * 8) };
    // Bound a corrupt/cyclic chain instead of spinning in the startup job.
    for _ in 0..4096 {
        if node.is_null() {
            return Ok(None);
        }
        if unsafe { read::<u32>(node, 0) } == CAPACITY_KEY {
            return Ok(Some(unsafe { read(node, 4) }));
        }
        node = unsafe { read(node, 8) };
    }
    anyhow::bail!("unbounded SMH config bucket chain")
}

unsafe fn guest_empty(image: *const u8) -> Result<u32> {
    ensure!(
        unsafe {
            read_global::<usize>(image, (*STOCK_POOL)) == 0
                && read_global::<usize>(image, (*STOCK_ALIASES)) == 0
                && read_global::<u32>(image, (*STOCK_ALIAS_LEN)) == 0
                && read_global::<u32>(image, sv_core::sym!("Row180SmhBridgeGlobal0E6765B0")) == 0 // 0626E579 record-table walk
        },
        "SMH stock pool/aliases already published"
    );
    ensure!(
        unsafe {
            read_global::<u8>(image, (*PHASE)) == 0
                && read_global::<usize>(image, (*MIGRATION_BACKING)) == 0
                && read_global::<usize>(image, (*MIGRATION_SLOTS)) == 0
                && read_global::<u64>(image, (*MIGRATION_LIVE)) == 0
        },
        "SMH migration phase/backing is not cold"
    );
    Ok(ACTIVE
        .map(|site| unsafe { read_global::<u32>(image, site) })
        .into_iter()
        .fold(0, |a, b| a | b))
}

unsafe fn publish_init_scalars(image: *mut u8, frame: u32, wave_available: bool) {
    // 03947E56 and 03947EC8 (final aggregate after stage-pointer checks).
    unsafe { write_global(image, sv_core::sym!("Row180SmhBridgeGlobal0E67D848"), 1_u8) };
    unsafe { write_global(image, sv_core::sym!("Row180SmhBridgeGlobal0E676730"), u8::from(wave_available)) };
    // 03948BF4–03948C55: invalidate history without discarding the original
    // frame selection or setting any active count as a completion receipt.
    unsafe { write_global(image, sv_core::sym!("Row180SmhBridgeGlobal0E676729"), 0_u8) };
    unsafe { write_global(image, sv_core::sym!("Row180SmhBridgeGlobal0E67672B"), 0_u8) };
    unsafe { write_global(image, sv_core::sym!("Row180SmhBridgeGlobal0E676650"), [0_u32; 4]) };
    let stamp = frame.wrapping_sub(255);
    for site in [sv_core::sym!("Row180SmhBridgeGlobal0E676718"), sv_core::sym!("Row180SmhBridgeGlobal0E67671C"), sv_core::sym!("Row180SmhBridgeGlobal0E676720")] {
        unsafe { write_global(image, site, stamp) };
    }
    unsafe { write_global(image, sv_core::sym!("Row180SmhBridgeGlobal0E67672A"), 2_u8) };
}

/// # Safety
/// SysV bridge at the row-180 call to 03947E20, after native hair recipe
/// admission. `frame` is from the checked title TLS-selected frame scalar.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_smh(image: *mut u8, frame: u32) -> u32 {
    effect_bridge_result("row 180 SMH registration", || {
        ensure!(!image.is_null(), "missing SMH image");
        let mut owner = OWNER.lock().ok().context("SMH owner lock")?;
        ensure!(owner.is_none(), "SMH recreation is not ported");
        ensure!(unsafe { guest_empty(image)? } == 0, "nonempty SMH admission");
        ensure!(unsafe { read_global::<u8>(image, sv_core::sym!("Row180SmhBridgeGlobal0E67D848")) } == 0, "SMH registration was requested previously");
        let config = unsafe { read_global::<*const u8>(image, (*CONFIG)) };
        let pool = SmhInstancePool::new(unsafe { configured_capacity(config)? })?;
        let full = full_effects()?;
        let registry = SmhRegistry::build(full.full_catalog(), full.semantics())?;
        let wave = registry.wave_available();
        let capacity = pool.capacity();
        // Transaction commits only after all fallible work completed.
        unsafe { publish_init_scalars(image, frame, wave) };
        *owner = Some(Owner { image: image.addr(), _registry: registry, pool });
        skylinevice_row180_smh_native.store(1, Ordering::Release);
        let _ = writeln!(std::io::stderr(), "SkylineVice published row 180 SMH registry, empty pool capacity {capacity}, wave={wave}");
        Ok(1)
    }).unwrap_or(2)
}

/// # Safety
/// Only the byte-checked maintenance cuts may call this, with the original
/// image and before the title leaves its serialized frame-update phase.
/// 0 = stock; (1 << 32) | capacity = native; MAX = reject. A capacity of zero
/// is distinct from stock and a native failure may never take stock fallback.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_smh_empty_capacity(image: *const u8) -> u64 {
    if skylinevice_row180_smh_native.load(Ordering::Acquire) == 0 {
        return 0;
    }
    effect_bridge_result("row 180 SMH empty maintenance", || {
        let owner = OWNER.lock().ok().context("SMH owner lock")?;
        let owner = owner.as_ref().context("missing native SMH owner")?;
        ensure!(owner.image == image.addr(), "SMH image owner mismatch");
        let active = unsafe { guest_empty(image)? };
        Ok((1_u64 << 32) | u64::from(empty_capacity(&owner.pool, active)?))
    })
    .unwrap_or(u64::MAX)
}

/// Value half of a draw-effect map entry (`025244F0` returns `slot + 8`): the effect pointer,
/// a flags word and, at `+0xC`, the technique selector byte.
#[repr(C)]
struct DrawEntry {
    effect: u64,
    flags: u32,
    selector: u8,
    pad: [u8; 3],
}

/// Stock treats a null effect (and selector `0xFF`) as "nothing to warm" at `02524450` /
/// `025244AB`; this is the only entry the cold registry can publish.
static COLD_DRAW_ENTRY: DrawEntry = DrawEntry { effect: 0, flags: 0, selector: 0xFF, pad: [0; 3] };

/// `smh_draw_%d` effect map lookup (`025244F0`) at the two warm-only call sites `02524448` and
/// `025244A3`. The stock map at `0E6766B8/C0` is filled only by the stock registry initializer
/// (`03947E20`); the cold native registry replaces that call, so the map stays empty
/// (capacity 0) and stock dereferences the null result. Returns the cold entry only for an
/// empty map under the native owner; 0 = replay the stock lookup (never reached with an
/// unowned or populated map).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_smh_draw_entry(capacity: u32) -> usize {
    cold_draw_entry(skylinevice_row180_smh_native.load(Ordering::Acquire) != 0, capacity)
}

fn cold_draw_entry(native: bool, capacity: u32) -> usize {
    if capacity != 0 || !native {
        return 0;
    }
    std::ptr::from_ref(&COLD_DRAW_ENTRY).addr()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_globals_use_pe_rvas_without_touching_elf_offset_decoys() -> Result<()> {
        let mut storage = vec![0_u64; 0x0e7b_0000 / 8];
        let image = storage.as_mut_ptr().cast::<u8>();
        unsafe {
            image.add((sv_core::sym!("Row180SmhBridgeImageGlobalsUsePeRvasWithoutTouchingElfOffsetDecoysImageOperand1") + 0x10000)).cast::<u32>().write(99);
            image.add((sv_core::sym!("Row180SmhBridgeImageGlobalsUsePeRvasWithoutTouchingElfOffsetDecoysImageOperand2") + 0x10000)).write(77);
            assert_eq!(guest_empty(image)?, 0);
            image.add((sv_core::sym!("Row180SmhBridgeImageGlobalsUsePeRvasWithoutTouchingElfOffsetDecoysImageOperand3") + 0x10000)).cast::<u32>().write(3);
            assert_eq!(guest_empty(image)?, 3);

            publish_init_scalars(image, 7, true);
            assert_eq!(image.add((sv_core::sym!("Row180SmhBridgeGlobal0E67D848") + 0x10000)).read(), 1);
            assert_eq!(image.add(sv_core::sym!("Row180SmhBridgeGlobal0E67D848")).read(), 77);
            assert_eq!(
                image.add((sv_core::sym!("Row180SmhBridgeGlobal0E676718") + 0x10000)).cast::<u32>().read(),
                7_u32.wrapping_sub(255),
            );
        }
        Ok(())
    }

    #[test]
    fn original_config_chain_not_a_default_override() -> Result<()> {
        let key = u64::from(CAPACITY_KEY);
        let mut wanted = [key | (37_u64 << 32), 0];
        let other = [99_u64, wanted.as_ptr() as u64];
        let mut buckets = [0_u64; 3];
        buckets[CAPACITY_KEY as usize % 3] = other.as_ptr() as u64;
        let mut table = [0_u64, buckets.as_ptr() as u64, 3];
        let resolve = |t: &[u64; 3]| unsafe { configured_capacity(t.as_ptr().cast()) };
        assert_eq!(resolve(&table)?, Some(37));
        wanted[0] = key;
        assert_eq!(resolve(&table)?, Some(0));
        wanted[0] = key | (u64::from(u32::MAX) << 32);
        assert_eq!(resolve(&table)?, Some(-1));
        assert_eq!(wanted[0] as u32, CAPACITY_KEY);
        table[2] = 0;
        assert_eq!(resolve(&table)?, None);
        table[1] = 0;
        table[2] = 3;
        assert!(resolve(&table).is_err());
        Ok(())
    }

    #[test]
    fn stock_route_never_reads_or_requires_a_native_image() {
        assert_eq!(
            unsafe { skylinevice_row180_smh_empty_capacity(std::ptr::null()) },
            0
        );
    }

    #[test]
    fn empty_admission_requires_both_guest_and_native_occupancy_to_be_zero() -> Result<()> {
        let mut pool = SmhInstancePool::new(Some(1))?;
        assert_eq!(empty_capacity(&pool, 0), Ok(1));
        assert!(empty_capacity(&pool, 1).is_err());
        let live = pool.insert(0, ())?;
        assert!(empty_capacity(&pool, 0).is_err());
        assert_eq!(pool.retire(live), Some(()));
        assert_eq!(empty_capacity(&pool, 0), Ok(1));
        Ok(())
    }
    #[test]
    fn cold_draw_entry_is_owner_and_empty_map_qualified() {
        assert_eq!(cold_draw_entry(false, 0), 0);
        assert_eq!(cold_draw_entry(true, 16), 0);
        let entry = cold_draw_entry(true, 0);
        assert_ne!(entry, 0);
        let bytes = unsafe { std::slice::from_raw_parts(entry as *const u8, 16) };
        assert_eq!(bytes[..8], [0; 8]);
        assert_eq!(bytes[0xC], 0xFF);
    }

}
