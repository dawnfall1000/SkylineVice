//! Job type 74 `RunDeferredGbufferFillComputeJob_74` (`012059F0`, 1359 pseudo-C lines) as a
//! native job owner. Decisions ported from the pseudo-C/ELF:
//!
//! * unconditional count dispatch: effect `qword_B9AAA10`, technique `byte_B9AAAF4`, pass 0;
//!   scalar `n = *(u32*)(qword_BF6DFA0 + 8)`; groups `((n + 63) >> 6, 1, 1)`;
//!   access declaration of `qword_BF6DF98` (kind 133);
//! * `phase[+24064] & 0x80`: deferred-to-G-buffer fill: effect `g_DeferredToGbufferFillEffect`
//!   (cell `0B3EDCD8`), technique `byte_A90E14C`, **pass 2** (`+48`); extent from
//!   `*(*(TemporalReconstructionInputReference08) + 8) + 56` (u16 w | u16 h << 16); scalars
//!   `{qword_9ABD090.lo, .hi, 1/w, 1/h}`; groups `((w+7)>>3, (h+7)>>3, 1)`; inputs: the four
//!   G-buffer views of `ymmword_BF03180` at slot words `B3EF9B0..B3EF9B6`, the depth alias
//!   `D6FABF8` at `B3EF9BA`, `texture+40` at `B3EF9BC`, slot `B3EF9B8` cleared;
//! * `& 0x100`: two `EmitRetailComputeDispatchStateFlush_AF2A0` pass lists (kind 3, +1040/+1160);
//! * then five kind-2 pass lists (+720, +760, ...), camera activation, frame constants.
//!
//! The pass lists need the S4 DS-3 iterator and their per-pass handlers (S6); the two
//! direct dispatches need their lowered compute pipelines and S3 bindings. Until those
//! exist each op is logged once and skipped (counted); no title renderer code runs.
//! The title-visible TLS cell `fs:-0xA3C` is written 1 at entry and 0 after the pass lists,
//! as the stock body does (lines 261/268 and 1005).

use std::sync::Arc;

use anyhow::Result;
use sv_frame::frame_graph::{JobCtx, NativeJob};

use super::draw_ops::{GeomOp, groups_of_64, groups_of_8};
use super::pipeline_key::{PassRow, pass_row};
use super::title_mem::{ImageMemory, TitleMemory, guest_tls, tls};
use super::{Owner, note_skip};

pub(crate) const JOB_FN: u32 = 0x0120_59F0;
pub(crate) const JOB_TYPE: u32 = 74;

pub(crate) const COUNT_EFFECT: u32 = 0x0B9A_AA10;
pub(crate) const COUNT_TECHNIQUE: u32 = 0x0B9A_AAF4;
pub(crate) const COUNT_SOURCE: u32 = 0x0BF6_DFA0;
pub(crate) const FILL_EFFECT: u32 = 0x0B3E_DCD8;
pub(crate) const FILL_TECHNIQUE: u32 = 0x0A90_E14C;
pub(crate) const FILL_PASS: u8 = 2;
pub(crate) const FILL_SCALAR_PAIR: u32 = 0x09AB_D090;
pub(crate) const TEMPORAL_INPUT_08: u32 = 0x0BF1_A428;
pub(crate) const GBUFFER_VIEWS: u32 = 0x0BF0_3180;
pub(crate) const DEPTH_ALIAS: u32 = 0x0D6F_ABF8;
pub(crate) const SLOT_WORDS: u32 = 0x0B3E_F9B0;
pub(crate) const PHASE_FLAGS: usize = 24064;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dispatch {
    pub pass: PassRow,
    pub scalars: [u32; 4],
    pub scalar_count: usize,
    pub op: Option<GeomOp>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Job74Plan {
    pub count: Dispatch,
    pub fill: Option<Dispatch>,
    /// `(slot word, bound view)` of the fill pass, in stock order.
    pub fill_inputs: Vec<(u16, u64)>,
    pub kind3_lists: bool,
    pub kind2_lists: u32,
}

fn dispatch(pass: PassRow, scalars: &[u32], groups: [u32; 3]) -> Dispatch {
    let mut s = [0; 4];
    s[..scalars.len()].copy_from_slice(scalars);
    let op = groups.iter().all(|g| *g != 0).then_some(GeomOp::Dispatch { groups });
    Dispatch { pass, scalars: s, scalar_count: scalars.len(), op }
}

/// All decisions of the job for one phase object.
pub(crate) fn plan(mem: &dyn TitleMemory, phase: usize) -> Result<Job74Plan> {
    let count_source = mem.global_ptr(COUNT_SOURCE)?;
    let n = mem.u32_at(count_source + 8)?;
    let technique = mem.u8_at(mem.global(COUNT_TECHNIQUE))?;
    let count_pass = pass_row(mem, mem.global_ptr(COUNT_EFFECT)?, technique, 0)?;
    let count = dispatch(count_pass, &[n], [groups_of_64(n), 1, 1]);

    let flags = mem.u16_at(phase + PHASE_FLAGS)?;
    let mut fill = None;
    let mut fill_inputs = Vec::new();
    if flags & 0x80 != 0 {
        let effect = mem.global_ptr(FILL_EFFECT)?;
        let technique = mem.u8_at(mem.global(FILL_TECHNIQUE))?;
        let pass = pass_row(mem, effect, technique, FILL_PASS)?;
        let texture = mem.u64_at(mem.global_ptr(TEMPORAL_INPUT_08)? + 8)? as usize;
        let extent = mem.u32_at(texture + 56)?;
        let (w, h) = (extent & 0xFFFF, extent >> 16);
        let pair = mem.u64_at(mem.global(FILL_SCALAR_PAIR))?;
        let inv = |v: u32| (1.0f32 / v as f32).to_bits();
        fill = Some(dispatch(pass, &[pair as u32, (pair >> 32) as u32, inv(w), inv(h)], [groups_of_8(w), groups_of_8(h), 1]));
        let words = mem.global(SLOT_WORDS);
        let views = mem.global(GBUFFER_VIEWS);
        for i in 0..4 {
            fill_inputs.push((mem.u16_at(words + 2 * i)?, mem.u64_at(views + 8 * i)?));
        }
        fill_inputs.push((mem.u16_at(words + 8)?, 0));
        fill_inputs.push((mem.u16_at(words + 10)?, mem.u64_at(mem.global(DEPTH_ALIAS))?));
        fill_inputs.push((mem.u16_at(words + 12)?, mem.u64_at(texture + 40)?));
    }
    Ok(Job74Plan { count, fill, fill_inputs, kind3_lists: flags & 0x100 != 0, kind2_lists: 5 })
}

pub(crate) struct GbufferFillJob;

impl NativeJob for GbufferFillJob {
    fn name(&self) -> &'static str {
        "type 74 RunDeferredGbufferFillComputeJob (native geometry T1)"
    }

    /// Job 74 records compute only: the count dispatch, the deferred-to-G-buffer fill and the
    /// `EmitRetailComputeDispatchStateFlush_AF2A0` pass lists (t_9035cb1c).
    fn domain(&self) -> sv_frame::recording_scope::Domain {
        sv_frame::recording_scope::Domain::Compute
    }

    fn run(&self, ctx: &mut JobCtx<'_>) -> Result<()> {
        let mut mem = ImageMemory::live()?;
        let tls_base = guest_tls();
        if let Some(t) = tls_base {
            mem.put_u32(t - tls::MAIN_VIEW, 1)?;
        }
        let result = (|| -> Result<_> {
            let plan = plan(&mem, ctx.job.argument as usize)?;
            super::eye_cap::clear(&mem, ctx, plan.count.scalars[0])?;
            Ok(plan)
        })();
        if let Some(t) = tls_base {
            mem.put_u32(t - tls::MAIN_VIEW, 0)?;
        } else {
            note_skip(Owner::Job74, "type 74: guest TLS unknown, fs:-0xA3C marker not written");
        }
        let plan = result?;
        if let Some(fill) = plan.fill.and_then(|f| f.op) {
            super::submit(Owner::Job74, &fill, "type 74 deferred-to-gbuffer fill dispatch (effect 0B3EDCD8 pass 2)");
        }
        if plan.kind3_lists {
            note_skip(Owner::Job74, "type 74 AF2A0 pass lists kind 3 (+1040/+1160): S4 DS-3 iterator and handlers not native");
        }
        note_skip(Owner::Job74, "type 74 AF2A0 pass lists kind 2 (x5): S4 DS-3 iterator and handlers not native");
        Ok(())
    }
}

pub(crate) fn owner() -> (u32, Arc<dyn NativeJob>) {
    (JOB_FN, Arc::new(GbufferFillJob))
}

#[cfg(test)]
mod tests {
    use super::super::pipeline_key::{EFFECT_PASS_RECORDS, EFFECT_PROGRAMS, EFFECT_TECHNIQUE_WORDS};
    use super::super::title_mem::FakeMemory;
    use super::*;

    fn effect(m: &mut FakeMemory, at: usize, row_word: u32) {
        m.put_u64(at + EFFECT_TECHNIQUE_WORDS, (at + 0x1000) as u64).unwrap();
        m.put_u64(at + EFFECT_PASS_RECORDS, (at + 0x2000) as u64).unwrap();
        m.put_u64(at + EFFECT_PROGRAMS, (at + 0x3000) as u64).unwrap();
        for t in 0..4 {
            m.put_u32(at + 0x1000 + 4 * t, row_word).unwrap();
        }
    }

    fn fixture(flags: u16, n: u32, w: u32, h: u32) -> (FakeMemory, usize) {
        let mut m = FakeMemory::default();
        let (e1, e2) = (0x5000_0000usize, 0x5100_0000usize);
        effect(&mut m, e1, 0);
        effect(&mut m, e2, 3 << 15);
        m.put_u64(m.g(COUNT_EFFECT), e1 as u64).unwrap();
        m.put_u64(m.g(FILL_EFFECT), e2 as u64).unwrap();
        m.put_u64(m.g(COUNT_SOURCE), 0x6000).unwrap();
        m.put_u32(0x6000 + 8, n).unwrap();
        let reference = 0x7000usize;
        let texture = 0x8000usize;
        m.put_u64(m.g(TEMPORAL_INPUT_08), reference as u64).unwrap();
        m.put_u64(reference + 8, texture as u64).unwrap();
        m.put_u32(texture + 56, w | (h << 16)).unwrap();
        m.put_u64(texture + 40, 0xAAAA).unwrap();
        m.put_u64(m.g(FILL_SCALAR_PAIR), 0x4000_0000_3F80_0000).unwrap();
        for i in 0..7 {
            m.write(m.g(SLOT_WORDS) + 2 * i, &((0x100 + i) as u16).to_le_bytes()).unwrap();
        }
        for i in 0..4 {
            m.put_u64(m.g(GBUFFER_VIEWS) + 8 * i, 0x10 + i as u64).unwrap();
        }
        m.put_u64(m.g(DEPTH_ALIAS), 0xDDDD).unwrap();
        let phase = 0x9000usize;
        m.write(phase + PHASE_FLAGS, &flags.to_le_bytes()).unwrap();
        (m, phase)
    }

    #[test]
    fn count_dispatch_groups() {
        for (n, groups) in [(0u32, None), (1, Some(1)), (64, Some(1)), (65, Some(2))] {
            let (m, phase) = fixture(0, n, 0, 0);
            let p = plan(&m, phase).unwrap();
            assert_eq!(p.count.op, groups.map(|g| GeomOp::Dispatch { groups: [g, 1, 1] }), "n = {n}");
            assert_eq!((p.count.scalars[0], p.count.scalar_count), (n, 1));
            assert!(p.fill.is_none() && !p.kind3_lists);
        }
    }

    #[test]
    fn fill_dispatch_from_extent() {
        let (m, phase) = fixture(0x180, 10, 1920, 1081);
        let p = plan(&m, phase).unwrap();
        let fill = p.fill.unwrap();
        assert_eq!(fill.op, Some(GeomOp::Dispatch { groups: [240, 136, 1] }));
        assert_eq!(fill.pass.id.pass, 2);
        assert_eq!(fill.pass.id.row, 3);
        assert_eq!(fill.pass.record, 0x5100_2000 + 24 * (3 + 2));
        assert_eq!(fill.scalars, [0x3F80_0000, 0x4000_0000, (1.0f32 / 1920.0).to_bits(), (1.0f32 / 1081.0).to_bits()]);
        assert_eq!(fill.scalar_count, 4);
        assert_eq!(p.fill_inputs, [(0x100, 0x10), (0x101, 0x11), (0x102, 0x12), (0x103, 0x13), (0x104, 0), (0x105, 0xDDDD), (0x106, 0xAAAA)]);
        assert!(p.kind3_lists);
    }
}
