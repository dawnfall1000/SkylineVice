//! Validated runtime reads of pinned PS5 retail compute shaders.

use sha2::{Digest, Sha256};
use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::Path;

mod toolkit;
pub use toolkit::{resolve_toolkit_program, ToolkitProgram};

const ARCHIVE_LEN: u64 = 246_563_760;
const RECORD_OFFSET: u64 = 0x0dbd_13e4;
const RECORD_LEN: usize = 6_156;
const SOURCE_NAME: &str = "vfx_triangleClip:CS_CollectTriangles_1b1466d3_Wrapped";
const RECORD_SHA256: [u8; 32] = [
    0x08, 0xc6, 0xcb, 0xd5, 0xba, 0xa0, 0x6c, 0x34, 0xac, 0x79, 0xb1, 0x45, 0x11, 0x3e, 0xcc, 0x4a,
    0x60, 0x24, 0x33, 0x53, 0xcb, 0xc8, 0xbe, 0x54, 0x55, 0x1f, 0xf2, 0xc0, 0xbb, 0xc5, 0xd1, 0x5d,
];
const FIXED_HEADER_LEN: usize = 0x60;
const AGC_HEADER_MAGIC: &[u8; 8] = b"1234\x18\0\0\0";
const EBOOT_LEN: u64 = 195_555_354;
const CLEAR_TO_PIXEL_NAME: &str = "Agc::Toolkit::cs_dcc_cleartopixel_frags_c";
// The readable retail SELF maps these file-backed ELF VAs with a 0x4e4f0 bias.
const CLEAR_TO_PIXEL_HEADER: u64 = 0x0a3f_2748 + 0x4e4f0;
const CLEAR_TO_PIXEL_CODE: u64 = 0x0a41_fd00 + 0x4e4f0;
const CLEAR_TO_PIXEL_HEADER_LEN: usize = 0x130;
const CLEAR_TO_PIXEL_CODE_LEN: usize = 480;
const CLEAR_TO_PIXEL_HEADER_AND_CODE_SHA256: [u8; 32] = [
    0x1a, 0x52, 0xcd, 0xe3, 0x9f, 0xca, 0xec, 0xae, 0x83, 0x95, 0xf5, 0xb3, 0xb8, 0xd3, 0xa2, 0x97,
    0x27, 0x59, 0xb9, 0x2f, 0x20, 0xb0, 0x45, 0x1b, 0xb0, 0xc4, 0x0c, 0x83, 0xed, 0xe3, 0x01, 0x60,
];

#[derive(Debug)]
pub enum ResolveError {
    Io(io::Error),
    ArchiveLength(u64),
    EbootLength(u64),
    Malformed(&'static str),
    UnexpectedStage(u8),
    IdentityMismatch,
}

impl fmt::Display for ResolveError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(out, "reading local shader input: {error}"),
            Self::ArchiveLength(actual) => write!(
                out,
                "unexpected shaders.rpf length {actual}, expected {ARCHIVE_LEN}"
            ),
            Self::EbootLength(actual) => write!(
                out,
                "unexpected eboot.bin length {actual}, expected {EBOOT_LEN}"
            ),
            Self::Malformed(reason) => write!(out, "invalid shader record: {reason}"),
            Self::UnexpectedStage(id) => write!(out, "expected compute stage (0), found {id}"),
            Self::IdentityMismatch => write!(out, "shader record SHA-256 mismatch"),
        }
    }
}

impl std::error::Error for ResolveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for ResolveError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComputeMetadata {
    pub target: u32,
    pub local_size: [u16; 3],
    pub source_wave_size: u8,
}

/// A checked compute input. The original bytes live only in the owning buffer.
pub struct VerifiedComputeShader {
    name: &'static str,
    record: Vec<u8>,
    payload: Range<usize>,
    metadata: ComputeMetadata,
}

impl VerifiedComputeShader {
    pub fn source_name(&self) -> &'static str {
        self.name
    }

    pub fn metadata(&self) -> ComputeMetadata {
        self.metadata
    }

    /// The declared little-endian payload, including trailing compiler metadata.
    pub fn payload(&self) -> &[u8] {
        &self.record[self.payload.clone()]
    }
}

/// Reads the pinned CollectTriangles record from `dump_root/shaders.rpf`.
/// Call when preparing specialization input and retain the result as needed.
pub fn resolve_collect_triangles(
    dump_root: impl AsRef<Path>,
) -> Result<VerifiedComputeShader, ResolveError> {
    let mut file = File::open(dump_root.as_ref().join("shaders.rpf"))?;
    let length = file.metadata()?.len();
    if length != ARCHIVE_LEN {
        return Err(ResolveError::ArchiveLength(length));
    }
    file.seek(SeekFrom::Start(RECORD_OFFSET))?;
    let mut record = vec![0; RECORD_LEN];
    file.read_exact(&mut record)?;
    let (payload, metadata) = verify_record(&record, SOURCE_NAME, &RECORD_SHA256)?;
    Ok(VerifiedComputeShader {
        name: SOURCE_NAME,
        record,
        payload,
        metadata,
    })
}

/// Reads the verified clear-to-pixel program from the supplied retail SELF.
pub fn resolve_clear_to_pixel(
    dump_root: impl AsRef<Path>,
) -> Result<VerifiedComputeShader, ResolveError> {
    let mut file = File::open(dump_root.as_ref().join("eboot.bin"))?;
    let length = file.metadata()?.len();
    if length != EBOOT_LEN {
        return Err(ResolveError::EbootLength(length));
    }

    let mut record = vec![0; CLEAR_TO_PIXEL_HEADER_LEN + CLEAR_TO_PIXEL_CODE_LEN];
    let (header, payload) = record.split_at_mut(CLEAR_TO_PIXEL_HEADER_LEN);
    file.seek(SeekFrom::Start(CLEAR_TO_PIXEL_HEADER))?;
    file.read_exact(header)?;
    file.seek(SeekFrom::Start(CLEAR_TO_PIXEL_CODE))?;
    file.read_exact(payload)?;
    let metadata = verify_embedded_program(
        &record,
        CLEAR_TO_PIXEL_HEADER_LEN,
        &CLEAR_TO_PIXEL_HEADER_AND_CODE_SHA256,
    )?;
    Ok(VerifiedComputeShader {
        name: CLEAR_TO_PIXEL_NAME,
        payload: CLEAR_TO_PIXEL_HEADER_LEN..record.len(),
        record,
        metadata,
    })
}

fn verify_embedded_program(
    record: &[u8],
    header_len: usize,
    expected_sha256: &[u8; 32],
) -> Result<ComputeMetadata, ResolveError> {
    let (header, payload) = record
        .split_at_checked(header_len)
        .ok_or(ResolveError::Malformed("truncated embedded header"))?;
    let fixed = header
        .get(..FIXED_HEADER_LEN)
        .ok_or(ResolveError::Malformed("truncated embedded header"))?;
    if &fixed[..8] != AGC_HEADER_MAGIC
        || u32_at(fixed, 0x40) as usize != header_len
        || u32_at(fixed, 0x44) as usize != payload.len()
        || payload.is_empty()
        || payload.len() % 4 != 0
    {
        return Err(ResolveError::Malformed("embedded header or payload extent"));
    }
    let metadata = compute_metadata(header, fixed)?;
    if <[u8; 32]>::from(Sha256::digest(record)) != *expected_sha256 {
        return Err(ResolveError::IdentityMismatch);
    }
    Ok(metadata)
}

fn verify_record(
    record: &[u8],
    name: &str,
    expected_sha256: &[u8; 32],
) -> Result<(Range<usize>, ComputeMetadata), ResolveError> {
    use ResolveError::Malformed;

    // Length byte, name, NUL, tag, u32 outer size, then the wrapper.
    let marker = name.len() + 7;
    let header_start = marker + 16;
    let fixed = record
        .get(header_start..header_start + FIXED_HEADER_LEN)
        .ok_or(Malformed("truncated wrapper or header"))?;
    if usize::from(record[0]) != name.len() + 1
        || &record[1..1 + name.len()] != name.as_bytes()
        || record[marker - 6] != 0
    {
        return Err(Malformed("source name"));
    }
    if &record[marker..marker + 8] != b"sgaProg\0" || &fixed[..8] != AGC_HEADER_MAGIC {
        return Err(Malformed("wrapper or AGC magic/version"));
    }
    let header_len = u32_at(fixed, 0x40) as usize;
    let payload_len = u32_at(fixed, 0x44) as usize;
    if header_len < FIXED_HEADER_LEN || payload_len == 0 || payload_len % 4 != 0 {
        return Err(Malformed("header or payload extent"));
    }
    if record[marker + 8..header_start] != fixed[0x40..0x48] {
        return Err(Malformed("header and wrapper size copies differ"));
    }
    if u32_at(record, marker - 4) as usize != record.len() - marker {
        return Err(Malformed("outer extent"));
    }
    let payload_start = header_start
        .checked_add(header_len)
        .ok_or(Malformed("header extent overflow"))?;
    if payload_start.checked_add(payload_len) != Some(record.len()) {
        return Err(Malformed("declared extent does not fit record"));
    }
    if fixed[0x10..0x18] != [0; 8] {
        return Err(Malformed("serialized code pointer"));
    }
    let header = &record[header_start..payload_start];
    let metadata = compute_metadata(header, fixed)?;
    if <[u8; 32]>::from(Sha256::digest(record)) != *expected_sha256 {
        return Err(ResolveError::IdentityMismatch);
    }
    Ok((payload_start..record.len(), metadata))
}

fn compute_metadata(header: &[u8], fixed: &[u8]) -> Result<ComputeMetadata, ResolveError> {
    use ResolveError::Malformed;

    let stage = fixed[0x5a];
    if stage != 0 {
        return Err(ResolveError::UnexpectedStage(stage));
    }
    let special_len = usize::from(u16::from_le_bytes([fixed[0x58], fixed[0x59]]));
    if special_len != 48 {
        return Err(Malformed("special register extent"));
    }
    header_array(header, 0x18, usize::from(fixed[0x5b]) * 8)?;
    let shader_regs = header_array(header, 0x20, usize::from(fixed[0x5c]) * 8)?;
    let specials = header_array(header, 0x28, special_len)?;
    let dispatch_modifier = u32_at(specials, 16);
    let mut local_size = [0; 3];
    for pair in shader_regs.chunks_exact(8) {
        let register = u32_at(pair, 0);
        if (0x207..=0x209).contains(&register) {
            let dimension = &mut local_size[(register - 0x207) as usize];
            let value = u32_at(pair, 4) as u16;
            if *dimension != 0 || value == 0 {
                return Err(Malformed("duplicate or zero workgroup dimension"));
            }
            *dimension = value;
        }
    }
    if local_size.contains(&0) {
        return Err(Malformed("missing workgroup dimension"));
    }
    Ok(ComputeMetadata {
        target: u32_at(fixed, 0x4c),
        local_size,
        source_wave_size: if dispatch_modifier & (1 << 15) == 0 {
            64
        } else {
            32
        },
    })
}

fn header_array(header: &[u8], field: usize, len: usize) -> Result<&[u8], ResolveError> {
    let displacement = i64::from_le_bytes(header[field..field + 8].try_into().unwrap());
    if displacement == 0 {
        return if len == 0 {
            Ok(&[])
        } else {
            Err(ResolveError::Malformed("missing header array"))
        };
    }
    // AGC displacements are relative to the pointer field itself.
    displacement
        .checked_add(field as i64)
        .and_then(|offset| usize::try_from(offset).ok())
        .filter(|&start| start >= FIXED_HEADER_LEN)
        .and_then(|start| header.get(start..start.checked_add(len)?))
        .ok_or(ResolveError::Malformed("array outside shader header"))
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

#[cfg(test)]
mod tests;
