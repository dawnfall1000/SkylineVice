//! Row 180 G3: indirect-lighting resource banks (C06 04248F00, C07 062FEDB0,
//! C08 063263F0, C09 041EA650) and the c10() temporal constant backing.
//!
//! Cut rework phase 2: every bank record is created by stock code. The typed
//! grid roots (`025D58D0`) are served by the grid-root owner, their raw aliases
//! (`0135DB40`) by the raw-view owner, the c10() backing (`014C9990`) by the
//! structured/CPU-initialised owner; stock stores the real records in their
//! engine cells. This module no longer owns a resource. It only
//!
//! * resolves an engine bank cell to its native range for the native
//!   weathering pass (`view`, `acquire`, `weathering_indirect_root`): read the
//!   cell, then look the record up in the raw-view registry (alias views) or
//!   the root front (`startup_prim_rawview::resolve_root`, roots);
//! * keeps the three selected-GPU-operation fences in front of unlowered
//!   console work (C07 `06304FCF`, C08 `0632F886`, C09 `0633D9DE`; phase 3).

use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_prim::startup_prim_rawview::{self as rawview, RootBacking, ViewClass};
use std::{
    collections::HashMap,
    ptr,
    sync::{Arc, Mutex, Weak},
};

const SHIFT: usize = 0x10000;

fn c09_draw_args() -> usize {
    sv_core::sym!("g_weatheringIndirectArgsObject")
}

/// Native storage behind one engine bank root, shared by the root view and
/// every alias of it. The lease keeps the owner's buffer alive per recording.
pub(crate) struct G3Buffer {
    buffer: vk::Buffer,
    base: u64,
    size: u64,
    pub(crate) generation: u64,
    lease: Arc<dyn Send + Sync>,
}

impl G3Buffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer)
            .offset(self.base)
            .range(self.size)
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.lease.clone())
    }
}

/// A bank cell: the root itself (offset 0, whole range) or a raw alias range
/// of a root. Storage-buffer range, never a texel view.
#[derive(Clone)]
pub(crate) struct G3View {
    pub(crate) buffer: Arc<G3Buffer>,
    pub(crate) offset: u64,
    pub(crate) range: u64,
    pub(crate) stride: u32,
    pub(crate) generation: u64,
    pub(crate) alias: bool,
}

impl G3View {
    pub(crate) fn descriptor(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer.buffer)
            .offset(self.buffer.base + self.offset)
            .range(self.range)
    }
}

/// One `G3Buffer` per live owner lease, so a root and its aliases resolve to
/// the same `Arc` (the weathering pass compares them with `Arc::ptr_eq`).
static SHARED: Mutex<Option<HashMap<usize, Weak<G3Buffer>>>> = Mutex::new(None);

fn shared(backing: RootBacking) -> Result<Arc<G3Buffer>> {
    let key = Arc::as_ptr(&backing.lease) as *const () as usize;
    let mut map = SHARED
        .lock()
        .map_err(|_| anyhow::anyhow!("row 180 G3 lease cache poisoned"))?;
    let map = map.get_or_insert_with(HashMap::new);
    if let Some(live) = map.get(&key).and_then(Weak::upgrade) {
        if live.buffer == backing.buffer && live.base == backing.base {
            return Ok(live);
        }
    }
    map.retain(|_, weak| weak.strong_count() != 0);
    let made = Arc::new(G3Buffer {
        buffer: backing.buffer,
        base: backing.base,
        size: backing.size,
        generation: backing.generation,
        lease: backing.lease,
    });
    map.insert(key, Arc::downgrade(&made));
    Ok(made)
}

unsafe fn word(ptr: usize) -> usize {
    unsafe { ptr::read_unaligned(ptr as *const usize) }
}

/// Native range behind an engine bank cell (ELF VA, lane already applied):
/// the record stock stored there, resolved through the shared registries.
/// `None` when the cell is empty or its record has no native resource.
pub(crate) fn view(image: usize, cell: usize) -> Result<Option<G3View>> {
    ensure!(image != 0, "missing title image");
    let record = unsafe { word(image + SHIFT + cell) };
    if record == 0 {
        return Ok(None);
    }
    if let Some(alias) = rawview::acquire(image, record)? {
        let Some(root) = rawview::resolve_root(image, alias.root)? else {
            return Ok(None);
        };
        let stride = match alias.shape.class {
            ViewClass::Raw => 1,
            ViewClass::Structured { stride } | ViewClass::Typed { stride, .. } => stride,
        };
        return Ok(Some(G3View {
            buffer: shared(root)?,
            offset: alias.shape.offset,
            range: alias.range,
            stride,
            generation: alias.generation,
            alias: true,
        }));
    }
    let Some(root) = rawview::resolve_root(image, record)? else {
        return Ok(None);
    };
    // Root record +0x0C: element stride, low 12 bits (stock 025D58D0 decode).
    let stride = u32::from(unsafe { ptr::read_unaligned((record + 0xc) as *const u16) }) & 0xfff;
    let (range, generation) = (root.size, root.generation);
    Ok(Some(G3View {
        buffer: shared(root)?,
        offset: 0,
        range,
        stride,
        generation,
        alias: false,
    }))
}

/// Backing buffer behind a root or alias cell (ELF VA, lane already applied).
pub(crate) fn acquire(image: usize, cell: usize) -> Result<Option<Arc<G3Buffer>>> {
    Ok(view(image, cell)?.map(|v| v.buffer))
}

/// Resolve the exact C09 publication whose UAV alias feeds the non-indexed
/// draw at 0633D9EF. Compare with the writer's retained view rather than
/// silently reacquiring a replacement between dispatch and draw.
///
/// # Safety
/// `image` is the live attached title image, serialized with bank changes.
pub(crate) unsafe fn weathering_indirect_root(
    image: usize,
    written_alias: &G3View,
) -> Result<G3View> {
    let root = view(image, c09_draw_args())?.context("C09 indirect root missing")?;
    let alias = view(image, c09_draw_args() + 8)?.context("C09 indirect write alias missing")?;
    ensure!(
        !root.alias && root.offset == 0 && root.range == 0x400 && root.stride == 4
            && alias.alias && alias.offset == 0 && alias.range == root.range
            && written_alias.generation == alias.generation
            && written_alias.offset == alias.offset && written_alias.range == alias.range
            && Arc::ptr_eq(&alias.buffer, &root.buffer)
            && Arc::ptr_eq(&written_alias.buffer, &root.buffer),
        "C09 indirect write no longer owns the exact args range"
    );
    Ok(root)
}

/// The three selected GPU operations (C07 `06304FCF`, C08 `0632F886`, C09
/// `0633D9DE`) read a bank cell right before unlowered console work
/// (`RecordScheduledItemComputeDispatch 00920B80` for C07/C08). A record with
/// a native resource stops there by name until that work has a native owner;
/// every other record runs stock. The C09 draw runs stock once the native
/// generator is published: its draw primitive `0006B7D0` has a native owner
/// that resolves the record through `acquire`.
unsafe fn bank_reader(image: usize, site: u32, cell: usize, mode: u32) -> Result<u64> {
    ensure!(image != 0, "missing title image");
    ensure!(mode == 1, "unknown bank reader mode {mode}");
    let Some(native) = view(image, cell)? else {
        return Ok(0);
    };
    if site == sv_core::sym!("Row180C07c08ReadersSite11") as u32
        && cell == c09_draw_args()
        && matches!(
            crate::startup_output::startup_row180_weathering3::indirect_args::with_generator(image, |_| Ok(())),
            Ok(Some(()))
        )
    {
        return Ok(0);
    }
    anyhow::bail!(
        "selected GPU operation awaits native binding for {cell:08X} (native range {:#x}+{:#x}, generation {})",
        native.offset,
        native.range,
        native.generation
    )
}

/// 0 = stock replay, 1 = focused stop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_g3_bank_reader(
    image: usize, site: u32, cell: usize, mode: u32,
) -> u64 {
    match unsafe { bank_reader(image, site, cell, mode) } {
        Ok(result) => result,
        Err(error) => {
            eprintln!("SkylineVice G3 bank reader {site:08X}: {error:#}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Lease;

    fn backing(lease: &Arc<Lease>, buffer: u64) -> RootBacking {
        RootBacking {
            buffer: vk::Handle::from_raw(buffer),
            base: 0,
            size: 0x400,
            generation: 7,
            lease: lease.clone(),
        }
    }

    #[test]
    fn root_and_aliases_share_one_buffer_per_owner_lease() {
        let lease = Arc::new(Lease);
        let a = shared(backing(&lease, 0x10)).unwrap();
        let b = shared(backing(&lease, 0x10)).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        let other = Arc::new(Lease);
        let c = shared(backing(&other, 0x20)).unwrap();
        assert!(!Arc::ptr_eq(&a, &c));
        drop((a, b));
        // The cache holds no strong reference: a dead entry is rebuilt.
        let d = shared(backing(&lease, 0x10)).unwrap();
        assert_eq!(d.generation, 7);
    }

    #[test]
    fn empty_cell_has_no_view() {
        let cells = [0usize; 4];
        // image + SHIFT + cell = the address of cells[1].
        let image = cells.as_ptr() as usize + 8 - SHIFT - 0x100;
        assert!(view(image, 0x100).unwrap().is_none());
    }
}
