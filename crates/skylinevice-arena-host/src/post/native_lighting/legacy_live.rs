//! RunDeferredLightingFramePass (019850A0), before console vertex packing.
use super::{legacy_items, legacy_prelude, legacy_vertices, worklists::sse_max};
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_mainview::services::{ArenaBindTables, ArenaConstantRing},
    startup_output::startup_row180_passtables::selected_pass,
    startup_reader_chokes::NativeBinding,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::{Bound, Route, SlotClass, publish_transient};

fn first_arm(
    m: &dyn TitleMemory,
    settings: usize,
    child: usize,
    items: usize,
) -> Result<(bool, bool)> {
    // 019867D2..680A rejoins the first-list latch even on an empty list.
    let idle = items == 0
        && sse_max(
            m.f32_at(child + 0x8058)?,
            m.f32_at(settings + 0xb0)? * m.f32_at(child + 0x8060)?,
        ) == 0.;
    Ok((!idle || m.u8_at(child + 0x7fe1)? == 0, idle))
}

fn prelude(ctx: &mut JobCtx<'_>, m: &dyn TitleMemory, settings: usize) -> Result<()> {
    let a = m.u16_at(settings + 2)?;
    let f = m.u16_at(settings + 4)?;
    let texture = (a != 0).then(|| legacy_prelude::texture(m)).transpose();
    let constants = (f != 0)
        .then(|| legacy_prelude::constants(m, settings))
        .transpose();
    if texture.is_err() || constants.is_err() {
        bail!("MV-06 settings A{a:#x}={texture:?} F{f:#x}={constants:?}");
    }
    let tables = &mut ctx
        .services
        .binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
        .context("legacy bind tables")?
        .tables;
    if let Some(record) = texture? {
        tables.bind(Route::GraphicsOnly, SlotClass::C0, a, Bound::record(record))?;
    }
    if let Some(words) = constants? {
        let ring = &mut ctx
            .services
            .constants
            .as_deref_mut()
            .and_then(|c| c.as_any_mut().downcast_mut::<ArenaConstantRing>())
            .context("legacy constant ring")?
            .ring;
        publish_transient(
            tables,
            Route::GraphicsOnly,
            ring,
            f,
            words.map(u32::to_le_bytes).as_flattened(),
        )?;
    }
    Ok(())
}

fn target(m: &dyn TitleMemory, image: usize, child: usize, offset: usize) -> Result<NativeBinding> {
    let view = m.u64_at(child + offset)? as usize;
    ensure!(view != 0, "missing color view +{offset:x}");
    let root = m.u64_at(view + 8)? as usize;
    sv_prim::startup_prim_keyedtarget::color_attachment(image, root, view)?.with_context(|| {
        format!("no keyed attachment +{offset:x} view={view:#x} backing={root:#x}")
    })
}

pub(super) fn record(ctx: &mut JobCtx<'_>, image: usize) -> Result<()> {
    let m = ImageMemory::live()?;
    let settings = m.global_ptr(0x0D70_00F0)?;
    ensure!(settings != 0, "missing legacy settings");
    if !(m.f32_at(settings + 0x60)? > 0.) {
        return Ok(());
    }
    let prefix = prelude(ctx, &m, settings);
    if m.u8_at(settings + 0x78)? != 1 {
        return prefix;
    }
    let child = m.u64_at(settings + 0x90)? as usize;
    ensure!(
        child != 0,
        "missing legacy ripple owner, prelude={prefix:?}"
    );
    let third = m.u8_at(child + 0x7fe0)? == 1;
    let tail = m.u8_at(child + 0x3f70)? == 1;
    let mut gaps = Vec::new();
    if let Err(e) = prefix {
        gaps.push(format!("settings: {e:#}"));
    }
    let mut streams = Vec::new();
    let mut counts = [0usize; 3];
    for arm in 0..if third { 3 } else { 2 } {
        let result = legacy_items::collect(&m, child, arm).and_then(|items| {
            counts[arm] = items.len();
            legacy_vertices::expand(&m, child, arm, &items)
        });
        match result {
            Ok(vertices) => streams.push(vertices),
            Err(e) => gaps.push(format!("stream {arm}: {e:#}")),
        }
    }
    let (first, latch) = first_arm(&m, settings, child, counts[0])?;
    let mut targets = Vec::new();
    for (enabled, off) in [(first, 0x7fe8), (true, 0x8028), (third, 0x8030)] {
        if enabled {
            match target(&m, image, child, off) {
                Ok(NativeBinding::Image {
                    format,
                    extent,
                    dimensions,
                    ..
                }) => targets.push((off, format, extent.width, extent.height, dimensions)),
                Ok(_) => gaps.push(format!("buffer as color +{off:x}")),
                Err(e) => gaps.push(format!("target +{off:x}: {e:#}")),
            }
        }
    }
    let effect = m.global_ptr(0x0B3E_F9D0)?;
    let mut selected = Vec::new();
    // 01985E1F selects a separate rectangle after the second item list.
    for (enabled, off) in [(first, 0), (first, 1), (true, 2), (third, 3), (true, 4)] {
        if !enabled {
            continue;
        }
        let selector = usize::from(m.u8_at(child + 0x7ff4 + off)?);
        if let Some((_, effect, pass)) = selected_pass(image, effect, selector, 0) {
            selected.push((off, selector, effect, pass));
        } else {
            gaps.push(format!("unlinked selector +{:x}={selector}", 0x7ff4 + off));
        }
    }
    let vertices = streams.iter().map(Vec::len).collect::<Vec<_>>();
    let summary = format!(
        "ripple first={first} next_latch={latch} third={third} tail={tail} items={counts:?} vertices={vertices:?} passes={selected:?} targets={targets:?}"
    );
    ensure!(gaps.is_empty(), "{summary} missing {gaps:?}");
    // Only upload selected vertices after all independent source checks.
    // The title latch is committed after a successful first pass and mip chain.
    let mut uploads = Vec::new();
    for stream in streams.iter().filter(|s| !s.is_empty()) {
        let bytes: Vec<u8> = stream
            .iter()
            .flatten()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        uploads.push(crate::startup_reader_draws::upload(
            image,
            &bytes,
            vk::BufferUsageFlags::VERTEX_BUFFER,
        )?);
    }
    bail!(
        "{summary} uploaded={} streams; pending native raster and mip recording",
        uploads.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn first_list_clears_once_and_rearms_when_active() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_f32(0x10b0, 0.)?;
        m.put_f32(0xa060, 1.)?;
        m.put_f32(0xa058, 0.)?;
        m.put_u8(0x9fe1, 0)?;
        assert_eq!(first_arm(&m, 0x1000, 0x2000, 0)?, (true, true));
        m.put_u8(0x9fe1, 1)?;
        assert_eq!(first_arm(&m, 0x1000, 0x2000, 0)?, (false, true));
        assert_eq!(first_arm(&m, 0x1000, 0x2000, 1)?, (true, false));
        m.put_f32(0x10b0, 0.5)?;
        assert_eq!(first_arm(&m, 0x1000, 0x2000, 0)?, (true, false));
        Ok(())
    }
}
