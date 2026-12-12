//! CRenderer skeleton init, modes 0x8 and 0x20 (`064D2A90`, registered by
//! `037D35D5`/`037D281B`, dispatched from `08C01D50`). ELF VAs; PE RVA = VA +
//! 0x10000. See `target/handoff-crenderer-init.md`.
//!
//! Static result (private IDA copy, mode-specialised walk): with EDI = 8 or
//! 0x20 the initializer only runs `064D2AC2..064D2B03`, `064D2CEA..064D30B0`
//! (mode 8) or `064D2D1B..064D2D5C` (mode 0x20). Its GPU-relevant output is
//! two families of `014C9990` structured children, both already served by the
//! integrated `startup_prim_misc` owner (cut `014C9BB4`):
//!
//! * `033126E8` (mode 8, via `064D2F59 -> 033126C0`): count 256, stride 0x24,
//!   flags 0x108 (embedded auxiliary view), engine selector 0x2D, no payload.
//!   Published to `0BF0FEE8`; shader semantic `0BF0FEE2` = hash `1BA19C0E`.
//! * `014CC721` (mode 8, via `064D2FF8 -> 014CC350`): count = sum over the pmt
//!   record table, stride 0x20, flags 8, selector 0x2D, seeded payload.
//!
//! Everything else on those modes is CPU state (aux parameter arrays
//! `040B89C0`/`040C5E50`, pmt config `03E46EF0`, effect/semantic lookups,
//! the 0x20 table reset in `03863E50`, tunables in `066FEEB0`, record walk in
//! `035076A0`).
//!
//! This module lowers the one engine consumer that writes the `0BF0FEE8`
//! buffer: `RunHairKeyBankTransferCallback` stages `0BF0FEF0` (0x2400 bytes,
//! = 256 * 0x24) and calls the AGC copy builder `0026A900` at `06F6C49B`
//! (src kind 1 -> memcpy into the command buffer + `sceAgcDcbDmaData` into the
//! buffer's GPU address). With the buffer owned natively by prim_misc the
//! console address does not exist, so the copy is replaced by an ordered
//! Vulkan transfer into the native root, snapshotting the engine bytes at the
//! same point the stock code snapshots them.
//!
//! Status protocol: 0 replay the stock call, 1 native (thunk skips the call
//! and rejoins `06F6C4A0`), 2 focused stop (UD2).

#![allow(unexpected_cfgs, dead_code)]

use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::{Context, Result, bail, ensure};


pub(crate) const STOCK: u32 = 0;
pub(crate) const NATIVE: u32 = 1;
pub(crate) const STOP: u32 = 2;

const PE_SHIFT: usize = 0x10000;

/// `qword_BF0FEE8`: the 256 x 0x24 structured child made by `033126C0`.
pub(crate) static KEY_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CrendererInitKeyCell"));
/// `unk_BF0FEF0`: the CPU staging the transfer copies from.
pub(crate) static KEY_SOURCE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CrendererInitKeySource"));
pub(crate) const KEY_BYTES: u64 = 0x2400;
pub(crate) const KEY_COUNT: u32 = 256;
pub(crate) const KEY_STRIDE: u32 = 0x24;
/// `014C9990` a5, stored at object `+0x0E`.
pub(crate) const KEY_FLAGS: u16 = 0x108;
/// Engine selector a8, stored as `(sel & 0x3F) << 7` in object `+0x10`.
pub(crate) const KEY_SELECTOR: u32 = 0x2D;
/// `[ctx + 0x1E690]`: deferred renderer operations `0026A900` flushes first.
pub(crate) const CTX_PENDING: usize = 0x1E690;

#[allow(dead_code)]
pub(crate) static SITE_TRANSFER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CrendererInitTransferAnchor2"));
#[allow(dead_code)]
pub(crate) static SITE_RETIRE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CrendererInitRetireAnchor3"));

/// The stock copy records `0026A900(ctx, dst, src)` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TransferRecords {
    pub dst_kind: u32,
    pub dst_obj: usize,
    pub dst_offset: u64,
    pub dst_size: u64,
    pub src_kind: u32,
    pub src_ptr: usize,
    pub src_size: u64,
    pub src_extra: u64,
}

/// The engine object header fields the contract pins (`014C9990` layout).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KeyObject {
    pub count: u32,
    pub stride: u32,
    pub flags: u16,
    pub kind_word: u32,
    pub aux: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Admission {
    Stock,
    Native { aux: usize },
    Stop(&'static str),
}

/// Pure admission. `cell` is the live `0BF0FEE8` word, `source` the PE
/// address of `0BF0FEF0`, `native` whether prim_misc owns `obj+0x28`.
pub(crate) fn admit(
    cell: usize,
    source: usize,
    records: &TransferRecords,
    object: Option<&KeyObject>,
    pending: u32,
    native: impl FnOnce(usize) -> bool,
) -> Admission {
    if cell == 0 || records.dst_obj != cell {
        return Admission::Stock;
    }
    let Some(object) = object else {
        return Admission::Stop("CRenderer key buffer object unreadable");
    };
    if object.aux == 0 || !native(object.aux) {
        // Stock-owned buffer (prim_misc refused or not installed): stock DMA.
        return Admission::Stock;
    }
    let checks: [(bool, &'static str); 10] = [
        (records.dst_kind == 0, "destination record kind is not a buffer"),
        (records.dst_offset == 0, "destination offset differs from the stock transfer"),
        (records.dst_size == u64::MAX, "destination size differs from the stock transfer"),
        (records.src_kind == 1, "source record is not CPU memory"),
        (records.src_ptr == source, "source is not 0BF0FEF0"),
        (records.src_size == KEY_BYTES && records.src_extra == 0, "source size differs from 0x2400"),
        (object.count == KEY_COUNT && object.stride == KEY_STRIDE, "object geometry differs from 033126C0"),
        (object.flags == KEY_FLAGS, "object flags differ from 033126C0"),
        ((object.kind_word >> 7) & 0x3F == KEY_SELECTOR, "object selector differs from 033126C0"),
        (pending == 0, "deferred renderer operations pending at the native transfer"),
    ];
    for (ok, reason) in checks {
        if !ok {
            return Admission::Stop(reason);
        }
    }
    Admission::Native { aux: object.aux }
}

/// Last native transfer per (image, object): consumers wait on `point`
/// before reading the root and keep their own prim_misc lease.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KeyTransfer {
    pub obj: usize,
    pub point: owner::Point,
    pub generation: u64,
    pub transfers: u64,
}

static TRANSFERS: Mutex<Option<HashMap<usize, KeyTransfer>>> = Mutex::new(None);

/// The native key buffer and its last transfer for a reader.
pub(crate) fn key_transfer(image: usize) -> Option<KeyTransfer> {
    TRANSFERS.lock().ok()?.as_ref()?.get(&image).copied()
}

#[cfg(not(crenderer_init_fixture))]
fn key_buffer_range(
    descriptor: &crate::startup_prim_misc::Descriptor,
    generation: u64,
) -> Result<(ash::vk::Buffer, u64, u64)> {
    use crate::startup_prim_misc::Layout;
    ensure!(descriptor.generation == generation, "stale key buffer alias generation {} for transfer {generation}",
        descriptor.generation);
    ensure!(descriptor.layout == Layout::Structured && descriptor.element_stride == Some(KEY_STRIDE),
        "key buffer needs structured records with stride {KEY_STRIDE}");
    let buffer = descriptor.buffer.filter(|&b| b != ash::vk::Buffer::null()).context("key buffer lacks a native root")?;
    let end = descriptor.offset.checked_add(descriptor.range).context("key buffer alias range overflow")?;
    ensure!(descriptor.offset.checked_add(KEY_BYTES).is_some_and(|last| last <= end),
        "key buffer alias shorter than {KEY_BYTES:#x}");
    Ok((buffer, descriptor.offset, KEY_BYTES))
}

/// PS2208 reads 1BA19C0E through byte 35 of each record. The 06F6C49B
/// transfer publishes storage reads and owns its own lease until collection.
/// The returned lease pins the same generation through draw retirement.
#[cfg(not(crenderer_init_fixture))]
pub(crate) fn key_buffer_slice(
    image: usize,
    device: ash::vk::Device,
    obj: usize,
    aux: usize,
) -> Result<crate::startup_reader_draws::BufferSlice> {
    use crate::startup_reader_draws::BufferSlice;
    ensure!(image != 0 && obj != 0 && aux != 0, "missing key buffer publication");
    let receipt = key_transfer(image).context("missing key buffer transfer")?;
    ensure!(receipt.obj == obj && receipt.transfers != 0, "no completed submission for key object {obj:#x}");
    // The transfer registry, renderer and alias locks are all released while waiting.
    owner::quiesce(receipt.point)?;
    let (descriptor, lease) = crate::vk_device::with_startup_device(|_, _, current| {
        ensure!(current.handle() == device, "key buffer belongs to a different renderer");
        owner::retain_alias(image, aux)
    })?;
    let (buffer, offset, range) = key_buffer_range(&descriptor, receipt.generation)?;
    ensure!(key_transfer(image) == Some(receipt), "key buffer transfer changed or retired during acquisition");
    Ok(BufferSlice { buffer, offset, range, lease })
}

fn bridge(operation: &str, run: impl FnOnce() -> Result<u32>) -> u32 {
    match run() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("[arena] CRenderer key buffer {operation}: {error:#}");
            STOP
        }
    }
}

fn guest(image: usize, elf: usize) -> Result<usize> {
    image
        .checked_add(PE_SHIFT)
        .and_then(|n| n.checked_add(elf))
        .context("guest address overflow")
}

/// # Safety
/// `record` points at a readable 0x20-byte stock copy record.
unsafe fn read_records(dst: *const u8, src: *const u8) -> TransferRecords {
    unsafe {
        TransferRecords {
            dst_kind: dst.cast::<u32>().read_unaligned(),
            dst_obj: dst.add(8).cast::<usize>().read_unaligned(),
            dst_offset: dst.add(0x10).cast::<u64>().read_unaligned(),
            dst_size: dst.add(0x18).cast::<u64>().read_unaligned(),
            src_kind: src.cast::<u32>().read_unaligned(),
            src_ptr: src.add(8).cast::<usize>().read_unaligned(),
            src_size: src.add(0x10).cast::<u64>().read_unaligned(),
            src_extra: src.add(0x18).cast::<u64>().read_unaligned(),
        }
    }
}

/// # Safety
/// `obj` is the live `014C9990` object published in `0BF0FEE8`.
unsafe fn read_object(obj: usize) -> Option<KeyObject> {
    if obj == 0 || obj & 7 != 0 {
        return None;
    }
    let p = obj as *const u8;
    unsafe {
        Some(KeyObject {
            count: p.add(8).cast::<u32>().read(),
            stride: u32::from(p.add(0xC).cast::<u16>().read() & 0xFFF),
            flags: p.add(0xE).cast::<u16>().read(),
            kind_word: u32::from(p.add(0x10).cast::<u16>().read()),
            aux: p.add(0x28).cast::<usize>().read(),
        })
    }
}

#[cfg(not(crenderer_init_fixture))]
mod owner {
    use super::*;
    use crate::stream_upload::with_eager_texture_upload;
    use crate::startup_prim_misc as misc;
    use crate::stream_upload::{AccessScope, BufferTarget, DestinationOwner, UploadCopy, UploadPoint, UploadQueue};
    use ash::vk;
    use std::sync::Arc;

    pub(crate) type Point = UploadPoint;

    /// Barrier scopes of the transfer. `before` orders it after earlier reads
    /// (and copies) of the root on the queue; `after` publishes it to storage
    /// reads and transfers. Host writes of the prim_misc bind are made available
    /// by the queue submission itself.
    pub(crate) const BEFORE: AccessScope = AccessScope {
        stages: vk::PipelineStageFlags2::ALL_COMMANDS,
        access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::SHADER_STORAGE_READ.as_raw() | vk::AccessFlags2::TRANSFER_READ.as_raw(),
        ),
    };
    pub(crate) const AFTER: AccessScope = AccessScope {
        stages: vk::PipelineStageFlags2::ALL_COMMANDS,
        access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::SHADER_STORAGE_READ.as_raw() | vk::AccessFlags2::TRANSFER_READ.as_raw(),
        ),
    };

    /// Record and submit one transfer of `bytes` into `buffer[offset..]`.
    /// `owner` keeps the destination alive until the copy is collected.
    ///
    /// # Safety
    /// `uploads` is the queue of the device that created `buffer`, which is a
    /// live TRANSFER_DST buffer of at least `offset + bytes.len()` bytes.
    pub(crate) unsafe fn submit_transfer(
        uploads: &mut UploadQueue,
        buffer: vk::Buffer,
        capacity: u64,
        offset: u64,
        bytes: &[u8],
        owner: DestinationOwner,
    ) -> Result<UploadPoint> {
        ensure!(
            offset.checked_add(bytes.len() as u64).is_some_and(|end| end <= capacity),
            "transfer exceeds the native root"
        );
        uploads.collect()?;
        let lease = uploads.arena().reserve(bytes.len(), 4)?.fill(bytes)?;
        let mut batch = vec![UploadCopy::Buffer(
            lease,
            BufferTarget { buffer, capacity, offset, before: BEFORE, after: AFTER, owner },
        )];
        Ok(unsafe { uploads.submit(&mut batch) }?)
    }

    /// An independent prim_misc lease for each transfer or draw.
    struct MiscLease {
        image: usize,
        aux: usize,
    }
    impl Drop for MiscLease {
        fn drop(&mut self) {
            let _ = misc::with_owner(self.image, |owner| owner.release(self.aux));
        }
    }

    pub(super) fn is_native(image: usize, aux: usize) -> bool {
        misc::live_descriptor(image, aux).ok().flatten().is_some()
    }

    pub(super) fn retain_alias(image: usize, aux: usize) -> Result<(misc::Descriptor, DestinationOwner)> {
        let descriptor = misc::with_owner(image, |owner| owner.retain(aux))?
            .context("prim_misc owner vanished")?;
        Ok((descriptor, Arc::new(MiscLease { image, aux })))
    }

    pub(super) fn transfer(image: usize, obj: usize, aux: usize, bytes: &[u8]) -> Result<KeyTransfer> {
        // Lock order: renderer pool (upload queue), then the prim_misc owner.
        with_eager_texture_upload(|_, _, _, _, uploads| {
            let (descriptor, lease) = retain_alias(image, aux)?;
            ensure!(descriptor.layout == misc::Layout::Structured, "key buffer alias is not structured");
            let buffer = descriptor.buffer.context("key buffer alias without a root")?;
            let capacity = descriptor
                .offset
                .checked_add(descriptor.range)
                .context("key buffer alias range overflow")?;
            ensure!(descriptor.range >= KEY_BYTES, "key buffer alias shorter than 0x2400");
            // SAFETY: the root is the prim_misc STORAGE|TRANSFER_DST buffer
            // created on this renderer device; the lease pins it.
            let point = unsafe { submit_transfer(uploads, buffer, capacity, descriptor.offset, bytes, lease) }?;
            Ok(KeyTransfer { obj, point, generation: descriptor.generation, transfers: 0 })
        })
    }

    /// Wait (bounded) for the last transfer and drop its lease.
    pub(super) fn quiesce(point: Point) -> Result<()> {
        crate::startup_watchdog::poll_phase("key buffer transfer", || {
            let done = with_eager_texture_upload(|_, _, _, _, uploads| {
                uploads.collect()?;
                Ok(uploads.is_complete(point))
            })?;
            Ok(done.then_some(()))
        })
    }
}

/// Fixture owner (x64 thunk fixture): the admission, guest reads and status
/// protocol are the real ones; the prim_misc registry and the renderer upload
/// queue are replaced by a test-set native auxiliary and a byte capture.
#[cfg(crenderer_init_fixture)]
pub(crate) mod owner {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    pub(crate) type Point = u64;
    pub(crate) static NATIVE_AUX: AtomicUsize = AtomicUsize::new(0);
    pub(crate) static CAPTURE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
    pub(crate) static QUIESCED: AtomicUsize = AtomicUsize::new(0);

    pub(super) fn is_native(_image: usize, aux: usize) -> bool {
        aux != 0 && NATIVE_AUX.load(Ordering::SeqCst) == aux
    }
    pub(super) fn transfer(_image: usize, obj: usize, _aux: usize, bytes: &[u8]) -> Result<KeyTransfer> {
        let mut capture = CAPTURE.lock().ok().context("fixture capture poisoned")?;
        capture.clear();
        capture.extend_from_slice(bytes);
        Ok(KeyTransfer { obj, point: bytes.len() as u64, generation: 1, transfers: 0 })
    }
    pub(super) fn quiesce(point: Point) -> Result<()> {
        QUIESCED.store(point as usize, Ordering::SeqCst);
        Ok(())
    }
}

/// A native job with no console context has no deferred console queue.
/// A live queue still has to be empty before a native copy can replace DMA.
///
/// # Safety
/// Nonzero ctx must point to the live renderer TLS context.
unsafe fn pending_operations(ctx: usize) -> u32 {
    if ctx == 0 {
        return 0;
    }
    unsafe { ((ctx + CTX_PENDING) as *const u32).read() }
}

/// Cut at `06F6C49B call 0026A900` (RDI = ctx, RSI = dst record, RDX = src
/// record, as the stock call). The bridge gets (image, ctx, dst, src).
///
/// # Safety
/// The stock registers at the checked cut; both records are on the caller's
/// stack and `ctx` is the renderer TLS context or zero on a native job.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_crenderer_key_transfer(
    image: usize,
    ctx: usize,
    dst: *const u8,
    src: *const u8,
) -> u32 {
    bridge("transfer", || {
        ensure!(image != 0 && !dst.is_null() && !src.is_null(), "bad transfer arguments");
        // SAFETY: checked cut; the records are the stock stack records.
        let records = unsafe { read_records(dst, src) };
        let cell = unsafe { (guest(image, (*KEY_CELL))? as *const usize).read() };
        let object = if cell != 0 && records.dst_obj == cell { unsafe { read_object(cell) } } else { None };
        let pending = unsafe { pending_operations(ctx) };
        let admission = admit(cell, guest(image, (*KEY_SOURCE))?, &records, object.as_ref(), pending, |aux| {
            owner::is_native(image, aux)
        });
        if crate::startup_witness_trace::enabled() {
            let outcome = match &admission {
                Admission::Stock => "stock".to_string(),
                Admission::Stop(reason) => format!("stop:{reason}"),
                Admission::Native { .. } => "native".to_string(),
            };
            let trigger = unsafe { (guest(image, sv_core::sym!("CrendererInitKeyTrigger"))? as *const u8).read() };
            if crate::startup_witness_trace::first(
                "crenderer_key_transfer",
                crate::startup_witness_trace::key_of(&format!("{trigger}:{pending}:{outcome}")),
            ) {
                crate::startup_witness_trace::emit("g8", sv_core::sym!("CrendererInitTransferAnchor2") as u32, "crenderer_key_upload", format_args!(
                    "trigger={trigger:#x} ctx={ctx:#x} ctx_pending={pending:#x} cell={cell:#x} dst_obj={:#x} src_ptr={:#x} aux={:#x} outcome={outcome}",
                    records.dst_obj, records.src_ptr, object.as_ref().map_or(0, |o| o.aux)));
            }
        }
        match admission {
            Admission::Stock => Ok(STOCK),
            Admission::Stop(reason) => bail!("{reason}"),
            Admission::Native { aux } => {
                // Snapshot at the stock memcpy point (0026A900 copies the
                // source into the command buffer before recording the DMA).
                let bytes = unsafe { std::slice::from_raw_parts(records.src_ptr as *const u8, KEY_BYTES as usize) };
                let mut done = owner::transfer(image, cell, aux, bytes)?;
                let mut all = TRANSFERS.lock().ok().context("key transfer registry poisoned")?;
                let map = all.get_or_insert_with(HashMap::new);
                done.transfers = map.get(&image).filter(|t| t.obj == cell).map_or(0, |t| t.transfers) + 1;
                map.insert(image, done);
                drop(all);
                static FIRST_TRANSFER: std::sync::Once = std::sync::Once::new();
                FIRST_TRANSFER.call_once(|| {
                    eprintln!(
                        "[arena] CRenderer native key transfer submitted image={image:#x} ctx={ctx:#x} cell={cell:#x} bytes={KEY_BYTES:#x} generation={}",
                        done.generation
                    );
                });
                Ok(NATIVE)
            }
        }
    })
}

/// Cut at `064DB8C8 mov rdi, [0BF0FEE8]` in the CRenderer shutdown
/// `064DAA70`, before `00C95770` destroys the object (whose destructor
/// `002F2630` reaches the prim_misc retire cut). Waits for the last native
/// transfer so its lease is dropped first. 0 continue stock, 2 stop.
///
/// # Safety
/// Called on the title thread at the checked shutdown window.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_crenderer_key_retire(image: usize) -> u32 {
    bridge("retire", || {
        let last = {
            let mut all = TRANSFERS.lock().ok().context("key transfer registry poisoned")?;
            all.as_mut().and_then(|map| map.remove(&image))
        };
        if let Some(last) = last {
            owner::quiesce(last.point)?;
        }
        Ok(STOCK)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn records(obj: usize, src: usize) -> TransferRecords {
        TransferRecords {
            dst_kind: 0,
            dst_obj: obj,
            dst_offset: 0,
            dst_size: u64::MAX,
            src_kind: 1,
            src_ptr: src,
            src_size: KEY_BYTES,
            src_extra: 0,
        }
    }

    fn object() -> KeyObject {
        KeyObject { count: 256, stride: 0x24, flags: 0x108, kind_word: (0x2D << 7) | 1, aux: 0x5040 }
    }

    #[test]
    fn key_transfer_distinguishes_absent_and_live_console_queues() {
        let (cell, src) = (0x5000, 0x9000);
        let mut context = vec![0u32; CTX_PENDING / 4 + 1];
        let transfer = |ctx, native| {
            let pending = unsafe { pending_operations(ctx) };
            admit(cell, src, &records(cell, src), Some(&object()), pending, |_| native)
        };
        let expected = Admission::Native { aux: 0x5040 };
        assert_eq!(transfer(0, true), expected);
        assert_eq!(transfer(0, false), Admission::Stock);
        assert_eq!(transfer(context.as_ptr().expose_provenance(), true), expected);
        context[CTX_PENDING / 4] = 3;
        let ctx = context.as_ptr().expose_provenance();
        assert_eq!(unsafe { pending_operations(ctx) }, 3);
        assert!(matches!(transfer(ctx, true), Admission::Stop(_)));
        assert_eq!(transfer(ctx, false), Admission::Stock);
    }

    #[test]
    fn admits_only_the_stock_transfer_shape() {
        let (cell, src) = (0x5000, 0x9000);
        let r = records(cell, src);
        assert_eq!(admit(cell, src, &r, Some(&object()), 0, |_| true), Admission::Native { aux: 0x5040 });
        // Other destinations and stock-owned buffers replay stock.
        assert_eq!(admit(cell, src, &records(0x6000, src), Some(&object()), 0, |_| true), Admission::Stock);
        assert_eq!(admit(0, src, &r, None, 0, |_| true), Admission::Stock);
        assert_eq!(admit(cell, src, &r, Some(&object()), 0, |_| false), Admission::Stock);
        // A native buffer with any deviation is a focused stop, never stock DMA.
        let mut bad = r;
        bad.src_size = 0x2000;
        assert!(matches!(admit(cell, src, &bad, Some(&object()), 0, |_| true), Admission::Stop(_)));
        bad = r;
        bad.src_ptr = src + 0x10;
        assert!(matches!(admit(cell, src, &bad, Some(&object()), 0, |_| true), Admission::Stop(_)));
        bad = r;
        bad.dst_offset = 0x10;
        assert!(matches!(admit(cell, src, &bad, Some(&object()), 0, |_| true), Admission::Stop(_)));
        let mut o = object();
        o.kind_word = 0x2C << 7;
        assert!(matches!(admit(cell, src, &r, Some(&o), 0, |_| true), Admission::Stop(_)));
        o = object();
        o.count = 128;
        assert!(matches!(admit(cell, src, &r, Some(&o), 0, |_| true), Admission::Stop(_)));
        assert!(matches!(admit(cell, src, &r, Some(&object()), 3, |_| true), Admission::Stop(_)));
        assert!(matches!(admit(cell, src, &r, None, 0, |_| true), Admission::Stop(_)));
    }

    #[test]
    fn contract_matches_the_stock_constants() {
        assert_eq!(u64::from(KEY_COUNT * KEY_STRIDE), KEY_BYTES);
        assert_eq!((KEY_SELECTOR << 7) & 0x1F00, 0x1600, "selector 0x2D is the structured lane");
        assert_eq!(KEY_FLAGS & 8, 8, "embedded auxiliary view");
    }

    #[cfg(not(crenderer_init_fixture))]
    fn key_alias() -> crate::startup_prim_misc::Descriptor {
        use crate::startup_prim_misc::{Descriptor, Layout};
        use ash::vk::{Buffer, Handle};
        Descriptor {
            buffer: Some(Buffer::from_raw(1)),
            offset: 0x100,
            range: KEY_BYTES,
            layout: Layout::Structured,
            element_stride: Some(KEY_STRIDE),
            format: None,
            generation: 4453,
        }
    }

    #[cfg(not(crenderer_init_fixture))]
    #[test]
    fn key_buffer_slice_preserves_alias_offset_and_only_exposes_uploaded_bytes() -> Result<()> {
        let mut alias = key_alias();
        let expected = (alias.buffer.unwrap(), 0x100, KEY_BYTES);
        assert_eq!(key_buffer_range(&alias, 4453)?, expected);
        alias.range += 0x1000;
        assert_eq!(key_buffer_range(&alias, 4453)?, expected);
        alias.range = KEY_BYTES - 1;
        assert!(key_buffer_range(&alias, 4453).is_err());
        alias.range = KEY_BYTES;
        alias.offset = u64::MAX - KEY_BYTES + 1;
        assert!(key_buffer_range(&alias, 4453).is_err());
        alias.offset = 1;
        alias.range = u64::MAX;
        assert!(key_buffer_range(&alias, 4453).is_err());
        Ok(())
    }

    #[cfg(not(crenderer_init_fixture))]
    #[test]
    fn key_buffer_slice_rejects_stale_unbound_or_incompatible_aliases() {
        use crate::startup_prim_misc::{Descriptor, Layout};
        let alias = key_alias();
        assert!(key_buffer_range(&alias, 4452).is_err());
        for bad in [
            Descriptor { buffer: None, ..alias },
            Descriptor { buffer: Some(ash::vk::Buffer::null()), ..alias },
            Descriptor { layout: Layout::Raw, ..alias },
            Descriptor { element_stride: None, ..alias },
            Descriptor { element_stride: Some(32), ..alias },
        ] {
            assert!(key_buffer_range(&bad, alias.generation).is_err());
        }
    }

    #[test]
    #[ignore = "requires NVIDIA GeForce RTX 5080 with Vulkan 1.3"]
    fn transfers_engine_bytes_into_a_storage_root() -> Result<()> {
        use crate::stream_upload::{DestinationOwner, UploadLimits, UploadQueue};
        use ash::vk;
        use std::sync::Arc;
        use std::time::{Duration, Instant};
        let loader = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = unsafe { loader.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)? };
        let result = (|| unsafe {
            let physical = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find(|&p| {
                    instance
                        .get_physical_device_properties(p)
                        .device_name_as_c_str()
                        .is_ok_and(|name| name.to_string_lossy().contains("RTX 5080"))
                })
                .context("RTX 5080 not found")?;
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .context("no graphics queue")? as u32;
            let queue_info = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
            let mut f12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
            let mut f13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queue_info).push_next(&mut f12).push_next(&mut f13),
                None,
            )?;
            let result = (|| {
                let mut uploads = UploadQueue::new(
                    &instance,
                    physical,
                    &device,
                    device.get_device_queue(family, 0),
                    family,
                    UploadLimits { bytes: 65536, leases: 8, batches: 2, copies_per_batch: 2 },
                )?;
                // The prim_misc root shape: HOST_VISIBLE STORAGE|TRANSFER_SRC|TRANSFER_DST.
                let memory = instance.get_physical_device_memory_properties(physical);
                let buffer = device.create_buffer(
                    &vk::BufferCreateInfo::default().size(KEY_BYTES).usage(
                        vk::BufferUsageFlags::STORAGE_BUFFER
                            | vk::BufferUsageFlags::TRANSFER_SRC
                            | vk::BufferUsageFlags::TRANSFER_DST,
                    ),
                    None,
                )?;
                let req = device.get_buffer_memory_requirements(buffer);
                let wanted = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
                let index = (0..memory.memory_type_count)
                    .find(|&i| {
                        req.memory_type_bits & (1 << i) != 0
                            && memory.memory_types[i as usize].property_flags.contains(wanted)
                    })
                    .context("no host-visible coherent memory")?;
                let backing = device.allocate_memory(
                    &vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index),
                    None,
                )?;
                device.bind_buffer_memory(buffer, backing, 0)?;
                let mapped = device.map_memory(backing, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty())?.cast::<u8>();
                std::ptr::write_bytes(mapped, 0xCD, KEY_BYTES as usize);
                let owner: DestinationOwner = Arc::new(());
                let mut seeded = vec![0u8; KEY_BYTES as usize];
                let checked = (|| -> Result<()> {
                    for frame in 0..3u8 {
                        for (i, b) in seeded.iter_mut().enumerate() {
                            *b = (i as u8).wrapping_mul(7).wrapping_add(frame.wrapping_mul(31));
                        }
                        let point = owner::submit_transfer(&mut uploads, buffer, KEY_BYTES, 0, &seeded, owner.clone())?;
                        let deadline = Instant::now() + Duration::from_secs(5);
                        loop {
                            uploads.collect()?;
                            if uploads.is_complete(point) {
                                break;
                            }
                            ensure!(Instant::now() < deadline, "transfer timeout");
                            std::thread::sleep(Duration::from_millis(1));
                        }
                        let got = std::slice::from_raw_parts(mapped, KEY_BYTES as usize);
                        ensure!(got == &seeded[..], "frame {frame}: GPU transfer result differs from the engine bytes");
                        eprintln!("frame {frame}: 0x2400 engine bytes transferred and read back on the GPU root");
                    }
                    // Out-of-range transfers are refused before any submission.
                    ensure!(owner::submit_transfer(&mut uploads, buffer, KEY_BYTES, 4, &seeded, owner.clone()).is_err());
                    Ok(())
                })();
                drop(uploads);
                device.device_wait_idle()?;
                device.unmap_memory(backing);
                device.destroy_buffer(buffer, None);
                device.free_memory(backing, None);
                checked?;
                device.device_wait_idle()?;
                Ok(())
            })();
            device.device_wait_idle()?;
            device.destroy_device(None);
            result
        })();
        unsafe { instance.destroy_instance(None) };
        result
    }
}
