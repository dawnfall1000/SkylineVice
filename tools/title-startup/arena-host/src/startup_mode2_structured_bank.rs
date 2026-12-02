use crate::{renderer_memory::with_startup_device, startup_font_atlas::OwnedBuffer};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

const OWNER_CELL: usize = 0x0E7A_96F8; // Mounted PE RVA.
const BANK_OFFSET: usize = 0x29528;
const COUNT: u32 = 0x1B40;
const STRIDE: u32 = 8;
const SLOT_COUNT: usize = 3;
const BYTES: u32 = COUNT * STRIDE;

struct MappedSlot {
    buffer: OwnedBuffer,
    address: usize,
}

impl MappedSlot {
    unsafe fn allocate(
        device: &Device,
        types: &vk::PhysicalDeviceMemoryProperties,
    ) -> Result<Self> {
        let flags = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                types,
                BYTES.into(),
                vk::BufferUsageFlags::STORAGE_BUFFER,
                flags,
            )?
        };
        let address = unsafe { buffer.map_coherent()? }.addr();
        ensure!(address != 0, "Vulkan returned a null mapped address");
        Ok(Self { buffer, address })
    }
}

struct SlotState {
    backing: Arc<MappedSlot>,
    writer: Option<u32>,
    completed: Option<u32>,
}

struct Row {
    image: usize,
    bank: usize,
    index: u32,
    slots: [SlotState; SLOT_COUNT],
}

static ROWS: Mutex<BTreeMap<usize, Row>> = Mutex::new(BTreeMap::new());

fn rows() -> Result<MutexGuard<'static, BTreeMap<usize, Row>>> {
    ROWS.lock()
        .ok()
        .context("mode-2 structured bank lock poisoned")
}

fn rotation(serial: u32) -> usize {
    (serial % SLOT_COUNT as u32) as usize
}

fn result_code(result: Result<u32>) -> u32 {
    result.unwrap_or_else(|error| {
        eprintln!("SkylineVice mode-2 structured bank stopped: {error:#}");
        2
    })
}

/// # Safety
/// The byte-checked mode-2 call supplies the live bank and its newly appended
/// 0x40-byte title shell. The caller retains the original outer loop and failure
/// suffix. Source is the original R9 after the structured-buffer wrapper.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_mode2_structured_bank(
    shell: *mut u8,
    bank: *const u8,
    row: u32,
    count: u32,
    mode: u32,
    stride: u32,
    image: *const u8,
    source: usize,
) -> u32 {
    result_code((|| {
        ensure!(
            !image.is_null() && !bank.is_null() && !shell.is_null(),
            "missing mode-2 producer owner"
        );
        let owner = unsafe { image.add(OWNER_CELL).cast::<*const u8>().read_unaligned() };
        ensure!(
            !owner.is_null() && owner.wrapping_add(BANK_OFFSET) == bank,
            "mode-2 producer bank identity mismatch"
        );
        let bank_count = unsafe { bank.add(8).cast::<u32>().read_unaligned() };
        let bank_stride = unsafe { bank.add(0xC).cast::<u32>().read_unaligned() };
        let bank_bytes = unsafe { bank.add(0x10).cast::<u32>().read_unaligned() };
        let outer = u32::from(unsafe { bank.add(0x14).read() });
        let shells = unsafe { bank.add(0x30).cast::<*const *mut u8>().read_unaligned() };
        let appended = u32::from(unsafe { bank.add(0x38).cast::<u16>().read_unaligned() });
        ensure!(
            mode == 2
                && count == COUNT
                && count == bank_count
                && stride == STRIDE
                && stride == bank_stride
                && bank_bytes == BYTES
                && source == 0,
            "unexpected mode-2 shape {count:#x}/{stride:#x}/{mode}/{source:#x}"
        );
        ensure!(
            row < outer
                && appended == row + 1
                && !shells.is_null()
                && unsafe { shells.add(row as usize).read_unaligned() } == shell
                && unsafe { std::slice::from_raw_parts(shell, 0x40) }
                    .iter()
                    .all(|&b| b == 0),
            "mode-2 row is not the cold appended title shell"
        );
        with_startup_device(|instance, physical, device| {
            let mut rows = rows()?;
            ensure!(
                !rows.contains_key(&shell.addr()),
                "mode-2 shell already published"
            );
            let types = unsafe { instance.get_physical_device_memory_properties(physical) };
            let allocate = || -> Result<SlotState> {
                Ok(SlotState {
                    backing: Arc::new(unsafe { MappedSlot::allocate(device, &types) }?),
                    writer: None,
                    completed: None,
                })
            };
            unsafe { shell.add(0x18).cast::<u32>().write_unaligned(mode) };
            let candidate = (|| Ok::<_, anyhow::Error>([allocate()?, allocate()?, allocate()?]))();
            let slots = match candidate {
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
                    eprintln!("SkylineVice mode-2 structured buffer allocation refused: {error:#}");
                    return Ok(0);
                }
                other => other?,
            };
            eprintln!(
                "SkylineVice published mode-2 structured row {row}/{outer} shell={:#x} bytes={BYTES:#x} children={:?}",
                shell.addr(),
                slots.each_ref().map(|slot| slot.backing.buffer.handle()),
            );
            rows.insert(
                shell.addr(),
                Row {
                    image: image.addr(),
                    bank: bank.addr(),
                    index: row,
                    slots,
                },
            );
            Ok(1)
        })
    })())
}

/// # Safety
/// The verified CPU mapping site supplies its live 0x40-byte row map and the
/// actual serial selected by the title. The caller must retire prior GPU use
/// before reuse and finish the write phase after all CPU producers have joined.
/// Returns 1 for native mapping, 0 for an unrelated shell, and 2 for a stop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_map_startup_mode2_structured_row(
    shell: usize,
    map: *mut u8,
    serial: u32,
    image: usize,
) -> u32 {
    result_code((|| {
        let mut rows = rows()?;
        let Some(row) = rows.get_mut(&shell) else {
            return Ok(0);
        };
        ensure!(
            row.image == image && !map.is_null(),
            "mode-2 CPU map owner mismatch"
        );
        let maps = unsafe {
            (row.bank as *const u8)
                .add(0x80)
                .cast::<*mut u8>()
                .read_unaligned()
        };
        ensure!(
            !maps.is_null() && maps.wrapping_add(row.index as usize * 0x40) == map,
            "mode-2 CPU map index mismatch"
        );
        let slot = &mut row.slots[rotation(serial)];
        ensure!(
            slot.writer.is_none() && Arc::get_mut(&mut slot.backing).is_some(),
            "mode-2 CPU slot still writing or in GPU use"
        );
        slot.completed = None;
        slot.writer = Some(serial);
        // The CPU consumers use the native address and byte counts. The stock
        // backing identity at +0x30 is intentionally absent.
        unsafe {
            map.cast::<usize>().write_unaligned(slot.backing.address);
            map.add(8).cast::<u32>().write_unaligned(BYTES);
            map.add(0xC).cast::<u32>().write_unaligned(BYTES);
            map.add(0x18).cast::<u32>().write_unaligned(BYTES);
        }
        Ok(1)
    })())
}

/// # Safety
/// Call only after every CPU job for this row and serial has completed. The
/// caller must prevent later access via any previously issued CPU pointer.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_finish_startup_mode2_structured_write(
    shell: usize,
    serial: u32,
    image: usize,
) -> u32 {
    result_code((|| {
        let mut rows = rows()?;
        let Some(row) = rows.get_mut(&shell) else {
            return Ok(0);
        };
        ensure!(row.image == image, "mode-2 CPU writer generation mismatch");
        let slot = &mut row.slots[rotation(serial)];
        ensure!(
            slot.writer == Some(serial),
            "mode-2 CPU writer epoch mismatch"
        );
        slot.writer = None;
        slot.completed = Some(serial);
        Ok(1)
    })())
}

pub(crate) struct Mode2StructuredRead(Arc<MappedSlot>);

impl Mode2StructuredRead {
    pub(crate) fn descriptor(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.0.buffer.handle())
            .range(BYTES.into())
    }
}

/// Call after the original CPU writers for this serial, then retain the lease
/// through queue completion. The native consumer supplies the actual shader
/// stages and queue ordering. Queue submission must follow CPU completion.
pub(crate) fn read_startup_mode2_structured_row(
    shell: usize,
    serial: u32,
    image: usize,
) -> Result<Option<Mode2StructuredRead>> {
    let rows = rows()?;
    let Some(row) = rows.get(&shell) else {
        return Ok(None);
    };
    ensure!(
        row.image == image,
        "mode-2 shader reader generation mismatch"
    );
    let slot = &row.slots[rotation(serial)];
    ensure!(
        slot.completed == Some(serial),
        "mode-2 shader read before CPU writer completion"
    );
    Ok(Some(Mode2StructuredRead(Arc::clone(&slot.backing))))
}

/// Detect a native shell before an unported stock consumer loads its child.
/// Returns 0 for an unrelated shell, 1 for a native shell, and 2 for a stop.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_is_startup_mode2_structured_shell(
    shell: usize,
    image: usize,
) -> u32 {
    result_code((|| {
        let rows = rows()?;
        let Some(row) = rows.get(&shell) else {
            return Ok(0);
        };
        ensure!(row.image == image, "mode-2 consumer generation mismatch");
        Ok(1)
    })())
}

/// # Safety
/// Call at the stock owner teardown after CPU producers quiesce. The title
/// still owns the shells and arrays. Submitted native work retains its leases.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_mode2_structured_bank(
    owner: *const u8,
    image: *const u8,
) -> bool {
    let bank = owner.wrapping_add(BANK_OFFSET).addr();
    result_code((|| {
        let mut rows = rows()?;
        ensure!(
            rows.values()
                .filter(|row| row.image == image.addr() && row.bank == bank)
                .all(|row| row.slots.iter().all(|slot| slot.writer.is_none())),
            "mode-2 bank retired before its CPU producers completed"
        );
        rows.retain(|_, row| row.image != image.addr() || row.bank != bank);
        Ok(1)
    })())
        == 1
}
