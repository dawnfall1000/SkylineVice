//! Row 252 drain: native lowering of the deferred `0E3D1F08` buffer views that stock builds with
//! `call 014CA270` (`08530402`, retail ELF VAs; PE RVA = VA + 0x10000).
//!
//! Stock (`0852FE10` drain, `08530137..0853073E`, static): for a queued view over a buffer
//! backing whose kind is not `0x1600` (structured V#, popped inline from the legacy pool
//! `0E3BEC80` at `08530358`), the drain
//!   1. reads the request `{first, count, typed}` (`node+0x60/0x64/0x68`, copied from the record
//!      at `+0x34/+0x38/+0x3C`),
//!   2. clamps it against `elements * stride` in stride units (`085302C0..08530306`; a first
//!      element past the end becomes `total / stride - 1`, the count is cut to `total / stride - first`),
//!   3. calls `014CA270(record, backing, &request)`, which validates against the title format tables
//!      and pops one `0E3BEC80` slot (INT 41 on exhaustion) to encode a V# (`0853040B`, failure
//!      `int 0x41` at `08530416`).
//! Only (3) is console state. Inputs still carry engine meaning here (kind, count, stride, range),
//! so the native owner keeps steps 1-2 and replaces step 3 with a byte range over the native
//! buffer, using the same validation port the other buffer-view owners use
//! (`startup_prim_misc::plan_buffer_view`). The typed-format override (`typed != 0`) and the
//! texel-format lane are not lowered: they reject before anything is published and the stock
//! drain replays unchanged.
//!
//! By the drain order the planner (`08530C20`) has already published `backing+0x18` (a page
//! aligned VA), so the validation runs with a synthetic non-null, 64 KiB aligned base: the
//! alignment checks then only depend on the view offset, exactly as in stock where the base is
//! page aligned.

use crate::startup_prim_misc::{Layout, Object, Tables, plan_buffer_view};
use anyhow::{Result, bail, ensure};

/// Stand-in for the planner-published `backing+0x18` page address (stock bases are 64 KiB aligned).
const PLANNED_BASE: usize = 0x1_0000;

/// A lowered view as `(first, count, stride)` in bytes (`stride == 1`), the form the placement
/// consumes for storage-buffer ranges.
pub(crate) type ByteRange = (u32, u32, u32);

/// Engine buffer description (`+0x08` element count, `+0x0C & 0xFFF` stride, `+0x10` kind word).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BufferDesc {
    pub(crate) elements: u32,
    pub(crate) stride: u32,
    pub(crate) kind_word: u32,
}

/// Stock clamp of `085302C0..08530306` in stride units.
fn clamp_request(desc: &BufferDesc, first: u32, count: u32) -> Result<(u32, u32)> {
    ensure!(desc.stride != 0, "buffer view clamp over a zero stride (stock divides by it)");
    let total = desc
        .elements
        .checked_mul(desc.stride)
        .ok_or_else(|| anyhow::anyhow!("buffer size overflows the stock 32-bit product"))?;
    let units = total / desc.stride;
    let mut first = first;
    if first.wrapping_mul(desc.stride) >= total {
        ensure!(units != 0, "buffer view over an empty buffer");
        first = units - 1;
    }
    let mut count = count;
    if count.wrapping_add(first).wrapping_mul(desc.stride) > total {
        count = units - first;
    }
    Ok((first, count))
}

/// Lower one queued sampled view of a non-`0x1600` buffer kind. `Err` means "do not publish"
/// (stock replays the drain, including its own failure paths).
pub(crate) fn lower_sampled_buffer_view(
    desc: &BufferDesc,
    first: u32,
    count: u32,
    typed: u32,
    tables: &Tables<'_>,
) -> Result<ByteRange> {
    ensure!(typed == 0, "buffer view typed-format override {typed:#x} is not lowered");
    let (first, count) = clamp_request(desc, first, count)?;
    let object = Object {
        count: desc.elements,
        stride: desc.stride,
        kind_word: desc.kind_word,
        backing: PLANNED_BASE,
    };
    let Some(plan) = plan_buffer_view(&object, [first, count, 0], tables)? else {
        bail!("014CA270 validation fails for this view (stock INT 41 path)");
    };
    match plan.layout {
        Layout::Structured | Layout::Raw => {}
        Layout::Typed { code, .. } => bail!("typed texel buffer view of format {code:#x} is not lowered"),
    }
    let offset = u32::try_from(plan.byte_offset)
        .map_err(|_| anyhow::anyhow!("buffer view offset {:#x} exceeds 32 bits", plan.byte_offset))?;
    let len = u32::try_from(plan.byte_len)
        .map_err(|_| anyhow::anyhow!("buffer view length {:#x} exceeds 32 bits", plan.byte_len))?;
    Ok((offset, len, 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables_run<T>(run: impl FnOnce(&Tables<'_>) -> T) -> T {
        // Same stand-ins as the buffer-view owner tests: id 5 is a 1-byte element row.
        let mut conversion = vec![0xFFu64; 0xB7];
        conversion[5] = 1;
        let mut alias = vec![0u8; 0x3D * 10];
        alias[10] = 0; // row 1: base 1 << shift 0
        alias[13] = 1;
        let bits = vec![0u32; 0x7F];
        let map = |_c: i32, _a: u32| 0u64;
        let validate = |_f: u32, _s: u32| 0u32;
        run(&Tables { conversion: &conversion, alias: &alias, bits: &bits, map_format: &map, validate: &validate })
    }

    fn desc(elements: u32, stride: u32, kind_word: u32) -> BufferDesc {
        BufferDesc { elements, stride, kind_word }
    }

    #[test]
    fn raw_view_is_a_whole_buffer_byte_range_with_dword_first() {
        let d = desc(64, 4, 0x1380);
        let r = tables_run(|t| lower_sampled_buffer_view(&d, 0, 64, 0, t)).unwrap();
        assert_eq!(r, (0, 256, 1));
        // stock scales `first` by 4 for raw kinds (plan_buffer_view v13)
        let r = tables_run(|t| lower_sampled_buffer_view(&d, 2, 8, 0, t)).unwrap();
        assert_eq!(r, (32, 256, 1));
    }

    #[test]
    fn structured_view_uses_stride_units_after_the_drain_clamp() {
        let d = desc(16, 0x10, 0x1600);
        let r = tables_run(|t| lower_sampled_buffer_view(&d, 4, 12, 0, t)).unwrap();
        assert_eq!(r, (0x40, 0xC0, 1));
        // count past the end is cut to total/stride - first
        let r = tables_run(|t| lower_sampled_buffer_view(&d, 4, 100, 0, t)).unwrap();
        assert_eq!(r, (0x40, 0xC0, 1));
        // first past the end becomes the last element
        let r = tables_run(|t| lower_sampled_buffer_view(&d, 99, 1, 0, t)).unwrap();
        assert_eq!(r, (0xF0, 0x10, 1));
    }

    #[test]
    fn clamp_matches_the_stock_arithmetic() {
        let d = desc(10, 8, 0x1600);
        assert_eq!(clamp_request(&d, 0, 10).unwrap(), (0, 10));
        assert_eq!(clamp_request(&d, 10, 1).unwrap(), (9, 1));
        assert_eq!(clamp_request(&d, 3, 20).unwrap(), (3, 7));
        assert!(clamp_request(&desc(10, 0, 0x1600), 0, 1).is_err());
        assert!(clamp_request(&desc(0x2000_0000, 8, 0x1600), 0, 1).is_err());
    }

    #[test]
    fn typed_override_and_texel_lanes_are_not_lowered() {
        let d = desc(16, 4, 0x1600);
        assert!(tables_run(|t| lower_sampled_buffer_view(&d, 0, 16, 0x2A, t)).is_err());
        // texel-format kind (index 0x2A) with no table rows for the mapped id: stock failure => reject
        let t = desc(8, 4, 0x2A << 7);
        assert!(tables_run(|tb| lower_sampled_buffer_view(&t, 0, 8, 0, tb)).is_err());
    }
}
