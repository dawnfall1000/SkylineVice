//! Guest reads for the native RT scene (docs/engine/vulkan-rt/design.md section 6). The only
//! file that reads title memory for ray tracing; engine layouts stay local to it. Addresses are
//! PS5 retail 1.0 ELF VAs (PE RVA = VA + 0x10000).
//!
//! Evidence tags: **[R]** re-read in pseudo-C for this file, **[P]** taken from the producer
//! audit (`docs/engine/vulkan-rt-producers-audit.md`) and not re-derived.
//!
//! Scene records [R `target/pseudoc/03/032325E0.c`, the loop at `if ( dword_BDB4714 )`]:
//! - count `dword_BDB4714`; record `i` at `RetailRtSceneRecordStorage` 0BDB4720 + `i * 0x460`
//!   (`g_rtSceneList[280 * count + 4]` is the end pointer, 280 dwords = 0x460 bytes per record);
//! - stock runs `UpdateRetailRtSceneInstances` for a record when
//!   `dword[+0x9C] | dword[+0xAC]` is nonzero, or `qword[+0xD8]` is nonzero and
//!   `dword[[+0xD8] + 0x114]` is nonzero;
//! - lane count `dword[+0x10C]`; per-lane capacity `dword[+0x24]` (low 26 bits are used);
//!   per-lane mode `byte[+0x26C + lane] & 3`; lane records are 0x68 bytes at `qword[+0x18]`,
//!   the console owner slot is lane `+0x28` (never written natively).
//! - third queue count `dword[+0xBC]` [P]; reported, never a gate.
//!
//! Unit geometry [R `02/02C22A80.c`, `02/02C22960.c`, `06/063EF440.c`]: the geometry owner in
//! `rdi` at the two calls to `WriteRetailTriangleGeometryBuildRow` 02C22A80 holds the vertex
//! record at `+0x68` and the index record at `+0x70`; in each record the element count is
//! `dword[+8]`, the stride `word[+0xC] & 0xFFF` and the CPU data `qword[+0x18]`. The row is
//! three-float positions (format 6) with the stride raised to 12 when below 13, and 16-bit
//! indices when the index stride is 2, else 32-bit.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use anyhow::{Context as _, Result, ensure};

use crate::startup_row180_ph_g2::{BillboardBlasInput, PositionStream, build_blas_input, decode_billboard_shell};

const PE_BIAS: usize = sv_frame::frame_graph::gates::PE_BIAS;

const SCENE_COUNT_VA: usize = 0x0BDB_4714;
const SCENE_RECORDS_VA: usize = 0x0BDB_4720;
const SCENE_RECORD_BYTES: usize = 0x460;
/// The record list is a static array; its capacity is not decoded, so a count above this is
/// reported and clamped (the first slice attaches record 0 only).
const SCENE_RECORDS_READ: u32 = 8;
const RECORD_CAPACITY: usize = 0x24;
const RECORD_QUEUE_COUNTS: [usize; 3] = [0x9C, 0xAC, 0xBC];
const RECORD_LINKED: usize = 0xD8;
const LINKED_FLAGGED_COUNT: usize = 0x114;
const RECORD_LANE_COUNT: usize = 0x10C;
const RECORD_LANE_MODES: usize = 0x26C;
/// 33 lanes is the largest known configuration (1 + 32 with the RT knob on).
const LANES_READ: u32 = 64;

/// `byte_BE77800`: scene population on (app settings +0x54D) [P].
const POPULATION_ENABLE_VA: usize = 0x0BE7_7800;
/// `byte_C167119`: mirror of the RT knob (app settings dword +0x548) [P].
const RT_KNOB_VA: usize = 0x0C16_7119;
/// `g_rendererAccelerationBuildEnabled` [P].
const BUILD_ENABLE_VA: usize = 0x0BDB_7AE3;

const UNIT_VERTEX_RECORD: usize = 0x68;
const UNIT_INDEX_RECORD: usize = 0x70;

fn read<T: Copy>(address: usize) -> T {
    // SAFETY: callers pass addresses of title data cells or of engine records loaded from them.
    unsafe { (address as *const T).read_unaligned() }
}

fn global<T: Copy>(image: usize, va: usize) -> T {
    read(image + PE_BIAS + va)
}

/// The engine's ray-tracing gate bytes as the title has them now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RtGates {
    pub population: u8,
    pub knob: u8,
    pub build_enabled: u8,
}

pub(crate) fn read_gates(image: usize) -> RtGates {
    RtGates {
        population: global(image, POPULATION_ENABLE_VA),
        knob: global(image, RT_KNOB_VA),
        build_enabled: global(image, BUILD_ENABLE_VA),
    }
}

/// One engine scene record, as far as the native body reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SceneRecord {
    /// Address of the record in title memory (the native scene key).
    pub address: usize,
    pub queue_counts: [u32; 3],
    /// `dword[[+0xD8] + 0x114]` when the linked record exists.
    pub linked_flagged: u32,
    pub lane_capacity: u32,
    /// Mode (two bits) of each lane.
    pub lane_modes: Vec<u8>,
}

impl SceneRecord {
    /// The stock condition for running the instance update on this record.
    pub fn populated(&self) -> bool {
        (self.queue_counts[0] | self.queue_counts[1]) != 0 || self.linked_flagged != 0
    }
}

/// Decodes a record from its bytes; `linked_flagged` is supplied by the caller because it lives
/// behind a pointer.
pub(crate) fn decode_scene_record(address: usize, bytes: &[u8], linked_flagged: u32) -> Result<SceneRecord> {
    ensure!(bytes.len() >= SCENE_RECORD_BYTES, "scene record bytes are shorter than 0x460");
    let dword = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let lanes = dword(RECORD_LANE_COUNT);
    if lanes > LANES_READ {
        sv_core::startup_guard_log::observe_once("rt scene lane count", u64::from(lanes), || {
            format!("scene record {address:#x} reports {lanes} lanes; the first {LANES_READ} are read")
        });
    }
    let lanes = lanes.min(LANES_READ) as usize;
    Ok(SceneRecord {
        address,
        queue_counts: RECORD_QUEUE_COUNTS.map(dword),
        linked_flagged,
        lane_capacity: dword(RECORD_CAPACITY) & 0x03FF_FFFF,
        lane_modes: bytes[RECORD_LANE_MODES..RECORD_LANE_MODES + lanes].iter().map(|mode| mode & 3).collect(),
    })
}

/// The engine's scene records (list order; record 0 is the one 032325E0 walks first).
pub(crate) fn read_scene_records(image: usize) -> Vec<SceneRecord> {
    let count: u32 = global(image, SCENE_COUNT_VA);
    if count > SCENE_RECORDS_READ {
        sv_core::startup_guard_log::observe_once("rt scene record count", u64::from(count), || {
            format!("{count} scene records; the first {SCENE_RECORDS_READ} are read")
        });
    }
    (0..count.min(SCENE_RECORDS_READ) as usize)
        .filter_map(|index| {
            let address = image + PE_BIAS + SCENE_RECORDS_VA + index * SCENE_RECORD_BYTES;
            // SAFETY: the record array is static title data inside the mapped image.
            let bytes = unsafe { std::slice::from_raw_parts(address as *const u8, SCENE_RECORD_BYTES) };
            let linked: usize = read(address + RECORD_LINKED);
            let linked_flagged = if linked != 0 { read::<u32>(linked + LINKED_FLAGGED_COUNT) } else { 0 };
            decode_scene_record(address, bytes, linked_flagged).ok()
        })
        .collect()
}

/// One producer geometry decoded to the registry's input, with the revision that changes when
/// the producer supplied it again.
#[derive(Clone, Debug)]
pub(crate) struct ProducerGeometry {
    /// Engine object the geometry belongs to (the native geometry key's object).
    pub object: usize,
    pub revision: u64,
    pub input: Arc<BillboardBlasInput>,
    pub what: &'static str,
}

/// Unit geometry captured at the two `WriteRetailTriangleGeometryBuildRow` call sites, per
/// (image, owner). The value keeps the capture count as the revision, or the decode refusal.
type Captured = (u64, std::result::Result<Arc<BillboardBlasInput>, String>);
static UNIT: Mutex<BTreeMap<(usize, usize), Captured>> = Mutex::new(BTreeMap::new());

fn decode_unit_geometry(owner: usize, generation: u64) -> Result<BillboardBlasInput> {
    let vrec: usize = read(owner + UNIT_VERTEX_RECORD);
    let irec: usize = read(owner + UNIT_INDEX_RECORD);
    ensure!(vrec != 0 && irec != 0, "unit geometry {owner:#x} has no vertex or index record");
    let (vdata, vcount, vstride): (usize, u32, u16) = (read(vrec + 0x18), read(vrec + 8), read(vrec + 0xC));
    let (idata, icount, istride): (usize, u32, u16) = (read(irec + 0x18), read(irec + 8), read(irec + 0xC));
    ensure!(vdata != 0 && idata != 0, "unit geometry {owner:#x} records have no CPU data at +0x18");
    let raw_stride = usize::from(vstride & 0xFFF);
    let stride = if raw_stride < 13 { 12 } else { raw_stride };
    let index_width = if istride & 0xFFF == 2 { 2 } else { 4 };
    let vbytes = (vcount as usize).checked_mul(raw_stride).context("unit vertex record size overflow")?;
    let ibytes = (icount as usize).checked_mul(index_width).context("unit index record size overflow")?;
    // SAFETY: the records are the stock CPU-initialised owners; their data spans count * stride.
    let (vertex, index) = unsafe {
        (std::slice::from_raw_parts(vdata as *const u8, vbytes), std::slice::from_raw_parts(idata as *const u8, ibytes))
    };
    build_blas_input(
        generation,
        vertex,
        index,
        PositionStream { format: 0, offset: 0, stride },
        vcount as usize,
        index_width,
        icount as usize,
    )
}

/// Called at the cut of `call 02C22A80` (02C22A52 unit box, 063EF5BA unit quad) with the
/// geometry owner from `rdi`. The console row writer is not run; the geometry is decoded for
/// the native RT owner instead. Never refuses: a decode problem is logged once and kept as the
/// reason the geometry is absent.
pub(crate) fn capture_unit_geometry(image: usize, owner: usize) {
    if image == 0 || owner == 0 {
        return;
    }
    let mut unit = UNIT.lock().unwrap_or_else(|e| e.into_inner());
    let generation = unit.get(&(image, owner)).map_or(1, |(generation, _)| generation + 1);
    let decoded = decode_unit_geometry(owner, generation).map(Arc::new).map_err(|e| format!("{e:#}"));
    match &decoded {
        Ok(input) => sv_core::startup_guard_log::observe_once("rt unit geometry", owner as u64, || {
            format!(
                "unit ray geometry {owner:#x}: {} positions, {} triangles decoded for the native RT scene",
                input.positions.len(),
                input.triangles.len()
            )
        }),
        Err(why) => sv_core::startup_guard_log::observe_once("rt unit geometry refused", owner as u64, || {
            format!("unit ray geometry {owner:#x} is not decoded: {why}; it stays out of the native RT scene")
        }),
    }
    unit.insert((image, owner), (generation, decoded));
}

/// BB32 shell decode, redone only when the shell pointer in the cell changes.
static BB32: Mutex<Option<(usize, usize, Captured)>> = Mutex::new(None);

fn billboard_geometry(image: usize) -> Option<ProducerGeometry> {
    let cell = sv_core::sym!("g_RetailBillboard32VertexShell");
    let shell: usize = global(image, cell);
    if shell == 0 {
        return None;
    }
    let mut cache = BB32.lock().unwrap_or_else(|e| e.into_inner());
    let stale = !matches!(&*cache, Some((known_image, known_shell, _)) if *known_image == image && *known_shell == shell);
    if stale {
        let generation = cache.as_ref().map_or(1, |(_, _, (generation, _))| generation + 1);
        let decoded = decode_billboard_shell(shell, generation).map(Arc::new).map_err(|e| format!("{e:#}"));
        if let Err(why) = &decoded {
            sv_core::startup_guard_log::observe_once("rt billboard geometry refused", shell as u64, || {
                format!("BB32 shell {shell:#x} is not decoded: {why}; it stays out of the native RT scene")
            });
        }
        *cache = Some((image, shell, (generation, decoded)));
    }
    let (_, _, (revision, decoded)) = cache.as_ref()?;
    let input = decoded.as_ref().ok()?.clone();
    Some(ProducerGeometry { object: shell, revision: *revision, input, what: "BB32 billboard shell" })
}

/// Every producer geometry the first slice attaches: the captured unit box and unit quad, and
/// the BB32 billboard shell. Scene geometry (064060F0 inputs) is prerequisite B2.
pub(crate) fn read_producer_geometries(image: usize) -> Vec<ProducerGeometry> {
    let mut out: Vec<ProducerGeometry> = UNIT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter(|((owner_image, _), _)| *owner_image == image)
        .filter_map(|(&(_, owner), (revision, decoded))| {
            let input = decoded.as_ref().ok()?.clone();
            Some(ProducerGeometry { object: owner, revision: *revision, input, what: "unit geometry" })
        })
        .collect();
    out.extend(billboard_geometry(image));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_record_fields_follow_the_stock_walk() {
        let mut bytes = vec![0u8; SCENE_RECORD_BYTES];
        let mut put = |at: usize, value: u32| bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(RECORD_CAPACITY, 0xC000_0000 | 3072);
        put(0x9C, 0);
        put(0xAC, 5);
        put(0xBC, 9);
        put(RECORD_LANE_COUNT, 3);
        bytes[RECORD_LANE_MODES..RECORD_LANE_MODES + 3].copy_from_slice(&[0, 0xFD, 2]);
        let record = decode_scene_record(0x1000, &bytes, 0).unwrap();
        assert_eq!(record.queue_counts, [0, 5, 9]);
        assert_eq!(record.lane_capacity, 3072, "low 26 bits");
        assert_eq!(record.lane_modes, [0, 1, 2]);
        assert!(record.populated());

        // Only the first two queue counts and the linked record's counter gate the walk.
        let mut put = |at: usize, value: u32| bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(0xAC, 0);
        assert!(!decode_scene_record(0x1000, &bytes, 0).unwrap().populated());
        assert!(decode_scene_record(0x1000, &bytes, 1).unwrap().populated());
        assert!(decode_scene_record(0x1000, &bytes[..0x100], 0).is_err());
    }

    /// Engine-record-shaped unit geometry: owner with the two records at +0x68 / +0x70.
    struct Unit {
        _vdata: Vec<u8>,
        _idata: Vec<u8>,
        _vrec: Vec<u8>,
        _irec: Vec<u8>,
        owner: Vec<u8>,
    }

    fn unit(positions: &[[f32; 3]], stride: u16, indices: &[u16]) -> Unit {
        let mut vdata = Vec::new();
        for p in positions {
            for c in p {
                vdata.extend_from_slice(&c.to_le_bytes());
            }
            vdata.resize(vdata.len() + usize::from(stride) - 12, 0xEE);
        }
        let idata: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let record = |count: u32, stride: u16, data: &[u8]| {
            let mut rec = vec![0u8; 0x48];
            rec[8..12].copy_from_slice(&count.to_le_bytes());
            rec[0xC..0xE].copy_from_slice(&stride.to_le_bytes());
            rec[0x18..0x20].copy_from_slice(&(data.as_ptr() as usize).to_le_bytes());
            rec
        };
        let vrec = record(positions.len() as u32, stride, &vdata);
        let irec = record(indices.len() as u32, 2, &idata);
        let mut owner = vec![0u8; 0x80];
        owner[UNIT_VERTEX_RECORD..UNIT_VERTEX_RECORD + 8].copy_from_slice(&(vrec.as_ptr() as usize).to_le_bytes());
        owner[UNIT_INDEX_RECORD..UNIT_INDEX_RECORD + 8].copy_from_slice(&(irec.as_ptr() as usize).to_le_bytes());
        Unit { _vdata: vdata, _idata: idata, _vrec: vrec, _irec: irec, owner }
    }

    #[test]
    fn unit_quad_decodes_from_the_owner_records() {
        let quad = [[-1.0f32, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]];
        let u = unit(&quad, 12, &[0, 1, 2, 0, 2, 3]);
        let input = decode_unit_geometry(u.owner.as_ptr() as usize, 1).unwrap();
        assert_eq!(input.positions, quad);
        assert_eq!(input.triangles, vec![[0, 1, 2], [0, 2, 3]]);
        // A wider vertex (stride 16) keeps its own stride; the position is the first 12 bytes.
        let u = unit(&quad, 16, &[0, 1, 2]);
        assert_eq!(decode_unit_geometry(u.owner.as_ptr() as usize, 1).unwrap().positions[3], [-1.0, 1.0, 0.0]);
        // An index outside the vertex count is refused, not passed to a BLAS build.
        let u = unit(&quad, 12, &[0, 1, 4]);
        assert!(decode_unit_geometry(u.owner.as_ptr() as usize, 1).is_err());
    }

    #[test]
    fn capture_keeps_the_latest_decode_and_counts_revisions() {
        let image = 0x7ff0_1234_0000usize;
        let quad = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let u = unit(&quad, 12, &[0, 1, 2]);
        let owner = u.owner.as_ptr() as usize;
        capture_unit_geometry(0, owner);
        capture_unit_geometry(image, 0);
        capture_unit_geometry(image, owner);
        capture_unit_geometry(image, owner);
        let captured = UNIT.lock().unwrap();
        let (revision, decoded) = &captured[&(image, owner)];
        assert_eq!(*revision, 2);
        assert_eq!(decoded.as_ref().unwrap().triangles, vec![[0, 1, 2]]);
        assert!(!captured.keys().any(|(known, _)| *known == 0));
    }
}
