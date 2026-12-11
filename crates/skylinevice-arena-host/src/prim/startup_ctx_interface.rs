//! Native compute ownership at renderer-context vtable slots +68/+90/+168.
//!
//! A +C60 Rust stage is an identity, not a guest shader object. The three
//! entries share one bounded, synchronous producer scope, keyed by mapped
//! image/context/wrapper and the exact selected stage. No Rust pointer is
//! installed in the guest stage cache at ctx+10. The stock arm replays the
//! original entry, including stage comparison, callbacks and rollover.
//!
//! The scope is deliberately not opened from an arbitrary +68 caller. Some
//! sibling slots have unported readers and several water inputs are bound
//! *before* +68. A producer must own that interval and its native receipt.
#![allow(dead_code)] // producer admission still awaits the retail bind/receipt join

#[path = "startup_ctx_water_readback.rs"]
pub(crate) mod water_readback;

use crate::startup_effect_readiness::StageId;
use crate::startup_output::startup_row180_passtables::native_compute_stage;
use crate::startup_reader_chokes::Recording;
use anyhow::{Context, Result, ensure};
use std::{cell::RefCell, sync::Arc};

pub(crate) static SET_STAGE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| {
    (sv_core::sym!("SetRendererComputeStageAndUpdateDirtyGroups")) as u32
});
pub(crate) static USER_GRAPHICS: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("CtxInterfaceWindowsAnchor2")) as u32);
pub(crate) static USER_COMPUTE: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("CtxInterfaceWindowsAnchor3")) as u32);
pub(crate) static DISPATCH_GRAPHICS: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("RetailGfxContextDispatch")) as u32);
pub(crate) static DISPATCH_COMPUTE: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("CtxInterfaceWindowsAnchor5")) as u32);
static DISPATCH_COMPUTE_DIRTY_MASK: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("CtxInterfaceDispatchComputeDirtyMask09AB6828")
    });
const PE_BIAS: usize = 0x10000;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lane {
    Graphics,
    Compute,
}

impl Lane {
    fn from_entry(entry: u32) -> Result<Self> {
        match entry {
            value if [*USER_GRAPHICS, *DISPATCH_GRAPHICS].contains(&value) => Ok(Self::Graphics),
            value if [*USER_COMPUTE, *DISPATCH_COMPUTE].contains(&value) => Ok(Self::Compute),
            _ => anyhow::bail!("unknown ctx interface entry {entry:#x}"),
        }
    }

    fn vtable(self) -> usize {
        match self {
            Self::Graphics => sv_core::sym!("RetailGfxContextWrapperVtable"),
            Self::Compute => sv_core::sym!("RtSceneHooksPsrVtablesTable9"),
        }
    }

    pub(crate) const fn mirror(self) -> usize {
        match self {
            Self::Graphics => 0x1e248,
            Self::Compute => 0x1e6a8,
        }
    }
}

pub(crate) struct Dispatch<'a> {
    pub(crate) groups: [u32; 3],
    /// Value dwords only; the engine's SRT pointers are never Vulkan push data.
    pub(crate) user: &'a [u32; 16],
    pub(crate) return_elf: u32,
}

type Recorder = dyn Fn(&mut Recording<'_>, &Dispatch<'_>) -> Result<()> + Send + Sync;

pub(crate) struct ComputeScope {
    pub(crate) image: usize,
    pub(crate) wrapper: usize,
    pub(crate) context: usize,
    pub(crate) lane: Lane,
    pub(crate) stage: usize,
    pub(crate) id: StageId,
    pub(crate) set_return: u32,
    pub(crate) user_returns: &'static [u32],
    pub(crate) dispatch_returns: &'static [u32],
    /// Base of the stock four-value publication, derived at the producer. None
    /// means this stage/caller may not call +90. Not the SRT root SGPR.
    pub(crate) user_base: Option<u8>,
    /// Bounds of the live stock reference table, only when that owner has
    /// supplied them. A nonnull legacy ref without these bounds stops.
    pub(crate) legacy_segments: Option<std::num::NonZeroU32>,
    /// From the selected shader/producer, not the previous stock stage's
    /// cached ctx+1E240/+1E6A0 dispatch flag (stock updates it in the flush).
    pub(crate) dispatch_enabled: bool,
    pub(crate) record: Arc<Recorder>,
}

struct Active {
    scope: Arc<ComputeScope>,
    selected: bool,
    user: [u32; 16],
}

thread_local! {
    static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) };
}

/// Claim one proved engine compute interval, not a cache keyed by a recycled
/// address. The selected stage and user values do not escape the interval.
///
/// # Safety
/// The producer owns this context on this thread until `body` returns. It
/// must lower any sibling setters/reads that still expect a stock stage or
/// console resource, supply verified enable/start-dword/return contracts,
/// preserve native bind and completion dependencies and exclude legacy stock
/// use of the native shadow within the scope. `initial_user` is CPU input
/// from that exact producer (it must not contain guest pointer roots).
pub(crate) unsafe fn with_compute_scope<T>(
    scope: Arc<ComputeScope>,
    initial_user: [u32; 16],
    body: impl FnOnce() -> T,
) -> Result<T> {
    ensure!(
        scope.image != 0 && scope.wrapper != 0 && scope.context != 0,
        "null ctx interface identity"
    );
    ensure!(
        native_compute_stage(scope.image, scope.stage)
            .is_some_and(|(_, _, id, shell)| !shell && id == scope.id),
        "scope does not name a published native compute stage"
    );
    // +90 reads its base from [stage+F6]; +168 consumes the linked tables.
    // n1's FXDB link is what 0851FA08 would have stored at stage+F0..+FB.
    let link = crate::startup_native_pass_slots::native_compute_link(scope.image, scope.stage)?
        .context("native compute stage has no FXDB link")?;
    ensure!(
        scope.user_base == user_base_from_layout(&link.user)?,
        "producer four-word base {:?} differs from the linked stage layout {:02x?}",
        scope.user_base,
        link.user
    );
    ensure!(
        !scope.dispatch_returns.is_empty() && scope.set_return != 0,
        "unbounded ctx interface scope"
    );
    ACTIVE.with(|cell| {
        let mut active = cell.try_borrow_mut()?;
        ensure!(active.is_none(), "nested context-interface scope");
        *active = Some(Active {
            scope,
            selected: false,
            user: initial_user,
        });
        Ok::<(), anyhow::Error>(())
    })?;
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            let active = ACTIVE.with(|cell| cell.borrow_mut().take());
            drop(active);
        }
    }
    let _reset = Reset;
    Ok(body())
}

/// Base of the four values the `+90` setters publish. `0195D31C` (compute) and the graphics twin
/// read it from `[stage+0xF6]`; `0851FA08` stores the stage's user layout at `+0xF0..+0xFB`, so it
/// is layout byte 6 (value base) with byte 7 the value count. 0xFF = the stage has no values and
/// no `+90` call may target it. The setter always writes four dwords, so any other count refuses.
pub(crate) fn user_base_from_layout(
    layout: &[u8; crate::startup_native_pass_slots::USER_LAYOUT_BYTES],
) -> Result<Option<u8>> {
    match (layout[6], layout[7]) {
        (0xFF, _) => Ok(None),
        (base, 4) if base <= 12 => Ok(Some(base)),
        (base, count) => anyhow::bail!(
            "stage layout publishes {count} values at dword {base}; the +90 setter writes four"
        ),
    }
}

unsafe fn read<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

unsafe fn write<T>(p: usize, value: T) {
    unsafe { (p as *mut T).write_unaligned(value) }
}

/// Replay the CPU mutations of the four-word setter. `0195D3E5`/`0195D533`
/// locate an 0x50-byte backing record by arena segment quotient (a ref can
/// point within a segment). Its +38/+40 link joins the original retirement
/// list, *not* the Vulkan lease. Preflight every touched ref and deduplicate
/// shared backing records before changing any guest field.
unsafe fn publish_user(
    image: usize,
    context: usize,
    lane: Lane,
    start: usize,
    data: [u32; 4],
    legacy_segments: Option<std::num::NonZeroU32>,
) -> Result<()> {
    ensure!(start <= 12, "invalid stock user-data mirror offset {start}");
    let mirror = context + lane.mirror();
    let refs = mirror + 0x40;
    let mut releases = [(0usize, 0u32); 3];
    let mut end = 0;
    let mut retire_count = 0;
    let guest = image + PE_BIAS;
    for i in start / 2..=(start + 3) / 2 {
        let pointer = unsafe { read::<usize>(refs + i * 8) };
        if pointer == 0 {
            continue;
        }
        let limit =
            legacy_segments.context("nonnull ref without admitted legacy ref arena bounds")?;
        let base =
            unsafe { read::<usize>(guest + sv_core::sym!("RendererLegacyStorageBaseInput")) };
        let table = unsafe {
            read::<usize>(guest + sv_core::sym!("CtxInterfaceGraphicsDescriptorTable0E3BED98"))
        };
        let stride = unsafe {
            read::<u32>(guest + sv_core::sym!("CtxInterfaceGraphicsDescriptorStride0E3BEDA4"))
        } as usize;
        let delta = pointer
            .checked_sub(base)
            .context("legacy user-data ref precedes arena")?;
        ensure!(
            base != 0 && table != 0 && stride != 0,
            "missing stock user-data ref arena"
        );
        let segment = u32::try_from(delta / stride)
            .context("legacy user-data ref index exceeds stock width")?;
        ensure!(
            segment < limit.get(),
            "legacy user-data ref exceeds admitted table"
        );
        let record = table
            .checked_add(segment as usize * 0x50 + 0x40)
            .map(|last| last - 0x40)
            .context("legacy user-data record overflow")?;
        let count = releases[..end]
            .iter()
            .rev()
            .find(|(p, _)| *p == record)
            .map_or_else(
                || unsafe { read::<u32>(record + 0x20) },
                |(_, count)| *count,
            );
        ensure!(count > 0, "retired legacy user-data ref {record:#x}");
        releases[end] = (record, count - 1);
        retire_count += u32::from(count == 1);
        end += 1;
    }
    let tail_field = context + 0x12180;
    let mut tail = unsafe { read::<usize>(tail_field) };
    let count_field = context + 0x12188;
    let retired = unsafe { read::<u32>(count_field) }
        .checked_add(retire_count)
        .context("legacy user-data retire count overflow")?;
    ensure!(
        retire_count == 0 || tail != 0,
        "missing legacy user-data retirement tail"
    );
    unsafe {
        for (record, count) in releases.into_iter().take(end) {
            write(record + 0x20, count);
            if count == 0 {
                write::<usize>(record + 0x40, 0);
                write(tail, record);
                tail = record + 0x38;
            }
        }
        if retire_count != 0 {
            write(tail_field, tail);
            write(count_field, retired);
        }
        for i in start / 2..=(start + 3) / 2 {
            write::<usize>(refs + i * 8, 0);
        }
        write(mirror + 4 * start, data);
        // Scalar min followed by vpminud on the next eight words.
        for i in 0..9 {
            let p = mirror + 0x80 + 4 * i;
            write(p, read::<u32>(p).min(start as u32));
        }
    }
    Ok(())
}

unsafe fn bridge(
    image: usize,
    entry: u32,
    wrapper: usize,
    args: [usize; 4],
    ret: usize,
) -> Result<u32> {
    let return_elf = ret
        .checked_sub(image + PE_BIAS)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);
    let scoped = ACTIVE.with(|cell| {
        cell.borrow()
            .as_ref()
            .filter(|a| a.scope.image == image && a.scope.wrapper == wrapper)
            .map(|a| (a.scope.clone(), a.selected, a.user))
    });
    let Some((scope, selected, mut user)) = scoped else {
        if wrapper == 0 {
            return Ok(STOCK);
        }
        let stage = if entry == *SET_STAGE {
            args[0]
        } else {
            let ctx = unsafe { read::<usize>(wrapper + 8) };
            if ctx == 0 {
                return Ok(STOCK);
            }
            unsafe { read::<usize>(ctx + 0x10) }
        };
        if let Some((name, _, id, false)) = native_compute_stage(image, stage) {
            match (return_elf, name, id.ordinal) {
                (resolved_return, "ShallowWaterSim", 1409)
                    if resolved_return
                        == (sv_core::sym!("CtxInterfaceShallowWaterSimSetupReturn0284687F"))
                            as u32 =>
                {
                    anyhow::bail!(
                        "CS 1409 selected outside its 02846300 producer scope (skylinevice_water_readback_producer not installed or declined)"
                    )
                }
                (resolved_return, "ShallowWaterSim", 1430)
                    if resolved_return
                        == (sv_core::sym!("CtxInterfaceShallowWaterSimDispatchReturn0195D1D7"))
                            as u32 =>
                {
                    anyhow::bail!(
                        "ShallowWaterSim v38 CS 1430 memmove needs an admitted source/destination pair and lowering"
                    )
                }
                _ => anyhow::bail!(
                    "no producer scope for {name} compute stage {}-{}",
                    id.family,
                    id.ordinal
                ),
            }
        }
        return Ok(STOCK);
    };
    let ctx = unsafe { read::<usize>(wrapper + 8) };
    ensure!(
        ctx == scope.context
            && unsafe { read::<usize>(wrapper) } == image + PE_BIAS + scope.lane.vtable(),
        "ctx interface wrapper identity changed"
    );
    if entry == *SET_STAGE {
        ensure!(
            scope.stage == args[0] && scope.set_return == return_elf,
            "unowned stage select within native scope"
        );
        ACTIVE.with(|cell| {
            cell.borrow_mut()
                .as_mut()
                .context("missing ctx interface scope")?
                .selected = true;
            Ok::<(), anyhow::Error>(())
        })?;
        return Ok(NATIVE);
    }
    ensure!(
        selected && Lane::from_entry(entry)? == scope.lane,
        "native stage not selected on this lane"
    );
    let vals = args.map(|arg| arg as u32);
    if [*USER_GRAPHICS, *USER_COMPUTE].contains(&entry) {
        ensure!(
            scope.user_returns.contains(&return_elf),
            "unowned four-word setter return"
        );
        let start = usize::from(scope.user_base.context("missing four-word setter base")?);
        unsafe {
            publish_user(image, ctx, scope.lane, start, vals, scope.legacy_segments)?;
        }
        user[start..start + 4].copy_from_slice(&vals);
        ACTIVE.with(|cell| {
            cell.borrow_mut()
                .as_mut()
                .context("missing ctx interface scope")?
                .user = user;
            Ok::<(), anyhow::Error>(())
        })?;
        return Ok(NATIVE);
    }
    ensure!(
        scope.dispatch_returns.contains(&return_elf),
        "unowned direct dispatch return"
    );
    let mut dirty = unsafe { read::<u64>(ctx + 0x20) };
    if scope.lane == Lane::Compute {
        dirty &= unsafe { read::<u64>(image + PE_BIAS + *DISPATCH_COMPUTE_DIRTY_MASK) };
        dirty |= unsafe { read::<u64>(ctx + 0x123b8) };
    }
    ensure!(
        dirty & 0x300_0000_0000 == 0 || unsafe { read::<usize>(ctx + 0x121a0) } == 0,
        "pending stock callback is not owned by the native compute scope"
    );
    if scope.dispatch_enabled {
        let request = Dispatch {
            groups: [vals[0], vals[1], vals[2]],
            user: &user,
            return_elf,
        };
        ensure!(
            crate::startup_output::deferred_recorder(image, ctx, &mut |rec| (scope.record)(
                rec, &request
            ))?,
            "native ctx dispatch has no matching active recording"
        );
    }
    // CPU publication common to both stock wrappers. Do not clear stock dirty
    // flags; the native recorder did not upload any legacy register cache.
    unsafe { write::<u8>(ctx + 0x12124, 1) };
    Ok(NATIVE)
}

/// Common SysV x64 bridge for five vtable targets. 0 replays the original
/// prologue, 1 returns to the original caller, any other result is a trap.
///
/// # Safety
/// The installer must pass the original wrapper, live arguments and return
/// word from the five byte-checked function entries.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ctx_interface_entry(
    image: usize,
    entry: u32,
    wrapper: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    ret: usize,
) -> u32 {
    match std::panic::catch_unwind(|| unsafe { bridge(image, entry, wrapper, [a, b, c, d], ret) }) {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!(
                "SkylineVice ctx interface ELF {entry:#010x}, caller {:#010x}: {err:#}",
                ret.saturating_sub(image + PE_BIAS)
            );
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice ctx interface ELF {entry:#010x} panicked");
            STOP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ShallowWaterSim compute layouts from the n1 FXDB census (`r55-n1-pass-slots.tsv`): pass 14
    /// (CS 1409, readback; `+68`/`+168` only) has no values, pass 38 (CS 1430, `+90` at 0195D20B /
    /// 0195D269) has four values after the table-1 pointer pair.
    #[test]
    fn ctx_user_base_follows_compute_link_layout() -> Result<()> {
        let none = 0xFF;
        let readback = [none, 0, none, none, none, none, none, 0, none, 0, none, 0];
        let memmove = [none, 0, none, none, none, none, 2, 4, none, 0, none, 0];
        assert_eq!(user_base_from_layout(&readback)?, None);
        assert_eq!(user_base_from_layout(&memmove)?, Some(2));
        // The setter writes four dwords: other counts or an overflowing base refuse.
        let mut three = memmove;
        three[7] = 3;
        assert!(user_base_from_layout(&three).is_err());
        let mut high = memmove;
        high[6] = 13;
        assert!(user_base_from_layout(&high).is_err());
        Ok(())
    }
}
