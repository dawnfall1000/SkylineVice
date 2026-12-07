//! Native storage for the two row 180 child-descriptor producers. Kind 0
//! replaces the stock path from ELF 0x02531862 to 0x0253189A; kind 1 is the
//! producer near ELF 0x0252C07D. The guest shell globals are only checked,
//! never published. The CPU refresh and shader binding sites are not lowered here.

use crate::sched::renderer_banks::with_startup_row180_descriptor_banks;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const ELF_TO_PE: usize = 0x10000;
static DYNAMIC_COUNT_ELF: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180DescriptorBanksDynamicCountElf"));
const BUFFERS_PER_BANK: usize = 2;

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REFUSE: u32 = 2;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum BankKind {
    Dynamic,
    Fixed,
}

impl BankKind {
    fn parse(kind: u32) -> Result<Self> {
        match kind {
            0 => Ok(Self::Dynamic),
            1 => Ok(Self::Fixed),
            _ => anyhow::bail!("unknown row 180 descriptor bank kind {kind}"),
        }
    }

    const fn shell_elf(self) -> usize {
        match self {
            Self::Dynamic => 0x0B423758,
            Self::Fixed => 0x0D6FF2F0,
        }
    }

    const fn geometry(self, dynamic_count: u32) -> Geometry {
        match self {
            // Widen before adding so an oversized guest count cannot wrap
            // to a valid-looking range before the Vulkan limits check.
            Self::Dynamic => Geometry {
                count: dynamic_count as u64 + 20,
                stride: 16,
            },
            Self::Fixed => Geometry {
                count: 0x180,
                stride: 0x200,
            },
        }
    }
}

#[derive(Clone, Copy)]
struct Geometry {
    count: u64,
    stride: u32,
}

impl Geometry {
    const fn bytes(self) -> vk::DeviceSize {
        self.count * self.stride as u64
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DescriptorBankGeneration {
    image: usize,
    kind: BankKind,
    serial: u64,
}

/// One generation owns the two distinct allocations. The caller must wait
/// for the original CPU refresh before binding and retain the lease through
/// the last GPU use. Allocation alone does not make the contents readable.
pub(crate) struct DescriptorBank {
    generation: DescriptorBankGeneration,
    geometry: Geometry,
    buffers: [OwnedBuffer; BUFFERS_PER_BANK],
}

impl DescriptorBank {
    pub(crate) fn generation(&self) -> DescriptorBankGeneration {
        self.generation
    }

    pub(crate) fn geometry(&self) -> (u64, u32) {
        (self.geometry.count, self.geometry.stride)
    }

    pub(crate) fn binding(&self, index: usize) -> Option<vk::DescriptorBufferInfo> {
        Some(
            vk::DescriptorBufferInfo::default()
                .buffer(self.buffers.get(index)?.handle())
                .offset(0)
                .range(self.geometry.bytes()),
        )
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

/// Kept by the renderer pool and cleared before teardown of its Vulkan device.
/// Clearing or retiring the registry entry stops new acquisitions; existing
/// leases must still finish before device destruction.
#[derive(Default)]
pub(crate) struct ChildDescriptorBanks {
    live: BTreeMap<(usize, BankKind), Arc<DescriptorBank>>,
    retired: BTreeSet<(usize, BankKind)>,
    last_serial: u64,
}

impl ChildDescriptorBanks {
    pub(crate) fn is_empty(&self) -> bool {
        self.live.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.live.clear();
        self.retired.clear();
    }

    fn retire(&mut self, key: (usize, BankKind)) -> u32 {
        if self.live.remove(&key).is_some() {
            self.retired.insert(key);
        }
        if self.retired.contains(&key) {
            NATIVE
        } else {
            STOCK
        }
    }

    fn status(&self, key: (usize, BankKind)) -> u32 {
        if self.live.contains_key(&key) || self.retired.contains(&key) {
            NATIVE
        } else {
            STOCK
        }
    }

    pub(crate) fn acquire(&self, image: usize, kind: u32) -> Result<Option<Arc<DescriptorBank>>> {
        Ok(self.live.get(&(image, BankKind::parse(kind)?)).cloned())
    }

    fn publish(
        &mut self,
        image: usize,
        kind: BankKind,
        geometry: Geometry,
        allocate: impl Fn() -> Result<OwnedBuffer>,
    ) -> Result<DescriptorBankGeneration> {
        let key = (image, kind);
        ensure!(
            !self.live.contains_key(&key),
            "duplicate row 180 descriptor bank"
        );
        let serial = self
            .last_serial
            .checked_add(1)
            .context("row 180 descriptor bank generation exhausted")?;
        let generation = DescriptorBankGeneration {
            image,
            kind,
            serial,
        };
        // Do not publish a partial bank: failure on either allocation drops
        // any backing already created. There are no initial source bytes.
        let buffers = [allocate()?, allocate()?];
        self.live.insert(
            key,
            Arc::new(DescriptorBank {
                generation,
                geometry,
                buffers,
            }),
        );
        self.retired.remove(&key);
        self.last_serial = serial;
        Ok(generation)
    }
}

fn global_address(image: usize, elf: usize) -> Result<usize> {
    image
        .checked_add(ELF_TO_PE + elf)
        .context("row 180 descriptor bank global address overflow")
}

/// Returns 0 for the stock path, 1 for the native bank, or 2 to refuse.
///
/// # Safety
/// The verified producer hook supplies the mapped retail PE base with
/// readable initialized globals, and excludes concurrent stock writers to
/// this kind's shell and count during the call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_descriptor_bank(
    image: usize,
    kind: u32,
) -> u32 {
    effect_bridge_result("create row 180 descriptor bank", || {
        ensure!(image != 0, "missing retail image base");
        let kind = BankKind::parse(kind)?;
        Ok(with_startup_row180_descriptor_banks(|instance: &Instance, physical, device: &Device, banks| {
            ensure!(!banks.live.contains_key(&(image, kind)), "duplicate row 180 descriptor bank {kind:?}");
            let shell = global_address(image, kind.shell_elf())?;
            // SAFETY: the hook guarantees this readable guest pointer slot.
            if unsafe { (shell as *const usize).read_unaligned() } != 0 {
                ensure!(!banks.retired.contains(&(image, kind)), "stock shell replaced a retired native bank");
                return Ok(STOCK);
            }
            let count = match kind {
                BankKind::Dynamic => {
                    let address = global_address(image, (*DYNAMIC_COUNT_ELF))?;
                    // SAFETY: the hook guarantees the initialized guest u32.
                    unsafe { (address as *const u32).read_unaligned() }
                }
                BankKind::Fixed => 0,
            };
            let geometry = kind.geometry(count);
            let bytes = geometry.bytes();
            // SAFETY: the registry accessor supplies the live matching Vulkan device tuple.
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            ensure!(bytes <= u64::from(limits.max_storage_buffer_range),
                "row 180 descriptor bank {kind:?} range {bytes:#x} exceeds Vulkan storage buffer limit {:#x}",
                limits.max_storage_buffer_range);
            // SAFETY: same matching physical device as above.
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let generation = banks.publish(image, kind, geometry, || {
                // SAFETY: memory properties belong to this device; each buffer uses its full logical size.
                unsafe {
                    OwnedBuffer::allocate(
                        device,
                        &memory,
                        bytes,
                        vk::BufferUsageFlags::STORAGE_BUFFER,
                        vk::MemoryPropertyFlags::HOST_VISIBLE,
                    )
                }
                .with_context(|| format!("allocate row 180 descriptor bank {kind:?}"))
            })?;
            eprintln!("SkylineVice retained row 180 descriptor bank {kind:?} generation {} (2 x {bytes:#x} bytes)", generation.serial);
            Ok(NATIVE)
        })?.unwrap_or(STOCK))
    }).unwrap_or(REFUSE)
}

/// Releases the registry's lease. Call at the stock teardown with new CPU
/// refreshes excluded; recorded Vulkan work must retain its own bank lease.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_row180_descriptor_bank(image: usize, kind: u32) -> u32 {
    effect_bridge_result("retire row 180 descriptor bank", || {
        ensure!(image != 0, "missing retail image base");
        let kind = BankKind::parse(kind)?;
        Ok(with_startup_row180_descriptor_banks(|_, _, _, banks| {
            Ok(banks.retire((image, kind)))
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(REFUSE)
}

/// Native ownership guard for unlowered consumers; never dereferences guest memory.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_descriptor_bank_status(image: usize, kind: u32) -> u32 {
    effect_bridge_result("check row 180 descriptor bank", || {
        ensure!(image != 0, "missing retail image base");
        let kind = BankKind::parse(kind)?;
        Ok(with_startup_row180_descriptor_banks(|_, _, _, banks| {
            Ok(banks.status((image, kind)))
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(REFUSE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_shapes() {
        assert_eq!(BankKind::Dynamic.geometry(0).bytes(), 320);
        assert_eq!(BankKind::Dynamic.geometry(5).bytes(), 400);
        assert!(BankKind::Dynamic.geometry(u32::MAX).bytes() > u64::from(u32::MAX));
        assert_eq!(BankKind::Fixed.geometry(u32::MAX).bytes(), 0x30000);
    }

    #[test]
    fn invalid_kind_refuses_before_reading_guest_memory() {
        assert_eq!(
            unsafe { skylinevice_prepare_row180_descriptor_bank(1, 2) },
            REFUSE
        );
        assert_eq!(skylinevice_retire_row180_descriptor_bank(1, 2), REFUSE);
        assert_eq!(skylinevice_row180_descriptor_bank_status(1, 2), REFUSE);
    }

    #[test]
    fn retired_banks_never_select_stock_or_allow_new_leases() -> Result<()> {
        let mut banks = ChildDescriptorBanks::default();
        let key = (1, BankKind::Dynamic);
        assert_eq!(banks.status(key), STOCK);
        banks.retired.insert(key);
        assert_eq!(banks.retire(key), NATIVE);
        assert_eq!(banks.status(key), NATIVE);
        assert!(banks.acquire(key.0, 0)?.is_none());
        assert_eq!(banks.status((key.0, BankKind::Fixed)), STOCK);
        Ok(())
    }
}
