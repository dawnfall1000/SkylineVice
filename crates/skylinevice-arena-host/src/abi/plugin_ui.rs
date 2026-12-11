//! Version 1 plugin UI authoring: ordered Scaleform display-list commands.
//!
//! A trusted plugin submits one bounded batch (`sv_plugin_v1_ui_submit`). The
//! batch is copied and fully validated at submit; nothing of the plugin's
//! memory is read afterwards and no plugin pointer reaches the game. The batch
//! runs on the engine UI thread inside the next *successful* stock child attach
//! (`skylinevice_plugin_ui_after_attach`, called by the owner callback after the
//! stock `02413EF0` -> `01D51120` path added a child). Slot 0 is that attach's
//! parent display object, borrowed read-only for this one synchronous call. It
//! is not the stage, and no particular parent is promised: the batch is scoped
//! to whichever child attach comes next.
//!
//! Execution is ordered and **not transactional**. When an operation fails the
//! batch stops at that index, but every earlier effect (properties set,
//! children added) stays in the display list. All result slots are released
//! when the batch ends, on success and on failure; display objects stay alive
//! only while the display list references them.
//!
//! Status codes (existing `sv_plugin_status`):
//! * submit: `BAD_ARGUMENT` null/misaligned pointers, count 0 or above 128, bad
//!   slot structure (dst, receiver, argc, forward or duplicate slot use);
//!   `UNSUPPORTED` unknown opcode or argument kind; `BAD_VALUE` a name without a
//!   NUL in 128 bytes, invalid UTF-8, an empty name, a non-finite number, or a
//!   BOOL whose `number` is not exactly 0 or 1; `BUSY` while a ticket exists.
//! * poll: `NOT_READY` queued or running, `OK` all operations succeeded,
//!   `BAD_VALUE` an operation failed (index logged), `UNSUPPORTED` the stock
//!   helpers did not resolve, `BAD_ARGUMENT` unknown or already consumed ticket.
//!   A finished ticket is consumed by the poll that reports it.
//!
//! Evidence (ELF VAs, `target/plugin-ui-re/author-*.txt`): a GFx value is 48
//! bytes: two list links, interface +16, tag u32 +24, payload +32, +40. The
//! parent wrapper holds it at +16; its VM root is `*(*(*(parent+32)+8)+24)` with
//! the AS3 state byte root+32 == 2 (`01D51120`). Helpers: create `01D4F9B0`
//! (success read from the output tag), get `01D49810`, set `01D4C170`, invoke
//! `01D516D0` (bool in AL only; upper bits are stale), release `01D513D0`.
use std::ffi::{CString, c_char};
use std::sync::{
    Mutex, MutexGuard,
    atomic::{AtomicBool, Ordering},
};

pub const CREATE: u32 = 1;
pub const GET: u32 = 2;
pub const SET: u32 = 3;
pub const INVOKE: u32 = 4;
pub const BOOL: u32 = 1;
pub const NUMBER: u32 = 2;
pub const STRING: u32 = 3;
pub const SLOT: u32 = 4;

const OK: i32 = 0;
const BAD_ARGUMENT: i32 = -1;
const UNSUPPORTED: i32 = -2;
const BAD_VALUE: i32 = -3;
const NOT_READY: i32 = -4;
const BUSY: i32 = -5;

const MAX_COMMANDS: u32 = 128;
const MAX_ARGS: usize = 8;
const SLOTS: usize = 64;
const TEXT: usize = 128;
const FUNCTION_OFFSET: usize = 0x10000;

const TAG_MASK: u32 = 0x8F;
const TAG_MANAGED: u32 = 0x40;
const TAG_BOOL: u32 = 2;
const TAG_NUMBER: u32 = 5;
const TAG_STRING: u32 = 6;
const TAG_OBJECT: u32 = 8;
const TAG_ARRAY: u32 = 9;
const TAG_DISPLAY: u32 = 10;
const AS3_RUNNING: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Arg {
    pub kind: u32,
    pub slot: u32,
    pub number: f64,
    pub text: [u8; TEXT],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Command {
    pub opcode: u32,
    pub dst: u32,
    pub receiver: u32,
    pub argc: u32,
    pub name: [u8; TEXT],
    pub args: [Arg; MAX_ARGS],
}

/// Stock GFx value. Managed values are linked into the VM's list through
/// `next`/`prev`, so a managed value must never move until released.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)] // Link and padding words are read by stock code.
struct Value {
    next: usize,
    prev: usize,
    iface: usize,
    tag: u32,
    pad: u32,
    payload: u64,
    extra: u64,
}

impl Value {
    const UNDEFINED: Self = Self {
        next: usize::MAX,
        prev: usize::MAX,
        iface: 0,
        tag: 0,
        pad: 0,
        payload: 0,
        extra: 0,
    };

    fn plain(tag: u32, payload: u64) -> Self {
        Self {
            tag,
            payload,
            ..Self::UNDEFINED
        }
    }

    /// A read-only input copy: never linked, never released as an owner.
    fn borrowed(self) -> Self {
        Self {
            next: usize::MAX,
            prev: usize::MAX,
            ..self
        }
    }

    fn kind(&self) -> u32 {
        self.tag & TAG_MASK
    }

    fn object(&self) -> Option<u64> {
        matches!(self.kind(), TAG_OBJECT | TAG_ARRAY | TAG_DISPLAY)
            .then_some(self.payload)
            .filter(|&object| object != 0)
    }
}

enum Input {
    Bool(bool),
    Number(f64),
    Text(CString),
    Slot(usize),
}

struct Op {
    opcode: u32,
    dst: usize,
    receiver: usize,
    name: CString,
    args: Vec<Input>,
}

enum Phase {
    Queued(Vec<Op>),
    Running,
    Done(i32),
}

struct Ticket {
    id: u64,
    phase: Phase,
}

struct State {
    next: u64,
    ticket: Option<Ticket>,
}

static STATE: Mutex<State> = Mutex::new(State {
    next: 1,
    ticket: None,
});
static PENDING: AtomicBool = AtomicBool::new(false);
static SERVICING: AtomicBool = AtomicBool::new(false);
static PARENT_REFUSED: AtomicBool = AtomicBool::new(false);

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn text(bytes: &[u8; TEXT], allow_empty: bool) -> Result<CString, i32> {
    let end = bytes.iter().position(|&b| b == 0).ok_or(BAD_VALUE)?;
    let text = std::str::from_utf8(&bytes[..end]).map_err(|_| BAD_VALUE)?;
    if text.is_empty() && !allow_empty {
        return Err(BAD_VALUE);
    }
    CString::new(text).map_err(|_| BAD_VALUE)
}

fn parse(command: &Command, defined: &[bool; SLOTS]) -> Result<Op, i32> {
    let argc = command.argc as usize;
    let fresh = |slot: u32| (1..SLOTS as u32).contains(&slot) && !defined[slot as usize];
    let known = |slot: u32| (slot as usize) < SLOTS && defined[slot as usize];
    let shape = match command.opcode {
        CREATE => fresh(command.dst) && command.receiver == 0 && argc <= MAX_ARGS,
        GET => fresh(command.dst) && known(command.receiver) && argc == 0,
        SET => command.dst == 0 && known(command.receiver) && argc == 1,
        INVOKE => {
            (command.dst == 0 || fresh(command.dst)) && known(command.receiver) && argc <= MAX_ARGS
        }
        _ => return Err(UNSUPPORTED),
    };
    if !shape {
        return Err(BAD_ARGUMENT);
    }
    let name = text(&command.name, false)?;
    let mut args = Vec::with_capacity(argc);
    for arg in &command.args[..argc] {
        args.push(match arg.kind {
            BOOL if arg.number == 0.0 || arg.number == 1.0 => Input::Bool(arg.number == 1.0),
            NUMBER if arg.number.is_finite() => Input::Number(arg.number),
            BOOL | NUMBER => return Err(BAD_VALUE),
            STRING => Input::Text(text(&arg.text, true)?),
            SLOT if known(arg.slot) => Input::Slot(arg.slot as usize),
            SLOT => return Err(BAD_ARGUMENT),
            _ => return Err(UNSUPPORTED),
        });
    }
    Ok(Op {
        opcode: command.opcode,
        dst: command.dst as usize,
        receiver: command.receiver as usize,
        name,
        args,
    })
}

fn validate(commands: &[Command]) -> Result<Vec<Op>, i32> {
    let mut defined = [false; SLOTS];
    defined[0] = true;
    let mut ops = Vec::with_capacity(commands.len());
    for command in commands {
        let op = parse(command, &defined)?;
        defined[op.dst] = true;
        ops.push(op);
    }
    Ok(ops)
}

fn submit(
    state: &Mutex<State>,
    pending: &AtomicBool,
    commands: *const Command,
    count: u32,
    ticket: *mut u64,
) -> i32 {
    if commands.is_null() || !commands.is_aligned() || ticket.is_null() || !ticket.is_aligned() {
        return BAD_ARGUMENT;
    }
    if count == 0 || count > MAX_COMMANDS {
        return BAD_ARGUMENT;
    }
    // Copy first: every bit pattern is a valid `Command`, and the plugin's
    // buffer is not read again after this point.
    let copied = unsafe { std::slice::from_raw_parts(commands, count as usize) }.to_vec();
    let ops = match validate(&copied) {
        Ok(ops) => ops,
        Err(status) => return status,
    };
    let mut state = lock(state);
    if state.ticket.is_some() {
        return BUSY;
    }
    let id = state.next;
    state.next = state.next.wrapping_add(1).max(1);
    state.ticket = Some(Ticket {
        id,
        phase: Phase::Queued(ops),
    });
    unsafe { ticket.write(id) };
    pending.store(true, Ordering::Release);
    OK
}

fn poll(state: &Mutex<State>, ticket: u64) -> i32 {
    if ticket == 0 {
        return BAD_ARGUMENT;
    }
    let mut state = lock(state);
    let status = match &state.ticket {
        Some(current) if current.id == ticket => match current.phase {
            Phase::Queued(_) | Phase::Running => return NOT_READY,
            Phase::Done(status) => status,
        },
        _ => return BAD_ARGUMENT,
    };
    state.ticket = None;
    status
}

/// # Safety
/// `commands` must point to `count` readable commands; `ticket` to a writable `u64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sv_plugin_v1_ui_submit(
    commands: *const Command,
    count: u32,
    ticket: *mut u64,
) -> i32 {
    submit(&STATE, &PENDING, commands, count, ticket)
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_plugin_v1_ui_poll(ticket: u64) -> i32 {
    poll(&STATE, ticket)
}

type CreateFn = unsafe extern "sysv64" fn(
    root: usize,
    out: *mut Value,
    class: *const c_char,
    args: *const Value,
    nargs: u64,
) -> u64;
type GetFn = unsafe extern "sysv64" fn(
    root: usize,
    object: u64,
    name: *const c_char,
    out: *mut Value,
) -> u32;
type SetFn = unsafe extern "sysv64" fn(
    root: usize,
    object: u64,
    name: *const c_char,
    arg: *const Value,
) -> u32;
type InvokeFn = unsafe extern "sysv64" fn(
    root: usize,
    object: u64,
    out: *mut Value,
    name: *const c_char,
    args: *const Value,
    nargs: u64,
) -> u32;
type ReleaseFn = unsafe extern "sysv64" fn(value: *mut Value, payload: u64) -> u64;

#[derive(Clone, Copy)]
struct Helpers {
    create: CreateFn,
    get: GetFn,
    set: SetFn,
    invoke: InvokeFn,
    release: ReleaseFn,
}

fn resolve(image: *const u8) -> Result<Helpers, &'static str> {
    let vas = std::panic::catch_unwind(|| {
        [
            sv_core::sym!("PluginUiCreate"),
            sv_core::sym!("PluginUiGet"),
            sv_core::sym!("PluginUiSet"),
            sv_core::sym!("PluginUiInvoke"),
            sv_core::sym!("PluginUiRelease"),
        ]
    })
    .map_err(|_| "PluginUi helpers did not resolve")?;
    let at = |va: usize| image.wrapping_add(va + FUNCTION_OFFSET);
    // SAFETY: resolved stock functions with the evidenced SysV signatures.
    unsafe {
        Ok(Helpers {
            create: std::mem::transmute::<*const u8, CreateFn>(at(vas[0])),
            get: std::mem::transmute::<*const u8, GetFn>(at(vas[1])),
            set: std::mem::transmute::<*const u8, SetFn>(at(vas[2])),
            invoke: std::mem::transmute::<*const u8, InvokeFn>(at(vas[3])),
            release: std::mem::transmute::<*const u8, ReleaseFn>(at(vas[4])),
        })
    }
}

/// The attach parent, snapshotted for one synchronous callback.
#[derive(Clone, Copy)]
struct Parent {
    root: usize,
    value: Value,
}

/// # Safety
/// `wrapper` must be the stock parent wrapper held live by the attach caller.
unsafe fn read_parent(wrapper: *const u8) -> Option<Parent> {
    unsafe {
        let value = std::ptr::read_unaligned(wrapper.wrapping_add(16).cast::<Value>());
        if value.kind() != TAG_DISPLAY || value.payload == 0 || value.iface == 0 {
            return None;
        }
        let movie = std::ptr::read_unaligned((value.iface + 8) as *const usize);
        if movie == 0 {
            return None;
        }
        let root = std::ptr::read_unaligned((movie + 24) as *const usize);
        if root == 0 || std::ptr::read_volatile((root + 32) as *const u8) != AS3_RUNNING {
            return None;
        }
        Some(Parent { root, value })
    }
}

/// Pinned result slots. Index 0 is never used: slot 0 is the borrowed parent.
struct Slots {
    values: Box<[Value; SLOTS]>,
    release: ReleaseFn,
}

impl Slots {
    fn new(release: ReleaseFn) -> Self {
        Self {
            values: Box::new([Value::UNDEFINED; SLOTS]),
            release,
        }
    }

    fn input(&self, parent: &Parent, slot: usize) -> Value {
        (if slot == 0 {
            parent.value
        } else {
            self.values[slot]
        })
        .borrowed()
    }

    fn out(&mut self, slot: usize) -> *mut Value {
        &mut self.values[slot]
    }

    fn release(&mut self, slot: usize) {
        let value = &mut self.values[slot];
        if value.tag & TAG_MANAGED != 0 {
            let payload = value.payload;
            // SAFETY: an engine-owned managed value in its pinned slot.
            unsafe { (self.release)(value, payload) };
        }
        *value = Value::UNDEFINED;
    }
}

impl Drop for Slots {
    fn drop(&mut self) {
        for slot in 1..SLOTS {
            self.release(slot);
        }
    }
}

#[derive(Debug, PartialEq)]
struct Failure {
    index: Option<usize>,
    status: i32,
    reason: &'static str,
}

fn op_name(opcode: u32) -> &'static str {
    match opcode {
        CREATE => "create",
        GET => "get",
        SET => "set",
        INVOKE => "invoke",
        _ => "?",
    }
}

/// # Safety
/// `helpers` must be the stock functions and `parent` valid for this call.
unsafe fn execute(helpers: &Helpers, parent: &Parent, ops: &[Op]) -> Result<(), Failure> {
    let mut slots = Slots::new(helpers.release);
    for (index, op) in ops.iter().enumerate() {
        let fail = |reason| Failure {
            index: Some(index),
            status: BAD_VALUE,
            reason,
        };
        // Strings stay owned by `ops` (live CStrings) for the whole call.
        let args: Vec<Value> = op
            .args
            .iter()
            .map(|arg| match arg {
                Input::Bool(value) => Value::plain(TAG_BOOL, u64::from(*value)),
                Input::Number(value) => Value::plain(TAG_NUMBER, value.to_bits()),
                Input::Text(value) => Value::plain(TAG_STRING, value.as_ptr() as u64),
                Input::Slot(slot) => slots.input(parent, *slot),
            })
            .collect();
        let name = op.name.as_ptr();
        if op.opcode == CREATE {
            let out = slots.out(op.dst);
            unsafe { (helpers.create)(parent.root, out, name, args.as_ptr(), args.len() as u64) };
            if slots.values[op.dst].object().is_none() {
                slots.release(op.dst);
                return Err(fail("create produced no object"));
            }
            continue;
        }
        let Some(object) = slots.input(parent, op.receiver).object() else {
            return Err(fail("receiver is not an object"));
        };
        let ok = match op.opcode {
            GET => unsafe { (helpers.get)(parent.root, object, name, slots.out(op.dst)) },
            SET => unsafe { (helpers.set)(parent.root, object, name, args.as_ptr()) },
            _ => {
                let out = if op.dst == 0 {
                    std::ptr::null_mut()
                } else {
                    slots.out(op.dst)
                };
                unsafe {
                    (helpers.invoke)(
                        parent.root,
                        object,
                        out,
                        name,
                        args.as_ptr(),
                        args.len() as u64,
                    )
                }
            }
        };
        if ok & 0xFF == 0 {
            if op.dst != 0 {
                slots.release(op.dst);
            }
            return Err(fail("stock helper returned false"));
        }
    }
    Ok(())
}

fn service_with(
    state: &Mutex<State>,
    pending: &AtomicBool,
    parent: &Parent,
    resolve: impl FnOnce() -> Result<Helpers, &'static str>,
) {
    pending.store(false, Ordering::Release);
    let (id, ops) = {
        let mut state = lock(state);
        let Some(ticket) = state.ticket.as_mut() else {
            return;
        };
        let Phase::Queued(_) = ticket.phase else {
            return;
        };
        let Phase::Queued(ops) = std::mem::replace(&mut ticket.phase, Phase::Running) else {
            unreachable!()
        };
        (ticket.id, ops)
    };
    // No lock is held during engine work.
    let result = match resolve() {
        Ok(helpers) => unsafe { execute(&helpers, parent, &ops) },
        Err(reason) => Err(Failure {
            index: None,
            status: UNSUPPORTED,
            reason,
        }),
    };
    let status = match &result {
        Ok(()) => {
            eprintln!(
                "SkylineVice plugin UI ticket {id}: ok, {} operations",
                ops.len()
            );
            OK
        }
        Err(Failure {
            index: Some(index),
            status,
            reason,
        }) => {
            let op = &ops[*index];
            eprintln!(
                "SkylineVice plugin UI ticket {id}: failed at operation {index} ({} {:?}): {reason}; \
                 earlier operations persist",
                op_name(op.opcode),
                op.name,
            );
            *status
        }
        Err(Failure {
            index: None,
            status,
            reason,
        }) => {
            eprintln!("SkylineVice plugin UI ticket {id}: not run: {reason}");
            *status
        }
    };
    drop(ops);
    let mut state = lock(state);
    if let Some(ticket) = state.ticket.as_mut()
        && ticket.id == id
        && matches!(ticket.phase, Phase::Running)
    {
        ticket.phase = Phase::Done(status);
    }
}

struct Claim<'a>(&'a AtomicBool);

impl<'a> Claim<'a> {
    fn new(flag: &'a AtomicBool) -> Option<Self> {
        flag.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| Self(flag))
    }
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Called by the engine owner callback after a successful stock child attach.
/// Retains no guest pointer and makes no GPU call. Idle cost: one bootstrap
/// flag load and one atomic load.
///
/// # Safety
/// `image` is the title image base; `parent` the stock parent wrapper, valid
/// for this synchronous call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_plugin_ui_after_attach(
    image: *const u8,
    parent: *const u8,
    _child: *const u8,
) {
    if image.is_null() || parent.is_null() {
        return;
    }
    // A selected plugin may submit its first batch from its init entry point.
    crate::plugin_bootstrap::initialize_once();
    if !PENDING.load(Ordering::Acquire) {
        return;
    }
    // Ignore recursive (and concurrent) service.
    let Some(_claim) = Claim::new(&SERVICING) else {
        return;
    };
    let Some(parent) = (unsafe { read_parent(parent) }) else {
        if !PARENT_REFUSED.swap(true, Ordering::Relaxed) {
            eprintln!(
                "SkylineVice plugin UI: attach parent is not a running AS3 display object; \
                 ticket stays queued for a later attach"
            );
        }
        return;
    };
    service_with(&STATE, &PENDING, &parent, || resolve(image));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::ffi::CStr;
    use std::mem::{offset_of, size_of};

    thread_local! {
        static LIVE: Cell<i32> = const { Cell::new(0) };
        static NEXT_OBJECT: Cell<u64> = const { Cell::new(0x1000) };
        static RELEASED: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
        static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    const PARENT_OBJECT: u64 = 0xDEAD_0000;

    fn record(call: String) {
        CALLS.with(|calls| calls.borrow_mut().push(call));
    }

    unsafe fn managed(out: *mut Value, tag: u32) {
        let object = NEXT_OBJECT.with(|next| {
            let object = next.get();
            next.set(object + 0x10);
            object
        });
        LIVE.with(|live| live.set(live.get() + 1));
        unsafe {
            assert_eq!(*out, Value::UNDEFINED, "outputs start undefined");
            *out = Value {
                next: 1,
                prev: 2,
                iface: 0x77,
                tag: tag | TAG_MANAGED,
                pad: 0,
                payload: object,
                extra: 0,
            };
        }
    }

    fn describe(value: &Value) -> String {
        assert_eq!(
            (value.next, value.prev),
            (usize::MAX, usize::MAX),
            "inputs are unlinked"
        );
        match value.kind() {
            TAG_STRING => unsafe { CStr::from_ptr(value.payload as *const c_char) }
                .to_str()
                .unwrap()
                .to_owned(),
            TAG_NUMBER => f64::from_bits(value.payload).to_string(),
            TAG_BOOL => format!("bool:{}", value.payload),
            _ => format!("ref:{:#x}:{}", value.payload, value.tag),
        }
    }

    unsafe fn name(name: *const c_char) -> String {
        unsafe { CStr::from_ptr(name) }.to_str().unwrap().to_owned()
    }

    unsafe extern "sysv64" fn create(
        root: usize,
        out: *mut Value,
        class: *const c_char,
        args: *const Value,
        n: u64,
    ) -> u64 {
        assert_eq!(root, ROOT_MARK.with(Cell::get));
        let class = unsafe { name(class) };
        let args = unsafe { std::slice::from_raw_parts(args, n as usize) };
        record(format!(
            "create {class} {:?}",
            args.iter().map(describe).collect::<Vec<_>>()
        ));
        match class.as_str() {
            "fail" => {}
            "string" => unsafe { managed(out, TAG_STRING) },
            _ => unsafe { managed(out, TAG_DISPLAY) },
        }
        0 // Stock returns garbage; success is read from the output tag.
    }

    unsafe extern "sysv64" fn get(
        _: usize,
        object: u64,
        field: *const c_char,
        out: *mut Value,
    ) -> u32 {
        let field = unsafe { name(field) };
        record(format!("get {object:#x}.{field}"));
        match field.as_str() {
            "missing" => 0xABCD_0100, // stale upper bits, AL == 0
            "count" => {
                unsafe { *out = Value::plain(TAG_NUMBER, 3f64.to_bits()) };
                0xABCD_0001
            }
            _ => {
                unsafe { managed(out, TAG_OBJECT) };
                0xABCD_0001
            }
        }
    }

    unsafe extern "sysv64" fn set(
        _: usize,
        object: u64,
        field: *const c_char,
        arg: *const Value,
    ) -> u32 {
        let field = unsafe { name(field) };
        record(format!(
            "set {object:#x}.{field}={}",
            describe(unsafe { &*arg })
        ));
        u32::from(field != "readonly")
    }

    unsafe extern "sysv64" fn invoke(
        _: usize,
        object: u64,
        out: *mut Value,
        method: *const c_char,
        args: *const Value,
        n: u64,
    ) -> u32 {
        let method = unsafe { name(method) };
        let args = unsafe { std::slice::from_raw_parts(args, n as usize) };
        record(format!(
            "invoke {object:#x}.{method}({:?}) out={}",
            args.iter().map(describe).collect::<Vec<_>>(),
            !out.is_null()
        ));
        if !out.is_null() {
            unsafe { managed(out, TAG_OBJECT) };
        }
        u32::from(method != "throws")
    }

    unsafe extern "sysv64" fn release(value: *mut Value, payload: u64) -> u64 {
        let value = unsafe { &mut *value };
        assert_ne!(
            payload, PARENT_OBJECT,
            "the borrowed parent is never released"
        );
        assert_eq!(value.payload, payload);
        assert!(
            value.tag & TAG_MANAGED != 0 && value.next != usize::MAX,
            "only linked owners"
        );
        LIVE.with(|live| live.set(live.get() - 1));
        RELEASED.with(|released| released.borrow_mut().push(payload));
        (value.next, value.prev) = (usize::MAX, usize::MAX);
        0
    }

    thread_local! {
        static ROOT_MARK: Cell<usize> = const { Cell::new(0) };
    }

    const HELPERS: Helpers = Helpers {
        create,
        get,
        set,
        invoke,
        release,
    };

    /// Guest-shaped parent: wrapper, interface, movie and VM root.
    struct FakeParent {
        wrapper: [u64; 8],
        iface: [usize; 2],
        movie: [usize; 4],
        root: [u8; 64],
    }

    fn fake_parent(state: u8, tag: u32) -> Box<FakeParent> {
        let mut fake = Box::new(FakeParent {
            wrapper: [0; 8],
            iface: [0; 2],
            movie: [0; 4],
            root: [0; 64],
        });
        fake.root[32] = state;
        fake.movie[3] = fake.root.as_ptr() as usize;
        fake.iface[1] = fake.movie.as_ptr() as usize;
        fake.wrapper[2] = 0x1111; // stock list links
        fake.wrapper[3] = 0x2222;
        fake.wrapper[4] = fake.iface.as_ptr() as u64;
        fake.wrapper[5] = u64::from(tag | TAG_MANAGED);
        fake.wrapper[6] = PARENT_OBJECT;
        fake
    }

    fn parent() -> (Box<FakeParent>, Parent) {
        let fake = fake_parent(AS3_RUNNING, TAG_DISPLAY);
        let parent = unsafe { read_parent(fake.wrapper.as_ptr().cast()) }.unwrap();
        ROOT_MARK.with(|mark| mark.set(parent.root));
        (fake, parent)
    }

    fn reset() {
        LIVE.with(|live| live.set(0));
        NEXT_OBJECT.with(|next| next.set(0x1000));
        RELEASED.with(|released| released.borrow_mut().clear());
        CALLS.with(|calls| calls.borrow_mut().clear());
    }

    fn calls() -> Vec<String> {
        CALLS.with(|calls| calls.borrow().clone())
    }

    fn bytes(text: &str) -> [u8; TEXT] {
        let mut out = [0; TEXT];
        out[..text.len()].copy_from_slice(text.as_bytes());
        out
    }

    fn arg(kind: u32, slot: u32, number: f64, text: &str) -> Arg {
        Arg {
            kind,
            slot,
            number,
            text: bytes(text),
        }
    }

    fn num(value: f64) -> Arg {
        arg(NUMBER, 0, value, "")
    }

    fn string(value: &str) -> Arg {
        arg(STRING, 0, 0.0, value)
    }

    fn slot(value: u32) -> Arg {
        arg(SLOT, value, 0.0, "")
    }

    fn cmd(opcode: u32, dst: u32, receiver: u32, name: &str, args: &[Arg]) -> Command {
        let mut command = Command {
            opcode,
            dst,
            receiver,
            argc: args.len() as u32,
            name: bytes(name),
            args: [arg(0, 0, 0.0, ""); MAX_ARGS],
        };
        command.args[..args.len()].copy_from_slice(args);
        command
    }

    fn badge() -> Vec<Command> {
        vec![
            cmd(CREATE, 1, 0, "flash.display.Sprite", &[]),
            cmd(SET, 0, 1, "name", &[string("SkylineVicePluginBadge")]),
            cmd(GET, 2, 1, "graphics", &[]),
            cmd(
                INVOKE,
                0,
                2,
                "drawRect",
                &[num(0.0), num(0.0), num(256.0), num(48.0)],
            ),
            cmd(CREATE, 3, 0, "flash.text.TextField", &[]),
            cmd(SET, 0, 3, "visible", &[arg(BOOL, 0, 1.0, "")]),
            cmd(INVOKE, 0, 1, "addChild", &[slot(3)]),
            cmd(INVOKE, 0, 0, "addChild", &[slot(1)]),
        ]
    }

    fn fresh() -> (Mutex<State>, AtomicBool) {
        (
            Mutex::new(State {
                next: 1,
                ticket: None,
            }),
            AtomicBool::new(false),
        )
    }

    fn submitted(state: &Mutex<State>, pending: &AtomicBool, commands: &[Command]) -> i32 {
        let mut ticket = 0;
        submit(
            state,
            pending,
            commands.as_ptr(),
            commands.len() as u32,
            &mut ticket,
        )
    }

    #[test]
    fn layouts_match_header_and_stock_value() {
        assert_eq!(size_of::<Arg>(), 144);
        assert_eq!(offset_of!(Arg, number), 8);
        assert_eq!(offset_of!(Arg, text), 16);
        assert_eq!(offset_of!(Command, name), 16);
        assert_eq!(offset_of!(Command, args), 144);
        assert_eq!(size_of::<Command>(), 1296);
        assert_eq!(size_of::<Value>(), 48);
        assert_eq!(offset_of!(Value, iface), 16);
        assert_eq!(offset_of!(Value, tag), 24);
        assert_eq!(offset_of!(Value, payload), 32);
    }

    #[test]
    fn validation_accepts_badge_and_rejects_bad_batches() {
        assert!(validate(&badge()).is_ok());
        assert!(
            validate(&[cmd(
                CREATE,
                1,
                0,
                "Object",
                &[num(1.0), string(""), slot(0)]
            )])
            .is_ok()
        );
        let reject = |commands: &[Command]| validate(commands).err().unwrap();
        let create = cmd(CREATE, 1, 0, "Object", &[]);
        assert_eq!(reject(&[cmd(9, 1, 0, "x", &[])]), UNSUPPORTED);
        assert_eq!(reject(&[cmd(CREATE, 0, 0, "x", &[])]), BAD_ARGUMENT);
        assert_eq!(reject(&[cmd(CREATE, 64, 0, "x", &[])]), BAD_ARGUMENT);
        assert_eq!(reject(&[cmd(CREATE, 1, 1, "x", &[])]), BAD_ARGUMENT);
        assert_eq!(
            reject(&[create, cmd(CREATE, 1, 0, "x", &[])]),
            BAD_ARGUMENT,
            "duplicate dst"
        );
        assert_eq!(
            reject(&[cmd(GET, 2, 1, "x", &[])]),
            BAD_ARGUMENT,
            "forward receiver"
        );
        assert_eq!(reject(&[cmd(GET, 1, 0, "x", &[num(1.0)])]), BAD_ARGUMENT);
        assert_eq!(
            reject(&[cmd(SET, 1, 0, "x", &[num(1.0)])]),
            BAD_ARGUMENT,
            "SET dst"
        );
        assert_eq!(
            reject(&[cmd(SET, 0, 0, "x", &[])]),
            BAD_ARGUMENT,
            "SET argc"
        );
        assert_eq!(reject(&[cmd(INVOKE, 0, 64, "x", &[])]), BAD_ARGUMENT);
        assert_eq!(
            reject(&[cmd(INVOKE, 1, 0, "x", &[slot(1)])]),
            BAD_ARGUMENT,
            "self reference"
        );
        assert_eq!(
            reject(&[cmd(INVOKE, 0, 0, "x", &[slot(5)])]),
            BAD_ARGUMENT,
            "forward arg"
        );
        let mut many = cmd(INVOKE, 0, 0, "x", &[]);
        many.argc = 9;
        assert_eq!(reject(&[many]), BAD_ARGUMENT);
        assert_eq!(
            reject(&[cmd(INVOKE, 0, 0, "x", &[arg(7, 0, 0.0, "")])]),
            UNSUPPORTED
        );
        assert_eq!(
            reject(&[cmd(INVOKE, 0, 0, "", &[])]),
            BAD_VALUE,
            "empty name"
        );
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(reject(&[cmd(INVOKE, 0, 0, "x", &[num(bad)])]), BAD_VALUE);
        }
        assert_eq!(
            reject(&[cmd(INVOKE, 0, 0, "x", &[arg(BOOL, 0, 0.5, "")])]),
            BAD_VALUE
        );
        let mut unterminated = cmd(INVOKE, 0, 0, "x", &[string("y")]);
        unterminated.args[0].text = [b'a'; TEXT];
        assert_eq!(reject(&[unterminated]), BAD_VALUE);
        let mut no_nul_name = cmd(INVOKE, 0, 0, "x", &[]);
        no_nul_name.name = [b'n'; TEXT];
        assert_eq!(reject(&[no_nul_name]), BAD_VALUE);
        let mut utf8 = cmd(INVOKE, 0, 0, "x", &[]);
        utf8.name[..2].copy_from_slice(&[0xC3, 0x28]);
        assert_eq!(reject(&[utf8]), BAD_VALUE);
        // Unused args beyond argc and text after the NUL are ignored.
        let mut tail = cmd(INVOKE, 0, 0, "x", &[]);
        tail.args[3].kind = 99;
        tail.name[5] = 0xFF;
        assert!(validate(&[tail]).is_ok());
    }

    #[test]
    fn submit_bounds_copy_and_busy() {
        let (state, pending) = fresh();
        let mut ticket = 0u64;
        let one = [cmd(CREATE, 1, 0, "Object", &[])];
        assert_eq!(
            submit(&state, &pending, std::ptr::null(), 1, &mut ticket),
            BAD_ARGUMENT
        );
        assert_eq!(
            submit(&state, &pending, one.as_ptr(), 1, std::ptr::null_mut()),
            BAD_ARGUMENT
        );
        assert_eq!(
            submit(&state, &pending, one.as_ptr(), 0, &mut ticket),
            BAD_ARGUMENT
        );
        let full = vec![cmd(INVOKE, 0, 0, "x", &[]); 129];
        assert_eq!(submitted(&state, &pending, &full), BAD_ARGUMENT);
        assert_eq!(submitted(&state, &pending, &full[..128]), OK);
        assert!(pending.load(Ordering::Acquire));
        assert_eq!(submitted(&state, &pending, &one), BUSY);
        assert_eq!(ticket, 0, "failed submits do not write a ticket");
    }

    #[test]
    fn queue_poll_consume_and_failure_statuses() {
        reset();
        let (state, pending) = fresh();
        let (_fake, parent) = parent();
        let mut ticket = 0u64;
        let batch = badge();
        assert_eq!(
            submit(
                &state,
                &pending,
                batch.as_ptr(),
                batch.len() as u32,
                &mut ticket
            ),
            OK
        );
        assert_eq!(ticket, 1);
        assert_eq!(poll(&state, ticket), NOT_READY);
        assert_eq!(poll(&state, 0), BAD_ARGUMENT);
        assert_eq!(poll(&state, 99), BAD_ARGUMENT);
        service_with(&state, &pending, &parent, || Ok(HELPERS));
        assert!(!pending.load(Ordering::Acquire));
        // A second attach without a queued ticket does nothing.
        service_with(&state, &pending, &parent, || panic!("must not resolve"));
        assert_eq!(poll(&state, ticket), OK);
        assert_eq!(poll(&state, ticket), BAD_ARGUMENT, "consumed");

        assert_eq!(submit(&state, &pending, batch.as_ptr(), 1, &mut ticket), OK);
        assert_eq!(ticket, 2);
        service_with(&state, &pending, &parent, || {
            Err("PluginUi helpers did not resolve")
        });
        assert_eq!(poll(&state, 2), UNSUPPORTED);

        let failing = [
            cmd(CREATE, 1, 0, "Object", &[]),
            cmd(GET, 2, 1, "missing", &[]),
        ];
        assert_eq!(
            submit(&state, &pending, failing.as_ptr(), 2, &mut ticket),
            OK
        );
        service_with(&state, &pending, &parent, || Ok(HELPERS));
        assert_eq!(poll(&state, ticket), BAD_VALUE);
        assert_eq!(LIVE.with(Cell::get), 0);
    }

    #[test]
    fn execution_marshals_inputs_and_releases_every_owner() {
        reset();
        let (fake, parent) = parent();
        let before = fake.wrapper;
        let ops = validate(&badge()).unwrap();
        assert_eq!(unsafe { execute(&HELPERS, &parent, &ops) }, Ok(()));
        let calls = calls();
        assert_eq!(calls[0], "create flash.display.Sprite []");
        assert_eq!(calls[1], "set 0x1000.name=SkylineVicePluginBadge");
        assert_eq!(calls[2], "get 0x1000.graphics");
        assert_eq!(
            calls[3],
            "invoke 0x1010.drawRect([\"0\", \"0\", \"256\", \"48\"]) out=false"
        );
        assert_eq!(calls[5], "set 0x1020.visible=bool:1");
        assert_eq!(
            calls[6],
            "invoke 0x1000.addChild([\"ref:0x1020:74\"]) out=false"
        );
        assert_eq!(
            calls[7],
            format!("invoke {PARENT_OBJECT:#x}.addChild([\"ref:0x1000:74\"]) out=false")
        );
        assert_eq!(LIVE.with(Cell::get), 0, "all owned results released");
        assert_eq!(RELEASED.with(|r| r.borrow().len()), 3);
        assert_eq!(fake.wrapper, before, "stock parent is not modified");
    }

    #[test]
    fn parent_as_argument_and_invoke_result_are_borrowed_then_released() {
        reset();
        let (_fake, parent) = parent();
        let ops = validate(&[
            cmd(CREATE, 1, 0, "Holder", &[slot(0), arg(BOOL, 0, 0.0, "")]),
            cmd(INVOKE, 2, 1, "clone", &[]),
            cmd(GET, 3, 2, "count", &[]),
        ])
        .unwrap();
        assert_eq!(unsafe { execute(&HELPERS, &parent, &ops) }, Ok(()));
        assert_eq!(
            calls()[0],
            format!("create Holder [\"ref:{PARENT_OBJECT:#x}:74\", \"bool:0\"]")
        );
        assert_eq!(LIVE.with(Cell::get), 0);
        assert_eq!(RELEASED.with(|r| r.borrow().clone()), vec![0x1000, 0x1010]);
    }

    #[test]
    fn failures_stop_in_order_and_release_partial_results() {
        reset();
        let (_fake, parent) = parent();
        let run = |commands: &[Command]| unsafe {
            execute(&HELPERS, &parent, &validate(commands).unwrap())
        };
        let failure = |index, reason| {
            Err(Failure {
                index: Some(index),
                status: BAD_VALUE,
                reason,
            })
        };
        let create = cmd(CREATE, 1, 0, "Object", &[]);

        assert_eq!(
            run(&[create, cmd(CREATE, 2, 0, "fail", &[])]),
            failure(1, "create produced no object")
        );
        assert_eq!(
            run(&[cmd(CREATE, 2, 0, "string", &[])]),
            failure(0, "create produced no object")
        );
        assert_eq!(
            run(&[create, cmd(GET, 2, 1, "missing", &[])]),
            failure(1, "stock helper returned false")
        );
        assert_eq!(
            run(&[
                create,
                cmd(SET, 0, 1, "readonly", &[num(1.0)]),
                cmd(INVOKE, 0, 1, "never", &[])
            ]),
            failure(1, "stock helper returned false")
        );
        assert_eq!(
            run(&[create, cmd(INVOKE, 2, 1, "throws", &[])]),
            failure(1, "stock helper returned false")
        );
        assert_eq!(
            run(&[
                create,
                cmd(GET, 2, 1, "count", &[]),
                cmd(GET, 3, 2, "x", &[])
            ]),
            failure(2, "receiver is not an object")
        );
        assert!(
            !calls()
                .iter()
                .any(|call| call.contains("never") || call.ends_with(".x"))
        );
        assert_eq!(
            LIVE.with(Cell::get),
            0,
            "no leaked owners on any error path"
        );
    }

    #[test]
    fn parent_contract_checks_tag_state_and_chain() {
        let ok = fake_parent(AS3_RUNNING, TAG_DISPLAY);
        let parent = unsafe { read_parent(ok.wrapper.as_ptr().cast()) }.unwrap();
        assert_eq!(parent.root, ok.root.as_ptr() as usize);
        assert_eq!(parent.value.payload, PARENT_OBJECT);
        let stopped = fake_parent(1, TAG_DISPLAY);
        assert!(unsafe { read_parent(stopped.wrapper.as_ptr().cast()) }.is_none());
        let object = fake_parent(AS3_RUNNING, TAG_OBJECT);
        assert!(unsafe { read_parent(object.wrapper.as_ptr().cast()) }.is_none());
        let mut orphan = fake_parent(AS3_RUNNING, TAG_DISPLAY);
        orphan.iface[1] = 0;
        assert!(unsafe { read_parent(orphan.wrapper.as_ptr().cast()) }.is_none());
    }

    #[test]
    fn claim_ignores_recursive_service() {
        let flag = AtomicBool::new(false);
        let outer = Claim::new(&flag).unwrap();
        assert!(Claim::new(&flag).is_none());
        drop(outer);
        assert!(Claim::new(&flag).is_some());
    }
}
