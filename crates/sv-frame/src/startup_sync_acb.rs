//! ACB stream handlers of the native sync owner (round 23, p3). Child module of
//! `startup_sync_owner`: it shares the frame accessors, the phantom packet pool,
//! the label board and the worker logs, so an ACB context keeps ONE ordered log
//! of barriers, labels and claimed compute dispatches.
//!
//! Every handler is inert (status 0, stock replay) until `acb_native()`.
//! Once native, an ACB packet that has no native counterpart is refused
//! (focused UD2 with the site named) instead of being dropped silently.
//!
//! Lock audit: `dispatch_entry` calls the resolver BEFORE taking the owner
//! lock (the resolver may allocate descriptors/staging and takes only its own
//! locks; it must never call back into the sync owner). The owner lock (STATE)
//! is then held for logging or for the primary recording call, in the same
//! order p9 established: STATE -> recorder (reader-choke RECORDER mutex, worker
//! TLS). `flush_worker_logs` replays prepared passes under STATE and takes no
//! other owner lock. No path takes recorder -> STATE.

use super::*;
use crate::startup_acb_stream::{
    self as stream, AcbDispatchDesc, DESC_BYTES, PipelineTables, CTX_ACB, CTX_COMPUTE_ENABLE,
    TABLE_A_QWORD, TABLE_B_DWORD, TABLE_C_QWORD,
};

/// Pipeline table length. INFERENCE: table C (0B6F59C0) is followed directly by
/// table A (0B6F5A50), so a qword table indexed by the pipeline index holds at
/// most 0x90 / 8 entries.
pub const PIPELINE_TABLE_LEN: u32 = 18;
/// Prepared passes parked in worker logs (a flush-less worker is a bug).
pub const MAX_PREPARED: usize = 2048;
const PE_BIAS: usize = 0x10000;

unsafe fn read_tables(image: *const u8, pipeline: u32) -> Result<PipelineTables> {
    ensure!(
        pipeline < PIPELINE_TABLE_LEN,
        "scheduled dispatch pipeline index {pipeline} outside the {PIPELINE_TABLE_LEN}-entry engine table"
    );
    let at = |va: u32, stride: usize| unsafe { image.add(PE_BIAS + va as usize + stride * pipeline as usize) };
    Ok(PipelineTables {
        a: unsafe { at(TABLE_A_QWORD, 8).cast::<u64>().read_unaligned() },
        b: unsafe { at(TABLE_B_DWORD, 4).cast::<u32>().read_unaligned() },
        c: unsafe { at(TABLE_C_QWORD, 8).cast::<u64>().read_unaligned() },
    })
}

/// Stock retires the description on every path (0634E739).
unsafe fn retire(desc: u64) {
    let (qword, dword) = stream::retire_pattern();
    unsafe {
        ((desc + 8) as *mut u64).write_unaligned(qword);
        ((desc + 0x10) as *mut u32).write_unaligned(dword);
    }
}

/// Entry hook of `0634E710` (ACB dispatch encoder). Status 0: replay stock;
/// 1: native (the thunk returns to the caller; the encoder is void); else UD2.
///
/// # Safety
/// `image` is the mapped title image, `spill` the thunk's saved register frame
/// (`rdi` = engine context, `rsi` = description).
pub(super) unsafe fn dispatch_entry(
    image: *const u8,
    spill: *mut u64,
    site: u32,
    recorder: &mut dyn SyncRecorder,
) -> Result<u32> {
    ensure!(!image.is_null() && !spill.is_null(), "missing ACB dispatch frame");
    if !unsafe { native_labels(image) } || !acb_native() {
        return Ok(0);
    }
    let f = Frame { spill, stack_bias: 0 };
    let (ctx, desc_ptr) = unsafe { (f.rdi(), f.rsi()) };
    ensure!(ctx != 0 && desc_ptr != 0, "ACB dispatch encoder without context or description");
    let mut raw = [0u8; DESC_BYTES];
    // SAFETY: the engine passes a live description of at least DESC_BYTES.
    unsafe { std::ptr::copy_nonoverlapping(desc_ptr as *const u8, raw.as_mut_ptr(), DESC_BYTES) };
    let desc = AcbDispatchDesc::decode(&raw);
    let enabled = unsafe { ((ctx as usize + CTX_COMPUTE_ENABLE) as *const u32).read_unaligned() } & 1 != 0;
    if desc.active == 0 || !enabled {
        // 0634E733 early return / gated emission: no packet, description retired.
        unsafe { retire(desc_ptr) };
        return with_state(|s| {
            s.acb_stats.dispatches_noop += 1;
            Ok(1)
        });
    }
    desc.validate()?;
    let tables = unsafe { read_tables(image, desc.pipeline) }?;
    let resolver = stream::resolver().context("no ACB dispatch resolver registered")?;
    let mut prepared = unsafe { resolver.claim(image, ctx, &desc, &tables) }?.ok_or_else(|| {
        anyhow::anyhow!(
            "ACB dispatch resolver declined pipeline {} items {}..{} at ELF {site:#010x}; the console \
             encoder cannot be replayed once the ACB stream is native",
            desc.pipeline,
            desc.first,
            desc.end
        )
    })?;
    let label = prepared.describe();
    with_state(|state| {
        if state.seen.insert((K_ACB_DISPATCH_ENTRY, desc.pipeline)) {
            eprintln!(
                "SkylineVice sync owner: first native ACB dispatch pipeline {} ({label}) items {}",
                desc.pipeline,
                desc.items().unwrap_or(0)
            );
        }
        match route(recorder, "AcbDispatch", site, ctx + CTX_ACB as u64)? {
            Route::Primary => ensure!(recorder.dispatch(&mut *prepared)?, "ACB dispatch not recorded"),
            Route::Worker(buffer) => {
                ensure!(
                    state.prepared.len() < MAX_PREPARED,
                    "more than {MAX_PREPARED} ACB dispatches parked without a primary flush"
                );
                state.next_token += 1;
                let token = state.next_token;
                state.logs.push(buffer, LoggedOp::Dispatch(token))?;
                state.prepared.insert(token, prepared);
            }
        }
        state.acb_stats.dispatches_claimed += 1;
        Ok(())
    })?;
    unsafe { retire(desc_ptr) };
    Ok(1)
}

/// Raw ACB packet calls other than the encoder entry: WriteData, Jump,
/// SubmitAcb and the refusals for the encoders without a native producer.
pub(super) fn stream_call(
    state: &mut SyncState,
    f: &Frame,
    kind: u32,
    site: u32,
    recorder: &mut dyn SyncRecorder,
) -> Result<u32> {
    if !acb_native() {
        return Ok(0);
    }
    let phantom = |state: &mut SyncState, packet| state.pool.alloc(packet);
    match kind {
        K_ACB_DISPATCH_RAW => return stream::refuse_raw("AcbDispatchIndirect", site),
        K_ACB_COND_EXEC => return stream::refuse_raw("AcbCondExec", site),
        K_ACB_WRITE_DATA => {
            // (buf, dst, cachePolicy, address, data*, numDwords | stack: increment, writeConfirm)
            let dst = unsafe { f.rsi() } as u8;
            let address = unsafe { f.rcx() };
            let data = unsafe { f.r8() };
            let dwords = stream::check_write_data(dst, address, unsafe { f.r9() } as u32)?;
            ensure!(data >= 0x1_0000 && data % 4 == 0, "AcbWriteData source {data:#x} is not guest memory");
            // The packet copies the dwords at encode time: snapshot them now.
            let value = if dwords == 1 {
                LabelValue::U32(unsafe { (data as *const u32).read_unaligned() })
            } else {
                LabelValue::U64(unsafe { (data as *const u64).read_unaligned() })
            };
            let route = route(recorder, "AcbWriteData", site, unsafe { f.rdi() })?;
            let (id, pointer) = phantom(state, Packet::Event);
            match &route {
                Route::Primary => state.board.upsert(id, address, value),
                Route::Worker(buffer) => {
                    state.logs.push(*buffer, LoggedOp::Label { packet: id, address, value })?;
                    state.pool.set_log(pointer as u64, *buffer);
                }
            }
            state.acb_stats.write_data += 1;
            unsafe { f.set_rax(pointer as u64) };
        }
        K_ACB_JUMP => {
            // (buf, cachePolicy, target, sizeInDwords): the native recording has
            // no ring to chain; the returned packet pointer stays patchable.
            let (_, pointer) = phantom(state, Packet::Stall);
            state.acb_stats.jumps += 1;
            unsafe { f.set_rax(pointer as u64) };
        }
        K_ACB_SUBMIT => {
            // (queue, packet*): the logged contexts are replayed into the primary
            // recording at its submit (flush_worker_logs), not here.
            state.acb_stats.submits += 1;
            unsafe { f.set_rax(0) };
        }
        other => bail!("unknown ACB stream kind {other}"),
    }
    Ok(1)
}

/// Counters of the ACB stream owner (diagnostics, tests).
pub fn stats() -> stream::StreamStats {
    with_state(|s| Ok(s.acb_stats)).unwrap_or_default()
}
