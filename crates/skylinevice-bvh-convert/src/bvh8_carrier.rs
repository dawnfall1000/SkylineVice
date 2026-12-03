//! Lossless *framing* for the observed PS5 Trinity PSR_BVHL carrier.
//! No geometry or metadata semantics are inferred from opaque node bytes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    BadSectionLengths,
    NotPsrBvhl,
    UnrecognizedLayoutWord(u32),
    BadRelativeOffset(u32),
}

/// The two RPF9 output sections, after unpacking the resource. The whole
/// original carrier is retained: downstream tools may inspect offsets without
/// losing flags, masks, compression operands, padding, or unknown records.
#[derive(Debug)]
pub struct Bvh8Carrier<'a> {
    pub raw: &'a [u8],
    pub virtual_section: &'a [u8],
    pub physical_section: &'a [u8],
    pub word_08: u32,
    /// Low 48 bits of PSR header +0x10, used by retail to reserve a
    /// 256-aligned expansion destination. This is not a slice length.
    pub expansion_allocation_bytes: u64,
    pub layout_word: u32,
    /// Resource-relative pointer candidate from PSR header +0x20, checked
    /// against the physical section. The pointed-to records remain opaque.
    pub relative_20: u32,
    pub bytes_at_relative_20: &'a [u8],
}

impl<'a> Bvh8Carrier<'a> {
    pub fn parse(raw: &'a [u8], virtual_len: usize, physical_len: usize) -> Result<Self, Error> {
        if virtual_len.checked_add(physical_len) != Some(raw.len()) || physical_len < 0x24 {
            return Err(Error::BadSectionLengths);
        }
        let (virtual_section, physical_section) = raw.split_at(virtual_len);
        if !physical_section.starts_with(b"PSR_BVHL") {
            return Err(Error::NotPsrBvhl);
        }
        let word = |p| u32::from_le_bytes(std::array::from_fn(|i| physical_section[p + i]));
        let layout_word = word(0x18);
        // Sample-proven discriminator only, not a general BVH8-version test.
        if layout_word != 0x220c2068 {
            return Err(Error::UnrecognizedLayoutWord(layout_word));
        }
        let relative_20 = word(0x20);
        let bytes_at_relative_20 = physical_section
            .get(relative_20 as usize..)
            .filter(|s| !s.is_empty() && relative_20 >= 0x24)
            .ok_or(Error::BadRelativeOffset(relative_20))?;
        Ok(Self {
            raw,
            virtual_section,
            physical_section,
            word_08: word(8),
            expansion_allocation_bytes: u64::from(word(0x10))
                | ((u64::from(word(0x14)) & 0xffff) << 32),
            layout_word,
            relative_20,
            bytes_at_relative_20,
        })
    }
}
