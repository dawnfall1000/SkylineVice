//! Initial instance selection in UpdateRetailRtSceneInstances (063F6350).
//! Preserve the merged queue ordinal through filtering and repeated objects.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};

const GEOMETRY_ROTATION_EPOCH: u32 = 0x0E63_9FB4;
const LARGE_THRESHOLD: u32 = 0x0BDC_A9C0;
const INSTANCE_COUNT: u32 = 0x0BDB_7AEC;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Item {
    pub(crate) object: usize,
    pub(crate) kind: u8,
    pub(crate) field_28: usize,
    pub(crate) ordinal: u32,
    pub(crate) flags: u64,
    pub(crate) token: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ModelSelection {
    pub(crate) lod: u8,
    pub(crate) owner: usize,
    pub(crate) model: usize,
    pub(crate) scene: usize,
    pub(crate) key: usize,
}

fn address(base: usize, offset: usize, width: usize) -> Result<usize> {
    ensure!(base != 0, "null RT queue base at +{offset:#x}");
    let start = base
        .checked_add(offset)
        .context("RT queue address overflow")?;
    start
        .checked_add(width - 1)
        .context("RT queue read overflow")?;
    Ok(start)
}

pub(crate) fn selected(mem: &dyn TitleMemory, record: usize) -> Result<Vec<Item>> {
    let first = mem.u32_at(address(record, 0xac, 4)?)?;
    let second = mem.u32_at(address(record, 0x9c, 4)?)?;
    let total = first
        .checked_add(second)
        .context("RT queue count overflow")?;
    let mut items = Vec::new();
    if total == 0 {
        return Ok(items);
    }
    let epoch = mem.u32_at(mem.global(GEOMETRY_ROTATION_EPOCH))?;
    for (field, ordinals) in [(0xb0, 0..first), (0xa0, first..total)] {
        if ordinals.is_empty() {
            continue;
        }
        let array = mem.u64_at(address(record, field, 8)?)? as usize;
        for (index, ordinal) in ordinals.enumerate() {
            let offset = index.checked_mul(24).context("RT queue stride overflow")?;
            let entry = address(array, offset, 8)?;
            let object = mem.u64_at(entry)? as usize;
            if object == 0 {
                // Stock breaks out of the combined loop, even in the first array.
                return Ok(items);
            }
            if mem.u32_at(address(object, 0x10, 4)?)? != epoch
                || mem.u32_at(address(object, 0xc0, 4)?)? == u32::MAX
            {
                continue;
            }
            let kind = mem.u8_at(address(object, 0x138, 1)?)?;
            if kind <= 16
                && (73_730u32 & (1 << kind)) != 0
                && mem.u8_at(address(object, 2822, 1)?)? & 8 == 0
            {
                continue;
            }
            let field_28 = mem.u64_at(address(object, 0x28, 8)?)? as usize;
            items.push(Item {
                object,
                kind,
                field_28,
                ordinal,
                flags: mem.u64_at(address(entry, 8, 8)?)?,
                token: mem.u64_at(address(entry, 16, 8)?)?,
            });
        }
    }
    Ok(items)
}

/// 063F6350, lines 1856–1918. The alternate scene changes the destination,
/// while the original scene still controls the object-key threshold.
pub(crate) fn model_selection(
    mem: &dyn TitleMemory,
    record: usize,
    item: &Item,
) -> Result<Option<ModelSelection>> {
    ensure!(
        matches!(item.kind, 0 | 21),
        "unsupported RT model kind {}",
        item.kind
    );
    let object = item.object;
    let owner = mem.u64_at(address(object, 344, 8)?)? as usize;
    if owner == 0 {
        return Ok(None);
    }
    let model_offset = if item.kind == 0 && mem.u8_at(address(object, 2752, 1)?)? & 0xa == 0xa {
        2296
    } else {
        544
    };
    let model = address(object, model_offset, 1)?;
    let use_model_lod = item.kind == 0
        || (mem.u64_at(address(object, 584, 8)?)? != 0
            && mem.u32_at(address(object, 592, 4)?)? != 0
            && mem.u32_at(address(object, 596, 4)?)? != u32::MAX);
    let alternate = mem.u64_at(address(record, 224, 8)?)? as usize;
    let scene = if item.flags & 0x8000 != 0 && alternate != 0 {
        alternate
    } else {
        record
    };
    let mut lod = ((item.flags >> 3) & 7) as u8;
    if use_model_lod {
        lod = lod.max(mem.u32_at(address(model, 204, 4)?)? as u8);
    }
    let use_object_key = if lod == 4 {
        true
    } else {
        let threshold = if mem.u8_at(mem.global(LARGE_THRESHOLD))? != 0 {
            1024
        } else {
            384
        };
        mem.u8_at(address(record, 236, 1)?)? == 1
            && mem.u32_at(mem.global(INSTANCE_COUNT))? >= threshold
    };
    let key = if use_object_key {
        object
    } else {
        if mem.u32_at(address(model, 4, 4)?)? == 0 {
            return Ok(None);
        }
        let base = mem.u64_at(address(model, 8, 8)?)? as usize;
        base.checked_add(2 * usize::from(lod))
            .context("RT model key overflow")?
    };
    Ok(Some(ModelSelection {
        lod,
        owner,
        model,
        scene,
        key,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const RECORD: usize = 0x10000;
    const A: usize = 0x20000;
    const B: usize = 0x30000;
    const OBJECT: usize = 0x40000;

    fn queues(first: &[usize], second: &[usize]) -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.global(GEOMETRY_ROTATION_EPOCH), 7)?;
        for (field, base, entries) in [(0xac, A, first), (0x9c, B, second)] {
            mem.put_u32(RECORD + field, entries.len() as u32)?;
            mem.put_u64(RECORD + field + 4, base as u64)?;
            for (index, &object) in entries.iter().enumerate() {
                mem.put_u64(base + index * 24, object as u64)?;
                if object != 0 {
                    mem.put_u32(object + 0x10, 7)?;
                    mem.put_u64(object + 0x28, (object + 0x800) as u64)?;
                }
            }
        }
        Ok(mem)
    }

    #[test]
    fn merged_order_keeps_duplicates_and_source_ordinals() -> Result<()> {
        let stale = OBJECT + 0x1000;
        let invalid = OBJECT + 0x2000;
        let other = OBJECT + 0x3000;
        let mut mem = queues(&[OBJECT, stale, invalid], &[other, OBJECT])?;
        mem.put_u64(A + 8, 0x8000_0000_0000_0100)?;
        mem.put_u64(B + 24 + 16, 0x1234_5678_9abc_def0)?;
        mem.put_u32(stale + 0x10, 6)?;
        mem.put_u32(invalid + 0xc0, u32::MAX)?;
        let items = selected(&mem, RECORD)?;
        let order: Vec<_> = items.iter().map(|i| (i.object, i.ordinal)).collect();
        assert_eq!(order, [(OBJECT, 0), (other, 3), (OBJECT, 4)]);
        assert_eq!(items[1].field_28, other + 0x800);
        assert_eq!(items[0].flags, 0x8000_0000_0000_0100);
        assert_eq!(items[2].token, 0x1234_5678_9abc_def0);
        Ok(())
    }

    #[test]
    fn null_stops_both_arrays_before_reading_second_pointer() -> Result<()> {
        let mut mem = queues(&[OBJECT, 0, OBJECT], &[OBJECT])?;
        mem.put_u64(RECORD + 0xa0, u64::MAX)?;
        assert_eq!(selected(&mem, RECORD)?.len(), 1);
        Ok(())
    }

    #[test]
    fn only_kinds_one_thirteen_and_sixteen_require_flag_eight() -> Result<()> {
        let mut mem = queues(&[], &[OBJECT])?;
        for kind in 0..=u8::MAX {
            mem.put_u8(OBJECT + 0x138, kind)?;
            mem.put_u8(OBJECT + 2822, 0xf7)?;
            assert_eq!(
                selected(&mem, RECORD)?.is_empty(),
                matches!(kind, 1 | 13 | 16)
            );
            mem.put_u8(OBJECT + 2822, 8)?;
            assert_eq!(selected(&mem, RECORD)?[0].kind, kind);
        }
        Ok(())
    }

    #[test]
    fn missing_array_or_overflow_is_not_an_empty_queue() -> Result<()> {
        let mut mem = queues(&[], &[OBJECT])?;
        for pointer in [0, u64::MAX] {
            mem.put_u64(RECORD + 0xa0, pointer)?;
            assert!(selected(&mem, RECORD).is_err());
        }
        Ok(())
    }

    #[test]
    fn kind_zero_selects_inline_model_and_alternate_scene_independently() -> Result<()> {
        let mut mem = queues(&[OBJECT], &[])?;
        mem.put_u64(A + 8, 0x8000 | (2 << 3))?;
        mem.put_u64(OBJECT + 344, 0x50000)?;
        mem.put_u8(OBJECT + 2752, 0x8a)?;
        let model = OBJECT + 2296;
        mem.put_u32(model + 204, 0xffff_ff03)?;
        mem.put_u32(model + 4, 1)?;
        mem.put_u64(model + 8, 0x60000)?;
        let item = selected(&mem, RECORD)?[0];
        let choose = |mem: &FakeMemory| model_selection(mem, RECORD, &item);
        assert_eq!(
            choose(&mem)?,
            Some(ModelSelection {
                lod: 3,
                owner: 0x50000,
                model,
                scene: RECORD,
                key: 0x60006,
            })
        );
        mem.put_u64(RECORD + 224, 0x70000)?;
        mem.put_u32(model + 204, 1)?;
        let choice = choose(&mem)?.unwrap();
        assert_eq!(
            (choice.lod, choice.scene, choice.key),
            (2, 0x70000, 0x60004)
        );
        mem.put_u8(OBJECT + 2752, 0x08)?;
        mem.put_u32(OBJECT + 544 + 204, 4)?;
        let choice = choose(&mem)?.unwrap();
        assert_eq!((choice.model, choice.key), (OBJECT + 544, OBJECT));
        Ok(())
    }

    #[test]
    fn kind_twenty_one_requires_all_three_fields_for_model_lod() -> Result<()> {
        let mut mem = queues(&[], &[OBJECT])?;
        mem.put_u8(OBJECT + 0x138, 21)?;
        mem.put_u64(OBJECT + 344, 0x50000)?;
        mem.put_u8(OBJECT + 2752, 0x0a)?;
        mem.put_u64(RECORD + 224, 0x70000)?;
        let model = OBJECT + 544;
        mem.put_u32(model + 204, 4)?;
        mem.put_u32(model + 4, 1)?;
        mem.put_u64(model + 8, 0x60000)?;
        let item = selected(&mem, RECORD)?[0];
        for (ptr, count, index, expected) in [
            (0, 1, 0, 0),
            (1, 0, 0, 0),
            (1, 1, u32::MAX, 0),
            (1, 1, 0, 4),
        ] {
            mem.put_u64(OBJECT + 584, ptr)?;
            mem.put_u32(OBJECT + 592, count)?;
            mem.put_u32(OBJECT + 596, index)?;
            let choice = model_selection(&mem, RECORD, &item)?.unwrap();
            assert_eq!(
                (choice.model, choice.scene, choice.lod),
                (model, RECORD, expected)
            );
        }
        Ok(())
    }

    #[test]
    fn original_scene_controls_both_thresholds_and_stock_skips() -> Result<()> {
        let mut mem = queues(&[OBJECT], &[])?;
        mem.put_u64(A + 8, 0x8000)?;
        mem.put_u64(RECORD + 224, 0x70000)?;
        let item = selected(&mem, RECORD)?[0];
        assert!(model_selection(&mem, RECORD, &Item { kind: 1, ..item }).is_err());
        assert_eq!(model_selection(&mem, RECORD, &item)?, None);
        mem.put_u64(OBJECT + 344, 0x50000)?;
        for (large, threshold) in [(0, 384), (1, 1024)] {
            mem.put_u8(mem.global(LARGE_THRESHOLD), large)?;
            mem.put_u8(RECORD + 236, 1)?;
            mem.put_u32(mem.global(INSTANCE_COUNT), threshold - 1)?;
            assert_eq!(model_selection(&mem, RECORD, &item)?, None);
            mem.put_u32(mem.global(INSTANCE_COUNT), threshold)?;
            assert_eq!(model_selection(&mem, RECORD, &item)?.unwrap().key, OBJECT);
            mem.put_u8(RECORD + 236, 2)?;
            assert_eq!(model_selection(&mem, RECORD, &item)?, None);
        }
        Ok(())
    }
}
