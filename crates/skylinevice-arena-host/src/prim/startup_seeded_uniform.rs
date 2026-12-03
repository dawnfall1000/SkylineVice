//! Native backing for the stage-3 immutable uniform at 03113EC7 -> 02C1F370.
//!
//! The CPU builder at 021E91B0 and the cache stores at 020819B1..19E7 stay
//! stock. The legacy state/heap path is replaced after the stock count check.
//! No descriptor, console address or console resource ID is published.

use crate::{
    startup_reader_chokes::NativeBinding, startup_title_memory::read_title_memory,
    vk_buffers::OwnedBuffer, vk_device::with_startup_device,
};
use anyhow::{Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

const SHIFT: usize = 0x10000;
const ROOT: usize = 0x0CC56588;
const SEED: usize = 0x0CC565C8;
const SHELL_VTABLE: usize = 0x0A3DB3B0;
const PRODUCER_RETURN: usize = 0x03113ECC;
const BYTES: usize = 0x200;
const STOCK: u32 = 0;
const DONE: u32 = 1;
const STOP: u32 = 2;

struct Uniform(OwnedBuffer);
struct Publication {
    image: usize,
    buffer: Arc<Uniform>,
}
static OWNER: Mutex<Option<Publication>> = Mutex::new(None);

fn owner_address(image: usize, record: usize) -> bool {
    image != 0 && image.checked_add(SHIFT + ROOT) == Some(record)
}

/// The stock context caches the shell by address, not a view. Resolve before
/// any generic reader treats shell+0x18 as a view's descriptor word.
pub(crate) fn resolve(image: usize, record: usize) -> Result<Option<NativeBinding>> {
    if !owner_address(image, record) {
        return Ok(None);
    }
    let owner = OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("seeded uniform registry poisoned"))?;
    Ok(owner
        .as_ref()
        .filter(|o| o.image == image)
        .map(|p| NativeBinding::Buffer {
            owner: "stage3-seeded-uniform",
            buffer: p.buffer.0.handle(),
            offset: 0,
            range: BYTES as u64,
            shader_offset: 0,
            format: None,
            lease: p.buffer.clone(),
        }))
}

fn remove(image: Option<usize>) -> Result<bool> {
    let retired = {
        let mut owner = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("seeded uniform registry poisoned"))?;
        if owner
            .as_ref()
            .is_some_and(|p| image.is_none_or(|i| p.image == i))
        {
            owner.take()
        } else {
            None
        }
    };
    // Last release may destroy a VkBuffer. Never do so under OWNER.
    Ok(retired.is_some())
}

pub(crate) fn retire_device() -> bool {
    remove(None).expect("stage3 uniform registry poisoned during device teardown")
}

unsafe fn get<T: Copy>(base: usize, offset: usize) -> T {
    // SAFETY: the checked thunk provides the live title frame and shell.
    unsafe { ((base + offset) as *const T).read_unaligned() }
}

fn decode_seed(image: usize, frame: usize, desc: usize) -> Result<[u8; BYTES]> {
    ensure!(
        frame.checked_sub(0x230) == Some(desc),
        "seed descriptor is not the 03113D70 stack record"
    );
    let mut wire = [0u8; 0x25];
    read_title_memory(desc as *const u8, &mut wire)?;
    let source = usize::from_le_bytes(wire[..8].try_into()?);
    ensure!(
        image.checked_add(SHIFT + SEED) == Some(source)
            && u64::from_le_bytes(wire[8..16].try_into()?) == BYTES as u64
            && wire[16..].iter().all(|&b| b == 0),
        "invalid seeded uniform range or borrowed backing"
    );
    let mut seed = [0; BYTES];
    read_title_memory(source as *const u8, &mut seed)?;
    Ok(seed)
}

fn fields(stride: u16, kind: u16) -> (u16, u16) {
    // 02C1F43B..49F, with mode=0, tail=0, stride=0x10, flags=0x104.
    ((stride & 0xF000) | 0x10, (kind & 0x8040) | 0x1600)
}

fn exhaustion(error: &anyhow::Error) -> bool {
    matches!(
        error.root_cause().downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

unsafe fn produce(image: usize, record: usize, spill: usize, rbp: usize) -> Result<u32> {
    if !owner_address(image, record) {
        return Ok(STOCK);
    }
    let return_word = unsafe { get::<usize>(rbp, 8) };
    if image.checked_add(SHIFT + PRODUCER_RETURN) != Some(return_word) {
        return Ok(STOCK);
    }
    ensure!(
        unsafe {
            (
                get::<u32>(spill, 0x28),
                get::<u32>(spill, 0x30),
                get::<u32>(spill, 0x38),
                get::<u32>(spill, 0x10),
                get::<u8>(rbp, 0x10),
            )
        } == (32, 16, 0, 0x104, 0),
        "stage3 uniform constructor arguments changed"
    );
    ensure!(
        unsafe {
            image.checked_add(SHIFT + SHELL_VTABLE) == Some(get::<usize>(record, 0))
                && get::<u32>(record, 8) == 0
                && get::<u16>(record, 0x12) == 0
                && get::<usize>(record, 0x18) == 0
                && get::<usize>(record, 0x28) == 0
        },
        "stage3 uniform shell not cold"
    );
    let caller_frame = unsafe { get::<usize>(rbp, 0) };
    let desc = unsafe { get::<usize>(spill, 0x18) };
    let seed = decode_seed(image, caller_frame, desc)?;
    let allocation = with_startup_device(|instance, physical, device| {
        // Renderer lock first, then OWNER. No title calls or reads under OWNER.
        let mut owner = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("seeded uniform registry poisoned"))?;
        ensure!(owner.is_none(), "uniform overwritten without retirement");
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        ensure!(
            u64::from(properties.limits.max_uniform_buffer_range) >= BYTES as u64,
            "stage3 uniform exceeds Vulkan range limit"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                BYTES as u64,
                vk::BufferUsageFlags::UNIFORM_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?
        };
        unsafe { buffer.write_full(&seed)? };
        *owner = Some(Publication {
            image,
            buffer: Arc::new(Uniform(buffer)),
        });
        // SAFETY: same mutable title shell as the replaced writes. Count last
        // preserves the initialized sentinel. Stock allocation/ID bits stay clear.
        unsafe {
            let (stride, kind) = fields(get(record, 0x0c), get(record, 0x10));
            ((record + 0x0c) as *mut u16).write_unaligned(stride);
            ((record + 0x0e) as *mut u16).write_unaligned(0x104);
            ((record + 0x10) as *mut u16).write_unaligned(kind);
            ((record + 0x14) as *mut u32).write_unaligned(0);
            ((record + 8) as *mut u32).write_unaligned(32);
        }
        Ok(DONE)
    });
    match allocation {
        Err(error) if exhaustion(&error) => Ok(STOCK), // untouched stock allocation/diagnostic route
        other => other,
    }
}

/// Checked producer, shell destructor and non-empty stock bind frontier.
/// 0=replay, 1=producer committed, 2=stop. Unknown shell identities are stock.
///
/// # Safety
/// Producer spill and RBP must be the live frozen guest frame at 02C1F3B7.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_stage3_seeded_uniform(
    image: usize,
    record: usize,
    op: u32,
    spill: usize,
    rbp: usize,
) -> u32 {
    let result = match op {
        0 => unsafe { produce(image, record, spill, rbp) },
        1 if owner_address(image, record) => remove(Some(image)).map(|_| STOCK),
        2 if owner_address(image, record) => resolve(image, record).and_then(|binding| {
            ensure!(
                binding.is_none(),
                "native uniform entered the stock descriptor emitter"
            );
            Ok(STOCK)
        }),
        1 => {
            // Base release of a non-shell record: a native grid root passed as
            // `prior` to a stock constructor (025D594E) retires its lease here.
            crate::startup_prim_grid_roots::retire(image, record);
            Ok(STOCK)
        }
        2 => Ok(STOCK),
        _ => Err(anyhow::anyhow!("unknown seeded uniform operation")),
    };
    result.unwrap_or_else(|error| {
        eprintln!("SkylineVice stage3 seeded uniform op {op} shell {record:#x}: {error:#}");
        STOP
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_scalar_bits_and_identity() {
        assert_eq!(fields(0xBFFF, 0xFFFF), (0xB010, 0x9640));
        assert!(owner_address(0x10000, 0x20000 + ROOT));
        assert!(!owner_address(0x10000, 0x10000 + ROOT));
    }

    #[test]
    fn seed_comes_from_live_exact_span_not_padding_or_borrowed_backing() -> Result<()> {
        let mut title = vec![0u8; SHIFT + SEED + BYTES];
        let image = title.as_mut_ptr() as usize;
        let seed = &mut title[SHIFT + SEED..][..BYTES];
        for (i, b) in seed.iter_mut().enumerate() {
            *b = (i ^ (i >> 8)) as u8;
        }
        let mut wire = [0u8; 0x25];
        wire[..8].copy_from_slice(&(image + SHIFT + SEED).to_le_bytes());
        wire[8..16].copy_from_slice(&(BYTES as u64).to_le_bytes());
        let address = wire.as_ptr() as usize;
        assert_eq!(decode_seed(image, address + 0x230, address)?, seed);
        wire[16] = 1;
        assert!(decode_seed(image, address + 0x230, address).is_err());
        assert!(decode_seed(image, address + 0x231, address).is_err());
        Ok(())
    }
}
