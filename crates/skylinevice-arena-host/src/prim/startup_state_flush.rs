//! Native owner of the renderer state-flush choke points (target/handoff-r21-p7.md).
//!
//! ELF VAs; PE RVA = VA + 0x10000. Std-only on purpose: the module is compiled
//! verbatim into a fixture DLL by `tests/prim/test_ps5_state_flush.py`.
//!
//! # What this owns
//!
//! Every console register writer of the draw/dispatch state path
//! (`sceAgcDcbSetCxRegistersIndirect`, `...ShRegistersIndirect`,
//! `...UcRegistersIndirect`, `...UcRegisterDirect`, `sceAgcCbSetShRegister{s,Range}Direct`,
//! `sceAgcDcbSetIndexSize_0600`, `sceAgcDcbSetNumInstances`,
//! `sceAgcGetDataPacketPayloadAddress_0090`) is reached from two engine
//! functions whose inputs still carry engine meaning:
//!
//! * `FlushRetailPendingDrawState` `00129BB0(ctx, dirty)`. Walks the dirty-bit
//!   mask (`dirty | ctx+0x20 | ctx+0x123B0`), packs colour / depth / raster /
//!   viewport / scissor / blend / stencil / index-size / stream state out of
//!   `ctx` into console register lists, then tail-jumps into `002EC680`.
//! * `002EC680(ctx, dirty)`, the shader-resource bind builder. Packs the SH
//!   user-data tables (`00129840` range writer + payload address, `001299B0`
//!   table release) into the console DCB at `ctx+0x12610`.
//!
//! The 25 direct callers of `00129BB0` and the 14 of `002EC680` are all
//! draw/dispatch emitters (`0006E830`, `0008DF30`, `00074A50`, `0009B250` pass
//! bodies, the `002Cxxxx..003xxxxx` render-pass bodies). The two entries are
//! the single choke serving all of them; there is no per-callsite arm.
//!
//! # Contract
//!
//! The emitter that has already lowered its draw/dispatch natively (the
//! reader-draw owner for `0006E830/0008DF30`, later `00074A50` and the pass
//! bodies) opens a [`NativeEmitScope`] for its `ctx`. While a scope for `ctx` is
//! open on the calling thread, the two entries return **native**: the console
//! packaging is skipped and the thunk returns to the caller. Everything the
//! flush would have published to the console stream stays pending, exactly as
//! the native draw owner already leaves it (dirty bits at `ctx+0x20` pending,
//! register caches `ctx+4905C/49060/49064/49068` and legacy-storage refcounts
//! untouched, so the next stock emitter re-emits them).
//!
//! * No open scope for `ctx` -> **stock**: the original prologue is replayed and
//!   the stock body runs unchanged. This is the only behaviour until an owner
//!   opens a scope, so installing the thunks alone changes nothing.
//! * Scope open and `ctx+0x1E690` (pending deferred renderer operations, drained
//!   by the flush through `000227E0`) nonzero -> **stop**: the flush would run
//!   real engine work (clears / copies) in front of the draw, and the native
//!   emitter must drain it through the deferred owner first.
//! * Scope open for another ctx, wrong thread, or a null ctx -> **stop** for
//!   null, stock otherwise (a stock emitter nested next to a native one keeps
//!   its console stream).
//!
//! Status protocol shared with the other reader chokes: 0 stock, 1 native,
//! anything else -> focused `UD2` in the thunk with registers restored.
//!
//! The scope is thread-local (the engine builds a draw on one thread), so the
//! module takes no lock. The only shared state is relaxed atomic counters.

#![allow(dead_code)]

use std::cell::RefCell;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

pub(crate) const STOCK: u32 = 0;
pub(crate) const NATIVE: u32 = 1;
pub(crate) const STOP: u32 = 2;

/// `FlushRetailPendingDrawState`.
pub(crate) static SITE_FLUSH: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("StateFlushSiteFlush"));
/// Shader-resource (SH user data) bind builder; tail target of the flush.
pub(crate) static SITE_SH_BIND: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("StateFlushSiteShBind"));

/// Pending deferred renderer operation count (`mov r12d,[r9+1E690h]` at `00129D74`).
pub(crate) const CTX_DEFERRED_COUNT: usize = 0x1E690;
/// Console DCB writer sub-object (`lea rax,[r9+12610h]` at `00129D7B`), first
/// argument of the register writers.
pub(crate) const CTX_DCB: usize = 0x12610;

thread_local! {
    static SCOPES: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

static C_STOCK: AtomicU64 = AtomicU64::new(0);
static C_NATIVE: AtomicU64 = AtomicU64::new(0);
static C_STOP: AtomicU64 = AtomicU64::new(0);

/// Open native emitter scope. `!Send`: it must close on the thread that opened it.
pub(crate) struct NativeEmitScope {
    ctx: usize,
    _thread: PhantomData<*const ()>,
}

/// Declares that the calling thread is recording a natively lowered draw or
/// dispatch for the renderer context `ctx`. Scopes nest (LIFO).
pub(crate) fn enter_native_emitter(ctx: usize) -> NativeEmitScope {
    SCOPES.with(|s| s.borrow_mut().push(ctx));
    NativeEmitScope {
        ctx,
        _thread: PhantomData,
    }
}

impl Drop for NativeEmitScope {
    fn drop(&mut self) {
        SCOPES.with(|s| {
            let mut s = s.borrow_mut();
            // Scopes close LIFO in normal flow; tolerate unwinding out of order
            // by removing the innermost matching entry.
            if let Some(at) = s.iter().rposition(|c| *c == self.ctx) {
                s.remove(at);
            }
        });
    }
}

/// True while a native emitter scope for `ctx` is open on this thread.
pub(crate) fn in_native_emitter(ctx: usize) -> bool {
    SCOPES.with(|s| s.borrow().contains(&ctx))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Counters {
    pub stock: u64,
    pub native: u64,
    pub stop: u64,
}

pub(crate) fn counters() -> Counters {
    Counters {
        stock: C_STOCK.load(Ordering::Relaxed),
        native: C_NATIVE.load(Ordering::Relaxed),
        stop: C_STOP.load(Ordering::Relaxed),
    }
}

/// Pure decision; `read_u32` reads guest memory at `ctx + offset`.
pub(crate) fn decide(
    site: u32,
    ctx: usize,
    in_scope: bool,
    read_u32: &dyn Fn(usize) -> u32,
) -> Result<u32, String> {
    if site != (*SITE_FLUSH as u32) && site != (*SITE_SH_BIND as u32) {
        return Err(format!("unknown state-flush site {site:#010x}"));
    }
    if ctx == 0 {
        return Err(format!(
            "state flush {site:#010x} with a null renderer context"
        ));
    }
    if !in_scope {
        return Ok(STOCK);
    }
    let pending = read_u32(ctx + CTX_DEFERRED_COUNT);
    if pending != 0 {
        return Err(format!(
            "state flush {site:#010x} inside a native emitter with {pending} pending deferred renderer operations (ctx+1E690)"
        ));
    }
    Ok(NATIVE)
}

fn count(status: u32) {
    match status {
        STOCK => C_STOCK.fetch_add(1, Ordering::Relaxed),
        NATIVE => C_NATIVE.fetch_add(1, Ordering::Relaxed),
        _ => C_STOP.fetch_add(1, Ordering::Relaxed),
    };
}

/// Linked pass the shader-resource builder dereferences unconditionally
/// (`mov r12,[rdi+121D8h]` at `002EC68E`, then `[r12+54h]`, `[r12+50h+n]`).
pub(crate) const CTX_PASS: usize = 0x121D8;

/// `fn(image, pass) -> bool`: whether `pass` is a native pass identity
/// (registered by the shared configuration-bind owner `startup_config_bind`).
/// Stored as an address so this module stays std-only for its fixture DLL.
static NATIVE_PASS_PROBE: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn register_native_pass_probe(probe: fn(usize, usize) -> bool) {
    NATIVE_PASS_PROBE.store(probe as usize, Ordering::Release);
}

fn native_pass(image: usize, pass: usize) -> bool {
    let probe = NATIVE_PASS_PROBE.load(Ordering::Acquire);
    if probe == 0 || pass == 0 {
        return false;
    }
    let probe: fn(usize, usize) -> bool = unsafe { std::mem::transmute(probe) };
    probe(image, pass)
}

/// Outside a native emitter scope the stock bind builder would walk the
/// linked pass's stage tables. A native pass identity has none: stop here
/// with the identity instead of letting the stock body read past it.
pub(crate) fn stock_walk_of_native_pass(site: u32, ctx: usize, pass: usize, native: bool) -> Result<(), String> {
    if site == (*SITE_SH_BIND as u32) && native {
        return Err(format!(
            "stock shader-resource builder {site:#010x} on native linked pass {pass:#x} (ctx {ctx:#x}+121D8): no native emitter owns this draw"
        ));
    }
    Ok(())
}

/// Entry bridge. `site` is the entry VA, `ctx` the renderer context (`rdi` of
/// both entries), `dirty` the entry's dirty mask (`rsi`; reported on a stop).
pub(crate) unsafe fn state_flush_entry(site: u32, ctx: usize, dirty: u64) -> u32 {
    unsafe { state_flush_entry_for(0, site, ctx, dirty) }
}

/// [`state_flush_entry`] with the title image, so a stock walk of a native
/// linked pass becomes a focused stop.
pub(crate) unsafe fn state_flush_entry_for(image: usize, site: u32, ctx: usize, dirty: u64) -> u32 {
    let status = std::panic::catch_unwind(|| {
        let read = |address: usize| unsafe { (address as *const u32).read_unaligned() };
        let in_scope = in_native_emitter(ctx);
        let status = decide(site, ctx, in_scope, &read)?;
        if status == STOCK && image != 0 && ctx != 0 {
            let pass = unsafe { ((ctx + CTX_PASS) as *const usize).read_unaligned() };
            stock_walk_of_native_pass(site, ctx, pass, native_pass(image, pass))?;
        }
        Ok::<u32, String>(status)
    });
    let status = match status {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice state flush stop (dirty {dirty:#x}): {error}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice state flush panicked at {site:#010x}");
            STOP
        }
    };
    count(status);
    if status == STOCK && crate::startup_witness_trace::enabled() {
        let stock = C_STOCK.load(Ordering::Relaxed);
        if stock.is_power_of_two() || crate::startup_witness_trace::first("state_flush_stock_site", u64::from(site)) {
            crate::startup_witness_trace::emit("g9", site, "state_flush_stock", format_args!(
                "ctx={ctx:#x} dirty={dirty:#x} stock={stock} native={} stop={}",
                C_NATIVE.load(Ordering::Relaxed), C_STOP.load(Ordering::Relaxed)));
        }
    }
    status
}

/// Thunk ABI: `(image, site, ctx, dirty)` in SysV registers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_state_flush_choke(
    image: usize,
    site: u32,
    ctx: usize,
    dirty: u64,
) -> u32 {
    unsafe { state_flush_entry_for(image, site, ctx, dirty) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx_with_deferred(n: u32) -> (Vec<u8>, usize) {
        let mut mem = vec![0u8; CTX_DEFERRED_COUNT + 16];
        mem[CTX_DEFERRED_COUNT..CTX_DEFERRED_COUNT + 4].copy_from_slice(&n.to_le_bytes());
        let base = mem.as_ptr() as usize;
        (mem, base)
    }

    #[test]
    fn no_scope_is_stock_for_both_entries() {
        let (_m, ctx) = ctx_with_deferred(7);
        for site in [(*SITE_FLUSH as u32), (*SITE_SH_BIND as u32)] {
            assert_eq!(unsafe { state_flush_entry(site, ctx, 0xFF) }, STOCK);
        }
    }

    #[test]
    fn scope_skips_console_packaging_and_closes() {
        let (_m, ctx) = ctx_with_deferred(0);
        {
            let _scope = enter_native_emitter(ctx);
            assert!(in_native_emitter(ctx));
            for site in [(*SITE_FLUSH as u32), (*SITE_SH_BIND as u32)] {
                assert_eq!(unsafe { state_flush_entry(site, ctx, 0x20800000) }, NATIVE);
            }
        }
        assert!(!in_native_emitter(ctx));
        assert_eq!(unsafe { state_flush_entry((*SITE_FLUSH as u32), ctx, 1) }, STOCK);
    }

    #[test]
    fn pending_deferred_work_stops_inside_a_scope_only() {
        let (_m, ctx) = ctx_with_deferred(3);
        assert_eq!(unsafe { state_flush_entry((*SITE_FLUSH as u32), ctx, 1) }, STOCK);
        let _scope = enter_native_emitter(ctx);
        assert_eq!(unsafe { state_flush_entry((*SITE_FLUSH as u32), ctx, 1) }, STOP);
    }

    #[test]
    fn other_context_and_other_thread_stay_stock() {
        let (_a, ctx_a) = ctx_with_deferred(0);
        let (_b, ctx_b) = ctx_with_deferred(0);
        let _scope = enter_native_emitter(ctx_a);
        assert_eq!(unsafe { state_flush_entry((*SITE_FLUSH as u32), ctx_b, 1) }, STOCK);
        let seen = std::thread::spawn(move || unsafe { state_flush_entry((*SITE_FLUSH as u32), ctx_a, 1) })
            .join()
            .unwrap();
        assert_eq!(seen, STOCK, "the scope is thread-local");
    }

    #[test]
    fn nested_scopes_unwind_in_any_order() {
        let (_m, ctx) = ctx_with_deferred(0);
        let outer = enter_native_emitter(ctx);
        let inner = enter_native_emitter(ctx);
        drop(outer);
        assert!(
            in_native_emitter(ctx),
            "inner scope keeps the context native"
        );
        drop(inner);
        assert!(!in_native_emitter(ctx));
    }

    #[test]
    fn null_context_unknown_site_and_counters() {
        let before = counters();
        assert_eq!(unsafe { state_flush_entry((*SITE_FLUSH as u32), 0, 0) }, STOP);
        assert_eq!(unsafe { state_flush_entry(0x1234, 8, 0) }, STOP);
        let after = counters();
        assert!(
            after.stop >= before.stop + 2,
            "other tests stop concurrently"
        );
    }

    #[test]
    fn stock_builder_never_walks_a_native_linked_pass() {
        assert!(stock_walk_of_native_pass((*SITE_SH_BIND as u32), 8, 0x1000, true).is_err());
        assert!(stock_walk_of_native_pass((*SITE_SH_BIND as u32), 8, 0x1000, false).is_ok());
        // The flush entry itself does not read the pass; its tail jump re-enters
        // the builder thunk, which carries the gate.
        assert!(stock_walk_of_native_pass((*SITE_FLUSH as u32), 8, 0x1000, true).is_ok());
        // Without an image the entry keeps the original stock contract.
        let (_m, ctx) = ctx_with_deferred(0);
        assert_eq!(unsafe { state_flush_entry_for(0, (*SITE_SH_BIND as u32), ctx, 0) }, STOCK);
    }
}
