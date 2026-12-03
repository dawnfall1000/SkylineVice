//! Bounded section directory for retail Trinity PSR_BVHL. Record payloads are opaque.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Truncated,
    NotTrinity,
    Overflow,
    InvalidDirectory,
    UnsupportedSlotLayout,
    InvalidBounds,
}

const HEADER: usize = 0x100;
pub const NODE_STRIDE: usize = 64;

fn u32_at(src: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(src[at..at + 4].try_into().expect("validated header"))
}

fn u64_at(src: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(src[at..at + 8].try_into().expect("validated header"))
}

fn aligned(n: usize, align: usize) -> Result<usize, Error> {
    Ok(n.checked_add(align - 1).ok_or(Error::Overflow)? & !(align - 1))
}

#[derive(Debug)]
pub struct Tables<'a> {
    pub header: &'a [u8],
    pub flags: u64,
    pub expansion_bytes: u64,
    pub bounds: [f32; 6],
    /// Conditional layout prefix at +0x100, present iff flags & 0x10.
    /// The parser only establishes the stride and count; it does not decode instances.
    pub nested_prefix: &'a [u8],
    pub nested_count_6c: u32,
    /// Raw offsets +0x38/+0x40/+0x48/+0x50, not resolved in this view.
    pub nested_offsets: [u64; 4],
    pub pre_node_words: &'a [u8],
    pub slots: &'a [u8],
    pub slot_count: u32,
    /// RPF physical bytes after the 64-byte slot array. May contain nonzero data.
    pub tail: &'a [u8],
}

impl<'a> Tables<'a> {
    pub fn parse(src: &'a [u8]) -> Result<Self, Error> {
        let header = src.get(..HEADER).ok_or(Error::Truncated)?;
        let flags = u64_at(header, 0x18);
        if !header.starts_with(b"PSR_BVHL") || flags & 0x40000 == 0 {
            return Err(Error::NotTrinity);
        }
        let expansion_bytes = u64_at(header, 0x10) & 0xffff_ffff_ffff;
        let slots_start = usize::try_from(u64_at(header, 0x20)).map_err(|_| Error::Overflow)?;
        let slot_count = u32_at(header, 0x58);
        let nested_count_6c = if flags & 0x10 != 0 {
            u32_at(header, 0x6c)
        } else {
            0
        };
        let nested_bytes = usize::try_from(nested_count_6c)
            .map_err(|_| Error::Overflow)?
            .checked_mul(32)
            .ok_or(Error::Overflow)?;
        let nested_end = HEADER.checked_add(nested_bytes).ok_or(Error::Overflow)?;
        let pre_start = HEADER
            .checked_add(aligned(nested_bytes, 128)?)
            .ok_or(Error::Overflow)?;
        if slots_start < pre_start || slots_start % 4 != 0 {
            return Err(Error::InvalidDirectory);
        }
        let slots_bytes = usize::try_from(slot_count)
            .map_err(|_| Error::Overflow)?
            .checked_mul(NODE_STRIDE)
            .ok_or(Error::Overflow)?;
        let slots_end = slots_start
            .checked_add(slots_bytes)
            .ok_or(Error::Overflow)?;
        // Sample-proven framing for the expandable subtype, not a universal PSR law.
        if flags & 0x40 == 0 || slots_end as u64 != expansion_bytes {
            return Err(Error::UnsupportedSlotLayout);
        }
        let nested_prefix = src.get(HEADER..nested_end).ok_or(Error::Truncated)?;
        let pre_node_words = src.get(pre_start..slots_start).ok_or(Error::Truncated)?;
        let slots = src.get(slots_start..slots_end).ok_or(Error::Truncated)?;
        let bounds = std::array::from_fn(|i| f32::from_bits(u32_at(header, 0x98 + 4 * i)));
        if !bounds.iter().all(|x| x.is_finite()) || (0..3).any(|i| bounds[i] > bounds[i + 3]) {
            return Err(Error::InvalidBounds);
        }
        Ok(Self {
            header,
            flags,
            expansion_bytes,
            bounds,
            nested_prefix,
            nested_count_6c,
            nested_offsets: if flags & 0x10 != 0 {
                std::array::from_fn(|i| u64_at(header, 0x38 + 8 * i))
            } else {
                [0; 4]
            },
            pre_node_words,
            slots,
            slot_count,
            tail: &src[slots_end..],
        })
    }
}
