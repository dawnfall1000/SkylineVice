//! PSR builder data path. These are resolved engine leases, NOT a guest ABI.
//! No guest pointer dereferences, node writes, or ring/scratch publications here.
#![allow(dead_code)] // Native services are consumed by the integration owner.

use crate::startup_rt_scene::{BakedTriangleAttributes, Geometry, GeometryKey, Mutability};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, HashSet};

pub const IDENTITY: [[f32; 4]; 3] = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];
const MASK48: u64 = (1 << 48) - 1;
const MAGIC: [u8; 8] = *b"PSR_BVHL";
const CALL_RETURNS: [u64; 2] = [0x06405879, 0x064058D2]; // PE RVAs

#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Recorder {
    Compute = 0x0286E940,
    Graphics = 0x08536DA0,
}

struct Probe {
    image: u64,
    context: u64,
    recorder: Recorder,
    return_pc: u64,
    samples: u64,
    rows: u64,
}
thread_local! {
    static PROBE: std::cell::RefCell<Option<Probe>> = const { std::cell::RefCell::new(None) };
}

pub struct ProbeScope(std::marker::PhantomData<std::rc::Rc<()>>);
impl ProbeScope {
    pub fn arm(image: u64, context: u64, recorder: Recorder, return_pc: u64) -> Result<Self> {
        ensure!(
            image != 0
                && context != 0
                && return_pc
                    .checked_sub(image)
                    .is_some_and(|rva| CALL_RETURNS.contains(&rva)),
            "invalid recorder probe owner"
        );
        PROBE.with(|probe| {
            let mut probe = probe.borrow_mut();
            ensure!(probe.is_none(), "nested recorder probe");
            *probe = Some(Probe {
                image,
                context,
                recorder,
                return_pc,
                samples: 0,
                rows: 0,
            });
            Ok(Self(std::marker::PhantomData))
        })
    }
    pub fn totals(&self) -> Option<(u64, u64)> {
        PROBE.with(|p| p.borrow().as_ref().map(|p| (p.samples, p.rows)))
    }
}
impl Drop for ProbeScope {
    fn drop(&mut self) {
        PROBE.with(|p| *p.borrow_mut() = None);
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_observe_rt_build_batch(
    image: u64,
    return_pc: u64,
    context: u64,
    recorder: u32,
    rows: u32,
) {
    let _ = PROBE.try_with(|probe| {
        let Ok(mut probe) = probe.try_borrow_mut() else {
            return;
        };
        let Some(p) = probe.as_mut() else { return };
        if (p.image, p.context, p.recorder as u32, p.return_pc)
            == (image, context, recorder, return_pc)
        {
            p.samples = p.samples.saturating_add(1);
            p.rows = p.rows.saturating_add(u64::from(rows));
        }
    });
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Xyz {
    Float32x3,
    Float16x4,
    Snorm16x4,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum IndexTriple {
    U32,
    U16,
    U8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Winding {
    AsStored,
    SwapFirstAndLast,
}

#[derive(Clone, Copy)]
pub struct Raster<'a> {
    pub vertices: &'a [u8],
    pub vertex_offset: usize,
    pub vertex_stride: usize,
    pub vertex_count: u32,
    pub xyz: Xyz,
    /// Lease is already narrowed to the descriptor's first index triple.
    pub indices: &'a [u8],
    pub index_triple_count: u32,
    /// Number of source PrimitiveIndex slots, independent of the IB lease length.
    pub primitive_count: u32,
    pub index: IndexTriple,
    /// Used for reconstruction/dynamic rows. Baked rows use decoded reference bit0.
    pub opaque: bool,
    /// Verified engine index winding, independent of baked reference bit31.
    /// Applied to source indices before local/slot transforms. Mirroring either
    /// transform naturally reverses facing; no second sign correction is added.
    pub winding: Winding,
    /// Evaluated geometry-local transform, excluding the baked slot transform.
    pub transform: [[f32; 4]; 3],
}

/// IDs must be engine geometry and local primitive ordinals, not fan/node IDs.
/// `index_triple` is separately resolved against the verified VB/IB lease.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Primitive {
    pub geometry: u32,
    /// Original baked geometry ID, independent of raster slice order.
    pub source_geometry: u32,
    pub primitive: u32,
    pub index_triple: u32,
    pub opaque: bool,
}

pub trait BakedDecoder {
    /// `live` excludes PSR empty-kind entries. Preserve source IDs when
    /// deduplicating identical spatial aliases; don't strip sparse holes.
    fn decode(&self, packed: &[u8], live: &mut dyn FnMut(Primitive) -> Result<()>) -> Result<()>;
}

pub enum Input<'a> {
    Baked {
        packed: &'a [u8],
        reservation: u64,
        slot_transform: [[f32; 4]; 3],
    },
    Dynamic,
    /// Rebuild from decoded engine geometry when packed semantics are unavailable.
    /// This is NOT a successful decode of the baked hierarchy.
    Reconstructed {
        mutability: Mutability,
        slot_transform: [[f32; 4]; 3],
    },
}

pub struct Row<'a> {
    pub key: GeometryKey,
    pub revision: u64,
    pub material: u32,
    pub raster: &'a [Raster<'a>],
    pub input: Input<'a>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Observation {
    pub baked: usize,
    pub dynamic: usize,
    pub reconstructed: usize,
    pub geometries: usize,
    pub formats: BTreeMap<(Xyz, IndexTriple), usize>,
}

pub fn observe(rows: &[Row<'_>]) -> Observation {
    let mut out = Observation::default();
    for r in rows {
        match r.input {
            Input::Baked { .. } => out.baked += 1,
            Input::Dynamic => out.dynamic += 1,
            Input::Reconstructed { .. } => out.reconstructed += 1,
        }
        out.geometries += r.raster.len();
        for g in r.raster {
            *out.formats.entry((g.xyz, g.index)).or_default() += 1;
        }
    }
    out
}

/// Validates the actual packed expansion contract. Never construct or write a
/// synthetic header for unlowered PSR readers.
pub fn baked_header(packed: &[u8], reservation: u64) -> Result<(u64, u32)> {
    ensure!(packed.get(..8) == Some(&MAGIC), "PSR_BVHL magic mismatch");
    let size = u64::from_le_bytes(read(packed, 0x10)?) & MASK48;
    let flags = u32::from_le_bytes(read(packed, 0x18)?);
    ensure!(
        flags & 0x40 != 0 && size != 0 && reservation >= size,
        "invalid expandable header or bvhSize < PSR_BVHL size"
    );
    Ok((size, flags))
}

/// Logical CPU answer for lowered readers only; keep it stable across delayed
/// reads. `native_size` must come from prebuild; completed compacted size is
/// intentionally not an input. Title epoch/admission stays with the ABI owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizeAnswer {
    pub magic: [u8; 8],
    pub flags: u32,
    pub reservation: u64,
}
impl SizeAnswer {
    pub fn new(native_size: u64, stock_floor: u64, verified_flags: u32) -> Result<Self> {
        ensure!(native_size != 0, "missing native prebuild size");
        let reservation = native_size
            .max(stock_floor)
            .checked_add(255)
            .context("RT reservation overflow")?
            & !255;
        ensure!(
            reservation <= MASK48,
            "RT reservation does not fit the title size field"
        );
        Ok(Self {
            magic: MAGIC,
            flags: verified_flags | 0x40,
            reservation,
        })
    }
}

#[derive(Debug)]
pub struct Joined {
    key: GeometryKey,
    revision: u64,
    material: u32,
    mutability: Mutability,
    positions: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    /// One group for every engine geometry, including empty groups.
    pub groups: Vec<(u32, bool)>,
    /// One flag per ordered primitive slot, including inactive slots. For a
    /// mixed group it must be consumed by the native candidate path.
    pub opacity: Vec<bool>,
    source_primitives: Vec<u32>,
    source_geometries: Vec<u32>,
}
impl Joined {
    pub fn geometry(&self) -> Geometry<'_> {
        Geometry {
            key: self.key,
            revision: self.revision,
            material: self.material,
            mutability: self.mutability,
            positions: &self.positions,
            triangles: &self.triangles,
            opaque: false,
            baked: (self.mutability == Mutability::Static).then_some(BakedTriangleAttributes {
                opaque: &self.opacity,
                source_primitives: &self.source_primitives,
                source_geometries: &self.source_geometries,
            }),
        }
    }
}

fn read<const N: usize>(data: &[u8], offset: usize) -> Result<[u8; N]> {
    let end = offset.checked_add(N).context("buffer offset overflow")?;
    Ok(data
        .get(offset..end)
        .context("truncated RT input")?
        .try_into()?)
}

fn half(bits: u16) -> f32 {
    let sign = (u32::from(bits) & 0x8000) << 16;
    let frac = u32::from(bits & 0x3ff);
    let exponent = u32::from((bits >> 10) & 31);
    match exponent {
        0 => f32::from_bits(sign | 0x33800000) * frac as f32,
        31 => f32::from_bits(sign | 0x7f800000 | (frac << 13)),
        _ => f32::from_bits(sign | ((exponent + 112) << 23) | (frac << 13)),
    }
}

fn width(xyz: Xyz) -> usize {
    match xyz {
        Xyz::Float32x3 => 12,
        Xyz::Float16x4 | Xyz::Snorm16x4 => 8,
    }
}
fn index_width(index: IndexTriple) -> usize {
    match index {
        IndexTriple::U32 => 4,
        IndexTriple::U16 => 2,
        IndexTriple::U8 => 1,
    }
}
fn xyz(data: &[u8], offset: usize, fmt: Xyz) -> Result<[f32; 3]> {
    let mut p = [0.; 3];
    for (i, dst) in p.iter_mut().enumerate() {
        *dst = match fmt {
            Xyz::Float32x3 => f32::from_le_bytes(read(data, offset + i * 4)?),
            Xyz::Float16x4 => half(u16::from_le_bytes(read(data, offset + i * 2)?)),
            Xyz::Snorm16x4 => {
                (f32::from(i16::from_le_bytes(read(data, offset + i * 2)?)) / 32767.).max(-1.)
            }
        };
    }
    Ok(p)
}
fn apply(m: &[[f32; 4]; 3], p: [f32; 3]) -> [f32; 3] {
    m.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3])
}
fn index(g: &Raster<'_>, n: u32) -> Result<[u32; 3]> {
    ensure!(
        n < g.index_triple_count,
        "baked reference exceeds the verified index lease"
    );
    let size = index_width(g.index);
    let off = n as usize * 3 * size;
    let mut tri = [0; 3];
    for (i, v) in tri.iter_mut().enumerate() {
        let addr = off + i * size;
        *v = match g.index {
            IndexTriple::U32 => u32::from_le_bytes(read(g.indices, addr)?),
            IndexTriple::U16 => u32::from(u16::from_le_bytes(read(g.indices, addr)?)),
            IndexTriple::U8 => u32::from(read::<1>(g.indices, addr)?[0]),
        };
    }
    if g.winding == Winding::SwapFirstAndLast {
        tri.swap(0, 2);
    }
    Ok(tri)
}

/// Proven ownership has to precede every read, including decoder invocation.
/// A mixed batch is not partly replaced. The outer engine owner handles an
/// unclaimed row explicitly; it must not replay console work into an absent
/// context. The new conversion services do not install this legacy probe.
pub fn join_batch(
    rows: &[Row<'_>],
    claimed: &HashSet<GeometryKey>,
    decoder: &impl BakedDecoder,
) -> Result<Option<Vec<Joined>>> {
    if rows.is_empty() || rows.iter().any(|r| !claimed.contains(&r.key)) {
        return Ok(None);
    }
    let mut unique = HashSet::new();
    let mut joined = Vec::new();
    joined.try_reserve_exact(rows.len())?;
    for row in rows {
        ensure!(unique.insert(row.key), "duplicate claimed RT row");
        joined.push(join(row, decoder)?);
    }
    Ok(Some(joined))
}

/// Resolve one already leased, same-generation engine row. No console replay or
/// context is needed; errors leave the caller's raster resources untouched.
/// Caller must prove geometry order, primitive mapping, winding and transforms.
pub(crate) fn join(row: &Row<'_>, decoder: &impl BakedDecoder) -> Result<Joined> {
    // Native conversion allocations are bounded independently of source counts.
    // Reject before resize/allocation, with an actionable chunking requirement.
    const MAX_JOIN_BYTES: usize = 256 << 20;
    let mut budget = 12usize; // inactive vertex sentinel
    for g in row.raster {
        budget = budget
            .checked_add(
                (g.vertex_count as usize)
                    .checked_mul(12)
                    .context("RT vertex allocation overflow")?,
            )
            .context("RT join allocation overflow")?;
        budget = budget
            .checked_add(
                (g.primitive_count as usize)
                    .checked_mul(128)
                    .context("RT primitive allocation overflow")?,
            )
            .context("RT join allocation overflow")?;
        budget = budget
            .checked_add(64)
            .context("RT geometry allocation overflow")?;
    }
    ensure!(
        budget <= MAX_JOIN_BYTES,
        "RT row exceeds 256 MiB native join budget; split the engine geometry row before conversion"
    );
    let (packed, slot, mutability) = match row.input {
        Input::Dynamic => (None, IDENTITY, Mutability::Deformed),
        Input::Reconstructed {
            mutability,
            slot_transform,
        } => (None, slot_transform, mutability),
        Input::Baked {
            packed,
            reservation,
            slot_transform,
        } => {
            baked_header(packed, reservation)?;
            (Some(packed), slot_transform, Mutability::Static)
        }
    };
    ensure!(
        slot.iter().flatten().all(|v| v.is_finite()),
        "nonfinite baked slot transform"
    );
    ensure!(
        !row.raster.is_empty() && u32::try_from(row.raster.len()).is_ok(),
        "invalid geometry count"
    );
    let mut positions = vec![[f32::NAN, 0., 0.]]; // slot zero stays inactive for all geometries
    let mut triangles = Vec::new();
    let mut opacity = Vec::new();
    let mut groups = Vec::new();
    let mut source_primitives = Vec::new();
    let mut source_geometries = Vec::new();
    let mut ranges = Vec::new();
    for g in row.raster {
        if packed.is_none() {
            ensure!(
                g.primitive_count == g.index_triple_count,
                "dynamic RT index count mismatch"
            );
        }
        let stride = g.vertex_stride;
        let size = width(g.xyz);
        ensure!(
            g.transform.iter().flatten().all(|v| v.is_finite()),
            "nonfinite geometry transform"
        );
        ensure!(stride >= size, "invalid RT vertex stride");
        if g.vertex_count != 0 {
            let end = (g.vertex_count as usize - 1)
                .checked_mul(stride)
                .and_then(|n| n.checked_add(g.vertex_offset))
                .and_then(|n| n.checked_add(size));
            ensure!(
                end.is_some_and(|end| end <= g.vertices.len()),
                "truncated RT vertices"
            );
        }
        ensure!(
            g.index_triple_count as usize * 3 * index_width(g.index) <= g.indices.len(),
            "truncated RT index triples"
        );
        let base = u32::try_from(positions.len())?;
        base.checked_add(g.vertex_count)
            .context("too many RT vertices")?;
        positions.try_reserve(g.vertex_count as usize)?;
        for v in 0..g.vertex_count as usize {
            let p = xyz(g.vertices, g.vertex_offset + v * stride, g.xyz)?;
            let p = apply(&slot, apply(&g.transform, p));
            positions.push(if p.iter().all(|v| v.is_finite()) {
                p
            } else {
                positions[0]
            });
        }
        let start = triangles.len();
        let count = g.primitive_count as usize;
        u32::try_from(start + count)?;
        triangles.try_reserve(count)?;
        opacity.try_reserve(count)?;
        triangles.resize(start + count, [0; 3]);
        opacity.resize(start + count, true); // inactive holes need no candidate segment
        ranges.push((base, start));
        groups.push((g.primitive_count, false));
        source_primitives.try_reserve(count)?;
        source_geometries.try_reserve(count)?;
        source_primitives.extend(0..g.primitive_count);
        source_geometries.resize(start + count, u32::try_from(groups.len() - 1)?);
    }
    ensure!(!triangles.is_empty(), "no RT primitive slots");
    let mut all_opaque = vec![true; groups.len()];
    let mut insert = |p: Primitive| -> Result<()> {
        let id = p.geometry as usize;
        let g = row
            .raster
            .get(id)
            .context("unknown baked geometry ordinal")?;
        ensure!(
            p.primitive < g.primitive_count,
            "unknown baked primitive ordinal"
        );
        let (base, start) = ranges[id];
        let local = index(g, p.index_triple)?;
        // Sparse *absent* source slots use the inactive sentinel. A referenced
        // invalid triangle is instead an actionable join error, never a false hit.
        ensure!(
            local
                .iter()
                .all(|&i| i < g.vertex_count && positions[(base + i) as usize][0].is_finite()),
            "geometry {id} primitive {} references invalid/nonfinite raster vertices",
            p.primitive
        );
        let tri = local.map(|i| base + i);
        let i = start + p.primitive as usize;
        triangles[i] = tri;
        opacity[i] = p.opaque;
        source_geometries[i] = p.source_geometry;
        all_opaque[id] &= p.opaque || tri == [0; 3];
        Ok(())
    };
    if let Some(blob) = packed {
        let mut aliases = BTreeMap::new();
        decoder.decode(blob, &mut |p| {
            let key = (p.geometry, p.primitive);
            if let Some(old) = aliases.get(&key) {
                ensure!(*old == p, "conflicting baked aliases for one primitive ID");
                return Ok(());
            }
            insert(p)?;
            aliases.insert(key, p);
            Ok(())
        })?;
    } else {
        for (i, g) in row.raster.iter().enumerate() {
            for p in 0..g.primitive_count {
                insert(Primitive {
                    geometry: i as u32,
                    source_geometry: i as u32,
                    primitive: p,
                    index_triple: p,
                    opaque: g.opaque,
                })?;
            }
        }
    }
    for (group, opaque) in groups.iter_mut().zip(all_opaque) {
        group.1 = opaque;
    }
    Ok(Joined {
        key: row.key,
        revision: row.revision,
        material: row.material,
        mutability,
        positions,
        triangles,
        groups,
        opacity,
        source_primitives,
        source_geometries,
    })
}
