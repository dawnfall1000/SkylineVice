//! 002EB080 derives the two T matrices for A282 from the current proxy and
//! the active camera origin. Keep each pair local to this job and phase.
use super::{TitleMemory, depth_techniques::Packet, depth_transform};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::HashMap;
use sv_prim::bind_tables::ring::RingSlice;

#[derive(Default)]
pub(super) struct Batch {
    // Failed proxies also occupy an entry so repeated passes cannot resample them.
    per_model: bool,
    indices: HashMap<usize, Option<usize>>,
    records: Vec<[u8; 128]>,
    first_error: Option<String>,
}

// 00324BF2..00324C1C selects the same 48-byte row in both pose tables.
// Zero requests the raw proxy transform pair, even when tables are present.
fn embedded_records(record: usize, current: usize, previous: usize) -> Result<(usize, usize)> {
    if record == 0 {
        return Ok((0, 0));
    }
    ensure!(current != 0 && previous != 0, "missing embedded pose table");
    let offset = record.checked_sub(current).context("embedded pose before current table")?;
    ensure!(offset % 48 == 0, "misaligned embedded pose offset {offset:#x}");
    let prior = previous.checked_add(offset).context("previous embedded pose overflow")?;
    Ok((record, prior))
}

impl Batch {
    pub(super) fn capture(
        mem: &dyn TitleMemory,
        camera: Option<usize>,
        packets: &[Packet],
    ) -> Self {
        Self::collect(packets.iter().map(|p| p.item.proxy), |proxy| {
            let camera = camera.context("no successfully published depth camera")?;
            depth_transform::model_transform(mem, camera, proxy)
        })
    }

    /// One alternate range: every packet shares the pair its caller built.
    pub(super) fn fixed(pair: [u8; 128], packets: &[Packet]) -> Self {
        Self::collect(packets.iter().map(|p| p.item.proxy), |_| Ok(pair))
    }

    /// Alternate range with TLS-A28h instances: each model carries the pair
    /// its instance row composed (00316860 003170B8).
    pub(super) fn per_model(pairs: &HashMap<usize, [u8; 128]>, packets: &[Packet]) -> Self {
        let mut batch = Self::collect(packets.iter().map(|p| p.item.model), |model| {
            pairs.get(&model).copied().context("missing alternate instance pair")
        });
        batch.per_model = true;
        batch
    }

    // A carried draw owns one proxy, with potentially distinct poses per model.
    pub(super) fn capture_carried(
        mem: &dyn TitleMemory,
        camera: usize,
        proxy: usize,
        packets: &[Packet],
        records: &HashMap<usize, usize>,
    ) -> Self {
        let mut batch = Self::collect(packets.iter().map(|p| p.item.model), |model| {
            let record = *records.get(&model).context("missing carried pose")?;
            depth_transform::carried_transform::pair(mem, camera, proxy, record, record)
        });
        batch.per_model = true;
        batch
    }

    pub(super) fn capture_embedded(
        mem: &dyn TitleMemory,
        camera: usize,
        proxy: usize,
        packets: &[Packet],
        records: &HashMap<usize, usize>,
        current: usize,
        previous: usize,
        decoded: bool,
    ) -> Self {
        let mut batch = Self::collect(packets.iter().map(|p| p.item.model), |model| {
            let record = *records.get(&model).context("missing embedded pose")?;
            let (now, prior) = embedded_records(record, current, previous)?;
            depth_transform::carried_transform::embedded_pair(mem, camera, proxy, now, prior, decoded)
        });
        batch.per_model = true;
        batch
    }

    pub(super) fn capture_cascade(
        mem: &dyn TitleMemory,
        camera: usize,
        packets: &[Packet],
    ) -> Self {
        Self::capture_component(mem, camera, packets, 0x160)
    }

    pub(super) fn capture_component(
        mem: &dyn TitleMemory,
        camera: usize,
        packets: &[Packet],
        first_offset: usize,
    ) -> Self {
        Self::collect(packets.iter().map(|p| p.item.proxy), |proxy| {
            depth_transform::component_transform(mem, camera, proxy, first_offset)
        })
    }

    fn collect(
        proxies: impl Iterator<Item = usize>,
        mut read: impl FnMut(usize) -> Result<[u8; 128]>,
    ) -> Self {
        let mut batch = Self::default();
        for proxy in proxies {
            batch
                .indices
                .entry(proxy)
                .or_insert_with(|| match read(proxy) {
                    Ok(pair) => {
                        let i = batch.records.len();
                        batch.records.push(pair);
                        Some(i)
                    }
                    Err(error) => {
                        batch
                            .first_error
                            .get_or_insert_with(|| format!("proxy={proxy:#x} {error:#}"));
                        None
                    }
                });
        }
        batch
    }

    fn lookup<'a, T>(&self, proxy: usize, slices: &'a [T]) -> Option<&'a T> {
        slices.get((*self.indices.get(&proxy)?)?)
    }

    pub(super) fn upload(
        self,
        packets: &mut [Packet],
        write: impl FnOnce(&[[u8; 128]]) -> Result<Vec<RingSlice>>,
    ) -> Summary {
        let mut summary = Summary {
            unique: self.indices.len(),
            captured: self.records.len(),
            first_error: self.first_error.clone(),
            ..Default::default()
        };
        for packet in packets.iter_mut() {
            packet.transform = None;
        }
        if self.records.is_empty() {
            return summary;
        }
        // Validate the complete receipt before exposing a single transform.
        let result = write(&self.records).and_then(|slices| {
            ensure!(
                slices.len() == self.records.len(),
                "transform upload returned {} slices for {} records",
                slices.len(),
                self.records.len()
            );
            for slice in &slices {
                ensure!(
                    slice.buffer != vk::Buffer::null()
                        && slice.generation != 0
                        && slice.range == 128
                        && slice.offset % 16 == 0
                        && slice.offset.checked_add(slice.range).is_some(),
                    "invalid transform slice {slice:?}"
                );
            }
            Ok(slices)
        });
        let slices = match result {
            Ok(slices) => slices,
            Err(error) => {
                summary.upload_error = Some(format!("{error:#}"));
                return summary;
            }
        };
        summary.uploaded = slices.len();
        for packet in packets {
            let proxy = packet.item.proxy;
            let key = if self.per_model {
                packet.item.model
            } else {
                proxy
            };
            if let Some(slice) = self.lookup(key, &slices) {
                summary.attached += 1;
                summary
                    .first
                    .get_or_insert((proxy, slice.offset, slice.generation));
                packet.transform = Some(slice.clone());
            }
        }
        summary.last = slices.last().map(|s| (s.offset, s.generation));
        summary
    }
}

#[derive(Default)]
pub(super) struct Summary {
    unique: usize,
    captured: usize,
    uploaded: usize,
    attached: usize,
    first: Option<(usize, u64, u64)>,
    last: Option<(u64, u64)>,
    first_error: Option<String>,
    upload_error: Option<String>,
}

impl Summary {
    pub(super) fn describe(&self) -> String {
        format!(
            "A282 unique={} captured={} uploaded={} attached={} first(proxy,offset,generation)={:?} last(offset,generation)={:?} first_capture_error={:?} upload_error={:?}",
            self.unique,
            self.captured,
            self.uploaded,
            self.attached,
            self.first,
            self.last,
            self.first_error,
            self.upload_error
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_pose_uses_the_same_relative_row_or_raw_pair() -> Result<()> {
        assert_eq!(embedded_records(0, 0, 0)?, (0, 0));
        assert_eq!(embedded_records(0, 0x1000, 0x2400)?, (0, 0));
        assert_eq!(embedded_records(0x1000, 0x1000, 0x2400)?, (0x1000, 0x2400));
        assert_eq!(embedded_records(0x1090, 0x1000, 0x2400)?, (0x1090, 0x2490));
        Ok(())
    }

    #[test]
    fn embedded_pose_rejects_missing_bases_and_invalid_offsets() {
        assert!(embedded_records(48, 0, 0x2400).is_err());
        assert!(embedded_records(0x1030, 0x1000, 0).is_err());
        assert!(embedded_records(0x0fd0, 0x1000, 0x2400).is_err());
        assert!(embedded_records(0x1031, 0x1000, 0x2400).is_err());
        assert!(embedded_records(0x1030, 0x1000, usize::MAX - 47).is_err());
    }

    #[test]
    fn exact_proxy_join_preserves_order_across_missing_transforms() {
        let mut reads = Vec::new();
        let batch = Batch::collect([9, 3, 9, 7, 3].into_iter(), |proxy| {
            reads.push(proxy);
            ensure!(proxy != 3, "missing pair");
            Ok([proxy as u8; 128])
        });
        assert_eq!(reads, [9, 3, 7]);
        assert_eq!(batch.records, [[9; 128], [7; 128]]);
        let generations = [40, 41];
        assert_eq!(batch.lookup(9, &generations), Some(&40));
        assert_eq!(batch.lookup(3, &generations), None);
        assert_eq!(batch.lookup(7, &generations), Some(&41));
        assert_eq!(batch.lookup(55, &generations), None);
        assert_eq!(batch.lookup(7, &generations[..1]), None);
        assert!(batch.first_error.unwrap().contains("proxy=0x3"));
    }

    #[test]
    fn no_successful_capture_skips_upload_and_short_receipts_are_rejected() {
        let failed = Batch::collect([1, 1].into_iter(), |_| anyhow::bail!("no camera"));
        let summary = failed.upload(&mut [], |_| panic!("empty upload"));
        assert_eq!(
            (summary.unique, summary.uploaded, summary.attached),
            (1, 0, 0)
        );
        let batch = Batch::collect([1, 2].into_iter(), |_| Ok([9; 128]));
        let summary = batch.upload(&mut [], |_| Ok(Vec::new()));
        assert!(summary.upload_error.unwrap().contains("0 slices for 2"));
        assert_eq!((summary.uploaded, summary.attached), (0, 0));
    }
}
