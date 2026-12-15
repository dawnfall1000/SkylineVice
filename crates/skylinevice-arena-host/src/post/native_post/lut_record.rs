//! Per-dispatch storage read of the class-3 LUT record published at 06493254.

use super::{CpuRecord, NativeBinding, RECORD_BYTES};
use crate::native_mainview::services::ArenaConstantRing;
use crate::native_post::compute::{
    BufferFacts, BufferHistory, BufferOrdering, ComputeAccess, PriorAccess, ResourceOwner,
    ResourceSnapshot,
};
use anyhow::{Result, ensure};
use ash::vk;
use sv_prim::bind_tables::VkRingMemory;

fn compute_bytes(record: &CpuRecord) -> Result<&[u8]> {
    ensure!(
        record.unresolved.is_empty(),
        "unresolved LUT record fields: {:?}",
        record.unresolved
    );
    ensure!(
        record.bytes.len() == RECORD_BYTES,
        "LUT record size {}",
        record.bytes.len()
    );
    // fill_record merges adjacent stores. Stack padding remains undefined,
    // and only the base-layer variant writes the last 16 bytes.
    let (extents, body) = record
        .defined
        .split_last()
        .ok_or_else(|| anyhow::anyhow!("LUT record has no defined ranges"))?;
    ensure!(
        body == [
            0..0x728,
            0x730..0x780,
            0x790..0x7e0,
            0x7f0..0x840,
            0x860..0x8b0,
            0x8c0..0x910,
            0x920..0x970
        ] && extents.start == 0x990
            && matches!(extents.end, 0xa80 | RECORD_BYTES),
        "invalid compute LUT record ranges {:?}",
        record.defined
    );
    Ok(&record.bytes)
}

/// Publish once per bake. The caller must not write or reuse this slice
/// after passing it to the dispatch. Its lease follows the frame recording.
pub(super) fn publish(
    ring: &mut ArenaConstantRing,
    record: &CpuRecord,
    batch: u64,
) -> Result<ResourceSnapshot> {
    publish_bytes(ring, compute_bytes(record)?, batch)
}

pub(in crate::native_post) fn publish_bytes(
    ring: &mut ArenaConstantRing, bytes: &[u8], batch: u64,
) -> Result<ResourceSnapshot> {
    let slice = ring.ring.write(bytes, bytes.len() as u64)?;
    let facts = BufferFacts {
        buffer: slice.buffer,
        size: ring.ring.active_buffer_size(&slice)?,
        usage: VkRingMemory::USAGE,
        allocation_generation: slice.generation,
    };
    ring.flush()?;
    let history = BufferHistory {
        buffer: slice.buffer,
        allocation_generation: slice.generation,
        offset: slice.offset,
        size: slice.range,
        writers: Some(PriorAccess {
            stage: vk::PipelineStageFlags2::HOST,
            access: vk::AccessFlags2::HOST_WRITE,
        }),
        readers: PriorAccess::NONE,
    };
    // SAFETY: ArenaConstantRing creates its pages with VkRingMemory. The
    // active page owns this exact slice. Its fresh, nonoverlapping bytes
    // have only the flushed CPU write above. The page cannot be recycled
    // until the recording retires and all outstanding leases are released.
    let owner = unsafe {
        ResourceOwner::Buffer {
            facts: facts.attest(),
            ordering: Some(BufferOrdering::Aggregate(history.attest())),
        }
    };
    Ok(ResourceSnapshot {
        binding: NativeBinding::Buffer {
            owner: "postfx compute constants",
            buffer: slice.buffer,
            offset: slice.offset,
            range: slice.range,
            shader_offset: 0,
            element_stride: None,
            format: None,
            lease: slice.lease,
        },
        batch,
        access: ComputeAccess::StorageRead,
        owner,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{LAYER_BYTES, LAYERS, RecordInputs, fill_record};
    use super::*;

    fn record(base_width: Option<u16>) -> CpuRecord {
        fill_record(&RecordInputs {
            layer: &[0; LAYER_BYTES],
            edge: 33,
            layer_widths: Some([33; LAYERS]),
            base_width,
        })
    }

    #[test]
    fn lut_record_preserves_both_compute_layouts_and_padding() {
        for width in [None, Some(33)] {
            let mut r = record(width);
            r.bytes[0x978] = 0x5a;
            assert_eq!(compute_bytes(&r).unwrap(), r.bytes.as_slice());
        }
    }

    #[test]
    fn lut_record_refuses_missing_or_malformed_publications() {
        let mut r = record(Some(33));
        r.unresolved.push("missing field".into());
        assert!(compute_bytes(&r).is_err());
        r.unresolved.clear();
        r.defined.last_mut().unwrap().end += 1;
        assert!(compute_bytes(&r).is_err());
        r.defined.pop();
        assert!(compute_bytes(&r).is_err());
        let mut r = record(None);
        r.defined[1].start = 0x720;
        assert!(compute_bytes(&r).is_err());
        let mut r = record(None);
        r.bytes.pop();
        assert!(compute_bytes(&r).is_err());
    }
}
