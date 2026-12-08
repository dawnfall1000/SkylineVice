//! Console ABI adapter for the engine-side installer. Neither this module nor
//! the native snapshot owner calls a console provider.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use crossbeam_queue::ArrayQueue;

use crate::{
    PORT_COUNT, SvPadState, read, set_lightbar, set_trigger_effect, set_vibration, shared,
};

const PORTS: usize = PORT_COUNT as usize;

#[derive(Clone, Copy, PartialEq, Eq)]
struct UserIds([i32; PORTS]);

impl UserIds {
    fn new(ids: [i32; PORTS]) -> Option<Self> {
        ids.iter()
            .enumerate()
            .all(|(port, id)| *id >= 0 && !ids[..port].contains(id))
            .then_some(Self(ids))
    }

    fn for_port(self, port: i32) -> Option<i32> {
        self.0.get(port as usize).copied()
    }

    fn port_for(self, id: i32) -> Option<i32> {
        self.0.iter().position(|&user| user == id).map(|p| p as i32)
    }

    fn logged_in(self, connected: [bool; PORTS]) -> [i32; PORTS] {
        let mut users = [-1; PORTS];
        for (dst, user) in users.iter_mut().zip(
            self.0
                .into_iter()
                .zip(connected)
                .filter_map(|(id, connected)| connected.then_some(id)),
        ) {
            *dst = user;
        }
        users
    }
}

static KYTY_USERS: OnceLock<UserIds> = OnceLock::new();

/// Bind all configured Kyty player IDs before the guest can call the input ABI.
/// Rebinding the same title-process configuration is harmless; a change is not.
pub fn bind_kyty_user_ids(ids: [i32; PORTS]) -> bool {
    let Some(ids) = UserIds::new(ids) else {
        return false;
    };
    *KYTY_USERS.get_or_init(|| ids) == ids
}

pub(crate) fn configured_user_for_port(port: i32) -> Option<i32> {
    KYTY_USERS.get()?.for_port(port)
}
#[cfg(test)]
#[test]
fn kyty_user_ids_are_not_inferred_from_the_primary_id() {
    let ids = UserIds::new([4242, 9001, 8250, 10010]).unwrap();
    assert_eq!(ids.for_port(0), Some(4242));
    assert_eq!(ids.for_port(3), Some(10010));
    assert_eq!(ids.for_port(-1), None);
    assert_eq!(ids.port_for(8250), Some(2));
    assert_eq!(ids.port_for(4243), None);
    assert_eq!(
        ids.logged_in([true, false, true, false]),
        [4242, 8250, -1, -1]
    );
    assert!(UserIds::new([0, 256, 512, 768]).is_some());
    assert!(UserIds::new([7, 7, 8, 9]).is_none());
    assert!(UserIds::new([0, -1, 512, 768]).is_none());
}

const PAD_BAD_HANDLE: i32 = 0x8092_0001_u32 as i32;
const PAD_BAD_USER: i32 = 0x8092_0002_u32 as i32;
const USER_NOT_INITIALIZED: i32 = 0x8096_0002_u32 as i32;
const USER_NO_EVENT: i32 = 0x8096_0007_u32 as i32;
const USER_BAD_ARG: i32 = 0x8096_0005_u32 as i32;
const DEFAULT_LED: [[u8; 3]; PORT_COUNT as usize] =
    [[0, 64, 255], [255, 0, 0], [0, 255, 0], [255, 0, 128]];

static INITIAL_LOGIN: AtomicBool = AtomicBool::new(false);
static SEEN_PHYSICAL_PORT0: AtomicBool = AtomicBool::new(false);
static EVENTS: OnceLock<ArrayQueue<[i32; 2]>> = OnceLock::new();
static STARTUP_PAD_LOGIN: StartupPadLogin = StartupPadLogin::new();

/// A pad already in the SDL enumeration does not produce a later hotplug
/// login. Keep that physical generation eligible for one notification when
/// the title switches to its post-install consumers, independent of the
/// initial local-user login and the keyboard fallback.
struct StartupPadLogin {
    generation: OnceLock<Option<u64>>,
    state: AtomicU8,
}

impl StartupPadLogin {
    const DORMANT: u8 = 0;
    const PENDING: u8 = 1;
    const SPENT: u8 = 2;

    const fn new() -> Self {
        Self {
            generation: OnceLock::new(),
            state: AtomicU8::new(Self::DORMANT),
        }
    }

    fn remember(&self, raw: SvPadState) {
        let _ = self
            .generation
            .set((raw.connected != 0).then_some(raw.connect_generation));
    }

    fn arm(&self) {
        let _ = self.state.compare_exchange(
            Self::DORMANT,
            Self::PENDING,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }

    fn take(&self, current: impl FnOnce() -> Option<SvPadState>) -> Option<u64> {
        if self.state.load(Ordering::Acquire) != Self::PENDING
            || self
                .state
                .compare_exchange(
                    Self::PENDING,
                    Self::SPENT,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                )
                .is_err()
        {
            return None;
        }
        let generation = self.generation.get().copied().flatten()?;
        current().filter(|s| s.connected != 0 && s.connect_generation == generation)?;
        Some(generation)
    }
}

pub(crate) fn remember_startup_port0(raw: SvPadState) {
    STARTUP_PAD_LOGIN.remember(raw);
}

/// Allow the existing UserService worker to see one login for the actual
/// launch pad. Idempotent across lifecycle restarts; never changes Pad data.
pub fn arm_startup_pad_login() {
    STARTUP_PAD_LOGIN.arm();
}

#[cfg(test)]
#[test]
fn launch_login_does_not_replay_for_absent_disconnected_or_rebound_pad() {
    let launch = SvPadState {
        connected: 1,
        connect_generation: 7,
        ..SvPadState::NEUTRAL
    };
    let rebound = SvPadState {
        connect_generation: 8,
        ..launch
    };
    for (first, current) in [
        (SvPadState::NEUTRAL, launch),
        (launch, SvPadState::NEUTRAL),
        (launch, rebound),
    ] {
        let login = StartupPadLogin::new();
        login.remember(first);
        login.arm();
        assert_eq!(login.take(|| Some(current)), None);
        login.arm();
        assert_eq!(login.take(|| Some(launch)), None);
    }
}

pub(crate) fn prepare() {
    EVENTS.get_or_init(|| ArrayQueue::new(128));
}

/// Engine-boundary call trace for the menu-path witness boot. On when
/// `SV_INPUT_TRACE=1` or `SKYLINEVICE_TRACE_WITNESS=1`; off, each call pays one relaxed load.
/// Every site has its own small budget so the log proves reach without flooding it.
pub(crate) fn tracing() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        ["SV_INPUT_TRACE", "SKYLINEVICE_TRACE_WITNESS"]
            .iter()
            .any(|name| std::env::var_os(name).is_some_and(|v| v == "1"))
    })
}

fn budget(counter: &AtomicU32, limit: u32) -> bool {
    tracing() && counter.fetch_add(1, Ordering::Relaxed) < limit
}

macro_rules! trace {
    ($limit:expr, $($arg:tt)*) => {{
        static N: AtomicU32 = AtomicU32::new(0);
        if budget(&N, $limit) {
            eprintln!("SV_INPUT_TRACE {}", format_args!($($arg)*));
        }
    }};
}

pub(crate) fn physical_change(old: SvPadState, new: SvPadState) {
    let (Some(queue), Some(user)) = (EVENTS.get(), configured_user_for_port(0)) else {
        return;
    };
    let rebound = old.connect_generation != new.connect_generation;
    // Keep the existing primary physical-pad notifications; the local user
    // itself stays logged in even with only keyboard fallback.
    if old.connected != 0 && (new.connected == 0 || rebound) {
        let _ = queue.push([1, user]);
    }
    if new.connected != 0 && (old.connected == 0 || rebound) {
        let seen = SEEN_PHYSICAL_PORT0.swap(true, Ordering::AcqRel);
        if seen || INITIAL_LOGIN.load(Ordering::Acquire) {
            let _ = queue.push([0, user]);
        }
    }
}

fn port(handle: i32) -> Option<i32> {
    (1..=PORT_COUNT).contains(&handle).then(|| handle - 1)
}
fn connection_count(pad: SvPadState) -> u8 {
    let count = pad.connect_generation as u8;
    if count == 0 && pad.connected != 0 {
        1
    } else {
        count
    }
}

pub fn pad_init() -> i32 {
    trace!(4, "scePadInit -> 0");
    0
}

pub fn pad_open(user: i32, kind: i32, index: i32, _param: *const u8) -> i32 {
    let port = KYTY_USERS
        .get()
        .and_then(|ids| ids.port_for(user))
        .unwrap_or(-1);
    let rc = if kind != 0 || index != 0 || port < 0 || !shared::port_logged_in(port) {
        PAD_BAD_USER
    } else {
        port + 1
    };
    trace!(
        16,
        "scePadOpen user={user:#x} kind={kind} index={index} port={port} user_for_port={:#x} -> {rc:#x}",
        shared::user_for_port(port)
    );
    rc
}

fn write<T>(out: *mut T, value: T, error: i32) -> i32 {
    if out.is_null() {
        return error;
    }
    // SAFETY: private helper, callers are unsafe ABI entry points that require
    // writable output storage for non-null pointers. No alignment is assumed.
    unsafe {
        out.write_unaligned(value);
    }
    0
}

fn bytes<const N: usize>(arg: *const u8) -> Option<[u8; N]> {
    if arg.is_null() {
        return None;
    }
    // SAFETY: private helper called only by unsafe ABI entry points under
    // their documented per-argument read extents. Byte arrays need no alignment.
    Some(unsafe { arg.cast::<[u8; N]>().read() })
}

fn pack_pad(s: SvPadState) -> [u8; 0x78] {
    // Pinned AnyPS5 core/libs/SceTypes.hpp:1178–1218. In particular +0x38
    // is reserved and the first actual finger coordinate starts at +0x3c.
    let mut dst = [0; 0x78];
    dst[..4].copy_from_slice(&s.buttons.to_le_bytes());
    dst[4..10].copy_from_slice(&[s.lx, s.ly, s.rx, s.ry, s.l2, s.r2]);
    for (i, f) in s
        .orientation
        .into_iter()
        .chain(s.accel)
        .chain(s.gyro)
        .enumerate()
    {
        dst[12 + 4 * i..16 + 4 * i].copy_from_slice(&f.to_le_bytes());
    }
    dst[0x34] = s.touch_count.min(2);
    for i in 0..usize::from(dst[0x34]) {
        let at = 0x3c + i * 8;
        dst[at..at + 2].copy_from_slice(&s.touch_x[i].to_le_bytes());
        dst[at + 2..at + 4].copy_from_slice(&s.touch_y[i].to_le_bytes());
        dst[at + 4] = i as u8;
    }
    dst[0x4c] = s.connected as u8;
    dst[0x50..0x58].copy_from_slice(&s.timestamp_us.to_le_bytes());
    dst[0x68] = connection_count(s);
    dst
}

/// # Safety
/// Non-null `out` must be writable for 0x78 bytes.
pub unsafe fn pad_read_state(handle: i32, out: *mut u8) -> i32 {
    if out.is_null() {
        return PAD_BAD_HANDLE;
    }
    let Some(state) = port(handle).and_then(read) else {
        trace!(8, "scePadReadState handle={handle} -> BAD_HANDLE");
        return PAD_BAD_HANDLE;
    };
    // First reads, then every change of the (connected, buttons) pair, within a budget.
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);
    static FIRST: AtomicU32 = AtomicU32::new(0);
    if tracing() {
        let key = u64::from(state.connected) << 32 | u64::from(state.buttons);
        let first = FIRST.fetch_add(1, Ordering::Relaxed) < 6;
        if LAST.swap(key, Ordering::Relaxed) != key || first {
            trace!(
                96,
                "scePadReadState handle={handle} connected={} class={} buttons={:#x} sticks={:02x}{:02x}/{:02x}{:02x} l2/r2={:02x}/{:02x} gen={} (engine return site ELF 08412402)",
                state.connected,
                state.device_class,
                state.buttons,
                state.lx,
                state.ly,
                state.rx,
                state.ry,
                state.l2,
                state.r2,
                state.connect_generation
            );
        }
    }
    write(out.cast(), pack_pad(state), PAD_BAD_HANDLE)
}

/// # Safety
/// Non-null `out` must be writable for 28 bytes.
pub unsafe fn pad_get_controller_information(handle: i32, out: *mut u8) -> i32 {
    let Some(state) = port(handle).and_then(shared::peek) else {
        return PAD_BAD_HANDLE;
    };
    trace!(
        8,
        "scePadGetControllerInformation handle={handle} connected={} connection_count={}",
        state.connected,
        connection_count(state)
    );
    // Every mapped controller is a standard PS5 input device, not a wheel or guitar.
    // Pinned SceTypes.hpp:1091–1110 and libScePad/Export.cpp:205–229.
    let mut info = [0u8; 28];
    info[..4].copy_from_slice(&44.86f32.to_le_bytes());
    info[4..6].copy_from_slice(&1920u16.to_le_bytes());
    info[6..8].copy_from_slice(&1080u16.to_le_bytes());
    info[8..13].copy_from_slice(&[13, 13, 0, connection_count(state), state.connected as u8]);
    write(out.cast(), info, PAD_BAD_HANDLE)
}

/// # Safety
/// Non-null `out` must be writable for one byte.
pub unsafe fn pad_is_remote(handle: i32, out: *mut u8) -> i32 {
    if port(handle).is_none() {
        return PAD_BAD_HANDLE;
    }
    write(out, 0, PAD_BAD_HANDLE)
}

pub fn pad_close(handle: i32) -> i32 {
    if port(handle).is_none() {
        return PAD_BAD_HANDLE;
    }
    0
}

/// # Safety
/// Non-null `param` must be readable for two bytes.
pub unsafe fn pad_set_vibration(handle: i32, param: *const u8) -> i32 {
    let Some(port) = port(handle) else {
        return PAD_BAD_HANDLE;
    };
    let Some([large, small]) = bytes(param) else {
        return PAD_BAD_HANDLE;
    };
    set_vibration(port, large, small)
}

/// # Safety
/// Non-null `param` must be readable for the three RGB bytes.
pub unsafe fn pad_set_light_bar(handle: i32, param: *const u8) -> i32 {
    let Some(port) = port(handle) else {
        return PAD_BAD_HANDLE;
    };
    let Some([r, g, b]) = bytes(param) else {
        return PAD_BAD_HANDLE;
    };
    set_lightbar(port, r, g, b)
}

pub fn pad_reset_light_bar(handle: i32) -> i32 {
    let Some(port) = port(handle) else {
        return PAD_BAD_HANDLE;
    };
    let [r, g, b] = DEFAULT_LED[port as usize];
    set_lightbar(port, r, g, b)
}

/// # Safety
/// On DualSense, non-null `param` must be readable for the 120-byte trigger command.
pub unsafe fn pad_set_trigger_effect(handle: i32, param: *const u8) -> i32 {
    let Some(port) = port(handle) else {
        return PAD_BAD_HANDLE;
    };
    if !shared::read_raw(port).is_some_and(|s| s.device_class == 1) {
        return 0;
    }
    let Some(command) = bytes(param) else {
        return PAD_BAD_HANDLE;
    };
    let Some(payload) = pack_trigger(&command) else {
        return PAD_BAD_HANDLE;
    };
    if payload[0] == 0 {
        return 0;
    }
    // SAFETY: a full 47-byte SDL effect remains on our stack until copied to the queue.
    unsafe { set_trigger_effect(port, payload.as_ptr(), payload.len() as u32) }
}

/// # Safety
/// Non-null `out` must be writable for eight bytes.
pub unsafe fn pad_get_trigger_effect_state(handle: i32, out: *mut u8) -> i32 {
    if port(handle).is_none() {
        return PAD_BAD_HANDLE;
    }
    write(out.cast::<[u8; 8]>(), [0; 8], PAD_BAD_HANDLE)
}

pub fn user_initialize(_param: u64) -> i32 {
    if KYTY_USERS.get().is_none() {
        return USER_NOT_INITIALIZED;
    }
    trace!(4, "sceUserServiceInitialize -> 0");
    0
}

/// # Safety
/// Non-null `out` must be writable for four bytes.
pub unsafe fn user_get_initial_user(out: *mut i32) -> i32 {
    let Some(user) = configured_user_for_port(0) else {
        return USER_NOT_INITIALIZED;
    };
    trace!(8, "sceUserServiceGetInitialUser -> {user:#x}");
    write(out, user, USER_BAD_ARG)
}

/// # Safety
/// Non-null `out` must be writable for 16 bytes.
pub unsafe fn user_get_login_user_id_list(out: *mut [i32; PORTS]) -> i32 {
    let Some(ids) = KYTY_USERS.get() else {
        return USER_NOT_INITIALIZED;
    };
    let logged_in = ids.logged_in(std::array::from_fn(|p| shared::port_logged_in(p as i32)));
    trace!(4, "sceUserServiceGetLoginUserIdList -> {logged_in:x?}");
    write(out, logged_in, USER_BAD_ARG)
}

/// # Safety
/// Non-null `out` must be writable for eight bytes.
pub unsafe fn user_get_event(out: *mut [i32; 2]) -> i32 {
    if out.is_null() {
        return USER_BAD_ARG;
    }
    let Some(user) = configured_user_for_port(0) else {
        return USER_NOT_INITIALIZED;
    };
    let (event, origin) = if !INITIAL_LOGIN.swap(true, Ordering::AcqRel) {
        // If the worker has only just started, its initial login already
        // reaches the post-install consumers; don't send the same edge twice.
        let _ = STARTUP_PAD_LOGIN.take(|| shared::read_raw(0));
        ([0, user], "initial")
    } else if let Some(event) = EVENTS.get().and_then(ArrayQueue::pop) {
        (event, "hotplug")
    } else if let Some(generation) = STARTUP_PAD_LOGIN.take(|| shared::read_raw(0)) {
        eprintln!(
            "SkylineVice sv-input startup pad login: port=0 user={user:#x} generation={generation}"
        );
        ([0, user], "startup-pad")
    } else {
        return USER_NO_EVENT;
    };
    trace!(
        8,
        "sceUserServiceGetEvent -> type {} user {:#x} origin={origin}", event[0], event[1]
    );
    write(out, event, USER_BAD_ARG)
}

// Translate semantic effect modes to the DualSense HID payload. Source for
// console record offsets/modes and HID fields: pinned AnyPS5 libScePad
// Export.cpp:506–529, PadState.cpp:129–143,568–620, PadTriggerEffect.hpp:11–20.
fn pack_trigger(command: &[u8; 120]) -> Option<[u8; shared::EFFECT_SIZE]> {
    let enabled = command[0];
    if enabled & !3 != 0 {
        return None;
    }
    let mut effect = [0; shared::EFFECT_SIZE];
    for (index, (enable, hid_at)) in [(0x08, 21), (0x04, 10)].into_iter().enumerate() {
        if enabled & (1 << index) == 0 {
            continue;
        }
        let at = 8 + 56 * index;
        let mode = u32::from_le_bytes(command[at..at + 4].try_into().ok()?);
        let params = command[at + 8..at + 18 + 1].try_into().ok()?;
        effect[0] |= enable;
        effect[hid_at..hid_at + 11].copy_from_slice(&trigger_channel(mode, params)?);
    }
    Some(effect)
}

fn trigger_channel(mode: u32, p: &[u8; 11]) -> Option<[u8; 11]> {
    let disabled = [5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let (a, b, c, d) = (p[0], p[1], p[2], p[3]);
    let valid_force = |f| (1..=8).contains(&f);
    if mode == 2 {
        if !(2..=7).contains(&a) || !(a + 1..=8).contains(&b) || !valid_force(c) {
            return Some(disabled);
        }
        let mask = ((1u16 << a) | (1 << b)).to_le_bytes();
        return Some([0x25, mask[0], mask[1], c - 1, 0, 0, 0, 0, 0, 0, 0]);
    }
    let forces: [u8; 10] = match mode {
        1 | 3 if a < 10 => std::array::from_fn(|z| if z as u8 >= a { b } else { 0 }),
        4 => std::array::from_fn(|z| p[z]),
        5 if a < b && b < 10 && valid_force(c) && valid_force(d) => {
            let distance = u16::from(b - a);
            std::array::from_fn(|z| {
                let z = z as u8;
                if z < a {
                    return 0;
                }
                let t = u16::from(z.min(b) - a);
                ((u16::from(c) * (distance - t) + u16::from(d) * t + distance / 2) / distance) as u8
            })
        }
        6 => std::array::from_fn(|z| p[z + 1]),
        0..=6 => return Some(disabled),
        _ => return None,
    };
    let (flags, levels) =
        forces
            .into_iter()
            .enumerate()
            .fold((0u16, 0u32), |(flags, levels), (zone, force)| {
                if valid_force(force) {
                    (
                        flags | (1 << zone),
                        levels | (u32::from(force - 1) << (3 * zone)),
                    )
                } else {
                    (flags, levels)
                }
            });
    let frequency = match mode {
        3 => c,
        6 => a,
        _ => 0,
    };
    let oscillate = mode == 3 || mode == 6;
    if flags == 0 || (oscillate && frequency == 0) {
        return Some(disabled);
    }
    let [b0, b1] = flags.to_le_bytes();
    let [l0, l1, l2, l3] = levels.to_le_bytes();
    Some([
        if oscillate { 0x26 } else { 0x21 },
        b0,
        b1,
        l0,
        l1,
        l2,
        l3,
        0,
        0,
        frequency,
        0,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_data_matches_verified_offsets() {
        let s = SvPadState {
            connected: 1,
            connect_generation: 35,
            timestamp_us: 1234,
            buttons: 0x4000,
            touch_count: 2,
            touch_x: [123, 456],
            touch_y: [789, 345],
            ..SvPadState::NEUTRAL
        };
        let p = pack_pad(s);
        assert_eq!(&p[..10], &[0, 0x40, 0, 0, 128, 128, 128, 128, 0, 0]);
        assert_eq!(&p[0x34..0x3c], &[2, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(
            &p[0x3c..0x4c],
            &[123, 0, 21, 3, 0, 0, 0, 0, 200, 1, 89, 1, 1, 0, 0, 0]
        );
        assert_eq!(p[0x4c], 1);
        assert_eq!(&p[0x50..0x58], &1234u64.to_le_bytes());
        assert_eq!(p[0x68], 35);
    }

    #[test]
    fn trigger_effect_contains_transport_independent_payload() {
        let mut p = [0; 120];
        p[0] = 3;
        p[8] = 1;
        p[16..18].copy_from_slice(&[9, 8]);
        p[64] = 2;
        p[72..75].copy_from_slice(&[2, 8, 3]);
        let report = pack_trigger(&p).unwrap();
        assert_eq!(report[0], 0x0c);
        assert_eq!(&report[10..14], &[0x25, 4, 1, 2]);
        assert_eq!(&report[21..28], &[0x21, 0, 2, 0, 0, 0, 0x38]);
        p[8] = 7;
        assert!(pack_trigger(&p).is_none());
    }
}
