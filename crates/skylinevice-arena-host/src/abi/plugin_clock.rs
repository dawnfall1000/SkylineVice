//! Version 1 plugin native request: the read-only `GET_CLOCK_HOURS` script native.
//!
//! The plugin queues one request from any thread. The retail engine thread
//! (recurring quality tick, authorized, idle) invokes the stock
//! `PluginGetClockHours` with a host-owned call context, so the engine takes
//! its own lock around the read. No plugin pointer reaches retail.
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

pub const GET_CLOCK_HOURS: u64 = 0x3D4E_6E66_37D3_0DF7;
const INVALID_ARGUMENT: i32 = -1;
const UNSUPPORTED: i32 = -2;
const NOT_READY: i32 = -4;
const BUSY: i32 = -5;
const FUNCTION_OFFSET: usize = 0x10000;

/// Stock bytes of the retail function (75), checked in full before any call.
pub(crate) const STOCK: [u8; 75] = [
    0x55, 0x48, 0x89, 0xe5, 0x41, 0x56, 0x53, 0x83, 0x7f, 0x10, 0x00, 0x48, 0x89, 0xfb, 0x78, 0x29,
    0x4c, 0x8d, 0x35, 0xf9, 0x26, 0xba, 0x07, 0x4c, 0x89, 0xf7, 0xe8, 0x31, 0xc8, 0x4e, 0xf9, 0x48,
    0x63, 0x05, 0xba, 0x7e, 0x1d, 0x07, 0x48, 0x8b, 0x4b, 0x08, 0x4c, 0x89, 0xf7, 0x48, 0x89, 0x01,
    0x5b, 0x41, 0x5e, 0x5d, 0xe9, 0xc7, 0xc7, 0x4e, 0xf9, 0x48, 0x8b, 0x03, 0x48, 0xb9, 0xf7, 0x0d,
    0xd3, 0x37, 0x66, 0x6e, 0x4e, 0x3d, 0x48, 0x89, 0x08, 0xeb, 0xc5,
];

static FUNCTION: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PluginGetClockHours") + FUNCTION_OFFSET);

/// Native call context: `args`, `ret`, then `argc` at +0x10 and `retc` at +0x14.
#[repr(C)]
pub(crate) struct Context {
    pub args: *mut u64,
    pub ret: *mut u64,
    pub argc: u32,
    pub retc: u32,
}

type Native = unsafe extern "sysv64" fn(*mut Context);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    Queued,
    Running,
    Done(i64),
    Failed,
}

struct State {
    next: u64,
    ticket: Option<(u64, Slot)>,
    status: &'static str,
}

static STATE: Mutex<State> = Mutex::new(State {
    next: 1,
    ticket: None,
    status: "idle",
});
static PENDING: AtomicBool = AtomicBool::new(false);

#[allow(dead_code)]
pub(crate) fn status() -> &'static str {
    STATE.lock().map_or("poisoned", |state| state.status)
}

fn request(state: &Mutex<State>, hash: u64, ticket: *mut u64) -> i32 {
    if ticket.is_null() || !ticket.is_aligned() {
        return INVALID_ARGUMENT;
    }
    if hash != GET_CLOCK_HOURS {
        return UNSUPPORTED;
    }
    let Ok(mut state) = state.lock() else {
        return BUSY;
    };
    if state.ticket.is_some() {
        return BUSY;
    }
    let id = state.next;
    state.next = state.next.wrapping_add(1).max(1);
    state.ticket = Some((id, Slot::Queued));
    unsafe { ticket.write(id) };
    PENDING.store(true, Ordering::Release);
    0
}

fn poll(state: &Mutex<State>, ticket: u64, value: *mut i64) -> i32 {
    if ticket == 0 || value.is_null() || !value.is_aligned() {
        return INVALID_ARGUMENT;
    }
    let Ok(mut state) = state.lock() else {
        return INVALID_ARGUMENT;
    };
    match state.ticket {
        Some((id, slot)) if id == ticket => match slot {
            Slot::Queued | Slot::Running => NOT_READY,
            Slot::Done(hours) => {
                state.ticket = None;
                unsafe { value.write(hours) };
                0
            }
            Slot::Failed => {
                state.ticket = None;
                UNSUPPORTED
            }
        },
        _ => INVALID_ARGUMENT,
    }
}

/// # Safety
/// A non-null `ticket` must point to writable, aligned storage for one `u64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sv_plugin_v1_native_request(hash: u64, ticket: *mut u64) -> i32 {
    request(&STATE, hash, ticket)
}

/// # Safety
/// A non-null `value` must point to writable, aligned storage for one `i64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sv_plugin_v1_native_poll(ticket: u64, value: *mut i64) -> i32 {
    poll(&STATE, ticket, value)
}

/// Engine-thread entry, called only once the tick is authorized and idle.
pub(crate) fn service(image: *const u8) {
    if !PENDING.load(Ordering::Acquire) {
        return;
    }
    service_with(&STATE, &PENDING, || {
        let function = std::panic::catch_unwind(|| *FUNCTION)
            .map_err(|_| "PluginGetClockHours did not resolve")?;
        if image.is_null() {
            return Err("PluginGetClockHours image missing");
        }
        let code = image.wrapping_add(function);
        unsafe { run(code) }
    });
}

fn service_with(
    state: &Mutex<State>,
    pending: &AtomicBool,
    call: impl FnOnce() -> Result<i64, &'static str>,
) {
    pending.store(false, Ordering::Release);
    {
        let Ok(mut state) = state.lock() else { return };
        match state.ticket {
            Some((id, Slot::Queued)) => state.ticket = Some((id, Slot::Running)),
            _ => return,
        }
    }
    // The lock is not held across the native call: it takes the engine lock.
    let result = call();
    if let Ok(mut state) = state.lock()
        && let Some((id, Slot::Running)) = state.ticket
    {
        match result {
            Ok(hours) => {
                state.ticket = Some((id, Slot::Done(hours)));
                state.status = "ok";
            }
            Err(error) => {
                state.ticket = Some((id, Slot::Failed));
                state.status = error;
            }
        }
    }
}

/// # Safety
/// `code` must be the readable address of the retail function.
unsafe fn run(code: *const u8) -> Result<i64, &'static str> {
    let stock = unsafe { std::slice::from_raw_parts(code, STOCK.len()) };
    if stock != STOCK {
        return Err("PluginGetClockHours bytes do not match stock");
    }
    Ok(unsafe { invoke(std::mem::transmute::<*const u8, Native>(code)) })
}

/// # Safety
/// `native` must follow the retail context ABI.
unsafe fn invoke(native: Native) -> i64 {
    let mut args = [0u64; 1];
    let mut ret = [0u64; 1];
    let mut ctx = Context {
        args: args.as_mut_ptr(),
        ret: ret.as_mut_ptr(),
        argc: 0,
        retc: 1,
    };
    unsafe { native(&mut ctx) };
    ret[0] as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> (Mutex<State>, AtomicBool) {
        (
            Mutex::new(State {
                next: 1,
                ticket: None,
                status: "idle",
            }),
            AtomicBool::new(false),
        )
    }

    unsafe extern "sysv64" fn fixture(ctx: *mut Context) {
        let ctx = unsafe { &mut *ctx };
        assert_eq!((ctx.argc, ctx.retc), (0, 1));
        assert!(!ctx.args.is_null() && !ctx.ret.is_null());
        unsafe { ctx.ret.write((-5i64) as u64) };
    }

    #[test]
    fn context_layout_matches_stock_offsets() {
        assert_eq!(std::mem::offset_of!(Context, ret), 8);
        assert_eq!(std::mem::offset_of!(Context, argc), 0x10);
        assert_eq!(STOCK[8..11], [0x7f, 0x10, 0x00]);
        assert_eq!(STOCK.len(), 75);
    }

    #[test]
    fn sysv64_fixture_returns_signed_hour() {
        assert_eq!(unsafe { invoke(fixture) }, -5);
    }

    #[test]
    fn queue_poll_consume_and_busy() {
        let (state, pending) = fresh();
        let mut ticket = 0u64;
        let mut value = 0i64;
        assert_eq!(request(&state, 1, &mut ticket), UNSUPPORTED);
        assert_eq!(request(&state, GET_CLOCK_HOURS, std::ptr::null_mut()), -1);
        assert_eq!(request(&state, GET_CLOCK_HOURS, &mut ticket), 0);
        assert_eq!(ticket, 1);
        assert_eq!(request(&state, GET_CLOCK_HOURS, &mut ticket), BUSY);
        assert_eq!(poll(&state, ticket, &mut value), NOT_READY);
        assert_eq!(poll(&state, 99, &mut value), -1);
        assert_eq!(poll(&state, ticket, std::ptr::null_mut()), -1);
        service_with(&state, &pending, || Ok(-7));
        assert_eq!(poll(&state, 99, &mut value), -1);
        assert_eq!(poll(&state, ticket, &mut value), 0);
        assert_eq!(value, -7);
        assert_eq!(poll(&state, ticket, &mut value), -1);
        assert_eq!(request(&state, GET_CLOCK_HOURS, &mut ticket), 0);
        assert_eq!(ticket, 2);
    }

    #[test]
    fn service_without_ticket_does_not_call() {
        let (state, pending) = fresh();
        service_with(&state, &pending, || panic!("must not call"));
    }

    #[test]
    fn mismatch_and_resolution_failure_fail_closed() {
        let mut bytes = STOCK;
        bytes[40] ^= 1;
        assert!(unsafe { run(bytes.as_ptr()) }.is_err());
        let (state, pending) = fresh();
        let mut ticket = 0u64;
        let mut value = 0i64;
        assert_eq!(request(&state, GET_CLOCK_HOURS, &mut ticket), 0);
        service_with(&state, &pending, || Err("PluginGetClockHours did not resolve"));
        assert_eq!(state.lock().unwrap().status, "PluginGetClockHours did not resolve");
        assert_eq!(poll(&state, ticket, &mut value), UNSUPPORTED);
        assert_eq!(request(&state, GET_CLOCK_HOURS, &mut ticket), 0);
    }
}
