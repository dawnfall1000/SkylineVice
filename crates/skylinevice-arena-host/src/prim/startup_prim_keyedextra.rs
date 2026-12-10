//! Primitive owner `keyedextra` (round 21, p5): two engine producers that sit beside the
//! keyed render-target factory. ELF VAs; PE RVA = ELF + 0x10000. Static evidence (original
//! ELF, private IDA copy); nothing here is witnessed in a title boot.
//!
//! * `03868860 (first, last, prior, desc14, clearp, flags; xmm0)` is the keyed sampled/color
//!   texture creator used by `03868800` (c26 bank), `02750F2B/02750FFC` (trail-map group
//!   `02750D50`, r25 c4) and the
//!   decoration startup worker `0649AA30` (return words `0649ABFF/AC45/AC8C/ACCE/AD15`, flags
//!   `0x1A8`, first/last `1/2`). It calls `040D4180` (`InitTransientTextureBackingNode`: heap
//!   backing `+0x10 == 0x0981`, tag-2 planner node with the pass interval, sampled-view request
//!   in `0E3D1F08`) and wraps the backing through `01BC6FD0` (`+0x08` backing, `+0x13` format).
//!   It is the same producer as `0386A690` with `key = (last << 16) | first`, so the admitted
//!   callers reuse the keyedtarget publication (`publish_texture`: native Vulkan image under the
//!   backing identity through the shared transient registry). The c26 bank reaches it by the
//!   `03868845` tail jump with the `03868800` caller's return word: only the LUT call (`038648A5`,
//!   r26-s1) is admitted; the other bank calls belong to the armed C26 planner and replay stock. r25 c4: `02750F2B/02750FFC`
//!   (`row180_p3` only byte-checks them and guards the later trailmapRender bind; it never owned
//!   them) pass constant recipes: keys `0E/0F` and `10/11`, flags `0xA8`, 2D, 1 mip, 1 layer, no
//!   samples, formats `0x31`/`0x3D`, square extent from the shadow-resolution table, `prior` the
//!   previous result of the same call (null first, then a wrapper this owner published), xmm0 zero
//!   (`02750F2B`) or the scalar loaded at `02750F9B` (`02750FFC`). `publish_texture` re-derives the recipe from the stock backing
//!   and leaves stock on any mismatch. `xmm0` (the clear double read by
//!   `040D4180`) is forwarded to the stock call from the `_SAVE` vector block.
//! * `08514DC0` (`InternShaderStageCombination(vs, s2, s3, s4, ps, state, ...; [stack] stage
//!   indices)`) interns one 0x218-byte combination record keyed by a 64-bit hash of the stage
//!   shader objects; its console half is `sceAgcGetFusedShaderSize/FuseShaderHalves` at
//!   `085154BB/0851551A/0851556F/085155CE`. This owner records every interned combination
//!   (stage objects, state, hash, flags) keyed by the engine record, so native pipeline
//!   creation can enumerate every combination at its creation instead of at first draw. The
//!   stock record, the cache and the console fuse are untouched (see the handoff for the gated
//!   fuse cut). Registry reads re-validate the guest record (vtable, hash, live refcount).

use crate::startup_prim_keyedtarget::{KeyedHooks, TextureCall, publish_texture};
use crate::startup_output::startup_transient_transition as transient;
use anyhow::Result;
use std::collections::BTreeMap;
use std::sync::Mutex;

const PE: usize = 0x10000;
pub(crate) static SAMPLED_ENTRY: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("CreateKeyedSampledColorTexture") as u32);
// Stock fixture for the out-of-module test; runtime dispatch uses the symbol.
#[cfg(test)]
pub(crate) const INTERN_ENTRY: u32 = 0x0851_4dc0;

pub(crate) fn intern_entry_site() -> u32 {
    sv_core::sym!("InternShaderStageCombination") as u32
}
const STOCK: u32 = 0;
const DONE: u32 = 1;
const STOP: u32 = 2;
static COMBO_VTABLE_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimKeyedextraComboVtableElf"));

/// Return words of the admitted `03868860` calls (sorted): `02750F2B/FFC` (trail-map group,
/// r25 c4) and the `0649AA30` calls. Of the c26 bank (`03868845` tail jump) only the LUT
/// return word `038648A5` is admitted.
pub(crate) static SAMPLED_RETURNS: std::sync::LazyLock<[u32; 8]> = std::sync::LazyLock::new(|| {
    let mut returns = [
    sv_core::sym!("PrimKeyedextraAddress02750F30") as u32,
    sv_core::sym!("PrimKeyedextraAddress02751001") as u32,
    // r26-s1: the C26 LUT `0D6FF3F8` (key 0x6E0025, 128x128, engine 0x0A, 7 mips, usage
    // 0xA8) reaches `03868860` through the `03868800` tail jump, so the return word is the
    // `038648A0` call in `03864800`. Witnessed (r25-witness, quality 1, edi 1, esi 0x80).
    // Only reached while the C26 planner is disarmed or replays stock; the armed planner
    // skips `03864800` entirely, so there is no second owner. Stock runs first; the native
    // image is published under the stock backing (additive, stock readers unchanged).
    sv_core::sym!("PrimKeyedextraAddress038648A5") as u32,
    sv_core::sym!("PrimKeyedextraAddress0649ABFF") as u32,
    sv_core::sym!("PrimKeyedextraAddress0649AC45") as u32,
    sv_core::sym!("PrimKeyedextraAddress0649AC8C") as u32,
    sv_core::sym!("PrimKeyedextraAddress0649ACCE") as u32,
    sv_core::sym!("PrimKeyedextraAddress0649AD15") as u32,
];
    returns.sort_unstable();
    returns
});

mod spill {
    pub const RDI: usize = 0x20;
    pub const RSI: usize = 0x28;
    pub const RDX: usize = 0x30;
    pub const RCX: usize = 0x38;
    pub const R8: usize = 0x18;
    pub const R9: usize = 0x10;
    pub const RAX: usize = 0x40;
    pub const RET: usize = 0xd0;
    pub const ARG0: usize = 0xd8;
}

unsafe fn get<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { ((base + offset) as *const T).read_unaligned() }
}

/// `_SAVE` stores ymm`n` at `(spill & !0x1f) - 0x220 + 32 * n` (spill = RSP after the pushes).
unsafe fn saved_xmm_low(spill: usize, n: usize) -> f64 {
    unsafe { get::<f64>((spill & !0x1f) - 0x220, 32 * n) }
}

// ------------------------------------------------------------------ registry

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StageCombination {
    pub(crate) record: usize,
    /// Stage shader objects as passed: slot 0..4 = a1..a5 (null when absent).
    pub(crate) stages: [usize; 5],
    pub(crate) state: usize,
    pub(crate) hash: u64,
    pub(crate) stage_flags: u32,
    pub(crate) stage_count_tag: u8,
    pub(crate) generation: u64,
    pub(crate) caller: u32,
}

struct Registry {
    next_generation: u64,
    combos: BTreeMap<(usize, usize), StageCombination>,
}
static REGISTRY: Mutex<Registry> = Mutex::new(Registry { next_generation: 0, combos: BTreeMap::new() });

fn registry() -> std::sync::MutexGuard<'static, Registry> {
    REGISTRY.lock().unwrap_or_else(|e| e.into_inner())
}

/// Read and validate a stock combination record.
///
/// # Safety
/// `record` must be a readable guest address (checked for null/alignment here).
unsafe fn read_combination(image: usize, record: usize, caller: u32) -> Option<StageCombination> {
    if record == 0 || record % 8 != 0 {
        return None;
    }
    unsafe {
        // 08515646 increments dword +0x70. The high dword at +0x74
        // is the stage mask (see 08515220), not part of the refcount.
        if get::<usize>(record, 0) != image + PE + *COMBO_VTABLE_ELF || get::<u32>(record, 112) == 0 {
            return None;
        }
        let mut stages = [0usize; 5];
        stages[0] = get(record, 8);
        stages[1] = get(record, 16);
        stages[2] = get(record, 24);
        stages[3] = get(record, 32);
        stages[4] = get(record, 40);
        Some(StageCombination {
            record,
            stages,
            state: get(record, 96),
            hash: get(record, 104),
            stage_flags: get(record, 116),
            stage_count_tag: get(record, 120),
            generation: 0,
            caller,
        })
    }
}

fn publish_combination(image: usize, caller: u32, record: usize) -> Result<()> {
    let Some(mut combo) = (unsafe { read_combination(image, record, caller) }) else {
        return Ok(()); // stock returned null or a foreign object: nothing to record
    };
    let mut reg = registry();
    let key = (image, record);
    match reg.combos.get(&key) {
        Some(old) if old.hash == combo.hash && old.stages == combo.stages => return Ok(()),
        _ => {}
    }
    reg.next_generation += 1;
    combo.generation = reg.next_generation;
    reg.combos.insert(key, combo);
    Ok(())
}

/// Live combinations of `image`, re-validated against the guest records (a freed and reused
/// record fails the vtable/hash/refcount check and is dropped). Pipeline prebuild entry point.
pub(crate) fn stage_combinations(image: usize) -> Vec<StageCombination> {
    let mut reg = registry();
    let mut stale = Vec::new();
    let mut live = Vec::new();
    for (&(img, record), combo) in reg.combos.iter() {
        if img != image {
            continue;
        }
        match unsafe { read_combination(image, record, combo.caller) } {
            Some(now) if now.hash == combo.hash && now.stages == combo.stages => live.push(*combo),
            _ => stale.push((img, record)),
        }
    }
    for key in stale {
        reg.combos.remove(&key);
    }
    live
}

/// Device teardown: drop every record. Returns whether any were held.
pub(crate) fn retire_device() -> bool {
    let mut reg = registry();
    let live = !reg.combos.is_empty();
    reg.combos.clear();
    live
}

// --------------------------------------------------------------------- entry

type SampledFn = unsafe extern "sysv64" fn(u32, u32, usize, usize, usize, u32, f64) -> usize;
type InternFn = unsafe extern "sysv64" fn(usize, usize, usize, usize, usize, usize, f64, f64, usize) -> usize;

fn caller_of(image: usize, ret: usize) -> Option<u32> {
    u32::try_from(ret.checked_sub(image.checked_add(PE)?)?).ok()
}

fn retire_texture(image: usize, backing: usize) -> Result<()> {
    transient::retire_transient_texture(image as *const u8, backing)
}

const HOOKS: KeyedHooks = KeyedHooks {
    publish_texture: |image, backing, first, last, handle, views, lease| unsafe {
        transient::publish_transient_texture(
            image as *const u8,
            backing,
            first,
            last,
            handle,
            transient::TransientViews {
                sampled: views.sampled,
                storage: views.storage,
                attachment: views.attachment,
            },
            lease,
        )
    },
};

/// Thunk ABI of `attach_ps5_prim_keyedtarget.entry_thunk`: 0 replay stock, 1 handled (stock ran
/// once through `trampoline`, result stored in the spill RAX), else UD2.
///
/// # Safety
/// `spill` is the live `_SAVE` block, `trampoline` the emitted original-prologue continuation.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_keyedextra_entry(
    image: usize,
    entry: u32,
    spill: usize,
    trampoline: usize,
    _rbp: usize,
) -> u32 {
    if image == 0 || spill == 0 || trampoline == 0 {
        return STOP;
    }
    let reg = |at: usize| unsafe { get::<u64>(spill, at) };
    let Some(caller) = caller_of(image, reg(spill::RET) as usize) else {
        return STOCK;
    };
    match entry {
        candidate if candidate == *SAMPLED_ENTRY => {
            if (&*SAMPLED_RETURNS as &[u32]).binary_search(&caller).is_err() {
                return STOCK;
            }
            let (first, last) = (reg(spill::RDI) as u32, reg(spill::RSI) as u32);
            let call = TextureCall {
                key: (last << 16) | (first & 0xffff),
                prior: reg(spill::RDX) as usize,
                desc: reg(spill::RCX) as usize,
            };
            let stock: SampledFn = unsafe { std::mem::transmute(trampoline) };
            let wrapper = unsafe {
                stock(
                    first,
                    last,
                    call.prior,
                    call.desc,
                    reg(spill::R8) as usize,
                    reg(spill::R9) as u32,
                    saved_xmm_low(spill, 0),
                )
            };
            if wrapper != 0 && last <= 0xffff {
                // Null keeps the title's own failure path; a refusal leaves the stock record.
                let done = std::panic::catch_unwind(|| {
                    publish_texture(image, caller, &call, wrapper, &HOOKS, retire_texture)
                });
                // r27-t9: witness the outcome once per caller (03868860 had no success line).
                if crate::startup_witness_trace::enabled()
                    && crate::startup_witness_trace::first("keyedextra_publish", u64::from(caller))
                {
                    let state = match &done {
                        Ok(Ok(())) => "published".to_string(),
                        Ok(Err(e)) => format!("left_stock({e:#})"),
                        Err(_) => "panicked".to_string(),
                    };
                    crate::startup_witness_trace::emit(
                        "g9",
                        caller,
                        "keyedextra_publish",
                        format_args!("ret={caller:08X} backing={:#x} key={:#x} {state}", unsafe { get::<usize>(wrapper, 8) }, call.key),
                    );
                }
                match done {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => eprintln!("SkylineVice keyedextra sampled {caller:#010x} left stock: {e:#}"),
                    Err(_) => eprintln!("SkylineVice keyedextra sampled {caller:#010x} panicked; left stock"),
                }
            }
            unsafe { ((spill + spill::RAX) as *mut u64).write_unaligned(wrapper as u64) };
            DONE
        }
        candidate if candidate == intern_entry_site() => {
            let stock: InternFn = unsafe { std::mem::transmute(trampoline) };
            let record = unsafe {
                stock(
                    reg(spill::RDI) as usize,
                    reg(spill::RSI) as usize,
                    reg(spill::RDX) as usize,
                    reg(spill::RCX) as usize,
                    reg(spill::R8) as usize,
                    reg(spill::R9) as usize,
                    saved_xmm_low(spill, 0),
                    saved_xmm_low(spill, 1),
                    reg(spill::ARG0) as usize,
                )
            };
            if let Ok(Err(e)) = std::panic::catch_unwind(|| publish_combination(image, caller, record)) {
                eprintln!("SkylineVice keyedextra intern {caller:#010x}: {e:#}");
            }
            unsafe { ((spill + spill::RAX) as *mut u64).write_unaligned(record as u64) };
            DONE
        }
        _ => STOP,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_table_sorted_and_excludes_other_owners() {
        assert!((&*SAMPLED_RETURNS as &[u32]).binary_search(&(sv_core::sym!("PrimKeyedextraAddress02750F30") as u32)).is_ok());
        assert!((&*SAMPLED_RETURNS as &[u32]).binary_search(&(sv_core::sym!("PrimKeyedextraAddress02751001") as u32)).is_ok());
        assert!((&*SAMPLED_RETURNS as &[u32]).windows(2).all(|w| w[0] < w[1]));
        assert!((&*SAMPLED_RETURNS as &[u32]).binary_search(&(sv_core::sym!("PrimKeyedextraAddress038648A5") as u32)).is_ok());
        for owned in [sv_core::sym!("PrimKeyedextraAddress03868845") as u32, sv_core::sym!("PrimKeyedextraAddress03864939") as u32, sv_core::sym!("PrimKeyedextraAddress03864A1A") as u32] {
            assert!((&*SAMPLED_RETURNS as &[u32]).binary_search(&owned).is_err());
        }
        // r390: the ten colour chains of stock 0649AA30 (no dedicated cut at 0649ABB3 any
        // more) reach the shared publication through these five call returns.
        for ret in [0x0649_abffu32, 0x0649_ac45, 0x0649_ac8c, 0x0649_acce, 0x0649_ad15] {
            assert!((&*SAMPLED_RETURNS as &[u32]).binary_search(&ret).is_ok(), "{ret:08X}");
        }
    }

    fn record(image: usize, mem: &mut [u64; 0x40], hash: u64) -> usize {
        mem.fill(0);
        mem[0] = (image + PE + *COMBO_VTABLE_ELF) as u64;
        mem[1] = 0x1111;
        mem[5] = 0x5555;
        mem[12] = 0x6666; // +96 state
        mem[13] = hash; // +104
        mem[14] = (5u64 << 32) | 1; // +0x70 refcount, +0x74 flags
        mem[15] = 3; // +0x78 tag
        mem.as_ptr() as usize
    }

    #[test]
    fn registry_records_validates_and_drops_stale_records() {
        let image = 0x4000_0000usize;
        let mut mem = [0u64; 0x40];
        let rec = record(image, &mut mem, 0xabcdef);
        publish_combination(image, sv_core::sym!("PrimKeyedextraAddress0851FC75") as u32, rec).unwrap();
        let live = stage_combinations(image);
        assert_eq!(live.len(), 1);
        assert_eq!((live[0].stages[0], live[0].stages[4], live[0].state, live[0].hash), (0x1111, 0x5555, 0x6666, 0xabcdef));
        // Idempotent for the same stock cache hit.
        let generation = live[0].generation;
        publish_combination(image, sv_core::sym!("PrimKeyedextraAddress0851FC75") as u32, rec).unwrap();
        assert_eq!(stage_combinations(image)[0].generation, generation);
        assert_eq!((live[0].stage_flags, live[0].stage_count_tag), (5, 3));
        // A retired record can retain the stage mask, but must not be used.
        mem[14] &= 0xffff_ffff_0000_0000;
        assert!(stage_combinations(image).is_empty());
        mem[14] |= 1;
        publish_combination(image, sv_core::sym!("PrimKeyedextraAddress0851FC75") as u32, rec).unwrap();
        assert_ne!(stage_combinations(image)[0].generation, generation);
        // Record freed and reused with another hash: dropped on read.
        mem[13] = 0x99;
        assert!(stage_combinations(image).is_empty());
        // Foreign object (wrong vtable) is never recorded.
        mem[0] = 0;
        publish_combination(image, 0, rec).unwrap();
        assert!(stage_combinations(image).is_empty());
        assert!(!retire_device());
    }

    #[test]
    fn xmm_block_address_matches_save_layout() {
        // aligned = (spill & !0x1f) - 0x220; ymm0 at +0, ymm1 at +32.
        let mut buf = vec![0u8; 0x1000];
        let base = buf.as_mut_ptr() as usize;
        let spill = (base + 0x800) | 0x08; // misaligned like r11 after the pushes
        let aligned = (spill & !0x1f) - 0x220;
        unsafe {
            ((aligned) as *mut f64).write_unaligned(1.5);
            ((aligned + 32) as *mut f64).write_unaligned(2.5);
            assert_eq!(saved_xmm_low(spill, 0), 1.5);
            assert_eq!(saved_xmm_low(spill, 1), 2.5);
        }
    }
}
