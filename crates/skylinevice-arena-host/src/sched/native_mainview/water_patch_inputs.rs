//! Main water patch reads before reset. 062D9A52..6A passes receiver+8
//! and the second object selected by the global owner at +C158.
use super::water_inputs;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const SEMANTICS: [u32; 5] = [
    0x0B3D_399A,
    0x0B3D_399C,
    0x0B3D_399E,
    0x0B3D_39A0,
    0x0B3D_3998,
];

fn pointer(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    ensure!(base != 0, "missing link at +{offset:#x}");
    base.checked_add(offset + 7)
        .context("patch pointer overflow")?;
    Ok(m.u64_at(base + offset)? as usize)
}

fn root(m: &dyn TitleMemory, tls: usize, receiver: usize, i: usize) -> Result<usize> {
    // 062CED50..062CF012 call 0021EC00 on four shells. The later
    // 062CE21C argument is already a texture, even when its +8 is populated.
    let shell = match i {
        0 => pointer(m, receiver, 0x10)?,
        1 => {
            let second = pointer(m, m.global_ptr(0x0C14_EF98)?, 0xC158)?;
            pointer(m, second, 0)?
        }
        2 => pointer(m, receiver, 0x20)?,
        3 => pointer(m, receiver, 0x30)?,
        _ => return pointer(m, receiver, 0x50),
    };
    shell.checked_add(0x27).context("patch shell overflow")?;
    water_inputs::rotating_pointer(m, tls, shell)
}

pub(super) fn publish(
    m: &dyn TitleMemory,
    tls: usize,
    receiver: usize,
    t: &mut BindTables,
    emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<[usize; 5]> {
    publish_inputs(m, tls, receiver, t, emit)
}

/// 062CF3B0 calls 062CED50 after the cull reset. Only the main patch
/// caller follows those four rotating inputs with the direct texture.
pub(super) fn publish_rotating(
    m: &dyn TitleMemory,
    tls: usize,
    receiver: usize,
    t: &mut BindTables,
    emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<[usize; 4]> {
    publish_inputs(m, tls, receiver, t, emit)
}

fn publish_inputs<const N: usize>(
    m: &dyn TitleMemory,
    tls: usize,
    receiver: usize,
    t: &mut BindTables,
    mut emit: impl FnMut(u64, u64, u32) -> Result<()>,
) -> Result<[usize; N]> {
    let mut failures = Vec::new();
    let mut roots = [0; N];
    let mut views = [0; N];
    let mut ids = [0; N];
    let mut registrations = [0; N];
    let capacity = m.u16_at(m.global(0x0E7B_BC50));
    for (i, semantic) in SEMANTICS.into_iter().take(N).enumerate() {
        match m.u16_at(m.global(semantic)) {
            Ok(id) if usize::from(id >> 2) < SlotClass::C0.slots() => ids[i] = id,
            Ok(id) => failures.push(format!("{semantic:08X} invalid C0 id {id:#x}")),
            Err(e) => failures.push(format!("{semantic:08X} semantic: {e:#}")),
        }
        let texture = match root(m, tls, receiver, i) {
            Ok(value) if value != 0 => value,
            Ok(_) => {
                failures.push(format!("{semantic:08X} missing root"));
                continue;
            }
            Err(e) => {
                failures.push(format!("{semantic:08X} root: {e:#}"));
                continue;
            }
        };
        roots[i] = texture;
        match texture
            .checked_add(0x13)
            .context("registration overflow")
            .and_then(|_| m.u16_at(texture + 0x12))
        {
            Ok(id) => registrations[i] = id,
            Err(e) => failures.push(format!("{semantic:08X} registration: {e:#}")),
        }
        match pointer(m, texture, 0x28) {
            Ok(view) => views[i] = view,
            Err(e) => failures.push(format!("{semantic:08X} view: {e:#}")),
        }
    }
    if let Err(e) = &capacity {
        failures.push(format!("registration capacity: {e:#}"));
    }
    ensure!(
        failures.is_empty(),
        "water patch inputs {} roots={roots:x?} views={views:x?}",
        failures.join(", ")
    );
    let capacity = capacity?;
    for (texture, id) in roots.into_iter().zip(registrations) {
        if id.wrapping_sub(1) < capacity {
            emit(texture as u64, 0xffff_ffff_ffff, 0x83)?;
        }
    }
    for (id, view) in ids.into_iter().zip(views) {
        t.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::record(view))?;
    }
    Ok(views)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10000;
    const RECEIVER: usize = 0x20000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0E7C_53BC), 1)?;
        m.write(m.g(0x0E7B_BC50), &2u16.to_le_bytes())?;
        m.put_u64(m.g(0x0C14_EF98), 0x30000)?;
        m.put_u64(0x3C158, 0x40000)?;
        for (i, address) in [0x20010, 0x40000, 0x20020, 0x20030, 0x20050]
            .into_iter()
            .enumerate()
        {
            let shell = 0x50000 + i * 0x100;
            let texture = 0x60000 + i * 0x100;
            if i < 4 {
                m.put_u64(address, shell as u64)?;
                m.put_u64(shell + 8, texture as u64)?;
            } else {
                m.put_u64(address, texture as u64)?;
            }
            m.write(texture + 0x12, &[1u16, 2, 0, 3, 1][i].to_le_bytes())?;
            m.put_u64(texture + 0x28, 0x70000 + i as u64)?;
            let cell = [
                0x0B3D_399A,
                0x0B3D_399C,
                0x0B3D_399E,
                0x0B3D_39A0,
                0x0B3D_3998,
            ][i];
            m.write(m.g(cell), &(((i as u16 + 1) << 2) | 3).to_le_bytes())?;
        }
        Ok(m)
    }

    #[test]
    fn patch_declares_registered_roots_and_binds_all_five_graphics_views() -> Result<()> {
        let m = fixture()?;
        let mut t = BindTables::new(true);
        let mut seen = Vec::new();
        let views = publish(&m, TLS, RECEIVER, &mut t, |root, range, access| {
            seen.push((root, range, access));
            Ok(())
        })?;
        assert_eq!(
            seen,
            [0x60000u64, 0x60100, 0x60400].map(|r| (r, 0xffff_ffff_ffffu64, 0x83u32))
        );
        assert_eq!(views, [0x70000, 0x70001, 0x70002, 0x70003, 0x70004]);
        for (i, view) in views.into_iter().enumerate() {
            assert_eq!(t.gfx.get(SlotClass::C0, i + 1).unwrap().word(), view);
            assert_eq!(
                t.compute
                    .as_ref()
                    .unwrap()
                    .get(SlotClass::C0, i + 1)
                    .unwrap()
                    .word(),
                0
            );
        }
        Ok(())
    }

    #[test]
    fn cull_reads_only_the_four_rotating_inputs() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(RECEIVER + 0x50, u64::MAX)?;
        m.write(m.g(0x0B3D_3998), &u16::MAX.to_le_bytes())?;
        let mut t = BindTables::new(false);
        t.bind(
            Route::GraphicsOnly,
            SlotClass::C0,
            5 << 2,
            Bound::record(0x80000),
        )?;
        let mut seen = Vec::new();
        let views = publish_rotating(&m, TLS, RECEIVER, &mut t, |root, _, _| {
            seen.push(root);
            Ok(())
        })?;
        assert_eq!(seen, [0x60000, 0x60100]);
        assert_eq!(views, [0x70000, 0x70001, 0x70002, 0x70003]);
        for (i, view) in views.into_iter().enumerate() {
            assert_eq!(t.gfx.get(SlotClass::C0, i + 1).unwrap().word(), view);
        }
        assert_eq!(t.gfx.get(SlotClass::C0, 5).unwrap().word(), 0x80000);
        Ok(())
    }

    #[test]
    fn patch_keeps_repeated_reads_and_last_graphics_binding() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(0x50108, 0x60000)?;
        m.write(m.g(0x0B3D_3998), &4u16.to_le_bytes())?;
        let mut t = BindTables::new(false);
        let mut seen = Vec::new();
        publish(&m, TLS, RECEIVER, &mut t, |root, _, _| {
            seen.push(root);
            Ok(())
        })?;
        assert_eq!(seen, [0x60000, 0x60000, 0x60400]);
        assert_eq!(t.gfx.get(SlotClass::C0, 1).unwrap().word(), 0x70004);
        Ok(())
    }

    #[test]
    fn patch_collects_missing_inputs_before_any_publication() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(0x3C158, 0)?;
        m.put_u64(0x50208, 0)?;
        m.put_u64(0x20050, 0)?;
        let mut t = BindTables::new(false);
        let err = publish(&m, TLS, RECEIVER, &mut t, |_, _, _| panic!("early emit")).unwrap_err();
        for name in ["0B3D399C", "0B3D399E", "0B3D3998"] {
            assert!(err.to_string().contains(name));
        }
        assert_eq!(t.gfx.get(SlotClass::C0, 1).unwrap().word(), 0);
        Ok(())
    }
}
