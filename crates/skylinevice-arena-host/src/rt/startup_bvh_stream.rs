//! Typed BVH-blob streaming request model, observe-only sink, converted-cache
//! key and synthetic-header contract. std only. NOT wired to retail: no guest
//! entry point is hooked yet (see target/handoff-bvh-stream.md, "What stays
//! open"). Every decision returned today is `Stock`.
//!
//! Evidence for the fields: handoff-bvh-stream.md (ELF VAs in that file).
#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, Ordering};

/// Which engine store the blob belongs to (`BvhDrawableStore` 0E6C4CD8 `pbdr`/`.zbdr`,
/// `BvhDwdStore` 0E6C4DA8 `pbdd`/`.zbdd`, `BvhFragmentStore` 0E6C4E68 `pbft`/`.zbft`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BvhKind {
    Drawable,
    Dictionary,
    Fragment,
}

/// Pack family. `original` content-def subplatform selects BVH4, `trinity` BVH8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BvhFormat {
    Bvh4Original,
    Bvh8Trinity,
}

/// Codec seen on the RPF9 child rows (stored, or raw RFC1951 after a 16-byte zero prefix).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Codec {
    Stored,
    RawDeflate,
}

/// Mounted archive identity. `pack_hash`/`child_hash` are the lowercase slash-folded
/// Murmur3-x64 first-half hashes of the pack name and of the child `.rpf` path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ArchiveId {
    pub(crate) pack_hash: u64,
    pub(crate) child_hash: u64,
    /// Mount generation; bumped when the title unmounts and remounts the pack.
    pub(crate) mount_generation: u32,
}

/// Owned destination of the decoded PSR_BVHL bytes. The title owns a CPU object
/// (store slot) and reads the blob header from it; native code never writes
/// into console GPU memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Destination {
    /// Guest address of the CPU blob buffer (`obj+0x20` base + per-slot offset).
    pub(crate) guest_blob: u64,
    pub(crate) capacity: u64,
    /// Store slot (22 bits, 0x3FFFFF = invalid) and global streaming index (28 bits).
    pub(crate) store_slot: u32,
    pub(crate) global_index: u32,
    /// Allocation generation of the slot; stale completions are dropped.
    pub(crate) generation: u32,
    /// Geometry slot inside the baked object (`a25` of the prepared-row builder).
    pub(crate) geometry_slot: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BvhBlobRequest {
    pub(crate) archive: ArchiveId,
    /// Physical byte offset inside the `_concat.rpf` of the pack (u64).
    pub(crate) offset: u64,
    pub(crate) stored_len: u64,
    pub(crate) decoded_len: u64,
    pub(crate) codec: Codec,
    pub(crate) kind: BvhKind,
    pub(crate) format: BvhFormat,
    /// u64 name hash (Murmur3 of the bare drawable name): the join key to the raster asset.
    pub(crate) name_hash: u64,
    pub(crate) priority: u8,
    /// Frame by which the first use needs the blob (`u64::MAX` = none known).
    pub(crate) first_use_frame: u64,
    pub(crate) destination: Destination,
    /// Receipt serial; FIFO order of completion publication follows this.
    pub(crate) receipt: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    /// Run the stock streaming path unchanged (the only decision in observe mode).
    Stock,
    /// Planned: answer with the converted blob from the packed cache.
    Converted,
}

#[derive(Default)]
pub(crate) struct Counters {
    pub(crate) requests: [AtomicU64; 3],
    pub(crate) bytes_stored: AtomicU64,
    pub(crate) bytes_decoded: AtomicU64,
    pub(crate) bvh8: AtomicU64,
    pub(crate) bvh4: AtomicU64,
    pub(crate) completions: AtomicU64,
    pub(crate) errors: AtomicU64,
    pub(crate) absent_fallbacks: AtomicU64,
    pub(crate) format_mismatch: AtomicU64,
}

impl Counters {
    fn idx(k: BvhKind) -> usize {
        match k {
            BvhKind::Drawable => 0,
            BvhKind::Dictionary => 1,
            BvhKind::Fragment => 2,
        }
    }
    pub(crate) fn observe(&self, r: &BvhBlobRequest) -> Decision {
        self.requests[Self::idx(r.kind)].fetch_add(1, Ordering::Relaxed);
        self.bytes_stored.fetch_add(r.stored_len, Ordering::Relaxed);
        self.bytes_decoded
            .fetch_add(r.decoded_len, Ordering::Relaxed);
        match r.format {
            BvhFormat::Bvh4Original => self.bvh4.fetch_add(1, Ordering::Relaxed),
            BvhFormat::Bvh8Trinity => self.bvh8.fetch_add(1, Ordering::Relaxed),
        };
        Decision::Stock
    }
    pub(crate) fn complete(&self, ok: bool) {
        if ok {
            self.completions.fetch_add(1, Ordering::Relaxed);
        } else {
            self.errors.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Local versioned packed-cache file key. Any input change (source bytes, layout,
/// converter output version) gives a different file name.
pub(crate) const CACHE_FORMAT_VERSION: u32 = 1;

pub(crate) fn cache_file_name(
    r: &BvhBlobRequest,
    converter_version: u32,
    source_hash: u64,
) -> String {
    format!(
        "bvh-v{}-c{}-{}-{}-{:016x}-{:016x}.nbvh",
        CACHE_FORMAT_VERSION,
        converter_version,
        match r.format {
            BvhFormat::Bvh4Original => "b4",
            BvhFormat::Bvh8Trinity => "b8",
        },
        match r.kind {
            BvhKind::Drawable => "dr",
            BvhKind::Dictionary => "dd",
            BvhKind::Fragment => "ft",
        },
        r.name_hash,
        source_hash
    )
}

/// FIFO receipt queue: completions may finish out of order, are published in
/// request order. Errors/short reads are carried as a status in the slot, not
/// dropped; a cancelled slot is published only after its I/O is reaped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Completion {
    Pending,
    Done { bytes: u64 },
    ShortRead { got: u64, want: u64 },
    Error(i32),
    Cancelled,
}

pub(crate) struct ReceiptFifo {
    next_publish: u64,
    base: u64,
    slots: Vec<Completion>,
    cap: usize,
}

impl ReceiptFifo {
    pub(crate) fn new(first_serial: u64, cap: usize) -> Self {
        Self {
            next_publish: first_serial,
            base: first_serial,
            slots: Vec::new(),
            cap,
        }
    }
    /// Bounded: returns `None` (backpressure) when `cap` receipts are outstanding.
    pub(crate) fn issue(&mut self) -> Option<u64> {
        if self.slots.len() >= self.cap {
            return None;
        }
        self.slots.push(Completion::Pending);
        Some(self.base + self.slots.len() as u64 - 1)
    }
    pub(crate) fn finish(&mut self, serial: u64, c: Completion) {
        let i = (serial - self.base) as usize;
        if self.slots[i] == Completion::Pending {
            self.slots[i] = c;
        }
    }
    /// Pops every completed head slot in order.
    pub(crate) fn publish(&mut self) -> Vec<(u64, Completion)> {
        let mut out = Vec::new();
        while let Some(&c) = self.slots.first() {
            if c == Completion::Pending {
                break;
            }
            out.push((self.next_publish, c));
            self.slots.remove(0);
            self.next_publish += 1;
            self.base += 1;
        }
        out
    }
}

/// Per-frame admission for blob->BLAS work (Darner lesson: rehydrate bursts of
/// ~3000 at area entry; builds and rehydrates share one cap, bytes are capped,
/// at least one is always admitted, FIFO with no overtaking). Initial values are
/// starting points to tune on Vulkan, not measured constants.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FrameBudget {
    pub(crate) max_items: u32,
    pub(crate) max_bytes: u64,
}

impl Default for FrameBudget {
    fn default() -> Self {
        Self {
            max_items: 256,
            max_bytes: 64 << 20,
        }
    }
}

impl FrameBudget {
    /// Returns how many of the queued sizes (FIFO) are admitted this frame.
    pub(crate) fn admit(&self, sizes: &[u64]) -> usize {
        let (mut n, mut b) = (0usize, 0u64);
        for &s in sizes {
            if n > 0 && (n as u32 >= self.max_items || b + s > self.max_bytes) {
                break;
            }
            n += 1;
            b += s;
        }
        n
    }
}

/// Synthetic CPU-visible PSR_BVHL header fields the title's readers need
/// (observed readers: 01366FC0 admission/allocation, 064060F0 and 00351970 checks,
/// 0148DDF0 parser, sr builders). Offsets are blob-relative. Offsets marked
/// `unproven` keep a recorded raw value from the converted blob's original
/// header; they are never invented.
pub(crate) const PSR_MAGIC: u64 = 0x4C48_5642_5F52_5350; // "PSR_BVHL"
pub(crate) const HDR_SIZE_OFF: usize = 0x10; // low 48 bits = expansion size in bytes (256-aligned alloc)
pub(crate) const HDR_FLAGS_OFF: usize = 0x18; // bit4 nested/instance tables, bit6 (0x40) expandable, bit18 (0x40000) Trinity
pub(crate) const FLAG_NESTED: u64 = 0x10;
pub(crate) const FLAG_EXPANDABLE: u64 = 0x40;
pub(crate) const FLAG_TRINITY: u64 = 0x40000;

/// Builds the 8-byte-prefix header consistent with the *native* answer sizes.
/// `native_as_size` is the Vulkan AS size (or the compacted size once known),
/// rounded up to 256 here because the title allocates with 0x100 alignment and
/// asserts `bvhSize >= header.size_in_bytes`.
pub(crate) fn synthetic_header(
    format: BvhFormat,
    native_as_size: u64,
    has_nested: bool,
    original_rest: &[u8],
) -> Vec<u8> {
    let size = (native_as_size + 255) & !255;
    let mut h = vec![0u8; 0x100];
    h[..8].copy_from_slice(&PSR_MAGIC.to_le_bytes());
    h[HDR_SIZE_OFF..HDR_SIZE_OFF + 8].copy_from_slice(&(size & 0xFFFF_FFFF_FFFF).to_le_bytes());
    let mut flags = FLAG_EXPANDABLE;
    if has_nested {
        flags |= FLAG_NESTED;
    }
    if format == BvhFormat::Bvh8Trinity {
        flags |= FLAG_TRINITY;
    }
    h[HDR_FLAGS_OFF..HDR_FLAGS_OFF + 8].copy_from_slice(&flags.to_le_bytes());
    // Remaining words: copied from the original header when the converter kept
    // it (unknown semantics), else zero.
    let keep = original_rest.len().min(0x100 - 0x20);
    h[0x20..0x20 + keep].copy_from_slice(&original_rest[..keep]);
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(n: u64) -> BvhBlobRequest {
        BvhBlobRequest {
            archive: ArchiveId {
                pack_hash: 1,
                child_hash: 2,
                mount_generation: 0,
            },
            offset: 0x2E663B0,
            stored_len: 144,
            decoded_len: 976,
            codec: Codec::RawDeflate,
            kind: BvhKind::Drawable,
            format: BvhFormat::Bvh8Trinity,
            name_hash: n,
            priority: 0,
            first_use_frame: u64::MAX,
            destination: Destination {
                guest_blob: 0,
                capacity: 976,
                store_slot: 5,
                global_index: 9,
                generation: 1,
                geometry_slot: 0,
            },
            receipt: 0,
        }
    }

    #[test]
    fn observe_answers_stock_and_counts() {
        let c = Counters::default();
        assert_eq!(c.observe(&req(7)), Decision::Stock);
        assert_eq!(c.requests[0].load(Ordering::Relaxed), 1);
        assert_eq!(c.bvh8.load(Ordering::Relaxed), 1);
        assert_eq!(c.bytes_decoded.load(Ordering::Relaxed), 976);
    }

    #[test]
    fn fifo_publishes_in_order_and_backpressures() {
        let mut f = ReceiptFifo::new(10, 2);
        let a = f.issue().unwrap();
        let b = f.issue().unwrap();
        assert!(f.issue().is_none());
        f.finish(b, Completion::Done { bytes: 1 });
        assert!(f.publish().is_empty());
        f.finish(a, Completion::ShortRead { got: 1, want: 2 });
        let p = f.publish();
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].0, 10);
        assert_eq!(p[1].0, 11);
        assert!(f.issue().is_some());
    }

    #[test]
    fn cancelled_slot_still_published_once() {
        let mut f = ReceiptFifo::new(0, 4);
        let a = f.issue().unwrap();
        f.finish(a, Completion::Cancelled);
        f.finish(a, Completion::Done { bytes: 5 }); // late completion ignored
        assert_eq!(f.publish(), vec![(0, Completion::Cancelled)]);
    }

    #[test]
    fn budget_always_admits_one_and_is_fifo() {
        let b = FrameBudget {
            max_items: 2,
            max_bytes: 100,
        };
        assert_eq!(b.admit(&[500, 1]), 1);
        assert_eq!(b.admit(&[10, 20, 30]), 2);
        assert_eq!(b.admit(&[60, 60]), 1);
        assert_eq!(b.admit(&[]), 0);
    }

    #[test]
    fn header_is_consistent() {
        let h = synthetic_header(BvhFormat::Bvh8Trinity, 1000, true, &[]);
        assert_eq!(u64::from_le_bytes(h[0..8].try_into().unwrap()), PSR_MAGIC);
        assert_eq!(&h[0..8], b"PSR_BVHL");
        assert_eq!(u64::from_le_bytes(h[0x10..0x18].try_into().unwrap()), 1024);
        let fl = u64::from_le_bytes(h[0x18..0x20].try_into().unwrap());
        assert!(fl & FLAG_TRINITY != 0 && fl & FLAG_EXPANDABLE != 0 && fl & FLAG_NESTED != 0);
        let h4 = synthetic_header(BvhFormat::Bvh4Original, 256, false, &[]);
        assert_eq!(
            u64::from_le_bytes(h4[0x18..0x20].try_into().unwrap()) & FLAG_TRINITY,
            0
        );
    }

    #[test]
    fn cache_name_changes_with_inputs() {
        let r = req(0xAB);
        let a = cache_file_name(&r, 1, 5);
        assert_ne!(a, cache_file_name(&r, 2, 5));
        assert_ne!(a, cache_file_name(&r, 1, 6));
        let mut r4 = r;
        r4.format = BvhFormat::Bvh4Original;
        assert_ne!(a, cache_file_name(&r4, 1, 5));
    }
}
