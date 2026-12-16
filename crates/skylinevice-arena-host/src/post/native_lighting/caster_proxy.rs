//! Range 54 slot 30h selections. Preserve each proxy's own draw scope.
#[path = "caster_batches.rs"]
mod caster_batches;
#[path = "caster_view.rs"]
mod caster_view;
#[path = "caster_members.rs"]
mod caster_members;
#[path = "caster_models.rs"]
mod caster_models;
#[path = "caster_resident.rs"]
mod caster_resident;
#[path = "caster_bias.rs"]
mod caster_bias;

use super::*;
use crate::native_geometry::resource_access_entry;

fn alternate_lod(input: u32, use_proxy: bool, lod: u8) -> Option<u8> {
    // 0638A0DA..13F for jobs 23..26. Without the proxy bit the
    // shadow path retains FF. Inputs 20h and 40h bypass the low LOD exit.
    let selected = if use_proxy { lod } else { u8::MAX };
    (input & 0x60 != 0 || selected >= 5).then_some(selected)
}

// Evaluate only verified virtual predicates. Unknown methods remain pending.
fn enabled(m: &dyn TitleMemory, item: usize, gate: usize) -> Result<Option<bool>> {
    match gate {
        0x07d12110 => Ok(Some(
            m.u8_at(item + 0x29c)? & 8 == 0
                && m.u64_at(item + 0x18)? != 0
                && m.u8_at(item + 0x3c)? != 2,
        )),
        0x07d151e0 => {
            if m.u64_at(item + 0x18)? == 0 || m.u8_at(item + 0x3c)? == 2 {
                return Ok(Some(false));
            }
            let list = m.u64_at(item + 0x70)? as usize;
            ensure!(list != 0, "missing alternate member list");
            for i in 0..m.u32_at(list + 4)? as usize {
                let member = m.u64_at(list + 8 + i * 8)? as usize;
                ensure!(member != 0, "null alternate member");
                if m.u8_at(member + 0x8c)? & 7 == 2 {
                    return Ok(Some(true));
                }
            }
            Ok(Some(false))
        }
        _ => Ok(None),
    }
}

// 07D11FD0, shadow jobs only. Select the same bank as the child draw.
fn child_block(m: &dyn TitleMemory, obj: usize, job: u32, tls: usize) -> Result<usize> {
    ensure!((23..=26).contains(&job), "child outside cascade");
    if m.u32_at(m.global(0xc62c498))? == 0 || m.f32_at(obj + 0x82c)? == 0. {
        return Ok(0x60);
    }
    let bank = m.u32_at(m.global(0xbed0a50))? as i32 ^ i32::from(m.u8_at(tls - 0xf0)? & 6 != 0);
    let at = m
        .global(0xbe85980 + 0x5df0 + 4 * (job - 23))
        .checked_add_signed(bank as isize * 0x3360)
        .context("child shadow bank")?;
    let threshold = if m.u8_at(m.global(0xa919af0))? == 0 {
        0.
    } else {
        m.f32_at(m.global(0x9c7d078))?
    };
    Ok(if m.f32_at(at)? > threshold {
        0xa8
    } else {
        0x60
    })
}

/// 0032B052 special-route cascade bias (037B0A20 / 037B1660 inline). The
/// kind domain differs from 07D11FD0.
#[derive(Debug, PartialEq, Eq)]
enum SpecialBias {
    Off,
    Below,
    Above,
    /// Kinds 21 and 84 read their threshold through sub_330650.
    Unmapped(u32),
}

fn special_bias(m: &dyn TitleMemory, obj: usize, kind: u32, tls: usize) -> Result<SpecialBias> {
    if m.u32_at(m.global(0xc62c498))? == 0 {
        return Ok(SpecialBias::Off);
    }
    // 037B0A20.c kind gate: kind - 21 < 8, else bit (kind - 48) of 3000000001h.
    let gated = kind.wrapping_sub(21) < 8
        || (kind.wrapping_sub(48) <= 0x25 && (0x30_0000_0001u64 >> kind.wrapping_sub(48)) & 1 != 0);
    if !gated || m.f32_at(obj + 0x82c)? == 0. {
        return Ok(SpecialBias::Off);
    }
    // Bit (kind - 22) of 800000000400007Fh: 22..28, 48, 85.
    let table = kind.wrapping_sub(22) <= 0x3f
        && (0x8000_0000_0400_007fu64 >> kind.wrapping_sub(22)) & 1 != 0;
    if !table {
        return Ok(SpecialBias::Unmapped(kind));
    }
    let index = kind.clamp(23, 26) - 23;
    let bank = m.u32_at(m.global(0xbed0a50))? as i32 ^ i32::from(m.u8_at(tls - 0xf0)? & 6 != 0);
    let at = m
        .global(0xbe85980 + 0x5df0 + 4 * index)
        .checked_add_signed(bank as isize * 0x3360)
        .context("special shadow bank")?;
    let threshold = if m.u8_at(m.global(0xa919af0))? == 0 {
        0.
    } else {
        m.f32_at(m.global(0x9c7d078))?
    };
    Ok(if m.f32_at(at)? > threshold {
        SpecialBias::Above
    } else {
        SpecialBias::Below
    })
}

#[derive(Debug, PartialEq, Eq)]
enum ChildModels {
    Indexed(Vec<caster_models::Model>),
    PositiveRoot { list: usize },
}

#[derive(Debug, PartialEq, Eq)]
struct ChildDraw {
    owner: usize,
    lane: u8,
    packed: u16,
    drawable: usize,
    members: u16,
    models: ChildModels,
}

fn child_draws(
    m: &dyn TitleMemory,
    obj: usize,
    item: usize,
    block: usize,
) -> Result<Vec<ChildDraw>> {
    let mut draws = Vec::new();
    if m.u32_at(item + 0x58)? > 0xfffe {
        return Ok(draws);
    }
    for i in 0..2 {
        let owner = m.u64_at(item + block + 0x30 + 8 * i)? as usize;
        if owner == 0 {
            continue;
        }
        let lane = m.u8_at(item + block + 0x44 + i)?;
        if lane > 3 {
            continue;
        } // 003324DA, including signed -1
        let root = m.u64_at(owner + 0x18)? as usize;
        if root == 0 {
            continue;
        }
        // 07D12D96..07D12DB7 sends unordered values to the indexed path.
        let (drawable, models) = if m.f32_at(root.checked_add(0x2c).context("child radius")?)? > 0.
        {
            // Both regular calls (07D14A77 / 07D14C4E) pass obj+1A8h.
            // 07D12DBD..DFA compares the combined byte to exactly one.
            let bit = ((m.u16_at(item + 0x29c)? >> 10) & 1) as u8;
            let index = if (bit | m.u8_at(obj + 0x1cc)?) == 1 {
                match m.u16_at(owner + 0xd8)? {
                    u16::MAX => 0,
                    n => usize::from(n),
                }
            } else {
                0
            };
            let drawable = root.checked_add(index * 0x110).context("child drawable")?;
            let slot = drawable
                .checked_add(0x50 + 8 * usize::from(lane))
                .context("child list")?;
            let list = m.u64_at(slot)? as usize;
            if list == 0 {
                continue;
            }
            (drawable, ChildModels::PositiveRoot { list })
        } else {
            let selected = caster_models::indexed(m, obj, owner, lane)?;
            if selected.is_empty() {
                continue;
            }
            (root, ChildModels::Indexed(selected))
        };
        let members = m.u16_at(owner + 0x34)?;
        let packed = m.u16_at(item + block + 0x40 + 2 * i)?;
        draws.push(ChildDraw {
            owner,
            lane,
            packed,
            drawable,
            members,
            models,
        });
    }
    Ok(draws)
}

#[derive(Debug, PartialEq, Eq)]
struct PendingChild {
    item: usize,
    route: Option<MemberRoute>,
    gate: usize,
    draw: usize,
    draws: Vec<ChildDraw>,
    extra_pending: bool,
    selection: Option<caster_members::Selection>,
    member_method: Option<usize>,
    ptr18: Option<u64>,
    ptr60: Option<u64>,
    ptr70: Option<u64>,
    /// 0032B052 route through vtable +130h. `route` is the item's own route.
    special: Option<Special>,
}

#[derive(Debug, PartialEq, Eq)]
struct Special {
    method: usize,
    instances: u32,
    /// The kind needs an unmapped bias threshold; no route was chosen.
    unmapped: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct MemberRoute {
    initial: caster_resident::Choice,
    biased: bool,
    drawable: usize,
    lane: u8,
    predicate: Option<usize>,
}

// 0032B4F0..B891 uses the same cascade threshold as 07D11FD0.
// Keep the virtual predicate pending until its body is known.
fn member_route(
    m: &dyn TitleMemory, obj: usize, item: usize, vt: usize, job: u32, tls: usize,
) -> Result<MemberRoute> {
    let initial = caster_resident::select(m, obj, item)?;
    let biased = child_block(m, obj, job, tls)? == 0xa8;
    routed(m, item, vt, initial, biased)
}

/// 037B0A20 / 037B1660 (inlined at 0032B073): the ordinary selection and
/// predicate with the item as its own member, under the special bias domain.
fn special_route(
    m: &dyn TitleMemory, obj: usize, item: usize, vt: usize, kind: u32, tls: usize,
) -> Result<std::result::Result<MemberRoute, String>> {
    let initial = caster_resident::select(m, obj, item)?;
    let biased = match special_bias(m, obj, kind, tls)? {
        SpecialBias::Unmapped(kind) => {
            return Ok(Err(format!(
                "item={item:x} kind {kind} special bias threshold sub_330650 unmapped"
            )));
        }
        bias => bias == SpecialBias::Above,
    };
    Ok(Ok(routed(m, item, vt, initial, biased)?))
}

fn routed(
    m: &dyn TitleMemory, item: usize, vt: usize, initial: caster_resident::Choice, biased: bool,
) -> Result<MemberRoute> {
    let (drawable, lane) = if biased {
        caster_bias::adjusted(m, item, initial.state)?
    } else {
        (initial.drawable, initial.lane)
    };
    let predicate = if drawable != 0 && lane < 128 {
        Some((m.u64_at(vt + 0x120)? as usize).wrapping_sub(m.global(0)))
    } else {
        None
    };
    Ok(MemberRoute { initial, biased, drawable, lane, predicate })
}

// 0638B82F snapshots the group pointer list before optional sorting.
// Retain the snapshot order, including repeated virtual methods and items.
fn alternate_methods(
    m: &dyn TitleMemory,
    obj: usize,
    job: u32,
    tls: usize,
) -> Result<Vec<PendingChild>> {
    let count = m.u32_at(obj + 0x844)? as usize;
    let groups = m.u64_at(obj + 0x848)? as usize;
    ensure!(groups != 0 || count == 0, "missing alternate group vector");
    let mut methods = Vec::new();
    for index in 0..count {
        let group = m.u64_at(groups.checked_add(index * 8).context("group vector")?)? as usize;
        ensure!(group != 0, "null alternate group {index}");
        for child in 0..m.u32_at(group + 0x14)? as usize {
            let item = m.u64_at(
                group
                    .checked_add(0x18 + child * 8)
                    .context("child vector")?,
            )? as usize;
            ensure!(item != 0, "null alternate component {index}/{child}");
            if m.u8_at(item + 0x5e)? & 0x10 == 0 {
                continue;
            }
            let vt = m.u64_at(item)? as usize;
            ensure!(vt != 0, "missing alternate component vtable");
            let gate = (m.u64_at(vt + 0xd8)? as usize).wrapping_sub(m.global(0));
            let draw = (m.u64_at(vt + 0x40)? as usize).wrapping_sub(m.global(0));
            let mut draws = Vec::new();
            let mut extra_pending = false;
            let mut selection = None;
            let mut member_method = None;
            let mut route = None;
            let mut special = None;
            match enabled(m, item, gate)? {
                Some(false) => continue,
                // 07D148ED tests the parent, 0032AF5A tests the child.
                Some(true) if draw == 0x07d14890 && m.u8_at(obj + 0x374)? & 0x40 == 0 => continue,
                Some(true) if draw == 0x0032af00 && m.u8_at(item + 0x11c)? & 1 == 0 => continue,
                Some(true) if draw == 0x07d14890 => {
                    draws = child_draws(m, obj, item, child_block(m, obj, job, tls)?)?;
                    // 07D14E24 can issue a third call with different parameters.
                    extra_pending =
                        m.u8_at(obj + 0x374)? & 0x20 != 0 && m.u32_at(item + 0x58)? == 0;
                    if draws.is_empty() && !extra_pending {
                        continue;
                    }
                }
                Some(true) if draw == 0x0032af00 => {
                    let selected = caster_members::selected(m, item)?;
                    if selected.empty() {
                        continue;
                    }
                    selection = Some(selected);
                    member_method =
                        Some((m.u64_at(vt + 0x130)? as usize).wrapping_sub(m.global(0)));
                    match (member_method, &selection) {
                        (Some(0x037492a0), Some(caster_members::Selection::Ordinary { .. })) => {
                            route = Some(member_route(m, obj, item, vt, job, tls)?);
                        }
                        // 0032B073 / 0032B091: the two bodies stock compares against.
                        (
                            Some(method @ (0x037b1660 | 0x037b0a20)),
                            Some(caster_members::Selection::Special { instances }),
                        ) => {
                            let mut unmapped = None;
                            match special_route(m, obj, item, vt, job, tls)? {
                                Ok(selected) => route = Some(selected),
                                Err(reason) => unmapped = Some(reason),
                            }
                            special = Some(Special { method, instances: *instances, unmapped });
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            // Both verified gate layouts reach beyond +70h. Unknown
            // components may end at the common header.
            let field = |offset: usize| {
                if matches!(gate, 0x07d12110 | 0x07d151e0) {
                    m.u64_at(item + offset).ok()
                } else {
                    None
                }
            };
            methods.push(PendingChild {
                item,
                route,
                gate,
                draw,
                draws,
                extra_pending,
                selection,
                member_method,
                ptr18: field(0x18),
                ptr60: field(0x60),
                ptr70: field(0x70),
                special,
            });
        }
    }
    Ok(methods)
}

pub(crate) use caster_batches::{Batch, Special as SpecialStep, SpecialArm, Step};

/// 0638A010 after its early returns.
pub(super) enum Alternate {
    Empty,
    /// Stock calls in 0638B780 order, with the parent description for logs.
    Steps(Vec<Step>, String),
    Pending(String),
}

pub(super) fn alternate(
    m: &dyn TitleMemory,
    obj: usize,
    p: DrawParams,
    tls: usize,
    camera: usize,
) -> Result<Alternate> {
    // 0638A01D precedes even the early returns of 0638A060.
    let image = services::job_env()?.image;
    let state = thread_render_state::current().context("missing alternate render state")?;
    // SAFETY: the live slot invocation owns this thread's renderer block
    // and the mapped image for the duration of the resource declaration.
    let access = unsafe {
        resource_access_entry::skylinevice_render_state_declare_current_access(state, 0, image)
    };
    ensure!(
        access.handled == 1,
        "alternate resource declaration declined"
    );
    ensure!((23..=26).contains(&p.job), "alternate outside cascade");
    if m.u8_at(obj + 0xb06)? & 8 == 0 || m.u32_at(obj + 0x844)? == 0 {
        return Ok(Alternate::Empty);
    }
    let use_proxy = m.u8_at(obj + 0xb08)? & 1 != 0;
    let Some(lod) = alternate_lod(p.input, use_proxy, m.u8_at(obj + 0x121)?) else {
        return Ok(Alternate::Empty);
    };
    let methods = alternate_methods(m, obj, p.job, tls)?;
    if methods.is_empty() {
        return Ok(Alternate::Empty);
    }
    let detail = describe(m, obj, p, lod, use_proxy, &methods)?;
    if p.input != 1 {
        return Ok(Alternate::Pending(format!("input {} route unmapped {detail}", p.input)));
    }
    // A3: every 002EB080 site in the walk uses [TLS-20h].
    let active = m.u64_at(tls - 32)? as usize;
    if active != camera {
        sv_core::startup_guard_log::observe_once("alternate camera", obj as u64, || {
            format!("obj={obj:x} active camera {active:x} differs from cascade camera {camera:x}")
        });
    }
    let steps = m.u32_at(tls - 0x12d0).and_then(|selector| {
        let call = caster_batches::Call { view: p.view_kind, input: p.input, job: p.job, selector };
        caster_batches::candidates(m, obj, call, &methods, active, tls)
    });
    sv_core::startup_guard_log::observe_once("alternate model ranges", obj as u64, || {
        match &steps {
            Ok(selected) => format!(
                "obj={obj:x} steps [{}]",
                selected.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
            ),
            Err(error) => format!("obj={obj:x} pending {error:#}"),
        }
    });
    Ok(match steps {
        Ok(steps) => Alternate::Steps(steps, detail),
        Err(error) => Alternate::Pending(format!("{error:#} {detail}")),
    })
}

fn describe(
    m: &dyn TitleMemory,
    obj: usize,
    p: DrawParams,
    lod: u8,
    use_proxy: bool,
    methods: &[PendingChild],
) -> Result<String> {
    Ok(format!(
        "alternate obj={obj:x} drawable={:x} input={:x} kind={} flags={:x} lane={:x} lod={lod} proxy_lod={use_proxy} count844={} bits={:x} parent374={:x} parentB07={:x} methods={methods:x?}",
        m.u64_at(obj + 8)?,
        p.input,
        p.kind,
        p.flags,
        p.lane,
        m.u32_at(obj + 0x844)?,
        m.u64_at(obj + 0x123)?,
        m.u8_at(obj + 0x374)?,
        m.u8_at(obj + 0xb07)?
    ))
}

/// 0032453A..003245BE applies the shared view test to the embedded draw.
pub(super) fn embedded_force(m: &dyn TitleMemory, obj: usize) -> Result<Option<bool>> {
    let field = obj.checked_add(0x374).context("embedded caster flags overflow")?;
    if m.u8_at(field)? & 0x40 == 0 {
        return Ok(None);
    }
    Ok(Some(caster_view::force(m, obj)?))
}

/// 063540A0, staged A38C768. Admit the default and embedded bodies.
pub(super) fn compound_pending(
    m: &dyn TitleMemory,
    obj: usize,
    p: DrawParams,
) -> Result<Option<String>> {
    let pending = |why: String| {
        Some(format!("compound 063540A0 obj={obj:x} job={} slice={} {why}", p.job, p.slice))
    };
    // 063424CE..063424F7: for jobs 23..26 mask 0x100001FE40000
    // selects 06342505 for every +208 count. r12 stays zero, so the
    // 06342640 loop cannot run. No need to traverse the member list.
    if !(23..=26).contains(&p.job) {
        return Ok(pending("outside cascade jobs 23..26".into()));
    }
    let vt = m.u64_at(obj)? as usize;
    if vt != m.global(0x0A38_C768) {
        return Ok(pending(format!("vtable={:x} expected A38C768", vt.wrapping_sub(m.global(0)))));
    }
    for (offset, method) in [
        (0x80, 0x028A_C9A0),
        (0x88, 0x0634_FAB0),
        (0xe8, 0x0191_4620),
        (0x148, 0x063D_FAD0),
    ] {
        let actual = m.u64_at(vt + offset)? as usize;
        if actual != m.global(method) {
            return Ok(pending(format!(
                "vt+{offset:X}={:08X} expected {method:08X}", actual.wrapping_sub(m.global(0))
            )));
        }
    }
    // +126 bit 2 scopes the outer technique at 063540C0 and the +148 callback
    // at 0634442C. 063DFAD0 returns immediately for a clear bit.
    let technique = m.u8_at(obj + 0x126)?;
    if technique & 4 != 0 {
        return Ok(pending(format!("+126={technique:02x} needs technique 016707F0")));
    }
    let child = m.u64_at(obj + 0x318)?;
    if child != 0 {
        return Ok(pending(format!("0634250D +318={child:x} needs 06343260")));
    }
    Ok(None)
}

pub(super) fn carried(m: &dyn TitleMemory, obj: usize, p: DrawParams) -> Result<String> {
    // Even an empty 06344070 body retains the +80h and +88h callbacks.
    let drawable = m.u64_at(obj + 8)? as usize;
    let lane = (p.flags & 31).trailing_zeros();
    let mask = if drawable != 0 && lane < 5 {
        m.u32_at(drawable + 0x80 + lane as usize * 4)? & p.view_kind
    } else {
        0
    };
    let vt = m.u64_at(obj)? as usize;
    let method = |offset: usize| -> Result<usize> {
        Ok((m.u64_at(vt + offset)? as usize).wrapping_sub(m.global(0)))
    };
    Ok(format!(
        "carried obj={obj:x} drawable={drawable:x} lane={lane} override={:x} mask={mask:x} input={:x} kind={} lod={} bits={:x} callbacks={:x?} candidate={:x} table={:x} count={} index={:x}",
        p.lane,
        p.input,
        p.kind,
        m.u8_at(obj + 0x121)?,
        m.u64_at(obj + 0x123)?,
        [method(0x80)?, method(0xe8)?, method(0x148)?, method(0x88)?],
        m.u64_at(obj + 0x140)?,
        m.u64_at(obj + 0x190)?,
        m.u32_at(obj + 0x198)?,
        m.u32_at(obj + 0x19c)?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compound_cascades_select_the_default_body_independently_of_count() -> Result<()> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        let obj = 0x10000;
        let vt = m.g(0x0A38_C768);
        let mut p = DrawParams {
            job: 23, slice: 0, lod: 0, flags: 1, lane: 0, input: 1, kind: 23,
            view: 0, view_kind: 1, queue_view: 0, key_low: 0, key_high: 0,
            preserved: [0, 1, 1], batch_bit10: 0, batch_bit11: 0, batch_any_c: 0,
        };
        assert!(compound_pending(&m, obj, p)?.unwrap().contains("A38C768"));
        m.put_u64(obj, vt as u64)?;
        for (offset, target) in [
            (0x80, 0x028AC9A0), (0x88, 0x0634FAB0),
            (0xe8, 0x01914620), (0x148, 0x063DFAD0),
        ] {
            assert!(compound_pending(&m, obj, p)?.unwrap().contains(&format!("vt+{offset:X}")));
            m.put_u64(vt + offset, m.g(target) as u64)?;
        }
        m.put_u8(obj + 0x126, 0xfb)?;
        m.put_u8(obj + 0x374, 0xbf)?;
        for job in 22..=27 {
            p.job = job;
            p.slice = job as i32 - 23;
            for count in [0, 1, u32::MAX] {
                m.put_u32(obj + 0x208, count)?;
                assert_eq!(compound_pending(&m, obj, p)?.is_none(), (23..=26).contains(&job));
            }
        }
        p.job = 26;
        p.slice = 3;
        assert_eq!(embedded_force(&m, obj)?, None);
        for flags in [0x40, 0xd2] {
            m.put_u8(obj + 0x374, flags)?;
            assert_eq!(compound_pending(&m, obj, p)?, None);
            assert_eq!(embedded_force(&m, obj)?, Some(false));
            m.put_u8(obj + 0x331, 8)?;
            assert_eq!(embedded_force(&m, obj)?, Some(true));
            m.put_u8(obj + 0x331, 0)?;
        }
        m.put_u8(obj + 0x374, 0x60)?;
        assert_eq!(compound_pending(&m, obj, p)?, None);
        m.put_u64(obj + 0x318, 0x100000000)?;
        assert!(compound_pending(&m, obj, p)?.unwrap().contains("06343260"));
        m.put_u8(obj + 0x126, 4)?;
        assert!(compound_pending(&m, obj, p)?.unwrap().contains("016707F0"));
        Ok(())
    }

    #[test]
    fn alternate_observes_only_eligible_children_and_keeps_multiplicity() -> Result<()> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        m.put_u32(0x10844, 1)?;
        m.put_u64(0x10848, 0x20000)?;
        m.put_u64(0x20000, 0x30000)?;
        m.put_u32(0x30014, 3)?;
        m.put_u64(0x30018, 0x40000)?;
        m.put_u64(0x30020, 0x41000)?;
        m.put_u64(0x30028, 0x40000)?;
        m.put_u8(0x4005e, 0x10)?;
        m.put_u64(0x40000, 0x50000)?;
        m.put_u64(0x500d8, m.g(0x1234) as u64)?;
        m.put_u64(0x50040, m.g(0x5678) as u64)?;
        let methods = alternate_methods(&m, 0x10000, 25, 0x90000)?;
        assert_eq!(
            methods
                .iter()
                .map(|m| (m.item, m.gate, m.draw))
                .collect::<Vec<_>>(),
            [(0x40000, 0x1234, 0x5678); 2]
        );
        m.put_u8(0x4105e, 0x10)?;
        m.put_u64(0x41000, 0x50000)?;
        let methods = alternate_methods(&m, 0x10000, 25, 0x90000)?;
        assert_eq!(
            methods.iter().map(|m| m.item).collect::<Vec<_>>(),
            [0x40000, 0x41000, 0x40000]
        );
        // An unknown gate must stay pending even with a known draw method.
        m.put_u64(0x50040, m.g(0x07d14890) as u64)?;
        assert_eq!(alternate_methods(&m, 0x10000, 25, 0x90000)?.len(), 3);
        Ok(())
    }

    #[test]
    fn alternate_draw_predicates_distinguish_parent_and_child() -> Result<()> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        m.put_u32(0x10844, 1)?;
        m.put_u64(0x10848, 0x20000)?;
        m.put_u64(0x20000, 0x30000)?;
        m.put_u32(0x30014, 2)?;
        for (i, gate, draw) in [(0, 0x07d12110, 0x07d14890), (1, 0x07d151e0, 0x0032af00)] {
            let item = 0x40000 + i * 0x1000;
            let vt = 0x50000 + i * 0x1000;
            m.put_u64(0x30018 + i * 8, item as u64)?;
            m.put_u8(item + 0x5e, 0x10)?;
            m.put_u64(item + 0x18, 1)?;
            m.put_u64(item, vt as u64)?;
            m.put_u64(vt + 0xd8, m.g(gate) as u64)?;
            m.put_u64(vt + 0x40, m.g(draw) as u64)?;
        }
        m.put_u64(0x41070, 0x60000)?;
        m.put_u32(0x60004, 1)?;
        m.put_u64(0x60008, 0x70000)?;
        m.put_u8(0x7008c, 2)?;
        assert!(alternate_methods(&m, 0x10000, 25, 0x90000)?.is_empty());
        m.put_u8(0x10374, 0x40)?;
        assert!(alternate_methods(&m, 0x10000, 25, 0x90000)?.is_empty());
        m.put_u8(0x10374, 0x60)?;
        let pending = alternate_methods(&m, 0x10000, 25, 0x90000)?;
        assert_eq!(pending.len(), 1);
        assert!(pending[0].extra_pending && pending[0].draws.is_empty());
        m.put_u32(0x40058, 1)?;
        assert!(alternate_methods(&m, 0x10000, 25, 0x90000)?.is_empty());
        m.put_u32(0x40058, 0)?;
        m.put_u8(0x10374, 0x40)?;
        m.put_u64(0x40090, 0x80000)?;
        m.put_u64(0x80018, 0x82000)?;
        m.put_f32(0x8202c, 1.)?;
        m.put_u64(0x82068, 0x85000)?;
        m.put_u8(0x400a4, 0xff)?;
        assert!(alternate_methods(&m, 0x10000, 25, 0x90000)?.is_empty());
        m.put_u8(0x400a4, 3)?;
        let methods = alternate_methods(&m, 0x10000, 25, 0x90000)?;
        assert_eq!(methods.len(), 1);
        assert_eq!(methods[0].item, 0x40000);
        assert_eq!(
            methods[0].draws[0].models,
            ChildModels::PositiveRoot { list: 0x85000 }
        );
        m.put_u64(0x51130, m.g(0x037492a0) as u64)?;
        m.put_u8(0x4111c, 1)?;
        let methods = alternate_methods(&m, 0x10000, 25, 0x90000)?;
        assert_eq!(methods.len(), 2);
        assert_eq!(methods[1].ptr70, Some(0x60000));
        assert_eq!(methods[1].member_method, Some(0x037492a0));
        let route = methods[1].route.as_ref().unwrap();
        assert_eq!((route.initial.state, route.drawable, route.predicate), (3, 0, None));
        assert_eq!(
            methods[1].selection,
            Some(caster_members::Selection::Ordinary {
                members: vec![(0, 0x70000)]
            })
        );
        Ok(())
    }

    #[test]
    fn cascade_bias_uses_job_bank_before_member_predicate() -> Result<()> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        m.put_u64(m.g(0x0e55_65a8), 0x60000)?;
        m.put_u64(0x60068, 0x70000)?;
        m.put_u32(0x70000, 1)?;
        m.put_u8(0x4103c, 1)?;
        m.put_u64(0x41018, 0x80000)?;
        m.put_u64(0x41020, 0x82000)?;
        m.put_u64(0x51120, m.g(0x1234) as u64)?;
        m.put_u32(m.g(0xc62c498), 2)?;
        m.put_f32(0x1082c, 1.)?;
        m.put_f32(m.g(0xbe85980 + 0x5df0 + 8), 1.)?;
        let selected = member_route(&m, 0x10000, 0x41000, 0x51000, 25, 0x90000)?;
        assert!(selected.biased);
        assert_eq!((selected.drawable, selected.lane, selected.predicate), (0x82000, 1, Some(0x1234)));
        m.put_u8(0x41040, 0xff)?;
        let other = member_route(&m, 0x10000, 0x41000, 0x51000, 24, 0x90000)?;
        assert!(!other.biased);
        assert_eq!((other.drawable, other.predicate), (0x80000, None));
        Ok(())
    }

    fn special_fixture(kind_bias: f32) -> Result<crate::native_geometry::title_mem::FakeMemory> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        m.put_u32(m.g(0xc62c498), 2)?;
        m.put_f32(0x1082c, 1.)?;
        for i in 0..4 {
            m.put_f32(m.g(0xbe85980 + 0x5df0 + 4 * i), kind_bias)?;
        }
        Ok(m)
    }

    #[test]
    fn special_bias_covers_its_own_kind_domain() -> Result<()> {
        let mut m = special_fixture(1.)?;
        for kind in [22, 23, 25, 26, 27, 28, 48, 85] {
            assert_eq!(special_bias(&m, 0x10000, kind, 0x90000)?, SpecialBias::Above, "kind {kind}");
        }
        for kind in [20, 29, 47, 49, 83, 86] {
            assert_eq!(special_bias(&m, 0x10000, kind, 0x90000)?, SpecialBias::Off, "kind {kind}");
        }
        for kind in [21, 84] {
            assert_eq!(special_bias(&m, 0x10000, kind, 0x90000)?, SpecialBias::Unmapped(kind));
        }
        // Kind 28 clamps to the job 26 threshold.
        m.put_f32(m.g(0xbe85980 + 0x5df0 + 12), 0.)?;
        assert_eq!(special_bias(&m, 0x10000, 28, 0x90000)?, SpecialBias::Below);
        assert_eq!(special_bias(&m, 0x10000, 22, 0x90000)?, SpecialBias::Above);
        // No bias block when the parent distance is zero.
        m.put_f32(0x1082c, 0.)?;
        assert_eq!(special_bias(&m, 0x10000, 21, 0x90000)?, SpecialBias::Off);
        Ok(())
    }

    #[test]
    fn special_route_refuses_unmapped_kinds_by_name() -> Result<()> {
        let m = special_fixture(1.)?;
        for kind in [21, 84] {
            let refused = special_route(&m, 0x10000, 0x41000, 0x51000, kind, 0x90000)?.unwrap_err();
            assert!(refused.contains("sub_330650") && refused.contains(&format!("kind {kind}")));
        }
        assert!(special_route(&m, 0x10000, 0x41000, 0x51000, 25, 0x90000)?.is_ok());
        Ok(())
    }

    #[test]
    fn special_items_select_the_vt130_bodies() -> Result<()> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        m.put_u32(0x10844, 1)?;
        m.put_u64(0x10848, 0x20000)?;
        m.put_u64(0x20000, 0x30000)?;
        m.put_u32(0x30014, 1)?;
        let (item, vt) = (0x41000, 0x51000);
        m.put_u64(0x30018, item as u64)?;
        m.put_u8(item + 0x5e, 0x10)?;
        m.put_u8(item + 0x5d, 2)?;
        m.put_u8(item + 0x11c, 1)?;
        m.put_u64(item + 0x18, 1)?;
        m.put_u64(item, vt as u64)?;
        m.put_u64(vt + 0xd8, m.g(0x07d151e0) as u64)?;
        m.put_u64(vt + 0x40, m.g(0x0032af00) as u64)?;
        m.put_u64(item + 0x70, 0x60000)?;
        m.put_u32(0x60004, 1)?;
        m.put_u64(0x60008, 0x70000)?;
        m.put_u8(0x7008c, 2)?;
        // +90h == 0: the stock no-op, not even a pending entry.
        assert!(alternate_methods(&m, 0x10000, 25, 0x90000)?.is_empty());
        m.put_u32(item + 0x90, 3)?;
        for method in [0x037b1660usize, 0x037b0a20] {
            m.put_u64(vt + 0x130, m.g(method as u32) as u64)?;
            let methods = alternate_methods(&m, 0x10000, 25, 0x90000)?;
            assert_eq!(methods.len(), 1);
            assert_eq!(
                methods[0].special,
                Some(Special { method, instances: 3, unmapped: None })
            );
            assert!(methods[0].route.is_some());
        }
        m.put_u64(vt + 0x130, m.g(0x03890e20) as u64)?;
        let methods = alternate_methods(&m, 0x10000, 25, 0x90000)?;
        assert_eq!((methods[0].special.as_ref(), methods[0].member_method), (None, Some(0x03890e20)));
        Ok(())
    }

    #[test]
    fn positive_radius_selects_both_regular_lanes() -> Result<()> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        m.put_u64(0x40090, 0x80000)?;
        m.put_u64(0x40098, 0x80000)?;
        m.put_u8(0x400a5, 3)?;
        assert!(child_draws(&m, 0x10000, 0x40000, 0x60)?.is_empty());
        m.put_u64(0x80018, 0x82000)?;
        m.put_f32(0x8202c, 1.)?;
        m.put_u64(0x82270, 0x85000)?;
        m.put_u64(0x82288, 0x86000)?;
        m.put_u32(0x800d8, 2)?;
        for (flag, byte) in [(0x400, 0), (0, 1)] {
            m.put_u32(0x4029c, flag)?;
            m.put_u8(0x101cc, byte)?;
            let draws = child_draws(&m, 0x10000, 0x40000, 0x60)?;
            assert_eq!(draws.len(), 2);
            assert!(draws.iter().all(|d| d.drawable == 0x82220));
            assert_eq!(draws[0].models, ChildModels::PositiveRoot { list: 0x85000 });
            assert_eq!(draws[1].models, ChildModels::PositiveRoot { list: 0x86000 });
        }
        m.put_u32(0x4029c, 0x400)?;
        m.put_u8(0x101cc, 2)?;
        assert!(child_draws(&m, 0x10000, 0x40000, 0x60)?.is_empty());
        m.put_u8(0x101cc, 0)?;
        m.put_u32(0x800d8, 0xffff)?;
        m.put_u64(0x82050, 0x87000)?;
        let draws = child_draws(&m, 0x10000, 0x40000, 0x60)?;
        assert_eq!(draws.len(), 1);
        assert_eq!(draws[0].drawable, 0x82000);
        Ok(())
    }

    #[test]
    fn alternate_predicates_honor_disabled_and_nested_members() -> Result<()> {
        let mut m = crate::native_geometry::title_mem::FakeMemory::default();
        m.put_u64(0x10018, 1)?;
        assert_eq!(enabled(&m, 0x10000, 0x7d12110)?, Some(true));
        m.put_u8(0x1029c, 8)?;
        assert_eq!(enabled(&m, 0x10000, 0x7d12110)?, Some(false));
        m.put_u64(0x10070, 0x20000)?;
        m.put_u32(0x20004, 2)?;
        m.put_u64(0x20008, 0x30000)?;
        m.put_u64(0x20010, 0x40000)?;
        m.put_u8(0x3008c, 6)?;
        for flags in 0..8 {
            m.put_u8(0x4008c, flags)?;
            assert_eq!(enabled(&m, 0x10000, 0x7d151e0)?, Some(flags == 2));
        }
        Ok(())
    }

    #[test]
    fn cascade_alternate_only_filters_selected_proxy_lods() {
        assert_eq!(alternate_lod(1, false, 0), Some(255));
        assert_eq!(alternate_lod(1, true, 4), None);
        assert_eq!(alternate_lod(1, true, 5), Some(5));
        assert_eq!(alternate_lod(32, true, 1), Some(1));
        assert_eq!(alternate_lod(64, true, 0), Some(0));
    }
}
