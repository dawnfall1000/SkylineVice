//! The early `063EF5E0` renderer family (twelve engine cells `0BDB05B0..0BDCA9B8`).
//!
//! Cut rework phase 2 (p2/phg45): the twelve factory calls run stock. Their primitives
//! have one native owner each, keyed by the engine record the stock store publishes:
//! `014C9990` structured roots (`startup_prim_misc`), `0386BC10` keyed transient buffers
//! (`startup_prim_keyedtarget`), `0135DB40` raw views (`startup_prim_rawview`). The
//! private Vulkan bank, the per-cell retirement hooks and the reader fences of the
//! cells are gone. What is left here:
//!
//! * [`skylinevice_guard_row180_render_family`]: the reader guards that sit in front of a
//!   console continuation (AGC import or the legacy context `fs:[0]-0x28`; static scan in
//!   `target/wk-p2-phg45/sites.tsv`). They refuse only when the cell holds a record whose
//!   native half is owned by a shared registry (the stock continuation would bind a record
//!   that has no console descriptor). A stock record or a null cell continues stock.
//! * [`acquire`]: the native storage behind a cell for lowered consumers, resolved from
//!   the engine record through the raw-view root front.
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use crate::startup_prim_rawview::RootBacking;
use anyhow::{Context, Result};
use ash::vk;
use std::sync::Arc;

const PE_SHIFT: usize = 0x10000;
const CELLS: [usize; 12] = [
    0x0bdb05b0, 0x0bdb05e8, 0x0bdca9a8, 0x0bdca9a0, 0x0bdca9b8, 0x0bdca9b0, 0x0bdb7e88, 0x0bdb7e90,
    0x0bdb05b8, 0x0bdb05c0, 0x0bdb05c8, 0x0bdb05d0,
];
/// (root index, view index): the view cell holds a `0135DB40` record over the root.
const PAIRS: [(usize, usize); 4] = [(2, 3), (4, 5), (8, 9), (10, 11)];
/// `0135DB40` view record: `+8` is the viewed root (`startup_prim_rawview::guest_view_matches`).
const VIEW_ROOT: usize = 8;

/// Native storage behind one renderer-family cell, resolved from its engine record.
pub(crate) struct RenderFamilyBuffer {
    backing: RootBacking,
    count: u32,
    stride: u32,
}

impl RenderFamilyBuffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.backing.buffer)
            .offset(self.backing.base)
            .range(self.backing.size)
    }

    /// Texel views belong to the consumer (`startup_texel_views`); none is pre-built here.
    pub(crate) fn texel(&self) -> Option<vk::BufferView> {
        None
    }

    /// `+08h` count and `+0Ch & 0xFFF` stride of the engine root record.
    pub(crate) fn geometry(&self) -> (u32, u32) {
        (self.count, self.stride)
    }

    #[allow(dead_code)]
    pub(crate) fn root_id(&self) -> u64 {
        self.backing.generation
    }

    /// The typed format is metadata of the view record; consumers decode it there.
    pub(crate) fn format(&self) -> Option<vk::Format> {
        None
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.backing.lease.clone())
    }
}

unsafe fn read<T: Copy>(address: usize) -> T {
    unsafe { std::ptr::read_unaligned(address as *const T) }
}

/// Native storage behind the record a renderer-family cell holds (`None`: null cell or a
/// stock console record). View cells resolve through the root their record views.
pub(crate) fn acquire(image: usize, slot_elf: usize) -> Result<Option<Arc<RenderFamilyBuffer>>> {
    let index = CELLS
        .iter()
        .position(|&slot| slot == slot_elf)
        .context("unknown row 180 renderer-family slot")?;
    // SAFETY: the cell is a mapped global of the live retail image.
    let record: usize = unsafe { read(image + PE_SHIFT + slot_elf) };
    if record == 0 {
        return Ok(None);
    }
    let root = if PAIRS.iter().any(|&(_, view)| view == index) {
        // SAFETY: a non-null view cell holds a live stock-shaped `0135DB40` record.
        unsafe { read::<usize>(record + VIEW_ROOT) }
    } else {
        record
    };
    let Some(backing) = crate::startup_prim_rawview::resolve_root(image, root)? else {
        return Ok(None);
    };
    // SAFETY: `root` resolved in a native registry, so it is a live engine root record.
    let (count, stride) = unsafe { (read::<u32>(root + 8), u32::from(read::<u16>(root + 0xc) & 0xfff)) };
    Ok(Some(Arc::new(RenderFamilyBuffer { backing, count, stride })))
}

/// The record in an engine cell is native when a shared registry owns it: roots through
/// the raw-view root front, views and wrappers through the reader choke resolvers. A null
/// cell or a stock console record is not native.
pub(crate) fn native_record(image: usize, record: usize) -> Result<bool> {
    if record == 0 {
        return Ok(false);
    }
    if crate::startup_prim_rawview::resolve_root(image, record)?.is_some() {
        return Ok(true);
    }
    Ok(crate::startup_reader_chokes::resolve_binding(image, record)?.is_some())
}

/// Reader guard in front of a console continuation. `true` continues stock (null cell or
/// stock record), `false` takes the thunk's focused UD2 because the cell holds a native
/// record whose console half does not exist.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_row180_render_family(
    image: usize,
    index: usize,
    site: u32,
) -> bool {
    let Some(&slot) = CELLS.get(index) else {
        return false;
    };
    // SAFETY: the cell is a mapped global of the live retail image.
    let record: usize = unsafe { read(image + PE_SHIFT + slot) };
    match native_record(image, record) {
        Ok(false) => true,
        Ok(true) => {
            eprintln!(
                "SkylineVice renderer-family slot {slot:08x} record {record:#x} is native; the console reader at ELF {site:08x} is not lowered"
            );
            false
        }
        Err(error) => {
            eprintln!("SkylineVice renderer-family slot {slot:08x} at ELF {site:08x}: {error:#}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_and_pairs_are_the_twelve_stock_slots() {
        let mut sorted = CELLS;
        sorted.sort_unstable();
        assert!(sorted.windows(2).all(|w| w[0] < w[1]));
        for (root, view) in PAIRS {
            assert!(root < CELLS.len() && view < CELLS.len() && root != view);
            assert!(root + 1 == view);
        }
    }

    #[test]
    fn null_records_are_not_native_and_unknown_slots_refuse() {
        assert!(!native_record(0x4000_0000, 0).unwrap());
        assert!(!skylinevice_guard_row180_render_family(0, CELLS.len(), 0));
        assert!(acquire(0, 0x1234).is_err());
    }
}
