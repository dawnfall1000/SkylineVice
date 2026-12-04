//! PS5 retail AWC container ("ADAT", little-endian) as read by the stock
//! engine parser at ELF 0x0837CD30 (header walk 0x0837CF49..0x0837D12F).
//!
//! Header prefix rules are the engine's, verified against all 7,160 headers in
//! the local `audio_concat.rpf`:
//! - `+4` u16 version must be 1 (0x0837CFB7), `+6` u16 flags, `+8` stream
//!   count, `+0xC` header end (stored at +0x58, 0x0837D12C).
//! - flags 0x40 (bit 0x16 of the dword): u32 at +0x10, fields start at +0x14.
//! - flags 0x01 (bit 0x10): u16 chunk index per stream (0x0837D081).
//! - flags 0x20 (bit 0x15): u32 then u32 per stream (0x0837D093..0x0837D0D3).
//! - then u32 stream info per stream (id = low 29 bits, chunk count = top 3),
//!   then u64 chunk records (type = top 8, size = next 28, offset = low 28).
//!
//! Multichannel streaming layout (flags 0x04; stream id 0 carries the format):
//! chunk 0x48 is the stream format, 0xA3 the block seek table, 0x55 the data.

use std::fmt;

pub const CHUNK_DATA: u8 = 0x55;
pub const CHUNK_STREAM_FORMAT: u8 = 0x48;
pub const CHUNK_SEEK_TABLE: u8 = 0xA3;
/// AWC codec 11: the engine voice factory format 0xB (ELF 0x00B099EA) that
/// creates AJM codec 24 (Opus) at 0x00B09BF9.
pub const CODEC_OPUS: u8 = 11;
/// Page size of the multichannel block payload; the engine group builder
/// falls back to the same 0x800 at ELF 0x0078A971.
pub const PAGE_BYTES: usize = 0x800;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AwcError {
    Truncated(&'static str),
    Magic([u8; 4]),
    Version(u16),
    HeaderSize { declared: u32, computed: usize },
    NotMultichannel(u16),
    MissingChunk(u8),
    ChunkRange { kind: u8, offset: u32, size: u32 },
    Block { block: usize, reason: String },
}

impl fmt::Display for AwcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated(what) => write!(f, "AWC truncated at {what}"),
            Self::Magic(m) => write!(f, "AWC magic {m:02x?} is not little-endian ADAT"),
            Self::Version(v) => write!(f, "AWC version {v} refused (engine requires 1 at 0x0837CFB7)"),
            Self::HeaderSize { declared, computed } => {
                write!(f, "AWC header end {declared:#x} != computed {computed:#x}")
            }
            Self::NotMultichannel(flags) => write!(f, "AWC flags {flags:#06x} lack multichannel bit 0x04"),
            Self::MissingChunk(t) => write!(f, "AWC multichannel stream lacks chunk {t:#04x}"),
            Self::ChunkRange { kind, offset, size } => {
                write!(f, "AWC chunk {kind:#04x} range {offset:#x}+{size:#x} outside container")
            }
            Self::Block { block, reason } => write!(f, "AWC block {block}: {reason}"),
        }
    }
}

impl std::error::Error for AwcError {}

fn u16_at(b: &[u8], p: usize, what: &'static str) -> Result<u16, AwcError> {
    b.get(p..p + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or(AwcError::Truncated(what))
}
fn u32_at(b: &[u8], p: usize, what: &'static str) -> Result<u32, AwcError> {
    b.get(p..p + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
        .ok_or(AwcError::Truncated(what))
}
fn u64_at(b: &[u8], p: usize, what: &'static str) -> Result<u64, AwcError> {
    b.get(p..p + 8)
        .map(|s| u64::from_le_bytes(s.try_into().unwrap()))
        .ok_or(AwcError::Truncated(what))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk {
    pub kind: u8,
    pub size: u32,
    pub offset: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub id: u32,
    pub chunks: Vec<Chunk>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub flags: u16,
    pub header_end: u32,
    pub prefix_bytes: usize,
    pub streams: Vec<Stream>,
}

impl Header {
    /// Parse from the first bytes of the container (at least `header_end`).
    pub fn parse(b: &[u8]) -> Result<Self, AwcError> {
        let magic: [u8; 4] = b.get(0..4).ok_or(AwcError::Truncated("magic"))?.try_into().unwrap();
        if &magic != b"ADAT" {
            return Err(AwcError::Magic(magic));
        }
        let version = u16_at(b, 4, "version")?;
        if version != 1 {
            return Err(AwcError::Version(version));
        }
        let flags = u16_at(b, 6, "flags")?;
        let n = u32_at(b, 8, "stream count")? as usize;
        let header_end = u32_at(b, 12, "header end")?;
        if n == 0 || n > 4096 {
            return Err(AwcError::Truncated("stream count"));
        }
        let mut p = 16usize;
        if flags & 0x40 != 0 {
            p += 4;
        }
        if flags & 0x01 != 0 {
            p += 2 * n;
        }
        if flags & 0x20 != 0 {
            p += 4 + 4 * n;
        }
        let prefix_bytes = p - 16;
        let mut infos = Vec::with_capacity(n);
        for i in 0..n {
            infos.push(u32_at(b, p + 4 * i, "stream info")?);
        }
        p += 4 * n;
        let mut streams = Vec::with_capacity(n);
        for v in infos {
            let mut chunks = Vec::new();
            for _ in 0..(v >> 29) {
                let c = u64_at(b, p, "chunk record")?;
                p += 8;
                chunks.push(Chunk {
                    kind: (c >> 56) as u8,
                    size: ((c >> 28) & 0x0FFF_FFFF) as u32,
                    offset: (c & 0x0FFF_FFFF) as u32,
                });
            }
            streams.push(Stream { id: v & 0x1FFF_FFFF, chunks });
        }
        if p != header_end as usize {
            return Err(AwcError::HeaderSize { declared: header_end, computed: p });
        }
        Ok(Self { flags, header_end, prefix_bytes, streams })
    }

    pub fn is_multichannel(&self) -> bool {
        self.flags & 0x04 != 0
    }

    fn chunk(&self, kind: u8) -> Option<Chunk> {
        self.streams.iter().find(|s| s.id == 0)?.chunks.iter().copied().find(|c| c.kind == kind)
    }
}

/// One channel record of the 0x48 stream format (16 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Channel {
    pub id: u32,
    /// Total samples; interleaved count when `stem_channels` is 2.
    pub samples: u32,
    /// Headroom in hundredths of a dB (applied by the engine voice, not AJM).
    pub headroom: i16,
    pub rate: u16,
    pub codec: u8,
    /// Inferred: Opus channels per stem. Matches the TOC stereo bit of every
    /// packet in the three local 8-stem banks (1 = mono, 2 = stereo).
    pub stem_channels: u8,
    pub reserved: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFormat {
    pub block_count: u32,
    pub block_size: u32,
    pub channels: Vec<Channel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Multichannel {
    pub header: Header,
    pub format: StreamFormat,
    pub seek: Vec<u32>,
    pub data: Chunk,
}

impl Multichannel {
    /// `awc` must cover the whole container (header + data chunk).
    pub fn parse(awc: &[u8]) -> Result<Self, AwcError> {
        let header = Header::parse(awc)?;
        if !header.is_multichannel() {
            return Err(AwcError::NotMultichannel(header.flags));
        }
        let get = |kind: u8| -> Result<(Chunk, &[u8]), AwcError> {
            let c = header.chunk(kind).ok_or(AwcError::MissingChunk(kind))?;
            let s = awc
                .get(c.offset as usize..c.offset as usize + c.size as usize)
                .ok_or(AwcError::ChunkRange { kind, offset: c.offset, size: c.size })?;
            Ok((c, s))
        };
        let (_, sf) = get(CHUNK_STREAM_FORMAT)?;
        let block_count = u32_at(sf, 0, "format block count")?;
        let block_size = u32_at(sf, 4, "format block size")?;
        let nch = u32_at(sf, 8, "format channel count")? as usize;
        let mut channels = Vec::with_capacity(nch);
        for c in 0..nch {
            let p = 12 + 16 * c;
            let r = sf.get(p..p + 16).ok_or(AwcError::Truncated("format channel"))?;
            channels.push(Channel {
                id: u32::from_le_bytes(r[0..4].try_into().unwrap()),
                samples: u32::from_le_bytes(r[4..8].try_into().unwrap()),
                headroom: i16::from_le_bytes([r[8], r[9]]),
                rate: u16::from_le_bytes([r[10], r[11]]),
                codec: r[12],
                stem_channels: r[13],
                reserved: u16::from_le_bytes([r[14], r[15]]),
            });
        }
        let (_, st) = get(CHUNK_SEEK_TABLE)?;
        let seek = (0..block_count as usize)
            .map(|i| u32_at(st, 4 * i, "seek table"))
            .collect::<Result<Vec<_>, _>>()?;
        let (data, _) = get(CHUNK_DATA)?;
        Ok(Self { header, format: StreamFormat { block_count, block_size, channels }, seek, data })
    }

    /// Bytes of block `i` inside the data chunk (last block may be short).
    pub fn block<'a>(&self, awc: &'a [u8], i: usize) -> Result<&'a [u8], AwcError> {
        let bs = self.format.block_size as usize;
        let start = i * bs;
        let len = (self.data.size as usize).saturating_sub(start).min(bs);
        if len == 0 {
            return Err(AwcError::Block { block: i, reason: "beyond data chunk".into() });
        }
        let at = self.data.offset as usize + start;
        awc.get(at..at + len)
            .ok_or(AwcError::ChunkRange { kind: CHUNK_DATA, offset: self.data.offset, size: self.data.size })
    }
}

/// Per-channel record at the head of each block (24 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockChannel {
    pub start_entry: i32,
    pub page_count: u32,
    /// Pre-roll samples at the head of the block (same unit as
    /// `block_samples`). Verified by `sv-awc-probe decode`: for every
    /// non-final block, `block_samples - skip_samples` equals the seek-table
    /// delta to the next block on all stems of the three local 8-stem banks.
    pub skip_samples: u32,
    /// Packet samples in this block, including pre-roll; interleaved count
    /// for stereo stems.
    pub block_samples: u32,
    pub unk16: u32,
    pub unk20: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block<'a> {
    pub channels: Vec<BlockChannel>,
    pub page_samples: Vec<Vec<u32>>,
    /// Pages per channel, each `PAGE_BYTES` long.
    pub pages: Vec<Vec<&'a [u8]>>,
}

impl<'a> Block<'a> {
    pub fn parse(block: &'a [u8], nch: usize, index: usize) -> Result<Self, AwcError> {
        let err = |reason: String| AwcError::Block { block: index, reason };
        let mut channels = Vec::with_capacity(nch);
        for c in 0..nch {
            let r = block.get(24 * c..24 * c + 24).ok_or_else(|| err("channel record".into()))?;
            let w = |o: usize| u32::from_le_bytes(r[o..o + 4].try_into().unwrap());
            channels.push(BlockChannel {
                start_entry: w(0) as i32,
                page_count: w(4),
                skip_samples: w(8),
                block_samples: w(12),
                unk16: w(16),
                unk20: w(20),
            });
        }
        let mut p = 24 * nch;
        let mut page_samples = Vec::with_capacity(nch);
        for ch in &channels {
            let n = ch.page_count as usize;
            let t = (0..n)
                .map(|i| u32_at(block, p + 4 * i, "page table"))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| err(e.to_string()))?;
            p += 4 * n;
            page_samples.push(t);
        }
        let mut at = p.div_ceil(PAGE_BYTES) * PAGE_BYTES;
        let mut pages = Vec::with_capacity(nch);
        for (c, ch) in channels.iter().enumerate() {
            let mut v = Vec::with_capacity(ch.page_count as usize);
            for _ in 0..ch.page_count {
                let pg = block
                    .get(at..at + PAGE_BYTES)
                    .ok_or_else(|| err(format!("channel {c} page at {at:#x} outside block")))?;
                v.push(pg);
                at += PAGE_BYTES;
            }
            pages.push(v);
        }
        Ok(Self { channels, page_samples, pages })
    }
}

/// Packets of one page exactly as the engine group builder walks them
/// (ELF 0x0078A97F..0x0078A9D8): signed LE 16-bit length, zero ends the page.
/// A negative length or overrun is returned as `Err(offset)`.
pub fn page_packets(page: &[u8]) -> Result<Vec<&[u8]>, usize> {
    let mut out = Vec::new();
    let mut q = 0usize;
    while q + 2 <= page.len() {
        let n = i16::from_le_bytes([page[q], page[q + 1]]);
        if n == 0 {
            break;
        }
        if n < 0 {
            return Err(q);
        }
        let n = n as usize;
        let pkt = page.get(q + 2..q + 2 + n).ok_or(q)?;
        out.push(pkt);
        q += 2 + n;
    }
    Ok(out)
}

/// Samples per channel of one Opus packet at 48 kHz (RFC 6716 3.1), or None.
pub fn opus_packet_samples(p: &[u8]) -> Option<usize> {
    let toc = *p.first()?;
    let cfg = toc >> 3;
    let per_frame = if cfg < 12 {
        [480, 960, 1920, 2880][(cfg & 3) as usize]
    } else if cfg < 16 {
        [480, 960][(cfg & 1) as usize]
    } else {
        [120, 240, 480, 960][(cfg & 3) as usize]
    };
    let frames = match toc & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => (*p.get(1)? & 0x3F) as usize,
    };
    (frames > 0).then_some(per_frame * frames)
}

pub fn opus_packet_stereo(p: &[u8]) -> Option<bool> {
    p.first().map(|t| t & 4 != 0)
}
