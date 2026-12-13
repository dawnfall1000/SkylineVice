//! SurfaceWaveSim update and X/Y filters at 0615C6D6..0615CCD8.
//! Keep both views of each output until the resource owner verifies aliasing.
use super::water_inputs;
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result};

#[derive(Debug)]
pub(super) struct Wave {
    pub(super) groups: [u32; 3],
    pub(super) tick: u32,
    /// Current, next, third, filter X and filter Y sampled wrappers.
    /// CS1432 reads next and third, CS1433 current and next, CS1434 X.
    pub(super) sampled: [usize; 5],
    /// Storage wrappers for CS1432, CS1433 and CS1434 respectively.
    pub(super) writers: [usize; 3],
    pub(super) buffers: [usize; 2],
    pub(super) optional: Option<usize>,
    pub(super) disturbance: usize,
}

pub(super) fn capture(m: &dyn TitleMemory, tls: usize, scene: usize) -> Result<Option<Wave>> {
    let at = |offset: usize| {
        scene
            .checked_add(offset)
            .context("surface wave scene overflow")
    };
    let ptr = |offset: usize| -> Result<usize> { Ok(m.u64_at(at(offset)?)? as usize) };
    let first = ptr(0x2d1e8)?;
    if first == 0 {
        return Ok(None);
    }
    let tick = m.u32_at(at(0x2d24c)?)?;
    // 0615C74D..0615C7A6 increments each numerator in 32 bits before division.
    let [current, next, third] = [0, 1, 2].map(|n| (tick.wrapping_add(n) % 3) as usize);
    let bank = [first, ptr(0x2d1f0)?, ptr(0x2d1f8)?];
    let buffer = |offset| water_inputs::rotating_pointer(m, tls, ptr(offset)?);
    let optional = match m.global_ptr(0x0C03_6BD0)? {
        0 => None,
        object => {
            Some(m.u64_at(object.checked_add(0x28).context("wave optional overflow")?)? as usize)
        }
    };
    Ok(Some(Wave {
        groups: [
            m.u32_at(at(0x2d1cc)?)? >> 4,
            m.u32_at(at(0x2d1d0)?)? >> 4,
            1,
        ],
        tick,
        sampled: [
            bank[current],
            bank[next],
            bank[third],
            ptr(0x2d200)?,
            ptr(0x2d208)?,
        ],
        writers: [ptr(0x2d210 + current * 8)?, ptr(0x2d228)?, ptr(0x2d230)?],
        buffers: [buffer(0x2b1a0)?, buffer(0x2b1a8)?],
        optional,
        disturbance: ptr(0x2d238)?,
    }))
}

// The update writes the current slot, then X and Y each have their own
// intermediate. A shared backing is necessary but does not prove a write.
use super::water_surface_filters::paired as pair;

pub(super) fn inspect(m: &dyn TitleMemory, image: usize, tls: usize, scene: usize, packed: &super::water_disturbance::Packed) -> Result<String> {
    // Compare the active scene's storage outputs against the two wet inputs.
    // These are binding identities after packing, never publication receipts.
    let link = |wrapper| super::water_jobs::backing(m, wrapper);
    let inputs = [0x0BF6_E140, 0x0BF6_E240].map(|cell| m.global_ptr(cell).and_then(link));
    let outputs = [0x108, 0x110, 0x150, 0x158, 0x160, 0x168].map(|field| {
        m.u64_at(scene + field).and_then(|wrapper| link(wrapper as usize))
    });
    let count = packed.rows.len() / 0x70;
    let bounds = packed.bounds.len();
    let state = format!("scene={scene:#x} wet_inputs={inputs:x?} storage={outputs:x?} packed_count={count} bounds_bytes={bounds}");
    let Some(w) = capture(m, tls, scene)? else {
        return Ok(format!("{state} no surface grid"));
    };
    let programs = crate::startup_row181_rest::water_programs(image)?;
    let layouts = [41, 42, 43].map(|v| programs.surface(v).map(|p| p.inputs.len()));
    let update = super::water_surface_update::prepare(m, image, scene, &w, Some(&packed.rows))
        .and_then(|p| {
            let reads: Vec<_> = p.step.accesses.iter()
                .filter(|a| !a.storage && !a.immutable)
                .map(|a| (a.generation, a.alias, crate::startup_reader_chokes::tracked_whole_access(image, a.image)))
                .collect();
            super::services::with_job_recording(&mut |rec| {
                p.step.bindings.validate_dispatch(rec, p.step.groups)
            })?;
            Ok((p.step.accesses.len(), p.generations, reads))
        });
    let filters = super::water_surface_filters::prepare(m, image, scene, &w)
        .and_then(|steps| {
            super::services::with_job_recording(&mut |rec| {
                for step in &steps {
                    step.bindings.validate_dispatch(rec, step.groups)?;
                }
                Ok(())
            })?;
            Ok(steps.map(|step| step.accesses.len()))
        });
    let pairs = [0, 1, 2].map(|i| pair(m, w.writers[i], w.sampled[[0, 3, 4][i]]));
    let wet = m.global_ptr(0x0DA9_7B18).and_then(|reader| pair(m, w.writers[2], reader));
    let history = [1, 2].map(|i| super::water_jobs::backing(m, w.sampled[i]));
    Ok(format!(
        "{state} tick={} groups={:?} CS1432..1434 inputs={layouts:?} outputs={pairs:x?} wet={wet:x?} history={history:x?} disturbance={:#x} buffers={:x?} optional={:x?} filter_preflight={filters:?} update_preflight={update:?}",
        w.tick, w.groups, w.disturbance, w.buffers, w.optional
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SCENE: usize = 0x2_0000_0000;
    const TLS: usize = 0x80000;

    #[test]
    fn writer_and_consumer_must_share_a_nonzero_backing() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(0x10008, 0x30000)?;
        m.put_u64(0x20008, 0x40000)?;
        assert!(pair(&m, 0x10000, 0x20000).is_err());
        m.put_u64(0x20008, 0x30000)?;
        assert_eq!(pair(&m, 0x10000, 0x20000)?, 0x30000);
        m.put_u64(0x10008, 0)?;
        assert!(pair(&m, 0x10000, 0x20000).is_err());
        Ok(())
    }

    #[test]
    fn update_and_filters_keep_distinct_wrappers_and_worker_buffers() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(SCENE + 0x2d1cc, 1039)?;
        m.put_u32(SCENE + 0x2d1d0, 512)?;
        m.put_u32(SCENE + 0x2d24c, 5)?;
        for i in 0..11 {
            m.put_u64(SCENE + 0x2d1e8 + 8 * i, 0x3_0000_0000 + i as u64)?;
        }
        m.put_u32(m.g(0x0E7C_53BC), 4)?;
        m.put_u64(SCENE + 0x2b1a0, 0xa0000)?;
        m.put_u64(SCENE + 0x2b1a8, 0xb0000)?;
        m.put_u32(0xa0018, 2)?;
        m.put_u64(0xa0008, 71)?;
        m.put_u64(0xb0000, 72)?;
        m.put_u64(m.g(0x0C03_6BD0), 0xc0000)?;
        m.put_u64(0xc0028, 0x4_0000_0001)?;
        let w = capture(&m, TLS, SCENE)?.unwrap();
        assert_eq!(w.tick, 5);
        assert_eq!(w.groups, [64, 32, 1]);
        let base = 0x3_0000_0000;
        assert_eq!(w.sampled, [base + 2, base, base + 1, base + 3, base + 4]);
        assert_eq!(w.writers, [base + 7, base + 8, base + 9]);
        assert_eq!(w.disturbance, base + 10);
        assert_eq!(w.buffers, [71, 72]);
        assert_eq!(w.optional, Some(0x4_0000_0001));
        Ok(())
    }

    #[test]
    fn first_sample_gates_the_chain_and_tick_wrap_precedes_modulo() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(SCENE + 0x2d1f0, 2)?;
        assert!(capture(&m, TLS, SCENE)?.is_none());
        m.put_u64(SCENE + 0x2d1e8, 1)?;
        m.put_u32(SCENE + 0x2d24c, u32::MAX)?;
        let w = capture(&m, TLS, SCENE)?.unwrap();
        assert_eq!(w.sampled, [1, 1, 2, 0, 0]);
        assert_eq!(w.writers, [0; 3]);
        assert_eq!(w.optional, None);
        m.put_u64(m.g(0x0C03_6BD0), 0xc0000)?;
        assert_eq!(capture(&m, TLS, SCENE)?.unwrap().optional, Some(0));
        Ok(())
    }
}
