//! Row 180 tiled storage roots and their separately published full aliases.
//! The root factory inputs at ELF 0x041FD1AF, 0x041FD22D, 0x041FD2A1 and
//! 0x041FFBCE have no initial source. The alias producers (including
//! 0x041FD25B, 0x041FD2C9 and 0x041FFBF9) do not write the backing either.
//! This module lowers allocation/view creation only, not the first data writer
//! or any reader. The stock global cells stay unmodified on the native path.

use crate::sched::renderer_banks::with_startup_row180_tiled_buffers;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::Arc;

const ELF_TO_PE: usize = 0x10000;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REFUSE: u32 = 2;
const STRIDE: u32 = 4;
const FORMAT: vk::Format = vk::Format::R32_UINT;

type Key = (usize, Kind);

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Kind {
    First,
    Second,
    Third,
    Fixed,
}

impl Kind {
    fn parse(index: u32) -> Result<Self> {
        match index {
            0 => Ok(Self::First),
            1 => Ok(Self::Second),
            2 => Ok(Self::Third),
            3 => Ok(Self::Fixed),
            _ => anyhow::bail!("unknown row 180 tiled buffer index {index}"),
        }
    }

    const fn cells(self) -> [usize; 2] {
        match self {
            Self::First => [0x0D6F_F2F8, 0x0B9A_AB00],
            Self::Second => [0x0BF6_DD40, 0x0B9A_AB08],
            Self::Third => [0x0BF0_3170, 0x0B9A_AB10],
            Self::Fixed => [0x0D6F_F318, 0x0B9A_AED0],
        }
    }

    fn range(self, count: u32) -> Result<vk::DeviceSize> {
        let valid = count != 0
            && match self {
                Self::First | Self::Second => count % 416 == 0,
                Self::Third => count % 13 == 0,
                Self::Fixed => count == 0x5dc00,
            };
        ensure!(valid, "unexpected row 180 tiled buffer count {count:#x}");
        Ok(u64::from(count) * u64::from(STRIDE))
    }
}

#[derive(Clone, Copy)]
enum Part {
    Alias,
    Root,
}

impl Part {
    fn parse(part: u32) -> Result<Self> {
        match part {
            0 => Ok(Self::Alias),
            1 => Ok(Self::Root),
            _ => anyhow::bail!("unknown row 180 tiled buffer part {part}"),
        }
    }
}

struct Backing {
    buffer: OwnedBuffer,
    count: u32,
    range: vk::DeviceSize,
}

/// One full R32_UINT storage view. Root and alias are distinct Vulkan views
/// of one backing; different roots always have separate allocations.
/// A lease guarantees lifetime, not initialized contents or visibility.
/// Consumers must order the real writer and retain the lease through GPU use.
pub(crate) struct TiledBuffer {
    device: Device,
    view: vk::BufferView,
    backing: Arc<Backing>,
}

impl TiledBuffer {
    fn full_view(device: &Device, backing: Arc<Backing>) -> Result<Self> {
        let info = vk::BufferViewCreateInfo::default()
            .buffer(backing.buffer.handle())
            .format(FORMAT)
            .offset(0)
            .range(backing.range);
        // The backing is bound and lives at least as long as this view.
        let view = unsafe { device.create_buffer_view(&info, None) }
            .context("create row 180 tiled R32_UINT storage view")?;
        Ok(Self {
            device: device.clone(),
            view,
            backing,
        })
    }

    pub(crate) fn texel(&self) -> vk::BufferView {
        self.view
    }

    /// CS277 uses the texel view. PS344 atomics use the same bytes as storage.
    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.backing.buffer.handle()
    }

    pub(crate) fn geometry(&self) -> (u32, u32) {
        (self.backing.count, STRIDE)
    }

    pub(crate) fn byte_range(&self) -> vk::DeviceSize {
        self.backing.range
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

impl Drop for TiledBuffer {
    fn drop(&mut self) {
        // Frame leases defer destruction until GPU completion. The view drops
        // before its backing field releases the allocation.
        unsafe { self.device.destroy_buffer_view(self.view, None) };
    }
}

enum Alias<T> {
    Pending,
    Published(Arc<T>),
    Retired,
}

struct Pair<T> {
    alias: Alias<T>,
    root: Option<Arc<T>>,
}

impl<T> Pair<T> {
    fn new(root: Arc<T>) -> Self {
        Self {
            alias: Alias::Pending,
            root: Some(root),
        }
    }

    fn publish_alias(&mut self, create: impl FnOnce(&T) -> Result<Arc<T>>) -> Result<()> {
        ensure!(
            matches!(self.alias, Alias::Pending),
            "row 180 tiled alias already published or retired"
        );
        let root = self
            .root
            .as_deref()
            .context("row 180 tiled root already retired")?;
        self.alias = Alias::Published(create(root)?);
        Ok(())
    }

    fn retire(&mut self, part: Part) -> Result<u32> {
        match part {
            Part::Alias => self.alias = Alias::Retired,
            Part::Root => {
                ensure!(
                    !matches!(self.alias, Alias::Published(_)),
                    "retire the row 180 tiled alias before its root"
                );
                self.root.take();
            }
        }
        Ok(NATIVE)
    }

    fn acquire(&self, part: Part) -> Option<Arc<T>> {
        match part {
            Part::Root => self.root.clone(),
            Part::Alias => match &self.alias {
                Alias::Published(alias) => Some(alias.clone()),
                Alias::Pending | Alias::Retired => None,
            },
        }
    }
}

/// Device-owned registry. Retired entries remain as tombstones so a repeated
/// destructor or unsupported reader cannot mistake a native pair for stock.
/// Drain recording/submission leases before destroying the renderer device.
#[derive(Default)]
pub(crate) struct TiledBuffers {
    pairs: BTreeMap<Key, Pair<TiledBuffer>>,
}

impl TiledBuffers {
    pub(crate) fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.pairs.clear();
    }
}

/// Acquire a published owner by its original ELF global cell, not a guest
/// descriptor. Retiring the slot stops acquisition but preserves open leases.
pub(crate) fn acquire(image: usize, slot_elf: usize) -> Result<Option<Arc<TiledBuffer>>> {
    let (kind, part) = [Kind::First, Kind::Second, Kind::Third, Kind::Fixed]
        .into_iter()
        .find_map(|kind| {
            let [root, alias] = kind.cells();
            if root == slot_elf {
                Some((kind, Part::Root))
            } else if alias == slot_elf {
                Some((kind, Part::Alias))
            } else {
                None
            }
        })
        .context("unknown row 180 tiled buffer cell")?;
    Ok(with_startup_row180_tiled_buffers(|_, _, _, banks| {
        Ok(banks
            .pairs
            .get(&(image, kind))
            .and_then(|pair| pair.acquire(part)))
    })?
    .flatten())
}

/// Admit the mask job only with all three alias publications live, or with
/// none of the three pairs owned. Check the bank in one transaction so a
/// pending alias or a retired tombstone cannot be mistaken for stock.
///
/// # Safety
/// `image` is the mapped retail PE on the engine path serialized against
/// the three pairs' publication and retirement.
pub(crate) unsafe fn mask_aliases_published(image: usize) -> Result<bool> {
    ensure!(image != 0, "missing title image for tile mask publication");
    Ok(with_startup_row180_tiled_buffers(|_, _, _, bank| {
        let keys = [Kind::First, Kind::Second, Kind::Third].map(|kind| (image, kind));
        if keys.iter().all(|key| !bank.pairs.contains_key(key)) {
            return Ok(false);
        }
        for key in keys {
            let [_, cell] = key.1.cells();
            let pair = bank.pairs.get(&key).with_context(|| {
                format!("mixed stock/native tile mask aliases: no owner for {cell:#x}")
            })?;
            ensure!(
                matches!(&pair.alias, Alias::Published(_)) && pair.root.is_some(),
                "tile mask alias {cell:#x} pending or retired"
            );
            // SAFETY: the caller lends the retail image and the serialized
            // engine publication path. Both guest cells must still be null.
            ensure!(
                !unsafe { stock_occupied(key) }?,
                "mixed stock/native tile mask cells for {cell:#x}"
            );
        }
        Ok(true)
    })?
    .unwrap_or(false))
}

fn allocate(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    count: u32,
    range: vk::DeviceSize,
) -> Result<Arc<TiledBuffer>> {
    // These are the physical device from which the active device was made.
    let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
    let features = unsafe { instance.get_physical_device_format_properties(physical, FORMAT) };
    ensure!(
        count <= limits.max_texel_buffer_elements
            && features
                .buffer_features
                .contains(vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER),
        "row 180 tiled storage texel format or range unsupported ({count:#x} elements)"
    );
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    // No map, upload, clear, or implicit content-readiness transition.
    let buffer = unsafe {
        OwnedBuffer::allocate(
            device,
            &memory,
            range,
            vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER
                | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )
    }?;
    Ok(Arc::new(TiledBuffer::full_view(
        device,
        Arc::new(Backing {
            buffer,
            count,
            range,
        }),
    )?))
}

fn key(image: usize, index: u32) -> Result<Key> {
    ensure!(image != 0, "missing title image for row 180 tiled buffer");
    Ok((image, Kind::parse(index)?))
}

/// The validated producer shim must pass the mapped retail image base and
/// invoke on the engine path serialized against writes to the pair's cells.
unsafe fn stock_occupied((image, kind): Key) -> Result<bool> {
    for cell in kind.cells() {
        let address = image
            .checked_add(ELF_TO_PE + cell)
            .context("row 180 tiled buffer cell address overflow")?;
        // SAFETY: the shim guarantees both cells are readable in the retail PE.
        if unsafe { (address as *const usize).read_unaligned() } != 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

fn tri_state(op: &str, index: u32, work: impl FnOnce() -> Result<Option<u32>>) -> u32 {
    match work() {
        Ok(result) => result.unwrap_or(STOCK),
        Err(error) => {
            eprintln!("SkylineVice row 180 tiled buffer {index} {op}: {error:#}");
            REFUSE
        }
    }
}

/// # Safety
/// `image` must be the live retail PE base. The shim verifies the producer
/// and null source and passes the actual element count (already multiplied).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_tiled_buffer(
    image: usize,
    index: u32,
    count: u32,
) -> u32 {
    tri_state("prepare", index, || {
        let key = key(image, index)?;
        with_startup_row180_tiled_buffers(|instance, physical, device, banks| {
            let prior = banks.pairs.get(&key);
            if unsafe { stock_occupied(key) }? {
                ensure!(prior.is_none(), "mixed row 180 tiled buffer ownership");
                return Ok(STOCK);
            }
            ensure!(
                prior.is_none_or(|pair| pair.root.is_none()),
                "duplicate row 180 tiled root"
            );
            let range = key.1.range(count)?;
            let root = allocate(instance, physical, device, count, range)?;
            banks.pairs.insert(key, Pair::new(root));
            Ok(NATIVE)
        })
    })
}

/// # Safety
/// `image` must be the live retail PE base. The shim verifies the alias producer
/// and its full-range recipe before entering this cut.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_row180_tiled_buffer_alias(
    image: usize,
    index: u32,
) -> u32 {
    tri_state("publish alias", index, || {
        let key = key(image, index)?;
        with_startup_row180_tiled_buffers(|_, _, device, banks| {
            let Some(pair) = banks.pairs.get_mut(&key) else {
                return Ok(STOCK);
            };
            ensure!(
                !unsafe { stock_occupied(key) }?,
                "mixed row 180 tiled buffer ownership"
            );
            pair.publish_alias(|root| {
                Ok(Arc::new(TiledBuffer::full_view(
                    device,
                    root.backing.clone(),
                )?))
            })?;
            Ok(NATIVE)
        })
    })
}

/// # Safety
/// `image` must be the live retail PE base; the corresponding engine cell
/// must not change concurrently with this call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_tiled_buffer(
    image: usize,
    index: u32,
    part: u32,
) -> u32 {
    tri_state("retire", index, || {
        let key = key(image, index)?;
        let part = Part::parse(part)?;
        with_startup_row180_tiled_buffers(|_, _, _, banks| {
            let Some(pair) = banks.pairs.get_mut(&key) else {
                return Ok(STOCK);
            };
            ensure!(
                !unsafe { stock_occupied(key) }?,
                "mixed row 180 tiled buffer ownership"
            );
            pair.retire(part)
        })
    })
}

/// Ownership guard (not a content-readiness test). Returns native even for
/// an unpublished alias or after retirement to keep unlowered readers guarded.
/// # Safety
/// `image` must be the live retail PE base; its cells must not change concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_tiled_buffer_status(
    image: usize,
    index: u32,
) -> u32 {
    tri_state("status", index, || {
        let key = key(image, index)?;
        with_startup_row180_tiled_buffers(|_, _, _, banks| {
            if !banks.pairs.contains_key(&key) {
                return Ok(STOCK);
            }
            ensure!(
                !unsafe { stock_occupied(key) }?,
                "mixed row 180 tiled buffer ownership"
            );
            Ok(NATIVE)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_counts_define_full_texel_ranges() {
        assert_eq!(Kind::First.range(416 * 37).unwrap(), 416 * 37 * 4);
        assert_eq!(Kind::Second.range(416 * 7).unwrap(), 416 * 7 * 4);
        assert_eq!(Kind::Third.range(13 * 37).unwrap(), 13 * 37 * 4);
        assert_eq!(Kind::Fixed.range(0x5dc00).unwrap(), 0x5dc00 * 4);
        assert!(Kind::First.range(0).is_err());
        assert!(Kind::Third.range(14).is_err());
        assert!(Kind::Fixed.range(416).is_err());
        let large = u32::MAX - u32::MAX % 416;
        assert_eq!(Kind::First.range(large).unwrap(), u64::from(large) * 4);
    }

    #[test]
    fn aliases_retire_before_root_and_recording_leases_survive() {
        let root = Arc::new(1);
        let mut pair = Pair::new(root.clone());
        let alias = Arc::new(2);
        pair.publish_alias(|_| Ok(alias.clone())).unwrap();
        assert!(pair.retire(Part::Root).is_err());
        assert_eq!(pair.retire(Part::Alias).unwrap(), NATIVE);
        assert_eq!(pair.retire(Part::Alias).unwrap(), NATIVE);
        assert!(pair.acquire(Part::Alias).is_none());
        assert!(pair.publish_alias(|_| Ok(alias.clone())).is_err());
        assert_eq!(pair.retire(Part::Root).unwrap(), NATIVE);
        assert_eq!(pair.retire(Part::Root).unwrap(), NATIVE);
        assert!(pair.acquire(Part::Root).is_none());
        assert_eq!(Arc::strong_count(&root), 1);
        assert_eq!(Arc::strong_count(&alias), 1);
    }

    #[test]
    fn failed_view_leaves_root_intact_and_retryable() {
        let mut pair = Pair::new(Arc::new(1));
        assert!(
            pair.publish_alias(|_| anyhow::bail!("view creation failed"))
                .is_err()
        );
        assert!(pair.acquire(Part::Alias).is_none());
        assert_eq!(*pair.acquire(Part::Root).unwrap(), 1);
        pair.publish_alias(|_| Ok(Arc::new(2))).unwrap();
        assert_eq!(*pair.acquire(Part::Alias).unwrap(), 2);
    }
}
