//! 013541B0 optional target resets. The active simulation branches have
//! distinct writers. Never publish a clear for those branches.
use super::{services, water_inputs, water_surface_clear};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Mutex;
use sv_frame::FrameGeneration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Dependency {
    image: usize,
    ticket: usize,
    frame: FrameGeneration,
    command: vk::CommandBuffer,
}

// The inline and split routes share the same primary. This associates only
// the ordered sub-operation with its producer. It does not signal a job.
static EARLY: Mutex<Option<Dependency>> = Mutex::new(None);

fn dependency(image: usize, ticket: usize) -> Result<Dependency> {
    let mut id = None;
    services::with_job_recording(&mut |rec| {
        id = Some(Dependency {
            image,
            ticket,
            frame: rec.key.context("missing water queue generation")?,
            command: rec.command,
        });
        Ok(())
    })?;
    id.context("missing water queue recording")
}

pub(super) fn previous(image: usize, ticket: usize) -> Result<()> {
    let id = dependency(image, ticket)?;
    *EARLY
        .lock()
        .map_err(|_| anyhow::anyhow!("water queue lock poisoned"))? = Some(id);
    Ok(())
}

// 01354B4A and 01354C3D. A disabled timer refreshes the timestamp.
// The signed comparison follows a wrapping 32-bit subtraction.
pub(super) fn clear(m: &mut dyn TitleMemory, enabled: bool) -> Result<bool> {
    if !enabled {
        return Ok(true);
    }
    let now = m.u32_at(m.global(0x0E79_9610))?;
    let timer = m.u8_at(m.global(0x0BF6_DB84))?;
    let last = m.global(0x0BF6_DB88);
    let force = m.global(0x0B17_76A9);
    if timer == 0 {
        m.put_u32(last, now)?;
        m.put_u8(force, 0)?;
        return Ok(false);
    }
    let elapsed = now.wrapping_sub(m.u32_at(last)?) as i32;
    m.put_u8(force, 1)?;
    Ok(elapsed >= 0x1389 && timer & m.u8_at(m.global(0x0B17_76A8))? & 1 != 0)
}

fn select(m: &mut dyn TitleMemory, tls: usize) -> Result<(u32, Vec<(u32, usize)>)> {
    let parity = m.u32_at(m.global(0x0BF5_F4F4))?;
    let lane = 1u32.checked_sub(parity).context("water queue parity")? as usize;
    let mut targets = Vec::new();
    let mut selected = 0;
    for (bit, base) in [(2, 0x0BF6_E240), (1, 0x0BF6_E140)] {
        let owner = water_inputs::scene_member(m, tls, 0)?;
        ensure!(owner != 0, "missing water queue scene");
        let pending = m.u8_at(
            owner
                .checked_add(8 + 4 * lane)
                .context("queue scene overflow")?,
        )?;
        if clear(m, pending & bit != 0)? {
            selected |= bit;
            for cell in [base, base + 16, base + 32] {
                let wrapper = m.global_ptr(cell)?;
                if wrapper != 0 {
                    targets.push((cell, wrapper));
                }
            }
        }
    }
    Ok((u32::from(selected), targets))
}

pub(super) fn record(
    m: &mut dyn TitleMemory,
    image: usize,
    tls: usize,
    wait: Option<usize>,
) -> Result<()> {
    if let Some(ticket) = wait {
        let id = dependency(image, ticket)?;
        let mut slot = EARLY
            .lock()
            .map_err(|_| anyhow::anyhow!("water queue lock poisoned"))?;
        ensure!(
            slot.as_ref() == Some(&id),
            "water queue dependency {id:?} missing, previous {slot:?}"
        );
        slot.take();
    }
    let (mask, targets) = select(m, tls)?;
    water_surface_clear::triplets(m, image, &targets)?;
    sv_core::startup_guard_log::observe_once("water queue triplets", u64::from(mask), || {
        format!("013541B0 wait={wait:x?} clear_mask={mask} targets={targets:x?}")
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::{FakeMemory, tls};

    #[test]
    fn opposite_lane_and_both_triplets_preserve_call_order() -> Result<()> {
        let mut m = FakeMemory::default();
        let base = 0x3000;
        m.put_u8(base - tls::THREAD_FLAGS, 2)?;
        m.put_u32(m.g(0x0BF5_F4F4), 0)?;
        m.put_u64(m.g(0x0B3D_31E0 + 24), 0x5000)?;
        m.put_u8(0x500c, 0)?;
        for cell in [
            0x0BF6_E140,
            0x0BF6_E150,
            0x0BF6_E160,
            0x0BF6_E240,
            0x0BF6_E250,
            0x0BF6_E260,
        ] {
            m.put_u64(m.g(cell), u64::from(cell & 0x1f0))?;
        }
        m.put_u64(m.g(0x0BF6_E250), 0)?;
        let (mask, targets) = select(&mut m, base)?;
        assert_eq!(mask, 3);
        assert_eq!(
            targets.iter().map(|t| t.0).collect::<Vec<_>>(),
            [
                0x0BF6_E240,
                0x0BF6_E260,
                0x0BF6_E140,
                0x0BF6_E150,
                0x0BF6_E160
            ]
        );
        m.put_u8(0x500c, 2)?;
        m.put_u32(m.g(0x0E79_9610), 83)?;
        m.put_u8(m.g(0x0BF6_DB84), 0)?;
        assert_eq!(select(&mut m, base)?.0, 1);
        assert_eq!(m.u32_at(m.g(0x0BF6_DB88))?, 83);
        assert_eq!(m.u8_at(m.g(0x0B17_76A9))?, 0);
        Ok(())
    }

    #[test]
    fn timer_uses_signed_age_and_low_bits() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(m.g(0x0BF6_DB88), u32::MAX)?;
        m.put_u8(m.g(0x0BF6_DB84), 1)?;
        m.put_u8(m.g(0x0B17_76A8), 1)?;
        for (now, expected) in [(0x1387, false), (0x1388, true), (i32::MAX as u32, false)] {
            m.put_u32(m.g(0x0E79_9610), now)?;
            assert_eq!(clear(&mut m, true)?, expected);
        }
        m.put_u8(m.g(0x0BF6_DB84), 2)?;
        assert!(!clear(&mut m, true)?);
        assert_eq!(m.u8_at(m.g(0x0B17_76A9))?, 1);
        Ok(())
    }
}
