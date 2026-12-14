//! Candidate model ranges before alternate callbacks and material setup.
//! Preserve the member index even when several entries share one drawable.
use super::*;
use crate::native_geometry::depth_lists::{AlternateSpan, alternate_spans, caster_alternate};
use crate::native_geometry::depth_lists::depth_transform;

/// One stock call in 0638B780 order.
#[derive(Debug)]
pub(crate) enum Step {
    /// 07D14890 -> 07D12840 -> 003324B0 with the child pair.
    Child(Batch),
    /// 037492A0 member call: 07D1B230 (or, when `direct`, 07D15DC0) runs first, even when 003324B0
    /// then selects nothing (lane above 3 or a null list).
    Member { item: usize, member: (u32, usize), direct: bool, batch: Option<Batch> },
    /// A stock route that has no native owner yet.
    Pending(String),
}

#[derive(Debug)]
pub(crate) struct Batch {
    item: usize,
    member: Option<(u32, usize)>,
    drawable: usize,
    lane: u8,
    packed: u16,
    view: u32,
    mask: u32,
    flags: u8,
    pair: Option<depth_transform::AlternatePair>,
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
            pair: None,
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

    fn with_pair(mut self, pair: depth_transform::AlternatePair) -> Self {
        self.pair = Some(pair);
        self
    }

    /// The native 003324B0 request, or the reason it cannot be issued.
    pub(crate) fn draw(&self) -> std::result::Result<Option<caster_alternate::Draw>, String> {
        let spans: Vec<_> = self.models.iter().flat_map(|(_, s)| s.iter().cloned()).collect();
        if spans.is_empty() {
            return Ok(None);
        }
        // 0033078F keeps the incoming pair for the flag 8 / member+38h sentinel.
        let Some(pair) = self.pair else {
            return Err(format!("incoming 0032AF00 pair for sentinel member {self}"));
        };
        Ok(Some(caster_alternate::Draw {
            item: self.item,
            drawable: self.drawable,
            view: self.view,
            pair,
            spans,
        }))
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
        if let Some(pair) = self.pair.as_ref().map(|p| &p.relative) {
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

/// `camera` is [TLS-20h], the 002EB080 camera for both the pair and planes.
pub(super) fn candidates(
    m: &dyn TitleMemory,
    obj: usize,
    view: u32,
    selector: u32,
    methods: &[PendingChild],
    camera: usize,
    tls: usize,
) -> Result<Vec<Step>> {
    let view = caster_view::selected(m, obj, view)?;
    let mut batches = Vec::new();
    for child in methods {
        let known = matches!(child.gate, 0x07d12110 | 0x07d151e0)
            && matches!(child.draw, 0x07d14890 | 0x0032af00);
        if !known {
            batches.push(Step::Pending(format!(
                "item={:x} gate={:x} draw={:x} unmapped",
                child.item, child.gate, child.draw
            )));
            continue;
        }
        for draw in &child.draws {
            let mut add = |drawable, member| -> Result<()> {
                if let Some(batch) = Batch::select(
                    m,
                    child.item,
                    member,
                    drawable,
                    draw.lane,
                    draw.packed,
                    view,
                    selector,
                )? {
                    let pair =
                        depth_transform::alternate_child_pair_planes(m, camera, obj, tls, child.item)?;
                    batches.push(Step::Child(batch.with_pair(pair)));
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
        if child.extra_pending {
            batches.push(Step::Pending(format!(
                "item={:x} 07D14E24 third child call unmapped",
                child.item
            )));
        }
        if child.draw != 0x0032af00 {
            continue;
        }
        match (&child.selection, child.member_method, &child.route) {
            (Some(caster_members::Selection::Special { count }), ..) => {
                batches.push(Step::Pending(format!(
                    "item={:x} 0032B052 special member route count={count}",
                    child.item
                )));
            }
            (_, Some(method), _) if method != 0x037492a0 => {
                batches.push(Step::Pending(format!(
                    "item={:x} member method {method:x} unmapped",
                    child.item
                )));
            }
            // 037494xx: no resident drawable or a lane above 127 returns zero
            // before the predicate.
            (_, _, Some(route)) if route.predicate.is_none() => {}
            (_, _, Some(route)) if !matches!(route.predicate, Some(0x07d1b230 | 0x07d15dc0)) => {
                batches.push(Step::Pending(format!(
                    "item={:x} member predicate {:x?} unmapped",
                    child.item, route.predicate
                )));
            }
            (Some(caster_members::Selection::Ordinary { members }), _, Some(route)) => {
                // 037496D1 uses FFFF after the member predicate and matrix callback.
                for &member in members {
                    let batch = Batch::select(
                        m,
                        child.item,
                        Some(member),
                        route.drawable,
                        route.lane,
                        u16::MAX,
                        view,
                        selector,
                    )?;
                    // 0033078F preserves the incoming pair for the sentinel.
                    // Only the ordinary callback reads the member's +58h pair.
                    let batch = match batch {
                        Some(batch)
                            if batch.flags & 8 == 0 || m.u32_at(member.1 + 0x38)? != u32::MAX =>
                        {
                            Some(batch.with_pair(depth_transform::ordinary_member_pair_planes(
                                m, camera, member.1,
                            )?))
                        }
                        other => other,
                    };
                    let direct = route.predicate == Some(0x07d15dc0);
                    batches.push(Step::Member { item: child.item, member, direct, batch });
                }
            }
            _ => batches.push(Step::Pending(format!(
                "item={:x} member route missing selection={:?} route={:?}",
                child.item, child.selection, child.route
            ))),
        }
    }
    Ok(batches)
}

impl std::fmt::Display for Step {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Child(batch) => write!(out, "child {batch}"),
            Self::Member { member, batch: Some(batch), .. } => {
                write!(out, "member {member:x?} {batch}")
            }
            Self::Member { item, member, batch: None, .. } => {
                write!(out, "member item={item:x} {member:x?} no range")
            }
            Self::Pending(reason) => write!(out, "pending {reason}"),
        }
    }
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

    fn member_child(selection: caster_members::Selection, predicate: Option<usize>) -> PendingChild {
        let initial = caster_resident::Choice { drawable: 0x20000, state: 3, lane: 0 };
        PendingChild {
            item: 0x10000,
            route: Some(MemberRoute {
                initial,
                biased: false,
                drawable: 0x20000,
                lane: 0,
                predicate,
            }),
            gate: 0x07d151e0,
            draw: 0x0032af00,
            draws: Vec::new(),
            extra_pending: false,
            selection: Some(selection),
            member_method: Some(0x037492a0),
            ptr18: None,
            ptr60: None,
            ptr70: None,
        }
    }

    #[test]
    fn member_steps_keep_predicate_calls_and_name_unmapped_routes() -> Result<()> {
        let m = FakeMemory::default();
        let members = vec![(0, 0x30000), (2, 0x30000)];
        let run = |child: PendingChild| candidates(&m, 0x50000, 0x201, 3, &[child], 0x60000, 0x90000);
        let ordinary = || caster_members::Selection::Ordinary { members: members.clone() };
        // A null lane list still runs 07D1B230 for every member.
        let steps = run(member_child(ordinary(), Some(0x07d1b230)))?;
        assert_eq!(steps.len(), 2);
        for (step, expected) in steps.iter().zip(&members) {
            assert!(matches!(step, Step::Member { item: 0x10000, member, batch: None, .. } if member == expected));
        }
        assert!(run(member_child(ordinary(), None))?.is_empty());
        // 07D15DC0 installed directly is accepted and flagged.
        let steps = run(member_child(ordinary(), Some(0x07d15dc0)))?;
        assert_eq!(steps.len(), 2);
        assert!(steps.iter().all(|s| matches!(s, Step::Member { direct: true, .. })));
        let steps = run(member_child(ordinary(), Some(0x1234)))?;
        assert!(matches!(steps.as_slice(), [Step::Pending(_)]));
        let steps = run(member_child(caster_members::Selection::Special { count: 4 }, None))?;
        assert!(matches!(steps.as_slice(), [Step::Pending(reason)] if reason.contains("0032B052")));
        let mut unknown = member_child(ordinary(), Some(0x07d1b230));
        unknown.gate = 0x1234;
        let steps = run(unknown)?;
        assert!(matches!(steps.as_slice(), [Step::Pending(reason)] if reason.contains("unmapped")));
        Ok(())
    }

    #[test]
    fn sentinel_member_without_pair_is_named_pending() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(0x20050, 0x30000)?;
        m.put_u32(0x20080, 0x201)?;
        m.put_u64(0x30000, 0x40000)?;
        m.write(0x30008, &1u16.to_le_bytes())?;
        m.put_u64(0x40000, 0x50000)?;
        m.write(0x50036, &2u16.to_le_bytes())?;
        let batch = Batch::select(&m, 0x10000, Some((0, 0x70000)), 0x20000, 0, 0xffff, 0x201, 1)?
            .unwrap();
        assert!(batch.draw().unwrap_err().contains("sentinel"));
        let pair = depth_transform::AlternatePair {
            relative: [7; 128],
            planes: [[1.; 4]; 4],
            raw: [[[0.; 4]; 4]; 2],
        };
        let draw = batch.with_pair(pair).draw().unwrap().unwrap();
        assert_eq!(
            (draw.item, draw.drawable, draw.view, draw.pair.relative),
            (0x10000, 0x20000, 0x201, [7; 128])
        );
        assert_eq!(draw.spans.len(), 1);
        Ok(())
    }
}
