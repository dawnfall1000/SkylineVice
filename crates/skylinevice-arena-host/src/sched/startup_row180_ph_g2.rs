//! Row 180 post-hair geometry (G2): unit box/quad/mesh geometry, the seeded and
//! generated vertex/index streams, the C14 companions, the C21 keyed targets and
//! the C28 billboard bank.
//!
//! Cut rework phase 2: every one of those resources is created by stock code.
//! The vertex/index wrappers (`02C228A0`, `02C1E8B0`, `02C1FF10`, `02C20180`)
//! and the structured children run the CPU-initialised owner (`02C1F370`,
//! `014C9990`), the C28 triple shell `025D3360` the grid-root and raw-view
//! owners, the C21 targets the keyed-target owner (`0386A690`/`0386A650`) and
//! their aliases the texture-family owner (`01BC9700`); stock stores the real
//! records in their engine cells. No resource, uploader or private bank is left
//! here.
//!
//! What remains are class-4 readers: stock code that goes on to a console call
//! with the record it just read. Each one asks the shared registries whether
//! that record has a native resource:
//!
//! * the billboard draws `0634A296 -> 0650A540` and `0634A2AA -> 002FE400`
//!   (AGC `sceAgcDcbSetBaseIndirectArgs` / `sceAgcCbSetShRegisterRangeDirect`)
//!   and the six generated-geometry loads feeding `00300190
//!   EmitRetailInstancedIndexedDraw` (AGC `sceAgcDcbSetNumInstances`) stop by
//!   name on a native record;
//! * the streaming-feedback alias select `0134F8B4` (continues into
//!   `sceAgcDcbWaitRegMem` / `RecordScheduledItemComputeDispatch`) takes its
//!   native continuation for a native alias view, as before.
use anyhow::{Result, ensure};
use sv_core::startup_guard_log::effect_bridge_result;
use sv_prim::startup_prim_rawview as rawview;

const PE: usize = 0x10000;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const TRAP: u32 = 3;

fn read<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

/// The detour snapshot: `_SAVE` register spill of attach_ps5_row188_189.
#[derive(Clone, Copy)]
struct Guest {
    image: usize,
    spill: usize,
}

impl Guest {
    fn saved(self, off: usize) -> usize {
        read(self.spill + off)
    }
    fn rdi(self) -> usize {
        self.saved(32)
    }
    fn rdx(self) -> usize {
        self.saved(48)
    }
}

/// A root record (typed grid, CPU-initialised or structured) with a native buffer.
fn native_root(image: usize, record: usize) -> Result<bool> {
    Ok(record != 0 && rawview::resolve_root(image, record)?.is_some())
}

/// Generated-geometry lane loads (`0BED1EE8` vertex, `0BED1EF0` index).
fn generated_lane(site: usize) -> Option<usize> {
    let lane0 = [
        sv_core::sym!("Row180PhG2ReadersAnchor69"),
        sv_core::sym!("Row180PhG2ReadersAnchor72"),
    ];
    let lane1 = [
        sv_core::sym!("Row180PhG2ReadersAnchor70"),
        sv_core::sym!("Row180PhG2ReadersAnchor71"),
        sv_core::sym!("Row180PhG2ReadersAnchor73"),
        sv_core::sym!("Row180PhG2ReadersAnchor74"),
    ];
    if lane0.contains(&site) {
        Some(0)
    } else if lane1.contains(&site) {
        Some(1)
    } else {
        None
    }
}

fn operate(g: Guest, site: usize) -> Result<u32> {
    if site == sv_core::sym!("EmitBillboardMaterialModePacket")
        || site == sv_core::sym!("EmitBillboardMeshDraw")
    {
        // RDI = the billboard CPU shell; +8 vertex, +0x10 index record.
        let shell = g.rdi();
        if shell == 0 {
            return Ok(STOCK);
        }
        for offset in [8usize, 0x10] {
            let record = read::<usize>(shell + offset);
            if native_root(g.image, record)? {
                anyhow::bail!(
                    "billboard draw at {site:#x} needs a native consumer: shell {shell:#x} +{offset:#x} record {record:#x} is native"
                );
            }
        }
        return Ok(STOCK);
    }
    if let Some(lane) = generated_lane(site) {
        let cell = sv_core::sym!("Row180PhG2Generated0BED1EE8") + lane * 8;
        let record = read::<usize>(g.image + PE + cell);
        if native_root(g.image, record)? {
            anyhow::bail!(
                "generated geometry {cell:#010x} record {record:#x} at {site:#x} is native; \
                 00300190 EmitRetailInstancedIndexedDraw has no native owner"
            );
        }
        return Ok(STOCK);
    }
    if site == sv_core::sym!("Row180PhG2InlineAnchor109") {
        // `mov r15, [rdi + rdx*8 + 0x58]`: the selected lane's alias view.
        let (shell, lane) = (g.rdi(), g.rdx());
        if shell == 0 || lane >= 3 {
            return Ok(STOCK);
        }
        let alias = read::<usize>(shell + 0x58 + lane * 8);
        return Ok(if alias != 0 && rawview::acquire(g.image, alias)?.is_some() {
            NATIVE
        } else {
            STOCK
        });
    }
    anyhow::bail!("unknown row 180 post-hair G2 site {site:#x}")
}

/// # Safety
/// Installed only at checked retail instruction boundaries. `spill` is the
/// shared detour snapshot, `frame` is retail RBP and `rbx` is retail RBX.
/// Status 0 replays stock, 1 takes the native continuation, 3 traps.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g2(
    image: usize,
    site: usize,
    _frame: usize,
    spill: usize,
    _rbx: usize,
    _r15: usize,
) -> u32 {
    effect_bridge_result("row 180 post-hair G2", || {
        ensure!(image != 0 && spill != 0, "missing G2 call snapshot");
        operate(Guest { image, spill }, site)
    })
    .unwrap_or(TRAP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_lanes_follow_the_stock_cells() {
        assert_eq!(generated_lane(sv_core::sym!("Row180PhG2ReadersAnchor69")), Some(0));
        assert_eq!(generated_lane(sv_core::sym!("Row180PhG2ReadersAnchor74")), Some(1));
        assert_eq!(generated_lane(sv_core::sym!("EmitBillboardMeshDraw")), None);
    }

    #[test]
    fn empty_shells_and_unowned_records_run_stock() {
        let spill = [0usize; 0x20];
        let g = Guest { image: 0x7ff0_0000_0000, spill: spill.as_ptr() as usize };
        // RDI = 0: no shell to inspect.
        assert_eq!(operate(g, sv_core::sym!("EmitBillboardMeshDraw")).unwrap(), STOCK);
        assert_eq!(operate(g, sv_core::sym!("Row180PhG2InlineAnchor109")).unwrap(), STOCK);
        assert!(!native_root(g.image, 0).unwrap());
    }
}
