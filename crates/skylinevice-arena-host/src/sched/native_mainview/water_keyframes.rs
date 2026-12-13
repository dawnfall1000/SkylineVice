//! 0249E7B5..0249EBD3 selects pending keyframes after the masked updates.
//! The caller owns the publish gate, dispatches and ring state changes.
use super::{
    water_jobs::backing,
    water_ocean::{self, Ocean},
};
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Result, ensure};

const LANES: u32 = 5;

#[derive(Debug)]
pub(super) struct Keyframe {
    pub(super) lane: u32,
    pub(super) index: usize,
    pub(super) texture: usize,
    pub(super) ocean: Ocean,
}

fn row(m: &dyn TitleMemory, scene: usize, lane: u32, index: usize, tick: u32) -> Result<Keyframe> {
    let slot = scene + 0x4413B0 + lane as usize * 0x30 + index * 0xF0;
    let wrapper = m.u64_at(slot)? as usize;
    let storage = m.u64_at(slot + 8)? as usize;
    let texture = backing(m, wrapper)?;
    let output = backing(m, storage)?;
    ensure!(
        texture == output,
        "keyframe texture {texture:#x} and storage backing {output:#x} disagree"
    );
    let ocean = water_ocean::select(
        m,
        scene + 0x440F10 + index * 0x90,
        tick,
        m.u8_at(m.global(0x0A8F_D07E))?,
        storage,
    )?;
    Ok(Keyframe {
        lane,
        index,
        texture,
        ocean,
    })
}

pub(super) fn select(m: &dyn TitleMemory, scene: usize, last: u32) -> Result<Vec<Keyframe>> {
    ensure!(
        scene != 0 && scene.checked_add(0x446920).is_some(),
        "invalid keyframe scene {scene:#x}"
    );
    let count = m.u32_at(scene + 0x4468E0)?;
    // A second lap would bind the same physical output to two pending ticks.
    ensure!(
        count <= LANES,
        "keyframe count {count} exceeds {LANES} lanes"
    );
    let cursor = m.u32_at(scene + 0x4468DC)?;
    let mut lane = cursor.wrapping_sub(count).wrapping_add(LANES) % LANES;
    let mut frames = Vec::new();
    let mut failures = Vec::new();
    for _ in 0..count {
        let entry = scene + 0x4468E4 + lane as usize * 12;
        if m.u32_at(entry + 4)? == 0 {
            let tick = m.u32_at(entry)?;
            ensure!(last < 6, "water keyframe grid {last} outside grid storage");
            for index in 0..=last as usize {
                match row(m, scene, lane, index, tick) {
                    Ok(frame) => frames.push(frame),
                    Err(error) => {
                        failures.push(error.context(format!("keyframe lane {lane} grid {index}")))
                    }
                }
            }
        }
        lane = (lane + 1) % LANES;
    }
    if !failures.is_empty() {
        let first = failures.remove(0);
        let resolved: Vec<_> = frames.iter().map(|f| (f.lane, f.index)).collect();
        return Err(first.context(format!(
            "keyframes resolved {resolved:?}, additional failures {failures:?}"
        )));
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SCENE: usize = 0x20000;

    fn setup(m: &mut FakeMemory, lane: usize, index: usize) -> Result<usize> {
        let grid = SCENE + 0x440F10 + index * 0x90;
        let slot = SCENE + 0x4413B0 + lane * 0x30 + index * 0xF0;
        let wrapper = 0x50000 + 0x100 * (lane + 5 * index);
        m.put_u64(grid, 0x30000)?;
        m.put_u32(0x3000C, 2)?;
        m.put_u32(grid + 0x10, 256)?;
        m.put_u32(grid + 0x14, 256)?;
        m.put_u64(slot, wrapper as u64)?;
        m.put_u64(slot + 8, (wrapper + 0x20) as u64)?;
        m.put_u64(wrapper + 8, (wrapper + 0x40) as u64)?;
        m.put_u64(wrapper + 0x28, (wrapper + 0x40) as u64)?;
        Ok(wrapper)
    }

    #[test]
    fn wrapped_fifo_skips_nonzero_status_and_writes_each_grid() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(SCENE + 0x4468DC, 1)?;
        m.put_u32(SCENE + 0x4468E0, 3)?;
        m.put_u32(SCENE + 0x4468E4 + 4 * 12 + 4, 2)?;
        let mut expected = Vec::new();
        for lane in [3, 0] {
            m.put_u32(SCENE + 0x4468E4 + 12 * lane, 11 + lane as u32)?;
            for index in 0..=1 {
                expected.push((lane as u32, index, setup(&mut m, lane, index)?));
            }
        }
        let frames = select(&m, SCENE, 1)?;
        assert_eq!(frames.len(), expected.len());
        for (frame, (lane, index, wrapper)) in frames.iter().zip(expected) {
            assert_eq!(
                (frame.lane, frame.index, frame.texture),
                (lane, index, wrapper + 0x40)
            );
            assert_eq!(
                &frame.ocean.constants[..4],
                &((11 + lane) as f32).to_le_bytes()
            );
            let output = frame.ocean.dispatches.last().unwrap();
            assert_eq!(output.variation, 3);
            assert_eq!(output.storage, [(0x0B17_758A, wrapper + 0x20)]);
        }
        Ok(())
    }

    #[test]
    fn full_ring_visits_each_output_once_and_rejects_overflow() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(SCENE + 0x4468DC, 3)?;
        m.put_u32(SCENE + 0x4468E0, LANES)?;
        for lane in 0..LANES {
            setup(&mut m, lane as usize, 0)?;
        }
        let frames = select(&m, SCENE, 0)?;
        assert_eq!(
            frames.iter().map(|frame| frame.lane).collect::<Vec<_>>(),
            [3, 4, 0, 1, 2]
        );
        m.put_u32(SCENE + 0x4468E0, LANES + 1)?;
        assert!(
            select(&m, SCENE, 0)
                .unwrap_err()
                .to_string()
                .contains("exceeds")
        );
        Ok(())
    }

    #[test]
    fn empty_ring_and_invalid_output_links() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(select(&m, SCENE, 0)?.is_empty());
        m.put_u32(SCENE + 0x4468DC, 1)?;
        m.put_u32(SCENE + 0x4468E0, 1)?;
        let wrapper = setup(&mut m, 0, 0)?;
        m.put_u64(wrapper + 0x28, 0x90000)?;
        assert!(format!("{:#}", select(&m, SCENE, 0).unwrap_err()).contains("disagree"));
        m.put_u64(SCENE + 0x4413B8, 0)?;
        assert!(select(&m, SCENE, 0).is_err());
        Ok(())
    }
}
