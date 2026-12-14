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
                    if member_method == Some(0x037492a0)
                        && matches!(selection, Some(caster_members::Selection::Ordinary { .. }))
                    {
                        route = Some(member_route(m, obj, item, vt, job, tls)?);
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
            });
        }
    }
    Ok(methods)
}

pub(crate) use caster_batches::Step;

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
        caster_batches::candidates(m, obj, p.view_kind, selector, &methods, active, tls)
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
