//! Fixture DLL: the real startup_state_flush.rs (std only) behind its sysv64 export, plus
//! scope control entry points for tools/title-startup/tests/prim/test_ps5_state_flush.py.
#![allow(dead_code, clippy::missing_safety_doc)]

#[path = "../src/abi/startup_witness_trace.rs"]
mod startup_witness_trace;

#[path = "../src/prim/startup_state_flush.rs"]
mod flush;

use std::cell::RefCell;

thread_local! {
    static OPEN: RefCell<Vec<flush::NativeEmitScope>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_open_scope(ctx: usize) {
    OPEN.with(|o| o.borrow_mut().push(flush::enter_native_emitter(ctx)));
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_close_scope() {
    OPEN.with(|o| {
        o.borrow_mut().pop();
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_counter(which: u32) -> u64 {
    let c = flush::counters();
    match which {
        0 => c.stock,
        1 => c.native,
        _ => c.stop,
    }
}
