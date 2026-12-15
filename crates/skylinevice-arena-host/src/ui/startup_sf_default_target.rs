//! r78: the BeginDisplay default render target of the Scaleform HAL with a null
//! console context (Option 1, engine records).
//!
//! Stock (static, ELF VA; PE RVA = VA + 0x10000):
//! * `0050E380` (HAL vslot +0x80, called by BeginDisplay `00514670` at `00514750`,
//!   return `00514755`) does `0050E3BE mov rax,[HAL+9BA0]; test; jz 0050E49B`,
//!   then, if the surface stack `[HAL+1B0]` is empty, builds the default
//!   RenderTarget from the console's bound attachments: `0050E3DC rsi =
//!   [ctx+124D0]` (colour view record), `0050E3E3 rdx = [ctx+12510]` (depth view
//!   record), `0050E3ED call 0050E700`, and pushes it with
//!   `PushRetailRenderTargetEntry 0050C0F0(hal, rt, 0x15, &rect0, &0)` at `0050E46C`
//!   (stack writer `0050C342`). BeginScene `0050DFB0` refuses on an empty stack
//!   (`0050E064`), so with a null context nothing is ever drawn.
//! * `[ctx+124D0]` / `[ctx+12510]` are written by the regular callback's selection
//!   (`BindRetailRegularSelectedColor` `0113CC76` -> `011EBDD0` / `011EBA5E`) with the
//!   engine view records the zero-key factory `0386A690` returned at `05307B86` /
//!   `05307ECE` (stock-r7 probe: colour class `0A398CF8` fmt 0x1C, depth class
//!   `0A398D78`, both over backing class `0A398C50`, retain count 1 at `0050E3DC`).
//!
//! Native (this module): the regular factories run stock and the native regular
//! targets are keyed by those records (`skylinevice_adopt_regular_target`), and
//! the native selection receipt (`RecordedRegularPass`) holds them. With a null
//! console context the cut at `0050E3BE` asks for the selected regular pass's
//! colour and depth records and hands them to the stock `0050E700`; stock builds
//! the RenderTarget (vt `0A3E5EE8`, holder vt `0A3E8990` retaining both records:
//! `+0x20` colour, `+0x28` depth) and pushes it. EndDisplay's pop and the holder's
//! release (`08CF7240` -> `039CED50`) return the retain counts. Nothing here
//! writes HAL state; bit 4 is set by stock BeginScene at `0050E1F0`.
//!
//! AD5: inside a native job 30 the job-scoped override (`native_post::job30_ui`) replaces the
//! regular selection; without an engine view record for its target the cut takes the stock
//! null-context route (named, logged once). AD5b: the override carries the step-4 records
//! resolved to native scene attachments by identity (colour `[0BF1A5C0]` = attachment 7, depth
//! `[0BF1A5C8]` = attachment 3 or `[0BF1A428]` = attachment 5); stock `0050E700` builds the
//! RenderTarget from them and its holder retains/releases them as for the regular records.

use std::num::NonZeroUsize;

use anyhow::{Context, Result, ensure};

use super::WORKER_CONTEXT;

const PE: usize = 0x1_0000;
const HAL_CONTEXT: usize = 0x9BA0;
const HAL_STACK_BASE: usize = 0x1A8;
const HAL_STACK_COUNT: usize = 0x1B0;
const STACK_ENTRY: usize = 832;
const RT_HOLDER: usize = 0x18;
const HOLDER_COLOR: usize = 0x20;
const HOLDER_DEPTH: usize = 0x28;

/// `00514755`: return of BeginDisplay's call into `0050E380` (00514750).
static BEGIN_DISPLAY_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiContextChildViewportAnchorsAnchor75")); // 00514755 is the return word itself (call at 00514750); r82a refused it with a stray +5

pub(super) const STOCK_NULL: u32 = 0;
pub(super) const RECORDS: u32 = 1;
pub(super) const REFUSE: u32 = 2;

/// The records of the selected ordered UI target. AD5 (AB11 section 6): inside a native job 30
/// the job-scoped override from its step-4 selection is read first (its records, or none); the
/// regular callback's selection is used otherwise.
fn selected_records() -> Result<Option<(NonZeroUsize, NonZeroUsize)>> {
    if let Some(target) = crate::native_post::job30_ui::current_target() {
        return Ok(target.records);
    }
    WORKER_CONTEXT.with_borrow(|context| {
        let Some(frame) = context.first_frame.as_ref() else { return Ok(None) };
        let (Some(ui), Some(pass)) = (frame.regular_ui.as_ref(), frame.regular_pass.as_ref()) else {
            return Ok(None);
        };
        if !ui.admits(frame.mode, frame.commands.active().map(|active| active.key())) || ui.output.is_none() || ui.restored || pass.color_is_primary || ui.frame != pass.frame {
            return Ok(None);
        }
        ensure!(!ui.ordered_content.temps.is_active(), "BeginDisplay inside an active temporary group target is not mapped");
        let (color, _) = pass.color.as_ref().context("selected regular pass has no colour")?;
        let (depth, _) = pass.depth.as_ref().context("selected regular pass has no depth (stock 0050E700 takes the depth record)")?;
        ensure!(
            color.is_engine_record() && depth.is_engine_record(),
            "selected regular targets are not engine view records (colour {:#x}, depth {:#x})",
            color.title_identity(),
            depth.title_identity()
        );
        Ok(Some((
            NonZeroUsize::new(color.title_identity()).context("null colour record")?,
            NonZeroUsize::new(depth.title_identity()).context("null depth record")?,
        )))
    })
}

/// Decide the null-context arm of `0050E3BE`.
///
/// # Safety
/// `hal` is the live HAL in RBX at `0050E3BE`, `rbp` the frame of `0050E380`.
unsafe fn default_target(image: usize, hal: usize, rbp: usize, out: &mut [usize; 2]) -> Result<u32> {
    let word = |p: usize| unsafe { (p as *const usize).read_unaligned() };
    ensure!(word(hal + HAL_CONTEXT) == 0, "default target cut reached with a live console context");
    let caller = word(rbp + 8);
    if caller != image + PE + *BEGIN_DISPLAY_RETURN {
        log_once(caller, "0050E380 from an unmapped caller: stock null-context route");
        return Ok(STOCK_NULL);
    }
    if word(hal + HAL_STACK_COUNT) != 0 {
        // Stock 0050E3CE: a non-empty surface stack skips the default target (jnz 0050E49B).
        return Ok(STOCK_NULL);
    }
    if let Some(target) = crate::native_post::job30_ui::current_target()
        && target.records.is_none()
    {
        log_once(
            0x30,
            &format!(
                "job 30 view {} UI target {:?} has no engine view record: stock null-context route, nothing drawn",
                target.view, target.arm
            ),
        );
        return Ok(STOCK_NULL);
    }
    match selected_records()? {
        Some((color, depth)) => {
            out[0] = color.get();
            out[1] = depth.get();
            Ok(RECORDS)
        }
        None => {
            log_once(0, "BeginDisplay outside the selected ordered UI frame: stock null-context route");
            Ok(STOCK_NULL)
        }
    }
}

fn log_once(key: usize, what: &str) {
    use std::sync::Mutex;
    static SEEN: Mutex<Vec<usize>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.contains(&key) {
        seen.push(key);
        sv_core::startup_guard_log::log_now(&format!("SkylineVice sf-hal default target: {what} (caller {key:#x})"));
    }
}

/// The current top of the HAL surface stack must be the default target built
/// from the selected records (draws into other pushed targets, e.g. filter or
/// cacheAsBitmap surfaces, are not served by the ordered UI pass).
///
/// # Safety
/// `hal` is a live HAL object.
pub(crate) unsafe fn require_default_target_top(hal: usize, color: usize, depth: Option<usize>) -> Result<()> {
    let word = |p: usize| unsafe { (p as *const usize).read_unaligned() };
    let count = word(hal + HAL_STACK_COUNT);
    ensure!(count != 0, "Scaleform draw with an empty surface stack");
    let rt = word(word(hal + HAL_STACK_BASE) + STACK_ENTRY * (count - 1));
    ensure!(rt != 0, "Scaleform draw with a null top render target");
    let holder = word(rt + RT_HOLDER);
    ensure!(holder != 0, "top render target {rt:#x} has no texture holder");
    let (c, d) = (word(holder + HOLDER_COLOR), word(holder + HOLDER_DEPTH));
    ensure!(
        c == color && depth.is_none_or(|depth| d == depth),
        "Scaleform draw into render target {rt:#x} (colour {c:#x}, depth {d:#x}), not the selected UI target ({color:#x}, {depth:?}): not served"
    );
    Ok(())
}

/// r83: true when `holder` (RenderTarget `+18`, vt `0A3E8990`) wraps the
/// selected regular colour record (`+20`) and, if still attached, its depth
/// record (`+28`; EndScene `0051201A` detaches it before the pop). This is
/// what the default target built at `0050E3EA` holds.
pub(crate) fn holder_is_selected_default(holder: usize) -> Result<bool> {
    let word = |p: usize| unsafe { (p as *const usize).read_unaligned() };
    let Some((color, depth)) = selected_records()? else { return Ok(false) };
    let (c, d) = (word(holder + HOLDER_COLOR), word(holder + HOLDER_DEPTH));
    Ok(c == color.get() && (d == 0 || d == depth.get()))
}

/// `0051360E`: return of EndDisplay's pop call (`00513609 call
/// PopRetailRenderTargetEntry 00510D00`, ELF literal).
const END_DISPLAY_POP_RETURN: usize = 0x0051_360E;
/// Vtables of the default RenderTarget and its holder (`0050E700`).
const RT_VTABLE: usize = 0x0A3E_5EE8;
const HOLDER_VTABLE: usize = 0x0A3E_8990;

/// r83: the EndDisplay pop of the default target (`0051360E <- 00510D00`) at
/// the null-context skip `00510DE9`. Admitted only for the single bottom entry
/// whose RenderTarget/holder are the `0050E700` classes over the selected
/// records. The remaining pop is stock CPU work: the MatrixState block
/// `00510DE9..0051122D`, the entry release (final: `00512610` stamps vtables,
/// `+38` is null, holder dtor `08CF7240` drops the colour record 2 -> 1 via
/// `039CED50`, frees to the `0050ACC0` pool) and the count store `005115D8`.
///
/// # Safety
/// `hal` is a live HAL, `rbp` the frame of `00510D00`.
pub(crate) unsafe fn pop_is_default(image: usize, hal: usize, rbp: usize) -> Result<bool> {
    let word = |p: usize| unsafe { (p as *const usize).read_unaligned() };
    if word(rbp + 8) != image + PE + END_DISPLAY_POP_RETURN {
        return Ok(false);
    }
    ensure!(word(hal + HAL_STACK_COUNT) == 1, "EndDisplay pop with {} stacked targets", word(hal + HAL_STACK_COUNT));
    let rt = word(word(hal + HAL_STACK_BASE));
    ensure!(rt != 0 && word(rt) == image + PE + RT_VTABLE, "EndDisplay pop of a foreign render target {rt:#x}");
    ensure!(word(rt + 0x38) == 0, "default render target {rt:#x} carries a +38 child (00504A80 cascade)");
    let holder = word(rt + RT_HOLDER);
    ensure!(holder != 0 && word(holder) == image + PE + HOLDER_VTABLE, "default render target {rt:#x} has a foreign holder");
    ensure!(word(holder + 8) == 0, "default target surface still attached at the pop (EndScene 00512012 not run)");
    ensure!(holder_is_selected_default(holder)?, "popped holder does not wrap the selected regular records");
    Ok(true)
}

/// Called at `0050E3BE` when `[HAL+9BA0]` is null. Returns 1 with the colour and
/// depth records in `out` (continue at `0050E3EA` into stock `0050E700`), 0 for
/// the stock skip `0050E49B` (non-empty stack as at `0050E3CE`, or no selected
/// ordered UI frame / unmapped caller, logged once), 2 to trap (logged first).
///
/// # Safety
/// Called from the byte-checked cut with RBX = HAL, RBP = frame of `0050E380`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_sf_default_target(image: usize, hal: usize, rbp: usize, out: *mut [usize; 2]) -> u32 {
    let result = std::panic::catch_unwind(|| unsafe { default_target(image, hal, rbp, &mut *out) });
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            sv_core::startup_guard_log::log_now(&format!("SkylineVice sf-hal default target refused (0050E3BE): {error:#}"));
            REFUSE
        }
        Err(_) => {
            sv_core::startup_guard_log::log_now("SkylineVice sf-hal default target panicked (0050E3BE)");
            REFUSE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_of_stack_must_be_the_selected_records() {
        let (color, depth) = (0x1000usize, 0x2000usize);
        let mut holder = [0usize; 6];
        holder[HOLDER_COLOR / 8] = color;
        holder[HOLDER_DEPTH / 8] = depth;
        let mut rt = [0usize; 9];
        rt[RT_HOLDER / 8] = holder.as_ptr().addr();
        let mut entries = vec![0u8; STACK_ENTRY * 2];
        entries[STACK_ENTRY..STACK_ENTRY + 8].copy_from_slice(&rt.as_ptr().addr().to_le_bytes());
        let mut hal = vec![0u8; 0x200];
        hal[HAL_STACK_BASE..HAL_STACK_BASE + 8].copy_from_slice(&entries.as_ptr().addr().to_le_bytes());
        hal[HAL_STACK_COUNT..HAL_STACK_COUNT + 8].copy_from_slice(&2usize.to_le_bytes());
        let h = hal.as_ptr().addr();
        unsafe {
            assert!(require_default_target_top(h, color, Some(depth)).is_ok());
            assert!(require_default_target_top(h, color, None).is_ok());
            assert!(require_default_target_top(h, color + 1, Some(depth)).is_err());
            assert!(require_default_target_top(h, color, Some(depth + 1)).is_err());
        }
        hal[HAL_STACK_COUNT..HAL_STACK_COUNT + 8].copy_from_slice(&1usize.to_le_bytes());
        unsafe { assert!(require_default_target_top(h, color, Some(depth)).is_err()) }; // entry 0 is null
        hal[HAL_STACK_COUNT..HAL_STACK_COUNT + 8].copy_from_slice(&0usize.to_le_bytes());
        unsafe { assert!(require_default_target_top(h, color, Some(depth)).is_err()) };
    }

    #[test]
    fn foreign_caller_and_live_context_are_not_served() {
        let mut hal = vec![0u8; 0xA000];
        let frame = [0usize, 0xdead_0000];
        let mut out = [0usize; 2];
        let image = 0x9_0000_0000usize;
        let status = unsafe { default_target(image, hal.as_ptr().addr(), frame.as_ptr().addr(), &mut out) };
        assert_eq!(status.unwrap(), STOCK_NULL);
        hal[HAL_CONTEXT..HAL_CONTEXT + 8].copy_from_slice(&1usize.to_le_bytes());
        assert!(unsafe { default_target(image, hal.as_ptr().addr(), frame.as_ptr().addr(), &mut out) }.is_err());
        // Mapped caller, no ordered UI frame on this thread: stock null route, nothing supplied.
        hal[HAL_CONTEXT..HAL_CONTEXT + 8].copy_from_slice(&0usize.to_le_bytes());
        // Independent literal from the ELF disassembly: `00514750 call 0050E380`, return 00514755.
        assert_eq!(*BEGIN_DISPLAY_RETURN, 0x0051_4755);
        let frame = [0usize, image + PE + 0x0051_4755];
        let status = unsafe { default_target(image, hal.as_ptr().addr(), frame.as_ptr().addr(), &mut out) };
        assert_eq!(status.unwrap(), STOCK_NULL);
        assert_eq!(out, [0, 0]);
    }

    #[test]
    fn end_display_pop_admits_only_the_default_target() {
        let image = 0x9_0000_0000usize;
        let mut holder = [0usize; 6];
        holder[0] = image + PE + 0x0A3E_8990;
        let mut rt = [0usize; 9];
        rt[0] = image + PE + 0x0A3E_5EE8;
        rt[RT_HOLDER / 8] = holder.as_ptr().addr();
        let entries = [rt.as_ptr().addr(); 1];
        let mut hal = vec![0u8; 0x200];
        hal[HAL_STACK_BASE..HAL_STACK_BASE + 8].copy_from_slice(&entries.as_ptr().addr().to_le_bytes());
        hal[HAL_STACK_COUNT..HAL_STACK_COUNT + 8].copy_from_slice(&1usize.to_le_bytes());
        let h = hal.as_ptr().addr();
        // ELF literal: 00513609 call 00510D00, return 0051360E.
        let frame = [0usize, image + PE + 0x0051_360E];
        let other = [0usize, image + PE + 0x0051_360F];
        unsafe {
            assert!(!pop_is_default(image, h, other.as_ptr().addr()).unwrap());
            // No selected ordered UI frame on this thread: the holder cannot be proven default.
            assert!(pop_is_default(image, h, frame.as_ptr().addr()).is_err());
        }
        rt[0] += 8;
        unsafe { assert!(pop_is_default(image, h, frame.as_ptr().addr()).is_err()) };
        rt[0] -= 8;
        holder[1] = 0x1234; // surface still attached: EndScene did not run
        unsafe { assert!(pop_is_default(image, h, frame.as_ptr().addr()).is_err()) };
        holder[1] = 0;
        hal[HAL_STACK_COUNT..HAL_STACK_COUNT + 8].copy_from_slice(&2usize.to_le_bytes());
        unsafe { assert!(pop_is_default(image, h, frame.as_ptr().addr()).is_err()) };
    }
}
