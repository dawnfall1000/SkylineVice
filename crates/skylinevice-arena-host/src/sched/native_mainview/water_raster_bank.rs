//! WMG_RasterizeHW variation 1. VS6764 +56C/+5A0 and PS6826 +304/+310
//! select an A1167 group from the low 20 bits of A1159 row +44h. The
//! neighboring rows supply T32 indices at +04h (VS +794) and +34h (PS +444).
use super::water_patch_bank::{self, Bank};
use anyhow::{Context, Result, ensure};
use std::collections::HashSet;

const ROW: usize = 0x54;
const GROUP: usize = 8 * 4;
const NO_GROUP: u32 = 0x000f_ffff;

// VS6779 +40/+68 selects rows by direct instance ID. PS6836 +50/+D8
// reads the same group field and +224/+2E0/+324/+334 follows its links.
// 062DA4E7 (variation 2) can start at a nonzero absolute instance.
// The words here are CPU seeds for remap, never a shader work-list binding.
pub(super) fn direct_seeds(records: &[u8], first: u32, count: u32) -> Result<std::sync::Arc<[u8]>> {
    let end = first
        .checked_add(count)
        .context("water direct instance span overflow")?;
    ensure!(
        end <= u32::from(u16::MAX) + 1 && end as usize <= records.len() / ROW,
        "water direct span {first}..{end} exceeds addressable rows, got {}",
        records.len() / ROW
    );
    Ok((first..end)
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>()
        .into())
}

pub(super) fn remap(records: &[u8], neighbors: &[u8], work: &[u8], count: u32) -> Result<Bank> {
    ensure!(
        records.len() % ROW == 0 && neighbors.len() % GROUP == 0 && work.len() % 4 == 0,
        "water raster misaligned rows/groups/work {}/{}/{}",
        records.len(),
        neighbors.len(),
        work.len()
    );
    ensure!(
        count as usize <= work.len() / 4,
        "water raster needs {count} work words"
    );
    // Keep generator ordering for the seed textures. Freeze the seed count
    // before appending neighbors so their own links cannot pull in stale rows.
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for word in work.chunks_exact(4).take(count as usize) {
        let row = u16::from_le_bytes([word[0], word[1]]);
        if seen.insert(row) {
            rows.push(row);
        }
    }
    for i in 0..rows.len() {
        let row = usize::from(rows[i]);
        let at = row * ROW + 0x44;
        let word = records
            .get(at..at + 4)
            .with_context(|| format!("water raster missing seed row {row}"))?;
        let group = u32::from_le_bytes(word.try_into()?) & NO_GROUP;
        if group == NO_GROUP {
            continue;
        }
        let at = group as usize * GROUP;
        let links = neighbors
            .get(at..at + GROUP)
            .with_context(|| format!("water raster row {row} missing neighbor group {group}"))?;
        for word in links.chunks_exact(4) {
            let link = u32::from_le_bytes(word.try_into()?);
            if link == u32::MAX {
                continue;
            }
            let id = u16::try_from(link).with_context(|| {
                format!("water raster row {row} neighbor {link} exceeds work index")
            })?;
            ensure!(
                usize::from(id) < records.len() / ROW,
                "water raster row {row} missing neighbor {id}"
            );
            if seen.insert(id) {
                rows.push(id);
            }
        }
    }
    let words = u32::try_from(rows.len())?;
    let expanded: Vec<u8> = rows
        .into_iter()
        .flat_map(|id| u32::from(id).to_le_bytes())
        .collect();
    water_patch_bank::remap(records, &expanded, words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn ortho_seeds_only_live_instances_before_direct_neighbors() -> Result<()> {
        let mut records = vec![0; ROW * 4];
        for i in 0..4 {
            put(&mut records, i * ROW + 4, 10 + i as u32);
            put(&mut records, i * ROW + 0x44, NO_GROUP);
        }
        put(&mut records, ROW + 0x44, 0xabc0_0000);
        let mut links = [0xff; GROUP];
        put(&mut links, 4, 3);
        let work = direct_seeds(&records, 0, 2)?;
        assert_eq!(&*work, &[0, 0, 0, 0, 1, 0, 0, 0]);
        let bank = remap(&records, &links, &work, 2)?;
        assert_eq!(bank.indices, [10, 11, 13]);
        assert_eq!(bank.rows, 3);
        assert_eq!(&bank.records[2 * ROW..3 * ROW], &records[2 * ROW..3 * ROW]);
        Ok(())
    }

    #[test]
    fn secondary_seeds_preserve_absolute_indices_and_ignore_unselected_rows() -> Result<()> {
        // Earlier rows reference invalid groups. Only row 127 and its direct
        // neighbor are reachable from the single instance at 062DA4E7.
        let mut records = vec![0; ROW * 129];
        let mut links = [0xff; GROUP];
        put(&mut links, 0, 128);
        for i in 0..127 {
            put(&mut records, i * ROW + 4, 33);
            put(&mut records, i * ROW + 0x44, 99);
        }
        put(&mut records, 127 * ROW + 4, 42);
        put(&mut records, 128 * ROW + 4, 43);
        let work = direct_seeds(&records, 127, 1)?;
        assert_eq!(&*work, &127u32.to_le_bytes());
        let bank = remap(&records, &links, &work, 1)?;
        assert_eq!(bank.indices, [42, 43]);
        assert_eq!(bank.rows, 2);
        assert_eq!(&bank.records[..127 * ROW], &records[..127 * ROW]);
        assert_eq!(
            &bank.records[127 * ROW + 4..127 * ROW + 8],
            &1u32.to_le_bytes()
        );
        assert!(direct_seeds(&records, 127, 3).is_err());
        Ok(())
    }

    #[test]
    fn direct_seeds_cover_exactly_the_16_bit_row_domain() -> Result<()> {
        assert!(direct_seeds(&[], 0, 0)?.is_empty());
        assert!(direct_seeds(&[0; ROW - 1], 0, 1).is_err());
        let records = vec![0; ROW * 65537];
        let words = direct_seeds(&records, 0, 65536)?;
        assert_eq!(&words[65535 * 4..], &65535u32.to_le_bytes());
        assert_eq!(&*direct_seeds(&records, 65535, 1)?, &65535u32.to_le_bytes());
        assert!(direct_seeds(&records, 0, 65537).is_err());
        assert!(direct_seeds(&records, 65535, 2).is_err());
        assert!(direct_seeds(&records, u32::MAX, 2).is_err());
        Ok(())
    }

    #[test]
    fn only_direct_neighbors_of_live_work_contribute() -> Result<()> {
        let mut records = vec![0; ROW * 4];
        put(&mut records, 0x44, 0xabc0_0001);
        put(&mut records, 4, 42);
        put(&mut records, ROW + 0x34, 43);
        put(&mut records, ROW + 4, 42);
        put(&mut records, 2 * ROW + 4, 44);
        put(&mut records, 3 * ROW + 4, 99);
        let mut links = vec![0xff; GROUP * 2];
        put(&mut links, 0, 3); // Only reachable via another neighbor.
        put(&mut links, GROUP, 1);
        put(&mut links, GROUP + 8, 1);
        put(&mut links, GROUP + 28, 2);
        let mut work = [0; 12];
        put(&mut work, 0, 0x1234_0000);
        put(&mut work, 8, 3); // Beyond the published count.
        let bank = remap(&records, &links, &work, 2)?;
        assert_eq!(bank.rows, 3);
        assert_eq!(bank.indices, [42, 43, 44]);
        put(&mut records, 4, 1);
        put(&mut records, ROW + 4, 1);
        put(&mut records, ROW + 0x34, 2);
        put(&mut records, 2 * ROW + 4, 3);
        assert_eq!(bank.records, records);
        Ok(())
    }

    #[test]
    fn seed_also_seen_as_neighbor_still_expands() -> Result<()> {
        let mut records = vec![0; ROW * 3];
        put(&mut records, ROW + 0x44, 1);
        let mut links = vec![0xff; GROUP * 2];
        put(&mut links, 0, 1);
        put(&mut links, GROUP, 2);
        assert_eq!(
            remap(&records, &links, &[0, 0, 0, 0, 1, 0, 0, 0], 2)?.rows,
            3
        );
        Ok(())
    }

    #[test]
    fn sentinels_and_truncated_or_out_of_range_inputs() -> Result<()> {
        let mut records = [0; ROW];
        put(&mut records, 0x44, 0x07ff_ffff);
        assert_eq!(remap(&records, &[], &[0; 4], 1)?.records, records);
        put(&mut records, 0x44, 0);
        let mut links = [0xff; GROUP];
        assert_eq!(remap(&records, &links, &[0; 4], 1)?.rows, 1);
        assert!(remap(&records, &[], &[0; 4], 1).is_err());
        assert!(remap(&records, &links[..GROUP - 1], &[0; 4], 1).is_err());
        assert!(remap(&records[..ROW - 1], &links, &[0; 4], 1).is_err());
        assert!(remap(&records, &links, &[0; 3], 1).is_err());
        assert!(remap(&records, &links, &[0; 4], 2).is_err());
        assert!(remap(&records, &links, &1u32.to_le_bytes(), 1).is_err());
        for invalid in [1, 0x1_0000] {
            put(&mut links, 4, invalid);
            assert!(remap(&records, &links, &[0; 4], 1).is_err());
        }
        Ok(())
    }
}
