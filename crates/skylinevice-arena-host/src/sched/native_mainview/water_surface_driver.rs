//! Type 17 scene selection, 0249E0EC and 0249E319..0249E366.
//! Run the stock CPU packer only at the selected compute producer.
use super::{
    water_disturbance,
    water_masked::{Driver, Snapshot},
    water_queue, water_surface_wave,
};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use anyhow::{Context, Result};

// 0615B0B8..0615B129. The timer has the same side effects as 01354B4A.
fn selected(m: &mut dyn TitleMemory, scene: usize) -> Result<bool> {
    let initial = m.u32_at(m.global(0x09C7_A2DC))?;
    // VMOVSS mem clears the upper lanes. VMOVLPS publishes both dwords.
    m.put_u64(
        scene.checked_add(0x18).context("surface origin overflow")?,
        u64::from(initial),
    )?;
    if water_queue::clear(m, true)? {
        return Ok(false);
    }
    let mask = m.u32_at(m.global(0x0DC8_B848))?;
    let list = m.u64_at(
        scene
            .checked_add(0x9D308)
            .context("surface list overflow")?,
    )? as usize;
    let count = if list == 0 {
        0
    } else {
        m.u32_at(list.checked_add(4).context("surface list count overflow")?)?
    };
    Ok((mask & 4) | count != 0)
}

pub(super) fn run(
    m: &mut ImageMemory,
    image: usize,
    tls: usize,
    snapshot: &Snapshot,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    alternate: bool,
) -> Result<()> {
    let Driver::Publish(flags) = &snapshot.driver else {
        return Ok(());
    };
    let base = snapshot.scene;
    m.put_u32(base + 0x441688, *flags)?;
    for (bits, scene) in [(1, base), (6, base + 0x220750)] {
        if flags & bits == 0 || !selected(m, scene)? {
            continue;
        }
        // SAFETY: the live type 17 owner selected this scene on the executing
        // title thread. The original routine owns the lock and the SIMD pack.
        let packed = unsafe { water_disturbance::capture(m, scene) }?;
        // Never put the CPU packer inside observe_once. Only the diagnostic
        // preparation is sampled. A packet does not establish a GPU write.
        let nonempty = !packed.rows.is_empty();
        sv_core::startup_guard_log::observe_once(
            "water surface producer",
            (scene as u64) | u64::from(nonempty),
            || {
                format!(
                    "surface={:?}",
                    water_surface_wave::inspect(m, image, tls, scene, &packed)
                )
            },
        );
        if alternate {
            super::water_surface_record::record(m, image, tls, scene, &packed, ctx)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    #[test]
    fn list_mask_and_expiry_control_surface_packing() -> Result<()> {
        let mut m = FakeMemory::default();
        let scene = 0x200000;
        m.put_u32(m.g(0x09C7_A2DC), 0x3f800000)?;
        m.put_u32(m.g(0x0E79_9610), 7)?;
        m.put_u8(m.g(0x0BF6_DB84), 0)?;
        m.put_u32(m.g(0x0DC8_B848), 3)?;
        m.put_u64(scene + 0x9D308, 0)?;
        m.put_u64(scene + 0x18, u64::MAX)?;
        assert!(!selected(&mut m, scene)?);
        assert_eq!(m.u64_at(scene + 0x18)?, 0x3f800000);
        assert_eq!(m.u32_at(m.g(0x0BF6_DB88))?, 7);
        m.put_u32(m.g(0x0DC8_B848), 4)?;
        assert!(selected(&mut m, scene)?);
        m.put_u32(m.g(0x0DC8_B848), 0)?;
        m.put_u64(scene + 0x9D308, 0x5000)?;
        m.put_u32(0x5004, 1)?;
        assert!(selected(&mut m, scene)?);
        m.put_u8(m.g(0x0BF6_DB84), 1)?;
        m.put_u8(m.g(0x0B17_76A8), 1)?;
        m.put_u32(m.g(0x0E79_9610), 7 + 0x1389)?;
        assert!(!selected(&mut m, scene)?);
        assert_eq!(m.u8_at(m.g(0x0B17_76A9))?, 1);
        Ok(())
    }
}
