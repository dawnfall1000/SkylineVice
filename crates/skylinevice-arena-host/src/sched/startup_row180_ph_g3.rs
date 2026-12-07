//! Row 180 G3: indirect-lighting resource banks (C06 04248F00, C07 062FEDB0,
//! C08 063263F0, C09 041EA650 typed grids and raw aliases) and the c10()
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
fn temporal_cell() -> usize {
    sv_core::sym!("Row180PhG3Temporal_0BF0BFB0")
}
fn temporal_index() -> usize {
    sv_core::sym!("Row180PhG3TemporalIndex_0E76B398")
}
/// C06 bank cells (04248F00 publishes 0B3F2368..0B3F2C40; teardown 0630E970).
fn c06_cells() -> std::ops::Range<usize> {
    sv_core::sym!("Row180PhG3Cell_0B3F2360")..sv_core::sym!("Row180PhG3Cell_0B3F2C48")
}
fn c07_cells() -> std::ops::Range<usize> {
    sv_core::sym!("Row180C07c08ReadersGlobal33")..sv_core::sym!("Row180PhG3Cell_0B3F0418")
}
fn c08_cells() -> std::ops::Range<usize> {
    sv_core::sym!("Row180C07c08ReadersGlobal34")..sv_core::sym!("Row180PhG3Cell_0B3F4460")
}
fn c09_draw_args() -> usize {
    sv_core::sym!("g_weatheringIndirectArgsObject")
}
fn c09_cells() -> std::ops::Range<usize> {
    c09_draw_args()..sv_core::sym!("Row180PhG3Cell_0B3F53E0")
}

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
    let root = lookup(c09_draw_args()).context("C09 indirect root missing")?;
    let alias = lookup(c09_draw_args() + 8).context("C09 indirect write alias missing")?;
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
        unsafe { word(image + SHIFT + c09_draw_args()) } == 0
            && unsafe { word(image + SHIFT + c09_draw_args() + 8) } == 0,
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
pub(crate) struct BankSites;
pub(crate) const BANK_SITES: BankSites = BankSites;

impl std::ops::Deref for BankSites {
    type Target = [BankSite];

    fn deref(&self) -> &Self::Target {
        &RESOLVED_BANK_SITES[..]
    }
}

impl IntoIterator for BankSites {
    type Item = &'static BankSite;
    type IntoIter = std::slice::Iter<'static, BankSite>;

    fn into_iter(self) -> Self::IntoIter {
        RESOLVED_BANK_SITES.iter()
    }
}

#[rustfmt::skip]
static RESOLVED_BANK_SITES: std::sync::LazyLock<[BankSite; 160]> = std::sync::LazyLock::new(|| {
    let mut sites = [
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor27") as u32, alias: false, cell: sv_core::sym!("g_weatheringIndirectArgsObject") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_0252FBEB") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor28") as u32, alias: true, cell: sv_core::sym!("WeatheringDriverArgsAliasCell") as u32, scale: 0, root: sv_core::sym!("g_weatheringIndirectArgsObject") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_0252FBEB") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor29") as u32, alias: false, cell: sv_core::sym!("Row180C07c08C09BindGlobal22") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_0252FBEB") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor30") as u32, alias: true, cell: sv_core::sym!("WeatheringDriverListAliasCell") as u32, scale: 0, root: sv_core::sym!("Row180C07c08C09BindGlobal22") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_0252FBEB") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor31") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2480") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor32") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2490") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2480") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor33") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2500") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor34") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2510") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2500") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor35") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2460") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor36") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2470") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2460") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor37") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F25F0") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor38") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2600") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F25F0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor39") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F26E0") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor40") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F26F0") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F26E0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor41") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2700") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor42") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2710") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2700") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor43") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2720") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor44") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2730") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2720") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor45") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2790") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor46") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F27A0") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2790") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor47") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F27D0") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor48") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F27E0") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F27D0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor49") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F27F0") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor50") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2800") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F27F0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor51") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2810") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor52") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2820") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2810") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor53") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2970") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor54") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2980") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2970") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor55") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2870") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor56") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2880") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2870") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor57") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F29B0") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor58") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F29C0") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F29B0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor59") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2890") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor60") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F28A0") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2890") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor61") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F23A0") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor62") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F23B0") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F23A0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor63") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F23C0") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor64") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F23D0") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F23C0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor65") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F23E0") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor66") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F23F0") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F23E0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor67") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2400") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor68") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2410") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2400") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor69") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2420") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor70") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2430") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2420") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor71") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2440") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor72") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2450") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2440") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor73") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2A20") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor74") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2A30") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F2A20") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor75") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B18") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor76") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B20") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2B18") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor77") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2780") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor78") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2788") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2780") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor79") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B58") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor80") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B60") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2B58") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor81") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B38") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor82") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B40") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2B38") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor83") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B48") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor84") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B50") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2B48") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor85") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B68") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor86") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B70") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2B68") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor87") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2C18") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor88") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2C20") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2C18") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor89") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2BF8") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor90") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2C00") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2BF8") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor91") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2C08") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor92") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2C10") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2C08") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor93") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2C28") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor94") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2C30") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2C28") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor95") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2BB8") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor96") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2BC0") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2BB8") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor97") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2B98") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor98") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2BA0") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2B98") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor99") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2BA8") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor100") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2BB0") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2BA8") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor101") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2BC8") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor102") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2BD0") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2BC8") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor103") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2368") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor104") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2370") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2368") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor105") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2378") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor106") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2380") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2378") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor107") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2388") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor108") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F2390") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F2388") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_02998C3E") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor109") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F01D0") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor110") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F01D8") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F01D0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor111") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0280") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor112") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0288") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F0280") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor113") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0310") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor114") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0318") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F0310") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor115") as u32, alias: false, cell: sv_core::sym!("Row180C07c08ReadersGlobal33") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor116") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F01A0") as u32, scale: 8, root: sv_core::sym!("Row180C07c08ReadersGlobal33") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor117") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F01B0") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor118") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F01C0") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F01B0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor119") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0260") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor120") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0270") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F0260") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor121") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0240") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor122") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0250") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F0240") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor123") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F02E0") as u32, scale: 8, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor124") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F02F0") as u32, scale: 8, root: sv_core::sym!("Row180PhG3BankCell_0B3F02E0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor125") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0300") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor126") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0308") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F0300") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor127") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0400") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor128") as u32, alias: true, cell: sv_core::sym!("Row180C07c08ReadersGlobal30") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F0400") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor129") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0350") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor130") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0358") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F0350") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor131") as u32, alias: false, cell: sv_core::sym!("Row180C07c08ReadersGlobal25") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor132") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0368") as u32, scale: 0, root: sv_core::sym!("Row180C07c08ReadersGlobal25") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor133") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0370") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor134") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0378") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F0370") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor135") as u32, alias: false, cell: sv_core::sym!("Row180C07c08ReadersGlobal24") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor136") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F0398") as u32, scale: 0, root: sv_core::sym!("Row180C07c08ReadersGlobal24") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor137") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F03C0") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor138") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F03C8") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F03C0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor139") as u32, alias: false, cell: sv_core::sym!("Row180C07c08ReadersGlobal23") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor140") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F03A8") as u32, scale: 0, root: sv_core::sym!("Row180C07c08ReadersGlobal23") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor141") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F03B0") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor142") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F03B8") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F03B0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor143") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F03D0") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor144") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F03D8") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F03D0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_062FED72") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor145") as u32, alias: false, cell: sv_core::sym!("Row180C07c08ReadersGlobal34") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor146") as u32, alias: true, cell: sv_core::sym!("Row180C07c08ReadersGlobal31") as u32, scale: 0, root: sv_core::sym!("Row180C07c08ReadersGlobal34") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor147") as u32, alias: false, cell: sv_core::sym!("Row180C07c08ReadersGlobal28") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor148") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4110") as u32, scale: 0, root: sv_core::sym!("Row180C07c08ReadersGlobal28") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor149") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4118") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor150") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4120") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F4118") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor151") as u32, alias: false, cell: sv_core::sym!("Row180C07c08ReadersGlobal27") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor152") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4170") as u32, scale: 0, root: sv_core::sym!("Row180C07c08ReadersGlobal27") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor153") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4180") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor154") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4190") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F4180") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor155") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41A0") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor156") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41B0") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F41A0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor157") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41C0") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor158") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41D0") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F41C0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor159") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41E0") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor160") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41F0") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F41E0") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor161") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4200") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor162") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4210") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F4200") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor163") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4188") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor164") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4198") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F4188") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor165") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41A8") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor166") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41B8") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F41A8") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor167") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41C8") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor168") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41D8") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F41C8") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor169") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41E8") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor170") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F41F8") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F41E8") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor171") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4208") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor172") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4218") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F4208") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor173") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4280") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor174") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4288") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F4280") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor175") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F42C8") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor176") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F42D0") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F42C8") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor177") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F42D8") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor178") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F42E0") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F42D8") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor179") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4370") as u32, scale: 1, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor180") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4390") as u32, scale: 1, root: sv_core::sym!("Row180PhG3BankCell_0B3F4370") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor181") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F43A8") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor182") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F43B0") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F43A8") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor183") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4420") as u32, scale: 1, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor184") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4440") as u32, scale: 1, root: sv_core::sym!("Row180PhG3BankCell_0B3F4420") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor185") as u32, alias: false, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4400") as u32, scale: 0, root: 0, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    BankSite { site: sv_core::sym!("Row180PhG3BankAnchor186") as u32, alias: true, cell: sv_core::sym!("Row180PhG3BankCell_0B3F4408") as u32, scale: 0, root: sv_core::sym!("Row180PhG3BankCell_0B3F4400") as u32, parent: sv_core::sym!("Row180PhG3BankParentReturn_06326315") as u32 },
    ];
    sites.sort_unstable_by_key(|site| site.site);
    sites
});


fn c10() -> u32 {
    sv_core::sym!("Row180PhG3ProducersAnchor23") as u32
}

pub(crate) fn bank_site(site: u32) -> Option<&'static BankSite> {
    BANK_SITES
        .binary_search_by_key(&site, |s| s.site)
        .ok()
        .map(|i| &RESOLVED_BANK_SITES[i])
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
    if site == c10() {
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
        cell: temporal_cell(),
    };
    let mut registry = bank()?;
    let present = registry.resources.contains_key(&key);
    if unsafe { word(frame + 8) } != image + SHIFT + sv_core::sym!("Row180PhG3ProducersSite25")
        || unsafe { word(image + SHIFT + temporal_cell()) } != 0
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
    if unsafe { dword(image + SHIFT + temporal_index()) } != 0 {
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
            eprintln!("SkylineVice G3 {:08X} allocation returned null: {error:#}", c10());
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
            |size, generation| allocate(size, generation, site == sv_core::sym!("Row180PhG3BankAnchor27") as u32),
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
            (site, cell) if site == sv_core::sym!("Row180C07c08ReadersSite12") as u32 && cell == sv_core::sym!("Row180C07c08ReadersGlobal33") => c07_cells(),
            (site, cell) if site == sv_core::sym!("Row180C07c08ReadersSite13") as u32 && cell == sv_core::sym!("Row180C07c08ReadersGlobal34") => c08_cells(),
            (site, cell) if site == sv_core::sym!("Row180C07c08ReadersSite14") as u32 && cell == sv_core::sym!("g_weatheringIndirectArgsObject") => c09_cells(),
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
        && site == sv_core::sym!("Row180C07c08ReadersSite11") as u32
        && cell == c09_draw_args()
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
        site if site == sv_core::sym!("Row180PhG3ProbeEdgesSite13") as u32 => {
            // C06 teardown: the whole 04248F00 bank is released by 0630E970
            // (lane 0 alias test 0630E9E2 first). Native cells are null in the
            // guest; drop aliases before roots, leases keep in-flight buffers.
            let live: Vec<Key> = registry
                .resources
                .keys()
                .filter(|k| k.image == image && c06_cells().contains(&k.cell))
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
        site if site == sv_core::sym!("Row180PhG3TemporalEdgesSite21") as u32 => {
            let key = Key {
                image,
                cell: temporal_cell(),
            };
            if registry.resources.contains_key(&key) {
                ensure!(
                    unsafe { word(image + SHIFT + temporal_cell()) } == 0,
                    "temporal retirement found a conflicting guest handle"
                );
                registry.resources.remove(&key);
            }
            Ok(())
        }
        site if site == sv_core::sym!("Row180PhG3TemporalEdgesSite17") as u32 || site == sv_core::sym!("Row180PhG3TemporalEdgesSite18") as u32 || site == sv_core::sym!("Row180PhG3TemporalEdgesSite19") as u32 || site == sv_core::sym!("Row180PhG3Row180PhG3Site187") as u32 => {
            ensure!(
                !registry.resources.contains_key(&Key { image, cell: temporal_cell() }),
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
                    .any(|k| k.image == image && c06_cells().contains(&k.cell)),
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
