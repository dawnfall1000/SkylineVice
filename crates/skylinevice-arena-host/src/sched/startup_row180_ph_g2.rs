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
//!
//! And the console acceleration-structure producers, which belong to the
//! native RT owner (crate `sv-rt`) and are never stock (r218):
//!
//! * `02C22A52` / `063EF5BA call 02C22A80 WriteRetailTriangleGeometryBuildRow`
//!   (-> `01364A80 CreateRetailTriangleAccelerationStructureOwner`) are
//!   skipped; the unit geometry's `+0x28` / `+0x18` stay null. Both callers
//!   only return after the call. The geometry owner in `rdi` is decoded there
//!   for the native RT scene (`startup_rt_scene_read::capture_unit_geometry`),
//!   which builds its BLAS in the native body of render job 37/78;
//! * `06401496 ReadBillboard32BlasGeometryChildren` decodes the BB32 shell's
//!   engine records into the native BLAS input ([`billboard_blas_input`]) and
//!   stops by name: its continuation reaches `064019E5 call 01366FC0
//!   BuildRetailBlasConfigurationAndCompaction` and the RT scene registry is
//!   not wired there.
#[path = "startup_row180_billboard_blas.rs"]
mod billboard_blas;
pub(crate) use billboard_blas::BillboardBlasInput;
// Shared with the native RT scene reader (`rt/startup_rt_scene_read.rs`).
pub(crate) use billboard_blas::{PositionStream, build as build_blas_input, decode_shell as decode_billboard_shell};

use anyhow::{Result, ensure};
use std::collections::BTreeMap;
use std::sync::Mutex;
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

/// Decoded native BLAS input per (image, billboard cell), or the decoder
/// refusal, with a per-cell decode generation.
static BLAS: Mutex<BTreeMap<(usize, usize), (u64, std::result::Result<BillboardBlasInput, String>)>> =
    Mutex::new(BTreeMap::new());

/// Native BLAS input for the BB32 shell cell (`g_RetailBillboard32VertexShell`),
/// decoded from its engine records at the last `06401496` visit.
pub(crate) fn billboard_blas_input(image: usize, cell: usize) -> Result<BillboardBlasInput> {
    let blas = BLAS.lock().unwrap_or_else(|e| e.into_inner());
    match blas.get(&(image, cell)) {
        Some((_, Ok(input))) => Ok(input.clone()),
        Some((_, Err(why))) => anyhow::bail!("billboard BLAS input refused: {why}"),
        None => anyhow::bail!("billboard cell {cell:#x} has no decoded BLAS input"),
    }
}

fn decode_billboard_blas(image: usize, cell: usize, shell: usize) {
    let mut blas = BLAS.lock().unwrap_or_else(|e| e.into_inner());
    let generation = blas.get(&(image, cell)).map_or(1, |(generation, _)| generation + 1);
    let decoded = billboard_blas::decode_shell(shell, generation).map_err(|e| format!("{e:#}"));
    blas.insert((image, cell), (generation, decoded));
}

/// The two unit-geometry calls to 02C22A80 (02C22A52, 063EF5BA).
fn as_row_site(site: usize) -> bool {
    site == sv_core::sym!("Row180PhG2Void") || site == sv_core::sym!("Row180PhG2Void5")
}

fn operate(g: Guest, site: usize) -> Result<u32> {
    if as_row_site(site) {
        // Console triangle-AS row (02C22A80 -> 01364A80): never run. RDI = the geometry owner
        // (first argument of 02C22A80); its vertex/index records feed the native BLAS instead.
        crate::startup_rt_scene_read::capture_unit_geometry(g.image, g.rdi());
        return Ok(NATIVE);
    }
    if site == sv_core::sym!("ReadBillboard32BlasGeometryChildren") {
        // RDX = the BB32 shell loaded at 064013D0 from 0BF2B008.
        let shell = g.rdx();
        if shell == 0 {
            return Ok(STOCK);
        }
        let cell = sv_core::sym!("g_RetailBillboard32VertexShell");
        decode_billboard_blas(g.image, cell, shell);
        let blas = match billboard_blas_input(g.image, cell) {
            Ok(input) => format!(
                "native BLAS input ready ({} positions, {} triangles, generation {})",
                input.positions.len(),
                input.triangles.len(),
                input.generation
            ),
            Err(why) => format!("{why:#}"),
        };
        anyhow::bail!(
            "BB32 ray-scene geometry at {site:#x} needs the native RT owner: shell {shell:#x}; {blas}; \
             064019E5 -> 01366FC0 BuildRetailBlasConfigurationAndCompaction is a console BLAS builder"
        );
    }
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

    #[test]
    fn console_as_rows_are_skipped_and_bb32_blas_stops_by_name() {
        let mut spill = [0usize; 0x20];
        let g = Guest { image: 0x7ff0_0000_0000, spill: spill.as_ptr() as usize };
        assert_eq!(operate(g, sv_core::sym!("Row180PhG2Void")).unwrap(), NATIVE);
        assert_eq!(operate(g, sv_core::sym!("Row180PhG2Void5")).unwrap(), NATIVE);
        // RDX = 0: no BB32 shell, stock (the 064013DA branch never gets here).
        let blas = sv_core::sym!("ReadBillboard32BlasGeometryChildren");
        assert_eq!(operate(g, blas).unwrap(), STOCK);

        // Engine-record-shaped shell: 3 vertices, one 16-bit triangle.
        let mut vdata = Vec::new();
        for c in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            vdata.extend_from_slice(&c.to_le_bytes());
        }
        let idata: Vec<u8> = [0u16, 1, 2].iter().flat_map(|i| i.to_le_bytes()).collect();
        let mut layout = vec![0u8; 0x140];
        layout[0x138..0x13c].copy_from_slice(&(3u32 << 10).to_le_bytes());
        let mut vrec = vec![0u8; 0x48];
        vrec[8..12].copy_from_slice(&3u32.to_le_bytes());
        vrec[0xC..0xE].copy_from_slice(&12u16.to_le_bytes());
        vrec[0x18..0x20].copy_from_slice(&(vdata.as_ptr() as usize).to_le_bytes());
        vrec[0x40..0x48].copy_from_slice(&(layout.as_ptr() as usize).to_le_bytes());
        let mut irec = vec![0u8; 0x48];
        irec[8..12].copy_from_slice(&3u32.to_le_bytes());
        irec[0xC..0xE].copy_from_slice(&2u16.to_le_bytes());
        irec[0x18..0x20].copy_from_slice(&(idata.as_ptr() as usize).to_le_bytes());
        let shell = [0usize, vrec.as_ptr() as usize, irec.as_ptr() as usize];
        spill[6] = shell.as_ptr() as usize; // saved RDX at +48
        let g = Guest { image: 0x7ff0_0000_0000, spill: spill.as_ptr() as usize };
        let why = operate(g, blas).unwrap_err().to_string();
        assert!(why.contains("native BLAS input ready (3 positions, 1 triangles"), "{why}");
        let cell = sv_core::sym!("g_RetailBillboard32VertexShell");
        let input = billboard_blas_input(g.image, cell).unwrap();
        assert_eq!(input.positions[2], [0.0, 1.0, 0.0]);
        assert_eq!(input.triangles, vec![[0, 1, 2]]);
    }
}
