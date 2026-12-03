//! Row 189's independent VFX visibility buffer (retail ELF 02523670).
//!
//! The root constructor at 025236B0 uses 0x1000 elements, 0x0C stride,
//! format 0x2D, options 0x88 and no source. The explicit view at 025236D8
//! uses {first: 0, count: -1, kind: 0}; 025236DD publishes only that view.
//! This is separate from row 188's projected-decal techniques and the
//! row 189 particle buffer bank. No content is defined by this producer.
//!
//! The parent selects `vfxvbuffer_draw` and `vfxvbufferalphaclip_draw` at
//! 025235F4/02523600. The draw packet writers read the root count through
//! the view (e.g. 0092161E -> 00921629), then encode the element index in
//! the draw constants (009216B8). 02523622/0252363B resolves and stores the
//! binding key; 0207849D/020784B0 routes the view into the render-context
//! binding cache before draw submission. 02F926BC also passes the view's
//! descriptor ID to the resource tracker. Those stock GPU uses are not
//! lowered here; leaving the guest cell null must not silently skip them.

use crate::{
    renderer_memory::with_startup_row189_vfx_vbuffer, startup_font_atlas::OwnedBuffer,
    startup_guard_log::effect_bridge_result,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Arc};

const ELF_TO_PE: usize = 0x10000;
const CALLER_RETURN: usize = 0x0252_35c3 + ELF_TO_PE;
const VIEW_CELL: usize = 0x0d06_9c08 + ELF_TO_PE;
const COUNT: u32 = 0x1000;
const STRIDE: u32 = 0x0c;
const SIZE: vk::DeviceSize = COUNT as u64 * STRIDE as u64;

// Exact RIP-relative reader sites in the retail executable, excluding the
// constructor's previous-view read and the lifecycle retirement read below.
const CAPACITY_READERS: [usize; 3] = [0x002f_0f98, 0x002f_1472, 0x0092_161e];
const BINDERS: [usize; 5] = [
    0x0207_84b0,
    0x0207_8521,
    0x0208_14fd,
    0x023f_defe,
    0x0649_04d1,
];
const TRACKERS: [usize; 5] = [
    0x02f9_266d,
    0x02f9_3028,
    0x031d_8ad6,
    0x031d_98fa,
    0x06f6_daf2,
];

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REJECT: u32 = 2;

/// The full-range structured view retains its root; it is a Vulkan storage
/// descriptor, not a texel view and not a second backing allocation.
pub(crate) struct Row189VfxVbuffer {
    root: OwnedBuffer,
}

impl Row189VfxVbuffer {
    pub(crate) fn geometry(&self) -> (u32, u32) {
        (COUNT, STRIDE)
    }

    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.root.handle())
            .offset(0)
            .range(SIZE)
    }
}

// Store this in RendererPool. Clear after device idle and before device
// destruction, with frame leases already drained by renderer teardown.
pub(crate) type Banks = BTreeMap<usize, Arc<Row189VfxVbuffer>>;

/// A native submitter must retain this lease until its GPU work completes.
/// Dropping the lifecycle publication only removes the registry's lease.
pub(crate) fn row189_vfx_vbuffer(image: usize) -> Result<Option<Arc<Row189VfxVbuffer>>> {
    Ok(with_startup_row189_vfx_vbuffer(|_, _, _, banks| Ok(banks.get(&image).cloned()))?.flatten())
}

/// Replace the child call at ELF 025235BE as a unit (rejoin at 025235C3).
/// On REJECT, trap rather than rejoin: a failed stock backing would enter the
/// required explicit view's null-root diagnostic at 0135E038.
///
/// # Safety
/// `image` must be a live retail PE mapping through the view publication cell.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_row189_vfx_vbuffer(
    image: usize,
    caller: usize,
) -> u32 {
    effect_bridge_result("prepare row 189 VFX vbuffer", || {
        if caller.checked_sub(image) != Some(CALLER_RETURN) {
            return Ok(STOCK);
        }
        let cell = image
            .checked_add(VIEW_CELL)
            .context("VFX vbuffer cell overflow")?;
        // SAFETY: An admitted bridge call provides the mapped publication cell.
        let occupied = unsafe { (cell as *const usize).read_unaligned() != 0 };
        with_startup_row189_vfx_vbuffer(|instance, physical, device, banks| {
            ensure!(
                !banks.contains_key(&image),
                "duplicate or mixed row 189 VFX vbuffer owner"
            );
            if occupied {
                return Ok(STOCK);
            }
            // SAFETY: The pool lock keeps this device and its physical device live.
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            ensure!(
                SIZE <= u64::from(limits.max_storage_buffer_range),
                "row 189 VFX vbuffer exceeds Vulkan storage range"
            );
            // SAFETY: Same pool ownership, with no external access to the new allocation.
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let root = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    SIZE,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )
            }
            .context(
                "row 189 VFX vbuffer root allocation failed before its required explicit view",
            )?;
            banks.insert(image, Arc::new(Row189VfxVbuffer { root }));
            eprintln!(
                "SkylineVice retained row 189 VFX vbuffer and full-range view ({SIZE:#x} bytes)"
            );
            Ok(NATIVE)
        })?
        .context("missing renderer for row 189 VFX vbuffer")
    })
    .unwrap_or(REJECT)
}

/// For an exact reader above, STOCK continues the original code and REJECT
/// traps before the unlowered reader can interpret a null guest view.
/// `site` is the ELF instruction address, not the PE RVA or host pointer.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_startup_row189_vfx_vbuffer(
    image: usize,
    site: usize,
) -> u32 {
    effect_bridge_result("guard row 189 VFX vbuffer consumer", || {
        ensure!(
            CAPACITY_READERS.contains(&site) || BINDERS.contains(&site) || TRACKERS.contains(&site),
            "unknown row 189 VFX vbuffer reader at ELF {site:#x}"
        );
        if row189_vfx_vbuffer(image)?.is_some() {
            anyhow::bail!("row 189 VFX vbuffer reader at ELF {site:#x} needs native lowering");
        }
        Ok(STOCK)
    })
    .unwrap_or(REJECT)
}

/// Mode 1 of ELF 081D8690 retires the standalone view then its root. At
/// 081D8739, native ownership skips that stock destruction through 081D87A2,
/// but the attach thunk must still zero word [0D0B51B0] (081D8740) and resume at
/// 081D87A9 to retire the unrelated neighbor [0D069C00] normally.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_row189_vfx_vbuffer(image: usize) -> u32 {
    effect_bridge_result("retire row 189 VFX vbuffer", || {
        Ok(with_startup_row189_vfx_vbuffer(|_, _, _, banks| {
            Ok(if banks.remove(&image).is_some() {
                NATIVE
            } else {
                STOCK
            })
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(REJECT)
}
