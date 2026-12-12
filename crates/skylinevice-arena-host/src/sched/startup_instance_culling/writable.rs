//! USER[2]+1150h is one writable binding for all seven culling stages.
//! CS621 PC 4CC loads it for the row atomic at 5FC, argument atomic at
//! 6E8 and lane store at 70C. CS634 PCs 1C/A4 also update the item rows.

use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Region {
    pub(crate) offset: u32,
    pub(crate) bytes: u32,
}

impl Region {
    fn rebase(self, relative: u32, bytes: u32) -> Result<u32> {
        if relative == u32::MAX {
            return Ok(relative);
        }
        ensure!(
            relative % 4 == 0
                && relative
                    .checked_add(bytes)
                    .is_some_and(|end| end <= self.bytes),
            "culling offset {relative} length {bytes} outside {self:?}"
        );
        self.offset
            .checked_add(relative)
            .filter(|&v| v != u32::MAX)
            .context("culling offset overflow")
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Layout {
    pub(crate) arguments: Region,
    pub(crate) item_rows: Region,
    pub(crate) lanes: Region,
    pub(crate) bytes: u32,
}

impl Layout {
    pub(super) fn new(arguments: u64, rows: usize, lanes: u32) -> Result<Self> {
        let arguments = Region {
            offset: 0,
            bytes: u32::try_from(arguments)?,
        };
        let item_rows = Region {
            offset: arguments.bytes,
            bytes: u32::try_from(rows)?,
        };
        let initialized = item_rows
            .offset
            .checked_add(item_rows.bytes)
            .context("culling initialized range overflow")?;
        let lanes = Region {
            offset: initialized
                .checked_add(3)
                .context("culling alignment overflow")?
                & !3,
            bytes: lanes,
        };
        let bytes = lanes
            .offset
            .checked_add(lanes.bytes)
            .context("culling lane range overflow")?;
        Ok(Self {
            arguments,
            item_rows,
            lanes,
            bytes,
        })
    }

    pub(super) fn initialized(self) -> u32 {
        self.item_rows.offset + self.item_rows.bytes
    }

    pub(super) fn prefix(self, rows: &[u8]) -> Result<Vec<u8>> {
        ensure!(
            rows.len() == self.item_rows.bytes as usize,
            "culling item row length mismatch"
        );
        let mut bytes = super::argument_template(u64::from(self.arguments.bytes))?;
        bytes.try_reserve_exact(rows.len())?;
        bytes.extend_from_slice(rows);
        Ok(bytes)
    }

    pub(super) fn row_spans(self, relative: &[u32]) -> Result<Vec<u32>> {
        ensure!(relative.len() % 2 == 0, "incomplete culling item row span");
        let mut spans = Vec::new();
        spans.try_reserve_exact(relative.len())?;
        for pair in relative.chunks_exact(2) {
            let bytes = pair[1]
                .checked_mul(24)
                .context("culling item row span overflow")?;
            spans.extend_from_slice(&[self.item_rows.rebase(pair[0], bytes)?, pair[1]]);
        }
        Ok(spans)
    }

    pub(super) fn lane_offsets(self, relative: &[u32]) -> Result<Vec<u32>> {
        let mut offsets = Vec::new();
        offsets.try_reserve_exact(relative.len())?;
        for &offset in relative {
            // A present array with zero lanes may point exactly at the end.
            offsets.push(self.lanes.rebase(offset, 0)?);
        }
        Ok(offsets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_argument_and_item_rows_are_initialized() -> Result<()> {
        let layout = Layout::new(32, 48, 20)?;
        assert_eq!(
            layout.arguments,
            Region {
                offset: 0,
                bytes: 32
            }
        );
        assert_eq!(
            layout.item_rows,
            Region {
                offset: 32,
                bytes: 48
            }
        );
        assert_eq!(
            layout.lanes,
            Region {
                offset: 80,
                bytes: 20
            }
        );
        assert_eq!(layout.bytes, 100);
        let rows = [0x5a; 48];
        let bytes = layout.prefix(&rows)?;
        assert_eq!(bytes.len(), 80);
        for row in bytes[..32].chunks_exact(16) {
            assert_eq!(row, &[0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        }
        assert_eq!(&bytes[32..], &rows);
        let relative = [0, 1, u32::MAX, 0, 24, 1];
        assert_eq!(layout.row_spans(&relative)?, [32, 1, u32::MAX, 0, 56, 1]);
        assert_eq!(relative[0], 0);
        let lanes = [0, 4, u32::MAX, 4, 20];
        assert_eq!(layout.lane_offsets(&lanes)?, [80, 84, u32::MAX, 84, 100]);
        assert_eq!(lanes[0], 0);
        Ok(())
    }

    #[test]
    fn empty_prefix_and_sentinels_do_not_initialize_lanes() -> Result<()> {
        for lane_bytes in [0, 64] {
            let layout = Layout::new(0, 0, lane_bytes)?;
            assert_eq!(layout.bytes, lane_bytes);
            assert!(layout.prefix(&[])?.is_empty());
            assert!(layout.row_spans(&[])?.is_empty());
            assert!(layout.lane_offsets(&[])?.is_empty());
            assert_eq!(layout.row_spans(&[u32::MAX, 0])?, [u32::MAX, 0]);
            assert_eq!(layout.lane_offsets(&[0, u32::MAX])?, [0, u32::MAX]);
        }
        let padded = Layout::new(16, 3, 4)?;
        assert_eq!(
            (padded.initialized(), padded.lanes.offset, padded.bytes),
            (19, 20, 24)
        );
        Ok(())
    }

    #[test]
    fn rejects_overflow_and_out_of_bounds_rebases() -> Result<()> {
        assert!(Layout::new(1u64 << 32, 0, 0).is_err());
        assert!(Layout::new(16, u32::MAX as usize, 0).is_err());
        assert!(Layout::new(0, u32::MAX as usize, 0).is_err());
        assert!(Layout::new(16, 24, u32::MAX).is_err());
        let layout = Layout::new(16, 24, 8)?;
        assert!(layout.prefix(&[]).is_err());
        assert!(layout.row_spans(&[0]).is_err());
        assert!(layout.row_spans(&[0, u32::MAX]).is_err());
        assert!(layout.row_spans(&[4, 1]).is_err());
        assert!(layout.lane_offsets(&[12]).is_err());
        assert!(layout.lane_offsets(&[1]).is_err());
        Ok(())
    }
}
