//! Mounted CS1125 frame inputs shared by all sprites in the job 82 batch.
use super::camera;
use crate::native_geometry::title_mem::{LaneSlot, TitleMemory, tls};
use anyhow::{Context, Result, ensure};
use sv_shader::ResourcePath;

pub(super) fn rows(
    m: &dyn TitleMemory,
    _phase: usize,
    tls: usize,
) -> Vec<(ResourcePath, Result<Vec<u8>>)> {
    // Both camera descriptors come from the same job camera snapshot. The three
    // independent CPU tables below instead select stack + lane.
    let job_camera = (|| -> Result<_> {
        let mut bytes = [0; camera::SNAPSHOT_BYTES];
        m.read(m.global(0x0cdc6b40), &mut bytes)?;
        Ok(camera::transform_and_projection(
            &camera::CameraSnapshot::from_bytes(&bytes)?,
        ))
    })();
    let (transform, projection) = match job_camera {
        Ok((t, p)) => (Ok(t.to_vec()), Ok(p.to_vec())),
        Err(e) => (Err(anyhow::anyhow!("{e:#}")), Err(e)),
    };
    let slot = (|| -> Result<usize> {
        ensure!(tls >= tls::STACK, "missing sprite frame TLS");
        let index = LaneSlot::read(m, tls)?.slot();
        ensure!(index < 5, "sprite frame row {index} outside five CPU rows");
        Ok(index)
    })();
    let read = |source: u32, stride: usize| -> Result<Vec<u8>> {
        let index = *slot.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
        let at = m
            .global(source)
            .checked_add(index * stride)
            .context("sprite frame row overflow")?;
        at.checked_add(stride).context("sprite frame row end")?;
        let mut bytes = vec![0; stride];
        m.read(at, &mut bytes)
            .with_context(|| format!("sprite frame {source:08X} row {index}"))?;
        Ok(bytes)
    };
    vec![
        (ResourcePath::user(2, 0x50), transform), // 1D970B17
        (
            ResourcePath {
                user_sgpr: 2,
                chain: vec![(0xd8, false)],
                byte: 0,
                dynamic: false,
            },
            projection,
        ), // 07487391
        (ResourcePath::user(2, 0x40), read(0x0C03_6140, 0x120)), // 314B8C17
        (ResourcePath::user(0, 0x300), read(0x0C03_2C40, 0x7fc)), // 0048742C
        (ResourcePath::user(2, 0x30), read(0x0C03_6100, 0x0c)), // 8E78E380
    ]
}

#[cfg(test)]
mod tests {
    use super::super::camera;
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn sprite_frame_uses_job_camera_and_stacked_tables() -> Result<()> {
        let mut m = FakeMemory::default();
        let phase = 0x20000;
        let base = 0x50000;
        m.put_u8(base - tls::LANE, 1)?;
        m.put_u8(base - tls::STACK, 2)?;
        let mut c = [0; camera::SNAPSHOT_BYTES];
        c[0x716] = 1;
        c[0x240] = 5;
        c[0x340] = 6;
        c[0x280] = 7;
        m.write(m.g(0x0cdc6b40), &c)?;
        m.write(m.g(0x0C03_6140) + 3 * 0x120, &[8; 0x120])?;
        m.write(m.g(0x0C03_2C40) + 3 * 0x7fc, &[9; 0x7fc])?;
        m.write(m.g(0x0C03_6100) + 3 * 12, &[10; 12])?;
        let inputs = rows(&m, phase, base)
            .into_iter()
            .map(|(p, b)| Ok((p.key(), b?)))
            .collect::<Result<std::collections::BTreeMap<_, _>>>()?;
        let t = &inputs["USER[2]+0x50"];
        assert_eq!((t.len(), t[0], t[0x40]), (camera::T_BYTES, 5, 6));
        let p = &inputs["USER[2][0xd8]+0x0"];
        assert_eq!((p.len(), p[0]), (camera::P_BYTES, 7));
        assert_eq!(inputs["USER[2]+0x40"], [8; 0x120]);
        assert_eq!(inputs["USER[0]+0x300"], [9; 0x7fc]);
        assert_eq!(inputs["USER[2]+0x30"], [10; 12]);
        // The job camera is a persistent global, independent of phase.
        assert_eq!(rows(&m, usize::MAX, base)[0].1.as_ref().unwrap(), t);
        struct MissingCamera<'a>(&'a FakeMemory);
        impl TitleMemory for MissingCamera<'_> {
            fn global(&self, va: u32) -> usize {
                self.0.g(va)
            }
            fn read(&self, address: usize, out: &mut [u8]) -> Result<()> {
                ensure!(address != self.global(0x0cdc6b40), "missing camera");
                self.0.read(address, out)
            }
            fn write(&mut self, _: usize, _: &[u8]) -> Result<()> {
                unreachable!()
            }
        }
        let missing_camera = rows(&MissingCamera(&m), phase, base);
        assert!(missing_camera[..2].iter().all(|(_, b)| b.is_err()));
        assert!(missing_camera[2..].iter().all(|(_, b)| b.is_ok()));
        m.put_u8(base - tls::STACK, 4)?;
        let missing_rows = rows(&m, phase, base);
        assert!(missing_rows[..2].iter().all(|(_, b)| b.is_ok()));
        assert!(missing_rows[2..].iter().all(|(_, b)| b.is_err()));
        Ok(())
    }
}
