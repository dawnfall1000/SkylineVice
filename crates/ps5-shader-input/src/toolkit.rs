//! Verified embedded Toolkit sources from the user's local PS5 retail SELF.
//! The catalog ships locations and hashes, never original or translated programs.

use super::{AGC_HEADER_MAGIC, EBOOT_LEN, FIXED_HEADER_LEN, ResolveError, u32_at};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

// Readable retail SELF's file-backed shader data segment bias.
const SELF_BIAS: u64 = 0x4e4f0;

struct Spec {
    cell: u32,
    header: u32,
    code: u32,
    header_len: usize,
    code_len: usize,
    stage: u8,
    digest: &'static str,
}

// Sorted by original bank slot at ELF 0E7C1EA8..0E7C2090.
const CATALOG: &[Spec] = include!("toolkit_catalog.in");

/// The slot identity, serialized header and exact original ISA input. No AGC
/// runtime object is created and there is no guest pointer in the result.
pub struct ToolkitProgram {
    cell: u32,
    stage: u8,
    header: Vec<u8>,
    code: Vec<u8>,
}

impl ToolkitProgram {
    pub fn cell(&self) -> u32 {
        self.cell
    }
    pub fn stage(&self) -> u8 {
        self.stage
    }
    pub fn header(&self) -> &[u8] {
        &self.header
    }
    pub fn code(&self) -> &[u8] {
        &self.code
    }
}

/// Resolve one selected logical program by its pinned ELF bank slot address.
/// The program ranges and digest are never derived from unchecked file data.
pub fn resolve_toolkit_program(
    dump_root: impl AsRef<Path>,
    cell: u32,
) -> Result<ToolkitProgram, ResolveError> {
    let index = CATALOG
        .binary_search_by_key(&cell, |spec| spec.cell)
        .map_err(|_| ResolveError::Malformed("unknown Toolkit program slot"))?;
    let mut file = File::open(dump_root.as_ref().join("eboot.bin"))?;
    let length = file.metadata()?.len();
    if length != EBOOT_LEN {
        return Err(ResolveError::EbootLength(length));
    }
    let spec = &CATALOG[index];
    let mut header = vec![0; spec.header_len];
    file.seek(SeekFrom::Start(u64::from(spec.header) + SELF_BIAS))?;
    file.read_exact(&mut header)?;
    let mut code = vec![0; spec.code_len];
    file.seek(SeekFrom::Start(u64::from(spec.code) + SELF_BIAS))?;
    file.read_exact(&mut code)?;
    let fixed = header
        .get(..FIXED_HEADER_LEN)
        .ok_or(ResolveError::Malformed("truncated Toolkit header"))?;
    if &fixed[..8] != AGC_HEADER_MAGIC
        || fixed[0x10..0x18] != [0; 8]
        || u32_at(fixed, 0x4c) != 14
        || fixed[0x5a] != spec.stage
        || u32_at(fixed, 0x40) as usize != header.len()
        || u32_at(fixed, 0x44) as usize != code.len()
        || code.is_empty()
        || code.len() % 4 != 0
    {
        return Err(ResolveError::Malformed("Toolkit stage or extent mismatch"));
    }
    let mut sha = Sha256::new();
    sha.update(&header);
    sha.update(&code);
    if format!("{:x}", sha.finalize()) != spec.digest {
        return Err(ResolveError::IdentityMismatch);
    }
    Ok(ToolkitProgram {
        cell,
        stage: spec.stage,
        header,
        code,
    })
}
