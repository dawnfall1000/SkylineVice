//! Job 82 records every wet update (03162A1A..03162B58) before the
//! per-record mip loops (03162EF4..031630C9).
use anyhow::{Result, ensure};

/// Each pair selects a chain and its dispatch. Zero is the wet update.
pub(super) fn ordered(mip_counts: &[usize]) -> Result<Vec<(usize, usize)>> {
    ensure!(
        (4..=7).contains(&mip_counts.len()),
        "invalid wet record count {}",
        mip_counts.len()
    );
    let mut order: Vec<_> = (0..mip_counts.len()).map(|i| (i, 0)).collect();
    for (i, &count) in mip_counts.iter().enumerate() {
        ensure!(count <= 15, "wet record {i} has {count} mip steps");
        order.extend((1..=count).map(|step| (i, step)));
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_seven_records_update_before_mips() -> Result<()> {
        assert_eq!(
            ordered(&[2, 2, 2, 2, 2, 2, 3])?,
            [
                (0, 0),
                (1, 0),
                (2, 0),
                (3, 0),
                (4, 0),
                (5, 0),
                (6, 0),
                (0, 1),
                (0, 2),
                (1, 1),
                (1, 2),
                (2, 1),
                (2, 2),
                (3, 1),
                (3, 2),
                (4, 1),
                (4, 2),
                (5, 1),
                (5, 2),
                (6, 1),
                (6, 2),
                (6, 3),
            ]
        );
        Ok(())
    }

    #[test]
    fn minimum_batch_keeps_zero_mip_updates() -> Result<()> {
        assert_eq!(ordered(&[0; 4])?, [(0, 0), (1, 0), (2, 0), (3, 0)]);
        assert_eq!(ordered(&[0, 1, 0, 15])?.last(), Some(&(3, 15)));
        Ok(())
    }

    #[test]
    fn rejects_invalid_batch_or_chain_length() {
        assert!(ordered(&[0; 3]).is_err());
        assert!(ordered(&[0; 8]).is_err());
        assert!(ordered(&[1, 1, 1, 16]).is_err());
    }
}
