use super::*;

const NAME: &str = "SyntheticCompute";
const MARKER: usize = NAME.len() + 7;
const HEADER: usize = MARKER + 16;
const SPECIALS: usize = 0x60;
const REGISTERS: usize = SPECIALS + 48;
const HEADER_LEN: usize = REGISTERS + 24;
const PAYLOAD: usize = HEADER + HEADER_LEN;

fn write_u32(record: &mut [u8], offset: usize, value: u32) {
    record[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_pointer(record: &mut [u8], field: usize, displacement: i64) {
    record[HEADER + field..HEADER + field + 8].copy_from_slice(&displacement.to_le_bytes());
}

fn synthetic_record() -> Vec<u8> {
    let mut record = vec![0; PAYLOAD + 4];
    record[0] = (NAME.len() + 1) as u8;
    record[1..1 + NAME.len()].copy_from_slice(NAME.as_bytes());
    let outer_len = (record.len() - MARKER) as u32;
    write_u32(&mut record, MARKER - 4, outer_len);
    record[MARKER..MARKER + 8].copy_from_slice(b"sgaProg\0");
    record[HEADER..HEADER + 8].copy_from_slice(b"1234\x18\0\0\0");
    for location in [MARKER + 8, HEADER + 0x40] {
        write_u32(&mut record, location, HEADER_LEN as u32);
        write_u32(&mut record, location + 4, 4);
    }
    write_u32(&mut record, HEADER + 0x4c, 14);
    record[HEADER + 0x58] = 48;
    record[HEADER + 0x5c] = 3;
    write_pointer(&mut record, 0x20, REGISTERS as i64 - 0x20);
    write_pointer(&mut record, 0x28, SPECIALS as i64 - 0x28);
    write_u32(&mut record, HEADER + SPECIALS + 16, 1 << 15);
    for (index, size) in [8, 4, 1].into_iter().enumerate() {
        let pair = HEADER + REGISTERS + index * 8;
        write_u32(&mut record, pair, 0x207 + index as u32);
        write_u32(&mut record, pair + 4, size);
    }
    record[PAYLOAD..].copy_from_slice(&[0x01, 0x23, 0x45, 0x67]);
    record
}

#[test]
fn accepts_valid_synthetic_record() {
    let record = synthetic_record();
    let (payload, metadata) =
        verify_record(&record, NAME, &Sha256::digest(&record).into()).unwrap();
    assert_eq!(record[payload], [0x01, 0x23, 0x45, 0x67]);
    assert_eq!(
        metadata,
        ComputeMetadata {
            target: 14,
            local_size: [8, 4, 1],
            source_wave_size: 32
        }
    );
}

#[test]
fn rejects_binary_stage_even_with_matching_hash_and_name() {
    let mut record = synthetic_record();
    record[HEADER + 0x5a] = 1;
    assert!(matches!(
        verify_record(&record, NAME, &Sha256::digest(&record).into()),
        Err(ResolveError::UnexpectedStage(1))
    ));
}

#[test]
fn rejects_every_truncation() {
    let record = synthetic_record();
    for end in 0..record.len() {
        let truncated = &record[..end];
        assert!(
            matches!(
                verify_record(truncated, NAME, &Sha256::digest(truncated).into()),
                Err(ResolveError::Malformed(_))
            ),
            "accepted a truncation at {end}"
        );
    }
}

#[test]
fn rejects_bad_extent_and_header_array_pointers() {
    let mut record = synthetic_record();
    for location in [MARKER + 8, HEADER + 0x40] {
        write_u32(&mut record, location, u32::MAX);
    }
    assert!(matches!(
        verify_record(&record, NAME, &Sha256::digest(&record).into()),
        Err(ResolveError::Malformed(_))
    ));

    for displacement in [0, -0x20, HEADER_LEN as i64 - 0x20, i64::MAX] {
        let mut record = synthetic_record();
        write_pointer(&mut record, 0x20, displacement);
        assert!(
            matches!(
                verify_record(&record, NAME, &Sha256::digest(&record).into()),
                Err(ResolveError::Malformed(_))
            ),
            "accepted a shader register displacement of {displacement}"
        );
    }
}

#[test]
fn rejects_duplicate_or_zero_dimensions() {
    for (offset, value) in [(0, 0x208), (4, 0)] {
        let mut record = synthetic_record();
        write_u32(&mut record, HEADER + REGISTERS + offset, value);
        assert!(matches!(
            verify_record(&record, NAME, &Sha256::digest(&record).into()),
            Err(ResolveError::Malformed(
                "duplicate or zero workgroup dimension"
            ))
        ));
    }
}

#[test]
fn rejects_header_or_payload_changes_that_keep_structure_valid() {
    let record = synthetic_record();
    let digest = Sha256::digest(&record).into();
    for offset in [HEADER + 0x4c, PAYLOAD] {
        let mut changed = record.clone();
        changed[offset] ^= 1;
        assert!(matches!(
            verify_record(&changed, NAME, &digest),
            Err(ResolveError::IdentityMismatch)
        ));
    }
}

fn synthetic_embedded_program() -> Vec<u8> {
    let mut record = synthetic_record().split_off(HEADER);
    write_u32(&mut record, SPECIALS + 16, 0x21);
    write_u32(&mut record, REGISTERS + 12, 8);
    record
}

#[test]
fn accepts_embedded_wave64_program() {
    let record = synthetic_embedded_program();
    assert_eq!(
        verify_embedded_program(&record, HEADER_LEN, &Sha256::digest(&record).into()).unwrap(),
        ComputeMetadata {
            target: 14,
            local_size: [8, 8, 1],
            source_wave_size: 64,
        }
    );
}

#[test]
fn rejects_malformed_embedded_program() {
    let record = synthetic_embedded_program();
    for end in 0..record.len() {
        let truncated = &record[..end];
        assert!(matches!(
            verify_embedded_program(truncated, HEADER_LEN, &Sha256::digest(truncated).into()),
            Err(ResolveError::Malformed(_))
        ));
    }

    let mut wrong_stage = record.clone();
    wrong_stage[0x5a] = 1;
    assert!(matches!(
        verify_embedded_program(
            &wrong_stage,
            HEADER_LEN,
            &Sha256::digest(&wrong_stage).into()
        ),
        Err(ResolveError::UnexpectedStage(1))
    ));

    let mut bad_register_pointer = record;
    bad_register_pointer[0x20..0x28].fill(0);
    assert!(matches!(
        verify_embedded_program(
            &bad_register_pointer,
            HEADER_LEN,
            &Sha256::digest(&bad_register_pointer).into(),
        ),
        Err(ResolveError::Malformed("missing header array"))
    ));
}

#[test]
fn rejects_changed_embedded_header_or_payload() {
    let record = synthetic_embedded_program();
    let digest = Sha256::digest(&record).into();
    for offset in [0x4c, HEADER_LEN] {
        let mut changed = record.clone();
        changed[offset] ^= 1;
        assert!(matches!(
            verify_embedded_program(&changed, HEADER_LEN, &digest),
            Err(ResolveError::IdentityMismatch)
        ));
    }
}
