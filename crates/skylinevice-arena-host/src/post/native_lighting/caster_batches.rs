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
    /// 0032B052 special member route (037B0A20 / inlined 037B1660).
    Special(Special),
    /// A stock route that has no native owner yet.
    Pending(String),
}

/// One special item: vt+120h predicate, then 00330780, then its draws.
#[derive(Debug)]
pub(crate) struct Special {
    pub(crate) item: usize,
    pub(crate) method: usize,
    /// 07D15DC0 installed directly (F1), else 07D1B230.
    pub(crate) direct: bool,
    /// 00330780 bit-1 publish: `(item+88h, item+90h)`. None when the bit-3
    /// sentinel returns first or the pointer is null.
    pub(crate) publish: Option<(usize, u32)>,
    /// Kind in 21..28 / 48 / 84 / 85 (`v124`): ctx+74268 stays untouched.
    pub(crate) keep_view: bool,
    pub(crate) draws: Vec<SpecialDraw>,
}

/// One 003324B0 call of the special route, in stock order.
#[derive(Debug)]
pub(crate) struct SpecialDraw {
    /// 037B1660 entry; None for the single 037B0A20 call.
    pub(crate) entry: Option<super::caster_members::Entry>,
    /// The `a19` instance count: item+90h or entry+12.
    pub(crate) count: u32,
    pub(crate) arm: SpecialArm,
}

/// The 003324B0 / 00309B60 arm a special call takes.
#[derive(Debug)]
pub(crate) enum SpecialArm {
    /// Lane above 3, null lane list (003324DA) or `!bit3 && v29 && input == 64`.
    Empty(&'static str),
    /// 00309B60 with `v22` (TLS-3399 / TLS-3444 == 5): sub_329180 / sub_329690.
    Refused(String),
    /// sub_32ACB0 (`v29`) or the 00309B60 model walk: DrawModelGeometryRanges
    /// for every selected model with `count` instances.
    Draw { callee: &'static str, batch: Batch },
}

/// The 0638B780 call parameters the walk needs (desc +0, +Ch, +18h).
#[derive(Clone, Copy, Debug)]
pub(super) struct Call {
    pub(super) view: u32,
    pub(super) input: u32,
    pub(super) job: u32,
    pub(super) selector: u32,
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
            special: None,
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
    call: Call,
    methods: &[PendingChild],
    camera: usize,
    tls: usize,
) -> Result<Vec<Step>> {
    let selector = call.selector;
    let view = caster_view::selected(m, obj, call.view)?;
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
            (Some(caster_members::Selection::Special { instances }), method, _)
                if child.special.is_none() =>
            {
                if method == Some(0x03890e20) {
                    // The third body 0032AF00 compares against; same shape, not mapped.
                    sv_core::startup_guard_log::observe_once(
                        "alternate special 03890E20",
                        child.item as u64,
                        || {
                            format!(
                                "item={:x} obj={obj:x} kind={} input={} view={:x} instances={instances} index=0 03890E20 unmapped",
                                child.item, call.job, call.input, call.view
                            )
                        },
                    );
                    batches.push(Step::Pending(format!(
                        "item={:x} 03890E20 unmapped instances={instances}",
                        child.item
                    )));
                } else {
                    batches.push(Step::Pending(format!(
                        "item={:x} 0032B052 special member method {method:x?} unmapped instances={instances}",
                        child.item
                    )));
                }
            }
            (_, _, _) if child.special.as_ref().is_some_and(|s| s.unmapped.is_some()) => {
                let reason = child.special.as_ref().and_then(|s| s.unmapped.clone()).unwrap();
                sv_core::startup_guard_log::observe_once(
                    "alternate special bias",
                    child.item as u64,
                    || reason.clone(),
                );
                batches.push(Step::Pending(reason));
            }
            (_, Some(method), _) if method != 0x037492a0 && child.special.is_none() => {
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
            (Some(caster_members::Selection::Special { .. }), _, Some(route)) => {
                let special = child.special.as_ref().context("special route without method")?;
                match special_step(m, obj, call, view, child.item, special.method, route, camera, tls) {
                    Ok(step) => batches.push(step),
                    Err(error) => batches.push(Step::Pending(format!(
                        "item={:x} special member {:x} {error:#}",
                        child.item, special.method
                    ))),
                }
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

/// 0032B052 with a nonzero +90h, after the predicate route was chosen.
#[allow(clippy::too_many_arguments)]
fn special_step(
    m: &dyn TitleMemory,
    obj: usize,
    call: Call,
    view: u32,
    item: usize,
    method: usize,
    route: &MemberRoute,
    camera: usize,
    tls: usize,
) -> Result<Step> {
    let flags = m.u8_at(item + 0x5d)?;
    let instances = m.u32_at(item + 0x90)?;
    let bit3 = flags & 8 != 0;
    // 00330780: the bit-3 sentinel on member 0 returns before the publish.
    let sentinel = if bit3 {
        let list = m.u64_at(item + 0x70)? as usize;
        ensure!(list != 0, "special sentinel needs the member list at {item:x}");
        let member = m.u64_at(list + 8)? as usize;
        ensure!(member != 0, "special sentinel needs member 0 at {item:x}");
        m.u32_at(member + 0x38)? == u32::MAX
    } else {
        false
    };
    let records = m.u64_at(item + 0x88)? as usize;
    let publish = (!sentinel && instances != 0 && records != 0).then_some((records, instances));
    // 003324B0: v29 reads desc+Ch (the input) and TLS-E8h.
    let v29 = call.input & 0x60 != 0 && m.u64_at(tls - 0xe8)? != 0;
    // 00309B60:822.
    let v22 = m.u8_at(tls - 3399)? != 0 || m.u32_at(tls - 3444)? == 5;
    let kind = call.job;
    let keep_view = kind.wrapping_sub(21) < 8 || matches!(kind, 48 | 84 | 85);
    // 0033078F keeps 0032AF00's incoming pair for the special route.
    let pair = depth_transform::alternate_parent_pair_planes(m, camera, obj, tls)?;
    let arm = |drawable: usize, lane: u8| -> Result<SpecialArm> {
        let Some(batch) =
            Batch::select(m, item, None, drawable, lane, u16::MAX, view, call.selector)?
        else {
            return Ok(SpecialArm::Empty("003324DA lane or null list"));
        };
        Ok(if !bit3 && v29 && call.input == 64 {
            SpecialArm::Empty("003324B0 v29 input 64")
        } else if v29 {
            SpecialArm::Draw { callee: "sub_32ACB0 DrawInstancedDrawableModels", batch: batch.with_pair(pair) }
        } else if v22 {
            SpecialArm::Refused(format!(
                "item={item:x} 00309B60 v22 arm {} unmapped",
                if bit3 { "sub_329180" } else { "sub_329690" }
            ))
        } else {
            SpecialArm::Draw { callee: "00309B60 DrawModelGeometryRanges", batch: batch.with_pair(pair) }
        })
    };
    let mut draws = Vec::new();
    let mut entries = 0;
    if method == 0x037b0a20 {
        draws.push(SpecialDraw { entry: None, count: instances, arm: arm(route.drawable, route.lane)? });
    } else {
        let list = caster_members::entries(m, item)?;
        entries = list.len();
        // 037B1660 reads TLS-144h / TLS-3F8h and C58F290 per entry.
        let scope = m.global(0x0c58_f290)
            + 8 * 1708 * (usize::from(m.u8_at(tls - 324)?) + usize::from(m.u8_at(tls - 1016)?));
        let filtered = m.u8_at(scope + 8 * 1707 + 4)? == 1;
        let flags = m.u16_at(obj + 0xb06)?;
        let recheck = flags & 0x100 == 0 && list.len() >= 2;
        let forced = u8::from(flags & 0x40 != 0);
        let primary = m.u8_at(item + 0x3c)? == 1;
        for entry in list {
            let (mut drawable, mut lane) = (route.drawable, route.lane);
            // 037B1660.c:540..620. Candidates reset for every entry.
            if recheck && !(entry.filter == forced && entry.recheck != 1) {
                let tertiary =
                    if primary { caster_resident::resident(m, item, 0x28, 0x38)? } else { 0 };
                if tertiary != route.drawable {
                    let secondary =
                        if primary { caster_resident::resident(m, item, 0x20, 0x34)? } else { 0 };
                    let mut chosen = tertiary;
                    if route.lane == 0 {
                        chosen = route.drawable;
                    }
                    if route.drawable != secondary {
                        chosen = secondary;
                    }
                    if chosen != 0 {
                        drawable = chosen;
                        lane = u8::from(route.lane == 0 && route.drawable == secondary);
                    }
                }
            }
            // The C58F290 pass scope skips an entry whose view byte differs.
            if filtered && m.u64_at(scope + 8 * 1700)? != u64::from(entry.view) {
                continue;
            }
            draws.push(SpecialDraw { entry: Some(entry), count: entry.count, arm: arm(drawable, lane)? });
        }
    }
    let step = Special {
        item,
        method,
        direct: route.predicate == Some(0x07d15dc0),
        publish,
        keep_view,
        draws,
    };
    sv_core::startup_guard_log::observe_once("alternate special member", item as u64, || {
        format!(
            "item={item:x} method={method:x} instances={instances} entries={entries} predicate={:x?} drawable={:x} lane={} state={} biased={} bit3={bit3} v22={v22} v29={v29} input={} view={view:x} publish={publish:x?} draws=[{}]",
            route.predicate,
            route.drawable,
            route.lane,
            route.initial.state,
            route.biased,
            call.input,
            step.draws.iter().map(SpecialDraw::describe).collect::<Vec<_>>().join(", ")
        )
    });
    Ok(Step::Special(step))
}

impl SpecialDraw {
    fn describe(&self) -> String {
        let arm = match &self.arm {
            SpecialArm::Empty(why) => format!("empty {why}"),
            SpecialArm::Refused(why) => format!("refused {why}"),
            SpecialArm::Draw { callee, batch } => format!("{callee} {batch}"),
        };
        format!("count={} entry={:x?} {arm}", self.count, self.entry)
    }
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
            Self::Special(special) => write!(
                out,
                "special item={:x} method={:x} draws=[{}]",
                special.item,
                special.method,
                special.draws.iter().map(SpecialDraw::describe).collect::<Vec<_>>().join(", ")
            ),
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
            special: None,
        }
    }

    const CALL: Call = Call { view: 0x201, input: 1, job: 25, selector: 3 };

    #[test]
    fn member_steps_keep_predicate_calls_and_name_unmapped_routes() -> Result<()> {
        let m = FakeMemory::default();
        let members = vec![(0, 0x30000), (2, 0x30000)];
        let run = |child: PendingChild| candidates(&m, 0x50000, CALL, &[child], 0x60000, 0x90000);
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
        let steps = run(member_child(caster_members::Selection::Special { instances: 4 }, None))?;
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

    const OBJ: usize = 0xa0000;
    const CAMERA: usize = 0x60000;
    const TLS: usize = 0x90000;
    const ITEM: usize = 0x10000;
    const ENTRIES: usize = 0x70000;

    /// Drawables 0x20000, 0x21000 and 0x22000 share one lane-0/1 list with
    /// one model; the parent keeps raw matrices (+374h bit 7).
    fn special_memory() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for drawable in [0x20000, 0x21000, 0x22000] {
            for lane in 0..2 {
                m.put_u64(drawable + 0x50 + 8 * lane, 0x30000)?;
                m.put_u32(drawable + 0x80 + 4 * lane, 0x201)?;
            }
        }
        m.put_u64(0x30000, 0x40000)?;
        m.write(0x30008, &1u16.to_le_bytes())?;
        m.put_u64(0x40000, 0x50000)?;
        m.write(0x50036, &2u16.to_le_bytes())?;
        m.put_u8(OBJ + 0x374, 0x80)?;
        for (offset, x) in [(0x40, 2.), (0x80, 3.)] {
            m.put_f32(OBJ + offset, x)?;
            m.put_f32(OBJ + offset + 0x14, 1.)?;
            m.put_f32(OBJ + offset + 0x28, 1.)?;
        }
        m.put_u8(ITEM + 0x5d, 2)?;
        m.put_u32(ITEM + 0x90, 3)?;
        m.put_u64(ITEM + 0x88, 0x80000)?;
        Ok(m)
    }

    fn special_child(method: usize, drawable: usize, lane: u8) -> PendingChild {
        let mut child = member_child(
            caster_members::Selection::Special { instances: 3 },
            Some(0x07d15dc0),
        );
        child.member_method = Some(method);
        child.special = Some(super::super::Special { method, instances: 3, unmapped: None });
        let route = child.route.as_mut().unwrap();
        route.drawable = drawable;
        route.lane = lane;
        child
    }

    fn special(steps: Vec<Step>) -> Special {
        match <[Step; 1]>::try_from(steps) {
            Ok([Step::Special(special)]) => special,
            Ok([other]) => panic!("expected a special step, got {other}"),
            Err(steps) => panic!("expected one step, got {}", steps.len()),
        }
    }

    fn put_entries(m: &mut FakeMemory, entries: &[(u64, u8, u32, u8, u8)]) -> Result<()> {
        m.put_u32(ITEM + 0x18c, entries.len() as u32)?;
        m.put_u64(ITEM + 0x190, ENTRIES as u64)?;
        for (i, &(records, view, count, filter, recheck)) in entries.iter().enumerate() {
            let at = ENTRIES + 24 * i;
            m.put_u64(at, records)?;
            m.put_u8(at + 8, view)?;
            m.put_u32(at + 12, count)?;
            m.put_u8(at + 16, filter)?;
            m.put_u8(at + 17, recheck)?;
        }
        Ok(())
    }

    fn drawn(draw: &SpecialDraw) -> &Batch {
        match &draw.arm {
            SpecialArm::Draw { batch, .. } => batch,
            other => panic!("expected a draw, got {other:?}"),
        }
    }

    #[test]
    fn special_037b0a20_is_one_instanced_draw_with_the_incoming_pair() -> Result<()> {
        let m = special_memory()?;
        let child = special_child(0x037b0a20, 0x20000, 0);
        let step = special(candidates(&m, OBJ, CALL, &[child], CAMERA, TLS)?);
        assert_eq!((step.item, step.method, step.direct), (ITEM, 0x037b0a20, true));
        assert_eq!(step.publish, Some((0x80000, 3)));
        assert!(step.keep_view, "job 25 is in the v124 kind set");
        let [draw] = step.draws.as_slice() else { panic!("one 003324B0 call") };
        assert_eq!((draw.entry, draw.count), (None, 3));
        assert!(matches!(draw.arm, SpecialArm::Draw { callee, .. } if callee.starts_with("00309B60")));
        let batch = drawn(draw);
        let incoming = depth_transform::alternate_parent_pair_planes(&m, CAMERA, OBJ, TLS)?;
        assert_eq!(batch.pair.unwrap().relative, incoming.relative, "no member+58h pair");
        let bits = |planes: [[f32; 4]; 4]| planes.map(|row| row.map(f32::to_bits));
        assert_eq!(bits(batch.pair.unwrap().planes), bits(incoming.planes));
        let request = batch.draw().unwrap().unwrap();
        assert_eq!((request.item, request.drawable), (ITEM, 0x20000));
        assert!(!request.spans.is_empty());
        assert!(request.special.is_none(), "the consumer attaches the instance count");
        Ok(())
    }

    #[test]
    fn special_037b1660_draws_each_entry_with_its_count_and_buffer() -> Result<()> {
        let mut m = special_memory()?;
        put_entries(&mut m, &[(0x81000, 4, 2, 0, 0), (0, 5, 7, 0, 0), (0x82000, 6, 9, 0, 0)])?;
        let child = || special_child(0x037b1660, 0x20000, 0);
        let step = special(candidates(&m, OBJ, CALL, &[child()], CAMERA, TLS)?);
        assert_eq!(
            step.draws.iter().map(|d| (d.count, d.entry.unwrap().records)).collect::<Vec<_>>(),
            [(2, 0x81000), (7, 0), (9, 0x82000)]
        );
        assert!(step.draws.iter().all(|d| drawn(d).drawable == 0x20000));
        // The C58F290 pass scope keeps only the entry with the matching view byte.
        let scope = m.g(0x0c58_f290);
        m.put_u8(scope + 8 * 1707 + 4, 1)?;
        m.put_u64(scope + 8 * 1700, 5)?;
        let step = special(candidates(&m, OBJ, CALL, &[child()], CAMERA, TLS)?);
        assert_eq!(step.draws.iter().map(|d| d.count).collect::<Vec<_>>(), [7]);
        // No entries: predicate and 00330780 still run, nothing is drawn.
        m.put_u32(ITEM + 0x18c, 0)?;
        let step = special(candidates(&m, OBJ, CALL, &[child()], CAMERA, TLS)?);
        assert!(step.draws.is_empty() && step.publish.is_some());
        Ok(())
    }

    #[test]
    fn special_037b1660_rechooses_resident_drawables_per_entry() -> Result<()> {
        let mut m = special_memory()?;
        let (owner, words) = (0xc0000, 0xd0000);
        m.put_u64(m.g(0x0e55_65a8), owner as u64)?;
        m.put_u64(owner + 0x68, words as u64)?;
        m.put_u32(words, 0b110)?;
        m.put_u8(ITEM + 0x3c, 1)?;
        m.put_u64(ITEM + 0x28, 0x21000)?;
        m.put_u32(ITEM + 0x38, 1006)?;
        m.put_u64(ITEM + 0x20, 0x20000)?;
        m.put_u32(ITEM + 0x34, 503)?;
        // Entry 0 rechecks (+16 differs from B06h bit 6), entry 1 keeps the choice.
        put_entries(&mut m, &[(0, 0, 1, 1, 0), (0, 0, 1, 0, 0)])?;
        let run = |m: &FakeMemory| -> Result<Special> {
            Ok(special(candidates(
                m,
                OBJ,
                CALL,
                &[special_child(0x037b1660, 0x20000, 1)],
                CAMERA,
                TLS,
            )?))
        };
        // Current equals the secondary and the lane is nonzero: the tertiary, lane 0.
        let step = run(&m)?;
        assert_eq!(
            step.draws.iter().map(|d| (drawn(d).drawable, drawn(d).lane)).collect::<Vec<_>>(),
            [(0x21000, 0), (0x20000, 1)]
        );
        // A different resident secondary wins with lane 0.
        m.put_u64(ITEM + 0x20, 0x22000)?;
        let step = run(&m)?;
        assert_eq!((drawn(&step.draws[0]).drawable, drawn(&step.draws[0]).lane), (0x22000, 0));
        // B06h bit 8 disables the recheck.
        m.write(OBJ + 0xb06, &0x100u16.to_le_bytes())?;
        let step = run(&m)?;
        assert_eq!((drawn(&step.draws[0]).drawable, drawn(&step.draws[0]).lane), (0x20000, 1));
        Ok(())
    }

    #[test]
    fn special_arms_name_unmapped_callees_and_the_sentinel() -> Result<()> {
        let mut m = special_memory()?;
        let run = |m: &FakeMemory, lane| -> Result<Special> {
            Ok(special(candidates(
                m,
                OBJ,
                CALL,
                &[special_child(0x037b0a20, 0x20000, lane)],
                CAMERA,
                TLS,
            )?))
        };
        m.put_u32(TLS - 3444, 5)?;
        let step = run(&m, 0)?;
        assert!(matches!(&step.draws[0].arm, SpecialArm::Refused(r) if r.contains("sub_329690")));
        // Bit 3 with the member-0 sentinel: no publish, the sub_329180 form.
        m.put_u8(ITEM + 0x5d, 0xa)?;
        m.put_u64(ITEM + 0x70, 0xb0000)?;
        m.put_u64(0xb0008, 0xb1000)?;
        m.put_u32(0xb1038, u32::MAX)?;
        let step = run(&m, 0)?;
        assert_eq!(step.publish, None);
        assert!(matches!(&step.draws[0].arm, SpecialArm::Refused(r) if r.contains("sub_329180")));
        // A lane above 3 is the 003324DA early out.
        m.put_u32(TLS - 3444, 0)?;
        let step = run(&m, 4)?;
        assert!(matches!(step.draws[0].arm, SpecialArm::Empty(_)));
        Ok(())
    }

    #[test]
    fn special_refusals_are_named_pending_entries() -> Result<()> {
        let m = special_memory()?;
        let mut third = special_child(0x03890e20, 0x20000, 0);
        third.special = None;
        let steps = candidates(&m, OBJ, CALL, &[third], CAMERA, TLS)?;
        assert!(matches!(steps.as_slice(), [Step::Pending(r)] if r.contains("03890E20 unmapped")));
        let mut kind = special_child(0x037b0a20, 0x20000, 0);
        kind.route = None;
        kind.special.as_mut().unwrap().unmapped =
            Some("item=10000 kind 21 special bias threshold sub_330650 unmapped".into());
        let steps = candidates(&m, OBJ, CALL, &[kind], CAMERA, TLS)?;
        assert!(matches!(steps.as_slice(), [Step::Pending(r)] if r.contains("sub_330650")));
        // No resident drawable: stock returns before the predicate.
        let mut none = special_child(0x037b0a20, 0, 0);
        none.route.as_mut().unwrap().predicate = None;
        assert!(candidates(&m, OBJ, CALL, &[none], CAMERA, TLS)?.is_empty());
        Ok(())
    }
}
