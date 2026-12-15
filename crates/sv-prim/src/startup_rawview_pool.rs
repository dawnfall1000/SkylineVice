//! Native owner of the legacy raw-view descriptor pool `0E3BEC80` consumers
//! `01356D80`, `01357CF0` and `01375960` (ELF VA; PE RVA = VA + 0x10000).
//!
//! Static contract (original ELF, private IDA copy; not yet observed live):
//!
//! * `01357CF0(RDI = root, RSI = &relocation-table-ptr)` is the placement
//!   fix-up of one serialized buffer root (vtable chain `0A295CD0 -> 0A3DB2B0
//!   -> 0A3DB2F0`). `01356D80(RDI = array header, RSI = &table-ptr)` runs the
//!   same fix-up for every root of a bank and calls `01357CF0` for the nested
//!   root. Both rebase `+0x18` (CPU data), `+0x28` (auxiliary view record) and
//!   `+0x30`, publish the auxiliary record (vtable `RetailTextureSampledAuxiliaryVtable`
//!   `0A398DE0`, `+8 = root`, `+0x10 = 0x14`, `+0x12/+0x16 = -1`) and then pop a slot from the
//!   legacy descriptor pool (`AgcAggregateDescriptorTableBase`, head `0E3BECA0`, capacity
//!   `0E3BEC94`, INT 41 on exhaustion) and write a 16-byte V# into it
//!   (`aux+0x18 = slot`). That pop plus the descriptor words is the console half.
//!   `01357CF0` encodes the view the way `014CA270` does (structured kinds
//!   `0x2C/0x2D`, raw kind `0x27`, otherwise typed through
//!   `MapRetailBufferViewFormat` and the `01364420` validator) over
//!   `{first = 0, count = count * stride / stride}`; `01356D80` always encodes a
//!   stride-1 raw view of `count * stride` bytes. The root inputs are still engine
//!   meaning: element count (`+8`), stride (`+0xC & 0xFFF`), kind word (`+0x10`)
//!   and the CPU data pointer (`+0x18`).
//! * `01375960(RDI = aux, RSI = index root, RDX = &{first, count})` is the
//!   index-buffer view: the element format follows the root stride (4, 2, else
//!   1 byte) and the view is `count` elements at `data + first * stride`. Its two
//!   direct callers are `01375740` (call at `01375859`, already owned by
//!   `startup_prim_misc` for `02C1F370`/`02F3F2A0`) and the index-buffer
//!   constructor `084E59A0` (call at `084E5A2A`), which this module owns.
//!
//! The cut. The CPU object stock stays (rebase, vtable stores, aux record,
//! transient-registry call `01BCB3A0`). Only the console half is replaced: the
//! block from the first read of the root geometry to the join with the stock
//! continuation (`01357E72 -> 013582B5` / `0135712D -> 0135723B`) and the whole
//! body of `01375960`. Each replacement registers a native alias keyed by the
//! auxiliary record (engine object identity) in a [`ViewOwner`], the same
//! registry type `startup_prim_misc` uses, and leaves `aux+0x18` null. The
//! storage is a storage-buffer range over a host-visible copy of the CPU data
//! (`OwnedBuffer`: non-coherent memory is flushed with `WHOLE_SIZE` from offset 0,
//! which satisfies `VUID-VkMappedMemoryRange-offset-00687/size-01390` for any
//! `nonCoherentAtomSize`); a typed alias may get a lazy `VkBufferView` only after
//! the format's buffer features and `maxTexelBufferElements` allow it. Existing
//! per-callsite arms keep precedence: an auxiliary already owned by
//! `startup_prim_misc` is never touched, and an unclaimed auxiliary replays the
//! stock body unchanged.
//!
//! Failure paths. A descriptor the stock validator rejects (`plan == None`) takes
//! the original `01358007` INT 41 (status 3). Pool-exhaustion is a stock-only
//! failure: native allocation failure replays stock (status 0). Anything the port
//! cannot express stops at a focused UD2 (status 2). Empty roots (`count * stride
//! == 0`) get no alias: stock encodes a one-record view at `data + 0xFFFFFFxx`
//! there, which no shader can legitimately read.
//!
//! Readers. The slot is null; every reader of `[aux+0x18]` must resolve the alias
//! through [`reader_resolver`] (registered with the reader-choke owner, which the
//! draw/copy chokes call) or [`skylinevice_rawview_pool_is_native`].

use crate::device_service::with_startup_device;
use crate::startup_prim_misc::{
    Descriptor, Gpu, Layout, Object, Plan, Tables, ViewOwner, plan_buffer_view, plan_range_view,
};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

pub const PE_SHIFT: usize = 0x10000;
/// ELF VA of `RetailTextureSampledAuxiliaryVtable` (the vtable stock stores into the aux record).
pub static AUX_VTABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTextureSampledAuxiliaryVtable"));
static CONVERSION_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ClearFormatNumericConversionTable"));
static ALIAS_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ClearAliasFormatTable"));
static BITS_TABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailEngineSelectorStrideBits"));
static MAP_FORMAT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MapRetailBufferViewFormat"));
static VALIDATE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PrimMiscBodiesSite33"));
const CONVERSION_LEN: usize = 0xB7;
const ALIAS_ROWS: usize = 0x3D;
const BITS_LEN: usize = 0x7F;

pub const STOCK: u32 = 0;
pub const NATIVE: u32 = 1;
pub const STOP: u32 = 2;
/// The stock descriptor validation fails: the thunk takes the original INT 41.
pub const FAILURE: u32 = 3;

// ------------------------------------------------------------ guest tables

type MapFn = unsafe extern "sysv64" fn(i32, u32) -> u64;
type ValidateFn = unsafe extern "sysv64" fn(*mut u32, u32, u32) -> u64;

/// Title tables and the two pure leaf functions used by the stock validation.
///
/// # Safety
/// `image` is the checked retail image: the table RVAs are readable and the two
/// functions are the verified pure leaf routines `01342F90` and `01364420`.
unsafe fn with_guest_tables<T>(
    image: *const u8,
    run: impl FnOnce(&Tables<'_>) -> Result<T>,
) -> Result<T> {
    // SAFETY: caller contract.
    let (conversion, alias, bits, map, validate) = unsafe {
        (
            std::slice::from_raw_parts(
                image.add(*CONVERSION_TABLE + PE_SHIFT).cast::<u64>(),
                CONVERSION_LEN,
            ),
            std::slice::from_raw_parts(image.add(*ALIAS_TABLE + PE_SHIFT), ALIAS_ROWS * 10),
            std::slice::from_raw_parts(image.add(*BITS_TABLE + PE_SHIFT).cast::<u32>(), BITS_LEN),
            std::mem::transmute::<*const u8, MapFn>(image.add(*MAP_FORMAT + PE_SHIFT)),
            std::mem::transmute::<*const u8, ValidateFn>(image.add(*VALIDATE + PE_SHIFT)),
        )
    };
    let map_format = move |code: i32, a2: u32| unsafe { map(code, a2) };
    let validate = move |fmt: u32, swizzle: u32| {
        let mut out = [0u32; 2];
        unsafe { validate(out.as_mut_ptr(), fmt, swizzle) as u32 }
    };
    run(&Tables {
        conversion,
        alias,
        bits,
        map_format: &map_format,
        validate: &validate,
    })
}

// ------------------------------------------------------------ guest objects

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Contract {
    /// Aux record freshly published by the stock fix-up (vtable, `+8`, tag, cold slot).
    Placed,
    /// Aux record of the index-buffer constructor: only the cold slot is required.
    Index,
}

/// `None` = not a record this owner may take (stock replays). Err = unreadable guest memory.
///
/// # Safety
/// `obj` and `aux` are guest pointers read under the engine's serialized fix-up.
unsafe fn read_object(
    image: *const u8,
    obj: *const u8,
    aux: *const u8,
    contract: Contract,
) -> Result<Option<Object>> {
    if obj.is_null() || aux.is_null() || obj.addr() & 7 != 0 || aux.addr() & 7 != 0 {
        return Ok(None);
    }
    // SAFETY: both records are live engine objects at the checked cut.
    unsafe {
        if aux.add(0x18).cast::<usize>().read() != 0 {
            return Ok(None); // cold slot only: a published slot belongs to someone else
        }
        if contract == Contract::Placed {
            let vtable = image.add(*AUX_VTABLE + PE_SHIFT).addr();
            if aux.cast::<usize>().read() != vtable
                || aux.add(8).cast::<usize>().read() != obj.addr()
                || aux.add(0x10).read() != 0x14
            {
                return Ok(None);
            }
        }
        Ok(Some(Object {
            count: obj.add(8).cast::<u32>().read(),
            stride: u32::from(obj.add(0xC).cast::<u16>().read() & 0xFFF),
            kind_word: obj.add(0x10).cast::<u32>().read(),
            backing: obj.add(0x18).cast::<usize>().read(),
        }))
    }
}

fn logical_bytes(object: &Object) -> Result<u64> {
    object
        .count
        .checked_mul(object.stride)
        .map(u64::from)
        .context("object size overflows the stock 32-bit width")
}

/// Stock `{first, count}` of the inlined whole-root view (`01357E72..01357EA8`,
/// `01357176..`): 32-bit arithmetic exactly as emitted. `None` = empty root.
pub fn whole_root_range(count: u32, stride: u32) -> Option<(u32, u32)> {
    let size = count.wrapping_mul(stride);
    if size == 0 {
        return None;
    }
    // edx = (edi - 1) * stride with edi = 0; `cmp edx, eax; jbe` selects -1.
    let limit = 0u32.wrapping_sub(1).wrapping_mul(stride);
    let records = if limit <= size {
        u32::MAX
    } else {
        size / stride
    };
    Some((0, records))
}

// ------------------------------------------------------------ owner access

/// The shared [`ViewOwner`] registry type (same one `startup_prim_misc` uses, a
/// separate instance), keyed by the auxiliary record, plus this owner's lazily
/// created texel views so device teardown needs nothing but the device.
struct Pool {
    image: usize,
    owner: ViewOwner,
    texel: BTreeMap<usize, vk::BufferView>,
    prefixes: BTreeMap<usize, ViewPrefix>,
    /// `(minStorageBufferOffsetAlignment, maxStorageBufferRange)` captured at bind
    /// time so readers never need the renderer pool lock.
    limits: (u64, u64),
}

// Retain the CPU prefix consumed by mesh draws, not a pointer into class-6 staging.
struct ViewPrefix {
    root: usize,
    plan: Plan,
    bytes: Option<[u8; 8]>,
}

fn view_prefix(plan: Plan, backing: &[u8]) -> Option<[u8; 8]> {
    if plan.unbacked || plan.byte_len < 8 { return None }
    let at = usize::try_from(plan.byte_offset).ok()?;
    backing.get(at..at.checked_add(8)?)?.try_into().ok()
}

static POOL: Mutex<Option<Pool>> = Mutex::new(None);

fn lock() -> Result<MutexGuard<'static, Option<Pool>>> {
    POOL.lock()
        .ok()
        .context("raw-view pool owner lock poisoned")
}

fn with_pool<T>(image: usize, work: impl FnOnce(&mut Pool) -> Result<T>) -> Result<Option<T>> {
    let mut state = lock()?;
    match state.as_mut() {
        Some(pool) if pool.image == image => work(pool).map(Some),
        _ => Ok(None),
    }
}

fn is_exhaustion(error: &anyhow::Error) -> bool {
    matches!(
        error.root_cause().downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    ) || format!("{error:#}").contains("ERROR_OUT_OF")
}

#[repr(C)]
struct MemoryBasicInformation {
    base_address: usize,
    allocation_base: usize,
    allocation_protect: u32,
    partition_id: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    kind: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualQuery(address: *const u8, info: *mut MemoryBasicInformation, length: usize) -> usize;
}

/// Every page of `[address, address + len)` is committed and readable. The engine's CPU data
/// of a placed bank must be mapped; a stray pointer takes the focused stop, not an access violation.
pub(crate) fn readable(address: usize, len: usize) -> bool {
    const COMMIT: u32 = 0x1000;
    const READABLE: u32 = 0x02 | 0x04 | 0x08 | 0x20 | 0x40 | 0x80;
    const GUARD: u32 = 0x100;
    let Some(end) = address.checked_add(len) else {
        return false;
    };
    let mut at = address;
    while at < end {
        // SAFETY: plain query of the process address space.
        let mut info = unsafe { std::mem::zeroed::<MemoryBasicInformation>() };
        let got = unsafe { VirtualQuery(at as *const u8, &mut info, std::mem::size_of_val(&info)) };
        if got == 0
            || info.state != COMMIT
            || info.protect & READABLE == 0
            || info.protect & GUARD != 0
        {
            return false;
        }
        let Some(next) = info.base_address.checked_add(info.region_size) else {
            return false;
        };
        at = next;
    }
    true
}

fn backing_slice<'a>(object: &Object) -> Result<&'a [u8]> {
    let bytes = logical_bytes(object)?;
    if object.backing == 0 {
        return Ok(&[]);
    }
    ensure!(
        readable(object.backing, bytes as usize),
        "CPU data {:#x}+{bytes:#x} of the placed root is not mapped readable",
        object.backing
    );
    // SAFETY: the engine owns `backing` for at least count * stride bytes (the
    // placement just rebased it into its own resource segment).
    Ok(unsafe { std::slice::from_raw_parts(object.backing as *const u8, bytes as usize) })
}

fn foreign(image: usize, aux: usize) -> Result<bool> {
    Ok(crate::startup_prim_misc::live_descriptor(image, aux)?.is_some())
}

impl Pool {
    /// Retire the alias of `aux` (texel view first, then alias, then its root with
    /// the last alias). `Ok(false)` = not ours.
    fn retire(&mut self, device: &Device, aux: usize) -> Result<bool> {
        if self.owner.descriptor(aux).is_err() {
            return Ok(false);
        }
        // SAFETY: serialized teardown under the pool lock. The owner refuses a leased
        // alias (GPU last use) before anything is destroyed here.
        let retired = unsafe { self.owner.retire(None, aux) }?;
        self.prefixes.remove(&aux);
        if let Some(view) = self.texel.remove(&aux) {
            // SAFETY: no recorder held the alias, so the texel view is idle.
            unsafe { device.destroy_buffer_view(view, None) };
        }
        Ok(retired)
    }
}

/// Replace any previous alias of `aux` (a re-placed record), then create the new one.
fn publish(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
    object: Object,
    plan: Plan,
) -> Result<u32> {
    let backing = backing_slice(&object)?;
    with_startup_device(|instance, physical, device| {
        let gpu = Gpu {
            instance,
            physical,
            device,
        };
        let mut state = lock()?;
        let pool = state.get_or_insert_with(|| Pool {
            image: image.addr(),
            owner: ViewOwner::new(image.addr()),
            texel: BTreeMap::new(),
            prefixes: BTreeMap::new(),
            limits: (1, u64::MAX),
        });
        // SAFETY: `physical` belongs to `instance`.
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        pool.limits = (
            limits.min_storage_buffer_offset_alignment,
            u64::from(limits.max_storage_buffer_range),
        );
        ensure!(pool.image == image.addr(), "title image changed");
        pool.retire(device, aux.addr())?;
        // SAFETY: serialized placement on the title thread at the checked cut.
        match unsafe {
            pool.owner
                .bind(&gpu, aux.addr(), obj.addr(), &object, plan, backing)
        } {
            Ok(descriptor) => {
                pool.owner.note_vertex_upload(obj.addr(), Some(descriptor.generation), backing);
                pool.prefixes.insert(aux.addr(), ViewPrefix {
                    root: obj.addr(), plan, bytes: view_prefix(plan, backing),
                });
                Ok(NATIVE)
            }
            Err(error) if is_exhaustion(&error) => {
                eprintln!("[arena] raw-view pool allocation refused: {error:#}");
                Ok(STOCK)
            }
            Err(error) => Err(error),
        }
    })
}

/// A class-6 relocation scope (`startup_txd_ingress`, DwdStore geometry)
/// owns every root whose CPU data is class-6 staging of its generation:
/// such a root must end native. A stock replay would encode a console V#
/// over the staging lease, so it becomes the focused stop; the stock
/// validation failure keeps its original INT 41.
///
/// # Safety
/// `obj` is the live root the cut just handled (or null).
unsafe fn scoped(obj: *const u8, status: u32) -> u32 {
    if obj.is_null() || obj.addr() & 7 != 0 {
        return status;
    }
    // SAFETY: every cut read these fields of the same root before deciding.
    let (count, stride, backing) = unsafe {
        (
            obj.add(8).cast::<u32>().read(),
            u32::from(obj.add(0xC).cast::<u16>().read() & 0xFFF),
            obj.add(0x18).cast::<usize>().read(),
        )
    };
    scoped_status(
        crate::startup_txd_ingress::scoped_class6_buffer(
            obj.addr(),
            backing,
            u64::from(count) * u64::from(stride),
            status == NATIVE,
        ),
        status,
    )
}

fn scoped_status(outcome: crate::startup_txd_ingress::ScopedBuffer, status: u32) -> u32 {
    use crate::startup_txd_ingress::ScopedBuffer;
    match outcome {
        ScopedBuffer::Unscoped | ScopedBuffer::Admitted => status,
        ScopedBuffer::Refused if status == FAILURE => FAILURE,
        ScopedBuffer::Refused => STOP,
    }
}

fn bridge(operation: &str, run: impl FnOnce() -> Result<u32>) -> u32 {
    match run() {
        Ok(status) => status,
        Err(err) => {
            eprintln!("[arena] raw-view pool {operation}: {err:#}");
            STOP
        }
    }
}

// ------------------------------------------------------------ the three cuts

fn place_plan(image: *const u8, object: &Object) -> Result<Option<Option<Plan>>> {
    // Outer None = empty root (no alias); inner None = stock validation failure.
    let Some((first, count)) = whole_root_range(object.count, object.stride) else {
        return Ok(None);
    };
    // SAFETY: the image is the title image (cut contract).
    let plan = unsafe {
        with_guest_tables(image, |tables| {
            plan_buffer_view(object, [first, count, 0], tables)
        })
    }?;
    Ok(Some(plan))
}

fn array_plan(object: &Object) -> Result<Option<Plan>> {
    // 01356D80 always encodes {base = data, num_records = count * stride, stride 1, raw}.
    let Some((_, records)) = whole_root_range(object.count, object.stride) else {
        return Ok(None);
    };
    let bytes = records.wrapping_mul(object.stride);
    Ok(Some(Plan {
        layout: Layout::Raw,
        byte_offset: 0,
        byte_len: u64::from(bytes),
        stride: 1,
        unbacked: object.backing == 0,
    }))
}

/// Cut inside `01357CF0` at ELF `01357E72` (RBX = root). 0 replays the stock
/// block, 1 skips to `013582B5`, 3 takes the stock INT 41 at `01358007`, 2 traps.
///
/// # Safety
/// `obj` is the root being placed; `image` the live PE base.
pub unsafe extern "sysv64" fn skylinevice_rawview_pool_place(
    image: *const u8,
    obj: *const u8,
) -> u32 {
    let status = bridge("place", || {
        ensure!(!image.is_null() && !obj.is_null(), "missing image or root");
        // SAFETY: stock loaded [obj+0x28] and tested it non-null before the cut.
        let aux = unsafe { obj.add(0x28).cast::<*const u8>().read() };
        let Some(object) = (unsafe { read_object(image, obj, aux, Contract::Placed)? }) else {
            return Ok(STOCK);
        };
        if foreign(image.addr(), aux.addr())? {
            return Ok(STOCK);
        }
        match place_plan(image, &object)? {
            None => retire_if_mine(image, aux),
            Some(None) => Ok(FAILURE),
            Some(Some(plan)) => publish(image, aux, obj, object, plan),
        }
    });
    unsafe { scoped(obj, status) }
}

/// Cut inside `01356D80` at ELF `0135712D` (R13 = root). 0 replays the stock
/// block, 1 skips to `0135723B`, 3 takes the stock INT 41 at `01357C38`, 2 traps.
///
/// w2-10: the same export serves the inlined copy of this block in `00AC46D0`
/// (one serialized raw-buffer root, class `0A3DB270`; cut at ELF `00AC4841`,
/// RBX = root): identical aux publish (`00AC480B..00AC4823`) and stride-1 raw V#
/// of `count * stride` bytes (`[slot+0xC] = 0x30005004`). 1 skips to the epilogue
/// `00AC4933`, 3 takes the pool INT 41 at `00AC4A71`.
///
/// # Safety
/// As [`skylinevice_rawview_pool_place`].
pub unsafe extern "sysv64" fn skylinevice_rawview_pool_array(
    image: *const u8,
    obj: *const u8,
) -> u32 {
    let status = bridge("array", || {
        ensure!(!image.is_null() && !obj.is_null(), "missing image or root");
        // SAFETY: stock loaded [obj+0x28] and tested it non-null before the cut.
        let aux = unsafe { obj.add(0x28).cast::<*const u8>().read() };
        let Some(object) = (unsafe { read_object(image, obj, aux, Contract::Placed)? }) else {
            return Ok(STOCK);
        };
        if foreign(image.addr(), aux.addr())? {
            return Ok(STOCK);
        }
        match array_plan(&object)? {
            None => retire_if_mine(image, aux),
            Some(plan) => publish(image, aux, obj, object, plan),
        }
    });
    unsafe { scoped(obj, status) }
}

/// Entry cut of `01375960(RDI = aux, RSI = root, RDX = &{first, count})`. 0
/// replays the stock body, 1 returns to the caller, 2 traps.
///
/// # Safety
/// `range` is the readable clipped pair stock reads.
pub unsafe extern "sysv64" fn skylinevice_rawview_pool_index(
    image: *const u8,
    aux: *const u8,
    obj: *const u8,
    range: *const u32,
) -> u32 {
    let status = bridge("index", || {
        ensure!(
            !image.is_null() && !range.is_null() && range.addr() & 3 == 0,
            "bad index view arguments"
        );
        let Some(object) = (unsafe { read_object(image, obj, aux, Contract::Index)? }) else {
            return Ok(STOCK);
        };
        if foreign(image.addr(), aux.addr())? {
            return Ok(STOCK);
        }
        // SAFETY: stock reads the same two dwords.
        let range = unsafe { [range.read(), range.add(1).read(), 0] };
        match plan_range_view(&object, range) {
            None => Ok(STOCK),
            Some(plan) => publish(image, aux, obj, object, plan),
        }
    });
    unsafe { scoped(obj, status) }
}

fn retire_if_mine(image: *const u8, aux: *const u8) -> Result<u32> {
    // An empty root has no alias; drop a stale alias of a re-placed record.
    with_startup_device(|_, _, device| {
        let mut state = lock()?;
        if let Some(pool) = state.as_mut().filter(|p| p.image == image.addr()) {
            pool.retire(device, aux.addr())?;
        }
        Ok(NATIVE)
    })
}

// ------------------------------------------------------- readers and retirement

/// Reader guard: 1 when `aux` carries a native alias of this owner (its `+0x18`
/// is null by design), else 0.
pub extern "sysv64" fn skylinevice_rawview_pool_is_native(image: *const u8, aux: *const u8) -> u32 {
    live_descriptor(image.addr(), aux.addr())
        .ok()
        .flatten()
        .map_or(0, |_| 1)
}

/// Retire the alias (then its root with the last alias) of `aux`. Unknown `aux`
/// is not ours (0). Leased aliases are refused (2): GPU last use is the lease.
///
/// # Safety
/// `aux` is the auxiliary record being destroyed under serialized teardown.
pub unsafe extern "sysv64" fn skylinevice_rawview_pool_retire(
    image: *const u8,
    aux: *const u8,
) -> u32 {
    bridge("retire", || {
        if live_descriptor(image.addr(), aux.addr())?.is_none() {
            return Ok(STOCK);
        }
        with_startup_device(|_, _, device| {
            let mut state = lock()?;
            let Some(pool) = state.as_mut().filter(|p| p.image == image.addr()) else {
                return Ok(STOCK);
            };
            pool.retire(device, aux.addr())?;
            if pool.owner.live_views() == 0 {
                *state = None;
            }
            Ok(NATIVE)
        })
    })
}

/// The alias a recorder resolves from an auxiliary record; None when `aux` is not ours.
pub fn live_descriptor(image: usize, aux: usize) -> Result<Option<Descriptor>> {
    Ok(with_pool(image, |pool| Ok(pool.owner.descriptor(aux).ok()))?.flatten())
}

/// CPU bytes of a placed aux view, measured from the same window the shader sees.
/// Returns the engine root (for access declarations), header bytes, and view length.
pub fn placed_view_prefix(image: usize, aux: usize) -> Result<Option<(usize, [u8; 8], u64)>> {
    Ok(with_pool(image, |pool| {
        Ok(pool.prefixes.get(&aux).and_then(|p| Some((p.root, p.bytes?, p.plan.byte_len))))
    })?.flatten())
}

/// Prefix, range and allocation acquired under one owner lock. Its binding lease pins
/// the placement while the mesh recorder consumes the CPU header and native buffer.
pub struct PlacedViewSnapshot {
    pub root: usize,
    pub bytes: [u8; 8],
    pub range: u64,
    pub generation: u64,
    pub binding: crate::startup_reader_chokes::NativeBinding,
}

pub fn placed_view_snapshot(image: usize, aux: usize) -> Result<Option<PlacedViewSnapshot>> {
    Ok(with_pool(image, |pool| {
        let Some(prefix) = pool.prefixes.get(&aux) else { return Ok(None) };
        let Some(bytes) = prefix.bytes else { return Ok(None) };
        let (root, range) = (prefix.root, prefix.plan.byte_len);
        let Some((generation, binding)) = acquire_binding(pool, image, aux)? else { return Ok(None) };
        Ok(Some(PlacedViewSnapshot { root, bytes, range, generation, binding }))
    })?.flatten())
}

/// Whole native root placed by this owner for the engine root object `object`
/// (raw-view root front, `startup_prim_rawview::resolve_root`).
pub fn copy_root(
    image: usize,
    object: usize,
) -> Result<Option<(std::sync::Arc<sv_vkcore::vk_buffers::OwnedBuffer>, u64)>> {
    Ok(with_pool(image, |pool| Ok(pool.owner.root_buffer(object)))?.flatten())
}

/// Lazily create the texel view of a typed alias (UNIFORM texel role). `None`
/// when the alias is not typed, the root is unbacked, the format lacks
/// `UNIFORM_TEXEL_BUFFER` or the element count exceeds `maxTexelBufferElements`:
/// the storage-buffer range from [`live_descriptor`] stays the binding.
pub fn texel_view(
    gpu: &Gpu<'_>,
    image: usize,
    aux: usize,
) -> Result<Option<vk::BufferView>> {
    Ok(with_pool(image, |pool| {
        if let Some(view) = pool.texel.get(&aux) {
            return Ok(Some(*view));
        }
        let descriptor = pool.owner.descriptor(aux)?;
        let (Layout::Typed { code, .. }, Some(format), Some(buffer)) =
            (descriptor.layout, descriptor.format, descriptor.buffer)
        else {
            return Ok(None);
        };
        let stride = u64::from(
            sv_vkcore::vk_formats::engine_format_to_vk(code, 0)
                .context("typed alias format left the verified table")?
                .bytes_per_block
                .max(1),
        );
        let features = unsafe {
            gpu.instance
                .get_physical_device_format_properties(gpu.physical, format)
        }
        .buffer_features;
        let limits = unsafe { gpu.instance.get_physical_device_properties(gpu.physical) }.limits;
        let elements = descriptor.range / stride;
        if !features.contains(vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER)
            || elements > u64::from(limits.max_texel_buffer_elements)
        {
            return Ok(None);
        }
        // SAFETY: `buffer` belongs to this owner's root on the same device. Uniform-texel descriptor only: restrict the
        // view's usage (maintenance5, VUID-VkBufferViewCreateInfo-format-08779).
        let view = unsafe {
            sv_vkcore::vk_device::create_texel_buffer_view(
                &gpu.device,
                buffer,
                None,
                format,
                descriptor.offset,
                descriptor.range,
                vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
            )
        }
        .context("create texel buffer view")?;
        pool.texel.insert(aux, view);
        Ok(Some(view))
    })?
    .flatten())
}

pub fn vertex_excludes_rotation(
    image: usize, root: usize, backing: &crate::startup_prim_rawview::RootBacking, bytes: u64,
) -> Result<bool> {
    Ok(with_pool(image, |pool| {
        Ok(pool.owner.vertex_excludes_rotation(root, backing, bytes))
    })?.unwrap_or(false))
}

pub(crate) fn note_recorded_copy(image: usize, object: Option<usize>, buffer: vk::Buffer) -> Result<()> {
    with_pool(image, |pool| {
        pool.owner.invalidate_vertex_upload(object, buffer);
        Ok(())
    })?;
    Ok(())
}

/// Run `work` on the owner (retain/release a lease, refresh a root).
pub fn with_owner<T>(
    image: usize,
    work: impl FnOnce(&mut ViewOwner) -> Result<T>,
) -> Result<Option<T>> {
    with_pool(image, |pool| work(&mut pool.owner))
}

/// Re-copy the CPU data of `obj` into its native root before a GPU read. The
/// engine has no dirty tracking for placed banks; static banks never need it.
///
/// # Safety
/// No in-flight device read of the root; `obj` is the live root.
pub unsafe fn refresh(image: usize, obj: *const u8) -> Result<bool> {
    // SAFETY: caller contract.
    let object = unsafe {
        Object {
            count: obj.add(8).cast::<u32>().read(),
            stride: u32::from(obj.add(0xC).cast::<u16>().read() & 0xFFF),
            kind_word: obj.add(0x10).cast::<u32>().read(),
            backing: obj.add(0x18).cast::<usize>().read(),
        }
    };
    let backing = backing_slice(&object)?;
    Ok(with_pool(image, |pool| {
        unsafe { pool.owner.refresh(obj.addr(), backing) }?;
        pool.owner.note_vertex_upload(obj.addr(), None, backing);
        for prefix in pool.prefixes.values_mut().filter(|p| p.root == obj.addr()) {
            prefix.bytes = view_prefix(prefix.plan, backing);
        }
        Ok(())
    })?.is_some())
}

/// Device teardown (renderer pool drop, pool lock held by the caller: do not
/// call `with_startup_device`). Texel views, then aliases, then roots.
pub fn retire_device(device: &Device) -> bool {
    let mut state = POOL.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut pool) = state.take() else {
        return false;
    };
    for (_, view) in std::mem::take(&mut pool.texel) {
        // SAFETY: the device is idle at teardown.
        unsafe { device.destroy_buffer_view(view, None) };
    }
    drop(pool);
    true
}

struct PoolLease {
    image: usize,
    aux: usize,
}

impl Drop for PoolLease {
    fn drop(&mut self) {
        let _ = with_owner(self.image, |owner| owner.release(self.aux));
    }
}

/// A storage-buffer descriptor range: `offset` is a multiple of
/// `minStorageBufferOffsetAlignment` (VUID-VkWriteDescriptorSet-descriptorType-00328)
/// and the shader adds `shader_offset` bytes to reach the first element.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StorageRange {
    pub offset: u64,
    pub range: u64,
    pub shader_offset: u32,
}

/// Align a byte window `[offset, offset + len)` of a buffer to the device's
/// storage-buffer rules. `None` when the window is empty or the aligned range
/// exceeds `maxStorageBufferRange` (the caller then takes its failure path).
pub fn storage_range(
    offset: u64,
    len: u64,
    min_alignment: u64,
    max_range: u64,
) -> Option<StorageRange> {
    let align = min_alignment.max(1);
    let aligned = offset / align * align;
    let bias = offset - aligned;
    let range = len.checked_add(bias)?;
    if len == 0 || range > max_range {
        return None;
    }
    Some(StorageRange {
        offset: aligned,
        range,
        shader_offset: u32::try_from(bias).ok()?,
    })
}

/// Reader-choke adapter: register once with
/// `startup_reader_chokes::register_resolver(startup_rawview_pool::reader_resolver)`.
/// The binding is an aligned storage-buffer range plus `shader_offset`.
pub fn reader_resolver(
    image: usize,
    record: usize,
) -> Option<crate::startup_reader_chokes::NativeBinding> {
    with_pool(image, |pool| Ok(acquire_binding(pool, image, record)?.map(|(_, binding)| binding)))
        .ok()??
}

fn acquire_binding(pool: &mut Pool, image: usize, record: usize)
    -> Result<Option<(u64, crate::startup_reader_chokes::NativeBinding)>>
{
    let Ok(descriptor) = pool.owner.descriptor(record) else { return Ok(None) };
    let Some(buffer) = descriptor.buffer else { return Ok(None) };
    let (alignment, max_range) = pool.limits;
    let Some(window) = storage_range(descriptor.offset, descriptor.range, alignment, max_range) else { return Ok(None) };
    // Snapshot and retain are one critical section, so an old descriptor can never
    // be paired with a lease of a newly reused auxiliary address.
    pool.owner.retain(record)?;
    let lease: crate::startup_reader_chokes::Lease =
        std::sync::Arc::new(PoolLease { image, aux: record });
    Ok(Some((descriptor.generation, crate::startup_reader_chokes::NativeBinding::Buffer {
        owner: "rawview_pool",
        buffer,
        offset: window.offset,
        range: window.range,
        element_stride: None,
        shader_offset: window.shader_offset,
        format: descriptor.format,
        lease,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class6_scope_turns_a_stock_replay_into_the_focused_stop() {
        use crate::startup_txd_ingress::ScopedBuffer::*;
        assert_eq!(scoped_status(Unscoped, STOCK), STOCK);
        assert_eq!(scoped_status(Admitted, NATIVE), NATIVE);
        assert_eq!(scoped_status(Refused, STOCK), STOP);
        assert_eq!(scoped_status(Refused, STOP), STOP);
        // the stock validator's INT 41 stays the original failure path
        assert_eq!(scoped_status(Refused, FAILURE), FAILURE);
        // no scope: a null root is never classified
        assert_eq!(unsafe { scoped(std::ptr::null(), STOCK) }, STOCK);
    }

    #[test]
    fn placed_prefix_uses_shader_window_and_refuses_short_views() {
        let plan = Plan { layout: Layout::Raw, byte_offset: 2, byte_len: 8, stride: 1, unbacked: false };
        assert_eq!(view_prefix(plan, b"xxabcdefghyy"), Some(*b"abcdefgh"));
        assert_eq!(view_prefix(plan, b"xxabc"), None);
        assert_eq!(view_prefix(Plan { byte_len: 7, ..plan }, b"xxabcdefghyy"), None);
    }

    #[test]
    fn storage_range_aligns_down_and_biases_the_shader() {
        assert_eq!(
            storage_range(8, 20, 16, 1 << 30),
            Some(StorageRange {
                offset: 0,
                range: 28,
                shader_offset: 8
            })
        );
        assert_eq!(
            storage_range(48, 16, 16, 1 << 30),
            Some(StorageRange {
                offset: 48,
                range: 16,
                shader_offset: 0
            })
        );
        assert_eq!(storage_range(8, 0, 16, 1 << 30), None);
        assert_eq!(storage_range(8, 1 << 30, 16, 1 << 30), None);
    }

    #[test]
    fn whole_root_range_matches_the_stock_32bit_arithmetic() {
        assert_eq!(whole_root_range(0, 16), None);
        assert_eq!(whole_root_range(10, 0), None);
        assert_eq!(whole_root_range(64, 4), Some((0, 64)));
        assert_eq!(whole_root_range(3, 48), Some((0, 3)));
        // size >= 2^32 - stride: the stock `cmp edx, eax; jbe` selects -1 records
        assert_eq!(whole_root_range(0x4000_0001, 4), Some((0, 1)));
        assert_eq!(whole_root_range(0x3FFF_FFFF, 4), Some((0, 0xFFFF_FFFF)));
    }

    /// w2-10 census pins (ELF call site / inline pool read, return or next word, owner cut).
    /// `084E5A2A` is the second direct caller of `01375960`, served by the caller-agnostic
    /// entry cut (`skylinevice_rawview_pool_index`); `00AC48AA` is the pool-table read inside
    /// the `00AC46D0` block now owned by the `00AC4841` array cut.
    static W2_10_ROWS: std::sync::LazyLock<[(u32, u32, u32); 2]> = std::sync::LazyLock::new(|| {
        [
            (
                sv_core::sym!("RawviewPoolAnchorsAnchor64") as u32,
                sv_core::sym!("RawviewPoolSite084E5A2F") as u32,
                sv_core::sym!("RawviewPoolIndex") as u32,
            ),
            (
                sv_core::sym!("RawviewPoolAnchorsAnchor76") as u32,
                sv_core::sym!("RawviewPoolSite00AC48B1") as u32,
                sv_core::sym!("RawviewPoolRootRaw") as u32,
            ),
        ]
    });

    /// w2-15: `013567E0` (post-group, `0117B9F0`) places a bank through `01356D80` at `01356A3B`
    /// (return 0x0135_6A40); the `0135712D` array cut keys on the aux record, not the caller.
    static W2_15_ROWS: std::sync::LazyLock<[(u32, u32, u32); 1]> = std::sync::LazyLock::new(|| {
        [(
            sv_core::sym!("RawviewPoolAnchorsAnchor71") as u32,
            sv_core::sym!("RawviewPoolSite01356A40") as u32,
            sv_core::sym!("RawviewPoolArray") as u32,
        )]
    });

    #[test]
    fn w2_15_bank_placement_reaches_the_array_cut() {
        for &(site, ret, cut) in &*W2_15_ROWS {
            assert_eq!(ret, site + 5);
            // The cut lies inside 01356D80 (01356D80..01357CEC), the callee of the row.
            assert!(
                (sv_core::sym!("RawviewPoolMaskedBodySite30") as u32
                    ..sv_core::sym!("RawviewPoolMaskedBodySite31") as u32)
                    .contains(&cut)
            );
        }
    }

    #[test]
    fn w2_10_rows_reach_a_rawview_cut() {
        for &(site, next, cut) in &*W2_10_ROWS {
            assert!(next > site && next - site <= 7);
            // The cut precedes the console half on the same straight-line path.
            assert!(
                cut <= site || cut == sv_core::sym!("RawviewPoolIndex") as u32,
                "{site:08X}"
            );
        }
        // 00AC46D0 encodes exactly the 01356D80 array plan (stride-1 raw, whole root).
        let object = Object { count: 0x30, stride: 0x10, kind_word: 0, backing: 0 };
        let plan = array_plan(&object).unwrap().unwrap();
        assert_eq!((plan.stride, plan.byte_offset, plan.byte_len), (1, 0, 0x300));
        assert!(array_plan(&Object { count: 0, ..object }).unwrap().is_none());
    }
}
