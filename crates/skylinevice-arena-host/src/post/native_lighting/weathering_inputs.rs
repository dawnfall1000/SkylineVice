//! MV-06 weathering accumulation at 0633AA60. The classifier at 0633B210
//! remains a separate selection and dispatch.
use super::title::{Addr, TitleRead};
use crate::startup_output::startup_row180_weathering3::weathering_compute::{
    accumulate_groups, classifier_groups,
};
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_mainview::services::ArenaBindTables,
    startup_output::startup_row180_weathering3::weathering_compute as compute,
    startup_reader_chokes::{self as chokes, NativeBinding},
    startup_reader_draws::{SlotKey, Table},
};
use anyhow::{Context, Result, bail, ensure};
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::{Bound, SlotClass, resolve::transient_binding};

const ENABLE: Addr = Addr::Global(0x0B3F_5548);
const SOURCE: Addr = Addr::Global(0x0B3F_4ED0);
const INHIBIT: Addr = Addr::Global(0x0B3F_55CC);
const TILES_X: Addr = Addr::Global(0x0B3F_53E4);
const TILES_Y: Addr = Addr::Global(0x0B3F_53E8);

fn field<const N: usize>(title: &dyn TitleRead, base: u64, offset: u64) -> Result<[u8; N]> {
    ensure!(base != 0, "null base");
    let start = base.checked_add(offset).context("field address overflow")?;
    start
        .checked_add(N as u64 - 1)
        .context("field end overflow")?;
    let mut bytes = [0; N];
    title.bytes(Addr::Ptr(start), &mut bytes)?;
    Ok(bytes)
}

fn observe<T>(values: &mut Vec<String>, name: &str, result: Result<T>) -> Option<T>
where
    T: std::fmt::Display,
{
    match result {
        Ok(v) => {
            values.push(format!("{name}={v}"));
            Some(v)
        }
        Err(e) => {
            values.push(format!("{name}=missing({e:#})"));
            None
        }
    }
}

pub(super) fn inspect(title: &dyn TitleRead) -> String {
    let mut values = Vec::new();
    let enabled = observe(&mut values, "enable", title.u8(ENABLE));
    let source = observe(&mut values, "source", title.u64(SOURCE));
    let inhibit = observe(&mut values, "inhibit", title.u8(INHIBIT));
    match (enabled, source, inhibit) {
        (Some(1), Some(obj), Some(stop)) if obj != 0 && stop != 1 => {
            values.push("CS3145=selected".into());
            let texture = observe(
                &mut values,
                "texture",
                field(title, obj, 8).map(u64::from_le_bytes),
            );
            let mip = observe(
                &mut values,
                "mip",
                field::<1>(title, obj, 0x12).map(|[v]| (v >> 1) & 15),
            );
            if let Some(tex) = texture {
                let width = observe(
                    &mut values,
                    "width",
                    field(title, tex, 0x38).map(u16::from_le_bytes),
                );
                let height = observe(
                    &mut values,
                    "height",
                    field(title, tex, 0x3A).map(u16::from_le_bytes),
                );
                if let (Some(w), Some(h), Some(m)) = (width, height, mip) {
                    let extent = [u32::from(w) >> m, u32::from(h) >> m];
                    let groups = accumulate_groups(w, h, m);
                    values.push(format!("mip_extent={extent:?} CS3145_groups={groups:?}"));
                }
            }
        }
        _ if enabled.is_some_and(|v| v != 1) || source == Some(0) || inhibit == Some(1) => {
            values.push("CS3145=off".into());
        }
        _ => values.push("CS3145=unknown".into()),
    }
    let x = observe(&mut values, "tiles_x", title.u32(TILES_X));
    let y = observe(&mut values, "tiles_y", title.u32(TILES_Y));
    if let (Some(x), Some(y)) = (x, y) {
        let groups = classifier_groups([x, y]);
        values.push(format!("CS3146_candidate_groups={groups:?}"));
    }
    values.join(" ")
}

// 0633AA60 installs three texture views and five writable subresources.
// Resolve by published semantic slot, never by the descriptor's sort order.
fn local_view(title: &dyn TitleRead, key: SlotKey) -> Result<Option<(Option<usize>, usize)>> {
    let (base, count, cells, stride) = match key.table {
        Table::B => (0x0B3F_4F6C, 3, 0x0B3F_53F0, 8),
        Table::D => (0x0B3F_4F8A, 5, 0x0B3F_4ED8, 16),
        _ => return Ok(None),
    };
    for i in (0..count).rev() {
        let mut bytes = [0; 2];
        title.bytes(Addr::Global(base + 2 * i), &mut bytes)?;
        let id = u16::from_le_bytes(bytes);
        if id == 0 || (id >> 2) & 0x7ff != key.slot {
            continue;
        }
        let mut root = title.u64(Addr::Global(cells + stride * i))?;
        let mut owner = None;
        if key.table == Table::B {
            if root == 0 && i < 2 {
                root = title.u64(Addr::Global(0x0E76_9EF0))?;
            }
            owner = Some(root as usize);
            root = u64::from_le_bytes(field(title, root, 0x28)?);
        }
        ensure!(
            root != 0,
            "weathering {key:?} null at {:#x}",
            cells + stride * i
        );
        return Ok(Some((owner, root as usize)));
    }
    Ok(None)
}

pub(super) fn accumulate(ctx: &mut JobCtx<'_>, title: &dyn TitleRead, image: usize) -> Result<()> {
    let mut m = ImageMemory::live()?;
    let latch = m.global(0x0B3F_55C0);
    let source = if title.u8(ENABLE)? == 1 {
        title.u64(SOURCE)?
    } else {
        0
    };
    if source == 0 || title.u8(INHIBIT)? == 1 {
        return m.put_u8(latch, 0);
    }
    m.put_u8(latch, 1)?;
    let texture = u64::from_le_bytes(field(title, source, 8)?);
    let groups = accumulate_groups(
        u16::from_le_bytes(field(title, texture, 0x38)?),
        u16::from_le_bytes(field(title, texture, 0x3a)?),
        (field::<1>(title, source, 0x12)?[0] >> 1) & 15,
    );
    dispatch(ctx, title, image, &m, groups, false)?;
    // Stock post-dispatch read declarations use the companion SRVs at +8.
    for cell in [0x0B3F_4EE0, 0x0B3F_4EF0] {
        let view = title.u64(Addr::Global(cell))?;
        if view == 0 {
            continue;
        }
        let key = u64::from_le_bytes(field(title, view, 8)?);
        if key != 0
            && u16::from_le_bytes(field(title, key, 0x12)?).wrapping_sub(1)
                < title.u32(Addr::Global(0x0E7B_BC50))? as u16
        {
            ctx.declare()?.declare_title(
                0,
                key,
                u64::from_le_bytes(field(title, view, 0x18)?),
                0x83,
            )?;
        }
    }
    super::log_once("weathering-accumulate", || {
        format!("Weathering CS3145 recorded groups={groups:?}")
    });
    Ok(())
}

// 0369F58B enters the non-volume branch (0633B59C pushes zero).
// 0633B760 binds the depth aliases and selected dictionary images before
// the classifier. Its black fallback differs from the accumulation pass.
fn classifier_view(title: &dyn TitleRead, key: SlotKey) -> Result<Option<(Option<usize>, usize)>> {
    if key.table != Table::B {
        return Ok(None);
    }
    for (semantic, cell) in [
        (0x0B3F_4F82, 0x0B3F_5430),
        (0x0B3F_4F80, 0x0B3F_5418),
        (0x0B3F_4F7E, 0x0B3F_5410),
        (0x0B3F_4F7C, 0x0B3F_5408),
        (0x0B3F_4F6E, 0x0B3F_53F8),
        (0x0B3F_4F6C, 0x0B3F_53F0),
        (0x0B3F_4F7A, 0x0B3F_4EC8),
        (0x0B3F_4F78, 0x0D6F_ABF8),
        (0x0B3F_4F76, 0x0D66_63E0),
        (0x0B3F_4F74, 0x0D6F_FDE8),
    ] {
        let mut bytes = [0; 2];
        title.bytes(Addr::Global(semantic), &mut bytes)?;
        let id = u16::from_le_bytes(bytes);
        if id == 0 || id >> 2 != key.slot {
            continue;
        }
        let mut texture = title.u64(Addr::Global(cell))?;
        if semantic == 0x0B3F_4F78 {
            ensure!(texture != 0, "missing reconstruction depth alias");
            return Ok(Some((None, texture as usize)));
        }
        if matches!(semantic, 0x0B3F_4F74 | 0x0B3F_4F76 | 0x0B3F_4F7A) {
            texture = u64::from_le_bytes(field(title, texture, 8)?);
        } else if texture == 0 && matches!(semantic, 0x0B3F_4F6E | 0x0B3F_4F6C) {
            texture = title.u64(Addr::Global(0x0BF0_F0F8))?;
        }
        let record = u64::from_le_bytes(field(title, texture, 0x28)?);
        ensure!(record != 0, "missing classifier view at {cell:#x}");
        return Ok(Some((Some(texture as usize), record as usize)));
    }
    Ok(None)
}

// 00931B10 publishes these before MainView. Only reconstruct unbound slots.
fn inherited_sample(m: &dyn TitleMemory, slot: u16) -> Result<(usize, usize)> {
    let matches = |va| -> Result<bool> {
        let id = m.u16_at(m.global(va))?;
        Ok(id != 0 && id >> 2 == slot)
    };
    let wrapper = if matches(0x0C03_69CC)? {
        // 0092A509 picks transparent black only for an absent wrapper.
        let w = m.global_ptr(0x0D6F_FDE0)?;
        if w == 0 {
            return Ok((0, m.global_ptr(0x0E77_D1F8)?));
        }
        w
    } else if matches(0x0BF6_8FE8)? {
        // 0093209D JBE also takes the default on unordered comparisons.
        if m.u8_at(m.global(0x0BF5_F4DC))? == 1
            && m.u8_at(m.global(0x0BF5_F4DE))? & 1 != 0
            && m.f32_at(m.global(0x09C7_A2DC))? > m.f32_at(m.global(0x0BF5_F4F0))?
        {
            m.global_ptr(0x0BF6_9330)?
        } else {
            return Ok((0, m.global_ptr(0x0E3D_1C40)?));
        }
    } else {
        bail!("missing inherited sampled image B{slot}")
    };
    ensure!(wrapper != 0, "missing inherited wrapper B{slot}");
    Ok((wrapper, m.u64_at(wrapper.checked_add(8).context("sample wrapper overflow")?)? as usize))
}

fn resolve_record(
    title: &dyn TitleRead,
    image: usize,
    record: usize,
    backing: Option<usize>,
    table: Table,
) -> Result<NativeBinding> {
    if let Some(view) = chokes::resolve_binding(image, record)? {
        return Ok(view);
    }
    ensure!(table == Table::B, "unresolved weathering UAV {record:#x}");
    let token = u64::from_le_bytes(field(title, record as u64, 0x18)?) as usize;
    crate::native_geometry::dictionary_image(backing, record, token, ash::vk::ImageViewType::TYPE_2D)
}

/// Recover a missing table B publication shared by CS3146 and CS2705.
/// Call only for a null slot, preserving an explicit binding when present.
pub(crate) fn inherited_classifier_sample(
    m: &dyn TitleMemory,
    image: usize,
    slot: u16,
) -> Result<NativeBinding> {
    classifier_sample(&super::title::LiveTitle { image }, m, image, slot)
}

fn classifier_sample(
    title: &dyn TitleRead,
    m: &dyn TitleMemory,
    image: usize,
    slot: u16,
) -> Result<NativeBinding> {
    let (wrapper, texture) = inherited_sample(m, slot)?;
    ensure!(texture != 0, "cleared inherited sample B{slot}");
    let record = m.u64_at(texture.checked_add(0x28).context("inherited view overflow")?)? as usize;
    if let Some(view) = sv_prim::startup_prim_keyedtarget::sampled_wrapper(
        image, texture, wrapper, record,
    )? {
        return Ok(view);
    }
    resolve_record(title, image, record, Some(texture), Table::B)
        .with_context(|| format!("inherited wrapper={wrapper:#x} texture={texture:#x} view={record:#x}"))
}

pub(super) fn classify(ctx: &mut JobCtx<'_>, title: &dyn TitleRead, image: usize) -> Result<()> {
    let groups = classifier_groups([title.u32(TILES_X)?, title.u32(TILES_Y)?]);
    dispatch(ctx, title, image, &ImageMemory::live()?, groups, true)?;
    super::log_once("weathering-classify", || {
        format!("Weathering CS3146 recorded groups={groups:?}")
    });
    Ok(())
}

fn dispatch(
    ctx: &mut JobCtx<'_>,
    title: &dyn TitleRead,
    image: usize,
    m: &dyn TitleMemory,
    groups: [u32; 3],
    classifier: bool,
) -> Result<()> {
    ctx.segment().context("missing weathering segment")?;
    ctx.sync_deferred();
    let tables = &ctx
        .services
        .binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
        .context("weathering job tables")?
        .tables;
    let tls = crate::native_mainview::services::job_env()?.tls;
    let resolve = |key: SlotKey, binding: u32| -> Result<NativeBinding> {
        if !classifier && binding == 0 {
            return compute::accumulate_vertices(image, key);
        }
        if let Some((owner, record)) = if classifier {
            classifier_view(title, key)?
        } else {
            local_view(title, key)?
        } {
            if classifier && let Some(backing) = owner {
                for (semantic, cell) in [(0x0B3F_4F7A, 0x0B3F_4EC8), (0x0B3F_4F76, 0x0D66_63E0), (0x0B3F_4F74, 0x0D6F_FDE8)] {
                    let id = m.u16_at(m.global(semantic))?;
                    if id != 0 && id >> 2 == key.slot
                        && let Some(view) = sv_prim::startup_prim_keyedtarget::sampled_wrapper(
                            image, backing, m.global_ptr(cell)?, record,
                        )?
                    {
                        return Ok(view);
                    }
                }
            }
            return resolve_record(title, image, record, owner, key.table)
                .with_context(|| format!("local view backing={owner:x?} record={record:#x}"));
        }
        let class = match key.table {
            Table::A | Table::B => SlotClass::C0,
            Table::F => SlotClass::C3,
            _ => bail!("unpublished weathering output {key:?}"),
        };
        match tables
            .gfx
            .get(class, key.slot.into())
            .with_context(|| format!("missing weathering inherited slot {key:?}"))?
        {
            Bound::Transient(t) => Ok(transient_binding(t)),
            Bound::NativeSampledImage(f) | Bound::NativeBuffer(f) => f(),
            Bound::Record(p) => resolve_record(title, image, p.get(), None, key.table),
            Bound::Null if classifier && key.table == Table::B => {
                classifier_sample(title, m, image, key.slot)
            }
            Bound::Null
                if key.table == Table::A
                    && (if classifier {
                        matches!(binding, 0 | 3)
                    } else {
                        matches!(binding, 1 | 10)
                    }) =>
            {
                let b = crate::native_geometry::compute_frame_buffer(m, tls, image, key)?
                    .with_context(|| format!("missing inherited frame source {key:?}"))?;
                Ok(NativeBinding::Buffer {
                    owner: "weathering frame row",
                    buffer: b.buffer,
                    offset: b.offset,
                    range: b.range,
                    shader_offset: 0,
                    element_stride: None,
                    format: None,
                    lease: b.lease,
                })
            }
            other => bail!("{key:?} unsupported inherited weathering slot {other:?}"),
        }
    };
    if classifier {
        compute::record_classifier(image, groups, resolve)
    } else {
        compute::record_accumulate(image, groups, resolve)
    }
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;

    fn active() -> FakeTitle {
        let mut t = FakeTitle::default();
        t.put_u8(ENABLE, 1);
        t.put_u64(SOURCE, 0x1000);
        t.put_u8(INHIBIT, 2);
        t.put_u32(TILES_X, 60);
        t.put_u32(TILES_Y, 34);
        t
    }

    #[test]
    fn published_slots_select_views_and_keep_the_stock_black_fallback() -> Result<()> {
        let mut t = active();
        let k = SlotKey {
            stage: 1,
            table: Table::B,
            slot: 6,
            dword: 0,
        };
        for i in 0..3 {
            t.put(Addr::Global(0x0B3F_4F6C + 2 * i), &0u16.to_le_bytes());
        }
        t.put(Addr::Global(0x0B3F_4F6C), &25u16.to_le_bytes());
        t.put_u64(Addr::Global(0x0B3F_53F0), 0);
        t.put_u64(Addr::Global(0x0E76_9EF0), 0x3100);
        t.put_u64(Addr::Ptr(0x3128), 0xdead);
        assert_eq!(local_view(&t, k)?, Some((Some(0x3100), 0xdead)));
        t.put(Addr::Global(0x0B3F_4F70), &24u16.to_le_bytes());
        t.put_u64(Addr::Global(0x0B3F_5400), 0);
        assert!(local_view(&t, k).is_err());
        t.put(Addr::Global(0x0B3F_4F92), &26u16.to_le_bytes());
        t.put_u64(Addr::Global(0x0B3F_4F18), 0xbeef);
        assert_eq!(
            local_view(
                &t,
                SlotKey {
                    table: Table::D,
                    ..k
                }
            )?,
            Some((None, 0xbeef))
        );
        Ok(())
    }

    #[test]
    fn classifier_resolves_distinct_black_and_direct_depth_records() -> Result<()> {
        let mut t = active();
        let k = SlotKey { stage: 1, table: Table::B, slot: 6, dword: 0 };
        for offset in (0x6C..=0x82).step_by(2) {
            t.put(Addr::Global(0x0B3F_4F00 + offset), &0u16.to_le_bytes());
        }
        t.put(Addr::Global(0x0B3F_4F6E), &25u16.to_le_bytes());
        t.put_u64(Addr::Global(0x0B3F_53F8), 0);
        t.put_u64(Addr::Global(0x0BF0_F0F8), 0x3000);
        t.put_u64(Addr::Ptr(0x3028), 0xabcd);
        assert_eq!(classifier_view(&t, k)?, Some((Some(0x3000), 0xabcd)));
        t.put(Addr::Global(0x0B3F_4F78), &29u16.to_le_bytes());
        t.put_u64(Addr::Global(0x0D6F_ABF8), 0x4444);
        let depth = SlotKey { slot: 7, ..k };
        assert_eq!(classifier_view(&t, depth)?, Some((None, 0x4444)));
        t.put_u64(Addr::Global(0x0D6F_ABF8), 0);
        assert!(classifier_view(&t, depth).is_err());
        assert_eq!(classifier_view(&t, SlotKey { table: Table::A, ..k })?, None);
        Ok(())
    }

    #[test]
    fn scene_defaults_keep_null_children_and_unordered_threshold_distinct() -> Result<()> {
        use crate::native_geometry::title_mem::FakeMemory;
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0C03_69CC), 488 << 2)?;
        m.put_u32(m.g(0x0BF6_8FE8), 447 << 2)?;
        m.put_u64(m.g(0x0D6F_FDE0), 0)?;
        m.put_u64(m.g(0x0E77_D1F8), 0x30000)?;
        assert_eq!(inherited_sample(&m, 488)?, (0, 0x30000));
        m.put_u64(m.g(0x0D6F_FDE0), 0x40000)?;
        m.put_u64(0x40008, 0)?;
        assert_eq!(inherited_sample(&m, 488)?, (0x40000, 0));
        assert!(inherited_classifier_sample(&m, 0, 488)
            .unwrap_err().to_string().contains("cleared inherited sample B488"));
        m.put_u8(m.g(0x0BF5_F4DC), 1)?;
        m.put_u8(m.g(0x0BF5_F4DE), 1)?;
        m.put_u32(m.g(0x09C7_A2DC), 1f32.to_bits())?;
        m.put_u64(m.g(0x0E3D_1C40), 0x50000)?;
        for threshold in [f32::NAN, 1.0, 2.0] {
            m.put_u32(m.g(0x0BF5_F4F0), threshold.to_bits())?;
            assert_eq!(inherited_sample(&m, 447)?, (0, 0x50000));
        }
        m.put_u32(m.g(0x0BF5_F4F0), 0)?;
        m.put_u64(m.g(0x0BF6_9330), 0x60000)?;
        m.put_u64(0x60008, 0x70000)?;
        assert_eq!(inherited_sample(&m, 447)?, (0x60000, 0x70000));
        assert!(inherited_sample(&m, 448).is_err());
        Ok(())
    }

    #[test]
    fn selected_mip_and_independent_candidate() {
        let mut t = active();
        t.put_u64(Addr::Ptr(0x1008), 0x2000);
        t.put_u8(Addr::Ptr(0x1012), 0xe3);
        t.put(Addr::Ptr(0x2038), &1920u16.to_le_bytes());
        t.put(Addr::Ptr(0x203a), &1080u16.to_le_bytes());
        let line = inspect(&t);
        assert!(line.contains("mip_extent=[960, 540] CS3145_groups=[120, 68, 1]"));
        assert!(line.contains("CS3146_candidate_groups=[60, 34, 1]"));
    }

    #[test]
    fn off_arms_do_not_dereference_source() {
        for gate in [ENABLE, SOURCE, INHIBIT] {
            let mut t = active();
            match gate {
                ENABLE => t.put_u8(ENABLE, 2),
                SOURCE => t.put_u64(SOURCE, 0),
                _ => t.put_u8(INHIBIT, 1),
            }
            let line = inspect(&t);
            assert!(line.contains("CS3145=off"));
            assert!(!line.contains("texture="));
            assert!(line.contains("tiles_y=34"));
        }
    }

    #[test]
    fn unreadable_fields_preserve_siblings() {
        let mut t = active();
        t.put_u64(Addr::Ptr(0x1008), 0x2000);
        t.put(Addr::Ptr(0x203a), &54u16.to_le_bytes());
        let line = inspect(&t);
        assert!(line.contains("mip=missing"));
        assert!(line.contains("width=missing"));
        assert!(line.contains("height=54"));
        assert!(!line.contains("CS3145_groups="));
        assert!(line.contains("CS3146_candidate_groups="));
    }

    #[test]
    fn invalid_pointer_span_is_reported_without_reading_it() {
        let mut t = active();
        t.put_u64(SOURCE, u64::MAX - 8);
        let line = inspect(&t);
        assert!(line.contains("texture=missing(field end overflow)"));
        assert!(line.contains("mip=missing(field address overflow)"));
    }
}
