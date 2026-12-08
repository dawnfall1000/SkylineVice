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
}
