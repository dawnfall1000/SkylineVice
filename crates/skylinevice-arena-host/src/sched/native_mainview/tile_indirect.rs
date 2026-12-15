//! MV-14 row 234. Both variants of a tile use the same BF6DFB0 command.
//! Keep the MV-08 allocation alive through submission without mapping it.
use super::{
    tile_mask_receipt::{self, Grid},
    tile_plan,
};
use crate::{
    startup_reader_chokes::Recording,
    startup_row180_mode2_buffers::{Row180Mode2Buffer, acquire_tiled_arguments},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_frame::FrameGeneration;

pub(super) struct Arguments {
    pub(super) written: Arc<tile_mask_receipt::Masks>,
    pub(super) constants: super::tile_pixel::Snapshot,
    owner: Arc<Row180Mode2Buffer>,
    image: usize,
    frame: FrameGeneration,
    grid: Grid,
}

pub(super) fn acquire(image: usize, frame: FrameGeneration) -> Result<Arguments> {
    let owner = acquire_tiled_arguments(image)?;
    let (grid, constants, written) = tile_mask_receipt::require(image, frame, &owner)?;
    Ok(Arguments {
        written,
        constants,
        owner,
        image,
        frame,
        grid,
    })
}

impl Arguments {
    pub(super) fn grid(&self) -> Grid {
        self.grid
    }

    pub(super) fn command(&self, draw: tile_plan::Draw) -> Result<vk::DescriptorBufferInfo> {
        command_range(self.owner.binding(), draw)
    }

    /// Revalidate the publication at the recording boundary. A reused Vulkan
    /// handle cannot substitute for the allocation recorded by MV-08.
    pub(super) fn retain(&self, rec: &mut Recording<'_>) -> Result<()> {
        ensure!(
            rec.key == Some(self.frame),
            "MV-14 recording changed from {:?} to {:?}",
            self.frame,
            rec.key
        );
        let current = acquire_tiled_arguments(self.image)?;
        ensure!(
            Arc::ptr_eq(&current, &self.owner),
            "MV-14 argument allocation changed before recording"
        );
        let (current_grid, constants, written) =
            tile_mask_receipt::require(self.image, self.frame, &self.owner)?;
        ensure!(
            Arc::ptr_eq(&constants, &self.constants) && Arc::ptr_eq(&written, &self.written),
            "MV-14 material reset superseded"
        );
        ensure!(
            current_grid == self.grid,
            "MV-14 reset grid changed from {:?} to {current_grid:?}",
            self.grid
        );
        (rec.retain)(self.owner.clone())
    }
}

fn command_range(
    binding: vk::DescriptorBufferInfo,
    draw: tile_plan::Draw,
) -> Result<vk::DescriptorBufferInfo> {
    ensure!(
        draw.group < 4 && draw.tile < 30 && draw.variant < 2,
        "MV-14 invalid tile selection {draw:?}"
    );
    let record = 30 * draw.group + draw.tile;
    ensure!(
        draw.offset == record * 16
            && draw.scalar == [record, draw.variant + 1]
            && draw.recipe == (2 * draw.group + draw.variant) * 30 + draw.tile,
        "MV-14 inconsistent indirect draw {draw:?}"
    );
    let relative = u64::from(draw.offset);
    let offset = binding
        .offset
        .checked_add(relative)
        .context("MV-14 command offset overflow")?;
    ensure!(
        binding.buffer != vk::Buffer::null()
            && offset % 4 == 0
            && relative + 16 <= binding.range
            && offset.checked_add(16).is_some(),
        "MV-14 invalid indirect range {binding:?} for {draw:?}"
    );
    Ok(binding.offset(offset).range(16))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    fn binding() -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(vk::Buffer::from_raw(1))
            .offset(260)
            .range(120 * 16)
    }

    #[test]
    fn both_plans_cover_ninety_commands_twice_each() -> Result<()> {
        let b = binding();
        for (x, groups) in [
            (1.0, [true, true, true, false]),
            (0.0, [false, true, true, true]),
        ] {
            let mut visits = [0u8; 120];
            for draw in tile_plan::plan(x, 0.) {
                let command = command_range(b, draw)?;
                assert_eq!(command.buffer, b.buffer);
                assert_eq!(command.range, 16);
                let i = (draw.group * 30 + draw.tile) as usize;
                assert_eq!(command.offset, b.offset + i as u64 * 16);
                assert_eq!(visits[i], draw.variant as u8);
                visits[i] += 1;
            }
            for (i, count) in visits.into_iter().enumerate() {
                assert_eq!(count, if groups[i / 30] { 2 } else { 0 });
            }
        }
        Ok(())
    }

    #[test]
    fn rejects_wrong_draw_identity_and_invalid_ranges() {
        let b = binding();
        let d = tile_plan::plan(0., 0.).find(|d| d.recipe == 239).unwrap();
        for draw in [
            tile_plan::Draw { group: 4, ..d },
            tile_plan::Draw { tile: 30, ..d },
            tile_plan::Draw { variant: 2, ..d },
            tile_plan::Draw { offset: 0, ..d },
            tile_plan::Draw {
                scalar: [118, 2],
                ..d
            },
            tile_plan::Draw {
                scalar: [119, 1],
                ..d
            },
            tile_plan::Draw { recipe: 209, ..d },
        ] {
            assert!(command_range(b, draw).is_err(), "{draw:?}");
        }
        for invalid in [
            b.buffer(vk::Buffer::null()),
            b.offset(2),
            b.range(1919),
            b.offset(u64::MAX - 3),
            b.offset(u64::MAX - 1919),
        ] {
            assert!(command_range(invalid, d).is_err(), "{invalid:?}");
        }
    }
}
