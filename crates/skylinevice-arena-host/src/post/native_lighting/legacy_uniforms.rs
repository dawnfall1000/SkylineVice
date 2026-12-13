//! Child publications before the wind draw and each selected item stream.
use crate::{
    native_geometry::title_mem::TitleMemory,
    native_mainview::services::{ArenaBindTables, ArenaConstantRing},
};
use anyhow::{Context, Result, ensure};
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::{Bound, Route, SlotClass, publish_transient};

fn update_vector(m: &mut dyn TitleMemory, settings: usize, child: usize, wind: bool) -> Result<()> {
    let mut bytes = [0; 16];
    if wind {
        // 019855C7 VMOVUPS + VMOVHPS. Copy bits, including signed zeros.
        m.read(child + 0x80a0, &mut bytes[..8])?;
        m.read(child + 0x8058, &mut bytes[8..])?;
    } else {
        // 0198750B..01987559. R14 is settings+A0. The final VINSERTPS
        // zeros lane three even when the previous wind record used it.
        let words = [
            m.u32_at(m.global(0x0d79_bf64))?,
            (m.f32_at(child + 0x8058)? * 0.25).to_bits(),
            (m.f32_at(settings + 0xb0)? * m.f32_at(child + 0x8060)?).to_bits(),
            0,
        ];
        bytes.copy_from_slice(words.map(u32::to_le_bytes).as_flattened());
    }
    // Both producers store the low vector even with a zero C3 semantic.
    m.write(child, &bytes)
}

fn wind_texture(m: &dyn TitleMemory, child: usize) -> Result<Option<(u16, usize)>> {
    let semantic = m.u16_at(child + 0x7ff0)?;
    if semantic == 0 {
        return Ok(None);
    }
    let owner = m.u64_at(child + 0x8038)? as usize;
    ensure!(
        owner != 0,
        "missing wind texture owner for C0 {semantic:#x}"
    );
    let record = m.u64_at(
        owner
            .checked_add(0x28)
            .context("wind texture address overflow")?,
    )?;
    Ok(Some((semantic, record as usize)))
}

pub(super) fn publish(
    ctx: &mut JobCtx<'_>,
    m: &mut dyn TitleMemory,
    settings: usize,
    child: usize,
    wind: bool,
) -> Result<()> {
    update_vector(m, settings, child, wind)?;
    bind_child(ctx, m, child, wind)
}

fn update_projection(m: &mut dyn TitleMemory, child: usize, third: bool) -> Result<()> {
    let (divisor, origin) = if third {
        (0x8088, 0x3f60)
    } else {
        (0x8074, 0x3f50)
    };
    let x = m.f32_at(child + 0x8070)? / m.f32_at(child + divisor)?;
    // 01985B85..01985C33 and 0198623D..019862DE use VRCPPS followed by
    // one refinement. Preserve the two fused operations and their rounding.
    use std::arch::x86_64::{_mm_cvtss_f32, _mm_rcp_ps, _mm_set1_ps};
    // SAFETY: SSE is part of the x86-64 baseline.
    let r = unsafe { _mm_cvtss_f32(_mm_rcp_ps(_mm_set1_ps(x))) };
    let v = (-r).mul_add(r.mul_add(x, -1.0), r);
    let tx = -v.mul_add(0.5, m.f32_at(child + origin)?);
    let ty = -v.mul_add(0.5, m.f32_at(child + origin + 4)?);
    m.write(
        child + 0x10,
        [v, v, tx, ty].map(f32::to_le_bytes).as_flattened(),
    )
}

pub(super) fn project(
    ctx: &mut JobCtx<'_>,
    m: &mut dyn TitleMemory,
    child: usize,
    third: bool,
) -> Result<()> {
    update_projection(m, child, third)?;
    bind_child(ctx, m, child, false)
}

pub(super) fn restore(ctx: &mut JobCtx<'_>, m: &mut dyn TitleMemory, child: usize) -> Result<()> {
    // 019864AF restores the forward transform after the second mip chain.
    let scale = m.f32_at(child + 0x8070)? / m.f32_at(child + 0x8074)?;
    let xy = [
        scale,
        scale,
        scale.mul_add(m.f32_at(child + 0x3f50)?, 0.5),
        scale.mul_add(m.f32_at(child + 0x3f54)?, 0.5),
    ];
    m.write(child + 0x10, xy.map(f32::to_le_bytes).as_flattened())?;
    bind_child(ctx, m, child, false)
}

fn bind_child(ctx: &mut JobCtx<'_>, m: &dyn TitleMemory, child: usize, wind: bool) -> Result<()> {
    let semantic = m.u16_at(child + 0x20)?;
    let texture = if wind {
        wind_texture(m, child)
    } else {
        Ok(None)
    };
    if semantic == 0 && matches!(texture, Ok(None)) {
        return Ok(());
    }
    let tables = &mut ctx
        .services
        .binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
        .context("ripple bind tables")?
        .tables;
    if semantic != 0 {
        let mut record = [0; 32];
        m.read(child, &mut record)?;
        let ring = &mut ctx
            .services
            .constants
            .as_deref_mut()
            .and_then(|c| c.as_any_mut().downcast_mut::<ArenaConstantRing>())
            .context("ripple constant ring")?
            .ring;
        publish_transient(tables, Route::GraphicsOnly, ring, semantic, &record)?;
    }
    if let Some((id, record)) = texture? {
        tables.bind(
            Route::GraphicsOnly,
            SlotClass::C0,
            id,
            Bound::record(record),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn wind_then_items_replace_only_the_low_vector() -> Result<()> {
        let mut m = FakeMemory::default();
        let (settings, child) = (0x1000, 0x2000);
        m.write(child + 16, &[0x5a; 16])?;
        m.put_u64(child + 0x80a0, 0x80000000_7fc00003)?;
        m.put_f32(child + 0x8058, -8.)?;
        m.put_u32(child + 0x805c, 0x12345678)?;
        update_vector(&mut m, settings, child, true)?;
        assert_eq!(m.u64_at(child)?, 0x80000000_7fc00003);
        assert_eq!(m.u64_at(child + 8)?, m.u64_at(child + 0x8058)?);
        m.put_u32(m.global(0x0d79_bf64), 0x80000000)?;
        m.put_f32(settings + 0xb0, 2.5)?;
        m.put_f32(child + 0x8060, 3.)?;
        update_vector(&mut m, settings, child, false)?;
        assert_eq!(m.u32_at(child)?, 0x80000000);
        assert_eq!(m.f32_at(child + 4)?, -2.);
        assert_eq!(m.f32_at(child + 8)?, 7.5);
        assert_eq!(m.u32_at(child + 12)?, 0);
        let mut upper = [0; 16];
        m.read(child + 16, &mut upper)?;
        assert_eq!(upper, [0x5a; 16]);
        Ok(())
    }

    #[test]
    fn projection_picks_stream_divisor_and_origin_preserving_low_vector() -> Result<()> {
        let mut m = FakeMemory::default();
        let child = 0x2000;
        m.write(child, &[0xab; 16])?;
        m.put_f32(child + 0x8070, 4.)?;
        m.put_f32(child + 0x8074, 8.)?;
        m.put_f32(child + 0x8088, 2.)?;
        m.put_f32(child + 0x3f50, 5.)?;
        m.put_f32(child + 0x3f54, -3.)?;
        m.put_f32(child + 0x3f60, 2.)?;
        m.put_f32(child + 0x3f64, -1.)?;
        for (third, expected) in [(false, [2., 2., -6., 2.]), (true, [0.5, 0.5, -2.25, 0.75])] {
            update_projection(&mut m, child, third)?;
            let mut low = [0; 16];
            m.read(child, &mut low)?;
            assert_eq!(low, [0xab; 16]);
            for (lane, value) in expected.into_iter().enumerate() {
                assert!((m.f32_at(child + 0x10 + lane * 4)? - value).abs() < 1e-6);
            }
        }
        Ok(())
    }

    #[test]
    fn wind_texture_uses_child_semantic_and_owner() -> Result<()> {
        let mut m = FakeMemory::default();
        let child = 0x2000;
        assert_eq!(wind_texture(&m, child)?, None);
        m.write(child + 0x7ff0, &0x104u16.to_le_bytes())?;
        assert!(wind_texture(&m, child).is_err());
        m.put_u64(child + 0x8038, 0x3000)?;
        m.put_u64(0x3028, 0x9990)?;
        assert_eq!(wind_texture(&m, child)?, Some((0x104, 0x9990)));
        Ok(())
    }
}
