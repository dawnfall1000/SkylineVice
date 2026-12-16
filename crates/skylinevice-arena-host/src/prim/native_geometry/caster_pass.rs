//! 063460C5/06346C76 enter 002E0F30 with the override selected by
//! 011E66E0 and bound at 011F1A40. Source materials still filter the view.
use super::{
    TitleMemory,
    caster_items::{field, ptr},
    depth_item::Item,
    depth_models::{Span, tail_count},
};
use anyhow::{Context, Result, ensure};

fn skinned_model(m: &dyn TitleMemory, model: usize) -> Result<bool> {
    Ok(u16::from_le_bytes(field(m, model, 0x14)?) != 0
        || field::<1>(m, model, 0x35)?[0] & 1 != 0)
}

// 06345C18..CB6 excludes skinned lanes from input 32. The first
// model in list zero advertises the capability, even for later lanes.
pub(super) fn skinned_lane(
    m: &dyn TitleMemory,
    proxy: usize,
    drawable: usize,
    lane: u32,
) -> Result<bool> {
    let vt = ptr(m, proxy, 0)?;
    let method = ptr(m, vt, 0xe8)?;
    if method != m.global(0x01914620)
        && (method == m.global(0x11550)
            || m.u8_at(vt.checked_sub(0x11).context("proxy type")?)? & 1 == 0)
    {
        return Ok(false);
    }
    let first = ptr(m, drawable, 0x50)?;
    if first == 0 || lane > 3 {
        return Ok(false);
    }
    let model = ptr(m, ptr(m, first, 0)?, 0)?;
    if model == 0 || field::<1>(m, model, 0x31)?[0] & 1 == 0 {
        return Ok(false);
    }
    let list = ptr(m, drawable, 0x50 + 8 * lane as usize)?;
    if list == 0 {
        return Ok(false);
    }
    let count = u16::from_le_bytes(field(m, list, 8)?);
    for i in 0..usize::from(count) {
        let item = ptr(m, ptr(m, list, 0)?, 8 * i)?;
        if item != 0 && skinned_model(m, item)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 06343501..063436AD, embedded A38C768 proxy. The lane here determines
/// which of inputs 32 and 64 continues. The draw keeps its original flags.
pub(super) fn embedded_lane(
    m: &dyn TitleMemory,
    obj: usize,
    drawable: usize,
    flags: u8,
    input: u32,
) -> Result<bool> {
    if !matches!(input, 32 | 64) {
        return Ok(true);
    }
    let mode = field::<1>(m, obj, 0x331)?[0];
    if mode & 2 != 0 {
        return Ok(true);
    }
    let word = u16::from_le_bytes(field(m, obj, 0x374)?);
    if (mode & 1 != 0 && word & 0x10 == 0) || field::<1>(m, obj, 0x122)?[0] == 5 {
        return Ok(true);
    }
    let lane_zero = mode & 8 != 0
        || word & 0x200 != 0
        || (word & 0x840 == 0x840 && field::<1>(m, obj, 0x1cd)?[0] != 1)
        || field::<0x80>(m, obj, 0x218)? != [0; 0x80]
        || (word & 0x800 != 0 && field::<0x80>(m, obj, 0x298)? != [0; 0x80])
        || word & 0x400 != 0
        || {
            let linked = ptr(m, obj, 0x148)?;
            linked != 0 && field::<1>(m, linked, 0x40)?[0] & 8 != 0
        };
    let lane = if lane_zero { 0 } else { (flags & 31).trailing_zeros() };
    Ok(skinned_lane(m, obj, drawable, lane)? == (input == 64))
}

/// The caller supplies the mask-filtered, reverse-order pass spans.
pub(super) fn select(
    m: &dyn TitleMemory,
    proxy: usize,
    drawable: usize,
    pass: usize,
    view: u32,
    selector: u32,
    spans: &[Span],
) -> Result<Vec<Item>> {
    select_models(m, proxy, drawable, pass, view, selector, spans, false)
}

/// 0031FA89 calls 002D7A50 with R9=1 for the carried input-64 override.
pub(super) fn select_carried(
    m: &dyn TitleMemory,
    proxy: usize,
    drawable: usize,
    pass: usize,
    view: u32,
    selector: u32,
    spans: &[Span],
) -> Result<Vec<Item>> {
    select_models(m, proxy, drawable, pass, view, selector, spans, true)
}

fn select_models(
    m: &dyn TitleMemory,
    proxy: usize,
    drawable: usize,
    pass: usize,
    view: u32,
    selector: u32,
    spans: &[Span],
    skinned_only: bool,
) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    if !(1..=6).contains(&selector) {
        return Ok(items);
    }
    for span in spans {
        let model = span.model;
        ensure!(
            model != 0 && model.checked_add(0x38).is_some(),
            "invalid caster model {model:#x}"
        );
        let total = span.end;
        ensure!(span.start == 0, "expected whole caster model span");
        // 002D7D97..7DBA and 002D8700 exclude ordinary geometry on this route.
        if skinned_only && !skinned_model(m, model)? {
            continue;
        }
        let selected = match selector {
            1 | 2 | 5 => {
                let split = total
                    .checked_sub(tail_count(m, model)?)
                    .context("caster tail exceeds geometry count")?;
                if selector == 1 {
                    0..split
                } else {
                    split..total
                }
            }
            _ => 0..total,
        };
        if selected.is_empty() {
            continue;
        }
        let mapping = if view == u32::MAX {
            None
        } else {
            let group = ptr(m, drawable, 0x10)?;
            Some((ptr(m, model, 0x20)?, ptr(m, group, 0x10)?))
        };
        for index in selected {
            let i = usize::from(index);
            if let Some((indices, materials)) = mapping {
                let slot = u16::from_le_bytes(field(m, indices, 2 * i)?);
                let material = ptr(m, materials, 8 * usize::from(slot))?;
                let common = view & u32::from_le_bytes(field(m, material, 0x3c)?);
                if common < 0x100 || common & 0xff == 0 {
                    continue;
                }
            }
            let source_geometry = ptr(m, ptr(m, model, 8)?, 8 * i)?;
            ensure!(
                pass != 0 && source_geometry != 0,
                "missing caster override or geometry at model {model:#x} index {index}"
            );
            items.push(Item {
                proxy,
                drawable,
                model,
                material: pass,
                source_geometry,
                source_index: index,
                output_index: u32::from(index),
            });
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const DRAW: usize = 0x10000;
    const PASS: usize = 0x20000;
    const MODEL: usize = 0x30000;

    const OBJ: usize = 0x50000;

    fn lane_one_skinned() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(OBJ, m.g(0x0a38c768) as u64)?;
        m.put_u64(m.g(0x0a38c768) + 0xe8, m.g(0x01914620) as u64)?;
        m.put_u64(DRAW + 0x50, 0x70000)?;
        m.put_u64(0x70000, 0x70100)?;
        m.write(0x70008, &1u16.to_le_bytes())?;
        m.put_u64(0x70100, MODEL as u64)?;
        m.put_u8(MODEL + 0x31, 1)?;
        m.put_u64(DRAW + 0x58, 0x71000)?;
        m.put_u64(0x71000, 0x71100)?;
        m.write(0x71008, &1u16.to_le_bytes())?;
        m.put_u64(0x71100, 0x72000)?;
        m.write(0x72014, &0u16.to_le_bytes())?;
        m.put_u8(0x72035, 1)?;
        Ok(m)
    }

    #[test]
    fn override_uses_lane_zero_capability_then_requested_skin() -> Result<()> {
        let mut m = lane_one_skinned()?;
        assert!(skinned_lane(&m, OBJ, DRAW, 1)?);
        m.put_u8(MODEL + 0x31, 0)?;
        assert!(!skinned_lane(&m, OBJ, DRAW, 1)?);
        Ok(())
    }

    fn check_embedded(m: &FakeMemory, ordinary: bool, skinned: bool) -> Result<()> {
        assert_eq!(embedded_lane(m, OBJ, DRAW, 0x22, 32)?, ordinary);
        assert_eq!(embedded_lane(m, OBJ, DRAW, 0x22, 64)?, skinned);
        Ok(())
    }

    #[test]
    fn embedded_bypass_gates_leave_both_inputs_active() -> Result<()> {
        let mut m = lane_one_skinned()?;
        assert!(embedded_lane(&m, 0, 0, 0, 1)?);
        check_embedded(&m, false, true)?;
        m.put_u8(OBJ + 0x331, 2)?;
        check_embedded(&m, true, true)?;
        m.put_u8(OBJ + 0x331, 1)?;
        check_embedded(&m, true, true)?;
        m.put_u8(OBJ + 0x374, 0x10)?;
        check_embedded(&m, false, true)?;
        m.put_u8(OBJ + 0x122, 5)?;
        check_embedded(&m, true, true)?;
        Ok(())
    }

    #[test]
    fn embedded_lane_zero_flags_and_link_split_the_inputs() -> Result<()> {
        let mut m = lane_one_skinned()?;
        m.put_u8(OBJ + 0x331, 8)?;
        check_embedded(&m, true, false)?;
        m.put_u8(OBJ + 0x331, 0)?;
        for word in [0x200u16, 0x400, 0x840] {
            m.write(OBJ + 0x374, &word.to_le_bytes())?;
            check_embedded(&m, true, false)?;
        }
        m.put_u8(OBJ + 0x1cd, 1)?;
        check_embedded(&m, false, true)?;
        m.put_u64(OBJ + 0x148, 0x80000)?;
        m.put_u8(0x80040, 4)?;
        check_embedded(&m, false, true)?;
        m.put_u8(0x80040, 8)?;
        check_embedded(&m, true, false)?;
        Ok(())
    }

    #[test]
    fn embedded_byte_banks_have_distinct_enable_and_end_offsets() -> Result<()> {
        for offset in [0x218, 0x297, 0x298, 0x317, 0x318] {
            let mut m = lane_one_skinned()?;
            m.put_u8(OBJ + offset, 0x80)?;
            check_embedded(&m, offset < 0x298, offset >= 0x298)?;
            m.write(OBJ + 0x374, &0x800u16.to_le_bytes())?;
            check_embedded(&m, offset < 0x318, offset >= 0x318)?;
        }
        Ok(())
    }

    fn model(m: &mut FakeMemory, base: usize) -> Result<Span> {
        m.put_u64(base + 8, (base + 0x100) as u64)?;
        m.write(base + 0x16, &1u16.to_le_bytes())?;
        for i in 0..3 {
            let geometry = base + 0x200 + i * 0x80;
            m.put_u64(base + 0x100 + i * 8, geometry as u64)?;
            m.put_u32(geometry + 0x30, 0x80)?;
        }
        Ok(Span {
            model: base,
            start: 0,
            end: 3,
            mode: 0,
        })
    }

    #[test]
    fn selector_keeps_model_order_and_original_geometry_indices() -> Result<()> {
        let mut m = FakeMemory::default();
        let spans = [model(&mut m, MODEL + 0x1000)?, model(&mut m, MODEL)?];
        for selector in 0..=7 {
            let indices: &[u16] = match selector {
                1 => &[0, 1],
                2 | 5 => &[2],
                3 | 4 | 6 => &[0, 1, 2],
                _ => &[],
            };
            let items = select(&m, 1, DRAW, PASS, u32::MAX, selector, &spans)?;
            let expected: Vec<_> = spans
                .iter()
                .flat_map(|s| indices.iter().map(move |&i| (s.model, i)))
                .collect();
            assert_eq!(
                items
                    .iter()
                    .map(|v| (v.model, v.source_index))
                    .collect::<Vec<_>>(),
                expected
            );
            for item in items {
                assert_eq!(item.output_index, u32::from(item.source_index));
                assert_eq!(
                    item.source_geometry,
                    item.model + 0x200 + usize::from(item.source_index) * 0x80
                );
            }
        }
        Ok(())
    }

    #[test]
    fn carried_override_keeps_both_skin_encodings_in_pass_order() -> Result<()> {
        let mut m = FakeMemory::default();
        let spans = [
            model(&mut m, MODEL + 0x2000)?,
            model(&mut m, MODEL + 0x1000)?,
            model(&mut m, MODEL)?,
        ];
        m.put_u8(MODEL + 0x2035, 1)?;
        m.put_u8(MODEL + 0x1035, 2)?;
        m.write(MODEL + 0x14, &0x100u16.to_le_bytes())?;
        let items = select_carried(&m, 1, DRAW, PASS, u32::MAX, 2, &spans)?;
        assert_eq!(
            items.iter().map(|i| (i.model, i.source_index, i.material)).collect::<Vec<_>>(),
            [(MODEL + 0x2000, 2, PASS), (MODEL, 2, PASS)]
        );
        assert_eq!(select(&m, 1, DRAW, PASS, u32::MAX, 2, &spans)?.len(), 3);
        Ok(())
    }

    #[test]
    fn carried_override_skips_invalid_geometry_of_rejected_model() -> Result<()> {
        let mut m = FakeMemory::default();
        let spans = [model(&mut m, MODEL)?];
        m.put_u64(MODEL + 8, u64::MAX)?;
        assert!(select_carried(&m, 1, DRAW, PASS, u32::MAX, 3, &spans)?.is_empty());
        m.put_u8(MODEL + 0x35, 1)?;
        assert!(select_carried(&m, 1, DRAW, PASS, u32::MAX, 3, &spans).is_err());
        Ok(())
    }

    #[test]
    fn source_mask_filters_both_halves_before_binding_override() -> Result<()> {
        let mut m = FakeMemory::default();
        let spans = [model(&mut m, MODEL)?];
        m.put_u64(DRAW + 0x10, 0x40000)?;
        m.put_u64(0x40010, 0x50000)?;
        m.put_u64(MODEL + 0x20, 0x60000)?;
        for (i, mask) in [0x202, 0x201, 0x101].into_iter().enumerate() {
            m.write(0x60000 + 2 * i, &(i as u16).to_le_bytes())?;
            let material = 0x70000 + 0x100 * i;
            m.put_u64(0x50000 + i * 8, material as u64)?;
            m.put_u32(material + 0x3c, mask)?;
        }
        let items = select(&m, 1, DRAW, PASS, 0x201, 3, &spans)?;
        assert_eq!(items.len(), 1);
        assert_eq!((items[0].material, items[0].source_index), (PASS, 1));
        Ok(())
    }

    #[test]
    fn refuses_invalid_tail_and_overflowing_pointer() -> Result<()> {
        let mut m = FakeMemory::default();
        let spans = [model(&mut m, MODEL)?];
        m.write(MODEL + 0x16, &4u16.to_le_bytes())?;
        assert!(select(&m, 1, DRAW, PASS, u32::MAX, 2, &spans).is_err());
        m.put_u64(MODEL + 8, u64::MAX)?;
        assert!(select(&m, 1, DRAW, PASS, u32::MAX, 3, &spans).is_err());
        Ok(())
    }
}
