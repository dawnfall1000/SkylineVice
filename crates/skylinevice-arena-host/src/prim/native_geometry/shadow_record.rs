//! VS5146 reads six T32 IDs through USER11 (USER10 + scalar id 1).
//! Relative PCs 071C, 180C, 1924 and 1A40 read words 3, 2, 0..1 and 4..5.
use crate::native_geometry::world_material::MaterialOp;
use anyhow::{Result, bail, ensure};

const SLOTS: usize = 6;

pub(super) fn prepare<T>(
    ops: &[MaterialOp],
    mut lookup: impl FnMut(usize, u32) -> Result<T>,
) -> Result<(Vec<u8>, Vec<T>)> {
    let mut scalars = ops.iter().filter_map(|op| match op {
        MaterialOp::PendingScalar { id, record, bytes } => Some((*id, *record, bytes)),
        _ => None,
    });
    let Some((id, record, bytes)) = scalars.next() else {
        bail!("VS5146 missing scalar id=1 record=missing size=missing");
    };
    if let Some((other, index, data)) = scalars.next() {
        bail!(
            "VS5146 multiple scalars id={id} record={record} size={} and id={other} record={index} size={}",
            bytes.len(), data.len()
        );
    }
    ensure!(
        id == 1 && bytes.len() >= SLOTS * 4 && bytes.len() % 4 == 0,
        "VS5146 invalid scalar id={id} record={record} size={}, expected id=1 and at least six whole words",
        bytes.len()
    );

    // A repeated source ID still occupies a distinct private destination.
    let mut resolved = Vec::with_capacity(SLOTS);
    let mut failures = Vec::new();
    for (dst, word) in bytes.chunks_exact(4).take(SLOTS).enumerate() {
        let source = u32::from_le_bytes(word.try_into().unwrap());
        match lookup(dst, source) {
            Ok(value) => resolved.push((dst, value)),
            Err(error) => failures.push(format!("dst={dst} source={source:#x} {error:#}")),
        }
    }
    if !failures.is_empty() {
        let ready: Vec<_> = resolved.iter().map(|(dst, _)| *dst).collect();
        bail!(
            "VS5146 scalar id={id} record={record} size={} resolved={ready:?} failures=[{}]",
            bytes.len(), failures.join(", ")
        );
    }
    let mut private = bytes.clone();
    for (dst, word) in private.chunks_exact_mut(4).take(SLOTS).enumerate() {
        word.copy_from_slice(&(dst as u32).to_le_bytes());
    }
    Ok((private, resolved.into_iter().map(|(_, value)| value).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(id: u8, bytes: Vec<u8>) -> MaterialOp {
        MaterialOp::PendingScalar { id, record: 9, bytes }
    }

    #[test]
    fn private_slots_keep_duplicate_sources_and_unread_tail() -> Result<()> {
        let words = [42u32, 7, 42, 0x1234_5678, 7, 0, 0xfeed_beef];
        let original: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        let ops = [MaterialOp::DepthPayloadRequired, scalar(1, original.clone())];
        let (private, values) = prepare(&ops, |dst, source| Ok((dst, source)))?;
        assert_eq!(values, words[..6].iter().copied().enumerate().collect::<Vec<_>>());
        let expected: Vec<_> = (0u32..6).flat_map(u32::to_le_bytes).collect();
        assert_eq!(&private[..24], expected.as_slice());
        assert_eq!(&private[24..], &original[24..]);
        assert!(matches!(&ops[1], MaterialOp::PendingScalar { bytes, .. } if bytes == &original));
        Ok(())
    }

    #[test]
    fn failed_lookups_still_check_every_destination() {
        let mut visited = Vec::new();
        let error = prepare(&[scalar(1, vec![0; 24])], |dst, _| {
            visited.push(dst);
            ensure!(!matches!(dst, 1 | 4), "missing-{dst}");
            Ok(dst)
        }).unwrap_err().to_string();
        assert_eq!(visited, [0, 1, 2, 3, 4, 5]);
        assert!(error.contains("resolved=[0, 2, 3, 5]"));
        assert!(error.contains("missing-1") && error.contains("missing-4"));
    }

    #[test]
    fn invalid_scalars_report_metadata_without_reading_descriptors() {
        for ops in [
            vec![],
            vec![scalar(2, vec![211; 24])],
            vec![scalar(1, vec![211; 20])],
            vec![scalar(1, vec![211; 25])],
            vec![scalar(1, vec![211; 24]), scalar(1, vec![211; 28])],
        ] {
            let error = prepare::<()>(&ops, |_, _| panic!("unexpected lookup"))
                .unwrap_err().to_string();
            assert!(error.contains("id=") && error.contains("record=") && error.contains("size="));
            assert!(!error.contains("211"));
        }
    }
}
