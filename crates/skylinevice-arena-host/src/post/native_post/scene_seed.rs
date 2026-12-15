//! Original scene tuple at RSP+2E0. Save both pairs at 038389B7, before
//! row 9. D/E are transient, so resolve them at their first range (143).
//! This only publishes resource identities. A PO that skipped its draw
//! cannot advance the tuple or certify that the colour is complete.
use super::{
    frame_contract::{PostFrame, PostTuple, TargetRef},
    live_env, scene_alias, scene_pair,
};
use crate::native_geometry::title_mem::{ImageMemory, PE_BIAS, TitleMemory};
use anyhow::{Context, Result, ensure};
use ash::vk;

fn secondary(
    image: usize,
    mem: &dyn TitleMemory,
    frame: &PostFrame,
    d: usize,
) -> Result<TargetRef> {
    ensure!(d != 0, "missing BF0F148 wrapper");
    let backing = mem.u64_at(d.checked_add(8).context("scene D backing overflow")?)? as usize;
    let k = sv_prim::startup_prim_keyedtarget::factory_view_facts(image, backing, d)?
        .with_context(|| format!("missing scene D {d:#x} backing {backing:#x}"))?;
    // 03FD12A9..12D4, factory return at 03FD12C8.
    ensure!(
        k.info.key == 0x00a4008f && k.info.format == vk::Format::R16G16B16A16_SFLOAT,
        "scene D key {:#x} format {:?}",
        k.info.key,
        k.info.format
    );
    let epoch = frame.frame.device_epoch;
    let target = live_env::keyed_views(epoch, d, backing, k)
        .sampled
        .context("scene D is not sampled")?;
    target.validate(epoch)?;
    Ok(target)
}

fn save(frame: &mut PostFrame, mem: &dyn TitleMemory) -> Result<()> {
    frame.state.scene = PostTuple::default();
    let pair = |va| -> Result<[usize; 2]> { Ok([mem.global_ptr(va)?, mem.global_ptr(va + 8)?]) };
    let ab = pair(super::job15::RETAIL_SCENE_COLOR_ATTACHMENT)
        .and_then(|[a, b]| scene_pair::acquire(frame, a, b));
    let de = pair(0x0BF0_F148);
    frame.state.pending_scene_pair = de.as_ref().ok().copied();
    let (a, b) = ab?;
    frame.state.scene.a = Some(a);
    frame.state.scene.b = Some(b);
    de.map(|_| ())
}

fn resolve(image: usize, frame: &mut PostFrame, mem: &dyn TitleMemory) -> Result<()> {
    let [d, e] = frame
        .state
        .pending_scene_pair
        .take()
        .context("missing saved scene D/E")?;
    let target = secondary(image, mem, frame, d)?;
    let alias = scene_alias::acquire(image, &target, e);
    frame.state.scene.d = Some(target);
    frame.state.scene.e = Some(alias?);
    Ok(())
}

pub(super) fn publish(image: usize, seq: u16, frame: &mut PostFrame) {
    let result = ImageMemory::live().and_then(|mem| {
        ensure!(mem.global(0) == image + PE_BIAS, "post image changed");
        match seq {
            9 => save(frame, &mem),
            54 => resolve(image, frame, &mem),
            _ => unreachable!(),
        }
    });
    let s = &frame.state.scene;
    let ids = [&s.a, &s.b, &s.d, &s.e].map(|t| t.as_ref().map(|t| t.engine_view_identity));
    let key = ids
        .iter()
        .fold(u64::from(seq), |n, t| n * 2 + u64::from(t.is_some()));
    sv_core::startup_guard_log::observe_once("post scene tuple", key, || {
        format!("scene seq={seq} A/B/D/E={ids:#x?} result={result:?}")
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn unavailable_primary_does_not_discard_secondary_or_reread_cells() -> Result<()> {
        let mut frame = super::super::job30_tests::mock_frame(15);
        frame.state.scene.g = Some(frame.state.selected_primary.clone());
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0BF0_F148), 0x1110)?;
        m.put_u64(m.g(0x0BF0_F150), 0x2220)?;
        assert!(save(&mut frame, &m).is_err());
        m.put_u64(m.g(0x0BF0_F148), 0x3330)?;
        assert_eq!(frame.state.pending_scene_pair, Some([0x1110, 0x2220]));
        assert!(frame.state.scene.source().is_err());
        assert!(resolve(1, &mut frame, &m).is_err());
        assert!(frame.state.pending_scene_pair.is_none());
        Ok(())
    }
}
