//! PO-16, 038485F2..03848696. CS57 reads CF4E9150 from the 256-byte
//! caller block at rsp+14C0. Only the consumed CPU lanes must be present.
use super::{frame_contract::PostFrame, po16::site};
use anyhow::{Result, ensure};

pub(super) fn build(frame: &PostFrame, [width, height]: [u32; 2]) -> Result<[u8; 256]> {
    let mut out = [0; 256];
    let mut errors = Vec::new();
    if width == 0 || height == 0 {
        errors.push(format!("empty extent {width}x{height}"));
    }

    // The tonemap filler defines its paper-white lane last, so coverage
    // may consist of several adjacent ranges in arbitrary order.
    'fields: for (site, source, offset) in [
        (site::CONSTANTS_157, 0xE4..0xEC, 0),
        (site::TONEMAP_157, 0..0x40, 0x10),
        (site::CONSTANTS_157, 0..0xA0, 0x50),
    ] {
        let Some(record) = frame.cpu_records.get(&site) else {
            errors.push(format!("missing {site:08X} {source:x?}"));
            continue;
        };
        let Some(bytes) = record.bytes.get(source.clone()) else {
            errors.push(format!(
                "short {site:08X} {source:x?}, length {:#x}",
                record.bytes.len()
            ));
            continue;
        };
        let mut cursor = source.start;
        while cursor < source.end {
            let Some(end) = record
                .defined
                .iter()
                .filter(|range| range.contains(&cursor))
                .map(|range| range.end)
                .max()
            else {
                errors.push(format!("undefined {site:08X}+{cursor:#x} in {source:x?}"));
                continue 'fields;
            };
            cursor = end;
        }
        out[offset..offset + bytes.len()].copy_from_slice(bytes);
    }
    ensure!(errors.is_empty(), "CS57 CF4E9150 {errors:?}");
    for (i, extent) in [width, height].into_iter().enumerate() {
        let at = 0xF0 + i * 4;
        out[at..at + 4].copy_from_slice(&(1.0f32 / extent as f32).to_le_bytes());
        out[at + 8..at + 12].copy_from_slice(&extent.to_le_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::{frame_contract::CpuRecord, job30_tests::mock_frame};
    use super::*;

    fn fixture() -> PostFrame {
        let mut frame = mock_frame(-1);
        frame.cpu_records.insert(
            site::CONSTANTS_157,
            CpuRecord {
                bytes: (0..0xEC).collect(),
                defined: vec![0..0xA0, 0xE4..0xEC],
                unresolved: vec!["+0xF0: no guest view".into()],
            },
        );
        frame.cpu_records.insert(
            site::TONEMAP_157,
            CpuRecord {
                bytes: (0x80..0xC0).collect(),
                defined: vec![0..0x38, 0x3C..0x40, 0x38..0x3C],
                unresolved: Vec::new(),
            },
        );
        frame
    }

    #[test]
    fn copies_only_consumed_lanes_and_leaves_padding_zero() -> Result<()> {
        let frame = fixture();
        let block = build(&frame, [1920, 1080])?;
        let constants = &frame.cpu_records[&site::CONSTANTS_157].bytes;
        assert_eq!(&block[..8], &constants[0xE4..0xEC]);
        assert_eq!(&block[8..0x10], &[0; 8]);
        assert_eq!(
            &block[0x10..0x50],
            frame.cpu_records[&site::TONEMAP_157].bytes.as_slice()
        );
        assert_eq!(&block[0x50..0xF0], &constants[..0xA0]);
        assert_eq!(&block[0xF0..0xF4], &(1.0f32 / 1920.0).to_le_bytes());
        assert_eq!(&block[0xF4..0xF8], &(1.0f32 / 1080.0).to_le_bytes());
        assert_eq!(&block[0xF8..0xFC], &1920u32.to_le_bytes());
        assert_eq!(&block[0xFC..], &1080u32.to_le_bytes());
        Ok(())
    }

    #[test]
    fn reports_missing_paper_white_and_short_constants_together() {
        let mut frame = fixture();
        frame
            .cpu_records
            .get_mut(&site::TONEMAP_157)
            .unwrap()
            .defined
            .pop();
        frame
            .cpu_records
            .get_mut(&site::CONSTANTS_157)
            .unwrap()
            .bytes
            .truncate(0xEB);
        let error = build(&frame, [1, 1]).unwrap_err().to_string();
        assert!(
            error.contains("03848397+0x38") && error.contains("short 03848385"),
            "{error}"
        );
    }

    #[test]
    fn rejects_empty_extents_and_absent_records() {
        let frame = fixture();
        assert!(build(&frame, [0, 1]).is_err());
        assert!(build(&frame, [1, 0]).is_err());
        let error = build(&mock_frame(-1), [1, 1]).unwrap_err().to_string();
        assert!(
            error.contains("03848385") && error.contains("03848397"),
            "{error}"
        );
    }
}
