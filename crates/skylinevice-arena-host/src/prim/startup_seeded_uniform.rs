//! Native backing for the seeded immutable uniforms in shared factory 02C1F370.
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
use std::{collections::BTreeMap, sync::{Arc, Mutex}};

const SHIFT: usize = 0x10000;
const ROOT: usize = 0x0CC56588;
const SEED: usize = 0x0CC565C8;
static SHELL_VTABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CameraConstantResourceRecordVtable"));
static PRODUCER_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SeededUniformProducerReturn"));
const BYTES: usize = 0x200;

// w2-12: the 02F2EB84 call uses owner+370 as the shell and owner+60 as
// the seed. 0092FC69/009302F8 publish that exact CPU shell in F slots.
static CASCADE_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SeededUniformCascadeReturn"));
static CASCADE_OWNER_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SeededUniformCascadeOwnerCell"));
const CASCADE_SHELL: usize = 0x370;
const CASCADE_SEED: usize = 0x60;
const CASCADE_COUNT: u32 = 15;

const STOCK: u32 = 0;
const DONE: u32 = 1;
const STOP: u32 = 2;
const FAILED: u32 = 3;

struct Uniform(OwnedBuffer);
struct Publication {
    buffer: Arc<Uniform>,
    bytes: u64,
}
static OWNER: Mutex<BTreeMap<(usize, usize), Publication>> = Mutex::new(BTreeMap::new());

fn owner_address(image: usize, record: usize) -> bool {
    image != 0 && image.checked_add(SHIFT + ROOT) == Some(record)
}

/// The stock context caches the shell by address, not a view. Resolve before
/// any generic reader treats shell+0x18 as a view's descriptor word.
pub(crate) fn resolve(image: usize, record: usize) -> Result<Option<NativeBinding>> {
    let owner = OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("seeded uniform registry poisoned"))?;
    Ok(owner
        .get(&(image, record))
        .map(|p| NativeBinding::Buffer {
            owner: "seeded-uniform",
            buffer: p.buffer.0.handle(),
            offset: 0,
            range: p.bytes,
            element_stride: None,
            shader_offset: 0,
            format: None,
            lease: p.buffer.clone(),
        }))
}

fn remove(image: usize, record: usize) -> Result<bool> {
    let retired = OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("seeded uniform registry poisoned"))?
        .remove(&(image, record));
    // Last release may destroy a VkBuffer. Never do so under OWNER.
    Ok(retired.is_some())
}

pub(crate) fn retire_device() -> bool {
    let retired = std::mem::take(&mut *OWNER.lock().expect("seeded uniform registry poisoned during device teardown"));
    !retired.is_empty()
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

fn fields(stride: u16, kind: u16, mode: u16) -> (u16, u16) {
    // 02C1F43B..49F: tail=0, stride=0x10, flags=0x104, CL&3 is the mode.
    ((stride & 0xF000) | 0x10, (kind & 0x8040) | 0x1600 | mode)
}

fn decode_cascade_seed(owner: usize, record: usize, frame: usize, desc: usize) -> Result<Vec<u8>> {
    ensure!(owner != 0 && owner.checked_add(CASCADE_SHELL) == Some(record)
        && frame.checked_sub(0x70) == Some(desc), "cascade uniform shell/source record changed");
    let mut wire = [0u8; 0x25];
    read_title_memory(desc as *const u8, &mut wire)?;
    let source = usize::from_le_bytes(wire[..8].try_into()?);
    let bytes = CASCADE_COUNT as usize * 16;
    ensure!(owner.checked_add(CASCADE_SEED) == Some(source)
        && usize::from_le_bytes(wire[8..16].try_into()?) == bytes
        && wire[16..].iter().all(|&b| b == 0), "invalid cascade uniform seed span");
    let mut seed = vec![0u8; bytes];
    read_title_memory(source as *const u8, &mut seed)?;
    Ok(seed)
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
    let return_word = unsafe { get::<usize>(rbp, 8) };
    let cascade = image.checked_add(SHIFT + (*CASCADE_RETURN)) == Some(return_word);
    if !cascade && (!owner_address(image, record)
        || image.checked_add(SHIFT + (*PRODUCER_RETURN)) != Some(return_word)) {
        return Ok(STOCK);
    }
    let (count, mode) = if cascade { (CASCADE_COUNT, 1u16) } else { (32, 0) };
    ensure!(
        unsafe {
            (
                get::<u32>(spill, 0x28),
                get::<u32>(spill, 0x30),
                get::<u32>(spill, 0x38),
                get::<u32>(spill, 0x10),
                get::<u8>(rbp, 0x10),
            )
        } == (count, 16, u32::from(mode), 0x104, 0),
        "seeded uniform constructor arguments changed"
    );
    ensure!(
        unsafe {
            // 02F30FA9/02F310C8 install the same constant-resource vtable.
            image.checked_add(SHIFT + (*SHELL_VTABLE)) == Some(get::<usize>(record, 0))
                && get::<u32>(record, 8) == 0
                && get::<u16>(record, 0x12) == 0
                && get::<usize>(record, 0x18) == 0
                && get::<usize>(record, 0x28) == 0
        },
        "seeded uniform shell not cold"
    );
    let caller_frame = unsafe { get::<usize>(rbp, 0) };
    let desc = unsafe { get::<usize>(spill, 0x18) };
    let seed = if cascade {
        let owner = unsafe { get::<usize>(image, SHIFT + (*CASCADE_OWNER_CELL)) };
        decode_cascade_seed(owner, record, caller_frame, desc)?
    } else {
        decode_seed(image, caller_frame, desc)?.to_vec()
    };
    let bytes = seed.len() as u64;
    let allocation = with_startup_device(|instance, physical, device| {
        // Renderer lock first, then OWNER. No title calls or reads under OWNER.
        let mut owner = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("seeded uniform registry poisoned"))?;
        ensure!(!owner.contains_key(&(image, record)), "uniform overwritten without retirement");
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        ensure!(
            u64::from(properties.limits.max_uniform_buffer_range) >= bytes,
            "seeded uniform exceeds Vulkan range limit"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                bytes,
                vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?
        };
        unsafe { buffer.write_full(&seed)? };
        owner.insert((image, record), Publication {
            buffer: Arc::new(Uniform(buffer)),
            bytes,
        });
        // SAFETY: same mutable title shell as the replaced writes. Count last
        // preserves the initialized sentinel. Stock allocation/ID bits stay clear.
        unsafe {
            let (stride, kind) = fields(get(record, 0x0c), get(record, 0x10), mode);
            ((record + 0x0c) as *mut u16).write_unaligned(stride);
            ((record + 0x0e) as *mut u16).write_unaligned(0x104);
            ((record + 0x10) as *mut u16).write_unaligned(kind);
            ((record + 0x14) as *mut u32).write_unaligned(0);
            ((record + 8) as *mut u32).write_unaligned(count);
        }
        Ok(DONE)
    });
    match allocation {
        // The cascade call returns through the original 02C1F63A false exit;
        // the incumbent stage-3 recipe keeps its original stock diagnostic path.
        Err(error) if exhaustion(&error) => Ok(if cascade { FAILED } else { STOCK }),
        other => other,
    }
}

/// Checked producer, shell destructor and non-empty stock bind frontier.
/// 0=replay, 1=producer committed, 2=stop, 3=original false exit (cascade).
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
        1 => remove(image, record).map(|known| {
            if !known && !owner_address(image, record) {
                // Base release of a non-shell record: a native grid root passed as
                // `prior` to a stock constructor (025D594E) retires its lease here.
                crate::startup_prim_grid_roots::retire(image, record);
            }
            STOCK
        }),
        2 => resolve(image, record).and_then(|binding| {
            ensure!(binding.is_none(), "native uniform entered the stock descriptor emitter");
            Ok(STOCK)
        }),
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
        assert_eq!(fields(0xBFFF, 0xFFFF, 0), (0xB010, 0x9640));
        assert_eq!(fields(0xBFFF, 0xFFFF, 1), (0xB010, 0x9641)); // w2-12
        assert!(owner_address(0x10000, 0x20000 + ROOT));
        assert!(!owner_address(0x10000, 0x10000 + ROOT));
    }

    // w2-12: exact engine address/extent, coexisting with the stage-3 recipe.
    #[test]
    fn cascade_uniform_uses_only_the_live_owner_source() -> Result<()> {
        let owner = [0xA5u8; 0x3e0];
        let address = owner.as_ptr().addr();
        let record = address + CASCADE_SHELL;
        let mut descriptor = [0u8; 0x25];
        let desc = descriptor.as_ptr().addr();
        descriptor[..8].copy_from_slice(&(address + CASCADE_SEED).to_le_bytes());
        descriptor[8..16].copy_from_slice(&0xf0usize.to_le_bytes());
        assert_eq!(decode_cascade_seed(address, record, desc + 0x70, desc)?, [0xA5; 0xF0]);
        assert!(decode_cascade_seed(address, record + 8, desc + 0x70, desc).is_err());
        assert!(decode_cascade_seed(address, record, desc + 0x78, desc).is_err());
        descriptor[0x10] = 1;
        assert!(decode_cascade_seed(address, record, desc + 0x70, desc).is_err());
        Ok(())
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
