//! C26 planner follow-up: the remaining readers that can be lowered at shared choke points
//! without a console record, and the selection registry a native recorder reads.
//!
//! Evidence (retail ELF VAs, PE RVA = VA + 0x10000; static, no boot):
//!
//! * The whole probe-pass tree (`064729A0`, `064763A0`, `06476730`, `06477550`, `06477930`) is only
//!   reachable from the queued callback `02D73FB0 -> 02D73FC0`. IDA xrefs are exact: `064729A0` is
//!   called only from `02D7713E/4B`, `064763A0` from `02D77153` and `064729A0`, `06476730` from
//!   `064763A0` and the tail jump in `06477550`, `06477550` only from `064729A0`, `06477930` only
//!   from `06477550`.
//! * Slice-table loops. `06476977..06476A0D` and `06476DC1..06476E55` iterate the slice table
//!   `0BEFBC48` and, per entry, read `[slice+8]` (the console backing) to decide whether to call
//!   `RecordResourceAccessBookkeeping(0x85/0x83)`. The first loop already has the stock null arm
//!   (`test rdx,rdx; jz 064769DC`), the second dereferences the backing unconditionally. Native
//!   slices are published as null guest entries, so both loops skip the record exactly like the
//!   stock "untracked resource" arm: the console record is hazard bookkeeping for console cache
//!   state and the native owner tracks the image. The next instruction at each target is the loop
//!   increment, with RAX (table base), ESI (`word 0E7BBC50`) and R13/R15 untouched.
//! * `+D8` texture setters. `0164F817`, `01653502` and `06427633` call the interface object that
//!   `E3CF390[ctx index]` holds. The object is built in `02D73FC0` (`6B700(16)`, vtable
//!   `0A3DC2C8` for graphics, `0A3DC5E8` for compute, the context pointer at `+8`). Slot `+D8` of the
//!   graphics vtable is `00226090` (compute: `00127670`): store `desc` into the context slot table
//!   `[ctx+40h+(slot>>2)*8]`, set dirty bit `slot&3`, release the previous legacy descriptor pool
//!   reference. A native LUT has no console descriptor, so the call is replaced by recording the
//!   selection `(image, ctx, slot) -> LUT token` for the native recorder. `09ED2AE0`, cited by an
//!   earlier pass as the context vtable, is a function-pointer dispatch table indexed by op
//!   (`call [rax+r13*8]` at `01208123`, `01209ED2`, `0120AD30`, `0249FA60`), not a vtable.
//!
//! Nothing here fabricates a console record: a stale or foreign identity is a refusal.

use anyhow::{Result, ensure};
use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::startup_row180_c26::{
    BANK_ROOT, acquire_image, acquire_slice, resolve_reader_token, skylinevice_row180_c26_binding,
};

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REFUSE: u32 = 2;

const ELF_TO_PE: usize = 0x10000;
const SLICE_TABLE: usize = 0x0BEF_BC48;

/// Slice-table loop reads (first dereference of the table entry).
pub(crate) static SLICE_LOOP_A: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180C26PlannerSliceLoopsAnchor6") as u32);
pub(crate) static SLICE_LOOP_B: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180C26PlannerSliceLoopsAnchor9") as u32);
/// `mov rax,[LUT]; ... call [rax+0D8h]` texture setter windows.
pub(crate) static SET_TEXTURE_SITES: std::sync::LazyLock<[u32; 3]> = std::sync::LazyLock::new(|| {
    [sv_core::sym!("Row180C26GuardsAnchor26") as u32, sv_core::sym!("Row180C26GuardsAnchor27") as u32, sv_core::sym!("Row180C26GuardsAnchor35") as u32]
});

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn ReadProcessMemory(
        process: *mut std::ffi::c_void,
        address: *const u8,
        buffer: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}

fn read_u64(address: usize) -> Result<u64> {
    let mut bytes = [0u8; 8];
    let mut read = 0;
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const u8,
            bytes.as_mut_ptr(),
            8,
            &mut read,
        )
    };
    ensure!(ok != 0 && read == 8, "unreadable guest memory {address:#x}");
    Ok(u64::from_le_bytes(bytes))
}

fn guest_u64(image: usize, elf: usize) -> Result<u64> {
    read_u64(
        image
            .checked_add(ELF_TO_PE + elf)
            .ok_or_else(|| anyhow::anyhow!("guest overflow"))?,
    )
}

fn bridge(op: &str, work: impl FnOnce() -> Result<u32>) -> u32 {
    match work() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("SkylineVice row 180 C26 planner follow-up {op}: {error:#}");
            REFUSE
        }
    }
}

/// `(image, ctx, slot word) -> LUT reader token` for the native recorder.
type SelectionKey = (usize, usize, u16);
static SELECTED: Mutex<BTreeMap<SelectionKey, usize>> = Mutex::new(BTreeMap::new());

fn selected() -> Result<std::sync::MutexGuard<'static, BTreeMap<SelectionKey, usize>>> {
    SELECTED
        .lock()
        .map_err(|_| anyhow::anyhow!("C26 selection lock poisoned"))
}

/// Token recorded for a native LUT bind of `slot` on the interface object `ctx`. The token still
/// resolves through [`resolve_reader_token`]; a retired bank yields an error there, never stock.
pub(crate) fn selected_lut_token(image: usize, ctx: usize, slot: u16) -> Option<usize> {
    selected().ok()?.get(&(image, ctx, slot)).copied()
}

/// All recorded selections of `image`, ordered by `(ctx, slot)`.
pub(crate) fn selections(image: usize) -> Vec<(usize, u16, usize)> {
    match selected() {
        Ok(all) => all
            .iter()
            .filter(|((owner, ..), _)| *owner == image)
            .map(|((_, ctx, slot), token)| (*ctx, *slot, *token))
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// The recorded token resolved against the live bank.
pub(crate) fn resolve_selection(
    image: usize,
    ctx: usize,
    slot: u16,
) -> Result<Option<crate::startup_reader_chokes::NativeBinding>> {
    match selected_lut_token(image, ctx, slot) {
        Some(token) => resolve_reader_token(image, token),
        None => Ok(None),
    }
}

/// Called from `retire_prim_owners` with the other C26 retirement.
pub(crate) fn retire_device() -> bool {
    match SELECTED.lock() {
        Ok(mut all) => {
            let live = !all.is_empty();
            all.clear();
            live
        }
        Err(poisoned) => {
            poisoned.into_inner().clear();
            true
        }
    }
}

/// SysV `(image, site, index, table)` from the slice-table loops: `index` is `ECX` after the
/// `r12*[rbp-208h]+r14d` computation and `table` is `RAX` = `[0BEFBC48]`.
/// 0: replay stock; 1: native slice entry (take the loop's untracked arm); 2: focused stop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c26p_slice(
    image: usize,
    site: u32,
    index: u32,
    table: usize,
) -> u32 {
    bridge("slice", || {
        ensure!(
            site == (*SLICE_LOOP_A) || site == (*SLICE_LOOP_B),
            "{site:08X} is not a C26 slice loop reader"
        );
        // No native planner bank for this image: the stock objects (or the quality bank,
        // which owns only the LUT) serve the loop unchanged.
        if acquire_image(image, BANK_ROOT).is_none() {
            return Ok(STOCK);
        }
        ensure!(
            acquire_slice(image, index).is_some(),
            "C26 slice {index} is not published by the native bank"
        );
        ensure!(table != 0, "C26 slice loop without a slice table");
        ensure!(
            usize::try_from(guest_u64(image, SLICE_TABLE)?)? == table,
            "C26 slice loop table differs from the published cell"
        );
        let address = table
            .checked_add(
                usize::try_from(index)?
                    .checked_mul(8)
                    .ok_or_else(|| anyhow::anyhow!("slice offset"))?,
            )
            .ok_or_else(|| anyhow::anyhow!("slice address"))?;
        ensure!(
            read_u64(address)? == 0,
            "mixed stock/native C26 slice {index}"
        );
        Ok(NATIVE)
    })
}

/// SysV `(image, site, slot word, ctx)` from the three LUT `+D8` setter windows.
/// 0: replay stock; 1: selection recorded, skip the call; 2: focused stop.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_c26p_settexture(
    image: usize,
    site: u32,
    slot: u32,
    ctx: usize,
) -> u32 {
    bridge("settexture", || {
        ensure!(
            SET_TEXTURE_SITES.contains(&site),
            "{site:08X} is not a C26 LUT setter window"
        );
        let token = unsafe { skylinevice_row180_c26_binding(image, site, 0) };
        match token {
            0 => return Ok(STOCK),
            1 => anyhow::bail!("C26 LUT setter {site:08X} refused by the bank"),
            _ => {}
        }
        ensure!(ctx != 0, "C26 LUT setter without an interface object");
        ensure!(slot <= u32::from(u16::MAX), "slot word wider than u16");
        selected()?.insert((image, ctx, slot as u16), token);
        Ok(NATIVE)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_row180_c26::{Inputs, LUT, test_publish_bank, test_unpublish_bank};
    use ash::{Device, Instance, vk};

    #[test]
    fn no_bank_replays_stock_and_unknown_sites_stop() {
        for site in [(*SLICE_LOOP_A), (*SLICE_LOOP_B)] {
            assert_eq!(
                unsafe { skylinevice_row180_c26p_slice(0x10000, site, 3, 0) },
                STOCK
            );
        }
        for site in *SET_TEXTURE_SITES {
            assert_eq!(
                unsafe { skylinevice_row180_c26p_settexture(0x10000, site, 0x34, 8) },
                STOCK
            );
        }
        assert_eq!(
            unsafe { skylinevice_row180_c26p_slice(0x10000, sv_core::sym!("Row180C26GuardsAnchor49") as u32, 3, 0) },
            REFUSE
        );
        assert_eq!(
            unsafe { skylinevice_row180_c26p_settexture(0x10000, 0x0164_F817, 0, 8) },
            REFUSE
        );
        assert!(selected_lut_token(0x10000, 8, 0x34).is_none());
    }

    fn with_gpu(work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device)) {
        let entry = unsafe { ash::Entry::load().unwrap() };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let inst = unsafe {
            entry
                .create_instance(
                    &vk::InstanceCreateInfo::default().application_info(&app),
                    None,
                )
                .unwrap()
        };
        let phys = unsafe { inst.enumerate_physical_devices().unwrap() }
            .into_iter()
            .find(|&p| unsafe {
                inst.get_physical_device_properties(p).device_type
                    == vk::PhysicalDeviceType::DISCRETE_GPU
            })
            .unwrap();
        let props = unsafe { inst.get_physical_device_properties(phys) };
        eprintln!(
            "device: {}",
            props
                .device_name_as_c_str()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        );
        let queue = unsafe { inst.get_physical_device_queue_family_properties(phys) }
            .iter()
            .position(|q| q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .unwrap() as u32;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue)
            .queue_priorities(&[1.0])];
        let mut features = vk::PhysicalDeviceVulkan13Features::default()
            .synchronization2(true)
            .dynamic_rendering(true);
        let core = vk::PhysicalDeviceFeatures::default().image_cube_array(true);
        let device = unsafe {
            inst.create_device(
                phys,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_features(&core)
                    .push_next(&mut features),
                None,
            )
            .unwrap()
        };
        work(&inst, phys, &device);
        unsafe {
            device.destroy_device(None);
            inst.destroy_instance(None);
        }
    }

    #[test]
    fn slice_skip_and_lut_selection_follow_the_native_bank_on_the_real_device() {
        use crate::startup_reader_chokes::{ImageRole, NativeBinding};
        with_gpu(|inst, phys, device| unsafe {
            let mut guest = vec![0u8; LUT + ELF_TO_PE + 8];
            let image = guest.as_mut_ptr() as usize;
            let inputs = Inputs {
                quality: false,
                levels: 5,
                size: 64,
                shadow_size: 1024,
                scene_flag: false,
            };
            let mut table = vec![0usize; 5 * 16];
            let at = SLICE_TABLE + ELF_TO_PE;
            guest[at..at + 8].copy_from_slice(&(table.as_ptr() as usize).to_le_bytes());
            test_publish_bank(inst, phys, device, image, inputs).unwrap();
            let base = table.as_ptr() as usize;

            for site in [(*SLICE_LOOP_A), (*SLICE_LOOP_B)] {
                assert_eq!(skylinevice_row180_c26p_slice(image, site, 0, base), NATIVE);
                assert_eq!(skylinevice_row180_c26p_slice(image, site, 79, base), NATIVE);
                // Not published by the 5-level bank, wrong table, or a stock-written entry.
                assert_eq!(skylinevice_row180_c26p_slice(image, site, 80, base), REFUSE);
                assert_eq!(
                    skylinevice_row180_c26p_slice(image, site, 3, base + 8),
                    REFUSE
                );
                assert_eq!(skylinevice_row180_c26p_slice(image, site, 3, 0), REFUSE);
            }
            table[7] = 0xDEAD_0000;
            assert_eq!(
                skylinevice_row180_c26p_slice(image, (*SLICE_LOOP_A), 7, base),
                REFUSE
            );
            table[7] = 0;
            // A different image has no native bank.
            assert_eq!(
                skylinevice_row180_c26p_slice(image + 0x10000, (*SLICE_LOOP_A), 7, base),
                STOCK
            );

            let ctx = 0x7000_1230usize;
            let mut tokens = Vec::new();
            for (n, site) in (*SET_TEXTURE_SITES).into_iter().enumerate() {
                let slot = 0x34 + 4 * n as u32;
                assert_eq!(
                    skylinevice_row180_c26p_settexture(image, site, slot, ctx),
                    NATIVE
                );
                let token = selected_lut_token(image, ctx, slot as u16).unwrap();
                assert!(token > 1);
                tokens.push(token);
                match resolve_selection(image, ctx, slot as u16).unwrap().unwrap() {
                    NativeBinding::Image { role, view, .. } => {
                        assert_eq!(role, ImageRole::Sampled);
                        assert_ne!(view, vk::ImageView::null());
                    }
                    _ => panic!("expected an image binding"),
                }
            }
            assert!(tokens.windows(2).all(|w| w[0] == w[1]), "one LUT identity");
            assert_eq!(selections(image).len(), 3);
            assert_eq!(
                skylinevice_row180_c26p_settexture(image, SET_TEXTURE_SITES[0], 0x34, 0),
                REFUSE
            );

            // A stock-written guest cell mixes ownership: refuse, record nothing new.
            guest[LUT + ELF_TO_PE] = 1;
            assert_eq!(
                skylinevice_row180_c26p_settexture(image, SET_TEXTURE_SITES[0], 0x90, ctx),
                REFUSE
            );
            assert!(selected_lut_token(image, ctx, 0x90).is_none());
            guest[LUT + ELF_TO_PE] = 0;

            // Retirement: the registry forgets and the bank no longer serves the loops.
            assert!(retire_device());
            assert!(selections(image).is_empty());
            test_unpublish_bank(image);
            assert_eq!(
                skylinevice_row180_c26p_slice(image, (*SLICE_LOOP_A), 7, base),
                STOCK
            );
            assert_eq!(
                skylinevice_row180_c26p_settexture(image, SET_TEXTURE_SITES[0], 0x34, ctx),
                STOCK
            );
        });
    }
}
