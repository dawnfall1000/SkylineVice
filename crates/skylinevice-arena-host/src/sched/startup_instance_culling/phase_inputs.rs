//! CPU values from the phase blocks allocated at 06447B6D and 0645C517.
//! Texture presence does not establish native image identity or ownership.

use super::phase_images;
use crate::native_geometry::title_mem::TitleMemory;
use std::sync::Arc;
use anyhow::Result;

const SHARED_PHASE: u32 = 0x0D65_C1D0;
const FALLBACK_BLOCK: u32 = 0x0BF0_4578;
const BLOCK_BYTES: usize = 0x3cc;

pub(crate) struct PhaseInputs {
    pub(crate) worker: Option<Vec<u8>>,
    pub(crate) shared: Option<Vec<u8>>,
    pub(crate) fallback: bool,
    pub(crate) worker_images: [bool; 2],
    pub(crate) shared_images: [bool; 2],
    pub(super) worker_capture: Option<Arc<phase_images::Capture>>,
    pub(super) shared_capture: Option<Arc<phase_images::Capture>>,
}

fn block_at(mem: &dyn TitleMemory, work: usize) -> Result<usize> {
    if work == 0 {
        return Ok(0);
    }
    // 06448A7C publishes the worker block.
    Ok(mem.u64_at(work + 0x150)? as usize)
}

fn snapshot(mem: &dyn TitleMemory, address: usize) -> Result<(Option<Vec<u8>>, [bool; 2])> {
    if address == 0 {
        return Ok((None, [false; 2]));
    }
    let mut bytes = vec![0; BLOCK_BYTES];
    for range in [
        0..0x1f8,
        0x200..0x270,
        0x278..0x2e8,
        0x2f0..0x360,
        0x368..0x39c,
        0x3a4..BLOCK_BYTES,
    ] {
        mem.read(address + range.start, &mut bytes[range])?;
    }
    // 0644890D / 06448A1E / 06448A41 write T32 slots. Neither slot is
    // part of the native byte snapshot, even when the descriptor is live.
    let images = [
        mem.u32_at(address + 0x39c)? != 0,
        mem.u32_at(address + 0x3a0)? != 0,
    ];
    Ok((Some(bytes), images))
}

pub(crate) fn build(mem: &dyn TitleMemory, image: usize, work: usize) -> Result<PhaseInputs> {
    // 024A04FB bypasses the worker use when the block is missing.
    let worker_block = block_at(mem, work)?;
    let (worker, worker_images) = snapshot(mem, worker_block)?;

    // 024A1773..024A1926 selects the fallback only for the shared input.
    let phase = mem.global_ptr(SHARED_PHASE)?;
    let shared_work = if phase == 0 {
        0
    } else {
        mem.u64_at(phase + 0x760)? as usize
    };
    let block = block_at(mem, shared_work)?;
    let fallback = block == 0;
    let selected = if fallback {
        mem.global_ptr(FALLBACK_BLOCK)?
    } else {
        block
    };
    let (shared, shared_images) = snapshot(mem, selected)?;
    // Only the original block can name a pre-T32 publication. The shared
    // fallback carries CPU constants even if its address was previously reused.
    let [worker_capture, shared_capture] = phase_images::lookup(image, worker_block, block);
    Ok(PhaseInputs {
        worker_capture,
        shared_capture,
        worker,
        shared,
        fallback,
        worker_images,
        shared_images,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const IMAGE: usize = 0x3210_0000;
    const WORK: usize = 0x10000;
    const PHASE: usize = 0x20000;
    const SHARED_WORK: usize = 0x30000;
    const WORKER_BLOCK: usize = 0x40000;
    const SHARED_BLOCK: usize = 0x50000;
    const DEFAULT_BLOCK: usize = 0x60000;

    #[test]
    fn only_shared_uses_fallback_when_a_link_is_missing() -> Result<()> {
        let mut m = FakeMemory::default();
        // Nonzero low fields expose accidental traversal through null.
        m.put_u64(0x760, SHARED_WORK as u64)?;
        m.put_u64(0x150, SHARED_BLOCK as u64)?;
        m.put_u64(SHARED_WORK + 0x150, SHARED_BLOCK as u64)?;
        let empty = build(&m, IMAGE, WORK)?;
        assert!(empty.worker.is_none() && empty.shared.is_none());
        assert_eq!(empty.shared_images, [false; 2]);
        assert!(empty.worker_capture.is_none() && empty.shared_capture.is_none());

        m.put_u64(m.g(FALLBACK_BLOCK), DEFAULT_BLOCK as u64)?;
        m.put_u8(DEFAULT_BLOCK, 0x5a)?;
        m.put_u32(DEFAULT_BLOCK + 0x3a0, 3)?;
        for link in 0..3 {
            if link == 1 {
                m.put_u64(m.g(SHARED_PHASE), PHASE as u64)?;
            } else if link == 2 {
                m.put_u64(PHASE + 0x760, SHARED_WORK as u64)?;
                m.put_u64(SHARED_WORK + 0x150, 0)?;
            }
            let inputs = build(&m, IMAGE, WORK)?;
            assert!(inputs.worker.is_none() && inputs.fallback);
            assert!(inputs.shared_capture.is_none());
            assert_eq!(inputs.worker_images, [false; 2]);
            assert_eq!(inputs.shared_images, [false, true]);
            let shared = inputs.shared.unwrap();
            assert_eq!(shared[0], 0x5a);
            assert_eq!(&shared[0x39c..0x3a4], &[0; 8]);
        }
        Ok(())
    }

    #[test]
    fn worker_and_shared_keep_proven_bytes_and_omit_texture_slots() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(WORK + 0x150, WORKER_BLOCK as u64)?;
        m.put_u64(m.g(SHARED_PHASE), PHASE as u64)?;
        m.put_u64(PHASE + 0x760, SHARED_WORK as u64)?;
        m.put_u64(SHARED_WORK + 0x150, SHARED_BLOCK as u64)?;
        m.put_u64(m.g(FALLBACK_BLOCK), DEFAULT_BLOCK as u64)?;
        m.write(WORKER_BLOCK, &[0xab; BLOCK_BYTES])?;
        m.write(SHARED_BLOCK, &[0xcd; BLOCK_BYTES])?;
        m.put_u32(WORKER_BLOCK + 0x3a0, 0)?;
        let inputs = build(&m, IMAGE, WORK)?;
        assert!(!inputs.fallback);
        assert_eq!(inputs.worker_images, [true, false]);
        assert_eq!(inputs.shared_images, [true, true]);
        for (block, marker) in [
            (inputs.worker.unwrap(), 0xab),
            (inputs.shared.unwrap(), 0xcd),
        ] {
            assert_eq!(block.len(), 0x3cc);
            for (i, &byte) in block.iter().enumerate() {
                let excluded = matches!(i,
                    0x1f8..=0x1ff | 0x270..=0x277 | 0x2e8..=0x2ef | 0x360..=0x367 | 0x39c..=0x3a3);
                assert_eq!(byte, if excluded { 0 } else { marker }, "offset {i:#x}");
            }
        }
        Ok(())
    }
}
