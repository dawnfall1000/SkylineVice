//! Row 180 option-0x90 indirect roots and their separately published full views.
//! ELF root/alias pairs in index order: 041FE676/041FE6AB, 041FE7C6/041FE7EC
//! (optional), 041FE84A/041FE873, 041FF960/041FF988. These are allocation and
//! initialization cuts, not the later compute or indirect consumers.

use crate::sched::renderer_banks::with_startup_row180_tiled_raw_buffers;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::Arc;

const ELF_TO_PE: usize = 0x10000;
const STRIDE: u32 = 4;
const FORMAT: vk::Format = vk::Format::R8_UINT;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REFUSE: u32 = 2;
// Retail literal ELF 09C851A0. Verify the input, then copy the actual bytes.
const STOCK_SEED: [u8; 32] = [
    0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

type Key = (usize, Kind);

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Kind {
    First,
    Optional,
    Third,
    Fixed,
}

impl Kind {
    const ALL: [Self; 4] = [Self::First, Self::Optional, Self::Third, Self::Fixed];

    fn parse(index: u32) -> Result<Self> {
        Self::ALL
            .get(index as usize)
            .copied()
            .context("unknown row 180 tiled raw buffer index")
    }

    fn cells(self) -> [usize; 2] {
        match self {
            Self::First => [
                sv_core::sym!("Row180TiledRawBuffersCell0B9AADB8"),
                sv_core::sym!("Row180TiledRawBuffersPairsGlobal4"),
            ],
            Self::Optional => [
                sv_core::sym!("Row180TiledRawBuffersCell0B9AADD8"),
                sv_core::sym!("Row180TiledRawBuffersPairsGlobal7"),
            ],
            Self::Third => [
                sv_core::sym!("Row180TiledRawBuffersCell0B9AADC8"),
                sv_core::sym!("Row180TiledRawBuffersPairsGlobal10"),
            ],
            Self::Fixed => [
                sv_core::sym!("Row180TiledRawBuffersCell0B9AADE8"),
                sv_core::sym!("Row180TiledRawBuffersPairsGlobal13"),
            ],
        }
    }

    fn range(self, count: u32) -> Result<vk::DeviceSize> {
        let expected = if self == Self::Fixed { 0x30 } else { 8 };
        ensure!(
            count == expected,
            "unexpected raw root count {count:#x} (expected {expected:#x})"
        );
        Ok(u64::from(count) * u64::from(STRIDE))
    }

    fn seed(self, source: usize) -> Result<Option<[u8; STOCK_SEED.len()]>> {
        if self == Self::Fixed {
            ensure!(source == 0, "undefined raw root has a non-null source");
            return Ok(None);
        }

        // RCX points to context+0x90, not the image literal. Setup copies the
        // literal to context+0xc0, and writes pointer/size/null backing at
        // descriptor +0/+8/+0x10. The null backing selects allocation + copy
        // rather than borrowing memory in the stock factory.
        ensure!(source != 0, "seeded raw root has a null source");
        let expected_payload = source
            .checked_add(0x30)
            .context("raw seed address overflow")?;
        let mut header = [0; 24];
        read_guest(source, &mut header)?;
        ensure!(
            header[0..8] == expected_payload.to_le_bytes()
                && header[8..16] == (STOCK_SEED.len() as u64).to_le_bytes()
                && header[16..24] == [0; 8],
            "raw seed descriptor is not the stock inline copy recipe"
        );
        let mut bytes = [0; STOCK_SEED.len()];
        read_guest(expected_payload, &mut bytes)?;
        ensure!(
            bytes == STOCK_SEED,
            "raw seed differs from the retail literal"
        );
        Ok(Some(bytes))
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        address: *const u8,
        buffer: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}

fn read_guest(address: usize, output: &mut [u8]) -> Result<()> {
    let mut read = 0;
    // ReadProcessMemory checks readability; `output` is writable for its length.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            output.as_mut_ptr(),
            output.len(),
            &mut read,
        )
    };
    ensure!(
        ok != 0 && read == output.len(),
        "unreadable raw buffer title span at {address:#x}"
    );
    Ok(())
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
            _ => anyhow::bail!("unknown row 180 tiled raw buffer part {part}"),
        }
    }
}

struct Backing {
    buffer: OwnedBuffer,
    count: u32,
    range: vk::DeviceSize,
}

/// A full byte view over an indirect-command buffer. The root and alias have
/// distinct views of the same backing. A lease is not a GPU visibility check:
/// consumers must order subsequent writes before reads and retain the view.
pub(crate) struct TiledRawBuffer {
    device: Device,
    view: vk::BufferView,
    backing: Arc<Backing>,
}

impl TiledRawBuffer {
    fn full_view(device: &Device, backing: Arc<Backing>) -> Result<Self> {
        let info = vk::BufferViewCreateInfo::default()
            .buffer(backing.buffer.handle())
            .format(FORMAT)
            .offset(0)
            .range(backing.range);
        // SAFETY: the retained backing is bound and supports this byte view.
        let view = unsafe { device.create_buffer_view(&info, None) }
            .context("create row 180 tiled R8_UINT view")?;
        Ok(Self {
            device: device.clone(),
            view,
            backing,
        })
    }

    pub(crate) fn texel(&self) -> vk::BufferView {
        self.view
    }

    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.backing.buffer.handle()
    }

    pub(crate) fn geometry(&self) -> (u32, u32) {
        (self.backing.count, STRIDE)
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

impl Drop for TiledRawBuffer {
    fn drop(&mut self) {
        // SAFETY: frame leases defer drop through GPU use. The backing is
        // released only after the view is destroyed.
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
            "raw alias already published or retired"
        );
        let root = self.root.as_deref().context("raw root already retired")?;
        self.alias = Alias::Published(create(root)?);
        Ok(())
    }

    fn retire(&mut self, part: Part) -> Result<u32> {
        match part {
            Part::Alias => self.alias = Alias::Retired,
            Part::Root => {
                ensure!(
                    !matches!(self.alias, Alias::Published(_)),
                    "retire the raw alias before its root"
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

/// Tombstones keep unlowered readers and repeated destructors on the native
/// path after retirement. Drain frame leases before destroying the device.
#[derive(Default)]
pub(crate) struct TiledRawBuffers {
    pairs: BTreeMap<Key, Pair<TiledRawBuffer>>,
}

impl TiledRawBuffers {
    pub(crate) fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.pairs.clear();
    }
}

/// Look up a lease by original ELF cell. Never return a guest descriptor.
pub(crate) fn acquire(image: usize, slot_elf: usize) -> Result<Option<Arc<TiledRawBuffer>>> {
    let (kind, part) = Kind::ALL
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
        .context("unknown row 180 tiled raw buffer cell")?;
    Ok(with_startup_row180_tiled_raw_buffers(|_, _, _, buffers| {
        let key = (image, kind);
        let Some(pair) = buffers.pairs.get(&key) else {
            return Ok(None);
        };
        ensure!(!stock_occupied(key)?, "mixed raw buffer ownership");
        Ok(pair.acquire(part))
    })?
    .flatten())
}

fn allocate(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    count: u32,
    range: vk::DeviceSize,
    seed: Option<&[u8]>,
) -> Result<Arc<TiledRawBuffer>> {
    // SAFETY: physical belongs to instance and is the active device's adapter.
    let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
    let features = unsafe { instance.get_physical_device_format_properties(physical, FORMAT) };
    ensure!(
        range <= u64::from(limits.max_texel_buffer_elements)
            && features
                .buffer_features
                .contains(vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER),
        "row 180 tiled R8_UINT storage texel format or size unsupported ({range:#x} bytes)"
    );
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    let location = if seed.is_some() {
        vk::MemoryPropertyFlags::HOST_VISIBLE
    } else {
        vk::MemoryPropertyFlags::DEVICE_LOCAL
    };
    let usage = vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER | vk::BufferUsageFlags::INDIRECT_BUFFER;
    let mut buffer = unsafe { OwnedBuffer::allocate(device, &memory, range, usage, location) }?;
    if let Some(bytes) = seed {
        // New unmapped storage has no in-flight users. write_full flushes
        // non-coherent memory before publication and the first queue submit.
        unsafe { buffer.write_full(bytes) }?;
    }
    // Unseeded storage is never mapped, cleared or marked initialized.
    Ok(Arc::new(TiledRawBuffer::full_view(
        device,
        Arc::new(Backing {
            buffer,
            count,
            range,
        }),
    )?))
}

fn key(image: usize, index: u32) -> Result<Key> {
    ensure!(
        image != 0,
        "missing title image for row 180 tiled raw buffer"
    );
    Ok((image, Kind::parse(index)?))
}

fn stock_occupied((image, kind): Key) -> Result<bool> {
    for cell in kind.cells() {
        let address = image
            .checked_add(ELF_TO_PE + cell)
            .context("raw cell address overflow")?;
        let mut bytes = [0; 8];
        read_guest(address, &mut bytes)?;
        if bytes != [0; 8] {
            return Ok(true);
        }
    }
    Ok(false)
}

fn tri_state(op: &str, index: u32, work: impl FnOnce() -> Result<Option<u32>>) -> u32 {
    match work() {
        Ok(result) => result.unwrap_or(STOCK),
        Err(error) => {
            eprintln!("SkylineVice row 180 tiled raw buffer {index} {op}: {error:#}");
            REFUSE
        }
    }
}

/// # Safety
/// The shim passes the live retail PE base, preserves stock arguments on
/// fallback, checks the pinned option/stride/format, and passes the original
/// RCX (equal to RBX+0x90 at the first three cuts, zero at the fourth).
/// The producer must be serialized against writes to its source and cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_tiled_raw_buffer(
    image: usize,
    index: u32,
    count: u32,
    source: usize,
) -> u32 {
    tri_state("prepare", index, || {
        let key = key(image, index)?;
        with_startup_row180_tiled_raw_buffers(|instance, physical, device, buffers| {
            let prior = buffers.pairs.get(&key);
            if stock_occupied(key)? {
                ensure!(prior.is_none(), "mixed raw buffer ownership");
                return Ok(STOCK);
            }
            ensure!(
                prior.is_none_or(|pair| pair.root.is_none()),
                "duplicate raw root"
            );
            let range = key.1.range(count)?;
            let seed = key.1.seed(source)?;
            let root = allocate(
                instance,
                physical,
                device,
                count,
                range,
                seed.as_ref().map(<[u8; 32]>::as_slice),
            )?;
            buffers.pairs.insert(key, Pair::new(root));
            eprintln!(
                "SkylineVice row 180 tiled raw buffer {index} root bytes={range:#x} seeded={}",
                seed.is_some()
            );
            Ok(NATIVE)
        })
    })
}

/// # Safety
/// Pass the live retail PE base from the checked full-view producer cut;
/// calls must be serialized against stock writes to the pair's cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_row180_tiled_raw_buffer_alias(
    image: usize,
    index: u32,
) -> u32 {
    tri_state("publish alias", index, || {
        let key = key(image, index)?;
        with_startup_row180_tiled_raw_buffers(|_, _, device, buffers| {
            let Some(pair) = buffers.pairs.get_mut(&key) else {
                return Ok(STOCK);
            };
            ensure!(!stock_occupied(key)?, "mixed raw buffer ownership");
            pair.publish_alias(|root| {
                Ok(Arc::new(TiledRawBuffer::full_view(
                    device,
                    root.backing.clone(),
                )?))
            })?;
            eprintln!("SkylineVice row 180 tiled raw buffer {index} alias published");
            Ok(NATIVE)
        })
    })
}

/// # Safety
/// Pass the live retail PE base; calls must be serialized against stock writes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_tiled_raw_buffer(
    image: usize,
    index: u32,
    part: u32,
) -> u32 {
    tri_state("retire", index, || {
        let key = key(image, index)?;
        let part = Part::parse(part)?;
        with_startup_row180_tiled_raw_buffers(|_, _, _, buffers| {
            let Some(pair) = buffers.pairs.get_mut(&key) else {
                return Ok(STOCK);
            };
            ensure!(!stock_occupied(key)?, "mixed raw buffer ownership");
            pair.retire(part)
        })
    })
}

/// Ownership guard, not a content-readiness test. Pending or retired native
/// pairs still return native so unported readers cannot enter the stock path.
/// # Safety
/// Pass the live retail PE base; calls must be serialized against stock writes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_tiled_raw_buffer_status(
    image: usize,
    index: u32,
) -> u32 {
    tri_state("status", index, || {
        let key = key(image, index)?;
        with_startup_row180_tiled_raw_buffers(|_, _, _, buffers| {
            if !buffers.pairs.contains_key(&key) {
                return Ok(STOCK);
            }
            ensure!(!stock_occupied(key)?, "mixed raw buffer ownership");
            Ok(NATIVE)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_contract_distinguishes_seeded_and_undefined() {
        let mut bytes = [0u8; 0x50];
        let source = bytes.as_ptr() as usize;
        let payload = source + 0x30;
        bytes[..8].copy_from_slice(&payload.to_le_bytes());
        bytes[8..16].copy_from_slice(&32u64.to_le_bytes());
        bytes[0x30..].copy_from_slice(&STOCK_SEED);
        for index in 0..3 {
            let kind = Kind::parse(index).unwrap();
            assert_eq!(kind.range(8).unwrap(), 32);
            assert_eq!(kind.seed(source).unwrap(), Some(STOCK_SEED));
            assert!(kind.range(0x30).is_err());
            assert!(kind.seed(0).is_err());
        }
        assert_eq!(Kind::Fixed.range(0x30).unwrap(), 0xc0);
        assert_eq!(Kind::Fixed.seed(0).unwrap(), None);
        assert!(Kind::Fixed.seed(source).is_err());
        assert!(Kind::Fixed.range(8).is_err());

        let wrong_pointer = payload + 1;
        bytes[..8].copy_from_slice(&wrong_pointer.to_le_bytes());
        assert!(Kind::First.seed(source).is_err());
        bytes[..8].copy_from_slice(&payload.to_le_bytes());
        bytes[8..16].copy_from_slice(&31u64.to_le_bytes());
        assert!(Kind::First.seed(source).is_err());
        bytes[8..16].copy_from_slice(&32u64.to_le_bytes());
        bytes[16] = 1;
        assert!(Kind::First.seed(source).is_err());
        bytes[16] = 0;
        bytes[0x30] = 1;
        assert!(Kind::First.seed(source).is_err());
    }

    #[test]
    fn published_alias_blocks_root_retirement_and_leases_survive() {
        let mut pair = Pair::new(Arc::new(1));
        assert!(
            pair.publish_alias(|_| anyhow::bail!("view creation failed"))
                .is_err()
        );
        assert!(pair.acquire(Part::Alias).is_none());
        pair.publish_alias(|_| Ok(Arc::new(2))).unwrap();
        assert!(pair.publish_alias(|_| unreachable!()).is_err());
        assert!(pair.retire(Part::Root).is_err());
        let alias = pair.acquire(Part::Alias).unwrap();
        assert_eq!(pair.retire(Part::Alias).unwrap(), NATIVE);
        assert_eq!(pair.retire(Part::Root).unwrap(), NATIVE);
        assert_eq!(pair.retire(Part::Root).unwrap(), NATIVE);
        assert!(pair.acquire(Part::Root).is_none());
        assert!(pair.acquire(Part::Alias).is_none());
        assert!(pair.publish_alias(|_| unreachable!()).is_err());
        assert_eq!(*alias, 2);
    }
}
