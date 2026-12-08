//! Row-179 nested display grid (globals `0B3CF000`): reader fences only.
//!
//! Cut rework phase 2: the sixteen roots (`025D58D0` at 025D4DAC..025D50E7) and their full views
//! (`0135DB40` at 025D5150..025D536D) run stock through the shared owners
//! (`prim::startup_prim_grid_roots`, `sv_prim::startup_prim_rawview`). Stock stores the records in
//! the cells, and the teardown at `038656C0` releases them through the existing retire cuts
//! (roots `00C95770` -> `002F2630`, views `01BC9F00` -> `01BCBAB0`).
//!
//! The readers in `062AA570` / `062AAAC0` bind these cells into the console render context
//! (`[fs:0-0x28]`, held at `[rbp-0xFE0]`) through `0023B620` / `0023F890`: phase-3 readers. Their
//! fence stays. It refuses only when the cell holds a record whose native half is registered (the
//! console context would encode a record whose legacy descriptor is null). A null cell or a stock
//! record continues stock.

/// Root cells (structured 0..6, typed 7..15) as offsets from the globals block.
const ROOTS: [usize; 16] = [
    0x6B8, 0x6C0, 0x698, 0x6A0, 0x6C8, 0x6D0, 0x6D8, 0x680, 0x678, 0x688, 0x690, 0x6B0, 0x6A8,
    0x6E0, 0x6E8, 0x6F0,
];
/// Full-view cells, same member order as `ROOTS`.
const VIEWS: [usize; 16] = [
    0x738, 0x740, 0x718, 0x720, 0x748, 0x750, 0x758, 0x700, 0x6F8, 0x708, 0x710, 0x730, 0x728,
    0x760, 0x768, 0x770,
];
const PE_SHIFT: usize = 0x10000;
static GLOBALS: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("NestedDisplayGridBuffersGlobals0B3CF000")
});

/// Cell offset of member `index` (its view cell when `explicit`).
fn cell_offset(index: usize, explicit: bool) -> Option<usize> {
    (if explicit { VIEWS } else { ROOTS }).get(index).copied()
}

/// Whether `record`, read from a root (`explicit == false`) or view cell, has a native half.
fn has_native_half(image: usize, record: usize, explicit: bool) -> anyhow::Result<bool> {
    if record == 0 {
        return Ok(false);
    }
    Ok(if explicit {
        sv_prim::startup_prim_rawview::acquire(image, record)?.is_some()
    } else {
        sv_prim::startup_prim_rawview::resolve_root(image, record)?.is_some()
    })
}

/// Fence in front of a reader load of a display grid cell. `true` continues stock.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_check_nested_display_grid_read(
    image: usize,
    index: usize,
    explicit: bool,
    site: u32,
) -> bool {
    let Some(offset) = cell_offset(index, explicit) else {
        eprintln!("SkylineVice display grid read at ELF {site:08X}: no member {index}");
        return false;
    };
    // SAFETY: the cell is a title global inside the mapped image.
    let record = unsafe {
        std::ptr::read_unaligned((image + PE_SHIFT + *GLOBALS + offset) as *const usize)
    };
    match has_native_half(image, record, explicit) {
        Ok(false) => true,
        Ok(true) => {
            eprintln!(
                "SkylineVice display grid binding awaits native recording at ELF {site:08X} \
                 (member {index}, {} {record:#x})",
                if explicit { "view" } else { "root" }
            );
            false
        }
        Err(error) => {
            eprintln!("SkylineVice display grid read at ELF {site:08X}: {error:#}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_match_the_stock_stores() {
        // 025D4FA8 call 025D58D0 / 025D4FB1 mov [0B3CF6B8], rax: member 0 root.
        assert_eq!(cell_offset(0, false), Some(0x6B8));
        // 025D5150 call 0135DB40 / 025D5155 mov [0B3CF710], rax: member 10 view.
        assert_eq!(cell_offset(10, true), Some(0x710));
        assert_eq!(cell_offset(16, false), None);
        assert_eq!(cell_offset(16, true), None);
        let mut all: Vec<usize> = ROOTS.iter().chain(VIEWS.iter()).copied().collect();
        all.sort_unstable();
        all.dedup();
        // The teardown 038656C0 releases exactly 0B3CF678..0B3CF770 (32 cells, stride 8).
        assert_eq!(all, (0..32).map(|i| 0x678 + 8 * i).collect::<Vec<_>>());
    }

    #[test]
    fn null_cells_continue_stock() {
        assert!(!has_native_half(0, 0, true).unwrap());
        assert!(!has_native_half(0, 0, false).unwrap());
    }
}
