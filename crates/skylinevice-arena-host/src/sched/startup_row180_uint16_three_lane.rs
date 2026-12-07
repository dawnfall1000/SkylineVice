//! Row 180 primary stream at ELF 0x0E4B53C8 (not the stride-two siblings).
//! Owns the cold roots/views and cache only. No guest GPU object is fabricated
//! and no native handle is exposed to recording while the consumers are guarded.

use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::sync::{Arc, Mutex};

const PE: usize = 0x10000;
const SHELL: usize = 0x0e4b_53c8;
const MAP: usize = 0x0e4b_53d0;
const CACHE: usize = 0x0e4b_5418;
static ROW_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180ComputeGraphAnchorsAnchor11"));
static FACTORY_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Uint16ThreeLaneFactoryReturn"));
static ROOTS: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180Uint16ThreeLaneRoot") as u32);
static ALIASES: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180Uint16ThreeLaneStartupAnchor3") as u32);
static PREWARM: std::sync::LazyLock<[u32; LANES]> = std::sync::LazyLock::new(|| {
    [sv_core::sym!("Row180Uint16ThreeLaneStartupAnchor4") as u32, sv_core::sym!("Row180Uint16ThreeLaneStartupAnchor5") as u32, sv_core::sym!("Row180Uint16ThreeLaneStartupAnchor6") as u32]
});
static MAP_GUARD: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180Uint16ThreeLaneGuardsAnchor7") as u32);
static READER_GUARD: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180Uint16ThreeLaneGuardsAnchor8") as u32);
static RETIRE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180Uint16ThreeLaneRetireAnchor2") as u32);

const LANES: usize = 3;
const MODE: u32 = 3;
const ELEMENTS: u32 = 0x3598;
const LOGICAL_BYTES: u64 = ELEMENTS as u64 * 2;
const ALLOCATION_BYTES: u64 = LOGICAL_BYTES.next_multiple_of(128);
const PACKED_TEXELS: u32 = (LOGICAL_BYTES / 8) as u32;
const EXPLICIT_FORMAT: vk::Format = vk::Format::R16_UINT;
// Retail selector 0xC -> AGC 0x45 / routing 0xFAC; the pinned RDNA
// BufferFormat.hpp identifies 69 as four 16-bit UINT components.
const PACKED_SELECTOR: u32 = 0xc;
const PACKED_FORMAT: vk::Format = vk::Format::R16G16B16A16_UINT;
// Construct typed views; do not infer storage-write access or add descriptors.
const USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;

struct View {
    device: Device,
    handle: vk::BufferView,
    backing: Arc<OwnedBuffer>,
}

impl View {
    fn new(device: &Device, backing: &Arc<OwnedBuffer>, format: vk::Format) -> Result<Self> {
        let desc = vk::BufferViewCreateInfo::default()
            .buffer(backing.handle())
            .format(format)
            .offset(0)
            .range(LOGICAL_BYTES);
        // SAFETY: the owner checked format support, range and alignment;
        // backing is bound and lives at least as long as this view.
        let handle = unsafe { device.create_buffer_view(&desc, None) }
            .with_context(|| format!("create row 180 primary {format:?} view"))?;
        Ok(Self {
            device: device.clone(),
            handle,
            backing: backing.clone(),
        })
    }
}

impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: nothing can record these views yet; destroy before backing.
        unsafe { self.device.destroy_buffer_view(self.handle, None) };
    }
}

struct Lane {
    inline: View,
}

impl Lane {
    fn allocate(device: &Device, memory: &vk::PhysicalDeviceMemoryProperties) -> Result<Self> {
        // SAFETY: memory properties belong to this device. The guest CPU writer
        // will require host visibility, but this phase never maps or seeds it.
        let backing = Arc::new(unsafe {
            OwnedBuffer::allocate(
                device,
                memory,
                ALLOCATION_BYTES,
                USAGE,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?
        });
        Ok(Self {
            inline: View::new(device, &backing, EXPLICIT_FORMAT)?,
        })
    }
}

fn allocate(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
) -> Result<[Lane; LANES]> {
    // SAFETY: with_startup_device passes the paired instance and physical device.
    let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
    for (format, count) in [(EXPLICIT_FORMAT, ELEMENTS), (PACKED_FORMAT, PACKED_TEXELS)] {
        let properties =
            unsafe { instance.get_physical_device_format_properties(physical, format) };
        ensure!(
            properties
                .buffer_features
                .contains(vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER)
                && count <= limits.max_texel_buffer_elements,
            "row 180 primary {format:?} texel view unsupported"
        );
    }
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    // A failed ordinal drops all preceding roots before publishing any bank.
    Ok([
        Lane::allocate(device, &memory)?,
        Lane::allocate(device, &memory)?,
        Lane::allocate(device, &memory)?,
    ])
}

struct Binding {
    explicit: Arc<View>,
    packed: View,
    byte_offset: u32,
    selector: u32,
}

struct Bank {
    image: usize,
    shell: usize,
    bindings: [Option<Binding>; LANES],
    aliases: Option<[Arc<View>; LANES]>,
    // None marks a true nullable allocation failure, not stock ownership.
    lanes: Option<[Lane; LANES]>,
}

static BANK: Mutex<Option<Bank>> = Mutex::new(None);

fn registration_slot<T>(
    slots: &mut [Option<T>; LANES],
    lane: usize,
    offset: u32,
) -> Result<&mut Option<T>> {
    ensure!(
        lane < LANES && offset == 0,
        "invalid row 180 primary prewarm lane or offset"
    );
    ensure!(
        slots[..lane].iter().all(Option::is_some) && slots[lane].is_none(),
        "duplicate or out-of-order row 180 primary cache registration"
    );
    Ok(&mut slots[lane])
}

impl Bank {
    fn check_device(&self, device: &Device) -> Result<()> {
        if let Some(lanes) = &self.lanes {
            ensure!(
                lanes[0].inline.device.handle() == device.handle(),
                "row 180 primary device changed"
            );
        }
        Ok(())
    }

    fn publish_aliases(&mut self, device: &Device) -> Result<()> {
        self.check_device(device)?;
        ensure!(
            self.aliases.is_none(),
            "duplicate row 180 primary explicit views"
        );
        let lanes = self
            .lanes
            .as_ref()
            .context("missing row 180 primary roots")?;
        let view =
            |i: usize| View::new(device, &lanes[i].inline.backing, EXPLICIT_FORMAT).map(Arc::new);
        self.aliases = Some([view(0)?, view(1)?, view(2)?]);
        Ok(())
    }

    fn prewarm(&mut self, device: &Device, lane: usize, byte_offset: u32) -> Result<()> {
        self.check_device(device)?;
        let slot = registration_slot(&mut self.bindings, lane, byte_offset)?;
        let explicit = Arc::clone(
            &self
                .aliases
                .as_ref()
                .context("missing row 180 primary explicit views")?[lane],
        );
        let packed = View::new(device, &explicit.backing, PACKED_FORMAT)?;
        // This is the cache: persist the explicit identity and its separate
        // packed alias in the actual lane slot. No title scratch/descriptor writes.
        *slot = Some(Binding {
            explicit,
            packed,
            byte_offset,
            selector: PACKED_SELECTOR,
        });
        Ok(())
    }

    fn retire(&mut self, device: &Device) -> Result<()> {
        self.check_device(device)?;
        for (lane, binding) in self.bindings.iter().enumerate() {
            if let Some(binding) = binding {
                ensure!(
                    binding.byte_offset == 0
                        && binding.selector == PACKED_SELECTOR
                        && self
                            .aliases
                            .as_ref()
                            .is_some_and(|aliases| Arc::ptr_eq(&aliases[lane], &binding.explicit))
                        && Arc::ptr_eq(&binding.explicit.backing, &binding.packed.backing),
                    "row 180 primary cache identity changed"
                );
            }
        }
        // No GPU recording has access to these resources; do not reuse this as
        // GPU retirement once lane/generation leases are exposed to a recorder.
        for binding in &mut self.bindings {
            drop(binding.take());
        }
        drop(self.aliases.take());
        drop(self.lanes.take());
        Ok(())
    }
}

const STOCK: u32 = 0;
const DONE: u32 = 1;
const REJECT: u32 = 2;
const ROOT_FAILED: u32 = 3;

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    // SAFETY: only called on the checked title frame, spill, image or shell.
    unsafe { ((base + offset) as *const T).read_unaligned() }
}

/// Byte-checked dedicated hooks only; never called through the shared binder.
/// Returns 0 to replay stock, 1 for native completion, 2 to trap, 3 to return
/// AL=false from the root factory (and run the stock caller diagnostic).
///
/// # Safety
/// The emitter passes the mapped title image, _SAVE spill address, original
/// RBP and RBX. The dedicated sites prove readable inputs and shell ownership.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_uint16_three_lane(
    image: usize,
    site: u32,
    saved: usize,
    frame: usize,
    rbx: usize,
) -> u32 {
    effect_bridge_result("row 180 primary UINT16 owner", || {
        let at = |elf| image + PE + elf;
        let arg = |offset| unsafe { read::<usize>(saved, offset) };
        let shell_cell = || unsafe { read::<usize>(at(SHELL), 0) };
        let cache_empty = || unsafe { read::<[u64; 2]>(at(CACHE), 0) == [0; 2] };
        let mut slot = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("row 180 primary bank lock poisoned"))?;

        if site == (*ROOTS) {
            let shell = arg(0x20); // RDI, also RBX in this factory.
            ensure!(
                slot.is_none() && shell_cell() == 0 && cache_empty() && shell != 0 && shell == rbx,
                "row 180 primary factory identity changed"
            );
            ensure!(
                unsafe { read::<usize>(frame, 8) } == at(*FACTORY_RETURN)
                    && unsafe { read::<usize>(read::<usize>(frame, 0), 8) } == at(*ROW_RETURN),
                "unexpected row 180 primary factory caller"
            );
            ensure!(
                [
                    arg(0x28),
                    arg(0x30),
                    arg(0x38),
                    arg(0x18),
                    arg(0x10),
                    arg(0xd0),
                    arg(0xd8),
                    arg(0xe0)
                ] == [MODE as usize, ELEMENTS as usize, 2, 1, 0, 0x88, 0xff, 0x39]
                    && unsafe { read::<[u64; 11]>(shell, 0) } == [0; 11],
                "row 180 primary root recipe or shell changed"
            );
            let lanes = match with_startup_device(allocate) {
                Ok(lanes) => Some(lanes),
                Err(error)
                    if matches!(
                        error.downcast_ref::<vk::Result>().copied(),
                        Some(
                            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                                | vk::Result::ERROR_TOO_MANY_OBJECTS
                        )
                    ) =>
                {
                    eprintln!(
                        "SkylineVice row 180 primary root allocation returned false: {error:#}"
                    );
                    None
                }
                Err(error) => return Err(error),
            };
            // SAFETY: the checked fresh 0x58-byte shell belongs to this caller.
            // Keep the stock mode and let stock publish the shell and scalars.
            unsafe { ((shell + 0x18) as *mut u32).write_unaligned(MODE) };
            let status = if lanes.is_some() { DONE } else { ROOT_FAILED };
            *slot = Some(Bank {
                image,
                shell,
                bindings: std::array::from_fn(|_| None),
                aliases: None,
                lanes,
            });
            return Ok(status);
        }

        let Some(bank) = slot.as_mut() else {
            ensure!(
                [(*MAP_GUARD), (*READER_GUARD), (*RETIRE)].contains(&site),
                "missing row 180 primary native owner"
            );
            return Ok(STOCK);
        };
        let shell = bank.shell;
        ensure!(
            bank.image == image && cache_empty(),
            "row 180 primary image or cache ownership changed"
        );
        ensure!(
            unsafe { read::<[u64; LANES]>(shell, 0) } == [0; LANES]
                && unsafe { read::<u32>(shell, 0x18) } == MODE
                && unsafe { read::<[u64; LANES]>(shell, 0x40) } == [0; LANES],
            "row 180 primary guest root/view fields changed"
        );

        match site {
            s if s == (*ALIASES) => {
                ensure!(
                    shell == arg(0x20)
                        && shell == rbx
                        && shell_cell() == 0
                        && unsafe { read::<usize>(frame, 8) } == at(*FACTORY_RETURN)
                        && unsafe { read::<usize>(read::<usize>(frame, 0), 8) } == at(*ROW_RETURN),
                    "unexpected row 180 primary explicit view caller"
                );
                with_startup_device(|_, _, device| bank.publish_aliases(device))?;
            }
            s if s == (*MAP_GUARD) || s == (*READER_GUARD) => {
                ensure!(
                    shell_cell() == shell && arg(0x20) == shell,
                    "row 180 primary consumer owner changed"
                );
                if site == (*MAP_GUARD) {
                    ensure!(
                        arg(0x28) == at(MAP),
                        "row 180 primary map destination changed"
                    );
                }
                anyhow::bail!(
                    "row 180 primary unlowered {} at ELF {site:08X}",
                    if site == (*MAP_GUARD) {
                        "CPU map/writer"
                    } else {
                        "batch view/recording"
                    }
                );
            }
            s if s == (*RETIRE) => {
                ensure!(
                    shell_cell() == shell && unsafe { read::<usize>(at(MAP), 0) } == 0,
                    "row 180 primary teardown encountered a changed owner or open map"
                );
                if bank.lanes.is_some() {
                    with_startup_device(|_, _, device| bank.retire(device))?;
                }
                *slot = None;
                return Ok(STOCK); // Stock still frees the CPU sidecar/shell and clears the cell.
            }
            _ => {
                let lane = PREWARM
                    .iter()
                    .position(|&cut| cut == site)
                    .context("unknown row 180 primary cut")?;
                ensure!(
                    shell_cell() == shell
                        && arg(0x20) == frame - 0x48
                        && arg(0x28) == at(CACHE)
                        && arg(0x30) == 0
                        && unsafe { read::<usize>(frame, 8) } == at(*ROW_RETURN),
                    "row 180 primary prewarm caller/cache changed"
                );
                // ECX is a byte offset; the stock caller supplies zero.
                with_startup_device(|_, _, device| bank.prewarm(device, lane, arg(0x38) as u32))?;
            }
        }
        Ok(DONE)
    })
    .unwrap_or(REJECT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_is_exact_and_packed_view_does_not_cover_padding() {
        assert_eq!(
            (LANES, MODE, ELEMENTS, LOGICAL_BYTES, ALLOCATION_BYTES),
            (3, 3, 0x3598, 0x6b30, 0x6b80)
        );
        assert_eq!(PACKED_TEXELS, 0xd66);
        assert_eq!(
            (PACKED_SELECTOR, EXPLICIT_FORMAT, PACKED_FORMAT),
            (0xc, vk::Format::R16_UINT, vk::Format::R16G16B16A16_UINT)
        );
    }

    #[test]
    fn prewarms_are_persistent_distinct_ordered_and_offset_zero() -> Result<()> {
        let mut slots = [None; LANES];
        assert!(registration_slot(&mut slots, 1, 0).is_err());
        assert!(registration_slot(&mut slots, 0, 2).is_err());
        for (lane, binding) in [0xa, 0xb, 0xc].into_iter().enumerate() {
            *registration_slot(&mut slots, lane, 0)? = Some(binding);
        }
        assert_eq!(slots, [Some(0xa), Some(0xb), Some(0xc)]);
        assert!(registration_slot(&mut slots, 0, 0).is_err());
        assert!(registration_slot(&mut slots, 3, 0).is_err());
        Ok(())
    }
}
