//! Retail command-span ownership. Never interpret a console DCB or replay a
//! deferred backing action on the native device.
use crate::startup_reader_chokes::startup_reader_deferred as deferred;
use crate::startup_worker_context::WORKER_CONTEXT;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::panic::{AssertUnwindSafe, catch_unwind};

// The engine's completion ABI reserves the upper byte for a lane. Our native
// arm only returns a real lane-0 stamp (positive, below 2^56).
const STOCK: u64 = u64::MAX;
const STOP: u64 = u64::MAX - 1;
static LABEL_BASE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ReaderDeferredSkylineviceReaderDeferredRangesImageOperand1") + 0x10000); // PE RVA
static ROLLOVER: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("RolloverRendererCommandContext") as _));
static SUBMIT: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("SubmitRendererCommandSpan") as _));

// SAFETY: ctx is the positively matched, live and exclusively owned title
// context. These are CPU cache/statistic publications, not console addresses.
unsafe fn invalidate_rollover_cpu(image: usize, ctx: usize, drained: bool) {
    unsafe {
        let put8 = |at, value| ((ctx + at) as *mut u8).write(value);
        let put16 = |at, value| ((ctx + at) as *mut u16).write_unaligned(value);
        let put32 = |at, value| ((ctx + at) as *mut u32).write_unaligned(value);
        let put64 = |at, value| ((ctx + at) as *mut u64).write_unaligned(value);
        let get32 = |at| ((ctx + at) as *const u32).read_unaligned();
        let get64 = |at| ((ctx + at) as *const u64).read_unaligned();
        let zero = |at, len| ((ctx + at) as *mut u8).write_bytes(0, len);
        // 011F71B6 and 011F7287/91. Never discard an unadmitted group.
        put32(0x12120, get32(0x12120).wrapping_add(1));
        if drained {
            put32(0x1e690, 0);
            put64(0x1e698, 0);
        }
        // 011F7A20..011F7B52: invalidate the old hardware-state cache
        // while leaving engine bindings and logical render selection intact.
        put8(0x49067, 0);
        zero(0x49040, 16);
        put64(0x49050, u64::MAX);
        put64(0x49058, u64::from(u32::MAX));
        put32(0x49060, u32::MAX);
        put8(0x49064, u8::MAX);
        zero(0x1e728, 36);
        for offset in (0..64).step_by(8) {
            put64(0x12250 + offset, !get64(0x121e0 + offset));
        }
        let default_float = ((image + (sv_core::sym!("CommandSpanInvalidateRolloverCpuImageOperand1") + 0x10000)) as *const u32).read_unaligned();
        for offset in (0..16).step_by(4) {
            put32(0x12230 + offset, default_float);
        }
        put32(0x1229c, !get32(0x1222c));
        put64(0x12240, 0);
        put64(0x12248, 0);
        put8(0x1228c, u8::MAX);
        put16(0x1228e, 0x1ff);
        put64(0x12290, 0);
        put16(0x12298, 0x1ff);
        put16(0x1229a, 0x100);
        put8(0x1229d, u8::MAX);
        put64(0x123b0, 0x0000_03ff_fffd_ffff);
        put64(0x123b8, 0x0000_0372_0002_f0ff);
        put32(0x12568, 0);
        zero(0x12590, 64);
        put8(0x12608, 0);
        put64(0x18, 0);
        put64(0x20, get64(0x20) | 0xff_ffff_ffff);
    }
}

fn with_primary<T>(
    image: usize,
    ctx: usize,
    live_tls: usize,
    f: impl FnOnce(&mut crate::startup_worker_context::StartupFirstFrame) -> Result<T>,
) -> Result<T> {
    WORKER_CONTEXT.with(|cell| {
        let mut worker = cell
            .try_borrow_mut()
            .context("rollover inside an active native render scope")?;
        let (owner, _) = worker
            .binding
            .context("rollover is not on the native renderer thread")?;
        worker.slot.cpu_state(owner)?;
        let frame = worker
            .first_frame
            .as_mut()
            .context("no native frame for rollover")?;
        ensure!(frame.owner == owner, "rollover changed worker owner");
        let (frame_image, identity) = frame.deferred_identity.context("unbound rollover frame")?;
        let key = frame
            .commands
            .active()
            .context("inactive rollover frame")?
            .key();
        ensure!(
            frame_image == image && identity.matches(image, live_tls, ctx, key),
            "foreign/unbound rollover context {ctx:#x}, tls={live_tls:#x}, frame={key:?}"
        );
        let (_, primary) = frame
            .primary
            .as_ref()
            .context("rollover before primary acquisition")?;
        ensure!(
            primary.lease.frame() == key
                && primary.frame == key
                && primary.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            "rollover primary layout or generation mismatch"
        );
        ensure!(
            frame.frame_capture.is_none(),
            "rollover during capture is not supported"
        );
        Ok(f(frame)?)
    })
}

unsafe fn rollover(image: usize, ctx: usize, child_flag: u32) -> Result<u64> {
    let (tls, live_ctx) = unsafe { deferred::guest_thread_context(image) };
    ensure!(
        ctx != 0 && ctx == live_ctx,
        "rollover receiver {ctx:#x} is not live TLS context {live_ctx:#x}"
    );
    with_primary(image, ctx, tls, |_| Ok(()))?;
    // These are ownership gates only; none is interpreted as Vulkan work.
    let word = |at| unsafe { ((ctx + at) as *const u32).read_unaligned() };
    let ptr = |at| unsafe { ((ctx + at) as *const usize).read_unaligned() };
    for (name, at) in [
        ("span arena", 0x12130),
        ("active command node", 0x12170),
        ("DCB base", 0x12610),
        ("DCB cursor", 0x12620),
        ("DCB allocation", 0x12650),
        ("DCB span", 0x12658),
        ("DCB callback node", 0x12660),
        ("optional post-roll command", 0x12670),
    ] {
        let value = ptr(at);
        ensure!(
            value == 0,
            "rollover needs legacy {name} replacement: ctx+{at:#x}={value:#x}"
        );
    }
    let retire = word(0x12188);
    ensure!(
        retire == 0,
        "rollover has {retire} unlowered retirement entries"
    );
    // 011F7B52 tests only the low byte; the context owns its child. Keep the
    // inactive-child skip at 011F7B67, but never silently submit a live ACB.
    if child_flag as u8 != 0 {
        let child = ptr(0x12108);
        ensure!(
            child == 0 || unsafe { ((child + 0x12124) as *const u8).read() } != 1,
            "rollover child {child:#x} has no joined native ACB receipt"
        );
    }
    sv_frame::startup_sync_owner::validate_primary_segment()?;
    let count = word(0x1e690);
    if count != 0 {
        unsafe { deferred::record_rollover_ranges(image, ctx, count) }?;
    }
    let stamp = with_primary(image, ctx, tls, |frame| {
        let (output, primary) = frame
            .primary
            .as_ref()
            .context("rollover primary disappeared")?;
        let mut output = output
            .lock()
            .map_err(|_| anyhow::anyhow!("rollover output lock poisoned"))?;
        unsafe { output.rollover_primary(&mut frame.commands, primary, image as *mut u8) }
    })?;
    unsafe { invalidate_rollover_cpu(image, ctx, count != 0) };
    Ok(stamp)
}

/// SysV entry shared by the rollover and closed-span detours. Only positive
/// console-device ownership can replay stock. Do not treat opaque closed
/// records as logical work or return an invented completion stamp.
/// # Safety
/// `image` is the loaded retail image and receiver/flag/return are from the
/// original guest entry. Only the authenticated live rollover ctx is read.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_command_span(
    image: usize,
    receiver: usize,
    child_flag: u32,
    site: u32,
    caller: usize,
) -> u64 {
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<u64> {
        ensure!(image != 0, "missing command-span image");
        let labels = unsafe { ((image + (*LABEL_BASE)) as *const u64).read_unaligned() };
        if labels != 0 {
            return Ok(STOCK);
        }
        if site == *ROLLOVER {
            unsafe { rollover(image, receiver, child_flag) }
        } else if site == *SUBMIT {
            bail!(
                "closed span {receiver:#x} has no published native span owner; retained backing actions must be lowered at their producer"
            )
        } else {
            bail!("unknown command-span entry")
        }
    }));
    match result {
        Ok(Ok(value)) => value,
        Ok(Err(err)) => {
            eprintln!(
                "SkylineVice command span {site:08X} refused: ret={:#x} receiver={receiver:#x}: {err:#}",
                caller.wrapping_sub(image).wrapping_sub(0x10000)
            );
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice command span {site:08X} panicked");
            STOP
        }
    }
}

// ---- w2-15: census pin ----
// `01969FC0` ActivateRetailCameraConstants (root 183, `036DCC70`) calls the rollover entry at
// `0196AD9F`/`0196AE60` (RDI = live ctx RBX, ESI = 1) only when the ring check at `0196AD61..78`
// fails. The `011F7180` entry detour serves every caller; the return word is diagnostic only.
#[cfg(test)]
mod w2_15_census {
    const ROWS: &[(u32, u32)] = &[(0x0196_AD9F, 0x0196_ADA4), (0x0196_AE60, 0x0196_AE65)];

    #[test]
    fn w2_15_rollover_calls_use_the_shared_entry() {
        assert_eq!(*super::ROLLOVER, (sv_core::sym!("RolloverRendererCommandContext") as u32));
        for &(site, ret) in ROWS {
            assert_eq!(ret, site + 5);
        }
    }
}
