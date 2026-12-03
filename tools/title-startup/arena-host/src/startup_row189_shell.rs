use crate::renderer_memory::with_startup_device;
use crate::startup_font_atlas::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const STRIDE: u32 = 0xa4;
const BANK_COUNT: usize = 3;
const MODE: u32 = 2;
const MODE_OFFSET: usize = 0x18;
const FULL_VIEW_OFFSET: usize = 0x40;

type ShellKey = (usize, usize);
static SHELLS: Mutex<BTreeMap<ShellKey, Option<Arc<Row189Shell>>>> = Mutex::new(BTreeMap::new());

struct Bank {
    buffer: OwnedBuffer,
    mapped: usize,
}

pub(crate) struct Row189Shell {
    banks: [Bank; BANK_COUNT],
    views: Vec<vk::DescriptorBufferInfo>,
    bytes: u32,
}

impl Row189Shell {
    fn create(bytes: u32) -> Result<Result<Self>> {
        with_startup_device(|instance, physical, device| {
            let backing = || unsafe {
                let limits = instance.get_physical_device_properties(physical).limits;
                let memory = instance.get_physical_device_memory_properties(physical);
                ensure!(bytes != 0, "row 189 shell has zero backing bytes");
                ensure!(
                    bytes <= limits.max_storage_buffer_range,
                    "row 189 shell exceeds the device storage buffer range"
                );
                // Stock flag 0x08 rounds the backing allocation to 0x80 bytes.
                // The inline and full views both cover only count * stride.
                let allocation_bytes = u64::from(bytes).next_multiple_of(0x80);
                let create_bank = || {
                    let mut buffer = OwnedBuffer::allocate(
                        device,
                        &memory,
                        allocation_bytes,
                        vk::BufferUsageFlags::STORAGE_BUFFER,
                        vk::MemoryPropertyFlags::HOST_VISIBLE
                            | vk::MemoryPropertyFlags::HOST_COHERENT,
                    )?;
                    let mapped = buffer.map_coherent()?.addr();
                    Ok::<_, anyhow::Error>(Bank { buffer, mapped })
                };
                let banks = [create_bank()?, create_bank()?, create_bank()?];
                Ok::<_, anyhow::Error>(banks)
            };
            Ok(backing().map(|banks| {
                let mut shell = Self {
                    banks,
                    views: Vec::new(),
                    bytes,
                };
                // ELF 0395040A / 03950434 / 0395045B each allocate a full view.
                // The first null ends view creation while keeping all backings.
                for (index, bank) in shell.banks.iter().enumerate() {
                    if let Err(error) = shell.views.try_reserve_exact(1) {
                        eprintln!("SkylineVice row 189 shell full view {index}: {error}");
                        break;
                    }
                    shell.views.push(shell.binding_for(bank));
                }
                shell
            }))
        })
    }

    fn binding_for(&self, bank: &Bank) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(bank.buffer.handle())
            .range(u64::from(self.bytes))
    }

    pub(crate) fn inline_binding(&self, index: usize) -> Option<vk::DescriptorBufferInfo> {
        self.banks.get(index).map(|bank| self.binding_for(bank))
    }

    pub(crate) fn full_view(&self, index: usize) -> Option<vk::DescriptorBufferInfo> {
        self.views.get(index).copied()
    }

    /// The caller must own CPU access to this bank and keep this lease through
    /// the CPU access. A frame submission must keep a lease through completion.
    pub(crate) unsafe fn mapped_bank(&self, index: usize) -> Option<(*mut u8, u32)> {
        self.banks
            .get(index)
            .map(|bank| (bank.mapped as *mut u8, self.bytes))
    }
}

/// Outer None denotes a stock shell. Inner None denotes stock's all-null
/// backing outcome. Retain the Arc with recorded work until its fence signals.
pub(crate) fn acquire_row189_shell(image: usize, shell: usize) -> Option<Option<Arc<Row189Shell>>> {
    SHELLS.lock().ok()?.get(&(image, shell)).cloned()
}

/// At 06203451, the selected stock mapper expects console child descriptors.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_can_map_startup_row189_shell(image: usize, shell: usize) -> bool {
    effect_bridge_result("map startup row 189 shell", || {
        let shells = SHELLS
            .lock()
            .map_err(|_| anyhow::anyhow!("row 189 shell lock poisoned"))?;
        ensure!(
            !shells.contains_key(&(image, shell)),
            "native row 189 shell needs the frame-map consumer"
        );
        Ok(true)
    })
    .unwrap_or(false)
}

/// ELF 039503CF, only for the 03950049 caller. The attacher keeps the guest
/// shell allocation and publication. Return 0 to stock backing failure, 1 to
/// the cookie/return sequence after views, or 2 to the diagnostic stop.
///
/// # Safety
/// The byte-checked bridge passes the fresh writable 0x58 guest shell.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_row189_shell(
    image: usize,
    shell: *mut u8,
    count: u32,
    stride: u32,
) -> u32 {
    effect_bridge_result("create startup row 189 shell", || {
        ensure!(
            image != 0 && !shell.is_null(),
            "missing row 189 shell owner"
        );
        ensure!(stride == STRIDE, "unexpected row 189 stride {stride:#x}");
        let mut shells = SHELLS
            .lock()
            .map_err(|_| anyhow::anyhow!("row 189 shell lock poisoned"))?;
        let key = (image, shell.addr());
        ensure!(
            !shells.contains_key(&key),
            "row 189 shell already published"
        );
        for offset in [0, 8, 0x10, FULL_VIEW_OFFSET, 0x48, 0x50] {
            ensure!(
                unsafe { shell.add(offset).cast::<usize>().read_unaligned() } == 0,
                "row 189 shell contains a stock backing or view at {offset:#x}"
            );
        }
        unsafe { shell.add(MODE_OFFSET).cast::<u32>().write_unaligned(MODE) };
        // The stock factory forms this byte count in a 32-bit IMUL.
        let bytes = count.wrapping_mul(stride);
        let (owner, status) = match Row189Shell::create(bytes)? {
            Ok(owner) => (Some(Arc::new(owner)), 1),
            Err(error) => {
                eprintln!("SkylineVice row 189 shell backing allocation: {error:#}");
                (None, 0)
            }
        };
        shells.insert(key, owner);
        Ok(status)
    })
    .unwrap_or(2)
}

/// ELF 08D2ADF2, before the stock shell destructor and free.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_row189_shell(image: usize, shell: usize) -> bool {
    effect_bridge_result("retire startup row 189 shell", || {
        let retired = SHELLS
            .lock()
            .map_err(|_| anyhow::anyhow!("row 189 shell lock poisoned"))?
            .remove(&(image, shell));
        drop(retired);
        Ok(true)
    })
    .unwrap_or(false)
}
