//! Candidate model ranges before alternate callbacks and material setup.
//! Preserve the member index even when several entries share one drawable.
use super::*;
use crate::native_geometry::depth_lists::{AlternateSpan, alternate_spans};

#[derive(Debug)]
pub(super) struct Batch {
    item: usize,
    member: Option<(u32, usize)>,
    drawable: usize,
    lane: u8,
    packed: u16,
    view: u32,
    mask: u32,
    flags: u8,
    transform: Option<[u8; 128]>,
    models: Vec<(u16, Vec<AlternateSpan>)>,
}

impl Batch {
    fn select(
        m: &dyn TitleMemory,
        item: usize,
        member: Option<(u32, usize)>,
        drawable: usize,
        lane: u8,
        packed: u16,
        view: u32,
        selector: u32,
    ) -> Result<Option<Self>> {
        if drawable == 0 || lane >= 4 {
            return Ok(None);
        }
        drawable
            .checked_add(0x90)
            .context("alternate drawable overflow")?;
        let list = m.u64_at(drawable + 0x50 + 8 * usize::from(lane))? as usize;
        if list == 0 {
            return Ok(None);
        }
        let mask = m.u32_at(drawable + 0x80 + 4 * usize::from(lane))?;
        let flags = m.u8_at(item + 0x5d)?;
        let mut batch = Self {
            item,
            member,
            drawable,
            lane,
            packed,
            view,
            mask,
            flags,
            transform: None,
            models: Vec::new(),
        };
        // 00316860 and 00309B60 both require the two mask intersections.
        let common = view & mask;
        if common >= 0x100 && common & 0xff != 0 {
            if let Some(selected) = caster_models::packed_models(m, list, packed)? {
                for (index, model) in selected {
                    batch
                        .models
                        .push((u16::from(index), alternate_spans(m, model, selector)?));
                }
            } else {
                // 00309B60 walks the original lane in ascending order.
                let count = m.u16_at(list.checked_add(8).context("alternate list overflow")?)?;
                if count != 0 {
                    let array = m.u64_at(list)? as usize;
                    ensure!(
                        array != 0 && array.checked_add(8 * usize::from(count)).is_some(),
                        "alternate model array {array:x} count={count}"
                    );
                    for index in 0..count {
                        let model = m.u64_at(array + 8 * usize::from(index))? as usize;
                        if model != 0 {
                            batch
                                .models
                                .push((index, alternate_spans(m, model, selector)?));
                        }
                    }
                }
            }
        }
        Ok(Some(batch))
    }
}

impl std::fmt::Display for Batch {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            out,
            "item={:x} member={:x?} drawable={:x} lane={} packed={:x} view={:x}/{:x} flags={:x} models={:x?}",
            self.item,
            self.member,
            self.drawable,
            self.lane,
            self.packed,
            self.view,
            self.mask,
            self.flags,
            self.models
        )?;
        if let Some(pair) = &self.transform {
            let translation = |start: usize| -> [f32; 3] {
                std::array::from_fn(|i| {
                    let at = start + i * 4;
                    f32::from_le_bytes(pair[at..at + 4].try_into().unwrap())
                })
            };
            write!(
                out,
                " transform_xyz={:?}/{:?}",
                translation(48),
                translation(112)
            )?;
        }
        Ok(())
    }
}

pub(super) fn candidates(
    m: &dyn TitleMemory,
    obj: usize,
    view: u32,
    selector: u32,
    methods: &[PendingChild],
    camera: usize,
    tls: usize,
) -> Result<Vec<Batch>> {
    let view = caster_view::selected(m, obj, view)?;
    let mut batches = Vec::new();
    for child in methods {
        for draw in &child.draws {
            let mut add = |drawable, member| -> Result<()> {
                if let Some(mut batch) = Batch::select(
                    m,
                    child.item,
                    member,
                    drawable,
                    draw.lane,
                    draw.packed,
                    view,
                    selector,
                )? {
                    batch.transform = Some(
                        crate::native_geometry::depth_lists::depth_transform::alternate_child_pair(
                            m, camera, obj, tls, child.item,
                        )?,
                    );
                    batches.push(batch);
                }
                Ok(())
            };
            match &draw.models {
                ChildModels::PositiveRoot { .. } => add(draw.drawable, None)?,
                ChildModels::Indexed(models) => {
                    for model in models {
                        add(model.drawable, Some((model.member as u32, draw.owner)))?;
                    }
                }
            }
        }
        // 037496D1 uses FFFF after the member predicate and matrix callback.
        // This is the pre-callback list only. A candidate is never a receipt.
        if let (Some(route), Some(caster_members::Selection::Ordinary { members })) =
            (&child.route, &child.selection)
            && route.predicate == Some(0x07d1b230)
        {
            for &member in members {
                if let Some(mut batch) = Batch::select(
                    m,
                    child.item,
                    Some(member),
                    route.drawable,
                    route.lane,
                    u16::MAX,
                    view,
                    selector,
                )? {
                    // 0033078F preserves the incoming pair for the sentinel.
                    // Only the ordinary callback reads the member's +58h pair.
                    if batch.flags & 8 == 0 || m.u32_at(member.1 + 0x38)? != u32::MAX {
                        batch.transform = Some(
                            crate::native_geometry::depth_lists::depth_transform::ordinary_member_pair(
                                m, camera, member.1,
                            )?,
                        );
                    }
                    batches.push(batch);
                }
            }
        }
    }
    Ok(batches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn packed_and_full_dispatch_preserve_their_own_order() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(0x20050, 0x30000)?;
        m.put_u32(0x20080, 0x201)?;
        m.put_u64(0x30000, 0x40000)?;
        m.write(0x30008, &3u16.to_le_bytes())?;
        for (i, model) in [(0, 0x50000usize), (2, 0x60000)] {
            m.put_u64(0x40000 + 8 * i, model as u64)?;
            m.write(model + 0x36, &2u16.to_le_bytes())?;
        }
        let read = |packed, view| Batch::select(&m, 0x10000, None, 0x20000, 0, packed, view, 3);
        let all = read(0xffff, 0x201)?.unwrap();
        assert_eq!(all.models.iter().map(|p| p.0).collect::<Vec<_>>(), [0, 2]);
        let packed = read(2 | (2 << 6), 0x201)?.unwrap();
        assert_eq!(
            packed.models.iter().map(|p| p.0).collect::<Vec<_>>(),
            [2, 0, 2]
        );
        assert_eq!(packed.models[0].1[0].model, 0x60000);
        for view in [0x101, 0x202] {
            assert!(read(0xffff, view)?.unwrap().models.is_empty());
        }
        Ok(())
    }
}
