//! Byte coverage of a successful 0899F500 payload, relative to request.dest.
use anyhow::{Context, Result, ensure};
use std::ops::Range;

pub(super) fn written_ranges(
    capacity: u32,
    stream: u32,
    n: u16,
    k: u32,
    secondary: Option<(u32, u32)>,
) -> Result<Vec<Range<usize>>> {
    // Both request fields count 16-byte units. Widen before converting to bytes.
    let capacity = usize::try_from(u64::from(capacity) * 16)?;
    let stream = usize::try_from(u64::from(stream) * 16)?;
    let (l, adc) = secondary.unwrap_or_default();
    let mut ranges: Vec<Range<usize>> = Vec::with_capacity(4);
    let mut append = |start: usize, len: usize| -> Result<usize> {
        if len == 0 {
            return Ok(start);
        }
        let end = start.checked_add(len).context("mode 7 payload overflow")?;
        ensure!(
            end <= capacity,
            "mode 7 range {start}..{end} exceeds {capacity}"
        );
        ensure!(
            ranges.last().is_none_or(|previous| previous.end <= start),
            "overlapping mode 7 payload at {start}"
        );
        ranges.push(start..end);
        Ok(end)
    };

    // Eight float4 rows per complete group. Report in address order even
    // though the two stream copies precede the row writes at 089A0303.
    let primary_end = append(0, usize::try_from(u64::from(k / 72) * 128)?)?;
    append(primary_end, usize::try_from(u64::from(l / 56) * 128)?)?;
    append(stream, usize::from(n))?;
    if adc != 0 {
        // The title masks to 16 bits. A wrap onto the primary copy is invalid.
        let aligned = (usize::from(n) + 7) & 0xfff8;
        let start = stream
            .checked_add(aligned)
            .context("mode 7 stream overflow")?;
        append(start, usize::try_from(adc)?)?;
    }
    Ok(ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_complete_groups_and_excludes_both_gaps() {
        assert_eq!(
            written_ranges(27, 25, 9, 143, Some((113, 16))).unwrap(),
            [0..128, 128..384, 400..409, 416..432]
        );
    }

    #[test]
    fn omits_empty_sections_and_allows_touching_ranges() {
        assert!(
            written_ranges(0, 0, 0, 71, Some((55, 0)))
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            written_ranges(9, 8, 16, 72, None).unwrap(),
            [0..128, 128..144]
        );
        assert_eq!(
            written_ranges(9, 8, 0, 0, Some((56, 1))).unwrap(),
            [0..128, 128..129]
        );
    }

    #[test]
    fn rejects_overlap_and_truncation() {
        assert!(written_ranges(16, 7, 1, 72, None).is_err());
        assert!(written_ranges(16, 15, 0, 72, Some((56, 1))).is_err());
        assert!(written_ranges(8192, 0, u16::MAX, 0, Some((0, 1))).is_err());
        assert!(written_ranges(7, 0, 0, 72, None).is_err());
        assert!(written_ranges(1, 0, 17, 0, None).is_err());
        assert!(written_ranges(1, 0, 9, 0, Some((0, 1))).is_err());
        assert!(written_ranges(u32::MAX, u32::MAX, 1, 0, None).is_err());
    }
}
