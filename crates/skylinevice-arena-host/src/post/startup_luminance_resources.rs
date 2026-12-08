//! Engine-owned average-luminance resource bank (receiver `0BF03728`, built by `029936B0`).
//!
//! Phase 2 of the cut rework: no hook remains on the producer. The six `01BC6540` image
//! factories (`+0x28`, `+0x08`, `+0x10`, `+0x80`, `+0x350`, `+0x360`), the typed grid roots
//! (`025D58D0`), their raw aliases (`0135DB40`) and the structured child (`014C9990`) run stock;
//! the shared owners (`startup_prim_texfamily`, `startup_prim_grid_roots`, `startup_prim_rawview`,
//! `startup_prim_misc`) create the native halves keyed by the engine records that stock stores in
//! the receiver. Readers of the receiver are not fenced.
//!
//! A native pass that needs one of these buffers reads the engine cell and resolves the record
//! through the shared root front ([`luminance_buffer`]).
//!
//! The reader loads of the bank whose stock continuation reaches the thread render context or an
//! AGC import keep their fence (recipe class 4, phase-3 debt): [`skylinevice_guard_luminance_resource_reader`]
//! refuses only while a bank cell holds a record with a native half.
use crate::startup_prim_rawview::{RootBacking, resolve_root};
use anyhow::Result;
use ash::vk;
use std::sync::Arc;

static BANK: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row179SweepRow179SweepGlobal23") + 0x10000);

/// The native buffer behind one engine root of the bank, resolved through the shared root
/// registries. Holding it keeps the buffer alive (`lease`) through the recording's fence.
pub(crate) struct LuminanceBuffer {
    backing: RootBacking,
}

impl LuminanceBuffer {
    pub(crate) fn range(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.backing.buffer)
            .offset(self.backing.base)
            .range(self.backing.size)
    }
}

/// `[receiver + offset]` (an engine typed-grid root record) resolved through the shared root
/// front. `None`: the cell is empty or stock kept the record without a native resource.
pub(crate) fn luminance_buffer(
    image: usize,
    offset: usize,
) -> Result<Option<Arc<LuminanceBuffer>>> {
    let cell = image + *BANK + offset;
    let root = unsafe { (cell as *const usize).read_unaligned() };
    if root == 0 {
        return Ok(None);
    }
    let backing = resolve_root(image, root)?;
    if backing.is_none() {
        sv_core::startup_guard_log::observe_once("luminance root without native buffer", offset as u64, || {
            format!("average-luminance receiver +{offset:#x} holds root {root:#x} without a native buffer; stock record only")
        });
    }
    Ok(backing.map(|backing| Arc::new(LuminanceBuffer { backing })))
}

/// Bank cells stock fills: the six `01BC6540` backings and the typed-root / raw-view /
/// structured records of both buffer regions.
const CELLS: [usize; 23] = [
    8, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38, 0x40, 0x48, 0x50, 0x58, 0x60, 0x68, 0x70, 0x78, 0x80,
    0x88, 0x350, 0x358, 0x360, 0x368, 0x370, 0x378,
];

/// The first bank cell whose engine record has a native half in a shared registry.
fn native_cell(image: usize) -> Result<Option<(usize, usize)>> {
    for offset in CELLS {
        let record = unsafe { ((image + *BANK + offset) as *const usize).read_unaligned() };
        if record == 0 {
            continue;
        }
        if crate::startup_prim_texfamily::resolve_backing(image, record).is_some()
            || resolve_root(image, record)?.is_some()
        {
            return Ok(Some((offset, record)));
        }
    }
    Ok(None)
}

/// Reader fence at a stock load of the bank (ESI = ELF site). 0: stock continues. 2: the
/// reader would hand a natively owned record to the render context (named refusal).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_luminance_resource_reader(image: usize, site: u32) -> u32 {
    sv_core::startup_guard_log::effect_bridge_result("guard luminance resource reader", || {
        if let Some((offset, record)) = native_cell(image)? {
            anyhow::bail!(
                "average-luminance reader at ELF {site:#010x} needs a native binding: receiver +{offset:#x} record {record:#x} is native"
            );
        }
        Ok(0)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    #[test]
    fn bank_is_the_receiver_pe_rva() {
        assert_eq!(
            *super::BANK,
            sv_core::sym!("Row179SweepRow179SweepGlobal23") + 0x10000,
            "PE RVA of ELF 0BF03728"
        );
    }

    #[test]
    fn fenced_cells_are_the_stock_receiver_slots() {
        assert!(super::CELLS.windows(2).all(|w| w[0] < w[1]));
        assert!(super::CELLS.iter().all(|offset| offset % 8 == 0 && *offset <= 0x378));
    }
}
