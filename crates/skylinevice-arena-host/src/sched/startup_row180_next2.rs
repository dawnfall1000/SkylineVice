//! Row 180 next-stops, round 2: native fallbacks at engine CPU primitives whose
//! stock fill is skipped by native effect declarations.
//!
//! ELF VAs throughout; PE RVA = ELF + 0x10000. Static evidence plus x64
//! fixtures; nothing here is observed in a title boot.
//!
//! # `LookupClassedFxdbSemanticId` (`0299ADE0`)
//!
//! `0299ADE0(edi = hash, esi = class) -> ax` is a leaf: it probes the global
//! open-addressed semantic table `FxdbSemanticPrimaryClassTables` (`0E3A6AF8`,
//! 16 bytes per class: `u32` capacity, `u64` entry pointer; entries are
//! `{u32 hash, u16 id}`) and returns the registered `u16` id, or `0` when the
//! hash is absent (`0299AEA5`). Callers store the id (`mov [cell], ax`) and
//! the frame binders use it as a semantic slot.
//!
//! The table is filled only by the stock effect build: `RegisterClassedFxdbSemanticTable`
//! (`00FA3B80`) is called from `0851F805` / `0851F825` (`851E830`, primary and
//! inline-secondary semantics of every effect it builds), from `08513216`
//! (`8512C90`, materialised constants) and from `LoadMountedEffectDatabase`
//! (`08548274`, common semantics). A native effect declaration (every
//! `RequireRetailRegisteredShaderEffect` arm in rows 179/180) never runs
//! `851E830`, so the per-effect hashes are absent and ~785 direct callers in
//! the row-180 graph read `0`.
//!
//! One owner at the primitive entry serves every caller instead of one arm per
//! call site: the stock probe runs first (it stays authoritative wherever the
//! engine did register an id); only a stock miss (`0`) consults the mounted
//! full FXDB semantic registry (`EffectSemantics::lookup(class, hash)`, the
//! same registry the per-effect native owners use). The answer is never
//! fabricated: an unmounted catalog, `hash == 0`, a class that does not fit a
//! byte or an absent tuple keeps the stock `0`.
//!
//! # Keyed-target return words
//!
//! Direct callers of `0386A690` / `0386BC10` in the row-180 graph that are
//! neither patched nor admitted by `startup_prim_keyedtarget`, excluding the
//! hair extent bank `040B98F0` (its own installer) -- see
//! `target/handoff-row180-next2.md`.
//! The tables are data only; the integration line in the handoff adds them to
//! the keyed owner's admission. They are not consulted anywhere else.

use crate::sched::effect_services::full_effects;
use std::sync::atomic::{AtomicU32, Ordering};

const PE_SHIFT: usize = 0x10000;
/// Upper bound of retail ELF code (`plt_*` stubs start at `08F66580`).
static ELF_CODE_END: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Next2ElfCodeEnd"));

/// Stock entry hooked by `attach_ps5_row180_next2.py`.
#[allow(dead_code)]
pub(crate) static SEMANTIC_ENTRY: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("LookupClassedFxdbSemanticId") as u32);

/// Pure policy: the id to publish for a stock miss.
///
/// `lookup` is the mounted registry (`class`, `hash`). Returns `0` (keep the
/// stock miss) unless the tuple is well formed and registered.
pub(crate) fn fallback_id(
    hash: u32,
    class: u32,
    lookup: impl FnOnce(u8, u32) -> Option<u16>,
) -> u32 {
    if hash == 0 {
        return 0;
    }
    let Ok(class) = u8::try_from(class) else {
        return 0;
    };
    lookup(class, hash).map_or(0, u32::from)
}

/// Guest return word must be a call from inside the retail image's code.
pub(crate) fn caller_in_image(image: usize, guest_return: usize) -> bool {
    guest_return
        .checked_sub(image.wrapping_add(PE_SHIFT))
        .is_some_and(|elf| elf < (*ELF_CODE_END))
}

/// Stock misses seen / answered natively (witness for the first normal boot).
static MISSES: AtomicU32 = AtomicU32::new(0);
static ANSWERED: AtomicU32 = AtomicU32::new(0);

/// `(stock misses that reached Rust, misses answered from the mounted FXDB)`.
#[allow(dead_code)]
pub(crate) fn counters() -> (u32, u32) {
    (MISSES.load(Ordering::Relaxed), ANSWERED.load(Ordering::Relaxed))
}

fn mounted(class: u8, hash: u32) -> Option<u16> {
    let full = full_effects().ok()?;
    full.semantics().lookup(class, hash).map(|id| id.value())
}

/// Called by the entry thunk only after the stock probe returned `0`.
///
/// `RDI` = mapped image, `ESI` = hash, `EDX` = class, `RCX` = guest return word.
/// Returns the registered id (`1..=0xFFFF`) or `0` to keep the stock miss.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_next2_semantic(
    image: usize,
    hash: u32,
    class: u32,
    guest_return: usize,
) -> u32 {
    if image == 0 || !caller_in_image(image, guest_return) {
        return 0;
    }
    let id = std::panic::catch_unwind(|| fallback_id(hash, class, mounted)).unwrap_or(0);
    let miss = MISSES.fetch_add(1, Ordering::Relaxed) + 1;
    if id != 0 {
        let answered = ANSWERED.fetch_add(1, Ordering::Relaxed) + 1;
        // First sixteen answers and every power of two afterwards: enough to
        // confirm in a boot which effects relied on the fallback.
        if answered <= 16 || answered.is_power_of_two() {
            eprintln!(
                "ENGINE_ROW180_SEMANTIC_FALLBACK class={class} hash={hash:#010x} id={id:#06x} \
                 caller={:#010x} answered={answered} misses={miss}",
                guest_return.wrapping_sub(image.wrapping_add(PE_SHIFT))
            );
        }
    }
    id
}

/// `0386A690` direct callers (ELF return words) outside every existing owner.
/// Sorted and unique; disjoint from `startup_prim_keyedtarget::TEXTURE_RETURNS`.
pub(crate) const KEYED_TEXTURE_EXTRA: &[u32] = &[
    0x0386_ae21,
    0x0386_aeb2,
    0x0386_af16,
    0x0386_af7a,
    0x0386_afda,
    0x0386_b062,
    0x0386_b10d,
    0x0386_b171,
    0x0632_6e9a,
];

/// `0386BC10` direct callers (ELF return words) outside every existing owner.
pub(crate) static KEYED_BUFFER_EXTRA: std::sync::LazyLock<[u32; 1]> = std::sync::LazyLock::new(|| [sv_core::sym!("Row180PhG1AnchorsAnchor81") as u32]);

#[allow(dead_code)]
pub(crate) fn extra_keyed_caller(entry: u32, elf_return: u32) -> bool {
    use crate::startup_prim_keyedtarget::{BUFFER_ENTRY, TEXTURE_ENTRY};
    match entry {
        TEXTURE_ENTRY => elf_return == 0x0632_6E9A && extra_texture_return(elf_return),
        BUFFER_ENTRY => extra_buffer_return(elf_return),
        _ => false,
    }
}

pub(crate) fn extra_texture_return(elf_return: u32) -> bool {
    KEYED_TEXTURE_EXTRA.binary_search(&elf_return).is_ok()
}

#[allow(dead_code)]
pub(crate) fn extra_buffer_return(elf_return: u32) -> bool {
    KEYED_BUFFER_EXTRA.binary_search(&elf_return).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_refuses_malformed_tuples_and_keeps_absent_ids() {
        let always = |_c: u8, _h: u32| Some(0x1234u16);
        assert_eq!(fallback_id(0xdead_beef, 0, always), 0x1234);
        assert_eq!(fallback_id(0xdead_beef, 3, always), 0x1234);
        assert_eq!(fallback_id(0, 0, always), 0, "hash 0 is the stock early-out");
        assert_eq!(fallback_id(1, 0x100, always), 0, "class must fit a byte");
        assert_eq!(fallback_id(1, 0xffff_ffff, always), 0);
        assert_eq!(fallback_id(1, 0, |_, _| None), 0, "absent tuple stays a miss");
        let mut seen = None;
        let id = fallback_id(0x4e39_b2c1, 1, |c, h| {
            seen = Some((c, h));
            Some(7)
        });
        assert_eq!((id, seen), (7, Some((1, 0x4e39_b2c1))));
    }

    #[test]
    fn caller_must_return_into_retail_code() {
        let image = 0x1_4000_0000usize;
        let at = |elf: usize| image + PE_SHIFT + elf;
        assert!(caller_in_image(image, at(0x0252_f38e)));
        assert!(caller_in_image(image, at(0x08f6_657f)));
        assert!(!caller_in_image(image, at(*ELF_CODE_END)));
        assert!(!caller_in_image(image, image + PE_SHIFT - 1));
        assert!(!caller_in_image(image, 0));
        assert!(!caller_in_image(image, usize::MAX));
    }

    #[test]
    fn exports_refuse_without_an_image_or_foreign_caller() {
        assert_eq!(skylinevice_row180_next2_semantic(0, 1, 0, 0x1000), 0);
        let image = 0x2_0000_0000usize;
        // Foreign return word (provider code): no mounted-catalog lookup is attempted.
        assert_eq!(skylinevice_row180_next2_semantic(image, 1, 0, 0x10), 0);
    }

    #[test]
    fn keyed_tables_are_sorted_unique_and_disjoint() {
        for table in [KEYED_TEXTURE_EXTRA, &KEYED_BUFFER_EXTRA[..]] {
            assert!(table.windows(2).all(|w| w[0] < w[1]));
        }
        assert!(
            KEYED_TEXTURE_EXTRA
                .iter()
                .all(|r| KEYED_BUFFER_EXTRA.binary_search(r).is_err())
        );
        assert!(extra_texture_return(0x0632_6e9a));
        assert!(extra_buffer_return(sv_core::sym!("Row180PhG1AnchorsAnchor81") as u32));
        assert!(!extra_texture_return(0x0632_7370));
    }
}
