//! RT scene layer admission at 00193475..001934CF and 0019366B.
//! Counters belong to this selection pass. Guest memory remains unchanged.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const LAYER_BITS: usize = 35;
const MASK: u64 = (1 << LAYER_BITS) - 1;

struct Layer {
    current: u32,
    additions: u32,
    limit: u32,
}

pub(super) struct Layers(Vec<Layer>);

impl Layers {
    pub(super) fn read(m: &dyn TitleMemory, scene: usize) -> Result<Self> {
        ensure!(scene != 0, "null RT scene");
        scene
            .checked_add(0x10f)
            .context("RT scene layer count overflow")?;
        let count = (m.u32_at(scene + 0x10c)? as usize).min(LAYER_BITS);
        if count == 0 {
            return Ok(Self(Vec::new()));
        }
        let array = |offset: usize| -> Result<usize> {
            let base = usize::try_from(m.u64_at(scene + offset)?)?;
            ensure!(base != 0, "null RT layer array at scene+{offset:#x}");
            base.checked_add(count * 4 - 1)
                .context("RT layer array overflow")?;
            Ok(base)
        };
        let current = array(0x38)?;
        let additions = array(0x58)?;
        let limits = array(0x88)?;
        let mut layers = Vec::with_capacity(count);
        for i in 0..count {
            layers.push(Layer {
                current: m.u32_at(current + i * 4)?,
                additions: m.u32_at(additions + i * 4)?,
                limit: m.u32_at(limits + i * 4)?,
            });
        }
        Ok(Self(layers))
    }

    pub(super) fn admit(&mut self, requested: u64) -> u64 {
        let mut admitted = requested & MASK;
        for (i, layer) in self.0.iter_mut().enumerate() {
            let bit = 1u64 << i;
            if admitted & bit == 0 {
                continue;
            }
            if layer.current < layer.limit {
                layer.current = layer.current.wrapping_add(1);
                layer.additions = layer.additions.wrapping_add(1);
            } else {
                admitted &= !bit;
            }
        }
        admitted
    }

    pub(super) fn available(&self) -> Vec<u32> {
        self.0
            .iter()
            .map(|layer| layer.limit.saturating_sub(layer.current))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SCENE: usize = 0x10000;
    const CURRENT: usize = 0x20000;
    const ADDITIONS: usize = 0x30000;
    const LIMITS: usize = 0x40000;

    fn fixture(rows: &[[u32; 3]]) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(SCENE + 0x10c, rows.len() as u32)?;
        m.put_u64(SCENE + 0x38, CURRENT as u64)?;
        m.put_u64(SCENE + 0x58, ADDITIONS as u64)?;
        m.put_u64(SCENE + 0x88, LIMITS as u64)?;
        for (i, &[current, additions, limit]) in rows.iter().enumerate() {
            m.put_u32(CURRENT + 4 * i, current)?;
            m.put_u32(ADDITIONS + 4 * i, additions)?;
            m.put_u32(LIMITS + 4 * i, limit)?;
        }
        Ok(m)
    }

    #[test]
    fn zero_layers_need_no_tables() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(SCENE + 0x10c, 0)?;
        let mut layers = Layers::read(&m, SCENE)?;
        assert!(layers.available().is_empty());
        assert_eq!(layers.admit(u64::MAX), MASK);
        Ok(())
    }

    #[test]
    fn only_selected_layers_consume_local_capacity() -> Result<()> {
        let m = fixture(&[[2, u32::MAX, 3], [4, 7, 3], [0, 0, 2]])?;
        let mut layers = Layers::read(&m, SCENE)?;
        assert_eq!(layers.available(), [1, 0, 2]);
        let outside = 1 << 34;
        assert_eq!(layers.admit(outside | 3), outside | 1);
        assert_eq!(layers.0[0].additions, 0);
        assert_eq!(layers.0[1].additions, 7);
        assert_eq!(layers.available(), [0, 0, 2]);
        assert_eq!(layers.admit(7), 4);
        assert_eq!(layers.available(), [0, 0, 1]);
        assert_eq!(m.u32_at(CURRENT)?, 2);
        assert_eq!(m.u32_at(ADDITIONS)?, u32::MAX);
        Ok(())
    }

    #[test]
    fn last_representable_layer_is_admitted_once() -> Result<()> {
        let mut m = fixture(&[[0, 0, 1]; LAYER_BITS])?;
        m.put_u32(SCENE + 0x10c, u32::MAX)?;
        let mut layers = Layers::read(&m, SCENE)?;
        assert_eq!(layers.available().len(), LAYER_BITS);
        assert_eq!(layers.admit(3 << 34), 1 << 34);
        assert_eq!(layers.admit(3 << 34), 0);
        Ok(())
    }

    #[test]
    fn invalid_array_spans_fail_before_dereference() -> Result<()> {
        let mut m = fixture(&[[0, 0, 1]])?;
        m.put_u64(SCENE + 0x58, u64::MAX - 1)?;
        assert!(Layers::read(&m, SCENE).is_err());
        m.put_u64(SCENE + 0x58, 0)?;
        assert!(Layers::read(&m, SCENE).is_err());
        assert!(Layers::read(&m, usize::MAX).is_err());
        Ok(())
    }
}
