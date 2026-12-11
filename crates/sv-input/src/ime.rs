//! Engine keyboard lane: SDL3 key events delivered to the engine's own keyboard device.
//!
//! The retail engine polls a keyboard through three console calls issued by its frame poll
//! (`0840F780`): open with `{arg, handler}`, a per-frame update that calls the handler once per
//! pending event, and close. The handler (`0840FB40`) turns each key event into the engine's
//! Windows-VK key array; the engine's keyboard-and-mouse device diffs that array and emits its
//! own key events. This module owns the console half only: it queues SDL key transitions on the
//! window thread and replays them as console key events on the title thread that polls.
//!
//! SDL scancodes are USB HID keyboard usages, which is the code space of the console event, so
//! no key translation table lives here. The HID-to-VK step stays in the title's handler.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use crossbeam_queue::ArrayQueue;

/// `void handler(void* arg, const SceImeEvent* event)`, PS5 SysV64.
pub type Handler = unsafe extern "sysv64" fn(arg: *mut u8, event: *const u8);

const OK: i32 = 0;
const ERROR_BUSY: i32 = 0x80BC_0001_u32 as i32;
const ERROR_NOT_OPENED: i32 = 0x80BC_0002_u32 as i32;
const ERROR_INVALID_HANDLER: i32 = 0x80BC_0022_u32 as i32;
const ERROR_INVALID_ADDRESS: i32 = 0x80BC_0031_u32 as i32;

const EVENT_KEY_DOWN: u32 = 257;
const EVENT_KEY_UP: u32 = 258;
/// Event status bit 0: the key code field is valid. Bits 8..15 carry the HID modifier byte
/// (left Ctrl, Shift, Alt, GUI, then the right four); the handler reads exactly those bits.
const STATUS_KEYCODE_VALID: u32 = 1;

/// Console event: `u32 id`, padding, then a 0x40-byte parameter union. For key events the
/// union starts with `u16 keycode, u16 character, u32 status`.
pub const EVENT_SIZE: usize = 0x48;

const RELEASE_ALL: u16 = 0xFFFF;
const DOWN: u16 = 0x8000;

#[derive(Clone, Copy)]
struct Lane {
    arg: usize,
    handler: usize,
    held: [u64; 4],
}

impl Lane {
    /// HID modifier byte: usages 0xE0..=0xE7 are bits 32..=39 of the last word.
    fn modifiers(&self) -> u32 {
        ((self.held[3] >> 32) & 0xFF) as u32
    }

    fn status(&self) -> u32 {
        STATUS_KEYCODE_VALID | self.modifiers() << 8
    }

    /// Apply one queued item and append the console events it produces.
    fn apply(&mut self, item: u16, out: &mut Vec<[u8; EVENT_SIZE]>) {
        if item == RELEASE_ALL {
            let held = std::mem::take(&mut self.held);
            for usage in 0..256u16 {
                if held[usize::from(usage >> 6)] >> (usage & 63) & 1 != 0 {
                    out.push(event(EVENT_KEY_UP, usage, self.status()));
                }
            }
            return;
        }
        let (usage, down) = (item & 0xFF, item & DOWN != 0);
        let (word, bit) = (usize::from(usage >> 6), 1u64 << (usage & 63));
        if (self.held[word] & bit != 0) == down {
            return;
        }
        self.held[word] ^= bit;
        let id = if down { EVENT_KEY_DOWN } else { EVENT_KEY_UP };
        out.push(event(id, usage, self.status()));
    }
}

fn event(id: u32, usage: u16, status: u32) -> [u8; EVENT_SIZE] {
    let mut e = [0; EVENT_SIZE];
    e[..4].copy_from_slice(&id.to_le_bytes());
    e[8..10].copy_from_slice(&usage.to_le_bytes());
    // +0x0A character stays 0: the handler only counts printable characters and no reader of
    // that count was found, so no text is synthesized here.
    e[12..16].copy_from_slice(&status.to_le_bytes());
    e
}

static LANE: Mutex<Option<Lane>> = Mutex::new(None);
static OPEN: AtomicBool = AtomicBool::new(false);
static OVERFLOW: AtomicBool = AtomicBool::new(false);
static QUEUE: OnceLock<ArrayQueue<u16>> = OnceLock::new();

fn queue() -> &'static ArrayQueue<u16> {
    QUEUE.get_or_init(|| ArrayQueue::new(256))
}

fn lane() -> std::sync::MutexGuard<'static, Option<Lane>> {
    LANE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `SV_INPUT_ENGINE_KEYBOARD=0` keeps the lane open but silent (what the executing base's own
/// keyboard service delivers for this title: no key events).
pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SV_INPUT_ENGINE_KEYBOARD").is_none_or(|v| v != "0"))
}

fn push(item: u16) {
    // Nothing is queued while the title has no keyboard open: it would replay stale input.
    if OPEN.load(Ordering::Acquire) && queue().push(item).is_err() {
        OVERFLOW.store(true, Ordering::Release);
    }
}

/// Window thread: one physical key transition. `scancode` is the SDL scancode (HID usage).
pub fn key(scancode: u32, down: bool) {
    if (4..=0xFF).contains(&scancode) {
        push(scancode as u16 | if down { DOWN } else { 0 });
    }
}

/// Window thread: focus loss, overlay capture or shutdown. Every held key is released.
pub fn release_all() {
    if OPEN.load(Ordering::Acquire) && queue().push(RELEASE_ALL).is_err() {
        OVERFLOW.store(true, Ordering::Release);
    }
}

/// `sceImeKeyboardOpen(userId, param)`: `param+8` is the handler argument, `param+0x10` the
/// handler. The user ID is not interpreted (the title passes the "any user" value 254).
/// # Safety
/// Non-null `param` must be readable for 0x20 bytes.
pub unsafe fn keyboard_open(user: i32, param: *const u8) -> i32 {
    if param.is_null() {
        return ERROR_INVALID_ADDRESS;
    }
    // SAFETY: the caller provides the 0x20-byte console parameter block.
    let (arg, handler) = unsafe {
        (
            param.add(8).cast::<usize>().read_unaligned(),
            param.add(0x10).cast::<usize>().read_unaligned(),
        )
    };
    if handler == 0 {
        return ERROR_INVALID_HANDLER;
    }
    let mut lane = lane();
    if lane.is_some() {
        return ERROR_BUSY;
    }
    while queue().pop().is_some() {}
    OVERFLOW.store(false, Ordering::Release);
    *lane = Some(Lane { arg, handler, held: [0; 4] });
    OPEN.store(true, Ordering::Release);
    eprintln!(
        "SkylineVice sv-input engine keyboard opened: user={user} handler={handler:#x} arg={arg:#x} feed={}",
        enabled()
    );
    OK
}

/// `sceImeKeyboardClose(userId)`.
pub fn keyboard_close(_user: i32) -> i32 {
    OPEN.store(false, Ordering::Release);
    if lane().take().is_none() {
        return ERROR_NOT_OPENED;
    }
    OK
}

/// `sceImeUpdate(handler)`: replay the queued key transitions through the title's handler on
/// the calling title thread, in arrival order.
/// # Safety
/// `handler` must be the SysV64 event handler the title registered at open.
pub unsafe fn update(handler: usize) -> i32 {
    let mut events = Vec::new();
    let arg = {
        let mut guard = lane();
        let Some(lane) = guard.as_mut().filter(|lane| lane.handler == handler) else {
            return ERROR_NOT_OPENED;
        };
        let lost = OVERFLOW.swap(false, Ordering::AcqRel);
        while let Some(item) = queue().pop() {
            lane.apply(item, &mut events);
        }
        if lost {
            // Transitions were dropped; the held set is no longer trustworthy.
            lane.apply(RELEASE_ALL, &mut events);
        }
        lane.arg
    };
    if !events.is_empty() && crate::guest::tracing() {
        eprintln!("SV_INPUT_TRACE sceImeUpdate key_events={}", events.len());
    }
    // SAFETY: the address was checked against the handler registered by the title.
    let handler = unsafe { std::mem::transmute::<usize, Handler>(handler) };
    for event in &events {
        // SAFETY: the handler reads the event it is given; the lock is not held, so the
        // handler may call back into this module.
        unsafe { handler(arg as *mut u8, event.as_ptr()) };
    }
    OK
}

#[cfg(test)]
mod tests {
    use super::*;

    static SEEN: Mutex<Vec<(usize, u32, u16, u32)>> = Mutex::new(Vec::new());

    unsafe extern "sysv64" fn record(arg: *mut u8, event: *const u8) {
        // SAFETY: the lane passes a full EVENT_SIZE record.
        let e = unsafe { event.cast::<[u8; EVENT_SIZE]>().read() };
        SEEN.lock().unwrap().push((
            arg as usize,
            u32::from_le_bytes(e[..4].try_into().unwrap()),
            u16::from_le_bytes(e[8..10].try_into().unwrap()),
            u32::from_le_bytes(e[12..16].try_into().unwrap()),
        ));
    }

    fn drain() -> Vec<(usize, u32, u16, u32)> {
        std::mem::take(&mut *SEEN.lock().unwrap())
    }

    // One test: the lane is process-global state.
    #[test]
    fn key_transitions_replay_as_console_events_with_modifier_status() {
        let handler = record as *const () as usize;
        let mut param = [0u8; 0x20];
        param[8..16].copy_from_slice(&0x1234usize.to_le_bytes());
        param[16..24].copy_from_slice(&handler.to_le_bytes());
        // SAFETY: test-owned buffers and handler.
        unsafe {
            key(4, true); // not open: dropped
            assert_eq!(update(handler), ERROR_NOT_OPENED);
            assert_eq!(keyboard_open(254, param.as_ptr()), OK);
            assert_eq!(keyboard_open(254, param.as_ptr()), ERROR_BUSY);
            assert_eq!(update(handler + 1), ERROR_NOT_OPENED);
            assert_eq!(update(handler), OK);
            assert!(drain().is_empty());

            key(0xE1, true); // left shift: status bit 9
            key(4, true); // A
            key(4, true); // duplicate down is filtered
            key(0x1FF, true); // outside the handler's table
            key(4, false);
            assert_eq!(update(handler), OK);
            assert_eq!(
                drain(),
                [
                    (0x1234, EVENT_KEY_DOWN, 0xE1, 0x201),
                    (0x1234, EVENT_KEY_DOWN, 4, 0x201),
                    (0x1234, EVENT_KEY_UP, 4, 0x201),
                ]
            );

            key(0x1A, true); // W held, then focus is lost
            release_all();
            assert_eq!(update(handler), OK);
            assert_eq!(
                drain(),
                [
                    (0x1234, EVENT_KEY_DOWN, 0x1A, 0x201),
                    (0x1234, EVENT_KEY_UP, 0x1A, 1),
                    (0x1234, EVENT_KEY_UP, 0xE1, 1),
                ]
            );

            // Overflow drops transitions; the next update releases whatever was held.
            key(0xE4, true); // right ctrl: status bit 12
            for _ in 0..200 {
                key(5, true);
                key(5, false);
            }
            assert_eq!(update(handler), OK);
            let seen = drain();
            assert_eq!(seen[0], (0x1234, EVENT_KEY_DOWN, 0xE4, 0x1001));
            assert_eq!(seen.last().unwrap(), &(0x1234, EVENT_KEY_UP, 0xE4, 1));
            assert_eq!(update(handler), OK);
            assert!(drain().is_empty());

            assert_eq!(keyboard_close(254), OK);
            assert_eq!(keyboard_close(254), ERROR_NOT_OPENED);
        }
    }
}
