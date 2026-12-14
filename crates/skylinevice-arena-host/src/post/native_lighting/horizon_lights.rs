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
//! GPU sequence ([`sequence`]) is built with every stock condition. Recording goes through a
//! [`HorizonRecorder`]. The live recorder ([`LiveRecorder`]) records nothing yet and returns
//! [`HorizonOutcome::Omitted`] with the named missing owners, because two inputs the draw needs
//! are not established (see the hand-off):
//!
//! * the colour/depth attachments MV-15 has bound on entry (the contract says "whatever MV-15
//!   had bound"; no native owner records the range-81 target selection), and
//! * a class-1 native storage-buffer bind for the two RW buffers in the compute-item route
//!   (`ItemCx` binds title view records, inline CPU arrays, constants and native samples only).
//!
//! The draws only blend into the main colour target and nothing on the CPU reads their outputs,
//! so the omission is logged with the full request and the independent im block still runs.

use anyhow::{Context, Result, ensure};

use super::title::{Addr, TitleRead};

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
#[allow(dead_code)] // Contract value for the Vulkan recorder (see the module header).
pub const ARGS_BYTES: usize = 16;
/// Stock initial args: `vertexCount = dword 9C7A330 = 4`, instance count raised by the cull.
#[allow(dead_code)] // Contract value for the Vulkan recorder (see the module header).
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
    Ok(FrameScalar { value: (raw as u32).wrapping_sub(base), source })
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
    /// The cull dispatch and the indirect draw were recorded (no live recorder yet).
    #[allow(dead_code)]
    Recorded { dispatches: u32, draws: u32 },
    /// Selected but not recorded; named missing owners. Not a success.
    Omitted { reasons: Vec<String> },
}

/// Records the prelude sequence. Implementations record in [`sequence`] order and never report
/// a partial sequence as `Recorded`.
pub trait HorizonRecorder {
    fn record(&mut self, request: &HorizonRequest, ops: &[HorizonOp]) -> Result<HorizonOutcome>;
}

/// Named missing owners of the live recorder (see the module header).
pub const MISSING_TARGETS: &str = "P9/P10: the colour/depth attachments MV-15 has bound on entry \
     to range 81 are not identified (contract K section 2 'Targets'); no native owner records the \
     range-81 target selection";
pub const MISSING_RW_BIND: &str = "P3: the compute-item route has no class-1 native storage-buffer \
     bind for the per-frame args and visible-index buffers";

/// The live recorder. Records nothing until the two owners above exist.
pub struct LiveRecorder;

impl HorizonRecorder for LiveRecorder {
    fn record(&mut self, _request: &HorizonRequest, _ops: &[HorizonOp]) -> Result<HorizonOutcome> {
        Ok(HorizonOutcome::Omitted { reasons: vec![MISSING_TARGETS.into(), MISSING_RW_BIND.into()] })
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
        assert_eq!(frame_scalar(&t).unwrap(), FrameScalar { value: 600, source: FrameSource::Owner });
        let mut zero = title(1, 1);
        zero.put_u64(Addr::Ptr(OWNER + 0x150), 0);
        assert_eq!(frame_scalar(&zero).unwrap(), FrameScalar { value: 4600, source: FrameSource::Fallback });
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
    fn live_recorder_names_its_missing_owners() {
        let r = HorizonRequest::capture(&title(1, 1)).unwrap();
        let HorizonOutcome::Omitted { reasons } = LiveRecorder.record(&r, &sequence(&r)).unwrap() else {
            panic!("live recorder must not report a recording");
        };
        assert_eq!(reasons, [MISSING_TARGETS, MISSING_RW_BIND]);
    }
}
