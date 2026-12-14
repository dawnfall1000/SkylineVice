//! The material depth pass reads three independent table A rows. Snapshot the
//! CPU producers on the title thread before staging them into the frame ring.
use crate::native_geometry::title_mem::{LaneSlot, TitleMemory, guest_tls, tls};
use crate::native_mainview::job::upload_depth_material_rows;
use crate::startup_reader_draws::BufferSlice;
use anyhow::{Context, Result, ensure};
use sv_frame::{FrameGeneration, frame_graph::JobCtx};

const BIT_ZERO: u16 = 283;
const PROJECTION: u16 = 286;
const AMBIENT: u16 = 144;

pub(super) struct Snapshot {
    bit_zero: [u8; 0x80],
    projection: [u8; 0x120],
    ambient: [u8; 0x7fc],
}

fn row<const N: usize>(
    mem: &dyn TitleMemory,
    index: usize,
    source: usize,
    semantic: usize,
    slot: u16,
) -> Result<[u8; N]> {
    let id = mem.u16_at(mem.global(semantic as u32))?;
    ensure!(id >> 2 == slot, "depth frame semantic {id:#x} does not select A{slot}");
    let mut bytes = [0; N];
    mem.read(mem.global(source as u32) + index * N, &mut bytes)?;
    Ok(bytes)
}

pub(crate) fn projection_row(mem: &dyn TitleMemory, base: usize) -> Result<[u8; 0x120]> {
    ensure!(base >= tls::STACK, "invalid projection TLS base");
    let index = LaneSlot::read(mem, base)?.slot();
    ensure!(index < 5, "invalid projection lane {index}");
    projection_at(mem, index)
}

fn projection_at(mem: &dyn TitleMemory, index: usize) -> Result<[u8; 0x120]> {
    row(mem, index, sv_core::sym!("RetailCameraProjectionParameterRows"),
        sv_core::sym!("StandardRdpGlobal0C036A9E"), PROJECTION)
}

impl Snapshot {
    pub(super) fn capture(mem: &dyn TitleMemory) -> Result<Self> {
        Self::at(mem, guest_tls().context("missing title TLS for depth frame rows")?)
    }

    fn at(mem: &dyn TitleMemory, base: usize) -> Result<Self> {
        ensure!(base >= tls::STACK, "invalid depth frame TLS base");
        let index = LaneSlot::read(mem, base)?.slot();
        ensure!(index < 5, "depth frame row index {index} exceeds the five CPU rows");
        Ok(Self {
            // 011E07A4/B4, E688861E
            bit_zero: row(
                mem, index, sv_core::sym!("RetailFrameBitZeroConstantSource"),
                sv_core::sym!("StandardRdpGlobal0C036A98"), BIT_ZERO,
            )?,
            // 00136D07/15/27, 314B8C17
            projection: projection_at(mem, index)?,
            // 01207B18..01207C37, 0048742C
            ambient: row(
                mem, index, sv_core::sym!("RetailFrameEarlySemanticConstants"),
                sv_core::sym!("StandardRdpGlobal0C036A96"), AMBIENT,
            )?,
        })
    }

    pub(super) fn upload(
        self,
        ctx: &mut JobCtx<'_>,
        frame: FrameGeneration,
    ) -> Result<Vec<(u16, BufferSlice)>> {
        fn one<const N: usize>(
            ctx: &mut JobCtx<'_>,
            frame: FrameGeneration,
            bytes: &[u8; N],
        ) -> Result<BufferSlice> {
            let slices = upload_depth_material_rows(ctx, frame, std::slice::from_ref(bytes))?;
            Ok(slices.first().context("missing depth frame row upload")?.buffer_slice())
        }
        Ok(vec![
            (BIT_ZERO, one(ctx, frame, &self.bit_zero)?),
            (PROJECTION, one(ctx, frame, &self.projection)?),
            (AMBIENT, one(ctx, frame, &self.ambient)?),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn depth_frame_rows_select_exact_lane_plus_stack_and_validate_slots() -> Result<()> {
        let mut mem = FakeMemory::default();
        let base = 0x20000;
        mem.put_u8(base - 0x144, 1)?;
        mem.put_u8(base - 0x3f8, 3)?;
        for (semantic, slot, source, stride, byte) in [
            (0x0C03_6A98, 283u16, 0x0C03_21B0, 0x80, 1),
            (0x0C03_6A9E, 286, 0x0C03_6140, 0x120, 2),
            (0x0C03_6A96, 144, 0x0C03_2C40, 0x7fc, 3),
        ] {
            mem.write(mem.g(semantic), &((slot << 2) | 3).to_le_bytes())?;
            mem.write(mem.g(source) + 4 * stride, &vec![byte; stride])?;
        }
        let rows = Snapshot::at(&mem, base)?;
        assert_eq!(rows.bit_zero, [1; 0x80]);
        assert_eq!(rows.projection, [2; 0x120]);
        assert_eq!(rows.ambient, [3; 0x7fc]);
        mem.put_u8(base - 0x144, 2)?;
        assert!(Snapshot::at(&mem, base).is_err());
        mem.put_u8(base - 0x144, 255)?;
        assert!(Snapshot::at(&mem, base).is_err());
        mem.put_u8(base - 0x144, 0)?;
        mem.put_u8(base - 0x3f8, 0)?;
        assert_eq!(Snapshot::at(&mem, base)?.ambient, [0; 0x7fc]);
        mem.write(mem.g(0x0C03_6A9E), &(283u16 << 2).to_le_bytes())?;
        assert!(Snapshot::at(&mem, base).is_err());
        Ok(())
    }
}
