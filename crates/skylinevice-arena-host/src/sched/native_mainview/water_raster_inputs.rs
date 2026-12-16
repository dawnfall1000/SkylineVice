//! 065143DD calls 062D9FD0 after patch culling. Publish the raster inputs
//! in engine order, stopping before either unsupported queued draw path.
use super::{
    services::{ArenaBindTables, ArenaConstantRing},
    water_patch_camera, water_patch_constants, water_patch_inputs, water_row_grid,
};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_frame::frame_graph::{JobCtx, JobServices};
use sv_prim::bind_tables::{Bound, Route, SlotClass, publish_transient};

fn declare_alias(
    m: &dyn TitleMemory,
    view: usize,
    kind: u32,
    mut emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<()> {
    if view == 0 {
        return Ok(());
    }
    view.checked_add(0x18)
        .context("water raster alias overflow")?;
    let root = m.u64_at(view + 8)? as usize;
    if root == 0 {
        return Ok(());
    }
    let id = m.u16_at(root.checked_add(0x12).context("water raster resource id")?)?;
    if id.wrapping_sub(1) < m.u16_at(m.global(0x0E7B_BC50))? {
        let span = u64::from(m.u32_at(view + 0x12)?) | (u64::from(m.u16_at(view + 0x16)?) << 32);
        emit(root as u64, span, kind)?;
    }
    Ok(())
}

fn raster_constants(m: &dyn TitleMemory) -> Result<[u32; 64]> {
    let camera = water_patch_camera::source(m)?;
    let mut words = water_patch_constants::pack(m, camera, [[0; 4]; 6], [0, 0], false)?;
    // The raster call to 062CF030 clears ECX at 062DA12F. Generation and
    // culling share the same packer with ECX=1.
    words[7] = 0;
    Ok(words)
}

pub(super) fn publish(
    m: &dyn TitleMemory,
    _image: usize,
    tls: usize,
    ctx: &mut JobCtx<'_>,
    receiver: usize,
) -> Result<()> {
    ctx.sync_deferred();
    let JobServices {
        binds,
        constants,
        declare,
        ..
    } = &mut ctx.services;
    let tables = &mut binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
        .context("water raster tables")?
        .tables;
    let accesses = declare.as_mut().context("water raster declarations")?;
    let id = |va| m.u16_at(m.global(va));
    water_row_grid::declare(m, tls, |key, range, kind| {
        accesses.declare_title(0, key, range, kind)
    })?;
    // 062DA017..062DA0D6 declares the same alias twice before its C12 bind.
    let alias = m.global_ptr(0x0BF6_9280)?;
    for _ in 0..2 {
        declare_alias(m, alias, 0x85, |key, range, kind| {
            accesses.declare_title(1, key, range, kind)
        })?;
    }
    tables.bind(
        Route::GraphicsOnly,
        SlotClass::C12,
        id(0x0B3D_39BC)?,
        Bound::record(alias),
    )?;
    let f = id(0x0B3D_39C2)?;
    if f != 0 {
        let ring = &mut constants
            .as_deref_mut()
            .and_then(|r| r.as_any_mut().downcast_mut::<ArenaConstantRing>())
            .context("water raster constant ring")?
            .ring;
        publish_transient(
            tables,
            Route::GraphicsOnly,
            ring,
            f,
            raster_constants(m)?.map(u32::to_le_bytes).as_flattened(),
        )?;
    }
    let at = |offset| {
        receiver
            .checked_add(offset)
            .context("water raster receiver overflow")
    };
    let queued = m.u32_at(at(0x108)?)?;
    ensure!(queued == 0, "062DAE60 water raster queued draws: {queued}");
    // 062DB71E still clears the C3 slot on the empty queue arm.
    tables.bind_null(Route::GraphicsOnly, SlotClass::C3, id(0x0B3D_3AE6)?)?;
    let first = m.u32_at(at(0x2120)?)?;
    let second = m.u32_at(at(0x2938)?)?;
    ensure!(
        first.wrapping_add(second) == 0,
        "062DA5C8 water raster queued draws: {first} + {second}"
    );
    if m.u32_at(at(0x4C)?)? != 0 {
        water_patch_inputs::publish_rotating(m, tls, receiver, tables, |key, range, kind| {
            accesses.declare_title(0, key, range, kind)
        })?;
    } else {
        return Ok(());
    }
    let root = m.u64_at(at(0xB0)?)? as usize;
    let read = m.u64_at(
        root.checked_add(0x28)
            .context("water raster read view overflow")?,
    )? as usize;
    let mut emit = |key, range, kind| accesses.declare_title(1, key, range, kind);
    declare_alias(m, read, 0x83, &mut emit)?;
    tables.bind(
        Route::GraphicsOnly,
        SlotClass::C0,
        id(0x0B3D_39A2)?,
        Bound::record(read),
    )?;
    declare_alias(m, m.u64_at(at(0xD8)?)? as usize, 0x86, emit)
}

// The optional second draw is selected by the original ESI argument,
// receiver+44h and the nonempty list at (receiver+8)+14h.
pub(super) fn secondary_span(
    m: &dyn TitleMemory,
    receiver: usize,
    enabled: u8,
) -> Result<Option<(u32, u32)>> {
    if enabled == 0 {
        return Ok(None);
    }
    receiver.checked_add(0x47).context("water secondary receiver overflow")?;
    let count = m.u32_at(receiver + 0x44)?;
    if count == 0 || m.u32_at(receiver + 0x1c)? == 0 {
        return Ok(None);
    }
    Ok(Some((m.u32_at(receiver + 0x40)?, count)))
}

pub(super) fn finish(
    m: &dyn TitleMemory,
    tables: &mut sv_prim::bind_tables::BindTables,
) -> Result<()> {
    let id = m.u16_at(m.global(0x0B3D_39C2))?;
    if id != 0 {
        tables.bind_null(Route::GraphicsOnly, SlotClass::C3, id)?;
    }
    // 01202760 invalidates frame bindings. The native pipeline and pass
    // are scoped to this draw and leave no console state pointer to reset.
    tables.mark_frame_dirty();
    let active = m.global_ptr(0x0BF6_8970)?;
    let vptr = m.u64_at(active)? as usize;
    let leave = m.u64_at(vptr + 0x68)? as usize;
    ensure!(
        leave == m.global(0x12D0),
        "water leave callback needs owner at {leave:#x}"
    );
    Ok(())
}

#[test]
fn secondary_draw_requires_enabled_nonempty_list() -> Result<()> {
    use crate::native_geometry::title_mem::FakeMemory;
    let mut m = FakeMemory::default();
    let r = 0x10000;
    assert_eq!(secondary_span(&m, usize::MAX, 0)?, None);
    m.put_u32(r + 0x40, 127)?;
    m.put_u32(r + 0x1c, 2)?;
    m.put_u32(r + 0x44, 0)?;
    assert_eq!(secondary_span(&m, r, 1)?, None);
    m.put_u32(r + 0x44, 1)?;
    m.put_u32(r + 0x1c, 0)?;
    assert_eq!(secondary_span(&m, r, 1)?, None);
    m.put_u32(r + 0x1c, 2)?;
    assert_eq!(secondary_span(&m, r, 0)?, None);
    assert_eq!(secondary_span(&m, r, 1)?, Some((127, 1)));
    m.put_u32(r + 0x40, 0)?;
    m.put_u32(r + 0x44, 6)?;
    assert_eq!(secondary_span(&m, r, 2)?, Some((0, 6)));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn alias_uses_registered_root_and_preserves_exact_48_bit_range() -> Result<()> {
        let mut m = FakeMemory::default();
        let view = 0x20000;
        let root = 0x3_0000_0000;
        m.put_u64(view + 8, root)?;
        m.put_u64(view + 0x12, 0xABCD_9876_5432_10FE)?;
        m.write(m.g(0x0E7B_BC50), &2u16.to_le_bytes())?;
        let mut entries = vec![];
        for id in [0u16, 2, 3] {
            m.write(root as usize + 0x12, &id.to_le_bytes())?;
            for kind in [0x85, 0x85, 0x83, 0x86] {
                declare_alias(&m, view, kind, |key, span, access| {
                    entries.push((key, span, access));
                    Ok(())
                })?;
            }
        }
        assert_eq!(
            entries,
            [0x85, 0x85, 0x83, 0x86].map(|kind| (root, 0x9876_5432_10FE, kind))
        );
        Ok(())
    }

    #[test]
    fn raster_uses_selected_camera_and_zero_ecx() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0BF6_9318), 0x30000)?;
        m.put_u32(m.g(0x0E6B_6FEC), 1)?;
        let camera = m.g(0x0DCC_8350) + 0x730;
        m.put_u32(camera + 0x6D4, 17)?;
        let mut expected = water_patch_constants::pack(&m, camera, [[0; 4]; 6], [0; 2], false)?;
        assert_eq!(expected[7], 1);
        expected[7] = 0;
        assert_eq!(raster_constants(&m)?, expected);
        Ok(())
    }
}
