//! Row 180 G3: indirect-lighting resource banks (C06 04248F00, C07 062FEDB0,
//! C08 063263F0, C09 041EA650 typed grids and raw aliases) and the C10
//! temporal constant backing. No guest GPU objects are fabricated.
//!
//! The banks call four engine primitives. Image roots (01BC6540), backings
//! (01BC7E10), sampled views (01BCA490/01BC9780), keyed targets (0386A690 /
//! 0386BC10) and structured children (014C9990 / 02C1F370) are served by their
//! primitive owners. Typed-grid roots (025D58D0) and their raw aliases
//! (0135DB40) carry no out-cell identity at the primitive entry, so this owner
//! admits them at the exact bank call sites below: native storage buffer keyed
//! by (image, ELF cell + lane), guest cell left null. Readers of these cells
//! are frame-path code (not reached in startup) and must resolve through
//! `view()`; the C06 table-base reader edges stay gated on any live bank cell.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{
    collections::BTreeMap,
    ptr,
    sync::{Arc, Mutex},
};

const SHIFT: usize = 0x10000;
const TEMPORAL: usize = 0x0BF0BFB0;
const TEMPORAL_INDEX: usize = 0x0E76B398;
/// C06 bank cells (04248F00 publishes 0B3F2368..0B3F2C40; teardown 0630E970).
const C06_CELLS: std::ops::Range<usize> = 0x0B3F2360..0x0B3F2C48;
const C07_CELLS: std::ops::Range<usize> = 0x0B3F0190..0x0B3F0418;
const C08_CELLS: std::ops::Range<usize> = 0x0B3F4038..0x0B3F4460;
const C09_DRAW_ARGS: usize = 0x0B3F53B8;
const C09_CELLS: std::ops::Range<usize> = C09_DRAW_ARGS..0x0B3F53E0;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Key {
    image: usize,
    cell: usize,
}

pub(crate) struct G3Buffer {
    root: OwnedBuffer,
    size: u64,
    pub(crate) generation: u64,
}

impl G3Buffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.root.handle())
            .range(self.size)
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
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
            .buffer(self.buffer.root.handle())
            .offset(self.offset)
            .range(self.range)
    }
}

struct Registry {
    resources: BTreeMap<Key, G3View>,
    generation: u64,
}

static BANK: Mutex<Registry> = Mutex::new(Registry {
    resources: BTreeMap::new(),
    generation: 0,
});

fn bank() -> Result<std::sync::MutexGuard<'static, Registry>> {
    BANK.lock()
        .map_err(|_| anyhow::anyhow!("row 180 G3 lock poisoned"))
}

impl Registry {
    fn next(&mut self) -> Result<u64> {
        self.generation = self
            .generation
            .checked_add(1)
            .context("G3 generation overflow")?;
        Ok(self.generation)
    }
}

/// Backing buffer behind a root or alias cell (ELF VA, lane already applied).
pub(crate) fn acquire(image: usize, cell: usize) -> Result<Option<Arc<G3Buffer>>> {
    Ok(bank()?
        .resources
        .get(&Key { image, cell })
        .map(|v| v.buffer.clone()))
}

/// Native range for a bank cell (ELF VA, lane already applied).
pub(crate) fn view(image: usize, cell: usize) -> Result<Option<G3View>> {
    Ok(bank()?.resources.get(&Key { image, cell }).cloned())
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
    ensure!(image != 0, "missing title image");
    let registry = bank()?;
    let lookup = |cell| registry.resources.get(&Key { image, cell });
    let root = lookup(C09_DRAW_ARGS).context("C09 indirect root missing")?;
    let alias = lookup(C09_DRAW_ARGS + 8).context("C09 indirect write alias missing")?;
    ensure!(
        !root.alias && root.offset == 0 && root.range == 0x400 && root.stride == 4
            && alias.alias && alias.offset == 0 && alias.range == root.range
            && written_alias.generation == alias.generation
            && written_alias.offset == alias.offset && written_alias.range == alias.range
            && Arc::ptr_eq(&alias.buffer, &root.buffer)
            && Arc::ptr_eq(&written_alias.buffer, &root.buffer),
        "C09 indirect write no longer owns the exact args range"
    );
    ensure!(
        unsafe { word(image + SHIFT + C09_DRAW_ARGS) } == 0
            && unsafe { word(image + SHIFT + C09_DRAW_ARGS + 8) } == 0,
        "C09 indirect args have conflicting guest handles"
    );
    Ok(root.clone())
}

/// Renderer teardown fallback, after recording/fence users have retired.
pub(crate) fn retire_device() -> bool {
    let mut registry = BANK.lock().unwrap_or_else(|error| error.into_inner());
    let live = !registry.resources.is_empty();
    registry.resources.retain(|_, view| !view.alias);
    registry.resources.clear();
    live
}

fn allocate(size: u64, generation: u64, indirect: bool) -> Result<Arc<G3Buffer>> {
    with_startup_device(|instance, physical, device| {
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::TRANSFER_SRC
            | vk::BufferUsageFlags::TRANSFER_DST
            | if indirect {
                vk::BufferUsageFlags::INDIRECT_BUFFER
            } else {
                vk::BufferUsageFlags::empty()
            };
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        if size == 0 || size > u64::from(limits.max_storage_buffer_range) {
            return Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY.into());
        }
        // Unseeded storage: leave undefined until the actual engine writer is lowered.
        let root = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                size,
                usage,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?
        };
        Ok(Arc::new(G3Buffer {
            root,
            size,
            generation,
        }))
    })
}

fn storage_offset_alignment() -> Result<u64> {
    with_startup_device(|instance, physical, _| {
        Ok(unsafe { instance.get_physical_device_properties(physical) }
            .limits
            .min_storage_buffer_offset_alignment
            .max(1))
    })
}

#[repr(C)]
struct Spill {
    _r11: usize,
    _r10: usize,
    r9: usize,
    r8: usize,
    rdi: usize,
    rsi: usize,
    rdx: usize,
    rcx: usize,
    _rax: usize,
    _flags: usize,
}

unsafe fn word(ptr: usize) -> usize {
    unsafe { ptr::read_unaligned(ptr as *const usize) }
}
unsafe fn dword(ptr: usize) -> u32 {
    unsafe { ptr::read_unaligned(ptr as *const u32) }
}

/// One admitted bank call (ELF VA). `cell` is the out-cell base; lane-indexed
/// sites add `lane * scale` from the register the thunk passes (C06 R14 x8,
/// C07 R15 x8, C08 R15 x1 byte offset). Aliases name their root's base cell.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BankSite {
    pub(crate) site: u32,
    pub(crate) alias: bool,
    pub(crate) cell: u32,
    pub(crate) scale: u8,
    pub(crate) root: u32,
    pub(crate) parent: u32,
}

/// Generated from the original bytes (025D58D0 / 0135DB40 call, first RAX
/// store after it, alias RDI source); see test_ps5_row180_ph_g3.py --bank.
#[rustfmt::skip]
pub(crate) const BANK_SITES: &[BankSite] = &[
    BankSite { site: 0x041EB039, alias: false, cell: 0x0B3F53B8, scale: 0, root: 0, parent: 0x0252FBEB },
    BankSite { site: 0x041EB067, alias: true, cell: 0x0B3F53C0, scale: 0, root: 0x0B3F53B8, parent: 0x0252FBEB },
    BankSite { site: 0x041EB161, alias: false, cell: 0x0B3F53D0, scale: 0, root: 0, parent: 0x0252FBEB },
    BankSite { site: 0x041EB18F, alias: true, cell: 0x0B3F53D8, scale: 0, root: 0x0B3F53D0, parent: 0x0252FBEB },
    BankSite { site: 0x04249083, alias: false, cell: 0x0B3F2480, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x042490B2, alias: true, cell: 0x0B3F2490, scale: 8, root: 0x0B3F2480, parent: 0x02998C3E },
    BankSite { site: 0x042491E6, alias: false, cell: 0x0B3F2500, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424921E, alias: true, cell: 0x0B3F2510, scale: 8, root: 0x0B3F2500, parent: 0x02998C3E },
    BankSite { site: 0x042497EB, alias: false, cell: 0x0B3F2460, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x04249829, alias: true, cell: 0x0B3F2470, scale: 8, root: 0x0B3F2460, parent: 0x02998C3E },
    BankSite { site: 0x0424986C, alias: false, cell: 0x0B3F25F0, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x042498A3, alias: true, cell: 0x0B3F2600, scale: 8, root: 0x0B3F25F0, parent: 0x02998C3E },
    BankSite { site: 0x042498E3, alias: false, cell: 0x0B3F26E0, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424991A, alias: true, cell: 0x0B3F26F0, scale: 8, root: 0x0B3F26E0, parent: 0x02998C3E },
    BankSite { site: 0x04249957, alias: false, cell: 0x0B3F2700, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x04249997, alias: true, cell: 0x0B3F2710, scale: 8, root: 0x0B3F2700, parent: 0x02998C3E },
    BankSite { site: 0x042499D4, alias: false, cell: 0x0B3F2720, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x04249A0B, alias: true, cell: 0x0B3F2730, scale: 8, root: 0x0B3F2720, parent: 0x02998C3E },
    BankSite { site: 0x04249C4B, alias: false, cell: 0x0B3F2790, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x04249C86, alias: true, cell: 0x0B3F27A0, scale: 8, root: 0x0B3F2790, parent: 0x02998C3E },
    BankSite { site: 0x04249CC9, alias: false, cell: 0x0B3F27D0, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x04249CFD, alias: true, cell: 0x0B3F27E0, scale: 8, root: 0x0B3F27D0, parent: 0x02998C3E },
    BankSite { site: 0x04249D3E, alias: false, cell: 0x0B3F27F0, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x04249D71, alias: true, cell: 0x0B3F2800, scale: 8, root: 0x0B3F27F0, parent: 0x02998C3E },
    BankSite { site: 0x04249DAF, alias: false, cell: 0x0B3F2810, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x04249DE2, alias: true, cell: 0x0B3F2820, scale: 8, root: 0x0B3F2810, parent: 0x02998C3E },
    BankSite { site: 0x04249E1F, alias: false, cell: 0x0B3F2970, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x04249E53, alias: true, cell: 0x0B3F2980, scale: 8, root: 0x0B3F2970, parent: 0x02998C3E },
    BankSite { site: 0x0424A08B, alias: false, cell: 0x0B3F2870, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424A0C7, alias: true, cell: 0x0B3F2880, scale: 8, root: 0x0B3F2870, parent: 0x02998C3E },
    BankSite { site: 0x0424A100, alias: false, cell: 0x0B3F29B0, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424A13C, alias: true, cell: 0x0B3F29C0, scale: 8, root: 0x0B3F29B0, parent: 0x02998C3E },
    BankSite { site: 0x0424A175, alias: false, cell: 0x0B3F2890, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424A1B2, alias: true, cell: 0x0B3F28A0, scale: 8, root: 0x0B3F2890, parent: 0x02998C3E },
    BankSite { site: 0x0424A3EF, alias: false, cell: 0x0B3F23A0, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424A42C, alias: true, cell: 0x0B3F23B0, scale: 8, root: 0x0B3F23A0, parent: 0x02998C3E },
    BankSite { site: 0x0424A46A, alias: false, cell: 0x0B3F23C0, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424A49D, alias: true, cell: 0x0B3F23D0, scale: 8, root: 0x0B3F23C0, parent: 0x02998C3E },
    BankSite { site: 0x0424A4DE, alias: false, cell: 0x0B3F23E0, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424A519, alias: true, cell: 0x0B3F23F0, scale: 8, root: 0x0B3F23E0, parent: 0x02998C3E },
    BankSite { site: 0x0424A555, alias: false, cell: 0x0B3F2400, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424A590, alias: true, cell: 0x0B3F2410, scale: 8, root: 0x0B3F2400, parent: 0x02998C3E },
    BankSite { site: 0x0424A5D3, alias: false, cell: 0x0B3F2420, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424A60A, alias: true, cell: 0x0B3F2430, scale: 8, root: 0x0B3F2420, parent: 0x02998C3E },
    BankSite { site: 0x0424A650, alias: false, cell: 0x0B3F2440, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424A683, alias: true, cell: 0x0B3F2450, scale: 8, root: 0x0B3F2440, parent: 0x02998C3E },
    BankSite { site: 0x0424A6BC, alias: false, cell: 0x0B3F2A20, scale: 8, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424A6EF, alias: true, cell: 0x0B3F2A30, scale: 8, root: 0x0B3F2A20, parent: 0x02998C3E },
    BankSite { site: 0x0424AD3B, alias: false, cell: 0x0B3F2B18, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424AD66, alias: true, cell: 0x0B3F2B20, scale: 0, root: 0x0B3F2B18, parent: 0x02998C3E },
    BankSite { site: 0x0424B040, alias: false, cell: 0x0B3F2780, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424B06B, alias: true, cell: 0x0B3F2788, scale: 0, root: 0x0B3F2780, parent: 0x02998C3E },
    BankSite { site: 0x0424B583, alias: false, cell: 0x0B3F2B58, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424B5AE, alias: true, cell: 0x0B3F2B60, scale: 0, root: 0x0B3F2B58, parent: 0x02998C3E },
    BankSite { site: 0x0424B5EC, alias: false, cell: 0x0B3F2B38, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424B619, alias: true, cell: 0x0B3F2B40, scale: 0, root: 0x0B3F2B38, parent: 0x02998C3E },
    BankSite { site: 0x0424B651, alias: false, cell: 0x0B3F2B48, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424B681, alias: true, cell: 0x0B3F2B50, scale: 0, root: 0x0B3F2B48, parent: 0x02998C3E },
    BankSite { site: 0x0424B6BD, alias: false, cell: 0x0B3F2B68, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424B6EB, alias: true, cell: 0x0B3F2B70, scale: 0, root: 0x0B3F2B68, parent: 0x02998C3E },
    BankSite { site: 0x0424B98C, alias: false, cell: 0x0B3F2C18, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424B9B7, alias: true, cell: 0x0B3F2C20, scale: 0, root: 0x0B3F2C18, parent: 0x02998C3E },
    BankSite { site: 0x0424B9F7, alias: false, cell: 0x0B3F2BF8, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424BA24, alias: true, cell: 0x0B3F2C00, scale: 0, root: 0x0B3F2BF8, parent: 0x02998C3E },
    BankSite { site: 0x0424BA5E, alias: false, cell: 0x0B3F2C08, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424BA8E, alias: true, cell: 0x0B3F2C10, scale: 0, root: 0x0B3F2C08, parent: 0x02998C3E },
    BankSite { site: 0x0424BAC6, alias: false, cell: 0x0B3F2C28, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424BAF4, alias: true, cell: 0x0B3F2C30, scale: 0, root: 0x0B3F2C28, parent: 0x02998C3E },
    BankSite { site: 0x0424BBEC, alias: false, cell: 0x0B3F2BB8, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424BC17, alias: true, cell: 0x0B3F2BC0, scale: 0, root: 0x0B3F2BB8, parent: 0x02998C3E },
    BankSite { site: 0x0424BC57, alias: false, cell: 0x0B3F2B98, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424BC84, alias: true, cell: 0x0B3F2BA0, scale: 0, root: 0x0B3F2B98, parent: 0x02998C3E },
    BankSite { site: 0x0424BCBE, alias: false, cell: 0x0B3F2BA8, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424BCEE, alias: true, cell: 0x0B3F2BB0, scale: 0, root: 0x0B3F2BA8, parent: 0x02998C3E },
    BankSite { site: 0x0424BD26, alias: false, cell: 0x0B3F2BC8, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424BD51, alias: true, cell: 0x0B3F2BD0, scale: 0, root: 0x0B3F2BC8, parent: 0x02998C3E },
    BankSite { site: 0x0424C356, alias: false, cell: 0x0B3F2368, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424C381, alias: true, cell: 0x0B3F2370, scale: 0, root: 0x0B3F2368, parent: 0x02998C3E },
    BankSite { site: 0x0424C3B5, alias: false, cell: 0x0B3F2378, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424C3E0, alias: true, cell: 0x0B3F2380, scale: 0, root: 0x0B3F2378, parent: 0x02998C3E },
    BankSite { site: 0x0424C41C, alias: false, cell: 0x0B3F2388, scale: 0, root: 0, parent: 0x02998C3E },
    BankSite { site: 0x0424C444, alias: true, cell: 0x0B3F2390, scale: 0, root: 0x0B3F2388, parent: 0x02998C3E },
    BankSite { site: 0x062FFAE1, alias: false, cell: 0x0B3F01D0, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x062FFB16, alias: true, cell: 0x0B3F01D8, scale: 0, root: 0x0B3F01D0, parent: 0x062FED72 },
    BankSite { site: 0x062FFB4E, alias: false, cell: 0x0B3F0280, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x062FFB72, alias: true, cell: 0x0B3F0288, scale: 0, root: 0x0B3F0280, parent: 0x062FED72 },
    BankSite { site: 0x062FFBA4, alias: false, cell: 0x0B3F0310, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x062FFBC8, alias: true, cell: 0x0B3F0318, scale: 0, root: 0x0B3F0310, parent: 0x062FED72 },
    BankSite { site: 0x06300064, alias: false, cell: 0x0B3F0190, scale: 8, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x0630009E, alias: true, cell: 0x0B3F01A0, scale: 8, root: 0x0B3F0190, parent: 0x062FED72 },
    BankSite { site: 0x063000DD, alias: false, cell: 0x0B3F01B0, scale: 8, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x06300109, alias: true, cell: 0x0B3F01C0, scale: 8, root: 0x0B3F01B0, parent: 0x062FED72 },
    BankSite { site: 0x06300144, alias: false, cell: 0x0B3F0260, scale: 8, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x06300170, alias: true, cell: 0x0B3F0270, scale: 8, root: 0x0B3F0260, parent: 0x062FED72 },
    BankSite { site: 0x06300710, alias: false, cell: 0x0B3F0240, scale: 8, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x0630074E, alias: true, cell: 0x0B3F0250, scale: 8, root: 0x0B3F0240, parent: 0x062FED72 },
    BankSite { site: 0x06300789, alias: false, cell: 0x0B3F02E0, scale: 8, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x063007C0, alias: true, cell: 0x0B3F02F0, scale: 8, root: 0x0B3F02E0, parent: 0x062FED72 },
    BankSite { site: 0x06300BBB, alias: false, cell: 0x0B3F0300, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x06300BED, alias: true, cell: 0x0B3F0308, scale: 0, root: 0x0B3F0300, parent: 0x062FED72 },
    BankSite { site: 0x063011B5, alias: false, cell: 0x0B3F0400, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x063011D9, alias: true, cell: 0x0B3F0408, scale: 0, root: 0x0B3F0400, parent: 0x062FED72 },
    BankSite { site: 0x0630134E, alias: false, cell: 0x0B3F0350, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x06301385, alias: true, cell: 0x0B3F0358, scale: 0, root: 0x0B3F0350, parent: 0x062FED72 },
    BankSite { site: 0x0630140F, alias: false, cell: 0x0B3F0360, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x06301441, alias: true, cell: 0x0B3F0368, scale: 0, root: 0x0B3F0360, parent: 0x062FED72 },
    BankSite { site: 0x063014E0, alias: false, cell: 0x0B3F0370, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x06301518, alias: true, cell: 0x0B3F0378, scale: 0, root: 0x0B3F0370, parent: 0x062FED72 },
    BankSite { site: 0x063015BA, alias: false, cell: 0x0B3F0390, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x063015E5, alias: true, cell: 0x0B3F0398, scale: 0, root: 0x0B3F0390, parent: 0x062FED72 },
    BankSite { site: 0x06301639, alias: false, cell: 0x0B3F03C0, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x0630165D, alias: true, cell: 0x0B3F03C8, scale: 0, root: 0x0B3F03C0, parent: 0x062FED72 },
    BankSite { site: 0x0630169B, alias: false, cell: 0x0B3F03A0, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x063016C0, alias: true, cell: 0x0B3F03A8, scale: 0, root: 0x0B3F03A0, parent: 0x062FED72 },
    BankSite { site: 0x063016F8, alias: false, cell: 0x0B3F03B0, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x06301720, alias: true, cell: 0x0B3F03B8, scale: 0, root: 0x0B3F03B0, parent: 0x062FED72 },
    BankSite { site: 0x0630175C, alias: false, cell: 0x0B3F03D0, scale: 0, root: 0, parent: 0x062FED72 },
    BankSite { site: 0x06301780, alias: true, cell: 0x0B3F03D8, scale: 0, root: 0x0B3F03D0, parent: 0x062FED72 },
    BankSite { site: 0x063278B7, alias: false, cell: 0x0B3F4038, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x063278EC, alias: true, cell: 0x0B3F4040, scale: 0, root: 0x0B3F4038, parent: 0x06326315 },
    BankSite { site: 0x06327937, alias: false, cell: 0x0B3F4108, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327964, alias: true, cell: 0x0B3F4110, scale: 0, root: 0x0B3F4108, parent: 0x06326315 },
    BankSite { site: 0x063279AC, alias: false, cell: 0x0B3F4118, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x063279D9, alias: true, cell: 0x0B3F4120, scale: 0, root: 0x0B3F4118, parent: 0x06326315 },
    BankSite { site: 0x06327A0F, alias: false, cell: 0x0B3F4168, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327A3F, alias: true, cell: 0x0B3F4170, scale: 0, root: 0x0B3F4168, parent: 0x06326315 },
    BankSite { site: 0x06327A86, alias: false, cell: 0x0B3F4180, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327AB4, alias: true, cell: 0x0B3F4190, scale: 0, root: 0x0B3F4180, parent: 0x06326315 },
    BankSite { site: 0x06327AF0, alias: false, cell: 0x0B3F41A0, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327B1E, alias: true, cell: 0x0B3F41B0, scale: 0, root: 0x0B3F41A0, parent: 0x06326315 },
    BankSite { site: 0x06327B5A, alias: false, cell: 0x0B3F41C0, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327B85, alias: true, cell: 0x0B3F41D0, scale: 0, root: 0x0B3F41C0, parent: 0x06326315 },
    BankSite { site: 0x06327BBB, alias: false, cell: 0x0B3F41E0, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327BE9, alias: true, cell: 0x0B3F41F0, scale: 0, root: 0x0B3F41E0, parent: 0x06326315 },
    BankSite { site: 0x06327C23, alias: false, cell: 0x0B3F4200, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327C51, alias: true, cell: 0x0B3F4210, scale: 0, root: 0x0B3F4200, parent: 0x06326315 },
    BankSite { site: 0x06327C8D, alias: false, cell: 0x0B3F4188, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327CB8, alias: true, cell: 0x0B3F4198, scale: 0, root: 0x0B3F4188, parent: 0x06326315 },
    BankSite { site: 0x06327CF4, alias: false, cell: 0x0B3F41A8, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327D1C, alias: true, cell: 0x0B3F41B8, scale: 0, root: 0x0B3F41A8, parent: 0x06326315 },
    BankSite { site: 0x06327D58, alias: false, cell: 0x0B3F41C8, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327D80, alias: true, cell: 0x0B3F41D8, scale: 0, root: 0x0B3F41C8, parent: 0x06326315 },
    BankSite { site: 0x06327DB6, alias: false, cell: 0x0B3F41E8, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327DDE, alias: true, cell: 0x0B3F41F8, scale: 0, root: 0x0B3F41E8, parent: 0x06326315 },
    BankSite { site: 0x06327E1C, alias: false, cell: 0x0B3F4208, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327E42, alias: true, cell: 0x0B3F4218, scale: 0, root: 0x0B3F4208, parent: 0x06326315 },
    BankSite { site: 0x06327E7C, alias: false, cell: 0x0B3F4280, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327EA9, alias: true, cell: 0x0B3F4288, scale: 0, root: 0x0B3F4280, parent: 0x06326315 },
    BankSite { site: 0x06327EEF, alias: false, cell: 0x0B3F42C8, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327F1C, alias: true, cell: 0x0B3F42D0, scale: 0, root: 0x0B3F42C8, parent: 0x06326315 },
    BankSite { site: 0x06327F50, alias: false, cell: 0x0B3F42D8, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06327F7A, alias: true, cell: 0x0B3F42E0, scale: 0, root: 0x0B3F42D8, parent: 0x06326315 },
    BankSite { site: 0x06328CE0, alias: false, cell: 0x0B3F4370, scale: 1, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06328D17, alias: true, cell: 0x0B3F4390, scale: 1, root: 0x0B3F4370, parent: 0x06326315 },
    BankSite { site: 0x06328D59, alias: false, cell: 0x0B3F43A8, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06328D92, alias: true, cell: 0x0B3F43B0, scale: 0, root: 0x0B3F43A8, parent: 0x06326315 },
    BankSite { site: 0x06328DD4, alias: false, cell: 0x0B3F4420, scale: 1, root: 0, parent: 0x06326315 },
    BankSite { site: 0x06328E0F, alias: true, cell: 0x0B3F4440, scale: 1, root: 0x0B3F4420, parent: 0x06326315 },
    BankSite { site: 0x0632927F, alias: false, cell: 0x0B3F4400, scale: 0, root: 0, parent: 0x06326315 },
    BankSite { site: 0x063292AC, alias: true, cell: 0x0B3F4408, scale: 0, root: 0x0B3F4400, parent: 0x06326315 },
];


const C10: u32 = 0x02992E58;

pub(crate) fn bank_site(site: u32) -> Option<&'static BankSite> {
    BANK_SITES
        .binary_search_by_key(&site, |s| s.site)
        .ok()
        .map(|i| &BANK_SITES[i])
}

/// Engine geometry decoded from the 025D58D0 registers (same decode as the
/// stock prologue: low 12 stride bits, low 2 kind/mode bits, 0xFF selector
/// falls back to the second stack byte).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Geometry {
    pub(crate) count: u32,
    pub(crate) stride: u32,
    pub(crate) kind: u8,
    pub(crate) options: u32,
    pub(crate) mode: u8,
    pub(crate) selector: u8,
}

impl Geometry {
    fn decode(spill: &Spill, stack: [usize; 3]) -> Self {
        let primary = stack[0] as u8;
        Self {
            count: spill.rdi as u32,
            stride: (spill.rsi as u32) & 0xfff,
            kind: (spill.rdx as u8) & 3,
            options: spill.r8 as u32,
            mode: (spill.r9 as u8) & 3,
            selector: (if primary == 0xff { stack[1] as u8 } else { primary }) & 0x3f,
        }
    }

    /// Stock multiplies in 32 bits; a wrapped product is not a native size.
    fn bytes(self) -> Option<u64> {
        self.count.checked_mul(self.stride).map(u64::from)
    }
}

/// 0135DB40 selector-0 clamp (0135DC16..0135DC61, 0135E03F): 32-bit products,
/// `first` rewritten on overflow, `count` only when the range exceeds the root.
pub(crate) fn clamp(count: u32, stride: u32, first: u32, n: u32) -> (u32, u32) {
    let total = stride.wrapping_mul(count);
    let mut first = first;
    if first.wrapping_mul(stride) >= total {
        first = (total / stride).wrapping_sub(1);
    }
    let mut n = n;
    if n.wrapping_add(first).wrapping_mul(stride) > total {
        n = (total / stride).wrapping_sub(first);
    }
    (first, n)
}

fn lane_cell(base: u32, scale: u8, lane: usize) -> Result<usize> {
    crate::startup_row180_c08fix::lane_cell(base, scale, lane)
}

#[allow(clippy::too_many_arguments)]
unsafe fn prepare(
    image: usize,
    site: u32,
    spill: &Spill,
    lane: usize,
    local: usize,
    frame: usize,
    alloc: impl FnOnce(u64, u64) -> Result<Arc<G3Buffer>>,
) -> Result<u32> {
    ensure!(image != 0, "missing image");
    if site == C10 {
        return unsafe { temporal(image, spill, frame, alloc) };
    }
    let entry = *bank_site(site).context("unknown G3 callsite")?;
    let cell = lane_cell(entry.cell, entry.scale, lane)?;
    let key = Key { image, cell };
    let guest = |c: usize| unsafe { word(image + SHIFT + c) };
    let mut registry = bank()?;
    let present = registry.resources.contains_key(&key);
    // Foreign parents (e.g. the 0630E953 reinitialisation) keep the stock call.
    if unsafe { word(frame + 8) } != image + SHIFT + entry.parent as usize {
        ensure!(!present, "stock G3 route conflicts with native ownership");
        return Ok(0);
    }
    if entry.alias {
        let root = Key {
            image,
            cell: lane_cell(entry.root, entry.scale, lane)?,
        };
        let Some(backing) = registry.resources.get(&root).cloned() else {
            // Root took stock or its null result: the stock alias keeps its own
            // root (or its original null-root diagnostic at 0135E038).
            ensure!(!present, "alias without its native root");
            return Ok(0);
        };
        ensure!(
            spill.rdi == 0 && spill.rdx == 0 && guest(cell) == 0 && guest(root.cell) == 0,
            "native root alias over a guest object"
        );
        ensure!(!present, "alias recreation not lowered");
        let recipe = spill.rsi;
        ensure!(recipe != 0, "missing alias recipe");
        let (first, n, selector) = unsafe { (dword(recipe), dword(recipe + 4), dword(recipe + 8)) };
        ensure!(selector == 0, "typed alias selector {selector:#x} not lowered");
        let count = u32::try_from(backing.range / u64::from(backing.stride))?;
        let (first, n) = clamp(count, backing.stride, first, n);
        ensure!(n != 0 && first < count && n <= count - first, "empty bank alias");
        let offset = u64::from(first) * u64::from(backing.stride);
        let range = u64::from(n) * u64::from(backing.stride);
        ensure!(
            offset % storage_offset_alignment()? == 0,
            "bank alias needs an unaligned storage offset"
        );
        unsafe {
            if first != dword(recipe) {
                ptr::write_unaligned(recipe as *mut u32, first);
            }
            if n != dword(recipe + 4) {
                ptr::write_unaligned((recipe + 4) as *mut u32, n);
            }
        }
        let generation = registry.next()?;
        registry.resources.insert(
            key,
            G3View {
                buffer: backing.buffer,
                offset,
                range,
                stride: backing.stride,
                generation,
                alias: true,
            },
        );
        return Ok(1);
    }
    let stack = stock_stack(spill);
    let geometry = Geometry::decode(spill, stack);
    if stack[2] != 0 || guest(cell) != 0 || present {
        // Prior-root recreation (quality change) is not lowered.
        bail!("bank root {cell:08X} recreation not lowered");
    }
    ensure!(
        spill.rcx == 0
            && geometry.kind == 1
            && geometry.mode == 0
            && geometry.options & !0x18 == 0x80,
        "bank root {cell:08X} route {geometry:?} not lowered"
    );
    let _ = local;
    let Some(size) = geometry.bytes().filter(|s| *s != 0) else {
        // Stock frees its shell and returns null for an empty grid (025D5BB0).
        return Ok(3);
    };
    let generation = registry.next()?;
    match alloc(size, generation) {
        Ok(buffer) => {
            eprintln!(
                "SkylineVice G3 bank {cell:08X}: {} x {} bytes, selector {:#x}, options {:#x}, generation {generation}",
                geometry.count, geometry.stride, geometry.selector, geometry.options
            );
            registry.resources.insert(
                key,
                G3View {
                    buffer,
                    offset: 0,
                    range: size,
                    stride: geometry.stride,
                    generation,
                    alias: false,
                },
            );
            Ok(1)
        }
        Err(error) if is_exhaustion(&error) => {
            eprintln!("SkylineVice G3 {site:08X} allocation returned null: {error:#}");
            Ok(3)
        }
        Err(error) => Err(error),
    }
}

fn stock_stack(spill: &Spill) -> [usize; 3] {
    let at = ptr::from_ref(spill).addr() + std::mem::size_of::<Spill>() + 0x80;
    unsafe { [word(at), word(at + 8), word(at + 16)] }
}

fn is_exhaustion(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

unsafe fn temporal(
    image: usize,
    spill: &Spill,
    frame: usize,
    alloc: impl FnOnce(u64, u64) -> Result<Arc<G3Buffer>>,
) -> Result<u32> {
    let key = Key {
        image,
        cell: TEMPORAL,
    };
    let mut registry = bank()?;
    let present = registry.resources.contains_key(&key);
    if unsafe { word(frame + 8) } != image + SHIFT + 0x064D68C7
        || unsafe { word(image + SHIFT + TEMPORAL) } != 0
    {
        ensure!(!present, "stock G3 route conflicts with native ownership");
        return Ok(0);
    }
    let args = [
        spill.rdi, spill.rsi, spill.rdx, spill.rcx, spill.r8, spill.r9,
    ];
    ensure!(
        args == [1, 4, 1, 0, 0x108, 0] && stock_stack(spill) == [0x2d, 0, 0],
        "temporal backing arguments changed"
    );
    // A nonzero index could be a prior stock publication, not a native descriptor.
    if unsafe { dword(image + SHIFT + TEMPORAL_INDEX) } != 0 {
        ensure!(!present, "temporal index conflicts with native ownership");
        return Ok(0);
    }
    let generation = registry.next()?;
    match alloc(4, generation) {
        Ok(buffer) => {
            registry.resources.insert(
                key,
                G3View {
                    buffer,
                    offset: 0,
                    range: 4,
                    stride: 4,
                    generation,
                    alias: false,
                },
            );
            Ok(1)
        }
        Err(error) if is_exhaustion(&error) => {
            eprintln!("SkylineVice G3 {C10:08X} allocation returned null: {error:#}");
            // Never confuse an old lease (retained by FrameCommands) with the failed publication.
            registry.resources.remove(&key);
            Ok(3)
        }
        Err(error) => Err(error),
    }
}

/// Save-area ABI: image, ELF cut, saved GPRs/red zone, lane register, original RBX/RBP.
/// 0=stock call, 1=native sidecar, 2=contract trap, 3=stock null continuation.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g3_produce(
    image: usize,
    site: u32,
    spill: usize,
    lane: usize,
    local: usize,
    frame: usize,
) -> u32 {
    match unsafe {
        prepare(
            image,
            site,
            &*(spill as *const Spill),
            lane,
            local,
            frame,
            |size, generation| allocate(size, generation, site == 0x041E_B039),
        )
    } {
        Ok(result) => result,
        Err(error) => {
            eprintln!("SkylineVice G3 {site:08X}: {error:#}");
            2
        }
    }
}

unsafe fn retire_cells(image: usize, cells: std::ops::Range<usize>) -> Result<()> {
    let mut registry = bank()?;
    let live: Vec<_> = registry.resources.keys().copied()
        .filter(|key| key.image == image && cells.contains(&key.cell)).collect();
    for key in &live {
        ensure!(unsafe { word(image + SHIFT + key.cell) } == 0,
            "bank retirement found conflicting guest ownership at {:08X}", key.cell);
    }
    let (aliases, roots): (Vec<_>, Vec<_>) = live.into_iter()
        .partition(|key| registry.resources[key].alias);
    for key in aliases.into_iter().chain(roots) {
        registry.resources.remove(&key);
    }
    Ok(())
}

/// The byte-checked C07/C08/C09 readers pass an exact ELF cell. No guest
/// descriptor or synthetic pointer is returned. A selected GPU operation
/// must wait for a native binding; scalar readers get only the engine count.
unsafe fn bank_reader(image: usize, site: u32, cell: usize, mode: u32) -> Result<u64> {
    ensure!(image != 0, "missing title image");
    if mode == 2 {
        let cells = match (site, cell) {
            (0x06301DFA, 0x0B3F0190) => C07_CELLS,
            (0x063296E1, 0x0B3F4038) => C08_CELLS,
            (0x0633A80F, 0x0B3F53B8) => C09_CELLS,
            _ => bail!("unknown bank teardown"),
        };
        unsafe { retire_cells(image, cells)? };
        return Ok(0);
    }
    ensure!(mode <= 1, "unknown bank reader mode");
    let Some(native) = view(image, cell)? else { return Ok(0); };
    ensure!(unsafe { word(image + SHIFT + cell) } == 0,
        "bank cell {cell:08X} has a conflicting guest handle");
    // r53-g1: the C09 args load right before the shared tiled draw (0633D9DE ->
    // 0006B7D0). With the generator record published in the active recording the
    // stock load runs (rsi = the cell's guest word, 0 for a native root) and the draw
    // primitive's own owner (`startup_reader_draws::tiled_indirect`) consumes the
    // native root; without it this stays the focused stop below.
    if mode == 1
        && site == 0x0633_D9DE
        && cell == C09_DRAW_ARGS
        && matches!(
            crate::startup_output::startup_row180_weathering3::indirect_args::with_generator(image, |_| Ok(())),
            Ok(Some(()))
        )
    {
        return Ok(0);
    }
    ensure!(mode == 0, "selected GPU operation awaits native binding for {cell:08X}");
    ensure!(!native.alias && native.offset == 0 && native.stride != 0 &&
        native.range % u64::from(native.stride) == 0, "expected a whole typed-grid root");
    let count = u32::try_from(native.range / u64::from(native.stride))?;
    Ok((u64::from(count) << 32) | 2)
}

/// 0 = stock replay, 1 = focused stop, 2 = native count (high dword).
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

unsafe fn edge(image: usize, site: u32) -> Result<()> {
    let mut registry = bank()?;
    match site {
        0x0630E9BA => {
            // C06 teardown: the whole 04248F00 bank is released by 0630E970
            // (lane 0 alias test 0630E9E2 first). Native cells are null in the
            // guest; drop aliases before roots, leases keep in-flight buffers.
            let live: Vec<Key> = registry
                .resources
                .keys()
                .filter(|k| k.image == image && C06_CELLS.contains(&k.cell))
                .copied()
                .collect();
            for key in &live {
                ensure!(
                    unsafe { word(image + SHIFT + key.cell) } == 0,
                    "C06 retirement found conflicting guest ownership at {:08X}",
                    key.cell
                );
            }
            let (aliases, roots): (Vec<Key>, Vec<Key>) = live
                .into_iter()
                .partition(|k| registry.resources[k].alias);
            for key in aliases.into_iter().chain(roots) {
                registry.resources.remove(&key);
            }
            Ok(())
        }
        0x064E0472 => {
            let key = Key {
                image,
                cell: TEMPORAL,
            };
            if registry.resources.contains_key(&key) {
                ensure!(
                    unsafe { word(image + SHIFT + TEMPORAL) } == 0,
                    "temporal retirement found a conflicting guest handle"
                );
                registry.resources.remove(&key);
            }
            Ok(())
        }
        0x0384BFB0 | 0x0384C037 | 0x0384C08E | 0x08CF62E0 => {
            ensure!(
                !registry.resources.contains_key(&Key { image, cell: TEMPORAL }),
                "legacy reader awaits native binding"
            );
            Ok(())
        }
        _ => {
            // C06 table-base readers: any live native bank cell blocks exposure.
            ensure!(
                !registry
                    .resources
                    .keys()
                    .any(|k| k.image == image && C06_CELLS.contains(&k.cell)),
                "legacy C06 reader awaits native binding"
            );
            Ok(())
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g3_edge(image: usize, site: u32) -> bool {
    match unsafe { edge(image, site) } {
        Ok(()) => true,
        Err(error) => {
            eprintln!("SkylineVice G3 edge {site:08X}: {error:#}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_table_sorted_and_paired() {
        assert!(BANK_SITES.windows(2).all(|w| w[0].site < w[1].site));
        for s in BANK_SITES.iter().filter(|s| s.alias) {
            assert!(BANK_SITES.iter().any(|r| !r.alias && r.cell == s.root && r.scale == s.scale && r.parent == s.parent));
        }
        assert_eq!(BANK_SITES.iter().filter(|s| !s.alias).count(), 80);
    }

    #[test]
    fn stock_clamp() {
        assert_eq!(clamp(4096, 1, 0, u32::MAX), (0, 4096));
        assert_eq!(clamp(100, 56, 0, u32::MAX), (0, 100));
        assert_eq!(clamp(100, 4, 0, 30), (0, 30));
        assert_eq!(clamp(100, 4, 200, 30), (99, 1));
    }
}
