//! Device-backed resources from the decoration_blend startup owner.
//!
//! r390: the manager's colour mip chains, depth targets and HiZ pyramids are no
//! longer created here. Stock `0649AA30` runs its colour loop (`03868860`, admitted
//! by `startup_prim_keyedextra`), its depth loop (`0386A690` key 0x20001 flags
//! 0x148, keyedtarget argument rule; `01BCA490` sampled view, texfamily) and its
//! `08D4E480` pyramids (transient nodes materialised by the row-252 placement), so
//! the manager's records at +0xE8.. / +0x138.. / +0x470.. are real engine records
//! whose native images live in the shared registries keyed by those records.
//! This module keeps the 0x90-byte constants and publishes the owner identity
//! for the draw guard once the stock creation has completed.

use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_core::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const CONSTANT_BYTES: usize = 9 * 16;
const CONSTANT_ROOT: usize = 0x678;
static TITLE_ROOT_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailDecorationBlendManager") + 0x10000);

struct DecorationConstants {
    image: usize,
    title: usize,
    shell: usize,
    buffer: Option<Arc<OwnedBuffer>>,
}

// The replacement owner can exist before the old title owner is retired.
static CONSTANTS: Mutex<Vec<DecorationConstants>> = Mutex::new(Vec::new());

/// Owner identity, published after stock `0649AA30` created the manager's images
/// (`skylinevice_publish_decoration_resources`). r393: its former readers (the
/// `ProcessRetailDecorationSceneLists` draw guard and the decoration mode bridge) are gone with the
/// entry cut to `startup_decoration_scene_lists`; the export stays in the arena IAT.
#[unsafe(no_mangle)]
pub static skylinevice_decoration_resources_owner: AtomicUsize = AtomicUsize::new(0);

fn allocation_refused(err: &anyhow::Error) -> bool {
    matches!(
        err.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

/// 0 preserves a refused stock allocation, 1 retains the native backing, and
/// 2 reports a mismatched producer. The caller still publishes the original
/// heap shell at +0x678, and the stock destructor owns that shell.
///
/// # Safety
/// Only the checked call at ELF 0394DAD3 supplies these live arguments. The
/// shell's native buffer fields must be cold, and the source initializer at
/// R8 must contain the stock data pointer and exactly 0x90 readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_decoration_constants(
    image: *const u8,
    owner: *const u8,
    shell: *const u8,
    init: *const u8,
) -> u32 {
    effect_bridge_result("startup decoration constants", || {
        ensure!(
            !image.is_null() && !owner.is_null() && !shell.is_null() && !init.is_null(),
            "missing decoration constant producer input"
        );
        let source = unsafe { init.cast::<*const u8>().read_unaligned() };
        // The native uniform copies exactly CONSTANT_BYTES from the source.
        ensure!(
            !source.is_null()
                && unsafe { init.add(8).cast::<usize>().read_unaligned() } == CONSTANT_BYTES,
            "decoration constant source is not 0x90 bytes"
        );
        if !unsafe { std::slice::from_raw_parts(shell.add(8), 0x38) }.iter().all(|&byte| byte == 0) {
            sv_core::startup_guard_log::observe_once("decoration constant shell", shell.addr() as u64, || {
                format!("decoration constant shell {shell:p} already has buffer fields; native constants published beside them")
            });
        }
        let mut published = CONSTANTS
            .lock()
            .ok()
            .context("decoration constants lock poisoned")?;
        if let Some(slot) = published
            .iter()
            .position(|entry| entry.title == owner.addr() || entry.shell == shell.addr())
        {
            // Recorded GPU uses retain their own leases; the new owner generation replaces the entry.
            sv_core::startup_guard_log::observe_once("decoration constants republished", owner.addr() as u64, || {
                format!("decoration constants published again for owner {owner:p} / shell {shell:p}; previous native entry replaced")
            });
            drop(published.swap_remove(slot));
        }
        published
            .try_reserve(1)
            .context("retain decoration owner")?;
        let source = unsafe { std::slice::from_raw_parts(source, CONSTANT_BYTES) };
        let buffer = with_startup_device(|instance, physical, device| {
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            ensure!(
                limits.max_uniform_buffer_range as usize >= CONSTANT_BYTES,
                "decoration uniform exceeds device range"
            );
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    CONSTANT_BYTES as u64,
                    vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            }?;
            unsafe { buffer.write_full(source) }?;
            Ok(Arc::new(buffer))
        });
        let buffer = match buffer {
            Err(err) if allocation_refused(&err) => {
                eprintln!("SkylineVice decoration constant allocation refused: {err:#}");
                None
            }
            result => Some(result?),
        };
        let ready = buffer.is_some();
        published.push(DecorationConstants {
            image: image.addr(),
            title: owner.addr(),
            shell: shell.addr(),
            buffer,
        });
        eprintln!("SkylineVice decoration 0x90-byte constants backing present {ready}");
        Ok(u32::from(ready))
    })
    .unwrap_or(2)
}

/// The consuming recording must keep the returned lease until GPU retirement.
pub(crate) fn decoration_constants(image: usize, title: usize) -> Result<Option<Arc<OwnedBuffer>>> {
    let published = CONSTANTS
        .lock()
        .ok()
        .context("decoration constants lock poisoned")?;
    let owner = published
        .iter()
        .find(|entry| entry.title == title)
        .context("missing decoration constants owner")?;
    ensure!(
        owner.image == image,
        "decoration constants bind generation changed"
    );
    Ok(owner.buffer.clone())
}

/// Release at ELF 0649A3A6. The original code still runs its matching shell
/// destructor and frees the owner. Previously recorded GPU uses retain a lease.
///
/// # Safety
/// The title owner has quiesced CPU readers and its original shell still
/// occupies +0x678 at this checked destructor site.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_decoration_resources(
    image: *const u8,
    owner: *const u8,
) -> bool {
    effect_bridge_result("retire decoration resources", || {
        ensure!(
            !image.is_null() && !owner.is_null(),
            "missing decoration teardown owner"
        );
        let mut published = CONSTANTS
            .lock()
            .ok()
            .context("decoration constants lock poisoned")?;
        let Some(slot) = published
            .iter()
            .position(|entry| entry.title == owner.addr())
        else {
            return Ok(());
        };
        let entry = &published[slot];
        let shell = unsafe { owner.add(CONSTANT_ROOT).cast::<usize>().read_unaligned() };
        if entry.shell != shell {
            sv_core::startup_guard_log::observe_once("decoration constants retire shell", shell as u64, || {
                format!("decoration owner {owner:p} retires with shell {shell:#x}, native entry recorded {:#x}; retired by owner", entry.shell)
            });
        }
        drop(published.swap_remove(slot));
        let _ = skylinevice_decoration_resources_owner.compare_exchange(
            owner.addr(),
            0,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
        Ok(())
    })
    .is_some()
}

/// 0 leaves the owner unpublished (no constants entry for this manager), 1 publishes
/// it, 2 diagnoses invalid input. The thunk ignores the result and always replays the
/// stock instruction.
///
/// # Safety
/// Called at ELF 0649AEE8, the only exit of the stock depth/HiZ loop of `0649AA30`
/// (`jmp` at 0649AEDF), with the live manager in RBX (`mov rbx, rdi` at 0649AA48, never
/// written again in the function). Every colour, depth and pyramid record has been
/// created by the stock factories at this point.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_decoration_resources(
    image: *const u8,
    title: *const u8,
) -> u32 {
    effect_bridge_result("startup decoration resources publish", || {
        ensure!(!image.is_null() && !title.is_null(), "missing decoration resources owner");
        let root = unsafe { image.add(*TITLE_ROOT_RVA).cast::<*const u8>().read_unaligned() };
        if root != title {
            sv_core::startup_guard_log::observe_once("decoration resources title root", root as u64, || {
                format!("decoration resources for {title:p}, published root is {root:p}; the owner is keyed by the live manager")
            });
        }
        let published = CONSTANTS
            .lock()
            .ok()
            .context("decoration resources lock poisoned")?;
        if !published.iter().any(|entry| entry.title == title.addr()) {
            return Ok(0);
        }
        let colors = unsafe { title.add(0xe8).cast::<[usize; 10]>().read_unaligned() };
        let depths = unsafe { title.add(0x138).cast::<[usize; 10]>().read_unaligned() };
        skylinevice_decoration_resources_owner.store(title.addr(), Ordering::Release);
        eprintln!(
            "SkylineVice decoration manager {title:p} images created by the stock factories (colour records {}/10, depth target/view records {}/10); resources owner published",
            colors.iter().filter(|&&record| record != 0).count(),
            depths.iter().filter(|&&record| record != 0).count(),
        );
        Ok(1)
    })
    .unwrap_or(2)
}
