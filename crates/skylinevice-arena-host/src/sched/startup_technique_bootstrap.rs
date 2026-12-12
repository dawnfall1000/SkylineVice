//! CPU portion of the device stage at 0851BF27..0851BF66. The title owns
//! the registry, including deduplication and the contents of every row.

use std::sync::OnceLock;

const SEEDS: [u32; 4] = [0xf313_6c1c, 0x74ce_311e, 0xfd37_c39e, 0xba24_d58e];
type Rows = [[u32; 20]; 4];

// Diagnostic evidence only. Keep the original image identity and owned values,
// never a borrowed registry pointer or a selector admission for later effects.
static FIRST_BOOTSTRAP: OnceLock<(usize, Rows)> = OnceLock::new();

fn replay(mut lookup: impl FnMut(u32) -> u32) -> [u8; 4] {
    // The four caller comparisons consume AL only. An unexpected ID does
    // not prevent the remaining CPU registrations.
    SEEDS.map(|seed| lookup(seed) as u8)
}

/// # Safety
/// The renderer worker owns the live title registry at this device-stage point.
/// The attached image and its CPU lookup function must remain mapped throughout.
pub(super) unsafe fn register(pe_base: usize) {
    let at = |va: usize| pe_base + 0x10000 + va;
    let count = at(sv_core::sym!("g_RetailTechniqueGroupCount")) as *const u32;
    // SAFETY: 00329E30 is the stock CPU lookup with the seed in EDI. The
    // count is a mapped title dword observed before and after the four calls.
    let (before, ids, after) = unsafe {
        let lookup = std::mem::transmute::<usize, unsafe extern "sysv64" fn(u32) -> u32>(
            at(sv_core::sym!("LookupOrRegisterRetailTechniqueGroup")),
        );
        let before = count.read_unaligned();
        let ids = replay(|seed| lookup(seed));
        (before, ids, count.read_unaligned())
    };

    let column8 = if ids == [0, 1, 2, 3] && after >= 4 {
        let rows = at(sv_core::sym!("g_RetailTechniqueGroupRows")) as *const Rows;
        // SAFETY: the four completed calls returned exactly these populated
        // slots. Copy only their 20-dword rows before mode-zero registration.
        let snapshot = unsafe { rows.read_unaligned() };
        let _ = FIRST_BOOTSTRAP.set((pe_base, snapshot));
        Some(snapshot.map(|row| row[8]))
    } else {
        None
    };
    eprintln!(
        "SkylineVice technique group bootstrap seeds={SEEDS:08x?} ids={ids:?} count={before}->{after} column8={column8:08x?}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_uses_retail_order_and_keeps_going_after_an_unexpected_id() {
        let mut calls = Vec::new();
        let ids = replay(|seed| {
            calls.push(seed);
            [0x100, 0x109, 0x102, 0x103][calls.len() - 1]
        });
        assert_eq!(calls, [0xf313_6c1c, 0x74ce_311e, 0xfd37_c39e, 0xba24_d58e]);
        assert_eq!(ids, [0, 9, 2, 3]);
    }
}
