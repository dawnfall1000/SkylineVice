//! Differential CPU oracle for independently decoded triangle soups in the same frame.
//! Distances are geometric; opacity and masks are outside this oracle.
use std::collections::{BTreeMap, BTreeSet};

pub type Pos = [f32; 3];
type Vec3 = [f64; 3];

#[derive(Clone, Copy, Debug)]
pub struct Triangle {
    pub p: [Pos; 3],
    /// Real provenance when decoded, not traversal order. None means unknown.
    pub id: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
    pub t_min: f64,
    pub t_max: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub t: f64,
    pub ordinal: usize,
    pub primitive_id: Option<u64>,
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn mul(a: Vec3, s: f64) -> Vec3 {
    a.map(|x| x * s)
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Returns all closest ties, rather than inventing an ID mismatch for coincident faces.
pub fn cast(soup: &[Triangle], ray: Ray, tie: f64) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut best = ray.t_max;
    for (ordinal, tri) in soup.iter().enumerate() {
        let [a, b, c] = tri.p.map(|p| p.map(f64::from));
        let (e1, e2) = (sub(b, a), sub(c, a));
        let h = cross(ray.direction, e2);
        let det = dot(e1, h);
        if det == 0.0 {
            continue;
        }
        let s = sub(ray.origin, a);
        let u = dot(s, h) / det;
        let q = cross(s, e1);
        let v = dot(ray.direction, q) / det;
        let t = dot(e2, q) / det;
        if !(u >= 0.0
            && v >= 0.0
            && u + v <= 1.0
            && t >= ray.t_min
            && t <= ray.t_max
            && t <= best + tie)
        {
            continue;
        }
        best = best.min(t);
        hits.push(Hit {
            t,
            ordinal,
            primitive_id: tri.id,
        });
    }
    hits.retain(|h| h.t <= best + tie);
    hits.sort_by(|a, b| a.t.total_cmp(&b.t).then(a.ordinal.cmp(&b.ordinal)));
    hits
}

#[derive(Debug, Default, PartialEq)]
pub struct Summary {
    pub triangles: [usize; 2],
    pub bit_matched_triangles: usize,
    pub a_only_hits: usize,
    pub b_only_hits: usize,
    pub both_miss: usize,
    pub both_hit: usize,
    pub distance_outside_tolerance: usize,
    pub max_hit_delta: f64,
    pub id_agreement: usize,
    pub id_disagreement: usize,
    pub id_unknown: usize,
    pub id_pairs: BTreeMap<(u64, u64), usize>,
}
fn bits(t: &Triangle) -> [[u32; 3]; 3] {
    let mut x = t.p.map(|p| p.map(f32::to_bits));
    x.sort_unstable();
    x
}

pub fn compare(
    a: &[Triangle],
    b: &[Triangle],
    rays: impl IntoIterator<Item = Ray>,
    tolerance: f64,
) -> Summary {
    let mut stats = Summary {
        triangles: [a.len(), b.len()],
        ..Summary::default()
    };
    let mut exact = BTreeMap::new();
    for t in a {
        *exact.entry(bits(t)).or_insert(0usize) += 1;
    }
    for t in b {
        if let Some(n) = exact.get_mut(&bits(t)) {
            if *n > 0 {
                *n -= 1;
                stats.bit_matched_triangles += 1;
            }
        }
    }
    for r in rays {
        let x = cast(a, r, tolerance);
        let y = cast(b, r, tolerance);
        match (x.first(), y.first()) {
            (None, None) => stats.both_miss += 1,
            (Some(_), None) => stats.a_only_hits += 1,
            (None, Some(_)) => stats.b_only_hits += 1,
            (Some(x0), Some(y0)) => {
                let d = (x0.t - y0.t).abs();
                stats.both_hit += 1;
                stats.distance_outside_tolerance += usize::from(d > tolerance);
                stats.max_hit_delta = stats.max_hit_delta.max(d);
                let (xi, yi): (BTreeSet<_>, BTreeSet<_>) = (
                    x.iter().filter_map(|h| h.primitive_id).collect(),
                    y.iter().filter_map(|h| h.primitive_id).collect(),
                );
                if xi.is_empty() || yi.is_empty() {
                    stats.id_unknown += 1;
                } else if !xi.is_disjoint(&yi) {
                    stats.id_agreement += 1;
                } else {
                    stats.id_disagreement += 1;
                }
                if xi.len() == 1
                    && yi.len() == 1
                    && x.iter().all(|h| h.primitive_id.is_some())
                    && y.iter().all(|h| h.primitive_id.is_some())
                {
                    if let (Some(a), Some(b)) = (xi.first(), yi.first()) {
                        *stats.id_pairs.entry((*a, *b)).or_default() += 1;
                    }
                }
            }
        }
    }
    stats
}

/// Bidirectional sampled surface coverage; a two-sided probe centered on each
/// interior barycentric sample tests for any target surface within `radius`.
/// Reports counts, not continuous area coverage or a Hausdorff bound.
#[derive(Debug, Default, PartialEq)]
pub struct Coverage {
    pub tested: usize,
    pub covered: usize,
    pub max_covered_separation: f64,
    pub skipped_degenerate_triangles: usize,
}

pub fn coverage(source: &[Triangle], target: &[Triangle], radius: f64) -> Option<Coverage> {
    if !(radius > 0.0 && radius.is_finite()) {
        return None;
    }
    let mut result = Coverage::default();
    for triangle in source {
        let [a, b, c] = triangle.p.map(|p| p.map(f64::from));
        let normal = cross(sub(b, a), sub(c, a));
        let len = dot(normal, normal).sqrt();
        if len == 0.0 || !len.is_finite() {
            result.skipped_degenerate_triangles += 1;
            continue;
        }
        let n = mul(normal, 1.0 / len);
        for [u, v] in [[1.0 / 3.0, 1.0 / 3.0], [0.2, 0.2], [0.6, 0.2], [0.2, 0.6]] {
            result.tested += 1;
            let p = add(a, add(mul(sub(b, a), u), mul(sub(c, a), v)));
            let distance = [n, mul(n, -1.0)]
                .into_iter()
                .filter_map(|direction| {
                    cast(
                        target,
                        Ray {
                            origin: p,
                            direction,
                            t_min: 0.0,
                            t_max: radius,
                        },
                        0.0,
                    )
                    .first()
                    .map(|h| h.t)
                })
                .min_by(f64::total_cmp);
            if let Some(d) = distance {
                result.covered += 1;
                result.max_covered_separation = result.max_covered_separation.max(d);
            }
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tri(id: u64, z: f32, dx: f32) -> Triangle {
        Triangle {
            id: Some(id),
            p: [[dx, 0.0, z], [dx + 1.0, 0.0, z], [dx, 1.0, z]],
        }
    }
    #[test]
    fn reports_proxy_difference_without_treating_it_as_failure() {
        let a = [tri(1, 0., 0.), tri(2, 0., 2.)];
        let b = [tri(11, 0.25, 0.)];
        let rays = [0.1, 2.1, 4.1].map(|x| Ray {
            origin: [x, 0.1, 1.0],
            direction: [0., 0., -1.],
            t_min: 0.,
            t_max: 5.,
        });
        let s = compare(&a, &b, rays, 1.0e-5);
        assert_eq!(
            (
                s.a_only_hits,
                s.both_miss,
                s.both_hit,
                s.distance_outside_tolerance,
                s.max_hit_delta
            ),
            (1, 1, 1, 1, 0.25)
        );
        assert_eq!(s.id_pairs.get(&(1, 11)), Some(&1));
        let l = coverage(&a, &b, 0.3).unwrap();
        let r = coverage(&b, &a, 0.3).unwrap();
        assert_eq!((l.covered, l.tested, r.covered, r.tested), (4, 8, 4, 4));
    }
    #[test]
    fn preserves_duplicate_ties_and_bit_multiplicity() {
        let mut b = tri(2, 0., 0.);
        b.p.swap(0, 1);
        let ray = Ray {
            origin: [0.1, 0.1, 1.0],
            direction: [0., 0., -1.],
            t_min: 0.,
            t_max: 5.,
        };
        let s = compare(&[tri(1, 0., 0.), tri(2, 0., 0.)], &[b], [ray], 0.);
        assert_eq!(
            (s.bit_matched_triangles, s.id_agreement, s.id_pairs.len()),
            (1, 1, 0)
        );
    }
}
