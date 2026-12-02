use anyhow::{Context, Result, ensure};

/// One resource's native allocation requirements and inclusive pass lifetime.
#[derive(Clone, Copy, Debug)]
pub struct TransientRequest {
    pub size: u64,
    pub alignment: u64,
    pub first_pass: u32,
    pub last_pass: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TransientLayout {
    /// Binding offsets in input order.
    pub offsets: Vec<u64>,
    pub allocation_size: u64,
}

#[derive(Clone, Copy)]
struct LiveRange {
    start: u64,
    end: u64,
    last_pass: u32,
}

/// Place resources compatible with the same native allocation. Callers must
/// separate dedicated allocations and enforce GPU dependencies for aliased
/// resources across passes. Granularity separates adjacent resource bindings
/// even if their linear and optimal-tiling classes differ.
pub fn place_transients(
    requests: &[TransientRequest],
    granularity: u64,
    budget: u64,
) -> Result<TransientLayout> {
    ensure!(granularity.is_power_of_two(), "invalid binding granularity");
    for (index, request) in requests.iter().enumerate() {
        ensure!(request.size != 0, "resource {index} has zero size");
        ensure!(
            request.alignment.is_power_of_two(),
            "resource {index} has invalid binding alignment"
        );
        ensure!(
            request.first_pass <= request.last_pass,
            "resource {index} has an inverted lifetime"
        );
    }

    let mut order: Vec<_> = (0..requests.len()).collect();
    order.sort_by_key(|&index| requests[index].first_pass);
    let mut live: Vec<LiveRange> = Vec::new();
    let mut offsets = vec![0; requests.len()];
    let mut allocation_size = 0;

    for index in order {
        let request = requests[index];
        live.retain(|range| range.last_pass >= request.first_pass);
        let alignment = request.alignment.max(granularity);
        let span = align_up(request.size, granularity)?;
        let mut start = 0_u64;
        let mut insertion = 0;
        for range in &live {
            let end = start
                .checked_add(span)
                .context("transient binding end overflow")?;
            if end <= range.start {
                break;
            }
            start = align_up(range.end, alignment)?;
            insertion += 1;
        }
        let end = start
            .checked_add(span)
            .context("transient allocation size overflow")?;
        ensure!(
            end <= budget,
            "resource {index} requires an allocation of {end} bytes, above the {budget}-byte budget"
        );
        live.insert(
            insertion,
            LiveRange {
                start,
                end,
                last_pass: request.last_pass,
            },
        );
        offsets[index] = start;
        allocation_size = allocation_size.max(end);
    }
    Ok(TransientLayout {
        offsets,
        allocation_size,
    })
}

fn align_up(value: u64, alignment: u64) -> Result<u64> {
    let mask = alignment - 1;
    Ok(value
        .checked_add(mask)
        .context("transient alignment overflow")?
        & !mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_storage_only_after_the_last_pass() -> Result<()> {
        let first = TransientRequest {
            size: 96,
            alignment: 16,
            first_pass: 0,
            last_pass: 2,
        };
        let overlaps = TransientRequest {
            first_pass: 2,
            last_pass: 4,
            ..first
        };
        let reuses = TransientRequest {
            first_pass: 3,
            last_pass: 3,
            ..first
        };
        assert_eq!(
            place_transients(&[overlaps, reuses, first], 64, 256)?,
            TransientLayout {
                offsets: vec![128, 0, 0],
                allocation_size: 256
            }
        );
        assert!(place_transients(&[overlaps, first], 64, 255).is_err());
        Ok(())
    }

    #[test]
    fn respects_native_alignment_and_rejects_overflow() -> Result<()> {
        let small = TransientRequest {
            size: 16,
            alignment: 16,
            first_pass: 0,
            last_pass: 0,
        };
        let aligned = TransientRequest {
            alignment: 256,
            ..small
        };
        let layout = place_transients(&[small, aligned], 64, 320)?;
        assert_eq!(layout.offsets, [0, 256]);
        assert_eq!(layout.allocation_size, 320);
        let huge = TransientRequest {
            size: u64::MAX,
            ..small
        };
        assert!(place_transients(&[huge], 64, u64::MAX).is_err());
        Ok(())
    }
}
