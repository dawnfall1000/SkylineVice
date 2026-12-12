//! Job 65 list-local camera activation. Publish the selected camera inside
//! the recording scope and restore the caller's TLS after list traversal.
use super::TitleMemory;
use crate::native_geometry::title_mem::{guest_tls, tls};
use anyhow::{Context, Result, ensure};
use sv_core::startup_guard_log::observe_once;

struct Scope<'a> {
    mem: &'a mut dyn TitleMemory,
    tls: usize,
    owner: u64,
    axis: u8,
    marker: u32,
    selector: u32,
    active: bool,
}

impl Scope<'_> {
    fn restore(&mut self) -> Result<()> {
        // 02E369C2/C9, 02E36BF0. Restore even a nested caller's prior owner.
        // Attempt every store even if an earlier one failed.
        let selector = self.mem.put_u32(self.tls - 4816, self.selector);
        let marker = self.mem.put_u32(self.tls - tls::MAIN_VIEW, self.marker);
        let axis = self.mem.put_u8(self.tls - 2624, self.axis);
        let owner = self.mem.put_u64(self.tls - 32, self.owner);
        selector.and(marker).and(axis).and(owner)?;
        self.active = false;
        Ok(())
    }
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        if self.active {
            let _ = self.restore();
        }
    }
}

fn planes(mem: &dyn TitleMemory, camera: usize) -> Result<[[f32; 4]; 4]> {
    let mut values = [[0.; 4]; 4];
    for (i, row) in values.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = mem.f32_at(camera + 0x510 + 16 * i + 4 * j)?;
        }
    }
    Ok(values)
}

pub(super) fn with_camera(
    mem: &mut dyn TitleMemory,
    phase: usize,
    flags: u32,
    publish: impl FnOnce(&dyn TitleMemory, usize) -> Result<()>,
    visit: impl FnOnce(&dyn TitleMemory) -> Result<()>,
) -> Result<()> {
    if flags & 7 == 0 {
        return Ok(());
    }
    let Some(tls) = guest_tls() else {
        return visit(mem);
    };
    ensure!(tls >= 4816, "invalid depth camera TLS");
    let lane = mem.u8_at(tls - tls::LANE)?;
    // 02E35E0E/36 selects the resident camera embedded in this phase.
    let camera = phase
        .checked_add(0x7c0 + usize::from(lane) * 0x730)
        .context("depth camera offset overflow")?;
    let axis = mem.u8_at(
        camera
            .checked_add(0x6cc)
            .context("depth camera axis overflow")?,
    )?;
    let mut scope = Scope {
        tls,
        owner: mem.u64_at(tls - 32)?,
        axis: mem.u8_at(tls - 2624)?,
        marker: mem.u32_at(tls - tls::MAIN_VIEW)?,
        selector: mem.u32_at(tls - 4816)?,
        mem,
        active: true,
    };
    // 011E6BF1/011E6C11 select the owner and axis before publication.
    scope.mem.put_u64(tls - 32, camera as u64)?;
    scope.mem.put_u8(tls - 2624, axis)?;
    if let Err(error) = publish(scope.mem, camera) {
        // The CPU list walk issues no GPU draws and needs no constant binding.
        observe_once("job65 depth camera publication failed", lane.into(), || {
            format!("phase={phase:#x} flags={flags:#x} lane={lane} camera={camera:#x} axis={axis}: {error:#}")
        });
    }
    // 02E364CE/D8 select the main view and all models for list traversal.
    scope.mem.put_u32(tls - tls::MAIN_VIEW, 1)?;
    scope.mem.put_u32(tls - 4816, 3)?;
    let result = visit(scope.mem);
    scope.restore()?;
    observe_once("job65 depth camera", lane.into(), || {
        let values = planes(scope.mem, camera);
        let bits = values
            .as_ref()
            .map(|rows| rows.map(|row| row.map(f32::to_bits)));
        // 011E74CB takes the ordinary T/P path for mode 1 only.
        let mode = camera
            .checked_add(0x716)
            .context("camera mode overflow")
            .and_then(|at| scope.mem.u8_at(at));
        let mask_last = scope.mem.u32_at(camera + 0x6c0);
        let dirty = scope.mem.u32_at(camera + 0x6c4);
        let enabled = scope.mem.u32_at(camera + 0x6c8);
        format!(
            "phase={phase:#x} lane={lane} camera={camera:#x} axis={axis} mode716={mode:02x?} mask_last={mask_last:08x?} dirty={dirty:08x?} enabled={enabled:08x?} planes={values:?} plane_bits={bits:08x?} retired restored_owner={:#x} previous_selector={}",
            scope.owner, scope.selector
        )
    });
    result
}

#[cfg(test)]
mod tests {
    use super::super::{depth_materials, depth_models::Span};
    use super::*;
    use crate::native_geometry::title_mem::{FakeMemory, set_guest_tls};

    const TLS: usize = 0x20000;
    const PHASE: usize = 0x50000;
    const CAMERA: usize = PHASE + 0x7c0 + 2 * 0x730;

    struct ResetTls(usize);
    impl Drop for ResetTls {
        fn drop(&mut self) {
            set_guest_tls(self.0);
        }
    }

    fn fixture() -> Result<(ResetTls, FakeMemory)> {
        let reset = ResetTls(guest_tls().unwrap_or_default());
        set_guest_tls(TLS);
        let mut m = FakeMemory::default();
        m.put_u8(TLS - tls::LANE, 2)?;
        m.put_u8(CAMERA + 0x6cc, 9)?;
        m.put_u64(TLS - 32, 0x31000)?;
        m.put_u8(TLS - 2624, 7)?;
        m.put_u32(TLS - tls::MAIN_VIEW, 5)?;
        m.put_u32(TLS - 4816, 4)?;
        Ok((reset, m))
    }

    fn no_publish(_: &dyn TitleMemory, _: usize) -> Result<()> {
        Ok(())
    }

    fn restored(m: &FakeMemory) -> Result<()> {
        assert_eq!(m.u64_at(TLS - 32)?, 0x31000);
        assert_eq!(m.u8_at(TLS - 2624)?, 7);
        assert_eq!(m.u32_at(TLS - tls::MAIN_VIEW)?, 5);
        assert_eq!(m.u32_at(TLS - 4816)?, 4);
        Ok(())
    }

    #[test]
    fn resident_lane_and_bounds_classifier_ignore_stale_camera_planes() -> Result<()> {
        let (_reset, mut m) = fixture()?;
        let model = 0x90000;
        m.put_u64(TLS - 4808, m.g(0x002e_1f30) as u64)?;
        m.put_u8(model + 0x34, 2)?;
        m.put_u64(model + 0x18, 0xa0000)?;
        let proxy = 0xb0000;
        for axis in 0..3 {
            m.put_f32(proxy + 0x40 + 20 * axis, 1.)?;
        }
        // Stale W=+1 admits both corners. X=1 and translation -2 yield
        // local W=-2 at the proxy, so the model must instead be rejected.
        m.put_f32(CAMERA + 0x540, 1.)?;
        m.put_f32(CAMERA + 0x5c0, 1.)?;
        m.put_f32(proxy + 0x70, -2.)?;
        with_camera(&mut m, PHASE, 0x1a, no_publish, |mem| {
            assert_eq!(mem.u64_at(TLS - 32)?, CAMERA as u64);
            assert_eq!(mem.u8_at(TLS - 2624)?, 9);
            assert_eq!(mem.u32_at(TLS - tls::MAIN_VIEW)?, 1);
            assert_eq!(mem.u32_at(TLS - 4816)?, 3);
            let mut summary = depth_materials::Summary::default();
            summary.capture(
                mem,
                proxy,
                0x80000,
                0x201,
                &[Span {
                    model,
                    start: 0,
                    end: 1,
                    mode: 0,
                }],
            );
            let mut line = String::new();
            summary.describe(&mut line);
            assert!(line.contains("models=[1, 0, 0]"), "{line}");
            assert_eq!(mem.f32_at(CAMERA + 0x540)?, 1.);
            Ok(())
        })?;
        restored(&m)
    }

    #[test]
    fn failed_camera_publication_precedes_selector_and_preserves_traversal_and_cleanup() -> Result<()> {
        let (_reset, mut m) = fixture()?;
        let published = std::cell::Cell::new(false);
        let mut visited = false;
        with_camera(
            &mut m,
            PHASE,
            1,
            |mem, camera| {
                assert_eq!(camera, CAMERA);
                assert_eq!(mem.u64_at(TLS - 32)?, camera as u64);
                assert_eq!(mem.u8_at(TLS - 2624)?, 9);
                assert_eq!(mem.u32_at(TLS - tls::MAIN_VIEW)?, 5);
                assert_eq!(mem.u32_at(TLS - 4816)?, 4);
                published.set(true);
                anyhow::bail!("fixture publication failed")
            },
            |mem| {
                assert!(published.get());
                assert_eq!(mem.u32_at(TLS - tls::MAIN_VIEW)?, 1);
                assert_eq!(mem.u32_at(TLS - 4816)?, 3);
                visited = true;
                Ok(())
            },
        )?;
        assert!(visited);
        restored(&m)
    }

    #[test]
    fn restore_prior_owner_on_error_and_unwind() -> Result<()> {
        let (_reset, mut m) = fixture()?;
        assert!(with_camera(&mut m, PHASE, 1, no_publish, |_| anyhow::bail!("visit failed")).is_err());
        restored(&m)?;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = with_camera(&mut m, PHASE, 4, no_publish, |_| panic!("visit unwound"));
        }));
        assert!(result.is_err());
        restored(&m)
    }

    #[test]
    fn no_lists_and_missing_tls() -> Result<()> {
        let (_reset, mut m) = fixture()?;
        with_camera(&mut m, usize::MAX, 0x18, |_, _| unreachable!(), |_| unreachable!())?;
        restored(&m)?;
        set_guest_tls(0);
        let mut visited = false;
        with_camera(&mut m, usize::MAX, 2, |_, _| unreachable!(), |_| {
            visited = true;
            Ok(())
        })?;
        assert!(visited);
        restored(&m)
    }
}
