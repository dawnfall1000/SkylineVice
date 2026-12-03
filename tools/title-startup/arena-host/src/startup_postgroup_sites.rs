//! Stage-3 seeded 16-byte backing and full-range alias. No title admission by default.
//! Uses the typed-grid allocator/range owner, never a second resource for the alias.

use crate::{
    renderer_memory::with_startup_device,
    startup_prim_typedgrid::{Bank, Binding, Cell, Geometry, Recipe, ViewKind},
};
#[cfg(test)]
use anyhow::Context;
use anyhow::{Result, ensure};
use ash::{Device, Instance, vk};
use std::{
    collections::BTreeSet,
    sync::{LazyLock, Mutex},
};

const SHIFT: usize = 0x10000;
const CALLER: usize = 0x0311585D;
const ROOT: u32 = 0x0CC56960;
const ALIAS: u32 = 0x0CC56948;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;

#[derive(Default)]
struct Stage3 {
    armed: BTreeSet<usize>,
    bank: Bank,
}
static STATE: LazyLock<Mutex<Stage3>> = LazyLock::new(|| Mutex::new(Stage3::default()));

fn cell(image: usize, elf: u32) -> Cell {
    Cell { image, elf }
}

unsafe fn guest_cold(image: usize) -> bool {
    [ROOT, ALIAS]
        .into_iter()
        .all(|elf| unsafe { ((image + SHIFT + elf as usize) as *const usize).read() == 0 })
}

/// Opt-in only after root inline binding and explicit alias binding have both
/// been lowered and recorders retain `Binding::into_frame_lease` until last use.
/// The boot must also install the reader/retirement windows. No caller yet.
#[allow(dead_code)]
pub(crate) unsafe fn qualify_seeded_grid(image: usize) -> Result<()> {
    let mut state = STATE
        .lock()
        .map_err(|_| anyhow::anyhow!("stage3 grid owner poisoned"))?;
    ensure!(
        image != 0 && unsafe { guest_cold(image) },
        "stage3 grid not cold"
    );
    ensure!(
        state.bank.identity(cell(image, ROOT)).is_none(),
        "stage3 grid already live"
    );
    state.armed.insert(image);
    Ok(())
}

/// A binding lease to the stock inline view or explicit alias; not a guest pointer.
#[allow(dead_code)]
pub(crate) fn seeded_binding(image: usize, inline: bool) -> Option<Binding> {
    let state = STATE.lock().ok()?;
    let cell = cell(image, if inline { ROOT } else { ALIAS });
    state.bank.lookup(state.bank.identity(cell)?)
}

unsafe fn payload(image: usize, spill: *const u8, rbp: usize) -> Option<[u8; 16]> {
    if spill.is_null() || rbp < 0x250 {
        return None;
    }
    let word = |offset| unsafe { spill.add(offset).cast::<usize>().read_unaligned() };
    if (
        word(0x20),
        word(0x28),
        word(0x30),
        word(0x18),
        word(0x10),
        word(0xd0),
        word(0xd8),
        word(0xe0),
    ) != (1, 16, 1, 0x188, 0, 0x2d, 0, 0)
        || unsafe { ((rbp + 8) as *const usize).read() } != image + SHIFT + CALLER
    {
        return None;
    }
    let source = rbp - 0x250;
    let recipe = rbp - 0x230;
    if word(0x38) != recipe {
        return None;
    }
    let get = |offset| unsafe { ((recipe + offset) as *const usize).read_unaligned() };
    // +10 is optional borrowed backing; the exact branch produces an owned copy.
    if (get(0), get(8), get(16)) != (source, 16, 0) {
        return None;
    }
    Some(unsafe { (source as *const [u8; 16]).read_unaligned() })
}

unsafe fn publish(
    bank: &mut Bank,
    image: usize,
    bytes: &[u8; 16],
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
) -> Result<()> {
    let alias = cell(image, ALIAS);
    ensure!(bank.identity(alias).is_none(), "stage3 alias already live");
    // 0x100 is retained in the stock shell flags, but 025D58D0 never uses it
    // for allocation/format/seed selection. The two native binders must not use
    // guest +0xE as a proxy for resource identity; only allocation flags go here.
    let root = unsafe {
        bank.create(
            cell(image, ROOT),
            Geometry {
                count: 1,
                stride: 16,
                flags: 0x88,
                kind: 1,
                mode: 0,
                selector: 0x2d,
            },
            Some(bytes),
            instance,
            physical,
            device,
        )
    }?;
    let recipe = Recipe {
        first: 0,
        count: u32::MAX,
        selector: 0,
    };
    if let Err(e) = bank.alias(root, alias, recipe, ViewKind::Raw, instance, physical) {
        bank.retire(root)?;
        return Err(e);
    }
    Ok(())
}

fn retire_pair(bank: &mut Bank, image: usize) -> Result<()> {
    if let Some(alias) = bank.identity(cell(image, ALIAS)) {
        bank.retire(alias)?;
    }
    if let Some(root) = bank.identity(cell(image, ROOT)) {
        bank.retire(root)?;
    }
    Ok(())
}

/// Before device destruction, after all submission leases are released and device idle.
#[allow(dead_code)]
pub(crate) fn retire_device() -> bool {
    let Ok(mut state) = STATE.lock() else {
        return true;
    };
    let Stage3 { armed, bank } = &mut *state;
    let mut live = false;
    for image in std::mem::take(armed) {
        live |= bank.identity(cell(image, ROOT)).is_some();
        if retire_pair(bank, image).is_err() {
            return true;
        }
    }
    live
}

unsafe fn produce(image: usize, spill: *const u8, rbp: usize) -> Result<u32> {
    let check = |state: &Stage3| {
        if state.bank.identity(cell(image, ROOT)).is_some() {
            Some(STOP)
        } else if !state.armed.contains(&image) || !unsafe { guest_cold(image) } {
            Some(STOCK)
        } else {
            None
        }
    };
    {
        let state = STATE
            .lock()
            .map_err(|_| anyhow::anyhow!("stage3 grid owner poisoned"))?;
        if let Some(status) = check(&state) {
            return Ok(status);
        }
    }
    let Some(bytes) = (unsafe { payload(image, spill, rbp) }) else {
        return Ok(STOCK);
    };
    // Renderer lock first; owner lock second (same order as renderer teardown).
    with_startup_device(|instance, physical, device| {
        let mut state = STATE
            .lock()
            .map_err(|_| anyhow::anyhow!("stage3 grid owner poisoned"))?;
        if let Some(status) = check(&state) {
            return Ok(status);
        }
        match unsafe { publish(&mut state.bank, image, &bytes, instance, physical, device) } {
            Ok(()) => Ok(NATIVE),
            Err(e)
                if matches!(
                    e.downcast_ref::<vk::Result>(),
                    Some(
                        &vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                            | &vk::Result::ERROR_OUT_OF_HOST_MEMORY
                            | &vk::Result::ERROR_TOO_MANY_OBJECTS
                    )
                ) =>
            {
                Ok(STOCK)
            } // No native identity has been published: keep stock failure path.
            Err(e) => Err(e),
        }
    })
}

/// SysV bridge: 0 = exact stock replay; 1 = complete pair (producer only);
/// 2 = existing native generation at an unlowered reader or contract failure.
/// `spill` and `rbp` refer to the checked retail site; readers/retire do not read them.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_postgroup_sites(
    image: usize,
    operation: u32,
    spill: *const u8,
    rbp: usize,
) -> u32 {
    if image == 0 {
        return STOP;
    }
    let run = || -> Result<u32> {
        if operation == 0 {
            return unsafe { produce(image, spill, rbp) };
        }
        let mut state = STATE
            .lock()
            .map_err(|_| anyhow::anyhow!("stage3 grid owner poisoned"))?;
        let live = state.bank.identity(cell(image, ROOT)).is_some();
        match operation {
            1 => Ok(if live { STOP } else { STOCK }),
            2 if !live => Ok(STOCK),
            2 => {
                ensure!(
                    unsafe { guest_cold(image) },
                    "mixed stage3 grid identity at retirement"
                );
                retire_pair(&mut state.bank, image)?;
                Ok(STOCK)
            }
            _ => Ok(STOP),
        }
    };
    run().unwrap_or_else(|e| {
        eprintln!("[arena] post-group sites {operation}: {e:#}");
        STOP
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authentic_stack_geometry_and_borrow_refusal() {
        let mut frame = [0usize; 0x260 / 8];
        let mut spill = [0usize; 0xe8 / 8];
        let rbp = unsafe { frame.as_mut_ptr().add(0x250 / 8) } as usize;
        let image = 0x10000000;
        let expected = *b"0123456789ABCDEF";
        frame[0x258 / 8] = image + SHIFT + CALLER;
        unsafe {
            frame
                .as_mut_ptr()
                .cast::<[u8; 16]>()
                .write_unaligned(expected);
        }
        frame[0x20 / 8] = rbp - 0x250;
        frame[0x28 / 8] = 16;
        for (off, value) in [
            (0x20, 1),
            (0x28, 16),
            (0x30, 1),
            (0x18, 0x188),
            (0xd0, 0x2d),
            (0x38, rbp - 0x230),
        ] {
            spill[off / 8] = value;
        }
        assert_eq!(
            unsafe { payload(image, spill.as_ptr().cast(), rbp) },
            Some(expected)
        );
        unsafe {
            frame.as_mut_ptr().add(0x30 / 8).write(1);
        }
        assert_eq!(unsafe { payload(image, spill.as_ptr().cast(), rbp) }, None);
        assert_eq!(
            unsafe { skylinevice_postgroup_sites(image, 0, std::ptr::null(), 0) },
            STOCK
        );
    }

    #[test]
    #[ignore = "requires RTX 5080"]
    fn rtx5080_seed_and_shared_binding() -> Result<()> {
        unsafe {
            let entry = ash::Entry::load()?;
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default(), None)?;
            let physical = instance
                .enumerate_physical_devices()?
                .into_iter()
                .find(|&p| {
                    instance
                        .get_physical_device_properties(p)
                        .device_name_as_c_str()
                        .is_ok_and(|s| s.to_string_lossy().contains("RTX 5080"))
                })
                .context("RTX 5080 not present")?;
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .context("no compute queue")? as u32;
            let queue_info = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queue_info),
                None,
            )?;
            use crate::{startup_font_atlas::OwnedBuffer, startup_frame_commands::FrameCommands};
            // Deliberate ELF-offset sentinels verify the bridge uses the PE cells.
            let mut guest = vec![0usize; (SHIFT + (ROOT - ALIAS) as usize) / 8 + 1];
            guest[0] = usize::MAX;
            guest[(ROOT - ALIAS) as usize / 8] = usize::MAX;
            let image = guest.as_mut_ptr() as usize - ALIAS as usize;
            let status = |op| skylinevice_postgroup_sites(image, op, std::ptr::null(), 0);
            let seed = b"0123456789ABCDEF";
            qualify_seeded_grid(image)?;
            assert_eq!(status(1), STOCK);
            let (root, alias) = {
                let mut state = STATE.lock().unwrap();
                publish(&mut state.bank, image, seed, &instance, physical, &device)?;
                let root = state.bank.identity(cell(image, ROOT)).unwrap();
                let alias = state.bank.identity(cell(image, ALIAS)).unwrap();
                assert!(state.bank.retire(root).is_err());
                (root, alias)
            };
            assert_eq!(status(1), STOP);
            assert_eq!(status(0), STOP); // Already committed; never replay stock.
            let root_view = seeded_binding(image, true).unwrap();
            let alias_view = seeded_binding(image, false).unwrap();
            assert_eq!(
                root_view.descriptor().buffer,
                alias_view.descriptor().buffer
            );
            assert_eq!(
                (
                    root_view.access().publication,
                    alias_view.access().publication,
                    alias_view.access().root
                ),
                (root, alias, root)
            );
            assert_eq!(
                (
                    alias_view.range.offset,
                    alias_view.range.bytes,
                    alias_view.range.stride
                ),
                (0, 16, 16)
            );
            assert_eq!(
                (root_view.range.kind, alias_view.range.kind),
                (ViewKind::Sampled, ViewKind::Raw)
            );
            let memory = instance.get_physical_device_memory_properties(physical);
            let mut readback = OwnedBuffer::allocate(
                &device,
                &memory,
                16,
                vk::BufferUsageFlags::TRANSFER_DST,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            let mapped = readback.map_coherent()?;
            let queue = device.get_device_queue(family, 0);
            let mut frames = FrameCommands::new(&device, queue, family)?;
            let recording = frames.begin(0)?.context("fixture slot busy")?;
            let command = recording.command_buffer();
            alias_view.retain_for_recording(&mut frames, recording.key())?;
            device.cmd_copy_buffer(
                command,
                alias_view.descriptor().buffer,
                readback.handle(),
                &[vk::BufferCopy::default().size(16)],
            );
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ)],
                &[],
                &[],
            );
            let submitted = frames.submit(recording.key(), vk::SubmitInfo::default())?;
            drop((root_view, alias_view));
            let root_index = (SHIFT + (ROOT - ALIAS) as usize) / 8;
            guest.as_mut_ptr().add(root_index).write(1);
            assert_eq!(status(2), STOP); // Mixed stock/native retirement refused.
            guest.as_mut_ptr().add(root_index).write(0);
            assert_eq!(status(2), STOCK);
            assert_eq!(status(1), STOCK);
            assert!(
                seeded_binding(image, true).is_none() && seeded_binding(image, false).is_none()
            );
            assert!(frames.wait_complete(submitted, 10_000_000_000)?);
            assert_eq!(mapped.cast::<[u8; 16]>().read_unaligned(), *seed);
            assert!(!retire_device()); // logical retirement already completed
            drop(frames);
            drop(readback);
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        Ok(())
    }
}
