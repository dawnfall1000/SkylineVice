//! S3 CN-B: `000FC310 ReserveRetailTransientVertexStream(ctx, count, stride, *first)`.
//!
//! Stock [R `target/pseudoc/00/000FC310.c`]: while the stride is unchanged and the page has room
//! the cursor advances (`+75116`) and the CPU write pointer `page + stride*first` is returned
//! with `*first` = the vertex index; on a stride change or a full page a new page of
//! `max(count, 0x1000/stride)` vertices is taken (`*first = 0`). The stock also bumps the cursor
//! so each reservation starts in a fresh 128-byte line (console cache-line separation); natively
//! reservations are adjacent. `count == 0` returns the cursor without advancing.
//!
//! Native: a stream is a ring slice of at least [`VERTEX_PAGE_BYTES`]; the returned pointer is
//! persistently mapped and stays valid (never rewritten) until the recording's fence; the draw
//! binds `stream.slice` at `base_offset` and passes `first_vertex` as `firstVertex`.

use anyhow::{Result, ensure};
use ash::vk;

use super::ring::{FrameRing, RingSlice};

/// `RetailVertexBufferOwner` count/stride backing (0x20000 B at `ctx+0x12528`).
pub const VERTEX_PAGE_BYTES: u64 = 0x2_0000;

#[derive(Clone, Debug)]
pub struct VertexStream {
    pub slice: RingSlice,
    pub stride: u32,
    /// Vertices the slice holds.
    pub capacity: u32,
    /// Next free vertex.
    pub cursor: u32,
    /// Distinguishes streams across pages.
    pub serial: u64,
}

/// What the title gets back (`rax` and `*a4`) plus what the draw owner binds.
#[derive(Clone, Debug)]
pub struct VertexReservation {
    pub ptr: *mut u8,
    pub first_vertex: u32,
    pub buffer: vk::Buffer,
    /// Byte offset of vertex 0 of the stream inside `buffer`.
    pub base_offset: u64,
    pub stride: u32,
    pub stream_serial: u64,
}

/// Per renderer-context transient vertex streams.
#[derive(Default)]
pub struct VertexStreams {
    current: Option<VertexStream>,
    serial: u64,
}

impl VertexStreams {
    pub fn reserve(&mut self, ring: &mut FrameRing, count: u32, stride: u32) -> Result<VertexReservation> {
        ensure!(stride != 0, "transient vertex stream with stride 0 (stock divides 0x1000 by it)");
        let fits = |s: &VertexStream| s.stride == stride && u64::from(s.cursor) + u64::from(count) <= u64::from(s.capacity);
        if !self.current.as_ref().is_some_and(fits) {
            let capacity = u64::from(count).max(VERTEX_PAGE_BYTES / u64::from(stride)).max(1);
            let bytes = capacity * u64::from(stride);
            let slice = ring.alloc(bytes, 16)?;
            self.serial += 1;
            self.current = Some(VertexStream { slice, stride, capacity: u32::try_from(capacity)?, cursor: 0, serial: self.serial });
        }
        let s = self.current.as_mut().expect("stream opened above");
        let first = s.cursor;
        s.cursor += count;
        Ok(VertexReservation {
            // SAFETY: inside the mapped slice (first + count <= capacity).
            ptr: unsafe { s.slice.cpu_ptr().add(first as usize * stride as usize) },
            first_vertex: first,
            buffer: s.slice.buffer,
            base_offset: s.slice.offset,
            stride,
            stream_serial: s.serial,
        })
    }

    /// The stream the next draw consumes (`DrawRetailRectangleAndReleaseTransientVertices`).
    pub fn current(&self) -> Option<&VertexStream> {
        self.current.as_ref()
    }

    /// The recording closed: its slices retire with the ring; the next reserve opens a stream.
    pub fn end_frame(&mut self) {
        self.current = None;
    }
}
