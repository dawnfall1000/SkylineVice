//! Native owner of the nonempty ordered child begin `00514750 -> 0050E380`
//! (ELF VA; PE RVA = VA + 0x10000). Static evidence from the original ELF only.
//!
//! With both HAL contexts null the stock begin is CPU-safe up to two reads:
//!
//! * `0050E49E -> 0050DFB0`: the `+0x158` callback walk, the zero surface-stack
//!   refusal `0050E064 -> 0050E2E1` (kept stock), the CPU resets at
//!   `0050E08C..0050E0A4`, the null-checked colour refresh `0050E0AD`, the
//!   `+0x2A8/+0x2B0` mode setter (`0050E320` null-checks `+9BA0`) and the
//!   `+0x1F8` store `0050E110` are all stock. `0050E138` is the inlined
//!   `08CF7C50(hal, 1, 0)` (only taken when HAL vslot `+0x2C8` is that method);
//!   it reads `+9BA0` unconditionally. Its logical writes are the depth/stencil
//!   id `u16 hal+9F56 -> ctx+1221E` (dirty bit 20), the stencil reference `0 ->
//!   ctx+12218` (bit 25), the colour id `u16 hal[+9F02 + 2*idx] -> ctx+12228`
//!   with `idx = (hal+210 ? 0x14 : 0) + hal+20C` (`+123B2 |= 0x20`), and when
//!   `hal+200 != 3` the raster id `u8 hal[+9F68 + hal+200] -> ctx+1221C`
//!   (bit 19). Its CPU writes are `hal+1F8 = 1, +1FC = 0`, `+204 = +208 =
//!   hal+200`; `0050E1F0` then sets flag 4 and returns true.
//! * `0050E4AB` (begin success): `ctx+124C8` (bound index object) is cleared
//!   with dirty bit 24, the previous `ctx+1222D` primitive code is saved in
//!   `hal+9F6B`, and primitive 4 is selected (dirty bit 18 unless cached).
//!   `hal+9F6B` is **not** a colour mask: `03F78F76`, `005135B7` and
//!   `08CF7AFF` store the `0xFF` "nothing saved" sentinel and `00513582` /
//!   `08CF7AC6` restore `ctx+1222D` from it. The null context has no current
//!   primitive, so the native begin saves nothing and leaves `hal+9F6B` as is.
//!
//! The native owner records those values keyed by the selected child record,
//! the `00514670` producer frame and the ordered target. It writes no legacy
//! context cell and seeds neither `+258` nor `+9BA0`. Every other caller,
//! frame chain or non-null context replays stock or takes the focused stop.
//!
//! Material and draw-time precedence (static, `01A238B0`): the material path
//! resolves the linked pass at `01A23A3B..5A` and publishes `ctx+125D8 =
//! effect+C70 + 24*pass`. When that record's flag byte `+0xA & 0xF` is nonzero,
//! `01A242C3..01A243BD` overrides the begin state: bit 0 raster `+6`, bit 1 depth
//! `+7 (+0x100 if bit 6)`, bit 3 stencil reference `+9`, bit 2 colour `+8
//! (+0x100 if bit 7)`. [`BeginState::with_pass_override`] applies exactly that.
use anyhow::{Context, Result, bail, ensure};

use super::{OrderedUiTarget, WORKER_CONTEXT, effect_bridge_result, ordered_ui_target};

#[path = "startup_sf_end_flush.rs"]
mod end_flush;

const PE: usize = 0x10000;
static CHILD_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiContextBuildChildViewportSite122") + PE); // 00512E63 -> 00514670
static BEGIN_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiContextChildViewportAnchorsAnchor75") + PE); // 00514750 -> 0050E380
static SURFACE_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiContextChildBeginSitesSite83") + PE); // 0050E49E -> 0050DFB0
/// HAL vslots whose stock identities make `0050E380`/`0050DFB0` take the
/// inlined, null-checked arms (`0050E3AA`, `0050DFF*`, `0050E07C`, `0050E0EE`,
/// `08EE8243`, `0050E12B`, `00514747`).
static HAL_SLOTS: std::sync::LazyLock<[(usize, usize); 6]> = std::sync::LazyLock::new(|| {
    [
        (0x80, sv_core::sym!("UiContextChildBeginHalMethod0050E380")),
        (0x118, sv_core::sym!("UiContextAdmitNoWorkDrawSite124")),
        (0x288, sv_core::sym!("UiContextChildBeginHalMethod08CF7900")),
        (0x2a8, sv_core::sym!("UiContextChildBeginHalMethod08EE8230")),
        (0x2b0, sv_core::sym!("UiContextChildBeginHalMethod0050E320")),
        (0x2c8, sv_core::sym!("UiContextChildBeginHalMethod08CF7C50")),
    ]
});
/// `0050E4D3`: the begin's temporary primitive code.
pub(crate) const BEGIN_PRIMITIVE: u8 = 4;
const NO_SAVED_PRIMITIVE: u8 = 0xff;
/// `00513566`: HAL vslot `+88` (end) inlined as `00511EA0` + primitive restore.
static END_METHOD: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiContextChildBeginHalEnd"));
/// `00511EF2`: HAL vslot `+D0`, the inlined CPU cache tail.
static CACHE_TAIL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiContextAdmitNoWorkDrawSite125"));

/// Fixed-function ids the stock begin publishes into the legacy context.
/// Ids index the interned tables used by `engine_state` (colour `0E389002`,
/// depth/stencil `0E385E9A`, raster `0E384CFC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BeginState {
    pub depth_stencil: u16,
    pub stencil_reference: u32,
    pub colour: u16,
    /// `None` when `hal+200 == 3`: `0050E1CE` leaves `ctx+1221C` untouched.
    pub raster: Option<u8>,
    /// `None` until `0050E4AB` (index object cleared, primitive 4 selected).
    pub primitive: Option<u8>,
}

impl BeginState {
    /// `0050E138..0050E1EA` on a CPU snapshot of the HAL fields it reads.
    pub(crate) fn surface(
        depth_stencil: u16,
        colour_table: impl Fn(usize) -> u16,
        flag_210: u8,
        selector_20c: u32,
        raster_select: u32,
        raster_table: impl Fn(usize) -> u8,
    ) -> Result<Self> {
        ensure!(raster_select <= 3, "unrecognized raster selector {raster_select}");
        let index = if flag_210 != 0 { 0x14 } else { 0 } + selector_20c as usize;
        ensure!(index <= 0x28, "colour selector {index:#x} outside the HAL table");
        Ok(Self {
            depth_stencil,
            stencil_reference: 0,
            colour: colour_table(index),
            raster: (raster_select != 3).then(|| raster_table(raster_select as usize)),
            primitive: None,
        })
    }

    /// `01A242C3..01A243BD`: the linked pass override record (24 bytes).
    /// Applied by the material owner (`startup_sf_child_material.rs`).
    pub(crate) fn with_pass_override(self, record: &[u8; 24]) -> Self {
        let flags = record[0xa];
        let mut state = self;
        if flags & 1 != 0 {
            state.raster = Some(record[6]);
        }
        if flags & 2 != 0 {
            state.depth_stencil = u16::from(record[7]) + if flags & 0x40 != 0 { 0x100 } else { 0 };
        }
        if flags & 8 != 0 {
            state.stencil_reference = u32::from(record[9]);
        }
        if flags & 4 != 0 {
            state.colour = u16::from(record[8]) + if flags & 0x80 != 0 { 0x100 } else { 0 };
        }
        state
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// `0050DFB0` returned true natively; `0050E4AB` still pending.
    Surface,
    /// `0050E380` returned true natively (`00514755` takes the success arm).
    Begun,
    /// Gate kind 1 at `00513576` admitted the stock `00511EA0` end; the
    /// `0051357B` primitive restore join is pending.
    Ending,
}

/// Native receipt of one child begin. Retired at the `0051357B` end join
/// ([`arm_end`] then op 2) or with its record scope.
#[derive(Clone, Copy)]
#[allow(dead_code, reason = "the material consumer is a separate cut")]
pub(super) struct Receipt {
    target: OrderedUiTarget,
    hal: usize,
    producer: usize,
    child: usize,
    state: BeginState,
    stage: Stage,
    /// `01A23A60` material of the current draw (stock `ctx+121D8/+125D8`).
    material: Option<super::child_material::SfChildMaterial>,
}

impl Receipt {
    #[allow(dead_code, reason = "read by the material owner")]
    pub(super) fn begun_state(&self, hal: usize) -> Option<BeginState> {
        (self.stage == Stage::Begun && self.hal == hal).then_some(self.state)
    }
}

unsafe fn read<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

unsafe fn write<T: Copy>(address: usize, value: T) {
    unsafe { (address as *mut T).write_unaligned(value) }
}

/// Exact return chain: hooked frame -> `0050E380` -> `00514670` -> parent.
/// Returns `(producer RBP, parent RBP, selected child record)`.
unsafe fn chain(image: usize, begin_rbp: usize) -> Result<(usize, usize, usize)> {
    ensure!(begin_rbp != 0, "missing ordered child begin frame");
    let producer: usize = unsafe { read(begin_rbp) };
    ensure!(
        unsafe { read::<usize>(begin_rbp + 8) } == image + *BEGIN_RETURN && producer != 0,
        "child begin has another caller"
    );
    let parent: usize = unsafe { read(producer) };
    ensure!(
        unsafe { read::<usize>(producer + 8) } == image + *CHILD_RETURN
            && parent != 0
            && super::is_ordered_parent(image, parent),
        "child begin is outside the ordered child producer"
    );
    // 005146A4 spills the selected record; 00514716 reloads it.
    let child: usize = unsafe { read(producer - 0x70) };
    ensure!(child != 0, "missing selected child record");
    Ok((producer, parent, child))
}

/// r125 (AGENTS.md "Let the game's code run"): describe a state that differs
/// from the mapped shape once and continue.
fn observe(what: &'static str, key: u64, text: impl FnOnce() -> String) {
    sv_core::startup_guard_log::observe_once(what, key, || format!("{}; continues", text()));
}

unsafe fn check_hal(image: usize, hal: usize) -> Result<u32> {
    // KEEP-b: these cuts replace windows that dereference the console context;
    // with a live context the native half must not run.
    ensure!(
        unsafe { read::<usize>(hal + 0x9ba0) } == 0,
        "child begin with a legacy context"
    );
    let vt: usize = unsafe { read(hal) };
    if vt != 0 {
        for (slot, elf) in *HAL_SLOTS {
            let got = unsafe { read::<usize>(vt + slot) };
            if got != image + PE + elf {
                observe("Scaleform child begin HAL method", slot as u64, || {
                    format!("HAL {hal:#x} vslot +{slot:#x} is {got:#x}, mapped {:#x}", image + PE + elf)
                });
            }
        }
    }
    let flags: u32 = unsafe { read(hal + 0x5c) };
    // r82c: u8 hal+9F00 is not a pending flush. Its only writers are 0050E380
    // itself (0 at 0050E3B7 on entry, 1 at 0050E471 after the default render
    // target block), the inlined twin 08CF7900 (0 at entry, 1 at 08CF794D) and the
    // constructor (03F78F6F). 1 is the stock value inside BeginScene after the
    // default target push (stock probe sf12 at 0050E109: +9F00 = 1); 0 when the
    // block was skipped (non-empty surface stack). It has no console meaning and
    // is no longer checked. +9F6B (saved ctx primitive, 0xFF = none) still must be
    // clear: the null context saved nothing.
    let saved = unsafe { read::<u8>(hal + 0x9f6b) };
    if saved != NO_SAVED_PRIMITIVE {
        observe("Scaleform child begin saved primitive", u64::from(saved), || {
            format!("HAL {hal:#x} +9F6B = {saved:#x} (mapped 0xFF)")
        });
    }
    Ok(flags)
}

/// `00511F02..15` + `005122FB..005123A8`: the inlined `01A1E6F0` frame-owner
/// tail of EndDisplay (tracker = HAL+9DD0, vptr `RetailScaleformHalFrameOwnerVtable`).
///
/// r90: every draw in a display stores the tracker's current frame owner
/// (`[tracker+60]` = HAL+9E30) into the cache entries it binds; the first draw
/// creates it (`01A21141 -> 01A21726`) because `018E4AB4` arms `[tracker+80]`
/// (HAL+9E50) on every movie submit, and `018E4AF9` sets `[tracker+78]`
/// (HAL+9E48) to `2 - bit29([HAL+58])`, so a draw-bearing display always ends
/// here with a pending owner in stock too (stock r9 `end_tail` sampled only the
/// first, empty displays). The tail is CPU refcount and pool work: pop a pooled
/// owner (`[tracker+98][--[tracker+94]]`) or allocate one (`0050D8B0`,
/// vptr `ScaleformRefCountedBatch_Vtable`, `+10` = tracker), stamp it with the
/// frame counter `[tracker+A0]`, AddRef (vslot +10), Release the display's owner
/// (vslot +18, at zero back to the pool), push the new owner into the newest
/// frame node's slot array (`GrowRetailScaleformOwnerSlotArray`) and clear the
/// current. Retirement is by frame counter only (`08CF9660`: owner frame +
/// `[tracker+A8]` >= `[tracker+A0]`; BeginFrame `0050A610` increments it,
/// EndFrame `01A23300` retires), never a console label. Admit exactly those
/// object identities; anything else stays the focused stop, with its values.
unsafe fn end_cache_tail_is_cpu_only(image: usize, hal: usize) -> Result<()> {
    unsafe {
        let tracker = hal + 0x9dd0;
        let stage = read::<i32>(tracker + 0x78);
        let current: usize = read(tracker + 0x60);
        if stage > 2 || current == 0 {
            return Ok(());
        }
        let at = |va: usize| image + PE + va;
        let owner_vt = at(sv_core::sym!("ScaleformRefCountedBatch_Vtable"));
        let is_owner = |object: usize| -> bool {
            object != 0
                && read::<usize>(object) == owner_vt
                && read::<usize>(owner_vt + 0x10) == at(sv_core::sym!("RetainRetailScaleformFrameOwner"))
                && read::<usize>(owner_vt + 0x18) == at(sv_core::sym!("ReleaseRetailScaleformFrameOwner"))
                && read::<usize>(object + 0x10) == tracker
        };
        let pooled = read::<u32>(tracker + 0x94) as usize;
        let pool_top = if pooled == 0 { 0 } else { read::<usize>(read::<usize>(tracker + 0x98) + 8 * (pooled - 1)) };
        let list = tracker + 0x10;
        let node: usize = read(list);
        let current_vt: usize = read(current);
        ensure!(
            read::<usize>(tracker) == at(sv_core::sym!("RetailScaleformHalFrameOwnerVtable"))
                && is_owner(current)
                && read::<i32>(current + 0xc) >= 1
                && (pooled == 0 || is_owner(pool_top))
                && (read::<usize>(tracker + 0x18) == list || node != 0),
            "end cache tail 005122FB has an unanalyzed pending object: [HAL+9E48] {stage}, [HAL+9E30] {current:#x} \
             vptr {current_vt:#x} (expected {owner_vt:#x}), refs {}, pool {pooled} top {pool_top:#x}, tracker vptr {:#x}",
            read::<i32>(current + 0xc),
            read::<usize>(tracker)
        );
        Ok(())
    }
}

/// `00511F1B..0051208D`: the end releases the bottom stack entry's target.
/// Stock reaches a destructor only through a final release: `00512126`
/// (entry), `0051217F` (target texture, whose `+28` child can cascade into
/// `00504A80 -> 01A19F10`), `005121D8` (holder reference) or `005123EB`
/// (`[holder+28]+10` word). Admit only the analyzed method identities and
/// counts that keep every release non-final; otherwise this is the first
/// unmet operation of the end.
unsafe fn end_stack_release_is_refcount_only(image: usize, hal: usize) -> Result<()> {
    if unsafe { read::<usize>(hal + 0x1b0) } == 0 {
        return Ok(()); // 00511F23 -> 0051208D
    }
    let entries: usize = unsafe { read(hal + 0x1a8) };
    let entry: usize = unsafe { read(entries) };
    if entry == 0 {
        return Ok(()); // 0051245A: only [entries+330] = 0
    }
    let method = |object: usize, slot: usize| -> usize { unsafe { read(read::<usize>(object) + slot) } };
    let (add_ref, release) = (image + PE + 0x0050_4fd0, image + PE + 0x0050_aa40);
    ensure!(
        method(entry, 0x10) == add_ref
            && method(entry, 0x18) == release
            && unsafe { read::<i32>(entry + 8) } >= 1,
        "end stack entry has unanalyzed reference methods or no reference"
    );
    let holder: usize = unsafe { read(entry + 0x18) };
    if holder == 0 {
        return Ok(()); // 0051244B
    }
    let texture: usize = unsafe { read(holder + 8) };
    if texture == 0 {
        return Ok(());
    }
    ensure!(
        method(texture, 0x10) == add_ref && method(texture, 0x18) == release,
        "end target texture has unanalyzed reference methods"
    );
    let view: usize = unsafe { read(texture + 0x28) };
    if view != 0 {
        // 005124BB/005124D5: an AddRef/00504A80 pair, never final.
        ensure!(unsafe { read::<i32>(view + 8) } >= 1, "dead end target view");
    }
    if unsafe { read::<u32>(texture + 0xc) } != 5 {
        return Ok(()); // 005124E2: only the paired temporary reference
    }
    ensure!(
        method(holder, 0x10) == image + PE + 0x08d0_4980 && method(holder, 0x18) == image + PE + 0x08cf_82e0,
        "end target holder has unanalyzed release methods"
    );
    let texture_refs: i32 = unsafe { read(texture + 8) };
    if texture_refs < 2 {
        // r83: the BeginDisplay default target. 0050E700 builds a kind-5 surface
        // (vt 0A3E6028, +18 = +28 = 0) owned only by the holder, so the end's
        // AddRef (00511F8E) / holder drop (00512006) / release (00512060) is
        // final every display in stock and 0051217F destroys it: inlined
        // 08CF71D0 when vslot +8 is that method, which stamps vtables, skips
        // the +28 (00504A80) and +18 (vcall +8) children when null and frees the
        // 0x30 object to its pool (0050ACC0). That is CPU-only exactly when both
        // children are null; the regular records it wrapped are not touched
        // (the holder's depth record drop is the separate 0051201A check below).
        ensure!(
            texture_refs == 1
                && unsafe { read::<usize>(texture) } == image + PE + 0x0a3e_6028
                && method(texture, 8) == image + PE + 0x08cf_71d0
                && unsafe { read::<usize>(texture + 0x18) } == 0
                && view == 0
                && super::sf_default_target::holder_is_selected_default(holder)?,
            "end would destroy a stack target texture that is not the CPU-only default surface (0051217F; refs {texture_refs})"
        );
    }
    let resource: usize = unsafe { read(holder + 0x28) };
    ensure!(
        resource == 0 || unsafe { read::<i16>(resource + 0x10) } >= 2,
        "end would free the stack target resource (005123EB; first unmet operation)"
    );
    Ok(())
}

/// Gate kind 1 at `00513576` with `flags & 6 == 6`: the matching end of a
/// native begin. Status 4 runs the stock `00511EA0` with its exact return
/// `0051357B`; the CPU stack release `00511F1B..0051208D`, the flag-4 clear
/// `0051208D` and the `+158` walk stay stock. `hal+9F6B` must still be the
/// `0xFF` sentinel: the native begin saved no context primitive.
pub(super) fn arm_end(image: usize, hal: usize, parent: usize) -> Result<u32> {
    let flags = unsafe { check_hal(image, hal)? };
    // r125: the stock end 00511EA0 (status 4) is CPU code: its method
    // identities, the frame-owner tail and the stack release are described,
    // not required. r320 (G1): so is the flush interval; its draws enter
    // 01A1FFA0 stock and reach its hal_draw cuts (startup_sf_end_flush).
    if flags & 6 != 6 {
        observe("Scaleform child end flags", u64::from(flags), || format!("HAL {hal:#x} end with flags {flags:#x}"));
    }
    let vt: usize = unsafe { read(hal) };
    if vt != 0
        && (unsafe { read::<usize>(vt + 0x88) } != image + PE + *END_METHOD
            || unsafe { read::<usize>(vt + 0xd0) } != image + PE + *CACHE_TAIL)
    {
        observe("Scaleform child end HAL methods", vt as u64, || format!("HAL {hal:#x} vtable {vt:#x}: +88/+D0 differ from the mapped end"));
    }
    if let Err(error) = unsafe { end_cache_tail_is_cpu_only(image, hal) } {
        observe("Scaleform child end cache tail", hal as u64, || format!("{error:#}"));
    }
    if let Err(error) = unsafe { end_stack_release_is_refcount_only(image, hal) } {
        observe("Scaleform child end stack release", hal as u64, || format!("{error:#}"));
    }
    unsafe { end_flush::observe_end_flush(image, hal) };
    let target = ordered_ui_target(image, parent)?;
    with_scope(image, parent, target, |slot| {
        match slot.as_mut() {
            Some(receipt) if receipt.stage == Stage::Begun && receipt.hal == hal && receipt.target.frame() == target.frame() => {
                receipt.stage = Stage::Ending;
            }
            other => {
                // No native begin to end: the stock end still runs; its draws
                // enter the 01A1FFA0 cuts, whose material owner (with_begun)
                // names the missing Begun receipt.
                let stage = other.map(|r| format!("{:?}", r.stage));
                observe("Scaleform child end without its native begin", hal as u64, || {
                    format!("HAL {hal:#x} receipt stage {stage:?}")
                });
            }
        }
        Ok(4)
    })
}

/// The Begun receipt of `hal` in the admitted record scope of `parent`, with
/// its live state and the current material binding (`child_material`).
pub(super) fn with_begun<R>(
    image: usize,
    hal: usize,
    parent: usize,
    f: impl FnOnce(&mut BeginState, &mut Option<super::child_material::SfChildMaterial>) -> Result<R>,
) -> Result<R> {
    let target = ordered_ui_target(image, parent)?;
    ensure!(target.renderer().get() == hal, "foreign ordered child renderer");
    with_scope(image, parent, target, |slot| {
        let receipt = slot.as_mut().context("Scaleform material without a native child begin")?;
        ensure!(
            receipt.stage == Stage::Begun && receipt.hal == hal && receipt.target.frame() == target.frame(),
            "Scaleform material does not match the native child begin"
        );
        f(&mut receipt.state, &mut receipt.material)
    })
}

fn with_scope<R>(
    image: usize,
    parent: usize,
    target: OrderedUiTarget,
    f: impl FnOnce(&mut Option<Receipt>) -> Result<R>,
) -> Result<R> {
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let frame = context.first_frame.as_mut().context("missing ordered child frame")?;
        ensure!(
            frame.commands.active().is_some_and(|active| active.key() == target.frame()),
            "ordered child begin frame changed"
        );
        let ui = frame.regular_ui.as_mut().context("missing ordered child UI")?;
        ui.ordered_content.require_scope(image, parent)?;
        f(&mut ui.ordered_content.child_begin)
    })
}

/// 08CF7C50..08CF7D12, including the repeated mask changes at 02588FF8.
/// Only an existing ordered child owns native state. The independent HAL cache
/// stores also run outside that scope.
unsafe fn mask_mode(image: usize, hal: usize, packed: usize, state: Option<&mut BeginState>) -> bool {
    let mode = packed as u32;
    let reference = (packed >> 32) as u32;
    let old = unsafe { read::<u32>(hal + 0x1f8) };
    if old == mode && unsafe { read::<u32>(hal + 0x1fc) } == reference {
        return false;
    }
    unsafe {
        write(hal + 0x1fc, reference);
        write(hal + 0x1f8, mode);
    }
    if let Some(state) = state {
        state.depth_stencil = unsafe { read(hal + 0x9f54 + 2 * mode as usize) };
        state.stencil_reference = reference;
        // 08CF7CA2: RIP + 011CBEB7. The dword at +0C, not the
        // mode number itself, determines whether the colour ID changes.
        let rows = image + PE + sv_core::sym!("ScaleformMaskModeRows");
        let colour_class = |index: u32| unsafe { read::<u32>(rows + 36 * index as usize + 12) };
        if colour_class(old) != colour_class(mode) {
            let index = if 0x9cu64 & (1u64 << (mode & 63)) != 0 {
                40
            } else {
                unsafe { colour_index(hal) }
            };
            state.colour = unsafe { read(hal + 0x9f02 + 2 * index) };
        }
    }
    true
}

unsafe fn colour_index(hal: usize) -> usize {
    let base = unsafe { read::<u32>(hal + 0x20c) };
    let delta = if unsafe { read::<u8>(hal + 0x210) } != 0 { 20 } else { 0 };
    base.wrapping_add(delta) as usize
}

/// 01A1E1B6..01A1E241. Stock already compared mode and reference.
/// Its BT reads the old mode modulo 64, independent of the mode-row table.
unsafe fn end_mask(hal: usize, packed: usize, state: Option<&mut BeginState>) {
    let old = unsafe { read::<u32>(hal + 0x1f8) };
    let reference = (packed >> 32) as u32;
    unsafe {
        write(hal + 0x1fc, reference);
        write(hal + 0x1f8, 6u32);
    }
    if let Some(state) = state {
        state.depth_stencil = unsafe { read(hal + 0x9f60) };
        state.stencil_reference = reference;
        if 0x362u64 & (1u64 << (old & 63)) == 0 {
            state.colour = unsafe { read(hal + 0x9f02 + 2 * colour_index(hal)) };
        }
    }
}

/// 01A1E31E..01A1E334. Stock writes the CPU cache from EAX at the join.
unsafe fn end_mask_raster(hal: usize, selector: usize, state: Option<&mut BeginState>) {
    if let Some(state) = state {
        state.raster = Some(unsafe { read(hal + 0x9f68 + selector) });
    }
}

unsafe fn set_mask_mode(image: usize, hal: usize, packed: usize, op: u32) {
    let missing = WORKER_CONTEXT.with_borrow_mut(|context| {
        let state = context.first_frame.as_mut().and_then(|frame| {
            let key = frame.commands.active()?.key();
            let content = &mut frame.regular_ui.as_mut()?.ordered_content;
            let scope = content.scope?;
            if content.failed || scope.image != image || scope.receiver.get() != hal {
                return None;
            }
            let receipt = content.child_begin.as_mut()?;
            (receipt.stage == Stage::Begun && receipt.hal == hal && receipt.target.frame() == key)
                .then_some(&mut receipt.state)
        });
        let missing = state.is_none();
        match op {
            4 => unsafe { end_mask(hal, packed, state) },
            5 => unsafe { end_mask_raster(hal, packed, state) },
            _ => return unsafe { mask_mode(image, hal, packed, state) && missing },
        }
        missing
    });
    if missing {
        observe("Scaleform mask mode without an ordered child", hal as u64, || {
            format!("HAL {hal:#x} mask op {op} argument {packed:#x} CPU stores only")
        });
    }
}

/// Op 0 at `0050E138` (RBP = `0050DFB0` frame), op 1 at `0050E4AB` (RBP =
/// `0050E380` frame), op 2 at the end join `0051357B` (RBP = parent frame).
/// Ops 3 (08CF7C50) and 4 (01A1E1B6) take packed (reference << 32) | mode.
/// Op 5 (01A1E31E) takes the raster selector instead of RBP.
/// Status 1 continues natively; anything else is the focused stop, because
/// all three stock windows dereference the null context.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_sf_child_begin(
    image: usize,
    hal: usize,
    rbp: usize,
    op: u32,
) -> u32 {
    effect_bridge_result("ordered Scaleform child begin", || {
        if matches!(op, 3..=5) {
            unsafe { set_mask_mode(image, hal, rbp, op) };
            return Ok(1);
        }
        ensure!(image != 0 && hal != 0 && rbp != 0, "missing ordered child begin identity");
        let flags = unsafe { check_hal(image, hal)? };
        match op {
            0 => {
                // r125: caller route, flags and the CPU arm are described, not
                // required. The stock CPU stores of the skipped window always run;
                // the native receipt is recorded when the ordered parent resolves.
                let caller = unsafe { read::<usize>(rbp + 8) }.wrapping_sub(image);
                if caller != *SURFACE_RETURN {
                    observe("Scaleform child surface begin caller", caller as u64, || format!("0050E138 window reached from {caller:#x}"));
                }
                if flags & 0xe != 0xa {
                    observe("Scaleform child begin flags", u64::from(flags), || format!("HAL {hal:#x} begin flags {flags:#x} (mapped 0xA)"));
                }
                if unsafe { read::<usize>(hal + 0x1b0) } == 0
                    || unsafe { read::<u8>(hal + 0x212) } != 1
                    || unsafe { read::<u64>(hal + 0x1f8) } != 0xffff_ffff_0000_0000
                {
                    observe("Scaleform child begin CPU arm", hal as u64, || format!("HAL {hal:#x} did not take the mapped nonempty CPU arm"));
                }
                let raster_select: u32 = unsafe { read(hal + 0x200) };
                let begin_rbp: usize = unsafe { read(rbp) };
                let resolved = unsafe { chain(image, begin_rbp) }.and_then(|(producer, parent, child)| {
                    let target = ordered_ui_target(image, parent)?;
                    ensure!(target.renderer().get() == hal, "foreign ordered child renderer");
                    Ok((producer, parent, child, target))
                });
                let (producer, parent, child, target) = match resolved {
                    Ok(found) => found,
                    Err(error) => {
                        observe("Scaleform child begin without an ordered parent", hal as u64, || {
                            format!("HAL {hal:#x}: {error:#}; CPU stores only, no native receipt")
                        });
                        unsafe {
                            write::<u64>(hal + 0x1f8, 1);
                            write::<u32>(hal + 0x204, raster_select);
                            write::<u32>(hal + 0x208, raster_select);
                        }
                        return Ok(1);
                    }
                };
                let state = BeginState::surface(
                    unsafe { read(hal + 0x9f56) },
                    |i| unsafe { read(hal + 0x9f02 + 2 * i) },
                    unsafe { read(hal + 0x210) },
                    unsafe { read(hal + 0x20c) },
                    raster_select,
                    |i| unsafe { read(hal + 0x9f68 + i) },
                )?;
                with_scope(image, parent, target, |slot| {
                    if let Some(old) = slot.as_ref() {
                        let stage = old.stage;
                        observe("Scaleform child begin over an unretired receipt", hal as u64, || {
                            format!("HAL {hal:#x}: previous receipt {stage:?} replaced by the new begin")
                        });
                    }
                    // Stock CPU stores of 0050E160/0050E1AA/0050E1B4..0050E1EA.
                    unsafe {
                        write::<u64>(hal + 0x1f8, 1);
                        write::<u32>(hal + 0x204, raster_select);
                        write::<u32>(hal + 0x208, raster_select);
                    }
                    *slot = Some(Receipt {
                        target,
                        hal,
                        producer,
                        child,
                        state,
                        stage: Stage::Surface,
                        material: None,
                    });
                    Ok(1)
                })
            }
            1 => {
                if flags & 6 != 6 {
                    observe("Scaleform child begin return flags", u64::from(flags), || format!("HAL {hal:#x} flags {flags:#x}"));
                }
                let resolved = unsafe { chain(image, rbp) }.and_then(|(producer, parent, child)| {
                    Ok((producer, parent, child, ordered_ui_target(image, parent)?))
                });
                let Ok((producer, parent, child, target)) = resolved else {
                    observe("Scaleform child begin return without an ordered parent", hal as u64, || format!("HAL {hal:#x}: no native receipt"));
                    return Ok(1);
                };
                with_scope(image, parent, target, |slot| {
                    match slot.as_mut() {
                        Some(receipt)
                            if receipt.stage == Stage::Surface
                                && receipt.target == target
                                && receipt.hal == hal
                                && receipt.producer == producer
                                && receipt.child == child =>
                        {
                            receipt.state.primitive = Some(BEGIN_PRIMITIVE);
                            receipt.stage = Stage::Begun;
                        }
                        _ => observe("Scaleform child begin return without its surface receipt", hal as u64, || {
                            format!("HAL {hal:#x}: no matching native surface begin; draws of this child refuse for it")
                        }),
                    }
                    Ok(1)
                })
            }
            2 => {
                // 0051357B..B0: restore ctx+1222D from hal+9F6B. Nothing was
                // saved (0xFF, checked above); 005135B7 stores the sentinel.
                // r125: the join retires whatever native receipt the parent holds.
                if flags & 4 != 0 {
                    observe("Scaleform child end join flags", u64::from(flags), || format!("HAL {hal:#x} flag 4 still set"));
                }
                let Ok(target) = (if super::is_ordered_parent(image, rbp) {
                    ordered_ui_target(image, rbp)
                } else {
                    Err(anyhow::anyhow!("end join outside the ordered parent"))
                }) else {
                    observe("Scaleform child end join without an ordered parent", hal as u64, || format!("HAL {hal:#x}"));
                    return Ok(1);
                };
                with_scope(image, rbp, target, |slot| {
                    if !slot.is_some_and(|r| matches!(r.stage, Stage::Ending) && r.hal == hal) {
                        observe("Scaleform child end join without a native end", hal as u64, || format!("HAL {hal:#x}"));
                    }
                    *slot = None;
                    Ok(1)
                })
            }
            _ => bail!("unknown ordered child begin operation {op}"),
        }
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(i: usize) -> u16 {
        0x100 + i as u16
    }

    /// r90: a draw-bearing display ends with the tracker's frame owner pending
    /// (stock as well). ELF literals: tracker vtable 0A3E56C0, owner vtable
    /// 0A2CB250 with +10 01A23460 / +18 01A23660 (vt.py); HAL+9DD0 tracker,
    /// +78 stage, +60 current, +94/+98 pool, +10/+18 frame-node list.
    #[test]
    fn end_frame_owner_tail_is_cpu_refcount_work_or_refused() {
        // Image window that makes both vtables readable at image + PE + VA.
        let lo = 0x0a2c_b000usize;
        let mut window = vec![0usize; (0x0a3e_6000 - lo) / 8];
        let image = window.as_mut_ptr().addr() - PE - lo;
        let m = |va: usize| image + PE + va;
        let cell = |va: usize| (va - lo) / 8;
        window[cell(0x0a2c_b250) + 2] = m(0x01a2_3460);
        window[cell(0x0a2c_b250) + 3] = m(0x01a2_3660);
        assert_eq!(sv_core::sym!("ScaleformRefCountedBatch_Vtable"), 0x0a2c_b250);
        assert_eq!(sv_core::sym!("RetainRetailScaleformFrameOwner"), 0x01a2_3460);
        assert_eq!(sv_core::sym!("ReleaseRetailScaleformFrameOwner"), 0x01a2_3660);
        assert_eq!(sv_core::sym!("RetailScaleformHalFrameOwnerVtable"), 0x0a3e_56c0);

        let mut hal = vec![0u8; 0x9f00];
        let hal_at = hal.as_mut_ptr().addr();
        let tracker = hal_at + 0x9dd0;
        let mut owner = [0usize; 4];
        owner[0] = m(0x0a2c_b250);
        owner[1] = 2 << 32; // +8 = 1 (weak), +C refs 2
        owner[2] = tracker;
        owner[3] = 7; // frame stamp
        let owner_at = owner.as_ptr().addr();
        let put = |hal: &mut Vec<u8>, off: usize, v: usize| hal[off..off + 8].copy_from_slice(&v.to_le_bytes());
        put(&mut hal, 0x9dd0, m(0x0a3e_56c0));
        put(&mut hal, 0x9dd0 + 0x10, tracker + 0x10); // empty frame-node list
        put(&mut hal, 0x9dd0 + 0x18, tracker + 0x10);
        hal[0x9dd0 + 0x78..0x9dd0 + 0x7c].copy_from_slice(&2i32.to_le_bytes());
        // No pending owner: nothing to check.
        assert!(unsafe { end_cache_tail_is_cpu_only(image, hal_at) }.is_ok());
        // Stage > 2: the tail is skipped by 00511F0E.
        put(&mut hal, 0x9dd0 + 0x60, 0xdead_0000);
        hal[0x9dd0 + 0x78..0x9dd0 + 0x7c].copy_from_slice(&3i32.to_le_bytes());
        assert!(unsafe { end_cache_tail_is_cpu_only(image, hal_at) }.is_ok());
        // The stock draw-bearing end: stage 2, pending owner, empty pool.
        hal[0x9dd0 + 0x78..0x9dd0 + 0x7c].copy_from_slice(&2i32.to_le_bytes());
        put(&mut hal, 0x9dd0 + 0x60, owner_at);
        assert!(unsafe { end_cache_tail_is_cpu_only(image, hal_at) }.is_ok());
        // A pooled owner of the same tracker is admitted; a foreign one is refused.
        let mut pooled = owner;
        let pool = [pooled.as_ptr().addr()];
        put(&mut hal, 0x9dd0 + 0x98, pool.as_ptr().addr());
        hal[0x9dd0 + 0x94..0x9dd0 + 0x98].copy_from_slice(&1u32.to_le_bytes());
        assert!(unsafe { end_cache_tail_is_cpu_only(image, hal_at) }.is_ok());
        pooled[2] = 0x1234;
        let refused = unsafe { end_cache_tail_is_cpu_only(image, hal_at) }.unwrap_err().to_string();
        assert!(refused.contains("[HAL+9E48] 2") && refused.contains("pool 1"), "{refused}");
        hal[0x9dd0 + 0x94..0x9dd0 + 0x98].copy_from_slice(&0u32.to_le_bytes());
        // Another object class in the current slot is the focused stop, with its vptr.
        let mut stranger = owner;
        stranger[0] = m(0x0a3e_5000);
        put(&mut hal, 0x9dd0 + 0x60, stranger.as_ptr().addr());
        let refused = unsafe { end_cache_tail_is_cpu_only(image, hal_at) }.unwrap_err().to_string();
        assert!(refused.contains(&format!("vptr {:#x}", m(0x0a3e_5000))), "{refused}");
        // A released (zero-reference) owner is refused.
        let mut dead = owner;
        dead[1] = 0;
        put(&mut hal, 0x9dd0 + 0x60, dead.as_ptr().addr());
        assert!(unsafe { end_cache_tail_is_cpu_only(image, hal_at) }.is_err());
        // A non-empty frame-node list needs its first node.
        put(&mut hal, 0x9dd0 + 0x60, owner_at);
        put(&mut hal, 0x9dd0 + 0x18, 0x5000);
        put(&mut hal, 0x9dd0 + 0x10, 0);
        assert!(unsafe { end_cache_tail_is_cpu_only(image, hal_at) }.is_err());
        drop((pooled, stranger, dead, window));
    }

    #[test]
    fn end_release_of_the_default_surface_is_cpu_only_or_refused() {
        let image = 0x9_0000_0000usize;
        let m = |elf: usize| image + PE + elf;
        // vtables as in the ELF (vt.py): 0A3E6028 +8 08CF71D0 +10 00504FD0 +18 0050AA40;
        // 0A3E5EE8 +10/+18 the same pair; 0A3E8990 +10 08D04980 +18 08CF82E0.
        let tex_vt = [m(0x08d0_f700), m(0x08cf_71d0), m(0x0050_4fd0), m(0x0050_aa40)];
        let rt_vt = [m(0x08d0_d520), m(0x0051_2610), m(0x0050_4fd0), m(0x0050_aa40)];
        let holder_vt = [m(0x08cf_8280), m(0x08cf_7240), m(0x08d0_4980), m(0x08cf_82e0)];
        let mut texture = [0usize; 6];
        texture[0] = m(0x0a3e_6028);
        texture[1] = 1 | (5 << 32); // refs 1, kind 5
        let tex_vt_cell = tex_vt.as_ptr().addr();
        let mut holder = [0usize; 6];
        holder[0] = holder_vt.as_ptr().addr();
        holder[1] = texture.as_ptr().addr();
        let mut rt = [0usize; 9];
        rt[0] = rt_vt.as_ptr().addr();
        rt[1] = 1;
        rt[3] = holder.as_ptr().addr();
        let entries = [rt.as_ptr().addr()];
        let mut hal = vec![0u8; 0x200];
        hal[0x1a8..0x1b0].copy_from_slice(&entries.as_ptr().addr().to_le_bytes());
        hal[0x1b0..0x1b8].copy_from_slice(&1usize.to_le_bytes());
        let h = hal.as_ptr().addr();
        // The texture's first word must be its vtable for the method reads but
        // equal to 0A3E6028 for the identity check: both hold only in the title,
        // so the fixture proves the refusals and the non-final path.
        texture[0] = tex_vt_cell;
        texture[1] = 2 | (5 << 32);
        assert!(unsafe { end_stack_release_is_refcount_only(image, h) }.is_ok());
        texture[1] = 1 | (5 << 32);
        assert!(unsafe { end_stack_release_is_refcount_only(image, h) }.is_err()); // vptr is not 0A3E6028 here
        texture[3] = 0x77; // +18 child: vcall at 0051258E
        texture[0] = tex_vt_cell;
        assert!(unsafe { end_stack_release_is_refcount_only(image, h) }.is_err());
    }

    #[test]
    fn check_hal_admits_the_live_default_target_byte() {
        let image = 0x9_0000_0000usize;
        let mut vt = vec![0usize; 0x2d0 / 8 + 1];
        for (slot, elf) in *HAL_SLOTS {
            vt[slot / 8] = image + PE + elf;
        }
        let mut hal = vec![0u8; 0xa000];
        hal[..8].copy_from_slice(&vt.as_ptr().addr().to_le_bytes());
        hal[0x5c..0x60].copy_from_slice(&0xbu32.to_le_bytes());
        hal[0x9f6b] = NO_SAVED_PRIMITIVE;
        let h = hal.as_ptr().addr();
        for f00 in [0u8, 1] {
            hal[0x9f00] = f00; // stock sf12: 1 at 0050E109 after the 0050E471 store
            assert_eq!(unsafe { check_hal(image, h) }.unwrap(), 0xb);
        }
        // r125: a saved primitive or a foreign HAL method is described, not refused.
        hal[0x9f6b] = 4;
        assert_eq!(unsafe { check_hal(image, h) }.unwrap(), 0xb);
        hal[0x9f6b] = NO_SAVED_PRIMITIVE;
        vt[HAL_SLOTS[0].0 / 8] = 0x1234;
        assert_eq!(unsafe { check_hal(image, h) }.unwrap(), 0xb);
        // KEEP-b: a live console context still refuses the native half.
        hal[0x9ba0] = 1;
        assert!(unsafe { check_hal(image, h) }.is_err());
    }

    #[test]
    fn mask_mode_replays_hal_cache_and_refreshes_only_changed_colour_classes() {
        let mut rows = [0u32; 9 * 8];
        rows[9 * 2 + 3] = 1;
        rows[9 * 3 + 3] = 1;
        assert_eq!(sv_core::sym!("ScaleformMaskModeRows"), 0x09ec_3b60);
        let image = rows.as_ptr().addr() - PE - 0x09ec_3b60;
        let mut bytes = vec![0u8; 0xa000];
        let hal = bytes.as_mut_ptr().addr();
        let mut state = BeginState { depth_stencil: 77, stencil_reference: 8, colour: 99, raster: Some(5), primitive: Some(4) };
        unsafe {
            write(hal + 0x9f54 + 4, 12u16);
            write(hal + 0x9f54 + 6, 13u16);
            write(hal + 0x9f54, 10u16);
            write(hal + 0x9f02 + 80, 45u16);
            write(hal + 0x20c, 2u32);
            write(hal + 0x210, 1u8);
            write(hal + 0x9f02 + 44, 46u16);
            assert!(!mask_mode(image, hal, 0, Some(&mut state)));
            assert_eq!((state.depth_stencil, state.stencil_reference, state.colour), (77, 8, 99));
            assert!(mask_mode(image, hal, (9 << 32) | 2, Some(&mut state)));
            assert_eq!(read::<u64>(hal + 0x1f8), (9 << 32) | 2);
            assert_eq!((state.depth_stencil, state.stencil_reference, state.colour), (12, 9, 45));
            write(hal + 0x9f02 + 80, 66u16);
            assert!(mask_mode(image, hal, (9 << 32) | 3, Some(&mut state)));
            assert!(mask_mode(image, hal, (10 << 32) | 3, Some(&mut state)));
            assert_eq!((state.depth_stencil, state.stencil_reference, state.colour), (13, 10, 45));
            assert!(mask_mode(image, hal, 0, Some(&mut state)));
            assert_eq!((state.depth_stencil, state.stencil_reference, state.colour), (10, 0, 46));
            assert_eq!((state.raster, state.primitive), (Some(5), Some(4)));
            assert!(mask_mode(image, hal, (11 << 32) | 2, None));
            assert_eq!(read::<u64>(hal + 0x1f8), (11 << 32) | 2);
            assert_eq!(skylinevice_ordered_sf_child_begin(image, hal, 0, 3), 1);
            assert_eq!(read::<u64>(hal + 0x1f8), 0);
        }
    }

    #[test]
    fn end_mask_preserves_colour_by_old_mode_and_leaves_raster_cache_to_stock() {
        let mut bytes = vec![0u8; 0xa000];
        let hal = bytes.as_mut_ptr().addr();
        let mut state = BeginState {
            depth_stencil: 77, stencil_reference: 8, colour: 99, raster: Some(5), primitive: Some(4),
        };
        let packed = 0xfedc_ba98_0000_0006usize;
        unsafe {
            write(hal + 0x9f60, 33u16);
            write(hal + 0x20c, 2u32);
            write(hal + 0x9f02 + 4, 45u16);
            write(hal + 0x9f02 + 44, 46u16);
            for (old, flag, expected) in [(4u32, 0u8, 45), (68, 1, 46), (65, 1, 99), (6, 0, 99)] {
                state.colour = 99;
                write(hal + 0x1f8, old);
                write(hal + 0x1fc, 0u32);
                write(hal + 0x210, flag);
                end_mask(hal, packed, Some(&mut state));
                assert_eq!(read::<usize>(hal + 0x1f8), packed);
                assert_eq!((state.depth_stencil, state.stencil_reference, state.colour), (33, 0xfedc_ba98, expected));
                assert_eq!((state.raster, state.primitive), (Some(5), Some(4)));
            }
            write(hal + 0x208, 1u32);
            write(hal + 0x9f68 + 2, 17u8);
            let before = state;
            end_mask_raster(hal, 2, Some(&mut state));
            assert_eq!(state, BeginState { raster: Some(17), ..before });
            assert_eq!(read::<u32>(hal + 0x208), 1);
            write(hal + 0x1f8, 4u32);
            assert_eq!(skylinevice_ordered_sf_child_begin(1, hal, 6, 4), 1);
            assert_eq!(read::<usize>(hal + 0x1f8), 6);
            assert_eq!(skylinevice_ordered_sf_child_begin(1, hal, 2, 5), 1);
            assert_eq!(read::<u32>(hal + 0x208), 1);
        }
    }

    #[test]
    fn surface_state_follows_0050e138() {
        let s = BeginState::surface(0x33, table, 0, 0, 3, |_| unreachable!()).unwrap();
        assert_eq!(
            s,
            BeginState { depth_stencil: 0x33, stencil_reference: 0, colour: 0x100, raster: None, primitive: None }
        );
        let s = BeginState::surface(7, table, 1, 2, 1, |i| 0x40 + i as u8).unwrap();
        assert_eq!((s.colour, s.raster), (0x116, Some(0x41)));
        assert!(BeginState::surface(7, table, 0, 0, 4, |_| 0).is_err());
        assert!(BeginState::surface(7, table, 1, 0x15, 0, |_| 0).is_err());
    }

    #[test]
    fn pass_override_follows_01a242c3() {
        let base = BeginState { depth_stencil: 1, stencil_reference: 0, colour: 2, raster: None, primitive: Some(4) };
        let mut record = [0u8; 24];
        assert_eq!(base.with_pass_override(&record), base);
        record[6] = 9;
        record[7] = 5;
        record[8] = 6;
        record[9] = 0x80;
        record[0xa] = 0x0f | 0x40 | 0x80;
        let s = base.with_pass_override(&record);
        assert_eq!(
            (s.raster, s.depth_stencil, s.colour, s.stencil_reference, s.primitive),
            (Some(9), 0x105, 0x106, 0x80, Some(4))
        );
        record[0xa] = 2;
        assert_eq!(base.with_pass_override(&record).depth_stencil, 5);
    }
}
