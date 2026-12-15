//! Job 65 selected proxy inputs. These three retail vtables share 0634FD60,
//! 028A9980 and 0634FF60 at +30h/+B8h/+C0h respectively. Never call the slots.
#[path = "carried_transform.rs"]
pub(super) mod carried_transform;
#[path = "alternate_parent.rs"]
mod alternate_parent;
#[path = "alternate_override.rs"]
mod alternate_override;
#[path = "member_transform.rs"]
mod member_transform;
use super::{DrawParams, ListStage, ProxyInvocation, TitleMemory};
use anyhow::Result;
use std::collections::BTreeMap;
use std::fmt::Write;

const FAMILIES: [u32; 3] = [0x0A1B_86D8, 0x0A1B_8D58, 0x0A1B_81E8];
const DEFAULT_SCALAR: u32 = 0x0B3F_55C4;
type Matrix = [[f32; 4]; 4];

// 0634FDD8..FE33 and FE4A..FEBA: vshufps 33h,8Fh. The fourth
// component of row zero participates in the scale, unlike rows one and two.
fn decode(mut rows: Matrix) -> Matrix {
    let a = rows[1][3] + 1.;
    let b = rows[2][3] + 1.;
    for row in &mut rows[..3] {
        for (value, scale) in row.iter_mut().zip([a, a, b, a]) {
            *value *= scale;
        }
    }
    rows[1][3] = 0.;
    rows[2][3] = 0.;
    rows
}

fn raw_matrix(mem: &dyn TitleMemory, at: usize) -> Result<Matrix> {
    let mut bytes = [0u8; 64];
    mem.read(at, &mut bytes)?;
    let words: [f32; 16] = std::array::from_fn(|i| {
        let start = 4 * i;
        f32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
    });
    Ok(std::array::from_fn(|i| {
        std::array::from_fn(|j| words[4 * i + j])
    }))
}

pub(crate) fn read_matrix(mem: &dyn TitleMemory, at: usize) -> Result<Matrix> {
    Ok(decode(raw_matrix(mem, at)?))
}

/// 0032330D and 00322F8A pass the decoded pair to 002EB080. Build the
/// proxy's 0469 transform in camera +240h, +340h order without writing either.
pub(super) fn model_transform(
    mem: &dyn TitleMemory,
    camera: usize,
    proxy: usize,
) -> Result<[u8; 128]> {
    transform_pair(mem, camera, [0x40, 0x80], |offset| {
        read_matrix(mem, proxy + offset)
    })
}

/// 00330780 produces the ordinary member pair before 002EB080 makes it camera-relative.
pub(crate) fn ordinary_member_pair(
    mem: &dyn TitleMemory,
    camera: usize,
    member: usize,
) -> Result<[u8; 128]> {
    let pair = member_transform::ordinary(mem, member)?;
    relative_alternate_pair(mem, camera, pair)
}

/// The member pair after 00330780 together with the classifier planes that
/// 002EB080 derives from its current matrix inside 00316860 / 00309B60 (A3).
pub(crate) fn ordinary_member_pair_planes(
    mem: &dyn TitleMemory,
    camera: usize,
    member: usize,
) -> Result<AlternatePair> {
    AlternatePair::new(mem, camera, member_transform::ordinary(mem, member)?)
}

/// 0638B474/517 pass the parent pair through 0638B780 to +40h.
/// 07D129A9 substitutes both matrices only for the inline child override.
pub(crate) fn alternate_child_pair(
    mem: &dyn TitleMemory,
    camera: usize,
    obj: usize,
    tls: usize,
    item: usize,
) -> Result<[u8; 128]> {
    relative_alternate_pair(mem, camera, alternate_child_matrices(mem, obj, tls, item)?)
}

/// 07D12840 pair and the planes 002EB080 derives from its current matrix (A3 route A).
pub(crate) fn alternate_child_pair_planes(
    mem: &dyn TitleMemory,
    camera: usize,
    obj: usize,
    tls: usize,
    item: usize,
) -> Result<AlternatePair> {
    AlternatePair::new(mem, camera, alternate_child_matrices(mem, obj, tls, item)?)
}

/// 0032AF00's own incoming pair (0638B474/517 -> 0638B780 -> +40h), without
/// the 07D129A9 child override that only 07D12840 applies (A3 route E/G).
/// The 0032B052 special route keeps it through 00330780.
pub(crate) fn alternate_parent_pair_planes(
    mem: &dyn TitleMemory,
    camera: usize,
    obj: usize,
    tls: usize,
) -> Result<AlternatePair> {
    AlternatePair::new(mem, camera, alternate_parent::pair(mem, obj, tls)?)
}

/// The pair 003324B0 receives: camera-relative 0469 records, the classifier
/// planes 002EB080 derives from its current matrix, and the raw (still
/// encoded) matrices for the 00316860 instance composition.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AlternatePair {
    pub(crate) relative: [u8; 128],
    pub(crate) planes: Matrix,
    pub(crate) raw: [Matrix; 2],
}

impl AlternatePair {
    pub(crate) fn new(mem: &dyn TitleMemory, camera: usize, raw: [Matrix; 2]) -> Result<Self> {
        Ok(Self {
            relative: relative_alternate_pair(mem, camera, raw)?,
            planes: pair_planes(mem, camera, &raw)?,
            raw,
        })
    }

    /// 00316CC9 (00318044 copy): a plain geometry below the TLS-A28h count
    /// composes the received current matrix with `[TLS-A38h] + index*30h`
    /// and the previous with `[TLS-A30h] + index*30h`, then 003170B8 passes
    /// that local pair to 002EB080 for both the planes and the draw records.
    /// `None` keeps the received pair (0031716A).
    pub(crate) fn instanced(
        &self,
        mem: &dyn TitleMemory,
        camera: usize,
        rows: Option<(usize, usize)>,
    ) -> Result<Self> {
        let Some((current, previous)) = rows else {
            return Ok(*self);
        };
        let raw = [
            carried_transform::compose_record(mem, self.raw[0], current)?,
            carried_transform::compose_record(mem, self.raw[1], previous)?,
        ];
        Self::new(mem, camera, raw)
    }
}

fn alternate_child_matrices(
    mem: &dyn TitleMemory,
    obj: usize,
    tls: usize,
    item: usize,
) -> Result<[Matrix; 2]> {
    let flags = item.checked_add(0x29c).ok_or_else(|| anyhow::anyhow!("child flags overflow"))?;
    if mem.u8_at(flags)? & 1 != 0 {
        alternate_override::pair(mem, item)
    } else {
        alternate_parent::pair(mem, obj, tls)
    }
}

/// 002EB080 re-decodes the current matrix of the pair it receives. The
/// previous matrix only travels to the draw.
fn pair_planes(mem: &dyn TitleMemory, camera: usize, pair: &[Matrix; 2]) -> Result<Matrix> {
    local_planes(mem, camera, decode(pair[0]))
}

fn relative_alternate_pair(
    mem: &dyn TitleMemory,
    camera: usize,
    pair: [Matrix; 2],
) -> Result<[u8; 128]> {
    transform_pair(mem, camera, [0, 1], |index| Ok(pair[index]))
}

/// 003E8680..86BE and 003E8B98..8BAC select the first component matrix.
/// 003E9BDC keeps the second at +1E0. Both reach 002EB080 as raw rows.
pub(super) fn component_transform(
    mem: &dyn TitleMemory,
    camera: usize,
    proxy: usize,
    first_offset: usize,
) -> Result<[u8; 128]> {
    anyhow::ensure!(
        matches!(first_offset, 0x160 | 0x1a0),
        "invalid first component matrix offset {first_offset:#x}"
    );
    transform_pair(mem, camera, [first_offset, 0x1e0], |offset| {
        let at = proxy
            .checked_add(offset)
            .ok_or_else(|| anyhow::anyhow!("component matrix address overflow"))?;
        raw_matrix(mem, at)
    })
}

fn transform_pair(
    mem: &dyn TitleMemory,
    camera: usize,
    offsets: [usize; 2],
    read: impl Fn(usize) -> Result<Matrix>,
) -> Result<[u8; 128]> {
    let origin = camera + 0x400;
    let cx = mem.f32_at(origin)?;
    let cy = mem.f32_at(origin + 4)?;
    let cz = mem.f32_at(origin + 8)?;
    let sectors = mem.u32_at(origin + 12)?;
    let mut bytes = [0; 128];
    for (out, offset) in bytes.chunks_exact_mut(64).zip(offsets) {
        let mut rows = decode(read(offset)?);
        for row in &mut rows[..3] {
            row[3] = 0.;
        }
        // 002EB191..1C8 and 002EB328..35F subtract packed words independently.
        let [x, y, z, packed] = rows[3];
        let bits = packed.to_bits();
        let low = f32::from((bits as i16).wrapping_sub(sectors as i16));
        let high = f32::from(((bits >> 16) as i16).wrapping_sub((sectors >> 16) as i16));
        rows[3] = [
            low.mul_add(32., x - cx),
            high.mul_add(32., y - cy),
            low.mul_add(0., z - cz),
            1.,
        ];
        for (word, value) in out.chunks_exact_mut(4).zip(rows.into_iter().flatten()) {
            word.copy_from_slice(&value.to_le_bytes());
        }
    }
    Ok(bytes)
}

/// 0634FD60 -> 06345A20 -> 0032330D -> 002EB080. Compute the local
/// coefficients of camera +510h..550h without replacing its shared planes.
pub(super) fn model_planes(
    mem: &dyn TitleMemory,
    camera: usize,
    proxy: usize,
) -> Result<[[f32; 4]; 4]> {
    // The second decode at 002EB1D0 sees zero scale deltas in rows 1 and 2.
    let rows = decode(read_matrix(mem, proxy + 0x40)?);
    local_planes(mem, camera, rows)
}

pub(super) fn carried_planes(
    mem: &dyn TitleMemory,
    camera: usize,
    proxy: usize,
    record: usize,
) -> Result<Matrix> {
    local_planes(
        mem,
        camera,
        decode(carried_transform::composed(mem, proxy, 0x40, record)?),
    )
}

fn local_planes(mem: &dyn TitleMemory, camera: usize, rows: Matrix) -> Result<Matrix> {
    let [x, y, z, w] = raw_matrix(mem, camera + 0x5c0)?;
    // 09C959A8 selects the two signed sector words from translation.w.
    let [dx, dy, dz, packed] = rows[3];
    let bits = packed.to_bits();
    let low = f32::from(bits as i16);
    let high = f32::from((bits >> 16) as i16);
    let tx = low.mul_add(32., dx);
    let ty = high.mul_add(32., dy);
    let tz = low.mul_add(0., dz);
    let mut local = [[0.; 4]; 4];
    for i in 0..4 {
        // Preserve the FMA order of 002EB26F..002EB2F5 for bounds comparisons.
        for r in 0..3 {
            let [a, b, c, _] = rows[r];
            local[r][i] = 0f32.mul_add(w[i], b.mul_add(y[i], c.mul_add(z[i], a * x[i])));
        }
        local[3][i] = tz.mul_add(z[i], tx.mul_add(x[i], ty.mul_add(y[i], w[i])));
    }
    Ok(local)
}

// 06345CD5..06345D2D
fn scalar(mem: &dyn TitleMemory, word: u16) -> Result<f32> {
    if word & 0x500 != 0x100 {
        mem.f32_at(mem.global(DEFAULT_SCALAR))
    } else if word & 0x800 != 0 {
        Ok(0.)
    } else {
        Ok(f32::from(word as u8) * f32::from_bits(0x3b80_8081))
    }
}

struct Draw {
    matrices: [Matrix; 2],
    drawable: u64,
    flags: u64,
    word: u16,
    stencil: u8,
    lod: u8,
    selector: u8,
    bit139: bool,
    params: DrawParams,
    lane: u32,
    scalar: f32,
}

impl Draw {
    fn read(mem: &dyn TitleMemory, proxy: usize, params: DrawParams) -> Result<Self> {
        let word = mem.u16_at(proxy + 0x118)?;
        Ok(Self {
            matrices: [
                read_matrix(mem, proxy + 0x40)?,
                read_matrix(mem, proxy + 0x80)?,
            ],
            drawable: mem.u64_at(proxy + 8)?,
            flags: mem.u64_at(proxy + 0x123)?,
            word,
            stencil: mem.u8_at(proxy + 0x120)?,
            lod: mem.u8_at(proxy + 0x121)?,
            selector: mem.u8_at(proxy + 0x12b)? & 15,
            bit139: mem.u8_at(proxy + 0x139)? & 1 != 0,
            params,
            lane: u32::from(params.flags & 31).trailing_zeros(),
            scalar: scalar(mem, word)?,
        })
    }

    fn describe(&self, line: &mut String) {
        let _ = write!(
            line,
            " drawable={:#x} flags={:#x} word118={:#x} stencil={} lod={} selector={} bit139={} lane={} scalar={} translations={:?}/{:?} params={:?}",
            self.drawable,
            self.flags,
            self.word,
            self.stencil,
            self.lod,
            self.selector,
            self.bit139,
            self.lane,
            self.scalar,
            self.matrices[0][3],
            self.matrices[1][3],
            self.params
        );
    }
}

#[derive(Default)]
struct Family {
    counts: [u32; 2],
    first: Option<Draw>,
    digest: u64,
}

const MIXED: u32 = 0x0A34_CC00;
const COMPOUND: u32 = 0x0A38_C768;

struct Route<T> {
    counts: [u32; 2],
    first: Option<T>,
}

impl<T> Default for Route<T> {
    fn default() -> Self {
        Self {
            counts: [0; 2],
            first: None,
        }
    }
}

impl<T> Route<T> {
    fn add(&mut self, stage: usize, value: T) {
        self.counts[stage] += 1;
        self.first.get_or_insert(value);
    }

    fn describe(
        &self,
        line: &mut String,
        va: u32,
        route: &str,
        fields: impl FnOnce(&mut String, &T),
    ) {
        if let Some(first) = &self.first {
            let _ = write!(
                line,
                " family={va:08x} route={route} prepare/execute={}/{}",
                self.counts[0], self.counts[1]
            );
            fields(line, first);
        }
    }
}

struct MixedDraw {
    drawable: u64,
    bit1: bool,
    raw: Matrix,
    decoded: Matrix,
}

struct CompoundDraw {
    technique_bit: bool,
    technique_global: u8,
    technique_word: u32,
    records: u64,
    count: u32,
    optional: u64,
    flags: u8,
    proxy: usize,
}

#[derive(Default)]
struct OtherRoutes {
    embedded: Route<usize>,
    mixed: Route<MixedDraw>,
    compound: [Route<CompoundDraw>; 3],
}

impl OtherRoutes {
    // 06344EB0. Only the +80h matrix uses the packed scale on job 65.
    fn mixed(&mut self, mem: &dyn TitleMemory, p: usize, stage: usize) -> Result<()> {
        let flags = mem.u8_at(p + 0x139)?;
        if flags & 1 != 0 {
            self.embedded.add(stage, p + 0x180);
        } else {
            self.mixed.add(
                stage,
                MixedDraw {
                    drawable: mem.u64_at(p + 8)?,
                    bit1: flags & 2 != 0,
                    raw: raw_matrix(mem, p + 0x40)?,
                    decoded: read_matrix(mem, p + 0x80)?,
                },
            );
        }
        Ok(())
    }

    // 063540A0 enters 063424C0 with or without the technique scope.
    fn compound(&mut self, mem: &dyn TitleMemory, p: usize, stage: usize) -> Result<()> {
        let flags = mem.u8_at(p + 0x374)?;
        let route = if flags & 0x40 == 0 {
            0
        } else {
            1 + usize::from(flags & 0x20 != 0)
        };
        self.compound[route].add(
            stage,
            CompoundDraw {
                technique_bit: mem.u8_at(p + 0x126)? & 4 != 0,
                technique_global: mem.u8_at(mem.global(0x0C62_C4A1))?,
                technique_word: mem.u32_at(p + 0x390)?,
                records: mem.u64_at(p + 0x200)?,
                count: mem.u32_at(p + 0x208)?,
                optional: mem.u64_at(p + 0x318)?,
                flags,
                proxy: p,
            },
        );
        Ok(())
    }

    fn describe(&self, line: &mut String) {
        self.embedded.describe(line, MIXED, "06345080", |line, p| {
            let _ = write!(line, " embedded180={p:#x}");
        });
        self.mixed.describe(line, MIXED, "06344eb0", |line, d| {
            let _ = write!(
                line,
                " drawable={:#x} bit139_1={} raw40={:?} decoded80={:?}",
                d.drawable, d.bit1, d.raw, d.decoded
            );
        });
        for (route, name) in self.compound.iter().zip(["06344070", "+1A8", "+1A8/+1D0"]) {
            route.describe(line,COMPOUND,name,|line,d|{
                let _=write!(line," proxy={:#x} technique_bit126_2={} global_C62C4A1={} word390={:#x} records={:#x} count={} stride=0xa0 optional318={:#x} flags374={:#x}",
                    d.proxy,d.technique_bit,d.technique_global,d.technique_word,d.records,d.count,d.optional,d.flags);
            });
        }
    }
}

#[derive(Default)]
pub(super) struct Summary {
    other: OtherRoutes,
    known: [Family; 3],
    unknown: BTreeMap<u64, [u32; 2]>,
}

impl Summary {
    pub(super) fn capture(
        &mut self,
        mem: &dyn TitleMemory,
        inv: &ProxyInvocation<'_>,
    ) -> Result<()> {
        let stage = usize::from(inv.stage == ListStage::Execute);
        let Some(index) = FAMILIES
            .iter()
            .position(|&va| mem.global(va) == inv.vptr as usize)
        else {
            if inv.vptr as usize == mem.global(MIXED) {
                return self.other.mixed(mem, inv.proxy as usize, stage);
            }
            if inv.vptr as usize == mem.global(COMPOUND) {
                return self.other.compound(mem, inv.proxy as usize, stage);
            }
            self.unknown.entry(inv.vptr).or_default()[stage] += 1;
            return Ok(());
        };
        let draw = Draw::read(mem, inv.proxy as usize, inv.params)?;
        let family = &mut self.known[index];
        family.counts[stage] += 1;
        // FNV-1a over the two decoded matrices in traversal order, including
        // repeated invocations in the execute stage.
        if family.first.is_none() {
            family.digest = 0xcbf2_9ce4_8422_2325;
        }
        for value in draw.matrices.iter().flatten().flatten() {
            for byte in value.to_le_bytes() {
                family.digest = (family.digest ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
            }
        }
        family.first.get_or_insert(draw);
        Ok(())
    }

    pub(super) fn describe(&self, line: &mut String) {
        for (va, family) in FAMILIES.into_iter().zip(&self.known) {
            if let Some(draw) = &family.first {
                let _ = write!(
                    line,
                    " family={va:08x} prepare/execute={}/{} matrices_fnv={:016x}",
                    family.counts[0], family.counts[1], family.digest
                );
                draw.describe(line);
            }
        }
        self.other.describe(line);
        let _ = write!(line, " distinct_unknown={}", self.unknown.len());
        for (vptr, [prepare, execute]) in &self.unknown {
            let _ = write!(
                line,
                " unknown={vptr:#x} prepare/execute={prepare}/{execute}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn local_planes(rows: Matrix, source: Matrix) -> Result<Matrix> {
        let mut mem = FakeMemory::default();
        for (addr, matrix) in [(0x10040, rows), (0x205c0, source)] {
            for (i, value) in matrix.into_iter().flatten().enumerate() {
                mem.put_f32(addr + 4 * i, value)?;
            }
        }
        model_planes(&mem, 0x20000, 0x10000)
    }

    const IDENTITY: Matrix = [
        [1., 0., 0., 0.],
        [0., 1., 0., 0.],
        [0., 0., 1., 0.],
        [0., 0., 0., 0.],
    ];

    #[test]
    fn member_pair_preserves_order_across_camera_sector_boundary() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_f32(0x20400, 1.)?;
        mem.put_f32(0x20404, 2.)?;
        mem.put_f32(0x20408, 3.)?;
        mem.put_u32(0x2040c, 0x8000_7fff)?;
        let mut pair = [IDENTITY; 2];
        pair[0][3] = [4., 5., 6., f32::from_bits(0x7fff_8000)];
        pair[1][3] = [7., 8., 9., f32::from_bits(0x8001_7ffe)];
        let result = relative_alternate_pair(&mem, 0x20000, pair)?;
        let expected: [[f32; 4]; 2] = [[35., -29., 3., 1.], [-26., 38., 6., 1.]];
        for (matrix, translation) in result.chunks_exact(64).zip(expected) {
            for (word, value) in matrix[48..].chunks_exact(4).zip(translation) {
                assert_eq!(word, value.to_le_bytes());
            }
        }
        Ok(())
    }

    #[test]
    fn model_transform_keeps_pair_order_scales_once_and_wraps_sectors() -> Result<()> {
        let mut mem = FakeMemory::default();
        let first = [
            [1., 2., -3., 99.],
            [0., 1., 0., 0.5],
            [0., 0., 1., -0.75],
            [1.25, -1.5, 0.75, f32::from_bits(0x7ffe_8002)],
        ];
        let mut second = IDENTITY;
        second[0][3] = -9.;
        second[3] = [3., 4., 5., f32::from_bits(0x8004_7ffb)];
        for (addr, matrix) in [(0x10040, first), (0x10080, second)] {
            for (i, value) in matrix.into_iter().flatten().enumerate() {
                mem.put_f32(addr + 4 * i, value)?;
            }
        }
        for (i, value) in [0.25, -0.5, 1.75].into_iter().enumerate() {
            mem.put_f32(0x20400 + 4 * i, value)?;
        }
        mem.put_u32(0x2040c, 0x8001_7ffe)?;
        let result = model_transform(&mem, 0x20000, 0x10000)?;
        let expected: [[f32; 4]; 8] = [
            [1.5, 3., -0.75, 0.],
            [0., 1.5, 0., 0.],
            [0., 0., 0.25, 0.],
            [129., -97., -1., 1.],
            IDENTITY[0],
            IDENTITY[1],
            IDENTITY[2],
            [-93.25, 100.5, 3.25, 1.],
        ];
        for (word, value) in result.chunks_exact(4).zip(expected.into_iter().flatten()) {
            assert_eq!(word, value.to_le_bytes());
        }
        Ok(())
    }

    #[test]
    fn cascade_transform_uses_raw_job_one_pair_and_signed_sectors() -> Result<()> {
        let mut mem = FakeMemory::default();
        let mut first = IDENTITY;
        first[1][3] = 0.5;
        first[2][3] = -0.75;
        first[3] = [4., 7., 8., f32::from_bits(0x8000_7fff)];
        let mut second = IDENTITY;
        second[1][3] = -0.5;
        second[2][3] = 2.;
        second[3] = [6., 1., 0., f32::from_bits(0x7ffe_8001)];
        for (addr, matrix) in [(0x10160, first), (0x101e0, second)] {
            for (i, value) in matrix.into_iter().flatten().enumerate() {
                mem.put_f32(addr + 4 * i, value)?;
            }
        }
        for (i, value) in [1., 2., 3.].into_iter().enumerate() {
            mem.put_f32(0x20400 + 4 * i, value)?;
        }
        mem.put_u32(0x2040c, 0x7fff_8000)?;
        let result = component_transform(&mem, 0x20000, 0x10000, 0x160)?;
        let expected: [[f32; 4]; 8] = [
            [1.5, 0., 0., 0.],
            [0., 1.5, 0., 0.],
            [0., 0., 0.25, 0.],
            [-29., 37., 5., 1.],
            [0.5, 0., 0., 0.],
            [0., 0.5, 0., 0.],
            [0., 0., 3., 0.],
            [37., -33., -3., 1.],
        ];
        for (word, value) in result.chunks_exact(4).zip(expected.into_iter().flatten()) {
            assert_eq!(word, value.to_le_bytes());
        }
        Ok(())
    }

    #[test]
    fn component_transform_selects_only_the_first_matrix() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.write(0x20400, &[0; 16])?;
        for (addr, scale) in [(0x10160, 1.), (0x101a0, 2.), (0x101e0, 3.)] {
            let mut rows = IDENTITY;
            rows[1][3] = scale - 1.;
            for (i, value) in rows.into_iter().flatten().enumerate() {
                mem.put_f32(addr + 4 * i, value)?;
            }
        }
        let read = |offset| component_transform(&mem, 0x20000, 0x10000, offset);
        let regular = read(0x160)?;
        let alternate = read(0x1a0)?;
        assert_eq!(&regular[..4], &1f32.to_le_bytes());
        assert_eq!(&alternate[..4], &2f32.to_le_bytes());
        assert_eq!(&regular[64..68], &3f32.to_le_bytes());
        assert_eq!(&regular[64..], &alternate[64..]);
        assert!(read(0x1e0).is_err());
        Ok(())
    }

    #[test]
    fn model_planes_identity_preserves_all_coefficients() -> Result<()> {
        let source = [
            [1., -2., 3., 4.],
            [-5., 6., 7., 8.],
            [9., 10., -11., 12.],
            [13., 14., 15., -16.],
        ];
        assert_eq!(local_planes(IDENTITY, source)?, source);
        Ok(())
    }

    #[test]
    fn model_planes_apply_scale_once_and_unpack_signed_sectors() -> Result<()> {
        let source = [
            [1., 0., 0., 2.],
            [0., 1., 0., 3.],
            [0., 0., 1., -4.],
            [0., 0., 0., 5.],
        ];
        let mut rows = [
            [1., 2., -3., 99.],
            [0., 1., 0., 0.5],
            [0., 0., 1., -0.75],
            [1.25, -1.5, 0.75, f32::from_bits(0x0003_fffe)],
        ];
        let local = local_planes(rows, source)?;
        assert_eq!(local[0], [1.5, 3., -0.75, 15.]);
        assert_eq!(local[1], [0., 1.5, 0., 4.5]);
        assert_eq!(local[2], [0., 0., 0.25, -1.]);
        assert_eq!(local[3], [-62.75, 94.5, 0.75, 160.]);
        // A negative upper word may encode a NaN. Extract its bits directly.
        rows[3][3] = f32::from_bits(0xffff_0001);
        assert_eq!(local_planes(rows, IDENTITY)?[3], [33.25, -33.5, 0.75, 0.]);
        Ok(())
    }

    #[test]
    fn asymmetric_signed_scales_preserve_translation_bits() {
        let translation = [-0., f32::from_bits(0x7fc0_0001), 3.25, -8.];
        let result = decode([
            [2., -3., 0.5, -1.25],
            [0., -2., 4., -1.5],
            [1., 0.25, -5., 0.25],
            translation,
        ]);
        assert_eq!(result[0], [-1., 1.5, 0.625, 0.625]);
        assert_eq!(result[1], [-0., 1., 5., 0.]);
        assert_eq!(result[2], [-0.5, -0.125, -6.25, 0.]);
        assert_eq!(result[1][3].to_bits(), 0);
        assert_eq!(result[2][3].to_bits(), 0);
        assert_eq!(result[3].map(f32::to_bits), translation.map(f32::to_bits));
    }

    #[test]
    fn embedded_or_mixed_matrix_routes() -> Result<()> {
        let mut m = FakeMemory::default();
        let p = 0x50000;
        let mut routes = OtherRoutes::default();
        m.put_u8(p + 0x139, 3)?;
        routes.mixed(&m, p, 0)?;
        assert_eq!(routes.embedded.first, Some(p + 0x180));
        assert!(routes.mixed.first.is_none());
        m.put_u8(p + 0x139, 2)?;
        m.put_u64(p + 8, 0x1234)?;
        for off in [0x40, 0x80] {
            m.put_f32(p + off, 3.5)?;
            m.put_f32(p + off + 28, -0.5)?;
        }
        routes.mixed(&m, p, 1)?;
        assert_eq!(routes.mixed.counts, [0, 1]);
        let d = routes.mixed.first.unwrap();
        assert_eq!(d.drawable, 0x1234);
        assert!(d.bit1);
        assert_eq!((d.raw[0][0], d.raw[1][3]), (3.5, -0.5));
        assert_eq!((d.decoded[0][0], d.decoded[1][3]), (1.75, 0.));
        Ok(())
    }

    #[test]
    fn compound_paths_and_technique_inputs() -> Result<()> {
        let mut m = FakeMemory::default();
        let p = 0x60000;
        let mut routes = OtherRoutes::default();
        m.put_u8(p + 0x126, 4)?;
        m.put_u8(m.g(0x0C62_C4A1), 7)?;
        m.put_u32(p + 0x390, 0x87654321)?;
        m.put_u64(p + 0x200, 0x123456789)?;
        m.put_u32(p + 0x208, 8)?;
        m.put_u64(p + 0x318, 0xabc)?;
        for (stage, flags) in [(0, 0x20), (1, 0), (1, 0x40), (1, 0x60)] {
            m.put_u8(p + 0x374, flags)?;
            routes.compound(&m, p, stage)?;
        }
        assert_eq!(routes.compound[0].counts, [1, 1]);
        assert_eq!(routes.compound[0].first.as_ref().unwrap().flags, 0x20);
        for (i, flags) in [(1, 0x40), (2, 0x60)] {
            let route = &routes.compound[i];
            assert_eq!(route.counts, [0, 1]);
            let d = route.first.as_ref().unwrap();
            assert_eq!(d.flags, flags);
            assert!(d.technique_bit);
            assert_eq!((d.technique_global, d.technique_word), (7, 0x87654321));
            assert_eq!((d.records, d.count, d.optional), (0x123456789, 8, 0xabc));
        }
        Ok(())
    }

    #[test]
    fn scalar_paths() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_f32(m.g(DEFAULT_SCALAR), -2.75)?;
        for word in [0x0800, 0x0400, 0x05ff] {
            assert_eq!(scalar(&m, word)?, -2.75);
        }
        assert_eq!(scalar(&m, 0x09ff)?.to_bits(), 0);
        assert_eq!(scalar(&m, 0x0180)?, 128. * f32::from_bits(0x3b80_8081));
        assert_eq!(scalar(&m, 0x01ff)?, 1.);
        Ok(())
    }
}
