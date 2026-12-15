//! MV-15 horizon prelude (range 81, `036BAC12 .. 036BB601`): the LOD "distant horizon
//! lights" GPU-driven draw that stock runs **in front of** the `im` record block.
//!
//! Contract: `docs/engine/boundary-coverage/batch-live1/K-mv15-context-block.md` sections 0-2,
//! director decisions `K2-mv15-decisions.md`. All addresses are ELF VAs, read from the
//! disassembly (`target/wk-spec-S5/mv_dis.txt`); [R] = read from instructions, [I] = inference.
//!
//! # Control flow [R]
//!
//! ```text
//! 036B7B3C  cmp [0BF0BFC0],1 ; je 036B7B6C            BF0BFC0 == 1   -> no prelude
//! 036B7B54  ecx=[0B423420] ; test rcx,rcx ; je 7B6C   no light records -> no prelude
//! 036B7B5F  cmp [0B423424],0 ; jne 036BAC12           index capacity != 0 -> PRELUDE
//! 036B7B6C  cmp [0BDAF814],0 ; je 036B9071            the im block gate (both arms rejoin here)
//! ```
//!
//! The prelude's only exits (`036BB5B7`, `036BB5CA`, `036BB601`) jump to `036B7B6C`: it never
//! replaces the im block. [`prelude_selected`] is that gate, in stock order.
//!
//! # Steps [R], in stock order ([`sequence`])
//!
//! | # | VA | stock | native |
//! |---|---|---|---|
//! | P1 | 036BAC3D | `BindRetailCpuStructuredBuffer(ctx, u16[0B4234E0], [0B423438], n<<5, 0x20)` | upload the `n` 32-byte light records |
//! | P2 | 036BAC6D | `if u16[0B4234E2]`: `UploadAndBindTransientBufferViewDcb(ctx, id>>2, 0B423440, 0x54, 0x54, 0)` | upload the 0x54 cull constants |
//! | P3 | 036BACBE..036BAD82 | `if u16[0B4234E6]`: V# `[0B423498]` 1x16 B; `if u16[0B4234E8]`: V# `[0B4234A0]` `cap`x4 B, both RW | per-frame native args buffer (`{4,0,0,0}` initial) and visible-index list |
//! | P4 | 036BAD86..036BAF8D | pass `[[0CD29000]+0xC70] + 24*bextr([[+0xC68]+4*sel], 0x90F)`, sel = `[0A9123B8]` (cull, retail 6); `sub_6439800` | DistantObjects cull compute pipeline |
//! | P5 | 036BB0D5..036BB0F2 | `WriteComputeScalarArguments(ctx, {n, frameScalar}, 2, 0)` | compute user dwords 0..2 |
//! | P6 | 036BB10A..036BB129 | `ctx+0x12124=1`; `RecordScheduledItemComputeDispatch(ctx, ceilf(n*1/64), 1, 1)` | `vkCmdDispatch` |
//! | P7 | 036BB178..036BB1CE | `if [0B423498]`: `sub_27E91A0(ctx+0x12610, 5, 6, 0)`; `if [0B4234A0] && [0B423424]`: `sub_27E91A0(ctx+0x12610, 5, 1, 0)` | [I] post-dispatch sync of the two RW buffers: native `COMPUTE_SHADER write -> DRAW_INDIRECT read` (args) and `-> VERTEX_SHADER read` (indices) |
//! | P8 | 036BB355 | `BindRetailCpuStructuredBuffer(ctx, u16[0B4234E4], [0B4234A0], cap<<2, 4)` | the visible list, now read-only |
//! | P9 | 036BB37D | `BindRenderConfigurationToContext(effect+0xC68, effect+0xC70, ctx, [0B4234D8], [0A9123B7], 0)`; prim `+0x1222D = 5`; `+0x121D0 = 0` (no vertex layout); `+0x123C0 = 0` | horizon graphics pipeline (draw selector, retail 5) |
//! | P10 | 036BB481 | `DcbIfDrawIndirectCount_Candidate(ctx, [0B423498])` (002C73E0) | `vkCmdDrawIndirect(args, 0, 1, 16)`: no count buffer is passed |
//! | P11 | 036BB5AD..036BB5F6 | `if u16[0B4234E2] && ctx slot`: `ReplaceLegacyTextureSlotRefAndRelease(ctx, id>>2, 0)` | release the transient constants binding |
//!
//! `frameScalar` (036BAC8B..036BACB1) [R]: `r = [0D65C1D0]; p = [r+0x760]; v = p ? [p+0x150] : 0;
//! if v == 0 { v = [0BF04578] }; frameScalar = (u32)v - dword [0E3BED90]`. The root `[0D65C1D0]`
//! is dereferenced unconditionally by stock.
//!
//! The cull output (`0B423498` instance count) is written and consumed on the GPU only (director
//! decision): it is never read back on the frame path.
//!
//! # What is native here
//!
//! The complete stock request ([`HorizonRequest`]) is captured from title memory and the ordered
//! GPU sequence ([`sequence`]) is built with every stock condition. The live recorder
//! ([`LiveRecorder`]) records it on the job:
//!
//! * P1/P2/P3/P4/P5/P6 as one scheduled compute item (`vkcore::startup_compute_item`): the light
//!   records and the cull constants as owned typed views, the per-frame args buffer (uploaded
//!   `{4,0,0,0}` first) and the visible-index list as class-1 native storage
//!   (`ItemCx::bind_native_storage`, write -> `DRAW_INDIRECT` read / shader storage read), the
//!   DistantObjects cull pass of selector `[0A9123B8]`, the two scalar dwords and the dispatch.
//! * P7 (`sub_27E91A0`) is not mapped by contract K (inferred from its gates only): it stays a
//!   named, logged omission of that step; the dependency it stands for is the native storage
//!   consumer barrier the dispatch records plus the draw's own input barriers.
//! * P8 binds the visible list (read) and P1/P2 the records/constants in the graphics tables,
//!   P9/P10 draw `vkCmdDrawIndirect(args, 0, 1, 16)` with the DistantObjects pass of selector
//!   `[0A9123B7]` and the retained recipe `[0B4234D8]` (`startup_lod_lights_configs`) into the
//!   range-81 attachments (`range81_targets`), P11 releases the constants slot.

use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{cell::Cell, rc::Rc, sync::Arc};
use sv_frame::frame_graph::JobCtx;

use super::range81_raster::{self as raster, Kind};
use super::title::{Addr, TitleRead};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::native_mainview::camera;
use crate::native_mainview::job::{log_once, services};

/// `dword 0BF0BFC0 == 1` disables the prelude (036B7B3C).
pub const DISABLE_CELL: u32 = 0x0BF0_BFC0;
/// `dword 0B423420`: light records this frame (036B7B54).
pub const LIGHT_COUNT_CELL: u32 = 0x0B42_3420;
/// `dword 0B423424`: capacity of the visible-index list in u32 entries (036B7B5F).
pub const INDEX_CAPACITY_CELL: u32 = 0x0B42_3424;
/// `qword 0B423438`: the light records (`32 * count` bytes).
pub const LIGHT_RECORDS_CELL: u32 = 0x0B42_3438;
/// `0B423440`: the 0x54-byte cull constants (P2 source, inline in the image).
pub const CULL_CONSTANTS: u32 = 0x0B42_3440;
/// `qword 0B423498`: the 16-byte indirect-args buffer (stock `{4,0,0,0}` initial value).
pub const ARGS_CELL: u32 = 0x0B42_3498;
/// `qword 0B4234A0`: the visible-index list.
pub const VISIBLE_CELL: u32 = 0x0B42_34A0;
/// `qword 0B4234D8`: the retained horizon draw recipe (`startup_lod_lights_configs.rs`).
pub const DRAW_RECIPE_CELL: u32 = 0x0B42_34D8;
/// `u16 0B4234E0 + 2*i`: the five semantic slot ids (records, constants, visible read, args RW,
/// visible RW).
pub const SLOT_IDS: u32 = 0x0B42_34E0;
/// `byte 0A9123B7`: draw selector (hash `0x75eaa6fe`, retail 5).
pub const DRAW_SELECTOR_CELL: u32 = 0x0A91_23B7;
/// `byte 0A9123B8`: cull selector (hash `0xe5724681`, retail 6).
pub const CULL_SELECTOR_CELL: u32 = 0x0A91_23B8;
/// `qword 0CD29000`: `RetailDistantObjectsLegacyEffect`.
pub const EFFECT_CELL: u32 = 0x0CD2_9000;
/// frameScalar sources (036BAC8B..036BACB1).
pub const FRAME_ROOT_CELL: u32 = 0x0D65_C1D0;
pub const FRAME_FALLBACK_CELL: u32 = 0x0BF0_4578;
pub const FRAME_BASE_CELL: u32 = 0x0E3B_ED90;
/// First instruction of the P11 unbind, re-homed with the prelude rows.
#[allow(dead_code)] // Contract value for the Vulkan recorder (see the module header).
pub const UNBIND_VA: u32 = 0x036B_B5AD;

pub const RECORD_BYTES: usize = 0x20;
pub const CONSTANT_BYTES: usize = 0x54;
pub const ARGS_BYTES: usize = 16;
/// Stock initial args: `vertexCount = dword 9C7A330 = 4`, instance count raised by the cull.
pub const INITIAL_ARGS: [u32; 4] = [4, 0, 0, 0];
/// Threads per cull group (`vmulss` by dword 9C7D530 = 1/64).
pub const CULL_GROUP_LANES: u32 = 64;

/// 036B7B3C..036B7B66, in stock order.
pub fn prelude_selected(disable: u32, lights: u32, capacity: u32) -> bool {
    disable != 1 && lights != 0 && capacity != 0
}

/// P6 group count exactly as stock computes it: `vcvtsi2ss` (64-bit source), `vmulss` by
/// 1/64, `vroundss` with imm 0xA (round up, precision exception suppressed), `vcvttss2si`.
pub fn cull_groups(lights: u32) -> [u32; 3] {
    let groups = ((lights as u64 as f32) * (1.0f32 / CULL_GROUP_LANES as f32)).ceil();
    [groups as u32, 1, 1]
}

/// Which source the stock frameScalar branch selected (logged once).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameSource {
    /// `[[[0D65C1D0]+0x760]+0x150]` was nonzero.
    Owner,
    /// `[[0D65C1D0]+0x760]` was null or its `+0x150` was zero: `[0BF04578]`.
    Fallback,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameScalar {
    pub value: u32,
    pub source: FrameSource,
    /// Full pointer before the stock 32-bit storage-base subtraction.
    raw: u64,
}

/// 036BAC8B..036BACB1.
pub fn frame_scalar(title: &dyn TitleRead) -> Result<FrameScalar> {
    let root = title.u64(Addr::Global(FRAME_ROOT_CELL))?;
    ensure!(root != 0, "frameScalar root [0D65C1D0] is null (stock dereferences it at 036BAC92)");
    let owner = title.u64(Addr::Ptr(root + 0x760))?;
    let primary = if owner != 0 { title.u64(Addr::Ptr(owner + 0x150))? } else { 0 };
    let (raw, source) = if primary != 0 {
        (primary, FrameSource::Owner)
    } else {
        (title.u64(Addr::Global(FRAME_FALLBACK_CELL))?, FrameSource::Fallback)
    };
    let base = title.u32(Addr::Global(FRAME_BASE_CELL))?;
    Ok(FrameScalar { value: (raw as u32).wrapping_sub(base), source, raw })
}

/// CS340 loads the A150 descriptor at USER[2]+0x280 (PC 0x74) and reads
/// exactly two words at s7+0x114 (PC 0x8c). Keep the immediate offset in
/// the private descriptor and relocate s7 to zero for this dispatch only.
fn capture_cs340_block(title: &dyn TitleRead, raw: u64) -> Result<Arc<[u8]>> {
    ensure!(raw != 0, "null frame block");
    raw.checked_add(0x11b).context("frame block address overflow")?;
    let mut block = [0u8; 0x120];
    title.bytes(Addr::Ptr(raw + 0x114), &mut block[0x114..0x11c])?;
    Ok(Arc::from(block))
}

/// The five semantic ids at `0B4234E0..0B4234E8` (`startup_lod_lights_configs.rs` publishes
/// them; 0 = semantic absent, stock skips the dependent bind).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HorizonSlots {
    /// class 0 `7a194e72`: light records (P1).
    pub records: u16,
    /// class 0 `70470473`: cull constants (P2, P11).
    pub constants: u16,
    /// class 0 `6592029d`: visible list, read (P8).
    pub visible_read: u16,
    /// class 1 `c7a20374`: indirect args, RW (P3).
    pub args_rw: u16,
    /// class 1 `4083c57a`: visible list, RW (P3).
    pub visible_rw: u16,
}

/// Everything the stock prelude hands the GPU this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct HorizonRequest {
    pub lights: u32,
    pub capacity: u32,
    pub records: Vec<u8>,
    pub constants: [u8; CONSTANT_BYTES],
    pub slots: HorizonSlots,
    pub cull_selector: u8,
    pub draw_selector: u8,
    /// `[0CD29000]`; the native pipelines come from the mounted DistantObjects effect.
    pub effect: u64,
    /// `[0B4234D8]`.
    pub draw_recipe: u64,
    /// Guest args/index pointers: only their null-ness gates P7 (the native buffers are
    /// per-frame transient storage, never these guest addresses).
    pub guest_args: u64,
    pub guest_visible: u64,
    pub frame: FrameScalar,
    cs340_block: Option<Arc<[u8]>>,
    pub groups: [u32; 3],
}

impl HorizonRequest {
    /// P5 values, stock order.
    pub fn scalars(&self) -> [u32; 2] {
        [self.lights, self.frame.value]
    }

    /// Reads the request. A required unreadable input is an error; independent read-only inputs
    /// are all checked and reported together.
    pub fn capture(title: &dyn TitleRead) -> Result<Self> {
        let cell = |va| title.u32(Addr::Global(va));
        let lights = cell(LIGHT_COUNT_CELL)?;
        let capacity = cell(INDEX_CAPACITY_CELL)?;
        let mut errors = Vec::new();
        let mut note = |what: &str, r: Result<()>| {
            if let Err(e) = r {
                errors.push(format!("{what}: {e:#}"));
            }
        };
        let mut records = vec![0u8; RECORD_BYTES * lights as usize];
        note("light records [0B423438]", (|| {
            let records_ptr = title.u64(Addr::Global(LIGHT_RECORDS_CELL))?;
            ensure!(records_ptr != 0, "null with {lights} records");
            title.bytes(Addr::Ptr(records_ptr), &mut records)
        })());
        let mut constants = [0u8; CONSTANT_BYTES];
        note("cull constants 0B423440", title.bytes(Addr::Global(CULL_CONSTANTS), &mut constants));
        let mut ids = [0u16; 5];
        note("slot ids 0B4234E0", (|| {
            for (i, id) in ids.iter_mut().enumerate() {
                let mut b = [0u8; 2];
                title.bytes(Addr::Global(SLOT_IDS + 2 * i as u32), &mut b)?;
                *id = u16::from_le_bytes(b);
            }
            Ok(())
        })());
        let mut frame = None;
        note("frameScalar", frame_scalar(title).map(|f| frame = Some(f)));
        let byte = |va| title.u8(Addr::Global(va));
        let qword = |va| title.u64(Addr::Global(va));
        let (mut cull_selector, mut draw_selector, mut effect, mut recipe, mut args, mut visible) = (0, 0, 0, 0, 0, 0);
        note("cull selector 0A9123B8", byte(CULL_SELECTOR_CELL).map(|v| cull_selector = v));
        let mut cs340_block = None;
        if cull_selector == 6 && let Some(f) = frame {
            note("CS340 A150 frame+0x114", capture_cs340_block(title, f.raw).map(|b| cs340_block = Some(b)));
        }
        note("draw selector 0A9123B7", byte(DRAW_SELECTOR_CELL).map(|v| draw_selector = v));
        note("DistantObjects effect 0CD29000", qword(EFFECT_CELL).and_then(|v| {
            ensure!(v != 0, "null (stock reads [effect+0xC68] at 036BAD8D)");
            effect = v;
            Ok(())
        }));
        note("draw recipe 0B4234D8", qword(DRAW_RECIPE_CELL).map(|v| recipe = v));
        note("args 0B423498", qword(ARGS_CELL).map(|v| args = v));
        note("visible list 0B4234A0", qword(VISIBLE_CELL).map(|v| visible = v));
        ensure!(errors.is_empty(), "MV-15 horizon prelude inputs: {}", errors.join("; "));
        let [records_id, constants_id, visible_read, args_rw, visible_rw] = ids;
        Ok(Self {
            lights,
            capacity,
            records,
            constants,
            slots: HorizonSlots { records: records_id, constants: constants_id, visible_read, args_rw, visible_rw },
            cull_selector,
            draw_selector,
            effect,
            draw_recipe: recipe,
            guest_args: args,
            guest_visible: visible,
            frame: frame.context("frameScalar")?,
            cs340_block,
            groups: cull_groups(lights),
        })
    }
}

/// One GPU-visible operation of the prelude, in stock order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HorizonOp {
    /// P1: `bytes = n << 5`, stride 0x20.
    BindRecords { slot: u16, bytes: u32 },
    /// P2: the 0x54 constants (only when the semantic id is nonzero).
    BindConstants { slot: u16 },
    /// P3 args: initialise `{4,0,0,0}` and bind RW (16 B, 1 record).
    BindArgs { slot: u16 },
    /// P3 visible list: RW, `capacity` u32 records.
    BindVisibleRw { slot: u16, capacity: u32 },
    /// P4: DistantObjects cull pass (selector `[0A9123B8]`).
    SelectCull { selector: u8 },
    /// P5.
    ScalarArgs { values: [u32; 2] },
    /// P6.
    Dispatch { groups: [u32; 3] },
    /// P7 first call: args written by the cull, read by the indirect draw.
    SyncArgs,
    /// P7 second call: visible list written by the cull, read by the draw's vertex stage.
    SyncVisible,
    /// P8: read-only visible list, `capacity << 2` bytes, stride 4.
    BindVisibleRead { slot: u16, bytes: u32 },
    /// P9: horizon draw pipeline (selector `[0A9123B7]`, recipe `[0B4234D8]`), primitive 5, no
    /// vertex layout.
    SelectDraw { selector: u8 },
    /// P10: `DrawIndirect` from the GPU-written args (no count buffer).
    DrawIndirect,
    /// P11.
    UnbindConstants { slot: u16 },
}

/// P1..P11 with every stock condition (036BAC3D..036BB601).
pub fn sequence(r: &HorizonRequest) -> Vec<HorizonOp> {
    let s = r.slots;
    let mut ops = vec![HorizonOp::BindRecords { slot: s.records, bytes: r.lights << 5 }];
    if s.constants != 0 {
        ops.push(HorizonOp::BindConstants { slot: s.constants });
    }
    if s.args_rw != 0 {
        ops.push(HorizonOp::BindArgs { slot: s.args_rw });
    }
    if s.visible_rw != 0 {
        ops.push(HorizonOp::BindVisibleRw { slot: s.visible_rw, capacity: r.capacity });
    }
    ops.push(HorizonOp::SelectCull { selector: r.cull_selector });
    ops.push(HorizonOp::ScalarArgs { values: r.scalars() });
    ops.push(HorizonOp::Dispatch { groups: r.groups });
    if r.guest_args != 0 {
        ops.push(HorizonOp::SyncArgs);
    }
    if r.guest_visible != 0 && r.capacity != 0 {
        ops.push(HorizonOp::SyncVisible);
    }
    ops.push(HorizonOp::BindVisibleRead { slot: s.visible_read, bytes: r.capacity << 2 });
    ops.push(HorizonOp::SelectDraw { selector: r.draw_selector });
    ops.push(HorizonOp::DrawIndirect);
    if s.constants != 0 {
        ops.push(HorizonOp::UnbindConstants { slot: s.constants });
    }
    ops
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HorizonOutcome {
    /// The cull dispatch and the indirect draw were recorded.
    Recorded { dispatches: u32, draws: u32 },
    /// Selected but not recorded; named missing owners. Not a success.
    Omitted { reasons: Vec<String> },
}

/// Records the prelude sequence. Implementations record in [`sequence`] order and never report
/// a partial sequence as `Recorded`.
pub trait HorizonRecorder {
    fn record(
        &mut self,
        ctx: &mut JobCtx<'_>,
        image: usize,
        request: &HorizonRequest,
        ops: &[HorizonOp],
    ) -> Result<HorizonOutcome>;
}

/// The DistantObjects effect the native readiness carries (`startup_distant_objects`).
const EFFECT_NAME: &str = "DistantObjects";
/// Prelude entry (036BAC12): the compute item's producer region.
const PRELUDE_VA: u32 = 0x036B_AC12;
/// P7 (`sub_27E91A0` x2) is only inferred by contract K (its gates); named omission of that step.
pub const P7_UNMAPPED: &str = "P7 sub_27E91A0 (036BB19C/036BB1CE): identity inferred from its gates only \
     (contract K section 2); not reproduced, the cull->draw dependency is the native storage consumer \
     barrier and the draw's input barriers";

/// The per-frame native buffers of P3 (stock `0B423498` / `0B4234A0` are geometry-class memory the
/// GPU writes; natively they are frame uploads retired with the recording).
struct FrameBuffers {
    args: crate::startup_reader_draws::BufferSlice,
    visible: crate::startup_reader_draws::BufferSlice,
}

fn frame_buffers(image: usize, capacity: u32) -> Result<FrameBuffers> {
    use vk::BufferUsageFlags as U;
    let init: Vec<u8> = INITIAL_ARGS.iter().flat_map(|w| w.to_le_bytes()).collect();
    let args = crate::startup_reader_draws::upload(image, &init, U::STORAGE_BUFFER | U::INDIRECT_BUFFER)
        .context("P3 args buffer {4,0,0,0}")?;
    let bytes = usize::try_from(capacity)?.checked_mul(4).context("visible list size")?;
    ensure!(bytes != 0, "P3 visible list with zero capacity (the gate requires [0B423424] != 0)");
    let visible = crate::startup_reader_draws::upload(image, &vec![0u8; bytes], U::STORAGE_BUFFER)
        .context("P3 visible-index list")?;
    Ok(FrameBuffers { args, visible })
}

fn buffer_binding(owner: &'static str, slice: &crate::startup_reader_draws::BufferSlice, stride: u32) -> crate::startup_reader_chokes::NativeBinding {
    crate::startup_reader_chokes::NativeBinding::Buffer {
        owner,
        buffer: slice.buffer,
        offset: slice.offset,
        range: slice.range,
        shader_offset: 0,
        element_stride: Some(stride),
        format: None,
        lease: slice.lease.clone(),
    }
}

/// P3 args: read-modify-write by the cull (the instance count is raised from `{4,0,0,0}`), first
/// consumer the indirect draw (`COMPUTE_SHADER` write -> `DRAW_INDIRECT` / `INDIRECT_COMMAND_READ`).
fn args_storage(args: &crate::startup_reader_draws::BufferSlice) -> Result<sv_prim::bind_tables::NativeStorage> {
    sv_prim::bind_tables::NativeStorage::new(
        "MV-15 horizon args",
        args.buffer,
        args.offset,
        ARGS_BYTES as u64,
        Some(ARGS_BYTES as u32),
        sv_prim::bind_tables::StorageAccess::ReadWrite,
        (vk::PipelineStageFlags2::DRAW_INDIRECT, vk::AccessFlags2::INDIRECT_COMMAND_READ),
        args.lease.clone(),
    )
}

/// P3 visible list: written by the cull, read by the draw's shader stages (P8 storage read).
fn visible_storage(visible: &crate::startup_reader_draws::BufferSlice, capacity: u32) -> Result<sv_prim::bind_tables::NativeStorage> {
    sv_prim::bind_tables::NativeStorage::new(
        "MV-15 horizon visible list",
        visible.buffer,
        visible.offset,
        u64::from(capacity) * 4,
        Some(4),
        sv_prim::bind_tables::StorageAccess::Write,
        (vk::PipelineStageFlags2::VERTEX_SHADER | vk::PipelineStageFlags2::FRAGMENT_SHADER, vk::AccessFlags2::SHADER_STORAGE_READ),
        visible.lease.clone(),
    )
}

/// CS340 PC 0x30 reads the projection pointer at USER[4]+0x40 (F17).
/// Resolve the same active camera as the following im records, before FIFO drain.
fn capture_cs340_projection(mem: &dyn TitleMemory, tls: usize, id: u16) -> Result<Arc<[u8]>> {
    ensure!(id >> 2 == 17, "CS340 F17 requires camera P, class 3 semantic id {id:#x}");
    let active_cell = tls.checked_sub(0x20).context("CS340 F17 missing job TLS")?;
    let active = usize::try_from(mem.u64_at(active_cell)?)?;
    ensure!(active != 0, "CS340 F17 missing active camera at TLS[-0x20]");
    let mut raw = [0; camera::SNAPSHOT_BYTES];
    mem.read(active, &mut raw)?;
    let (_, projection) = camera::transform_and_projection(&camera::CameraSnapshot::from_bytes(&raw)?);
    Ok(Arc::from(projection))
}

/// This is a recording receipt for one FIFO batch. GPU visibility still depends
/// on the dispatch's storage barriers and the indirect draw's input barriers.
#[derive(Default)]
struct CullReceipt(Rc<Cell<bool>>);

impl CullReceipt {
    fn after_dispatch(&self) -> impl FnOnce(&mut sv_prim::bind_tables::BindTables) -> Result<()> + 'static {
        let recorded = Rc::clone(&self.0);
        move |_| {
            recorded.set(true);
            Ok(())
        }
    }

    fn omission(&self) -> Option<HorizonOutcome> {
        (!self.0.get()).then(|| HorizonOutcome::Omitted {
            reasons: vec!["P6 cull dispatch did not record at FIFO drain, omitting P10 indirect draw".into()],
        })
    }
}

/// P1..P6 on the scheduled compute item of the job's recording scope.
fn record_cull(image: usize, request: &HorizonRequest, ops: &[HorizonOp], buffers: &FrameBuffers) -> Result<CullReceipt> {
    let inputs = crate::startup_output::startup_distant_objects::distant_objects_inputs(image)?;
    let ready = Arc::clone(&inputs.readiness);
    let effect = ready.effect(EFFECT_NAME).context("DistantObjects left the mounted readiness")?;
    let pass = effect
        .pass(usize::from(request.cull_selector), 0)
        .with_context(|| format!("DistantObjects has no pass for cull selector {}", request.cull_selector))?;
    let crate::startup_effect_readiness::PassStages::Compute(stage) = pass.stages else {
        bail!("DistantObjects cull selector {} pass {} is not a compute pass", request.cull_selector, pass.ordinal)
    };
    let program = sv_frame::renderer_context::SelectedProgram {
        name: EFFECT_NAME,
        ready: Arc::clone(&ready),
        stage,
        pass: pass.ordinal,
        source: sv_frame::renderer_context::ProgramSource {
            effect: request.effect as usize,
            technique: usize::from(request.cull_selector),
            variation: 0,
        },
    };
    let layout = crate::startup_native_pass_slots::compute_stage_layout(image, &ready, EFFECT_NAME, stage)?;
    crate::startup_compute_item::run_entry(image, PRELUDE_VA, crate::startup_compute_item::Admission::Consume, |cx| {
        let receipt = CullReceipt::default();
        let mut queued = false;
        for op in ops {
            match *op {
                // P1: BindRetailCpuStructuredBuffer(ctx, id, [0B423438], n << 5, 0x20): the bytes
                // were captured with the request.
                HorizonOp::BindRecords { slot, bytes } => {
                    ensure!(bytes as usize == request.records.len(), "P1 record bytes changed");
                    if slot != 0 && bytes != 0 {
                        cx.publish_typed_view(slot, &request.records, RECORD_BYTES as u32, 0)?;
                    }
                }
                // P2: UploadAndBindTransientBufferViewDcb(ctx, id >> 2, 0B423440, 0x54, 0x54, 0).
                HorizonOp::BindConstants { slot } => cx.publish_typed_view(slot, &request.constants, CONSTANT_BYTES as u32, 0)?,
                // P3: the two RW V#s, as native storage with their first consumers.
                HorizonOp::BindArgs { slot } => cx.bind_native_storage(slot, args_storage(&buffers.args)?)?,
                HorizonOp::BindVisibleRw { slot, capacity } => {
                    cx.bind_native_storage(slot, visible_storage(&buffers.visible, capacity)?)?
                }
                // P4: the cull pass of selector [0A9123B8].
                HorizonOp::SelectCull { .. } => cx.select(program.clone()),
                // P5: WriteComputeScalarArguments(ctx, {n, frameScalar}, 2, 0): base 0 + the linked
                // value window of the selected stage.
                HorizonOp::ScalarArgs { values } => {
                    let (first, count) = crate::startup_native_pass_slots::linked_scalar_window(&layout)
                        .context("P5: the cull stage links no value dwords")?;
                    let fit = usize::from(count).min(values.len());
                    if fit < values.len() {
                        log_once("mv15-horizon-scalars-clamped", || {
                            format!("MV-15 horizon P5: {} scalars, the cull stage links {count} at {first}", values.len())
                        });
                    }
                    cx.set_user_dwords(usize::from(first), &values[..fit])?;
                }
                HorizonOp::Dispatch { groups } if groups.contains(&0) => {}
                HorizonOp::Dispatch { groups } if request.cull_selector == 6 => {
                    let window = crate::startup_native_pass_slots::linked_scalar_window(&layout);
                    ensure!(
                        (stage.family, stage.ordinal) == (5, 340) && matches!(window, Some((6, 2..))),
                        "MV-15 horizon cannot relocate A150 for stage {stage:?} scalar window {window:?}"
                    );
                    let block = request.cs340_block.as_ref().context("missing CS340 A150 frame snapshot")?;
                    let tls = crate::native_mainview::services::job_env()?.tls;
                    let id = crate::startup_native_pass_slots::engine_semantic_id(image, 3, camera::P_KEY);
                    let projection = capture_cs340_projection(&ImageMemory::live()?, tls, id)?;
                    cx.set_user_dwords(7, &[0])?;
                    let dispatched = crate::startup_compute_items::dispatch_horizon(cx, groups, Arc::clone(block), projection);
                    let restored = cx.set_user_dwords(7, &[request.frame.value]);
                    dispatched?;
                    restored?;
                    queued = true;
                }
                HorizonOp::Dispatch { groups } => {
                    cx.dispatch(groups)?;
                    queued = true;
                }
                _ => {}
            }
        }
        // apply_batch stops on the first failure. Only the last operation can
        // confirm that the dispatch actually recorded during sync_deferred.
        if queued {
            cx.read_tables(receipt.after_dispatch())?;
        }
        Ok(receipt)
    })
}

/// The horizon draw pipeline (P9): DistantObjects pass of the draw selector, recipe `[0B4234D8]`.
fn draw_pipeline(image: usize, request: &HorizonRequest, color_format: vk::Format, depth_format: vk::Format) -> Result<(Arc<binder::SvPipeline>, raster::Program)> {
    use crate::startup_sv_pixel_binding::binder::FixedGraphics;
    let recipe = crate::startup_output::startup_lod_lights_configs::horizon_recipe(image, DRAW_RECIPE_CELL as usize)?;
    if request.draw_recipe != 0 {
        log_once("mv15-horizon-guest-recipe", || {
            format!("MV-15 horizon P9: guest recipe cell [0B4234D8]={:#x}; the retained native configuration is used", request.draw_recipe)
        });
    }
    let effect = recipe.readiness.effect(EFFECT_NAME).context("DistantObjects left the mounted readiness")?;
    let pass = effect
        .pass(usize::from(request.draw_selector), 0)
        .with_context(|| format!("DistantObjects has no pass for draw selector {}", request.draw_selector))?;
    ensure!(
        pass.ordinal == recipe.ordinal,
        "P9 selector {} selects pass {} but the [0B4234D8] recipe was built for pass {}",
        request.draw_selector,
        pass.ordinal,
        recipe.ordinal
    );
    ensure!(
        matches!(pass.stages, crate::startup_effect_readiness::PassStages::Graphics { vertex, fragment: Some(f), .. }
            if vertex == recipe.vertex && f == recipe.fragment),
        "P9 pass {} stages differ from the [0B4234D8] recipe pair {:?}/{:?}",
        pass.ordinal,
        recipe.vertex,
        recipe.fragment
    );
    log_once("mv15-horizon-topology", || {
        format!("MV-15 horizon P9: recipe topology {} overridden by the stock primitive byte 5 (+0x1222D, strip)", recipe.topology)
    });
    let expect = |code: u8| sv_vkcore::vk_formats::engine_format_to_vk(code, 0).map(|m| m.format);
    let recipe_color = recipe.color_format.context("horizon recipe has no color format")?;
    ensure!(
        expect(recipe_color) == Some(color_format)
            && sv_vkcore::vk_formats::engine_format_to_vk(recipe.depth_format, 1).map(|m| m.format) == Some(depth_format),
        "horizon recipe formats {recipe_color:#x}/{:#x} do not match the range-81 targets {color_format:?}/{depth_format:?}",
        recipe.depth_format
    );
    let blend = recipe.color.attachment(0).context("horizon color key [1,2,2,1,2,2,1,15]: no blend decoder for its codes")?;
    raster::check_blend(&blend, "horizon recipe")?;
    let key = recipe.raster_key.context("horizon recipe [0B4234D8] carries a default raster preset, not the registered key")?;
    let state = sv_prim::startup_state_registry::RasterState::from_key(&key)?;
    ensure!(
        state.polygon_mode == vk::PolygonMode::FILL && !state.bias_enabled() && !state.depth_clamp && !state.conservative,
        "horizon raster key {key:?} needs state the native pipeline does not carry: {state:?}"
    );
    if recipe.depth.write {
        log_once("mv15-horizon-depth-write", || "MV-15 horizon: recipe depth write disabled by the read-only range-81 depth".into());
    }
    let depth = vk::PipelineDepthStencilStateCreateInfo::default()
        .depth_test_enable(recipe.depth.test)
        .depth_write_enable(false)
        .depth_compare_op(recipe.depth.compare);
    let (_, enabled) = crate::vk_device::try_shader_device().context("horizon draw device")?;
    let program = raster::program(image, &recipe.readiness, EFFECT_NAME, pass.ordinal, enabled)?;
    // P9 stores primitive byte 5 (`+0x1222D`): the AGC strip; no vertex layout (`+0x121D0 = 0`).
    let fixed = FixedGraphics {
        vertex_bindings: &[],
        vertex_attributes: &[],
        topology: vk::PrimitiveTopology::TRIANGLE_STRIP,
        raster: FixedGraphics::fill(state.cull_mode, state.front_face),
        blend: &[blend],
        blend_constants: [0.0; 4],
        depth: &depth,
        color_formats: &[color_format],
        depth_format,
        stencil_format: if raster::has_stencil(depth_format) { depth_format } else { vk::Format::UNDEFINED },
        samples: vk::SampleCountFlags::TYPE_1,
        overestimate: state.overestimate,
    };
    binder::check_vertex_inputs(&program.stages, &[])?;
    let device = crate::vk_device::with_startup_device(|_, _, d| Ok(d.clone()))?;
    // SAFETY: the active renderer device and its enabled features; the packet retains the pipeline.
    let pipeline = unsafe { binder::build_graphics(&device, &program.plan, &program.stages, &fixed, enabled) }?;
    Ok((Arc::new(pipeline), program))
}

use crate::startup_sv_pixel_binding::binder;

/// The live recorder: the compute item cull, then the indirect draw on the range-81 targets.
pub struct LiveRecorder;

impl HorizonRecorder for LiveRecorder {
    fn record(&mut self, ctx: &mut JobCtx<'_>, image: usize, request: &HorizonRequest, ops: &[HorizonOp]) -> Result<HorizonOutcome> {
        // Everything the draw needs is prepared before the first command, so a refusal leaves no
        // cull without its draw.
        let mut missing = Vec::new();
        let targets = crate::native_mainview::range81_targets::targets(ctx, image).map_err(|e| missing.push(format!("P9/P10 targets: {e:#}"))).ok();
        let pipeline = targets.as_ref().and_then(|t| {
            raster::target_formats(t)
                .and_then(|(color, depth)| draw_pipeline(image, request, color, depth))
                .map_err(|e| missing.push(format!("P9 pipeline: {e:#}")))
                .ok()
        });
        let buffers = frame_buffers(image, request.capacity).map_err(|e| missing.push(format!("P3 buffers: {e:#}"))).ok();
        let (Some(targets), Some((pipeline, program)), Some(buffers)) = (targets, pipeline, buffers) else {
            return Ok(HorizonOutcome::Omitted { reasons: missing });
        };
        let s = request.slots;
        // P1..P6: one compute item; its table writes and dispatch drain on the job's FIFO queue.
        let receipt = match record_cull(image, request, ops, &buffers) {
            Ok(receipt) => receipt,
            Err(e) => return Ok(HorizonOutcome::Omitted { reasons: vec![format!("P1-P6 cull: {e:#}")] }),
        };
        ctx.sync_deferred();
        if let Some(omitted) = receipt.omission() {
            return Ok(omitted);
        }
        if ops.iter().any(|op| matches!(op, HorizonOp::SyncArgs | HorizonOp::SyncVisible)) {
            log_once("mv15-horizon-p7", || format!("MV-15 horizon: {P7_UNMAPPED}"));
        }
        // P8 and the P1/P2 graphics view of the same context: bind the native buffers.
        let records = (!request.records.is_empty())
            .then(|| crate::startup_reader_draws::upload(image, &request.records, vk::BufferUsageFlags::STORAGE_BUFFER))
            .transpose()
            .context("P1 records for the draw")?;
        let constants = crate::startup_reader_draws::upload(image, &request.constants, vk::BufferUsageFlags::STORAGE_BUFFER)
            .context("P2 constants for the draw")?;
        {
            use sv_prim::bind_tables::{Bound, Route, SlotClass};
            let (binds, _) = services(ctx).context("MV-15 horizon: no job bind tables")?;
            let mut bind = |id: u16, binding: crate::startup_reader_chokes::NativeBinding| -> Result<()> {
                if id == 0 {
                    return Ok(());
                }
                binds.tables.bind(Route::GraphicsOnly, SlotClass::C0, id, Bound::NativeBuffer(Arc::new(move || Ok(binding.clone()))))?;
                Ok(())
            };
            if let Some(records) = &records {
                bind(s.records, buffer_binding("MV-15 horizon records", records, RECORD_BYTES as u32))?;
            }
            bind(s.constants, buffer_binding("MV-15 horizon constants", &constants, CONSTANT_BYTES as u32))?;
            bind(s.visible_read, buffer_binding("MV-15 horizon visible list", &buffers.visible, 4))?;
        }
        // P9/P10.
        let drawn = raster::acquire(ctx, image, &program)
            .and_then(|inputs| raster::packet(image, pipeline, &program.plan, inputs, Vec::new()))
            .and_then(|packet| {
                raster::record(ctx, image, &targets, packet, &program.plan, Kind::Indirect { args: buffers.args.clone() }, "MV-15 horizon lights P10")
            });
        // P11: ReplaceLegacyTextureSlotRefAndRelease(ctx, [0B4234E2] >> 2, 0), on both paths.
        if s.constants != 0 {
            if let Some((binds, _)) = services(ctx) {
                binds.tables.bind_null(sv_prim::bind_tables::Route::GraphicsOnly, sv_prim::bind_tables::SlotClass::C0, s.constants)?;
            }
        }
        match drawn {
            Ok(()) => Ok(HorizonOutcome::Recorded { dispatches: 1, draws: 1 }),
            Err(e) => Ok(HorizonOutcome::Omitted { reasons: vec![format!("P9/P10 draw (cull recorded): {e:#}")] }),
        }
    }
}

/// One-line summary of the request for the once-per-run log.
pub fn describe(r: &HorizonRequest) -> String {
    format!(
        "lights {} capacity {} groups {:?} scalars {:?} frameScalar source {:?} cull sel {} draw sel {} \
         slots {:04x?} effect {:#x} recipe {:#x} guest args {:#x} visible {:#x}",
        r.lights,
        r.capacity,
        r.groups,
        r.scalars(),
        r.frame.source,
        r.cull_selector,
        r.draw_selector,
        [r.slots.records, r.slots.constants, r.slots.visible_read, r.slots.args_rw, r.slots.visible_rw],
        r.effect,
        r.draw_recipe,
        r.guest_args,
        r.guest_visible,
    )
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;

    const RECORDS: u64 = 0x7_0000;
    const ROOT: u64 = 0x8_0000;
    const OWNER: u64 = 0x8_1000;

    fn title(lights: u32, capacity: u32) -> FakeTitle {
        let mut t = FakeTitle::default();
        t.put_u32(Addr::Global(LIGHT_COUNT_CELL), lights);
        t.put_u32(Addr::Global(INDEX_CAPACITY_CELL), capacity);
        t.put_u64(Addr::Global(LIGHT_RECORDS_CELL), RECORDS);
        t.put(Addr::Ptr(RECORDS), &vec![0xAB; RECORD_BYTES * lights as usize]);
        t.put(Addr::Global(CULL_CONSTANTS), &[7; CONSTANT_BYTES]);
        for (i, id) in [0x101u16, 0x205, 0x309, 0x40d, 0x511].into_iter().enumerate() {
            t.put(Addr::Global(SLOT_IDS + 2 * i as u32), &id.to_le_bytes());
        }
        t.put_u8(Addr::Global(CULL_SELECTOR_CELL), 6);
        t.put_u8(Addr::Global(DRAW_SELECTOR_CELL), 5);
        t.put_u64(Addr::Global(EFFECT_CELL), 0xCD00);
        t.put_u64(Addr::Global(DRAW_RECIPE_CELL), 0xD800);
        t.put_u64(Addr::Global(ARGS_CELL), 0x9800);
        t.put_u64(Addr::Global(VISIBLE_CELL), 0xA000);
        t.put_u64(Addr::Global(FRAME_ROOT_CELL), ROOT);
        t.put_u64(Addr::Ptr(ROOT + 0x760), OWNER);
        t.put_u64(Addr::Ptr(OWNER + 0x150), 1000);
        t.put(Addr::Ptr(1000 + 0x114), &[0xA5; 8]);
        t.put_u64(Addr::Global(FRAME_FALLBACK_CELL), 5000);
        t.put_u32(Addr::Global(FRAME_BASE_CELL), 400);
        t
    }

    #[test]
    fn gate_is_the_three_stock_compares_in_order() {
        assert!(prelude_selected(0, 3, 8));
        assert!(!prelude_selected(1, 3, 8));
        assert!(!prelude_selected(0, 0, 8));
        assert!(!prelude_selected(0, 3, 0));
        // Any value other than 1 enables it (`cmp ..,1 ; je`).
        assert!(prelude_selected(2, 1, 1));
    }

    #[test]
    fn groups_round_up_per_64_lights_in_float() {
        assert_eq!(cull_groups(1), [1, 1, 1]);
        assert_eq!(cull_groups(64), [1, 1, 1]);
        assert_eq!(cull_groups(65), [2, 1, 1]);
        assert_eq!(cull_groups(640), [10, 1, 1]);
        // n -> f32 rounds above 2^24 exactly as vcvtsi2ss does.
        assert_eq!(cull_groups((1 << 24) + 1), [(1 << 18), 1, 1]);
    }

    #[test]
    fn frame_scalar_takes_both_stock_sources() {
        let t = title(1, 1);
        assert_eq!(frame_scalar(&t).unwrap(), FrameScalar { value: 600, source: FrameSource::Owner, raw: 1000 });
        let mut zero = title(1, 1);
        zero.put_u64(Addr::Ptr(OWNER + 0x150), 0);
        assert_eq!(frame_scalar(&zero).unwrap(), FrameScalar { value: 4600, source: FrameSource::Fallback, raw: 5000 });
        let mut null = title(1, 1);
        null.put_u64(Addr::Ptr(ROOT + 0x760), 0);
        assert_eq!(frame_scalar(&null).unwrap().source, FrameSource::Fallback);
        // Low 32 bits, wrapping subtraction (`sub eax, dword`).
        let mut wrap = title(1, 1);
        wrap.put_u64(Addr::Ptr(OWNER + 0x150), 0x1_0000_0010);
        wrap.put_u32(Addr::Global(FRAME_BASE_CELL), 0x20);
        assert_eq!(frame_scalar(&wrap).unwrap().value, 0xFFFF_FFF0);
        let mut no_root = title(1, 1);
        no_root.put_u64(Addr::Global(FRAME_ROOT_CELL), 0);
        assert!(frame_scalar(&no_root).is_err());
    }

    #[test]
    fn cs340_projection_owns_the_active_cameras_f17_ranges() -> Result<()> {
        let mut mem = crate::native_geometry::title_mem::FakeMemory::default();
        let tls = 0x1_0001_0000;
        let active = 0x1_0002_0000;
        let id = (17 << 2) | 1;
        assert!(capture_cs340_projection(&mem, 0, id).is_err());
        assert!(capture_cs340_projection(&mem, tls, id).is_err());
        mem.put_u64(tls - 0x20, active as u64)?;
        assert!(capture_cs340_projection(&mem, tls, 18 << 2).is_err());
        let span = active + camera::SPAN_OFFSET;
        mem.write(span + 0x40, &[1; 0x40])?;
        mem.write(span + 0x80, &[2; 0x20])?;
        mem.write(span + 0x1c0, &[3; 0x10])?;
        let p = capture_cs340_projection(&mem, tls, id)?;
        mem.write(span, &[0; camera::SPAN_BYTES])?;
        assert_eq!(p.len(), camera::P_BYTES);
        assert_eq!(&p[..0x40], &[1; 0x40]);
        assert_eq!(&p[0x40..0x60], &[2; 0x20]);
        assert_eq!(&p[0xd0..0xe0], &[3; 0x10]);
        Ok(())
    }

    #[test]
    fn p10_requires_the_same_requests_p6_fifo_receipt() -> Result<()> {
        let recorded = CullReceipt::default();
        let discarded = CullReceipt::default();
        let mark = recorded.after_dispatch();
        let skipped = discarded.after_dispatch();
        assert!(recorded.omission().is_some());
        drop(skipped);
        mark(&mut sv_prim::bind_tables::BindTables::new(true))?;
        assert!(recorded.omission().is_none());
        assert!(matches!(
            discarded.omission(),
            Some(HorizonOutcome::Omitted { reasons }) if reasons[0].contains("P6") && reasons[0].contains("P10")
        ));
        Ok(())
    }

    #[test]
    fn cs340_captures_the_selected_full_pointer_and_preserves_p5() {
        let raw = 0x1_0000_0000 + 1000;
        for source in [FrameSource::Owner, FrameSource::Fallback] {
            let mut t = title(2, 4);
            match source {
                FrameSource::Owner => t.put_u64(Addr::Ptr(OWNER + 0x150), raw),
                FrameSource::Fallback => {
                    t.put_u64(Addr::Ptr(OWNER + 0x150), 0);
                    t.put_u64(Addr::Global(FRAME_FALLBACK_CELL), raw);
                }
            }
            t.put(Addr::Ptr(raw + 0x114), &[1, 2, 3, 4, 5, 6, 7, 8]);
            let request = HorizonRequest::capture(&t).unwrap();
            t.put(Addr::Ptr(raw + 0x114), &[0; 8]);
            assert_eq!(request.frame.source, source);
            assert_eq!(request.scalars(), [2, 600]);
            let mut expected = [0; 0x120];
            expected[0x114..0x11c].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
            assert_eq!(request.cs340_block.as_deref(), Some(expected.as_slice()));
        }
    }

    #[test]
    fn only_cs340_requires_both_words_of_the_frame_block() {
        let mut t = title(2, 4);
        t.put_u64(Addr::Ptr(ROOT + 0x760), 0);
        t.put(Addr::Ptr(5000 + 0x114), &[0; 7]);
        let error = HorizonRequest::capture(&t).unwrap_err().to_string();
        assert!(error.contains("CS340 A150"), "{error}");
        t.put_u8(Addr::Global(CULL_SELECTOR_CELL), 4);
        assert!(HorizonRequest::capture(&t).unwrap().cs340_block.is_none());
    }

    #[test]
    fn capture_reads_the_complete_request() {
        let r = HorizonRequest::capture(&title(130, 512)).unwrap();
        assert_eq!((r.lights, r.capacity, r.records.len()), (130, 512, 130 * 32));
        assert_eq!(r.groups, [3, 1, 1]);
        assert_eq!(r.scalars(), [130, 600]);
        assert_eq!((r.cull_selector, r.draw_selector), (6, 5));
        assert_eq!(r.slots, HorizonSlots { records: 0x101, constants: 0x205, visible_read: 0x309, args_rw: 0x40d, visible_rw: 0x511 });
        assert_eq!(r.constants, [7; CONSTANT_BYTES]);
    }

    #[test]
    fn capture_reports_independent_missing_inputs_together() {
        let mut t = title(2, 4);
        t.put_u64(Addr::Global(LIGHT_RECORDS_CELL), 0);
        t.put_u64(Addr::Global(EFFECT_CELL), 0);
        let error = format!("{:#}", HorizonRequest::capture(&t).unwrap_err());
        assert!(error.contains("light records") && error.contains("DistantObjects effect"), "{error}");
    }

    #[test]
    fn sequence_keeps_stock_order_and_conditions() {
        use HorizonOp::*;
        let r = HorizonRequest::capture(&title(64, 16)).unwrap();
        assert_eq!(
            sequence(&r),
            [
                BindRecords { slot: 0x101, bytes: 64 * 32 },
                BindConstants { slot: 0x205 },
                BindArgs { slot: 0x40d },
                BindVisibleRw { slot: 0x511, capacity: 16 },
                SelectCull { selector: 6 },
                ScalarArgs { values: [64, 600] },
                Dispatch { groups: [1, 1, 1] },
                SyncArgs,
                SyncVisible,
                BindVisibleRead { slot: 0x309, bytes: 64 },
                SelectDraw { selector: 5 },
                DrawIndirect,
                UnbindConstants { slot: 0x205 },
            ]
        );
        // Absent semantics and null guest buffers drop exactly the dependent stock steps.
        let mut t = title(1, 1);
        t.put(Addr::Global(SLOT_IDS + 2), &0u16.to_le_bytes());
        t.put(Addr::Global(SLOT_IDS + 6), &0u16.to_le_bytes());
        t.put_u64(Addr::Global(ARGS_CELL), 0);
        let ops = sequence(&HorizonRequest::capture(&t).unwrap());
        assert!(!ops.iter().any(|op| matches!(op, BindConstants { .. } | UnbindConstants { .. } | BindArgs { .. } | SyncArgs)));
        assert!(ops.contains(&SyncVisible) && ops.contains(&DrawIndirect));
    }

    #[test]
    fn cull_outputs_barrier_to_the_indirect_draw_and_its_shaders() {
        use sv_prim::bind_tables::StorageAccess;
        let slice = |raw, range| crate::startup_reader_draws::BufferSlice {
            buffer: <vk::Buffer as vk::Handle>::from_raw(raw),
            offset: 0,
            range,
            lease: std::sync::Arc::new(()),
        };
        let args = args_storage(&slice(1, 16)).unwrap();
        assert_eq!((args.range, args.access), (16, StorageAccess::ReadWrite));
        assert_eq!(args.consumer, (vk::PipelineStageFlags2::DRAW_INDIRECT, vk::AccessFlags2::INDIRECT_COMMAND_READ));
        let visible = visible_storage(&slice(2, 64), 16).unwrap();
        assert_eq!((visible.range, visible.element_stride, visible.access), (64, Some(4), StorageAccess::Write));
        assert!(visible.consumer.0.contains(vk::PipelineStageFlags2::VERTEX_SHADER));
        assert_eq!(visible.consumer.1, vk::AccessFlags2::SHADER_STORAGE_READ);
    }

    #[test]
    fn args_start_as_the_stock_four_vertex_quad() {
        // dword 9C7A330 = 4 vertices, the cull raises word 1 (instance count) on the GPU.
        assert_eq!(INITIAL_ARGS, [4, 0, 0, 0]);
        assert_eq!(ARGS_BYTES, 16);
    }
}
