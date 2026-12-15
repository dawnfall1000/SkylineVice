//! 002E1F30 candidate classification using 0032330D -> 002EB080 planes.
//! A local snapshot avoids mutating the shared camera or reading stale +510h.

use super::{TitleMemory, field};
use anyhow::Result;
use std::fmt::Write;

type Planes = [[f32; 4]; 4];

/// One Execute proxy invocation. Its prefix and tail spans share the same
/// transform, but the next invocation must decode again even at the same address.
pub(super) struct ProxyPlanes {
    proxy: usize,
    pub(super) shadow: bool,
    pub(super) carried: Option<usize>,
    /// Alternate ranges (A3): planes the caller derived from the pair's current
    /// matrix. The proxy-local +40h matrix is not consulted.
    pub(super) fixed: Option<Planes>,
    cached: Option<(usize, Planes)>,
}

impl ProxyPlanes {
    pub(super) fn new(proxy: usize) -> Self {
        Self {
            proxy,
            carried: None,
            fixed: None,
            cached: None,
            shadow: false,
        }
    }

    fn resolve(&mut self, mem: &dyn TitleMemory, camera: usize) -> Result<Planes> {
        if let Some(planes) = self.fixed {
            return Ok(planes);
        }
        if let Some((owner, planes)) = self.cached {
            if owner == camera {
                return Ok(planes);
            }
        }
        field(camera, 0x5c0, 64)?;
        field(self.proxy, 0x40, 64)?;
        use super::super::depth_transform;
        let planes = match self.carried {
            Some(record) => depth_transform::carried_planes(mem, camera, self.proxy, record)?,
            None => depth_transform::model_planes(mem, camera, self.proxy)?,
        };
        self.cached = Some((camera, planes));
        Ok(planes)
    }
}

#[derive(Default)]
pub(super) struct Stats {
    pub(super) models: [usize; 3],
    pub(super) indices: [usize; 3],
    null_callback: usize,
    null_bounds: usize,
    unavailable: usize,
    unknown: usize,
}

pub(super) enum Selection {
    Pass,
    Reject,
    Partial {
        base: usize,
        planes: Planes,
        shadow: Option<usize>,
    },
}

impl Stats {
    pub(super) fn describe(&self, line: &mut String) {
        let _ = write!(
            line,
            " proxy_bounds_0/1/2 models={:?} indices={:?} unfiltered_null_callback/null_bounds/unavailable/unknown={}/{}/{}/{}",
            self.models,
            self.indices,
            self.null_callback,
            self.null_bounds,
            self.unavailable,
            self.unknown,
        );
    }

    pub(super) fn model(
        &mut self,
        mem: &dyn TitleMemory,
        tls: Option<usize>,
        model: usize,
        local: &mut ProxyPlanes,
    ) -> Result<Selection> {
        let Some(tls) = tls.filter(|&t| t > 4808) else {
            self.unavailable += 1;
            return Ok(Selection::Pass);
        };
        let callback = mem.u64_at(tls - 4808)? as usize;
        if callback == 0 {
            self.null_callback += 1;
            return Ok(Selection::Pass);
        }
        if callback != mem.global(0x002e_1f30) {
            self.unknown += 1;
            return Ok(Selection::Pass);
        }
        let base = mem.u64_at(field(model, 0x18, 8)?)? as usize;
        if base == 0 {
            self.null_bounds += 1;
            return Ok(Selection::Pass);
        }
        let owner = mem.u64_at(tls - 32)? as usize;
        if owner == 0 {
            self.unavailable += 1;
            return Ok(Selection::Pass);
        }
        let planes = local.resolve(mem, owner)?;
        let shadow = local.shadow.then_some(local.proxy);
        let count = test_box(mem, shadow, &planes, corners(mem, base, 0)?)?;
        self.models[count] += 1;
        // 0031CBB3 skips this span for zero and suppresses further checks for two.
        Ok(match count {
            0 => Selection::Reject,
            1 => Selection::Partial {
                base,
                planes,
                shadow,
            },
            _ => Selection::Pass,
        })
    }
}

impl Selection {
    pub(super) fn accepts(
        &self,
        mem: &dyn TitleMemory,
        index: usize,
        stats: &mut Stats,
    ) -> Result<bool> {
        match self {
            Self::Pass => Ok(true),
            Self::Reject => Ok(false),
            Self::Partial {
                base,
                planes,
                shadow,
            } => {
                let count = test_box(mem, *shadow, planes, corners(mem, *base, index + 1)?)?;
                stats.indices[count] += 1;
                Ok(count != 0)
            }
        }
    }
}

fn test_box(
    mem: &dyn TitleMemory,
    shadow: Option<usize>,
    planes: &Planes,
    bounds: [[f32; 3]; 2],
) -> Result<usize> {
    match shadow {
        Some(proxy) => super::super::caster_bounds::classify(mem, proxy, planes, bounds),
        None => Ok(classify(planes, bounds)),
    }
}

pub(in crate::native_geometry::depth_lists) fn corners(
    mem: &dyn TitleMemory,
    base: usize,
    row: usize,
) -> Result<[[f32; 3]; 2]> {
    // Row zero is the whole model. Each geometry follows in two float4s.
    let start = field(base, row * 32, 32)?;
    let xyz = |a| -> Result<_> { Ok([mem.f32_at(a)?, mem.f32_at(a + 4)?, mem.f32_at(a + 8)?]) };
    Ok([xyz(start)?, xyz(start + 16)?])
}

pub(in crate::native_geometry::depth_lists) fn classify(
    planes: &Planes,
    corners: [[f32; 3]; 2],
) -> usize {
    let mut inside = [true; 2];
    for lane in 0..4 {
        for (side, accepted) in inside.iter_mut().enumerate() {
            let coordinate =
                |axis: usize| corners[side ^ usize::from(planes[axis][lane] < 0.0)][axis];
            let z = coordinate(2).mul_add(planes[2][lane], planes[3][lane]);
            let y = coordinate(1).mul_add(planes[1][lane], z);
            // Ordered negative comparison: NaN and signed zero do not reject.
            if coordinate(0).mul_add(planes[0][lane], y) < 0.0 {
                *accepted = false;
            }
        }
    }
    inside.into_iter().filter(|&v| v).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn sign_selection_is_independent_per_axis_and_plane() {
        let corners = [[-1.0; 3], [1.0; 3]];
        let mut planes = [[0.0; 4]; 4];
        planes[0][0] = 1.0;
        planes[0][1] = -1.0;
        planes[1][1] = 1.0;
        planes[2][2] = -1.0;
        assert_eq!(classify(&planes, corners), 1);
        planes[3] = [1.0, 2.0, 1.0, f32::NAN];
        assert_eq!(classify(&planes, corners), 2);
        planes[3][2] = -2.0;
        assert_eq!(classify(&planes, corners), 0);
    }

    #[test]
    fn missing_links_do_not_follow_plane_owner() -> Result<()> {
        let mut mem = FakeMemory::default();
        let mut stats = Stats::default();
        let mut local = ProxyPlanes::new(usize::MAX);
        let tls = 0x60000;
        let model = 0x10000;
        mem.put_u64(tls - 32, u64::MAX)?;
        assert!(matches!(
            stats.model(&mem, None, model, &mut local)?,
            Selection::Pass
        ));
        assert!(matches!(
            stats.model(&mem, Some(tls), usize::MAX, &mut local)?,
            Selection::Pass
        ));
        mem.put_u64(tls - 4808, 1)?;
        assert!(matches!(
            stats.model(&mem, Some(tls), usize::MAX, &mut local)?,
            Selection::Pass
        ));
        mem.put_u64(tls - 4808, mem.g(0x002e_1f30) as u64)?;
        assert!(matches!(
            stats.model(&mem, Some(tls), model, &mut local)?,
            Selection::Pass
        ));
        assert_eq!(
            (
                stats.unavailable,
                stats.null_callback,
                stats.unknown,
                stats.null_bounds
            ),
            (1, 1, 1, 1)
        );
        assert_eq!(stats.models, [0; 3]);
        assert!(local.cached.is_none());
        Ok(())
    }
}
