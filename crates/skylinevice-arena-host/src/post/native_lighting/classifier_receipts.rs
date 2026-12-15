//! CS130 writes one coherent float in the three-record ring at owner+B0.
//! Row 88 may read it only after the actual row 99 writer retires. The
//! caller serializes the read and encode operations, including the CPU copy.
use crate::startup_ctx_interface::water_readback::{ReceiptKey, RecordId, ResultReceipts};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use sv_frame::FrameGeneration;

/// Serialize stock scalar reads against dispatch and writer registration.
/// An untracked write disables subsequent reads, even if the command
/// buffer is submitted after a later publication failure.
pub(super) fn exclusive() -> Result<std::sync::MutexGuard<'static, bool>> {
    static TRUSTED: Mutex<bool> = Mutex::new(true);
    let guard = TRUSTED.try_lock().ok().context("classifier feedback already in use")?;
    ensure!(*guard, "classifier feedback has an untracked GPU writer");
    Ok(guard)
}

// Keep history by allocation, not just by lane. Replacing a lane cannot
// turn its previous pending or aborted writer into a constructor seed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Allocation {
    image: usize,
    shell: u64,
    root: u64,
    generation: u64,
}

impl Allocation {
    fn record(self, lane: usize) -> Result<RecordId> {
        ensure!(
            self.image != 0 && self.shell != 0,
            "null CS130 feedback ring"
        );
        ensure!(lane < 3, "CS130 feedback lane {lane} outside the ring");
        ensure!(
            self.root != 0 && self.generation != 0,
            "missing CS130 feedback allocation"
        );
        Ok(RecordId {
            root: usize::try_from(self.root)?,
            generation: self.generation,
        })
    }
}

struct Writer<K> {
    lane: usize,
    receipts: Arc<ResultReceipts<K>>,
}

type Table<K> = Mutex<BTreeMap<Allocation, Writer<K>>>;
static WRITERS: Table<FrameGeneration> = Mutex::new(BTreeMap::new());

fn encode<K: ReceiptKey>(
    table: &Table<K>,
    allocation: Allocation,
    lane: usize,
    key: K,
) -> Result<()> {
    let record = allocation.record(lane)?;
    ensure!(key.valid(), "invalid CS130 writer {key:?}");
    let mut writers = table.lock().ok().context("CS130 receipt table poisoned")?;
    let writer = writers.entry(allocation).or_insert_with(|| Writer {
        lane,
        receipts: Arc::default(),
    });
    ensure!(
        writer.lane == lane,
        "CS130 record {record:?} moved from lane {} to {lane}",
        writer.lane
    );
    Arc::get_mut(&mut writer.receipts)
        .context("CS130 write during a visibility query")?
        .encoded_record(lane, record, key)
        .with_context(|| format!("CS130 feedback lane {lane} record {record:?} writer {key:?}"))
}

fn visible<K: ReceiptKey>(
    table: &Table<K>,
    allocation: Allocation,
    lane: usize,
    mut retired: impl FnMut(K) -> Result<bool>,
) -> Result<bool> {
    let record = allocation.record(lane)?;
    let receipts = {
        let writers = table.lock().ok().context("CS130 receipt table poisoned")?;
        let Some(writer) = writers.get(&allocation) else {
            return Ok(false); // Caller must still prove the constructor seed.
        };
        ensure!(
            writer.lane == lane,
            "CS130 record {record:?} written on lane {}, read on {lane}",
            writer.lane
        );
        writer.receipts.clone()
    };
    // Poll outside the table lock. The retained Arc keeps this receipt
    // immutable through the query, even on reentry from the frame owner.
    let key = receipts
        .admit(lane, Some(record), &mut retired)
        .with_context(|| format!("CS130 feedback lane {lane} record {record:?}"))?;
    ensure!(
        key.is_some(),
        "CS130 feedback lane {lane} record {record:?} writer has not retired"
    );
    Ok(true)
}

pub(super) fn encoded(
    image: usize,
    shell: u64,
    lane: usize,
    root: u64,
    generation: u64,
    key: FrameGeneration,
) -> Result<()> {
    encode(
        &WRITERS,
        Allocation {
            image,
            shell,
            root,
            generation,
        },
        lane,
        key,
    )
}

pub(super) fn require_visible(
    image: usize,
    shell: u64,
    lane: usize,
    root: u64,
    generation: u64,
) -> Result<bool> {
    visible(
        &WRITERS,
        Allocation {
            image,
            shell,
            root,
            generation,
        },
        lane,
        crate::startup_output::frame_generation_retired,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Allocation = Allocation {
        image: 1,
        shell: 0x1000,
        root: 0x2000,
        generation: 7,
    };

    #[test]
    fn only_the_last_encoded_writer_can_make_a_record_visible() -> Result<()> {
        let table = Table::<u64>::default();
        assert!(!visible(&table, A, 1, |_| panic!("seed has no writer"))?);
        encode(&table, A, 1, 10)?;
        assert!(visible(&table, A, 1, |k| Ok(k == 10))?);
        encode(&table, A, 1, 11)?;
        for stale in [0, 10, 11] {
            assert!(encode(&table, A, 1, stale).is_err());
        }
        assert!(visible(&table, A, 1, |k| Ok(k == 10)).is_err());
        for why in ["aborted", "foreign"] {
            assert!(visible(&table, A, 1, |_| anyhow::bail!("{why}")).is_err());
        }
        assert!(visible(&table, A, 1, |k| {
            assert!(table.try_lock().is_ok());
            assert!(encode(&table, A, 1, 12).is_err());
            Ok(k == 11)
        })?);
        Ok(())
    }

    #[test]
    fn replacing_a_lane_does_not_hide_an_older_record_or_allow_a_lane_switch() -> Result<()> {
        let table = Table::<u64>::default();
        encode(&table, A, 0, 10)?;
        let replacement = Allocation { generation: 8, ..A };
        assert!(!visible(&table, replacement, 0, |_| panic!(
            "recycled address"
        ))?);
        encode(&table, replacement, 0, 1)?;
        assert!(visible(&table, replacement, 0, |k| Ok(k == 1))?);
        assert!(visible(&table, A, 0, |_| Ok(false)).is_err());
        for lane in [1, 2] {
            assert!(visible(&table, A, lane, |_| panic!("wrong lane")).is_err());
            assert!(encode(&table, A, lane, 11).is_err());
        }
        assert!(visible(&table, A, 0, |k| Ok(k == 10))?);
        Ok(())
    }

    #[test]
    fn classifier_rings_are_independent_and_null_identities_are_not_seeds() -> Result<()> {
        let table = Table::<u64>::default();
        encode(&table, A, 2, 1)?;
        for other in [
            Allocation { image: 2, ..A },
            Allocation { shell: 2, ..A },
            Allocation { root: 2, ..A },
        ] {
            assert!(!visible(&table, other, 2, |_| panic!("different record"))?);
        }
        for (bad, lane) in [
            (Allocation { image: 0, ..A }, 0),
            (Allocation { shell: 0, ..A }, 0),
            (Allocation { root: 0, ..A }, 0),
            (Allocation { generation: 0, ..A }, 0),
            (A, 3),
        ] {
            assert!(encode(&table, bad, lane, 2).is_err());
            assert!(visible(&table, bad, lane, |_| panic!("invalid record")).is_err());
        }
        Ok(())
    }
}
