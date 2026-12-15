//! RecordBloomPass (0629EFB0) in RenderFrameWithTemporalReconstruction.
//! The caller selects W. Each level reads W or the preceding sampled wrapper,
//! even when the previous writer used a different storage view.

use anyhow::{Result, ensure};
use std::num::NonZeroUsize;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BloomRow {
    /// 038463DA, ESI=1. Only the first level is requested.
    Row80,
    /// 03847848, ESI=0. All eight levels are requested.
    Row86,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BloomRoute {
    Compute,
    Graphics,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct BloomStep {
    pub level: u8,
    pub variation: u32,
    pub route: BloomRoute,
    pub source: NonZeroUsize,
    /// Write through +0x50+8*i for compute or +0x10+8*i for graphics.
    pub output: NonZeroUsize,
    /// +0x10+8*i. The recorder must resolve output and sampled to the same
    /// backing, generation and subresource before publishing this level.
    pub sampled: NonZeroUsize,
}

pub(crate) fn plan(
    row: BloomRow,
    selected_w: usize,
    wrappers: &[usize; 8],
    companions: &[usize; 8],
) -> Result<Vec<BloomStep>> {
    let (levels, first_variation) = match row {
        BloomRow::Row80 => (1, 0),
        BloomRow::Row86 => (8, 3),
    };
    let mut missing = Vec::new();
    if selected_w == 0 {
        missing.push("selected W".to_owned());
    }
    for (i, &wrapper) in wrappers[..levels].iter().enumerate() {
        if wrapper == 0 {
            missing.push(format!("level {i} sampled wrapper +{:#x}", 0x10 + 8 * i));
        }
    }
    ensure!(missing.is_empty(), "0629EFB0 {row:?} missing {}", missing.join(", "));

    let mut steps = Vec::with_capacity(levels);
    let mut source = NonZeroUsize::new(selected_w).expect("checked W");
    // The first null companion transfers control to the graphics loop for
    // the entire remaining suffix. Later companions cannot restart compute.
    let mut compute = true;
    for i in 0..levels {
        let sampled = NonZeroUsize::new(wrappers[i]).expect("checked sampled wrapper");
        let (route, output) = match (compute, NonZeroUsize::new(companions[i])) {
            (true, Some(storage)) => (BloomRoute::Compute, storage),
            _ => {
                compute = false;
                (BloomRoute::Graphics, sampled)
            }
        };
        let variation = match (i, route) {
            (0, _) => first_variation,
            (1, BloomRoute::Compute) => 2,
            _ => 0,
        };
        steps.push(BloomStep { level: i as u8, variation, route, source, output, sampled });
        source = sampled;
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row80_only_requires_level_zero() {
        let mut wrappers = [0; 8];
        wrappers[0] = 100;
        for (companion, route, output) in [
            (0, BloomRoute::Graphics, 100),
            (200, BloomRoute::Compute, 200),
        ] {
            let steps = plan(BloomRow::Row80, 42, &wrappers, &[companion; 8]).unwrap();
            assert_eq!(steps.len(), 1);
            let step = steps[0];
            assert_eq!((step.level, step.variation, step.route), (0, 0, route));
            assert_eq!((step.source.get(), step.output.get(), step.sampled.get()), (42, output, 100));
        }
    }

    #[test]
    fn row86_every_compute_prefix_feeds_the_sampled_view_forward() {
        let wrappers = std::array::from_fn(|i| 100 + i);
        for prefix in 0..=8 {
            let mut companions = std::array::from_fn(|i| 200 + i);
            if prefix < 8 {
                companions[prefix] = 0;
            }
            let steps = plan(BloomRow::Row86, 42, &wrappers, &companions).unwrap();
            assert_eq!(steps.len(), 8);
            for (i, step) in steps.iter().enumerate() {
                let compute = i < prefix;
                assert_eq!(step.level as usize, i);
                assert_eq!(step.route == BloomRoute::Compute, compute);
                assert_eq!(step.variation, [3, if prefix >= 2 { 2 } else { 0 }, 0, 0, 0, 0, 0, 0][i]);
                assert_eq!(step.source.get(), if i == 0 { 42 } else { wrappers[i - 1] });
                assert_eq!(step.output.get(), if compute { companions[i] } else { wrappers[i] });
                assert_eq!(step.sampled.get(), wrappers[i]);
            }
        }
    }

    #[test]
    fn missing_w_and_sampled_views_are_reported_together_even_for_compute() {
        let mut wrappers = [100; 8];
        wrappers[0] = 0;
        wrappers[7] = 0;
        let error = plan(BloomRow::Row86, 0, &wrappers, &[200; 8]).unwrap_err().to_string();
        for missing in ["selected W", "level 0", "level 7"] {
            assert!(error.contains(missing), "{error}");
        }
    }
}
