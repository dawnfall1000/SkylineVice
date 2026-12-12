//! Native 23-dword item consumed by the culling read passes. Offsets refer
//! only to native buffers, and structured view indices reserve zero for direct data.

use anyhow::{Context, Result, bail, ensure};

#[derive(Clone, Copy)]
pub(super) struct Addresses {
    pub(super) worker: u32,
    pub(super) shared: u32,
    pub(super) constants: u32,
    pub(super) rows: u32,
    pub(super) mask: u32,
    pub(super) direct: u32,
    pub(super) counts: u32,
    pub(super) triples: u32,
    pub(super) arguments: u32,
}

const ABSENT: u32 = u32::MAX;
const STRUCTURED: u32 = 1 << 31;

fn offset(base: u32, index: u32, stride: u32) -> Result<u32> {
    index
        .checked_mul(stride)
        .and_then(|bytes| base.checked_add(bytes))
        .filter(|&value| value != ABSENT)
        .context("culling item byte offset overflow or absent sentinel")
}

pub(super) fn encode(
    row: &[u32],
    mesh: &[u32],
    lanes: &[u32],
    addr: Addresses,
) -> Result<[u32; 23]> {
    ensure!(row.len() == 8, "expected eight instance input words");
    ensure!(mesh.len() == 4, "expected four mesh span words");
    ensure!(lanes.len() == 5, "expected five lane offsets");

    // 028C7AEB..7B43: fixed inputs, optional output arrays and repeated rows.
    let mut item = [0; 23];
    item[..3].copy_from_slice(&[addr.worker, addr.shared, addr.constants]);
    item[3..8].copy_from_slice(lanes);
    item[8] = mesh[3];
    item[9] = addr.rows;

    // 024A16CB..1862: the CPU source and the structured view are exclusive.
    item[11] = ABSENT;
    match row[2] {
        0 => {}
        1 => item[11] = offset(addr.direct, row[3], 1)?,
        2 => {
            item[10] = row[3]
                .checked_add(1)
                .filter(|&index| index < STRUCTURED)
                .context("culling structured view index overflow")?;
        }
        kind => bail!("unknown culling source kind {kind}"),
    }
    item[12..17].copy_from_slice(&[ABSENT, addr.mask, row[7], row[0], row[1]]);
    item[19] = ABSENT;
    item[20] = mesh[2];
    item[21] = ABSENT;
    item[22] = offset(addr.arguments, row[5], 16)?;
    match mesh[0] {
        0 => {}
        1 => item[21] = offset(addr.counts, mesh[1], 4)?,
        2 => {
            item[19] = offset(addr.triples, mesh[1], 12)?;
            if row[2] == 2 {
                item[17] = STRUCTURED | item[10];
                ensure!(item[17] != ABSENT, "structured view tag collides with absent sentinel");
            } else if row[2] == 1 {
                item[18] = item[11];
            }
        }
        kind => bail!("unknown culling mesh kind {kind}"),
    }
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADDR: Addresses = Addresses {
        worker: 4,
        shared: 8,
        constants: 12,
        rows: 16,
        mask: 20,
        direct: 100,
        counts: 200,
        triples: 300,
        arguments: 400,
    };
    const LANES: [u32; 5] = [0, ABSENT, 8, 12, ABSENT];
    const DIRECT: [u32; 8] = [7, 9, 1, 64, 16, 5, 6, 11];
    const TRIPLES: [u32; 4] = [2, 4, 17, 36];

    #[test]
    fn direct_triples_rebase_offsets_and_preserve_every_item_field() -> Result<()> {
        assert_eq!(
            encode(&DIRECT, &TRIPLES, &LANES, ADDR)?,
            [
                4, 8, 12, 0, ABSENT, 8, 12, ABSENT, 36, 16, 0, 164, ABSENT, 20, 11, 7, 9,
                0, 164, 348, 17, ABSENT, 480,
            ]
        );
        Ok(())
    }

    #[test]
    fn structured_indices_are_one_based_and_tagged_only_for_triples() -> Result<()> {
        let row = [7, 9, 2, 0, 64, 5, 6, 11];
        let triples = encode(&row, &TRIPLES, &LANES, ADDR)?;
        assert_eq!(&triples[10..13], &[1, ABSENT, ABSENT]);
        assert_eq!(&triples[17..], &[0x8000_0001, 0, 348, 17, ABSENT, 480]);
        for source in [row, DIRECT] {
            let counts = encode(&source, &[1, 4, 17, 36], &LANES, ADDR)?;
            assert_eq!(&counts[17..], &[0, 0, ABSENT, 17, 216, 480]);
        }
        Ok(())
    }

    #[test]
    fn absent_sections_are_never_rebased() -> Result<()> {
        let addr = Addresses {
            rows: ABSENT, mask: ABSENT, direct: ABSENT, counts: ABSENT, triples: ABSENT, ..ADDR
        };
        let item = encode(&[0; 8], &[0; 4], &[ABSENT; 5], addr)?;
        assert_eq!(&item[9..14], &[ABSENT, 0, ABSENT, ABSENT, ABSENT]);
        assert_eq!(&item[17..], &[0, 0, ABSENT, 0, ABSENT, 400]);
        Ok(())
    }

    #[test]
    fn rejects_bad_widths_overflow_and_sentinel_collisions() {
        assert!(encode(&DIRECT[..7], &TRIPLES, &LANES, ADDR).is_err());
        assert!(encode(&DIRECT, &TRIPLES[..3], &LANES, ADDR).is_err());
        assert!(encode(&DIRECT, &TRIPLES, &LANES[..4], ADDR).is_err());
        for (word, value) in [(3, ABSENT - 100), (3, ABSENT), (5, 1 << 28)] {
            let mut row = DIRECT;
            row[word] = value;
            assert!(encode(&row, &TRIPLES, &LANES, ADDR).is_err());
        }
        for index in [0x7fff_fffe, 0x7fff_ffff, ABSENT] {
            let row = [0, 1, 2, index, 64, 0, 1, 0];
            assert!(encode(&row, &TRIPLES, &LANES, ADDR).is_err());
        }
        for kind in [1, 2] {
            assert!(encode(&DIRECT, &[kind, ABSENT, 1, 1], &LANES, ADDR).is_err());
        }
    }
}
