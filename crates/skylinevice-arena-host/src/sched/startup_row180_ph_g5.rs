//! Row 180 post-hair group G5 after the C25 producer cuts were deleted (r341/g5del).
//!
//! Nothing is cut here any more. The eight C25 producer calls in `064D2A90`
//! (`064D864B/8683/86B7/86F0/8718/876A/87A3/880E`) run stock and reach the shared owners by their
//! arguments: `025D58D0` grid roots (`startup_prim_grid_roots::admit`), `0135DB40` raw views
//! (`startup_prim_rawview`, keyed by the grid root) and the structured child `014C9990`
//! (`startup_prim_misc`, cut inside the primitive). The C25 cells now hold real engine records.
//!
//! What stays:
//! - [`skylinevice_row180_ph_g5_status`], the guard answer for the direct readers of C25 and
//!   other cells whose stock continuation reaches a console call: NATIVE when a shared owner
//!   holds the native half of the record in the cell, STOCK for a stock record or null.
//! - [`skylinevice_row180_ph_g5_retire_shell`], the `053B9DD0` triple destructor hook that ends the
//!   CS 1409 water readback receipts of the destroyed ring shell.
//! - [`acquire_buffer`], [`acquire_triple_slot`] and [`finish_c08_slots`], kept only so the
//!   consumers in other families (`startup_c25_post_admission`, `startup_row180_c08_triple`)
//!   compile. G5 owns no native root, so they hand over nothing; `startup_c25_post_admission` is
//!   replaced in a later step (docs/engine/ps5-vehicle-2lyr-compute-c25.md, plan step 7).

use crate::startup_row180_g5_slices::BufferSlice;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;

const ELF_TO_PE: usize = 0x10000;
/// Stock reader continues (null cell or stock record).
pub const STOCK: u32 = 0;
/// The cell holds a record with a native half; its console reader is not lowered.
pub const NATIVE: u32 = 1;
/// Error: focused UD2.
pub const REFUSE: u32 = 2;

/// Backing store of a former G5 root. Nothing creates one any more; the type stays for the C25
/// consumer until it is deleted.
#[allow(dead_code)]
pub(crate) struct Backing {
    buffer: Option<BufferSlice>,
    count: u32,
    stride: u32,
    range: vk::DeviceSize,
}

#[allow(dead_code)]
impl Backing {
    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.binding().buffer
    }

    pub(crate) fn geometry(&self) -> (u32, u32) {
        (self.count, self.stride)
    }

    /// Full `{0, UINT_MAX, 0}` view as a storage-buffer range.
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        self.buffer.as_ref().map_or_else(
            || vk::DescriptorBufferInfo::default().range(self.range),
            BufferSlice::binding,
        )
    }
}

/// Lease of a C25 root for `startup_c25_post_admission`. The C25 roots are engine records of the
/// shared owners now, not G5 resources: always `None`.
pub(crate) fn acquire_buffer(_image: usize, _cell: u32, _index: u32) -> Result<Option<Arc<Backing>>> {
    Ok(None)
}

/// The C08 triple (`063294F8 call 025D3360`) is no longer cut here: its three roots are
/// stock records the shared grid-root owner serves, so there is never a pending G5 slot.
/// Kept for `startup_row180_c08_triple`'s `G5Source` (another family), which then skips
/// its own publication on the non-null roots.
pub(crate) fn acquire_triple_slot(
    _image: usize,
    _shell: usize,
    _slot: u32,
) -> Result<Option<crate::startup_row180_c08_triple::TripleSlot>> {
    Ok(None)
}

/// See [`acquire_triple_slot`]: nothing is pending, so nothing is handed over.
pub(crate) fn finish_c08_slots(_image: usize, _shell: usize) -> Result<bool> {
    Ok(false)
}

fn tri_state(op: &str, work: impl FnOnce() -> Result<u32>) -> u32 {
    match work() {
        Ok(result) => result,
        Err(error) => {
            eprintln!("SkylineVice row 180 G5 {op}: {error:#}");
            REFUSE
        }
    }
}

/// ELF 053B9DD0, the stock `025D3360` triple destructor. G5 owns no triple slot any more;
/// the water readback ring is such a shell (`025D35E0`, `[owner+220740h]`) and its CS 1409
/// receipts end with it. The original destructor then runs unchanged.
/// # Safety
/// The hook passes the live module base and the stock destructor's shell value.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g5_retire_shell(image: usize, shell: usize) {
    if image == 0 || shell == 0 {
        return;
    }
    crate::startup_ctx_interface::water_readback::retire_ring(image, shell);
}

/// Guard of a direct stock reader of a cell. Every cell holds a stock record: NATIVE when a
/// shared owner holds its native half (the console continuation would bind a record without a
/// console descriptor), STOCK for a stock record or null.
///
/// # Safety
/// Pass the live PE base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g5_status(image: usize, cell: u32) -> u32 {
    tri_state("status", || {
        ensure!(image != 0, "missing title image");
        // SAFETY: `cell` is a mapped global of the live retail image.
        let record = unsafe { ((image + ELF_TO_PE + cell as usize) as *const usize).read_unaligned() };
        let native = crate::startup_row180_render_family::native_record(image, record)
            .with_context(|| format!("cell {cell:#010x} record {record:#x}"))?;
        if native {
            eprintln!(
                "SkylineVice row 180 G5 cell {cell:#010x} record {record:#x} is native; its console reader is not lowered"
            );
        }
        Ok(if native { NATIVE } else { STOCK })
    })
}
