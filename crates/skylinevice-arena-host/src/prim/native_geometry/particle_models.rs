//! 003292E0 uses the exact lane-zero mask, then 00313920 selects
//! prefix materials without the ordinary proxy transform or LOD bias.
use super::*;
use anyhow::Context;

fn admitted(view: u32, mask: u32) -> bool {
    let common = view & mask;
    common >= 0x100 && common as u8 != 0
}

fn prefix(
    m: &dyn TitleMemory,
    drawable: usize,
    model: usize,
    end: u16,
    view: u32,
    mut select: impl FnMut(depth_item::Item),
) -> Result<()> {
    if u32::from(m.u8_at(model + 0x34)?) & (view >> 8) == 0 {
        return Ok(());
    }
    let count = end.min(m.u16_at(model + 0x10)?);
    let ptr = |at| -> Result<usize> {
        let p = m.u64_at(at)? as usize;
        ensure!(p != 0, "missing particle model field {at:x}");
        Ok(p)
    };
    for i in 0..count {
        let geometry = m.u64_at(ptr(model + 8)? + 8 * usize::from(i))? as usize;
        if geometry == 0 {
            continue;
        }
        let index = m.u16_at(ptr(model + 0x20)? + 2 * usize::from(i))?;
        let material = ptr(ptr(ptr(drawable + 0x10)? + 0x10)? + 8 * usize::from(index))?;
        if admitted(view, m.u32_at(material + 0x3c)?) && m.u8_at(material + 0x39)? & 0x80 != 0 {
            select(depth_item::Item {
                proxy: 0,
                drawable,
                model,
                material,
                source_geometry: geometry,
                source_index: i,
                output_index: u32::from(i),
            });
        }
    }
    Ok(())
}

use crate::{
    native_geometry::world_material::FixedState, native_mainview::job,
    startup_reader_chokes::NativeBinding,
};
pub(crate) fn record(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    projection: Option<&job::DepthProjection>,
    raw: [f32; 6],
    fixed: &mut FixedState,
    target: &(u64, NativeBinding),
    m: &dyn TitleMemory,
    tls: usize,
    drawable: usize,
    view: u32,
    semantic: u16,
    records: &[[u8; 128]],
) -> Result<usize> {
    let count = records.len();
    ensure!((1..=256).contains(&count), "invalid particle count");
    let image = crate::native_mainview::services::job_env()?.image;
    let state = sv_frame::thread_render_state::current().context("missing particle state")?;
    let profile = m.u8_at(state + 0x125d2)?;
    let selector = m.u32_at(tls - 0x12d0)?;
    let models = depth_models::capture(m, drawable, 0, view)?;
    let hooks = [
        m.u64_at(tls - 0xab0)?,
        m.u64_at(tls - 0xac8)?,
        m.u64_at(tls - 0xa50)?,
    ];
    let mut detail = format!(
        "instances={count} view={view:x} mask={:x} selector={selector} spans={:?} hooks={hooks:x?}",
        models.exact_mask, models.lod
    );
    ensure!(
        matches!(selector, 1 | 3)
            && hooks == [0; 3]
            && m.u64_at(tls - 0xe8)? == 0
            && m.u32_at(tls - 0x12d8)? == u32::MAX,
        "unresolved particle callbacks {detail}"
    );
    let mut list = depth_techniques::List::cascade(image, profile);
    for span in models.lod {
        ensure!(
            span.mode == 0 || selector == 1,
            "particle mode-four tail {detail}"
        );
        if span.mode == 0 {
            prefix(m, drawable, span.model, span.end, view, |item| {
                list.capture_kind(m, item, 8)
            })?;
        }
    }
    list.describe(&mut detail);
    ensure!(list.complete_caster(), "incomplete particle model {detail}");
    let mut packets = Vec::new();
    list.append_packets(&mut packets);
    if packets.is_empty() {
        return Ok(0);
    }
    let projection = projection.context("particle camera")?;
    packets = depth_techniques::upload(packets, |bytes| job::upload_depth_records(ctx, bytes))?;
    detail.push_str(&depth_programs::prepare(&mut packets).describe());
    detail.push_str(&depth_bindings::prepare(m, &mut packets).describe());
    for packet in &mut packets {
        ensure!(
            packet.plan.name == "standard_inst_dynamictint" && packet.plan.pass_ordinal == 19,
            "unresolved particle variant {detail}"
        );
        packet.storage = Some(
            depth_storage::ordinary_storage::prepare(
                ctx,
                m,
                projection,
                packet,
                Some((semantic, records)),
                false,
            )
            .with_context(|| format!("particle material {detail}"))?,
        );
    }
    caster_ordinary::record_prepared(
        ctx,
        image,
        raw,
        fixed,
        target,
        &mut packets,
        u32::try_from(count)?,
        &detail,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn prefix_filters_material_and_preserves_geometry_index() -> Result<()> {
        let mut m = FakeMemory::default();
        let drawable = 0x10000;
        let model = 0x20000;
        m.put_u64(drawable + 0x10, 0x30000)?;
        m.put_u64(0x30010, 0x31000)?;
        m.put_u64(0x31000, 0x40000)?;
        m.put_u8(model + 0x34, 2)?;
        m.put_u32(model + 0x10, 2)?;
        m.put_u64(model + 8, 0x50000)?;
        m.put_u64(0x50000, 0)?;
        m.put_u64(0x50008, 0x60000)?;
        m.put_u64(model + 0x20, 0x70000)?;
        m.put_u32(0x70000, 0)?;
        for (mask, flags, expected) in
            [(0x200, 128, 0), (1, 128, 0), (0x201, 0, 0), (0x201, 128, 1)]
        {
            m.put_u8(0x40039, flags)?;
            m.put_u32(0x4003c, mask)?;
            let mut selected = Vec::new();
            prefix(&m, drawable, model, 3, 0x201, |item| selected.push(item))?;
            assert_eq!(selected.len(), expected);
            if let Some(item) = selected.first() {
                assert_eq!(
                    (item.source_index, item.output_index, item.source_geometry),
                    (1, 1, 0x60000)
                );
            }
        }
        Ok(())
    }
}
