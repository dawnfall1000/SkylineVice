//! Native thread render state block (design `docs/design/renderer-thread-state.md`).
//!
//! One zeroed block per guest render thread with the title's layout for the engine-state fields
//! of the renderer context (class `engine` in `docs/engine/renderer-boundary/fields.tsv`): slot
//! tables, dirty words, linked pass, declaration, streams, state ids, targets, viewport, scissor,
//! user-data dwords. Game-core code above the console frontier (render proxies, model drivers,
//! material binds, state helpers) stores into it unchanged; the native draw, dispatch and publish
//! owners read it.
//!
//! No console state is initialised: the DCB/ACB sub-objects, command backing, segment records,
//! descriptor arrays and deferred-operation records stay zero, so title code that encodes console
//! commands faults at its first packet write instead of running.
//!
//! The block is installed at `[fs:0]-0x28` only inside a [`Scope`]; outside it the slot is null as
//! before.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::{Result, ensure};

/// Size and alignment of the title's context object (`03B2A59D`: `edi=0x49100, esi=0x100`).
pub const BLOCK_BYTES: usize = 0x49100;
pub const BLOCK_ALIGN: usize = 0x100;
/// `[fs:0]-0x28`: the thread's renderer context slot.
pub const TLS_CONTEXT: usize = 0x28;
const PE_BIAS: usize = 0x10000;

// Engine-state fields the constructors set (context map section 2.2, class (i) steps only).
/// `+0x8 = -1`: pass-kind slot (`02C20100`).
pub const PASS_KIND: usize = 0x8;
/// `+0x12110`: context id (lane id read by game code).
pub const CONTEXT_ID: usize = 0x12110;
/// `+0x12118`: pointer to the packed submission-accounting word (stock `&0E384150`); the inlined
/// post-draw credit check dereferences it.
pub const ACCOUNTING_POINTER: usize = 0x12118;
const ACCOUNTING_WORD_VA: usize = 0x0E38_4150;
/// `+0x1218C = 1` (`03B2A6F0`).
pub const BOOKKEEPING_ENABLE: usize = 0x1218C;

struct Block(usize);
// SAFETY: the address of a leaked allocation; all access goes through the owning guest thread.
unsafe impl Send for Block {}

/// Blocks by guest TLS base. A block lives for the process (render threads are permanent).
static BLOCKS: Mutex<Option<HashMap<usize, Block>>> = Mutex::new(None);

thread_local! {
    static INSTALLED: Cell<usize> = const { Cell::new(0) };
}

fn block_for(image: usize, tls: usize, lane: u32) -> Result<usize> {
    let mut guard = BLOCKS.lock().unwrap_or_else(|p| p.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    if let Some(block) = map.get(&tls) {
        return Ok(block.0);
    }
    let layout = std::alloc::Layout::from_size_align(BLOCK_BYTES, BLOCK_ALIGN)?;
    // SAFETY: non-zero size; the block is never freed.
    let block = unsafe { std::alloc::alloc_zeroed(layout) } as usize;
    ensure!(block != 0, "thread render state block allocation failed");
    // SAFETY: fresh allocation of BLOCK_BYTES; `image` is the mapped title image.
    unsafe {
        ((block + PASS_KIND) as *mut i32).write_unaligned(-1);
        ((block + CONTEXT_ID) as *mut u32).write_unaligned(lane);
        ((block + ACCOUNTING_POINTER) as *mut usize).write_unaligned(image + PE_BIAS + ACCOUNTING_WORD_VA);
        ((block + BOOKKEEPING_ENABLE) as *mut u8).write(1);
    }
    eprintln!("SkylineVice thread render state: block {block:#x} for guest thread tls {tls:#x} lane {lane} (engine state only, no console state)");
    map.insert(tls, Block(block));
    Ok(block)
}

/// The installed block for the lifetime of the value; the previous slot value is restored on drop.
pub struct Scope {
    tls: usize,
    previous: usize,
    previous_installed: usize,
    block: usize,
}

impl Scope {
    /// Address game code sees as its renderer context.
    pub fn ctx(&self) -> usize {
        self.block
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        // SAFETY: `tls` is this thread's guest TLS base (checked by `enter`'s caller contract).
        unsafe { ((self.tls - TLS_CONTEXT) as *mut usize).write_unaligned(self.previous) };
        INSTALLED.set(self.previous_installed);
    }
}

/// Installs this thread's block at `[fs:0]-0x28`.
///
/// `tls` must be the guest TLS base (`fs:0`) of the calling thread; `lane` is the native lane id
/// published as the context id.
pub fn enter(image: usize, tls: usize, lane: u32) -> Result<Scope> {
    ensure!(image != 0 && tls != 0, "thread render state without a title image or guest TLS");
    let block = block_for(image, tls, lane)?;
    // SAFETY: caller contract; the slot is a qword of the thread's static TLS block.
    let previous = unsafe { ((tls - TLS_CONTEXT) as *const usize).read_unaligned() };
    // A fresh job starts without a selected pass kind, as a fresh context does.
    // SAFETY: live block.
    unsafe {
        ((block + PASS_KIND) as *mut i32).write_unaligned(-1);
        ((tls - TLS_CONTEXT) as *mut usize).write_unaligned(block);
    }
    let previous_installed = INSTALLED.replace(block);
    Ok(Scope { tls, previous, previous_installed, block })
}

/// The block installed on this thread, if a [`Scope`] is live.
pub fn current() -> Option<usize> {
    let block = INSTALLED.get();
    (block != 0).then_some(block)
}

/// `ctx` is a native state block (of any thread).
pub fn is_state_block(ctx: usize) -> bool {
    if ctx == 0 {
        return false;
    }
    let guard = BLOCKS.lock().unwrap_or_else(|p| p.into_inner());
    guard.as_ref().is_some_and(|map| map.values().any(|block| block.0 == ctx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_installs_and_restores_the_slot() {
        // A fake guest TLS area: the slot sits 0x28 below the base.
        let mut area = vec![0usize; 64];
        let tls = area.as_mut_ptr() as usize + 32 * 8;
        let image = 0x1_0000_0000usize;
        assert!(current().is_none());
        {
            let scope = enter(image, tls, 3).unwrap();
            let ctx = scope.ctx();
            assert_eq!(unsafe { ((tls - TLS_CONTEXT) as *const usize).read_unaligned() }, ctx);
            assert_eq!(current(), Some(ctx));
            assert!(is_state_block(ctx));
            assert_eq!(unsafe { ((ctx + CONTEXT_ID) as *const u32).read_unaligned() }, 3);
            assert_eq!(unsafe { ((ctx + PASS_KIND) as *const i32).read_unaligned() }, -1);
            assert_eq!(unsafe { ((ctx + ACCOUNTING_POINTER) as *const usize).read_unaligned() }, image + PE_BIAS + ACCOUNTING_WORD_VA);
            // Console state stays zero: DCB cursor and reserve tail.
            assert_eq!(unsafe { ((ctx + 0x12620) as *const [u64; 2]).read_unaligned() }, [0, 0]);
            // The same thread gets the same block again.
            let inner = enter(image, tls, 3).unwrap();
            assert_eq!(inner.ctx(), ctx);
        }
        assert_eq!(unsafe { ((tls - TLS_CONTEXT) as *const usize).read_unaligned() }, 0);
        assert!(current().is_none());
        assert!(!is_state_block(0));
        drop(area);
    }
}
