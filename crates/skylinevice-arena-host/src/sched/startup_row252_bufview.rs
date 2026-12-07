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
//! (`startup_prim_misc::plan_buffer_view`). A nonzero request word selects the stock
//! clamp unit, and validated typed formats become uniform texel recipes. Unsupported
//! recipes reject before publication; the native drain does not replay the console planner.
//!
//! By the drain order the planner (`08530C20`) has already published `backing+0x18` (a page
//! aligned VA), so the validation runs with a synthetic non-null, 64 KiB aligned base: the
//! alignment checks then only depend on the view offset, exactly as in stock where the base is
//! page aligned.

use crate::startup_prim_misc::{Layout, Object, Tables, plan_buffer_view};
use anyhow::{Result, ensure};

/// Stand-in for the planner-published `backing+0x18` page address (stock bases are 64 KiB aligned).
const PLANNED_BASE: usize = 0x1_0000;

/// A lowered view as `(first, count, stride)` in bytes (`stride == 1`), the form the placement
/// consumes for storage-buffer ranges.
pub(crate) type ByteRange = (u32, u32, u32);

/// Result of lowering one queued sampled view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lowered {
    /// Raw/structured alias: a storage-buffer byte range.
    Bytes(ByteRange),
    /// Typed texel-format view (`Layout::Typed`, from the kind word or the `typed` override):
    /// a `VkBufferView` over `[offset, offset + len)` with the verified Vulkan format; `elem` is
    /// the stock element size in bytes (equal to the format block size by construction).
    Texel { format: ash::vk::Format, offset: u32, len: u32, elem: u32 },
}

/// Engine buffer description (`+0x08` element count, `+0x0C & 0xFFF` stride, `+0x10` kind word).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BufferDesc {
    pub(crate) elements: u32,
    pub(crate) stride: u32,
    pub(crate) kind_word: u32,
}

/// F08 `085302CB..08530306` / F10 `085308D5..08530907`: capacity uses
/// the backing stride, but the request is normalized in its own units.
pub(crate) fn clamp_request(
    desc: &BufferDesc,
    request_stride: u32,
    first: u32,
    count: u32,
) -> Result<(u32, u32)> {
    ensure!(request_stride != 0, "buffer view clamp over a zero request stride");
    let total = desc
        .elements
        .checked_mul(desc.stride)
        .ok_or_else(|| anyhow::anyhow!("buffer size overflows the stock 32-bit product"))?;
    let units = total / request_stride;
    ensure!(units != 0, "buffer view over an empty buffer at the requested stride");
    let mut first = first;
    if first.wrapping_mul(request_stride) >= total {
        first = units - 1;
    }
    let mut count = count;
    if count.wrapping_add(first).wrapping_mul(request_stride) > total {
        count = units.checked_sub(first).ok_or_else(|| anyhow::anyhow!(
            "wrapped buffer view first element {first} exceeds clamp capacity {units}"
        ))?;
    }
    Ok((first, count))
}

/// `08530682..085306C5`: nonzero requests are either a byte stride for
/// four backing kinds, or a signed low-byte format selector into 09E8DC40.
fn sampled_request_stride(desc: &BufferDesc, typed: u32, tables: &Tables<'_>) -> Result<u32> {
    let kind = (desc.kind_word >> 7) & 0x3f;
    if typed == 0 {
        Ok(desc.stride)
    } else if matches!(kind, 19 | 39 | 44 | 45) {
        Ok(typed)
    } else if (typed as u8 as i8) > 0 {
        tables.bits.get(usize::from(typed as u8 - 1)).copied()
            .map(|bits| bits >> 3)
            .ok_or_else(|| anyhow::anyhow!("buffer view selector {typed:#x} is outside the bits table"))
    } else {
        Ok(0)
    }
}

/// A decoded recipe the stock validator rejects (08530416 INT 41).
/// Distinct from a valid stock recipe whose native lowering is unknown.
#[derive(Debug)]
pub(crate) struct StockViewValidationFailed;

impl std::fmt::Display for StockViewValidationFailed {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("014CA270 rejected the F08 view (08530416 INT 41)")
    }
}

impl std::error::Error for StockViewValidationFailed {}

/// Lower one queued sampled view of a non-`0x1600` buffer kind. A malformed
/// or unimplemented recipe fails before placement publication.
pub(crate) fn lower_sampled_buffer_view(
    desc: &BufferDesc,
    first: u32,
    count: u32,
    typed: u32,
    tables: &Tables<'_>,
) -> Result<Lowered> {
    let request_stride = sampled_request_stride(desc, typed, tables)?;
    let (first, count) = clamp_request(desc, request_stride, first, count)?;
    let object = Object {
        count: desc.elements,
        stride: desc.stride,
        kind_word: desc.kind_word,
        backing: PLANNED_BASE,
    };
    let Some(plan) = plan_buffer_view(&object, [first, count, typed], tables)? else {
        return Err(StockViewValidationFailed.into());
    };
    let offset = u32::try_from(plan.byte_offset)
        .map_err(|_| anyhow::anyhow!("buffer view offset {:#x} exceeds 32 bits", plan.byte_offset))?;
    let len = u32::try_from(plan.byte_len)
        .map_err(|_| anyhow::anyhow!("buffer view length {:#x} exceeds 32 bits", plan.byte_len))?;
    match plan.layout {
        Layout::Structured | Layout::Raw => Ok(Lowered::Bytes((offset, len, 1))),
        Layout::Typed { code, .. } => {
            // One shared table: the title code must map to a verified, single-texel Vulkan format
            // whose block size equals the stock element size, else stock replays.
            let mapped = crate::vk_formats::engine_format_to_vk(code, 0)
                .ok_or_else(|| anyhow::anyhow!("typed buffer view format {code:#x} has no verified Vulkan format"))?;
            ensure!(
                mapped.block_extent.width == 1 && mapped.block_extent.height == 1,
                "typed buffer view format {code:#x} is block compressed"
            );
            ensure!(
                mapped.bytes_per_block == plan.stride && plan.stride != 0 && len % plan.stride == 0 && offset % plan.stride == 0,
                "typed buffer view format {code:#x}: element {} bytes vs format block {}",
                plan.stride,
                mapped.bytes_per_block
            );
            Ok(Lowered::Texel { format: mapped.format, offset, len, elem: plan.stride })
        }
    }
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
        assert_eq!(r, Lowered::Bytes((0, 256, 1)));
        // stock scales `first` by 4 for raw kinds (plan_buffer_view v13)
        let r = tables_run(|t| lower_sampled_buffer_view(&d, 2, 8, 0, t)).unwrap();
        assert_eq!(r, Lowered::Bytes((32, 256, 1)));
    }

    #[test]
    fn structured_view_uses_stride_units_after_the_drain_clamp() {
        let d = desc(16, 0x10, 0x1600);
        let r = tables_run(|t| lower_sampled_buffer_view(&d, 4, 12, 0, t)).unwrap();
        assert_eq!(r, Lowered::Bytes((0x40, 0xC0, 1)));
        // count past the end is cut to total/stride - first
        let r = tables_run(|t| lower_sampled_buffer_view(&d, 4, 100, 0, t)).unwrap();
        assert_eq!(r, Lowered::Bytes((0x40, 0xC0, 1)));
        // first past the end becomes the last element
        let r = tables_run(|t| lower_sampled_buffer_view(&d, 99, 1, 0, t)).unwrap();
        assert_eq!(r, Lowered::Bytes((0xF0, 0x10, 1)));
    }

    #[test]
    fn clamp_matches_the_stock_arithmetic() {
        let d = desc(10, 8, 0x1600);
        assert_eq!(clamp_request(&d, 8, 0, 10).unwrap(), (0, 10));
        assert_eq!(clamp_request(&d, 8, 10, 1).unwrap(), (9, 1));
        assert_eq!(clamp_request(&d, 8, 3, 20).unwrap(), (3, 7));
        assert_eq!(clamp_request(&d, 4, 17, 8).unwrap(), (17, 3));
        assert!(clamp_request(&desc(10, 0, 0x1600), 0, 0, 1).is_err());
        assert!(clamp_request(&desc(0x2000_0000, 8, 0x1600), 8, 0, 1).is_err());
    }

    /// Tables where conversion id 5 is a 4-byte element row (alias shift 2).
    fn tables_run4<T>(code_to_id: u64, run: impl FnOnce(&Tables<'_>) -> T) -> T {
        let mut conversion = vec![0xFFu64; 0xB7];
        conversion[5] = 1;
        let mut alias = vec![0u8; 0x3D * 10];
        alias[10] = 2;
        alias[13] = 1;
        let bits = vec![0u32; 0x7F];
        let map = move |_c: i32, _a: u32| code_to_id;
        let validate = |_f: u32, _s: u32| 0u32;
        run(&Tables { conversion: &conversion, alias: &alias, bits: &bits, map_format: &map, validate: &validate })
    }

    #[test]
    fn texel_kind_lowers_to_a_buffer_view_with_the_shared_format_table() {
        // kind index 0x14 (R32 float row in the shared table), stride 4, mapped AGC id 5.
        let d = desc(16, 4, 0x14 << 7);
        let r = tables_run4(5, |t| lower_sampled_buffer_view(&d, 2, 8, 0, t)).unwrap();
        assert_eq!(
            r,
            Lowered::Texel { format: ash::vk::Format::R32_SFLOAT, offset: 8, len: 32, elem: 4 }
        );
    }

    #[test]
    fn unverified_texel_codes_and_size_mismatches_are_not_lowered() {
        // code 0x01 is not a verified buffer-view code in the shared table
        let d = desc(16, 4, 0x01 << 7);
        assert!(tables_run4(5, |t| lower_sampled_buffer_view(&d, 0, 16, 0, t)).is_err());
        // AGC id 0xB7 is outside the stock table: stock failure => reject
        let d = desc(16, 4, 0x14 << 7);
        assert!(tables_run4(0xB7, |t| lower_sampled_buffer_view(&d, 0, 16, 0, t)).is_err());
    }
}
