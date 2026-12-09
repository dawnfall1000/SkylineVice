//! S4 DW-1/DW-2/DW-3/DS-1: the draw/dispatch entry ABIs decoded into native ops.
//!
//! Pure functions: `(entry, title arguments, lane state) -> GeomOp`. Console caches
//! (`ctx+0x4905C` instance count, `+0x49060` first-vertex UC, `+0x49064` index
//! shift) are not mirrored; their engine meaning is carried explicitly here.

use anyhow::{Result, bail, ensure};
use ash::vk;

use super::prim_table::{Expansion, prim_class, quad_index_count, rect_expanded_vertices};

/// The draw/dispatch entries a stock caller or a ported driver reaches.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) enum Entry {
    /// `0006E830 RendererDrawAuto(ctx, vertex_count, first_vertex)`.
    DrawAuto,
    /// `00074A50 ApplyRetailRectanglePassAndDrawState(ctx, vertex_count, instances, first_vertex)`.
    DrawAutoInstanced,
    /// `0001F280 DrawRetailDirectIndexAuto(ctx, count)`: no UC write, no quad branch.
    DirectIndexAuto,
    /// `0008DF30 RendererDrawIndexed(ctx, index_count, first_index, base_vertex)`.
    DrawIndexed,
    /// `00300190 EmitRetailInstancedIndexedDraw(ctx, index_count, instances, first_index, base_vertex)`.
    DrawIndexedInstanced,
    /// `000115B0 / 0006B7D0 (ctx, args_obj, byte_offset)`.
    DrawIndirectObject,
    /// `00014620 / 002C73E0 (ctx, args_va)`.
    DrawIndirectVa,
    /// `001279C0 (ctx, args_obj, byte_offset)`.
    DrawIndexIndirectObject,
    /// `00071980 (ctx, args_va)`.
    DrawIndexIndirectVa,
    /// `00920B80 RecordScheduledItemComputeDispatch(ctx, x, y, z)`.
    Dispatch,
    /// `00923CB0 (ctx, args_obj, byte_offset)`.
    DispatchIndirectObject,
    /// `08535A00 (ctx, args_va, byte_offset)`.
    DispatchIndirectVa,
}

impl Entry {
    pub(crate) fn from_va(va: u32) -> Option<Self> {
        Some(match va {
            0x0006E830 => Entry::DrawAuto,
            0x00074A50 => Entry::DrawAutoInstanced,
            0x0001F280 => Entry::DirectIndexAuto,
            0x0008DF30 => Entry::DrawIndexed,
            0x00300190 => Entry::DrawIndexedInstanced,
            0x000115B0 | 0x0006B7D0 => Entry::DrawIndirectObject,
            0x00014620 | 0x002C73E0 => Entry::DrawIndirectVa,
            0x001279C0 => Entry::DrawIndexIndirectObject,
            0x00071980 => Entry::DrawIndexIndirectVa,
            0x00920B80 => Entry::Dispatch,
            0x00923CB0 => Entry::DispatchIndirectObject,
            0x08535A00 => Entry::DispatchIndirectVa,
            _ => return None,
        })
    }
}

/// Where an indexed draw takes its indices.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IndexSource {
    /// The bound index object (`ctx+0x124C8`, S2 lane state).
    Bound,
    /// `g_quadListIndexObject` (0E3CF370), cell `ReaderDrawsQuadIndexCell`.
    QuadList,
}

/// Indirect argument buffer: the engine args object (registry key) or a raw VA.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArgsRef {
    Object(u64),
    RawVa(u64),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GeomOp {
    Draw { vertex_count: u32, instance_count: u32, first_vertex: u32, expansion: Expansion },
    DrawIndexed { index_count: u32, instance_count: u32, first_index: u32, vertex_offset: i32, index: IndexSource },
    /// `0001F280`: the count is a meshlet group count in the model path (S4 Q4); it is not
    /// converted to a vertex count. The recorder refuses it until Q4 maps it.
    DirectIndexAuto { count: u32 },
    DrawIndirect { args: ArgsRef, offset: u64 },
    DrawIndexedIndirect { args: ArgsRef, offset: u64 },
    Dispatch { groups: [u32; 3] },
    DispatchIndirect { args: ArgsRef, offset: u64 },
}

/// The engine state a draw consumes besides its arguments (S4 1.3, S2 lane state).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DrawLane {
    /// `ctx+0x1222D`.
    pub prim: u8,
    /// `ctx+0x49068 <- state record[49]`; the stock draws only if `& 0xE0000000`.
    pub draw_modifier: u32,
    /// `ctx+0x1E6A0 <- [[program+40]+16]`, bit 0 = dispatch enabled.
    pub dispatch_flag: u32,
}

impl DrawLane {
    pub(crate) fn draw_enabled(&self) -> bool {
        self.draw_modifier & 0xE000_0000 != 0
    }
    pub(crate) fn dispatch_enabled(&self) -> bool {
        self.dispatch_flag & 1 != 0
    }
}

/// Decodes one entry call. `None` = the stock call records no packet (draw-enable gate,
/// dispatch flag, or a zero-group dispatch); declarations still happen at the caller.
pub(crate) fn decode(entry: Entry, lane: &DrawLane, args: &[u64]) -> Result<Option<GeomOp>> {
    let arg = |i: usize| -> Result<u64> {
        args.get(i).copied().ok_or_else(|| anyhow::anyhow!("{entry:?}: missing argument {i}"))
    };
    let u = |i: usize| -> Result<u32> { Ok(arg(i)? as u32) };
    Ok(match entry {
        Entry::DrawAuto | Entry::DrawAutoInstanced => {
            if !lane.draw_enabled() {
                return Ok(None);
            }
            let (count, instances, first) = match entry {
                Entry::DrawAuto => (u(0)?, 1, u(1)?),
                _ => (u(0)?, u(1)?, u(2)?),
            };
            let Some(class) = prim_class(lane.prim) else { bail!("{entry:?}: unknown primitive {:#x}", lane.prim) };
            Some(match class.expansion {
                Expansion::QuadList => GeomOp::DrawIndexed {
                    index_count: quad_index_count(count),
                    instance_count: instances,
                    first_index: 0,
                    vertex_offset: first as i32,
                    index: IndexSource::QuadList,
                },
                Expansion::RectList => GeomOp::Draw {
                    vertex_count: rect_expanded_vertices(count),
                    instance_count: instances,
                    first_vertex: first,
                    expansion: Expansion::RectList,
                },
                Expansion::None => {
                    GeomOp::Draw { vertex_count: count, instance_count: instances, first_vertex: first, expansion: Expansion::None }
                }
            })
        }
        Entry::DirectIndexAuto => {
            let count = u(0)?;
            lane.draw_enabled().then_some(GeomOp::DirectIndexAuto { count })
        }
        Entry::DrawIndexed | Entry::DrawIndexedInstanced => {
            if !lane.draw_enabled() {
                return Ok(None);
            }
            let (count, instances, first, base) = match entry {
                Entry::DrawIndexed => (u(0)?, 1, u(1)?, u(2)?),
                _ => (u(0)?, u(1)?, u(2)?, u(3)?),
            };
            Some(GeomOp::DrawIndexed {
                index_count: count,
                instance_count: instances,
                first_index: first,
                vertex_offset: base as i32,
                index: IndexSource::Bound,
            })
        }
        Entry::DrawIndirectObject => {
            lane.draw_enabled().then_some(GeomOp::DrawIndirect { args: ArgsRef::Object(arg(0)?), offset: arg(1)? })
        }
        Entry::DrawIndirectVa => lane.draw_enabled().then_some(GeomOp::DrawIndirect { args: ArgsRef::RawVa(arg(0)?), offset: 0 }),
        Entry::DrawIndexIndirectObject => {
            lane.draw_enabled().then_some(GeomOp::DrawIndexedIndirect { args: ArgsRef::Object(arg(0)?), offset: arg(1)? })
        }
        Entry::DrawIndexIndirectVa => {
            lane.draw_enabled().then_some(GeomOp::DrawIndexedIndirect { args: ArgsRef::RawVa(arg(0)?), offset: 0 })
        }
        Entry::Dispatch => {
            let groups = [u(0)?, u(1)?, u(2)?];
            (lane.dispatch_enabled() && groups.iter().all(|g| *g != 0)).then_some(GeomOp::Dispatch { groups })
        }
        Entry::DispatchIndirectObject => {
            lane.dispatch_enabled().then_some(GeomOp::DispatchIndirect { args: ArgsRef::Object(arg(0)?), offset: arg(1)? })
        }
        Entry::DispatchIndirectVa => {
            lane.dispatch_enabled().then_some(GeomOp::DispatchIndirect { args: ArgsRef::RawVa(arg(0)?), offset: arg(1)? })
        }
    })
}

/// Engine index object (`+0x08` count, `+0x0C & 0xFFF` stride 2/4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct IndexObject {
    pub count: u32,
    pub stride_word: u32,
}

impl IndexObject {
    pub(crate) fn stride(&self) -> u32 {
        self.stride_word & 0xFFF
    }
    /// `00129BB0`: `shift = ((idxobj[+0xC] & 0xFFF) == 4) + 1` (the console's SetIndexSize).
    pub(crate) fn console_shift(&self) -> u32 {
        u32::from(self.stride() == 4) + 1
    }
    pub(crate) fn vk_type(&self) -> Result<vk::IndexType> {
        Ok(match self.stride() {
            2 => vk::IndexType::UINT16,
            4 => vk::IndexType::UINT32,
            other => bail!("index object stride {other} is neither 2 nor 4"),
        })
    }
}

/// DW-2 checks kept from `build_draw`: aligned offset and `(first+count)*bytes <= range`.
/// Vulkan takes `first_index` in index units: it is never added to the buffer offset.
pub(crate) fn check_index_range(object: &IndexObject, buffer_offset: u64, range: u64, first: u32, count: u32) -> Result<vk::IndexType> {
    let kind = object.vk_type()?;
    let bytes = u64::from(object.stride());
    ensure!(buffer_offset % bytes == 0, "index buffer offset {buffer_offset} is not {bytes}-aligned");
    let end = (u64::from(first) + u64::from(count)) * bytes;
    ensure!(end <= range, "indexed draw [{first}, +{count}) x {bytes} B exceeds the index range {range} B");
    Ok(kind)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IndirectKind {
    Draw,
    DrawIndexed,
    Dispatch,
}

impl IndirectKind {
    /// `VkDrawIndirectCommand` 16, `VkDrawIndexedIndirectCommand` 20, `VkDispatchIndirectCommand` 12.
    pub(crate) const fn record_bytes(self) -> u64 {
        match self {
            IndirectKind::Draw => 16,
            IndirectKind::DrawIndexed => 20,
            IndirectKind::Dispatch => 12,
        }
    }
}

/// Title producers use a 32-byte record stride (`offset = 32*index`).
pub(crate) const TITLE_INDIRECT_STRIDE: u64 = 32;

/// DW-3 checks: 4-byte aligned offset, the record lies in the args slice, and a nonzero
/// `startInstance` needs `drawIndirectFirstInstance`.
pub(crate) fn check_indirect(kind: IndirectKind, offset: u64, slice_len: u64, start_instance: Option<u32>, first_instance_feature: bool) -> Result<()> {
    ensure!(offset % 4 == 0, "indirect offset {offset} is not 4-aligned");
    ensure!(offset + kind.record_bytes() <= slice_len, "indirect record at {offset} (+{}) exceeds the args slice {slice_len}", kind.record_bytes());
    if let Some(first) = start_instance {
        ensure!(kind == IndirectKind::Dispatch || first == 0 || first_instance_feature, "indirect startInstance {first} without drawIndirectFirstInstance");
    }
    Ok(())
}

/// Barrier before an indirect read of GPU-written args (S4 2.3).
pub(crate) fn indirect_barrier() -> vk::MemoryBarrier2<'static> {
    vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::DRAW_INDIRECT)
        .dst_access_mask(vk::AccessFlags2::INDIRECT_COMMAND_READ)
}

/// Caller idiom `ceil(n/64)` (`(n + 63) >> 6`).
pub(crate) const fn groups_of_64(n: u32) -> u32 {
    ((n as u64 + 63) >> 6) as u32
}

/// Caller idiom `(w + 7) >> 3`.
pub(crate) const fn groups_of_8(w: u32) -> u32 {
    ((w as u64 + 7) >> 3) as u32
}

/// Q6a: a group count above the device limit is a named refusal (no silent x split).
pub(crate) fn check_dispatch_limits(groups: [u32; 3], limits: [u32; 3]) -> Result<()> {
    for (axis, (g, l)) in groups.iter().zip(limits).enumerate() {
        ensure!(*g <= l, "dispatch groups {groups:?} exceed maxComputeWorkGroupCount[{axis}] = {l} (S4 Q6a)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: DrawLane = DrawLane { prim: 4, draw_modifier: 0x2000_0000, dispatch_flag: 1 };

    fn lane(prim: u8) -> DrawLane {
        DrawLane { prim, ..ON }
    }

    #[test]
    fn draw_args_for_every_entry() {
        let draw = |va, l: &DrawLane, a: &[u64]| decode(Entry::from_va(va).unwrap(), l, a).unwrap();
        assert_eq!(
            draw(0x0006E830, &lane(4), &[30, 7]),
            Some(GeomOp::Draw { vertex_count: 30, instance_count: 1, first_vertex: 7, expansion: Expansion::None })
        );
        assert_eq!(
            draw(0x0006E830, &lane(0x13), &[8, 5]),
            Some(GeomOp::DrawIndexed { index_count: 12, instance_count: 1, first_index: 0, vertex_offset: 5, index: IndexSource::QuadList })
        );
        assert_eq!(
            draw(0x00074A50, &lane(0x13), &[8, 3, 5]),
            Some(GeomOp::DrawIndexed { index_count: 12, instance_count: 3, first_index: 0, vertex_offset: 5, index: IndexSource::QuadList })
        );
        assert_eq!(
            draw(0x00074A50, &lane(0x11), &[6, 2, 0]),
            Some(GeomOp::Draw { vertex_count: 12, instance_count: 2, first_vertex: 0, expansion: Expansion::RectList })
        );
        assert_eq!(draw(0x0001F280, &lane(0x13), &[9]), Some(GeomOp::DirectIndexAuto { count: 9 }), "1F280 has no quad branch");
        assert_eq!(
            draw(0x0008DF30, &lane(4), &[36, 12, 100]),
            Some(GeomOp::DrawIndexed { index_count: 36, instance_count: 1, first_index: 12, vertex_offset: 100, index: IndexSource::Bound })
        );
        assert_eq!(
            draw(0x00300190, &lane(4), &[36, 4, 12, 0]),
            Some(GeomOp::DrawIndexed { index_count: 36, instance_count: 4, first_index: 12, vertex_offset: 0, index: IndexSource::Bound })
        );
        for va in [0x000115B0, 0x0006B7D0] {
            assert_eq!(draw(va, &ON, &[0xAB, 64]), Some(GeomOp::DrawIndirect { args: ArgsRef::Object(0xAB), offset: 64 }));
        }
        for va in [0x00014620, 0x002C73E0] {
            assert_eq!(draw(va, &ON, &[0xCD]), Some(GeomOp::DrawIndirect { args: ArgsRef::RawVa(0xCD), offset: 0 }));
        }
        assert_eq!(draw(0x001279C0, &ON, &[0xAB, 32]), Some(GeomOp::DrawIndexedIndirect { args: ArgsRef::Object(0xAB), offset: 32 }));
        assert_eq!(draw(0x00071980, &ON, &[0xCD]), Some(GeomOp::DrawIndexedIndirect { args: ArgsRef::RawVa(0xCD), offset: 0 }));
        assert_eq!(draw(0x00920B80, &ON, &[4, 2, 1]), Some(GeomOp::Dispatch { groups: [4, 2, 1] }));
        assert_eq!(draw(0x00923CB0, &ON, &[0xAB, 12]), Some(GeomOp::DispatchIndirect { args: ArgsRef::Object(0xAB), offset: 12 }));
        assert_eq!(draw(0x08535A00, &ON, &[0xCD, 24]), Some(GeomOp::DispatchIndirect { args: ArgsRef::RawVa(0xCD), offset: 24 }));
        assert!(Entry::from_va(0x0006E831).is_none());
    }

    #[test]
    fn draw_enable_gate_and_dispatch_flag() {
        let off = DrawLane { prim: 4, draw_modifier: 0x1FFF_FFFF, dispatch_flag: 0 };
        for (entry, args) in [
            (Entry::DrawAuto, &[3u64, 0][..]),
            (Entry::DrawIndexed, &[3, 0, 0][..]),
            (Entry::DrawIndirectObject, &[1, 0][..]),
            (Entry::DirectIndexAuto, &[1][..]),
            (Entry::Dispatch, &[1, 1, 1][..]),
            (Entry::DispatchIndirectObject, &[1, 0][..]),
        ] {
            assert_eq!(decode(entry, &off, args).unwrap(), None, "{entry:?}");
        }
        for bit in [0x2000_0000u32, 0x4000_0000, 0x8000_0000] {
            let on = DrawLane { draw_modifier: bit, ..off };
            assert!(decode(Entry::DrawAuto, &on, &[3, 0]).unwrap().is_some());
        }
        // Zero-group dispatch records nothing (stock still emits the packet).
        assert_eq!(decode(Entry::Dispatch, &ON, &[0, 1, 1]).unwrap(), None);
    }

    #[test]
    fn instance_cache_is_not_mirrored() {
        let a = decode(Entry::DrawAuto, &ON, &[3, 0]).unwrap();
        let b = decode(Entry::DrawAuto, &ON, &[3, 0]).unwrap();
        assert_eq!(a, b);
        assert!(a.is_some());
    }

    #[test]
    fn index_shift_and_range() {
        let u16o = IndexObject { count: 100, stride_word: 0xF002 };
        let u32o = IndexObject { count: 100, stride_word: 0x0004 };
        assert_eq!((u16o.console_shift(), u32o.console_shift()), (1, 2));
        assert_eq!(check_index_range(&u16o, 2, 200, 10, 90).unwrap(), vk::IndexType::UINT16);
        assert_eq!(check_index_range(&u32o, 4, 400, 10, 90).unwrap(), vk::IndexType::UINT32);
        assert!(check_index_range(&u16o, 1, 200, 0, 10).is_err(), "misaligned");
        assert!(check_index_range(&u32o, 0, 400, 10, 91).is_err(), "beyond range");
        assert!(IndexObject { count: 1, stride_word: 1 }.vk_type().is_err());
    }

    #[test]
    fn indirect_checks() {
        assert!(check_indirect(IndirectKind::Draw, 32 * 3, 32 * 4, Some(0), false).is_ok());
        assert!(check_indirect(IndirectKind::Draw, 2, 64, None, false).is_err(), "alignment");
        assert!(check_indirect(IndirectKind::DrawIndexed, 32 * 3 + 16, 32 * 4, None, false).is_err(), "range");
        assert!(check_indirect(IndirectKind::Draw, 0, 16, Some(1), false).is_err(), "startInstance");
        assert!(check_indirect(IndirectKind::Draw, 0, 16, Some(1), true).is_ok());
        assert_eq!(TITLE_INDIRECT_STRIDE * 5, 160);
        let b = indirect_barrier();
        assert_eq!(b.src_stage_mask, vk::PipelineStageFlags2::COMPUTE_SHADER);
        assert_eq!(b.dst_stage_mask, vk::PipelineStageFlags2::DRAW_INDIRECT);
        assert_eq!(b.dst_access_mask, vk::AccessFlags2::INDIRECT_COMMAND_READ);
    }

    #[test]
    fn dispatch_group_idioms() {
        assert_eq!([groups_of_64(0), groups_of_64(1), groups_of_64(64), groups_of_64(65)], [0, 1, 1, 2]);
        assert_eq!([groups_of_8(0), groups_of_8(1), groups_of_8(8), groups_of_8(1921)], [0, 1, 1, 241]);
        assert!(check_dispatch_limits([65535, 1, 1], [65535; 3]).is_ok());
        assert!(check_dispatch_limits([65536, 1, 1], [65535; 3]).is_err());
    }
}
