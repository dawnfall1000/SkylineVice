//! Kind 6/27 placements before visibility and budget selection in 063F6350.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const ORIGIN: u32 = 0x0BDB_7AD0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placement {
    pub(super) ordinal: u32,
    pub(super) rows: [[f32; 4]; 3],
}

/// Inputs shared by calls from 064005F9 (last stack argument zero).
/// The producer can override the 35-bit layer set after visibility tests.
pub(super) struct Group {
    pub(super) routes: routes::Routes,
    pub(super) placements: Vec<Placement>,
    pub(super) layers: u64,
    pub(super) distance_layers: Vec<Selected>,
    pub(super) ids: IdSource,
}

pub(super) struct Selected {
    pub(super) index: usize,
    pub(super) layers: u64,
    pub(super) mask: u8,
    // Stack+140h is consumed separately even if the queue overrides the mask.
    pub(super) transition: bool,
}

struct ProxyRange {
    radius: f32,
    split: f32,
    inverted: bool,
}

impl ProxyRange {
    // 063FD139..159, 063FCB6B, 063FF0DF..EE.
    fn read(m: &dyn TitleMemory, scene: usize, object: usize) -> Result<Option<Self>> {
        let inverted = m.u8_at(field(object, 0x2d0, 1)?)? & 8 != 0;
        if !inverted && m.u8_at(field(object, 0x125, 1)?)? & 0x80 == 0 {
            return Ok(None);
        }
        let proxy = m.u64_at(field(object, 0x318, 8)?)? as usize;
        if proxy == 0 {
            return Ok(None);
        }
        let radius = m.f32_at(field(proxy, 0x58, 4)?)?;
        if !(radius > 0.) {
            return Ok(None);
        }
        Ok(Some(Self {
            radius,
            split: m.f32_at(field(scene, 0x404, 4)?)?,
            inverted,
        }))
    }

    // 063FF0F0..15D and 063FF57D..5AD. Both limits are inclusive.
    fn select(&self, distance2: f32, scale: f32) -> Option<u8> {
        let outer = self.radius * if 1. > scale { 1. } else { scale };
        let inner = if self.split > 0. && self.split < outer {
            self.split
        } else {
            outer
        };
        if self.inverted {
            if !(distance2 <= outer * outer) {
                Some(0x60)
            } else if distance2 <= inner * inner {
                None
            } else {
                Some(0x20)
            }
        } else if distance2 > outer * outer {
            None
        } else if distance2 > inner * inner {
            Some(0x40)
        } else {
            Some(0x60)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum IdSource {
    Object(u16),
    Queue(u32),
}

impl IdSource {
    // 001933F8 and 00193611. Keep both engine fields separate from the
    // Vulkan registry's own dense ordinal and shader binding table index.
    pub(super) fn fields(&self, ordinal: u32, geometry: u16, variant: bool) -> (u32, u32) {
        match *self {
            Self::Object(id) => (
                ((ordinal & 0x3ff) | (u32::from(id) << 10) | (u32::from(variant) << 23)) & 0xffffff,
                u32::from(geometry),
            ),
            Self::Queue(word) => (
                (ordinal & 0x7f) | ((word & 0x1ffff0) << 3),
                (u32::from(geometry) & 0x3fff) | ((word & 15) << 20),
            ),
        }
    }
}

/// 063FC589 and 063FCE19..56. A tagged placement group enters the
/// 256-bit visibility pass only with a nonempty direct source. Failure
/// branches to the next queue item before the transform virtual call.
pub(super) fn eligible(m: &dyn TitleMemory, object: usize) -> Result<bool> {
    if m.u16_at(field(object, 0x14, 2)?)? & 0x8000 == 0 {
        return Ok(true);
    }
    let flags = m.u32_at(field(object, 0x334, 4)?)?;
    if flags & 0x400 == 0 {
        return Ok(true);
    }
    Ok(flags & 0x1000 != 0
        && m.u8_at(field(object, 0x2a8, 1)?)? & 2 != 0
        && m.u64_at(field(object, 0x298, 8)?)? != 0
        && m.u32_at(field(object, 0x228, 4)?)? != 0)
}

#[path = "rt_rotation.rs"]
pub(super) mod rotation;
#[path = "rt_placement_routes.rs"]
pub(super) mod routes;

#[path = "rt_fade.rs"]
mod fade;

pub(super) fn group(
    m: &super::rt_frame::Checked,
    scene: usize,
    item: &super::rt_queue::Item,
    level: u8,
) -> Result<Group> {
    let ids = if m.u8_at(field(scene, 0xe9, 1)?)? & 1 != 0 {
        IdSource::Object(m.u16_at(field(item.object, 0x12e, 2)?)?)
    } else {
        IdSource::Queue(item.token as u32)
    };
    let enabled = m.u8_at(field(scene, 0xe8, 1)?)? != 0;
    let layers = (item.flags >> 17) & 0x7_ffff_ffff;
    let (angle2, size_enabled) = angular_squared(m, scene, item.object)?;
    let routes = routes::Routes::read(m, scene, item, m.1, level, angle2)?;
    if routes.empty() {
        return Ok(Group {
            routes,
            ids,
            layers,
            placements: Vec::new(),
            distance_layers: Vec::new(),
        });
    }
    let angle = if size_enabled {
        size_limit(m, item.object, angle2)?
    } else {
        None
    };
    let proxy = ProxyRange::read(m, scene, item.object)?;
    let fade = if proxy.is_none() && m.u8_at(field(item.object, 0x334, 1)?)? & 6 != 0 {
        Some(fade::Curve::read(
            m,
            item.object,
            m.placement_fade(item.object),
        )?)
    } else {
        None
    };
    let mut records = Vec::new();
    let mut scales = Vec::new();
    let placements = read_placements(m, item.object, &routes, |at| {
        if fade.is_some() {
            records.push(at);
        }
        if angle.is_some() || proxy.is_some() || fade.is_some() {
            scales.push([
                m.f32_at(field(at, 0x30, 4)?)?,
                m.f32_at(field(at, 0x38, 4)?)?,
            ]);
        }
        Ok(())
    })?;
    let gate = DistanceGate::read(m, scene, item.object)?;
    let mut distance_layers = Vec::new();
    for (index, placement) in placements.iter().enumerate() {
        use super::rt_instance_mask::{instance_mask, placement_mask};
        let Some(bits) = gate.select(placement, layers) else {
            continue;
        };
        let default = if let Some(range) = &proxy {
            let Some(mask) = range.select(placement.distance2(), reciprocal(scales[index])) else {
                continue;
            };
            mask
        } else {
            if let Some(curve) = &fade {
                if !curve.visible(m, placement, records[index], reciprocal(scales[index]))? {
                    continue;
                }
            }
            0x60
        };
        if let Some((tangent2, radius)) = angle {
            if !passes_angle(placement, scales[index], tangent2, radius) {
                continue;
            }
        }
        let supplied = placement_mask(item.flags as u32, default);
        distance_layers.push(Selected {
            index,
            layers: bits,
            mask: instance_mask(enabled, item.token as u32, supplied),
            transition: default == 0x20,
        });
    }
    Ok(Group {
        routes,
        placements,
        layers,
        distance_layers,
        ids,
    })
}

// 063F644A..65CE precomputes the squared tangent, including the
// optional per-scene multiplier. 063FC3E8..C451 chooses the bank.
// The nested scene tangent at C50C only changes stack+228h.
// The per-placement test below uses stack+22Ch.
fn angular_squared(m: &dyn TitleMemory, scene: usize, object: usize) -> Result<(f32, bool)> {
    let alternate = m.u8_at(field(object, 0x129, 1)?)? & 0x40 != 0;
    // 063F6597 initializes the override tangent from the primary lane.
    // A nonpositive override disables the later size test, but the
    // earlier tagged prepass still uses that primary tangent.
    if alternate {
        let angle = m.f32_at(field(scene, 0x2ec, 4)?)?;
        if angle > 0. {
            let t = angle.to_radians().tan();
            return Ok((t * t, true));
        }
    }
    let angle = {
        let extended = !alternate && m.u8_at(field(object, 0x125, 1)?)? & 0x80 != 0;
        let (value, selector) = if extended {
            (0x2d4, 0x444)
        } else {
            (0x2d8, 0x448)
        };
        let index = m.u32_at(field(scene, selector, 4)?)? as i32;
        let scale = if index == 0x57f {
            1.0
        } else {
            let at = m
                .global(0x0d79_ac40)
                .checked_add_signed(index as isize * 4)
                .context("RT angular scale offset overflow")?;
            m.f32_at(at)?
        };
        (m.f32_at(field(scene, value, 4)?)? * scale).clamp(0., 8.)
    };
    let tangent = angle.to_radians().tan();
    Ok((tangent * tangent, !alternate && angle > 0.))
}

#[cfg(test)]
fn angular_limit(m: &dyn TitleMemory, scene: usize, object: usize) -> Result<Option<(f32, f32)>> {
    let (value, enabled) = angular_squared(m, scene, object)?;
    if enabled {
        size_limit(m, object, value)
    } else {
        Ok(None)
    }
}

fn size_limit(m: &dyn TitleMemory, object: usize, tangent2: f32) -> Result<Option<(f32, f32)>> {
    if !(tangent2 > 0.) {
        return Ok(None);
    }
    let radius = m.f32_at(field(object, 0x25c, 4)?)?;
    if !(radius > 0.) {
        return Ok(None);
    }
    Ok(Some((tangent2, radius)))
}

// 063FF0BA..D7 and 063FF68E..BB. Preserve MAXSS operand order,
// including its second-operand result when unordered.
fn reciprocal(scales: [f32; 2]) -> f32 {
    let a = 1. / scales[0];
    let b = 1. / scales[1];
    if a > b { a } else { b }
}

impl Placement {
    fn distance2(&self) -> f32 {
        let [x, y, z] = self.rows.map(|row| row[3]);
        (x * x + y * y) + z * z
    }
}

fn passes_angle(placement: &Placement, scales: [f32; 2], tangent2: f32, radius: f32) -> bool {
    let scaled = reciprocal(scales) * radius;
    !(placement.distance2() * tangent2 > scaled * scaled)
}

/// 063F644A, 063F6A45..6B4D and 063FF632..6733. Only this radial
/// test is independent of budget order. Keep the original ordinal for
/// the earlier mask and the later per-instance distance/size decisions.
struct DistanceGate {
    limit2: f32,
    extra_after2: f32,
    allow_far: bool,
    extra: u8,
}

impl DistanceGate {
    fn read(m: &dyn TitleMemory, scene: usize, object: usize) -> Result<Self> {
        let radius = m.f32_at(field(scene, 0x394, 4)?)?;
        let extended = m.u8_at(field(object, 0x125, 1)?)? & 0x80 != 0;
        let limit = if extended {
            let other = m.f32_at(field(scene, 0x2f0, 4)?)?;
            if radius > other { radius } else { other }
        } else {
            radius
        };
        let mode = m.u8_at(field(scene, 0xea, 1)?)?;
        Ok(Self {
            limit2: limit * limit,
            extra_after2: (radius * radius) * 0.85,
            allow_far: mode == 1 && m.u8_at(field(object, 0x334, 1)?)? & 6 != 0,
            extra: if mode != 0 {
                m.u8_at(field(scene, 0x118, 1)?)?
            } else {
                0
            },
        })
    }

    fn select(&self, placement: &Placement, queue: u64) -> Option<u64> {
        let distance2 = placement.distance2();
        let mut selected = if distance2 > self.limit2 {
            if !self.allow_far {
                return None;
            }
            u64::from(self.extra)
        } else {
            queue
        };
        if distance2 > self.extra_after2 {
            selected |= u64::from(self.extra);
        }
        // 001933DB..E4: a zero override keeps the original queue bits.
        Some(if selected == 0 { queue } else { selected })
    }
}

fn field(base: usize, offset: usize, width: usize) -> Result<usize> {
    ensure!(base != 0, "null RT placement base at +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("RT placement offset overflow")?;
    address
        .checked_add(width - 1)
        .context("RT placement read overflow")?;
    Ok(address)
}

#[cfg(test)]
fn candidates(m: &dyn TitleMemory, object: usize) -> Result<Vec<Placement>> {
    read_placements(m, object, &routes::Routes::default(), |_| Ok(()))
}

fn read_placements(
    m: &dyn TitleMemory,
    object: usize,
    routes: &routes::Routes,
    mut record: impl FnMut(usize) -> Result<()>,
) -> Result<Vec<Placement>> {
    let count = m.u32_at(field(object, 0x228, 4)?)?;
    let mut out = Vec::new();
    if count == 0 {
        return Ok(out);
    }

    // 063FEAB2 and 063FECC1 use the same direct/indirect source selection.
    let source = if m.u8_at(field(object, 0x335, 1)?)? & 0x10 != 0 {
        field(object, 0x298, 8)?
    } else {
        let owner = m.u64_at(field(object, 0x220, 8)?)? as usize;
        field(owner, 0x90, 8)?
    };
    let records = m.u64_at(source)? as usize;
    let excluded = m.u64_at(field(object, 0x2d8, 8)?)? as usize;
    let bit_count = if excluded != 0 {
        m.u32_at(field(object, 0x2e4, 4)?)?
    } else {
        0
    };
    let at = field(m.global(ORIGIN), 0, 12)?;
    let origin = [m.f32_at(at)?, m.f32_at(at + 4)?, m.f32_at(at + 8)?];
    let mut bits = 0;
    for ordinal in 0..count {
        // 063FEFFB..063FF026 indexes a bounded bitset. Padding bits in
        // the final dword must not exclude later records.
        if ordinal < bit_count {
            if ordinal & 31 == 0 {
                let offset = (ordinal as usize >> 5) * 4;
                bits = m.u32_at(field(excluded, offset, 4)?)?;
            }
            if bits & (1 << (ordinal & 31)) != 0 {
                continue;
            }
        }

        if !routes.direct(ordinal) {
            continue;
        }

        // 06400881 advances by 64 bytes. 063FF6CF..063FF73E consumes
        // three basis columns. Gather W into the separate translation
        // column as passed to 00193290, then convert to Vulkan rows.
        let offset = (ordinal as usize)
            .checked_mul(0x40)
            .context("RT placement stride overflow")?;
        let mut bytes = [0; 48];
        m.read(field(records, offset, bytes.len())?, &mut bytes)?;
        let mut columns = [[0.; 4]; 4];
        for (axis, row) in columns[..3].iter_mut().enumerate() {
            for (column, value) in row.iter_mut().enumerate() {
                let i = 16 * axis + 4 * column;
                *value = f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
            }

            ensure!(
                row.iter().all(|v| v.is_finite()),
                "nonfinite RT placement {ordinal} axis {axis}"
            );
        }
        for axis in 0..3 {
            let translation = columns[axis][3] - origin[axis];
            ensure!(
                translation.is_finite(),
                "nonfinite RT placement translation"
            );
            columns[3][axis] = translation;
        }
        let rows = sv_rt::startup_rt_scene_collect::rows_from_columns(columns);
        record(field(records, offset, 0x40)?)?;
        out.push(Placement { ordinal, rows });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn proxy_range_preserves_split_and_outer_boundaries() {
        let mut r = ProxyRange {
            radius: 5.,
            split: 3.,
            inverted: false,
        };
        assert_eq!(r.select(9., 0.5), Some(0x60));
        assert_eq!(r.select(25., 0.5), Some(0x40));
        assert_eq!(r.select(26., 0.5), None);
        assert_eq!(r.select(100., 2.), Some(0x40));
        r.inverted = true;
        assert_eq!(r.select(9., 1.), None);
        assert_eq!(r.select(25., 1.), Some(0x20));
        assert_eq!(r.select(26., 1.), Some(0x60));
        r.split = 0.;
        assert_eq!(r.select(25., 1.), None);
        r.split = 6.;
        assert_eq!(r.select(25., 1.), None);
    }

    #[test]
    fn angle_uses_max_reciprocal_and_preserves_boundary() {
        let mut p = Placement {
            ordinal: 7,
            rows: [[0.; 4]; 3],
        };
        p.rows[0][3] = 4.;
        assert!(passes_angle(&p, [2., 0.5], 0.25, 1.));
        assert!(passes_angle(&p, [0.5, 2.], 0.25, 1.));
        p.rows[0][3] = 4.1;
        assert!(!passes_angle(&p, [0.5, 2.], 0.25, 1.));
    }

    #[test]
    fn angle_uses_selected_scene_scale_and_object_override() -> Result<()> {
        let mut m = FakeMemory::default();
        let scene = 0x70000;
        m.put_u8(OBJECT + 0x129, 0)?;
        m.put_u8(OBJECT + 0x125, 0)?;
        m.put_u32(scene + 0x448, 2)?;
        m.put_f32(m.g(0x0d79_ac48), 2.)?;
        m.put_f32(scene + 0x2d8, 5.)?;
        m.put_f32(OBJECT + 0x25c, 1.)?;
        assert_eq!(
            angular_limit(&m, scene, OBJECT)?.unwrap().0,
            8f32.to_radians().tan().powi(2)
        );
        m.put_u8(OBJECT + 0x125, 0x80)?;
        m.put_u32(scene + 0x444, 0x57f)?;
        m.put_f32(scene + 0x2d4, 0.)?;
        assert!(angular_limit(&m, scene, OBJECT)?.is_none());
        m.put_u8(OBJECT + 0x129, 0x40)?;
        m.put_f32(scene + 0x2ec, 0.)?;
        assert_eq!(
            angular_squared(&m, scene, OBJECT)?,
            (8f32.to_radians().tan().powi(2), false)
        );
        assert!(angular_limit(&m, scene, OBJECT)?.is_none());
        m.put_f32(scene + 0x2ec, 10.)?;
        assert_eq!(
            angular_limit(&m, scene, OBJECT)?.unwrap().0,
            10f32.to_radians().tan().powi(2)
        );
        Ok(())
    }

    #[test]
    fn radial_thresholds_preserve_layer_override_and_queue_bits() {
        let mut gate = DistanceGate {
            limit2: 100.,
            extra_after2: 85.,
            allow_far: false,
            extra: 2,
        };
        let mut p = Placement {
            ordinal: 4,
            rows: [[0.; 4]; 3],
        };
        p.rows[0][3] = 9.;
        p.rows[1][3] = 2.;
        assert_eq!(gate.select(&p, 1), Some(1));
        p.rows[1][3] = 3.;
        assert_eq!(gate.select(&p, 1), Some(3));
        p.rows[0][3] = 8.;
        p.rows[1][3] = 6.;
        assert_eq!(gate.select(&p, 1), Some(3));
        p.rows[2][3] = 1.;
        assert_eq!(gate.select(&p, 1), None);
        gate.allow_far = true;
        assert_eq!(gate.select(&p, 1), Some(2));
        gate.extra = 0;
        assert_eq!(gate.select(&p, 1), Some(1));
    }

    #[test]
    fn placement_identity_preserves_both_engine_encodings() {
        assert_eq!(
            IdSource::Object(7).fields(0x401, 0xc111, true),
            (0x801c01, 0xc111)
        );
        assert_eq!(
            IdSource::Queue(0x8012_3456).fields(0xff, 0xc111, true),
            (0x91a2ff, 0x600111)
        );
        assert_eq!(
            IdSource::Queue(u32::MAX).fields(0, 0, false),
            (0xffff80, 0xf00000)
        );
    }

    const OBJECT: usize = 0x10000;
    const RECORDS: usize = 0x20000;

    #[test]
    fn tagged_groups_require_enabled_direct_records() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(OBJECT + 0x14, 0)?;
        assert!(eligible(&m, OBJECT)?);
        m.put_u32(OBJECT + 0x14, 0x8000)?;
        m.put_u32(OBJECT + 0x334, 0)?;
        assert!(eligible(&m, OBJECT)?);
        m.put_u32(OBJECT + 0x334, 0x400)?;
        assert!(!eligible(&m, OBJECT)?);
        m.put_u32(OBJECT + 0x334, 0x1400)?;
        m.put_u32(OBJECT + 0x2a8, 2)?;
        m.put_u64(OBJECT + 0x298, 0)?;
        assert!(!eligible(&m, OBJECT)?);
        m.put_u64(OBJECT + 0x298, RECORDS as u64)?;
        m.put_u32(OBJECT + 0x228, 0)?;
        assert!(!eligible(&m, OBJECT)?);
        m.put_u32(OBJECT + 0x228, 1)?;
        assert!(eligible(&m, OBJECT)?);
        Ok(())
    }

    #[test]
    fn both_sources_rebase_w_and_ignore_the_fourth_row() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(OBJECT + 0x228, 1)?;
        let origin = m.g(ORIGIN);
        for (i, v) in [10., -4., 3.].into_iter().enumerate() {
            m.put_f32(origin + 4 * i, v)?;
        }
        for i in 0..12 {
            m.put_f32(RECORDS + i * 4, (i + 1) as f32)?;
        }
        m.put_f32(RECORDS + 48, f32::NAN)?;
        let expected = Placement {
            ordinal: 0,
            rows: [[1., 5., 9., -6.], [2., 6., 10., 12.], [3., 7., 11., 9.]],
        };
        m.put_u8(OBJECT + 0x335, 0x11)?;
        m.put_u64(OBJECT + 0x298, RECORDS as u64)?;
        assert_eq!(candidates(&m, OBJECT)?, [expected]);
        m.put_u8(OBJECT + 0x335, 1)?;
        m.put_u64(OBJECT + 0x298, 0)?;
        m.put_u64(OBJECT + 0x220, 0x30000)?;
        m.put_u64(0x30090, RECORDS as u64)?;
        assert_eq!(candidates(&m, OBJECT)?, [expected]);
        Ok(())
    }

    #[test]
    fn exclusions_keep_original_ordinals_and_stop_at_bit_count() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(OBJECT + 0x228, 34)?;
        m.put_u8(OBJECT + 0x335, 0x10)?;
        m.put_u64(OBJECT + 0x298, RECORDS as u64)?;
        m.put_u64(OBJECT + 0x2d8, 0x40000)?;
        m.put_u32(OBJECT + 0x2e4, 33)?;
        m.put_u32(0x40000, 0x7fff_ffff)?;
        m.put_u32(0x40004, u32::MAX)?;
        m.put_f32(RECORDS + 31 * 64, 31.)?;
        m.put_f32(RECORDS + 32 * 64, f32::NAN)?;
        m.put_f32(RECORDS + 33 * 64, 33.)?;
        let rows = candidates(&m, OBJECT)?;
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].ordinal, rows[0].rows[0][0]), (31, 31.));
        assert_eq!((rows[1].ordinal, rows[1].rows[0][0]), (33, 33.));
        m.put_u64(OBJECT + 0x2d8, 0)?;
        assert!(candidates(&m, OBJECT).is_err());
        Ok(())
    }

    #[test]
    fn zero_count_skips_source_and_overflow_is_rejected() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(candidates(&m, OBJECT)?.is_empty());
        assert!(candidates(&m, usize::MAX - 0x228).is_err());
        m.put_u32(OBJECT + 0x228, u32::MAX)?;
        m.put_u8(OBJECT + 0x335, 0x10)?;
        m.put_u64(OBJECT + 0x298, u64::MAX - 46)?;
        assert!(candidates(&m, OBJECT).is_err());
        Ok(())
    }
}
