//! Native consumer of the four CPU-side ped workspace queues at ELF 00267740.
use anyhow::{ensure, Context, Result};
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use sv_core::{startup_guard_log::effect_bridge_result, sym};
use sv_prim::startup_reader_chokes as chokes;
use sv_prim::startup_reader_draws::copy_transfer::{buffer_root, record_cpu_buffer_copy};

#[path = "skin_workspace_rows.rs"]
mod skin_workspace_rows;
pub(crate) use skin_workspace_rows::skin_row;

#[derive(Clone, Copy)]
struct Queue {
    lock: usize,
    buffer: usize,
    count: usize,
    list: usize,
    stride: usize,
    bytes: usize,
}

macro_rules! queue {
    ($lock:literal, $buffer:literal, $count:literal, $list:literal, $stride:expr, $bytes:expr) => {
        Queue {
            lock: sym!($lock) + 0x10000,
            buffer: sym!($buffer) + 0x10000,
            count: sym!($count) + 0x10000,
            list: sym!($list) + 0x10000,
            stride: $stride,
            bytes: $bytes,
        }
    };
}

fn retail_queues() -> [Queue; 4] {
    [
        queue!(
            "SkinWorkspace1Lock",
            "SkinWorkspace1Buffer",
            "SkinWorkspace1Count",
            "SkinWorkspace1List",
            0xf10,
            skin_workspace_rows::ROW_BYTES
        ),
        queue!(
            "SkinWorkspace2Lock",
            "SkinWorkspace2Buffer",
            "SkinWorkspace2Count",
            "SkinWorkspace2List",
            0xfe0,
            0xfd0
        ),
        queue!(
            "SkinWorkspace3Lock",
            "SkinWorkspace3Buffer",
            "SkinWorkspace3Count",
            "SkinWorkspace3List",
            0x98,
            0x88
        ),
        queue!(
            "SkinWorkspace4Lock",
            "SkinWorkspace4Buffer",
            "SkinWorkspace4Count",
            "SkinWorkspace4List",
            0x58,
            0x44
        ),
    ]
}

unsafe fn read<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

struct Unlock<'a>(&'a AtomicU8);
impl Drop for Unlock<'_> {
    fn drop(&mut self) {
        self.0.store(0, Ordering::Release);
    }
}

#[derive(Debug, PartialEq, Eq)]
struct CopyRequest {
    offset: u64,
    source: usize,
    size: usize,
}

unsafe fn release_record(p: usize) {
    if p == 0 {
        return;
    }
    // Stock lock dec [+8], then only on zero: virtual +10 and lock dec
    // [+C]. The second virtual is read again after the first callback.
    let last =
        |at| unsafe { AtomicU32::from_ptr(at as *mut u32) }.fetch_sub(1, Ordering::SeqCst) == 1;
    let call = |slot| unsafe {
        let vt = read::<usize>(p);
        let f = read::<unsafe extern "sysv64" fn(usize)>(vt + slot);
        f(p);
    };
    if last(p + 8) {
        call(0x10);
        if last(p + 0xc) {
            call(0x18);
        }
    }
}

/// The byte lock owns the count, list and all referenced records for this walk.
unsafe fn flush<Root>(
    image: usize,
    queues: &[Queue],
    mut root: impl FnMut(usize) -> Result<Option<(Root, u64)>>,
    mut copy: impl FnMut(&Root, &[CopyRequest]) -> Result<()>,
) -> Result<()> {
    for (index, q) in queues.iter().enumerate() {
        let lock = unsafe { AtomicU8::from_ptr((image + q.lock) as *mut u8) };
        if lock
            .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            continue;
        }
        let _unlock = Unlock(lock);
        let result = (|| unsafe {
            let count = read::<u32>(image + q.count) as usize;
            if count == 0 {
                return Ok(());
            }
            let object = read::<usize>(image + q.buffer);
            ensure!(object != 0, "null buffer with {count} records");
            let (backing, capacity) = root(object)?.with_context(|| {
                format!(
                    "no native root: object={object:#x} u16[+0x12]={:#06x}",
                    read::<u16>(object + 0x12)
                )
            })?;
            let list = read::<usize>(image + q.list);
            ensure!(list != 0, "null record pointer");
            list.checked_add(
                count
                    .checked_mul(q.stride)
                    .context("record span overflow")?,
            )
            .context("record address overflow")?;
            let mut requests = Vec::new();
            requests.try_reserve_exact(count)?;
            for i in 0..count {
                let record = list + i * q.stride;
                let offset_pointer = read::<usize>(record);
                ensure!(offset_pointer != 0, "null offset pointer in record {i}");
                let offset = u64::from(read::<u32>(offset_pointer));
                ensure!(offset.checked_add(q.bytes as u64).is_some_and(|end| end <= capacity),
                    "record {i} copy offset={offset:#x} size={:#x} outside native root size={capacity:#x}", q.bytes);
                requests.push(CopyRequest {
                    offset,
                    source: record + 0x10,
                    size: q.bytes,
                });
            }
            // Stage every payload into owned memory before releasing any guest
            // record references: a release callback may free the source bytes.
            copy(&backing, &requests)?;
            for i in 0..count {
                release_record(read::<usize>(list + i * q.stride + 8));
            }
            ((image + q.count) as *mut u32).write_unaligned(0);
            Ok::<_, anyhow::Error>(())
        })();
        result.with_context(|| format!("queue {}", index + 1))?;
    }
    Ok(())
}

/// Called only by the null-legacy arm of the entry detour. Returns 1 on
/// completion, 0 after a synchronous refusal diagnostic (thunk traps).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_flush_skin_workspace_uploads(image: usize) -> u32 {
    effect_bridge_result("ped skin workspace flush ELF 00267740", || unsafe {
        ensure!(image != 0, "null title image");
        flush(
            image,
            &retail_queues(),
            |object| {
                Ok(buffer_root(image, object)?.map(|root| {
                    let capacity = root.size;
                    (root, capacity)
                }))
            },
            |root, copies| {
                // startup_output.rs:4562-4563 and startup_reader_deferred.rs:335-337:
                // native render scopes open/close in one exclusive WORKER_CONTEXT
                // borrow, never across a guest continuation. This guest entry therefore
                // records outside rendering; dynamic_rendering is a capability flag.
                chokes::with_recording(image, &mut |rec| {
                    for copy in copies {
                        let bytes = std::slice::from_raw_parts(copy.source as *const u8, copy.size);
                        record_cpu_buffer_copy(image, root, copy.offset, bytes, rec)?;
                        // Only queue one has the F00h payload. All queues can
                        // invalidate previous selections on overlapping writes.
                        skin_workspace_rows::recorded(image, root, copy.offset, bytes);
                    }
                    Ok(())
                })
            },
        )
    })
    .map_or(0, |()| 1)
}

#[cfg(test)]
#[path = "startup_skin_flush_tests.rs"]
mod tests;
