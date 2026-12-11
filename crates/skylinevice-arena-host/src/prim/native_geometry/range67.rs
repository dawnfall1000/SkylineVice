//! MV-05: MainView command range 67 (`0369EAA6..0369F428`), ported from the ELF.
//!
//! What range 67 actually contains (disassembly `mv_dis.txt` 369EAA6..369F2A4; this
//! corrects the "-> DrawDrawableModelLod / DrawModelGeometryByMaterialSelection" reading:
//! no model-draw driver is called from range 67):
//!
//! 1. `BindRetailRotatingFrameConstantRows(ctx, 1)` (S3 CN-D, the skeleton's rows owner).
//! 2. Gate `sub_63CE900`: `*(fs:-0xF0 & 6 ? &dword_BF0BFC0 : &dword_BF0BFB8) != 1`. When it
//!    holds: `sub_21CC00` (resource-access declarations through a callback record),
//!    `SortRetailDeferredOperationRecords` + `ProcessDeferredRendererOperations` per
//!    record group (bits 30+) over `ctx+0x12690`, a `CbReleaseMem` label at 369ED2C, the
//!    segment-list link, then `sub_63CFF00(1)` = the DistantObjects compute
//!    (`RetailDistantObjectsLegacyEffect` 0CD29000, records of `qword_A912C58`).
//! 3. Always: the weatherparticle indirect draw (`weatherparticle@0D42B030`): texture
//!    slots from `0D42B108/0D42B118/0D700078/0D700080`, colour/depth target selection,
//!    `PrepareSelectedRenderTargets(ctx, 0xF)`, constant buffer `0D42B178`,
//!    `BindRenderConfigurationToContext(effect+0xC68, effect+0xC70, ctx, variant
//!    byte 0D42B042, mode 2)` with the published configuration `0D42B1F8`, raster id
//!    `byte_E7691C6`, colour mask `word_D42B1F0`, depth-stencil id `word_E392A52`, prim 4,
//!    then `EmitRetailDrawIndirectStateFlush_6B7D0(ctx, args = [0D42B0F8], 0)`.
//!
//! Native: the deferred-op drain is not an executor (S4 CL-2: ops execute at their call
//! site in recording order); the DistantObjects compute and the weatherparticle draw are
//! decided 1:1 and handed to the op recorder, which skips them (logged once) until their
//! pipelines and S3 bindings exist. Skipping either does not make a later implemented
//! pass draw or compute wrong (weather particles composite onto the scene colour; the
//! DistantObjects compute output is consumed only by the distant-object draws, which are
//! not native either), so neither is a refusal.

use anyhow::Result;
use sv_frame::frame_graph::{EngineGlobals, Gate, JobCtx, NativePass, PassId, RangeId};
use sv_frame::recording_scope::Domain;

use super::draw_ops::{DrawLane, Entry, GeomOp, decode};
use super::prim_table::PRIM_TRI_LIST;
use super::title_mem::{ImageMemory, TitleMemory, guest_tls, tls};
use super::{Owner, note_skip};

pub(crate) const PASS_ID: PassId = PassId("MV-05");
pub(crate) const RANGE: RangeId = 67;

pub(crate) const GATE_SECONDARY: u32 = 0x0BF0_BFC0;
pub(crate) const GATE_PRIMARY: u32 = 0x0BF0_BFB8;
pub(crate) const DISTANT_OBJECTS_EFFECT: u32 = 0x0CD2_9000;
pub(crate) const DISTANT_OBJECTS_LIST: u32 = 0x0A91_2C58;
pub(crate) const DISTANT_RECORD_BYTES: usize = 72;
pub(crate) const WEATHER_EFFECT: u32 = 0x0D42_B030;
pub(crate) const WEATHER_ARGS: u32 = 0x0D42_B0F8;
pub(crate) const WEATHER_VARIANT: u32 = 0x0D42_B042;
pub(crate) const WEATHER_CONFIGURATION: u32 = 0x0D42_B1F8;

/// `sub_63CE900`'s result for the given thread flags and cell values.
pub(crate) fn inner_gate(thread_flags: u32, secondary: u32, primary: u32) -> bool {
    (if thread_flags & 6 != 0 { secondary } else { primary }) != 1
}

/// One DistantObjects record (`qword_A912C58`: count `+4`, records `+8`, 72 bytes each).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DistantRecord {
    pub object: u64,
    pub count: u32,
    pub buffer32: u64,
    pub buffer48: u64,
}

impl DistantRecord {
    /// `063CFF00`: a record dispatches only with `object`, `count`, `+32` and `+48` set.
    pub(crate) fn dispatches(&self) -> bool {
        self.object != 0 && self.count != 0 && self.buffer32 != 0 && self.buffer48 != 0
    }
}

pub(crate) fn distant_records(mem: &dyn TitleMemory) -> Result<Vec<DistantRecord>> {
    let list = mem.global_ptr(DISTANT_OBJECTS_LIST)?;
    if list == 0 {
        return Ok(Vec::new());
    }
    let count = mem.u32_at(list + 4)? as usize;
    let base = mem.u64_at(list + 8)? as usize;
    (0..count)
        .map(|i| {
            let r = base + DISTANT_RECORD_BYTES * i;
            Ok(DistantRecord { object: mem.u64_at(r)?, count: mem.u32_at(r + 56)?, buffer32: mem.u64_at(r + 32)?, buffer48: mem.u64_at(r + 48)? })
        })
        .collect()
}

/// The weatherparticle draw of `0369F29F`: always a non-indexed indirect draw over the args
/// object at `0D42B0F8` (null object -> stock passes 0: no draw is possible).
pub(crate) fn weather_draw(mem: &dyn TitleMemory, draw_modifier: u32) -> Result<Option<GeomOp>> {
    let args = mem.global_ptr(WEATHER_ARGS)? as u64;
    if args == 0 {
        return Ok(None);
    }
    let lane = DrawLane { prim: PRIM_TRI_LIST, draw_modifier, dispatch_flag: 0 };
    decode(Entry::DrawIndirectObject, &lane, &[args, 0])
}

pub(crate) struct Range67;

impl NativePass for Range67 {
    fn id(&self) -> PassId {
        PASS_ID
    }
    fn range(&self) -> RangeId {
        RANGE
    }
    /// Ungated in the pass list (no gate globals precede 0369EAA6).
    fn gate(&self, _: &EngineGlobals) -> Gate {
        Gate::Run
    }
    /// Mixed: the DistantObjects compute `063CFF00` (gated by `sub_63CE900`) and the
    /// weatherparticle indirect draw `0369F29F` record in the same range.
    fn domain(&self) -> Domain {
        Domain::Unspecified
    }
    fn record(&self, _ctx: &mut JobCtx<'_>) -> Result<()> {
        let mem = ImageMemory::live()?;
        let tls_base = guest_tls();
        let gate = match tls_base {
            Some(t) => Some(inner_gate(
                mem.u32_at(t - tls::THREAD_FLAGS)?,
                mem.u32_at(mem.global(GATE_SECONDARY))?,
                mem.u32_at(mem.global(GATE_PRIMARY))?,
            )),
            None => None,
        };
        match gate {
            Some(true) => {
                note_skip(Owner::Mv05, "deferred-op drain (0369EC2B/0369EC86): no executor natively, ops ran at their call sites (S4 CL-2)");
                let records = distant_records(&mem)?;
                let n = records.iter().filter(|r| r.dispatches()).count();
                if n > 0 {
                    note_skip(Owner::Mv05, "DistantObjects compute 063CFF00 (effect 0CD29000): pipeline and S3 bindings not native; dispatches skipped");
                }
            }
            Some(false) => {}
            None => note_skip(Owner::Mv05, "sub_63CE900 gate needs the title thread flags (guest TLS not set by the job thunk): DistantObjects arm skipped"),
        }
        // The draw-enable bits (`state record[49]` of the bound pass) are S2 PASS state that
        // this lane does not expose yet: the op is built ungated and handed to `submit`,
        // which cannot record it before the pipeline exists anyway.
        if let Some(op) = weather_draw(&mem, u32::MAX)? {
            super::submit(Owner::Mv05, &op, "weatherparticle indirect draw 0369F29F (effect 0D42B030)");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    #[test]
    fn inner_gate_truth_table() {
        assert!(inner_gate(0, 1, 0), "primary cell 0 -> arm runs");
        assert!(!inner_gate(0, 0, 1), "primary cell 1 -> arm skipped");
        assert!(!inner_gate(2, 1, 0), "secondary thread reads BF0BFC0");
        assert!(inner_gate(4, 7, 1));
        assert!(!inner_gate(0x20, 0, 1), "bit 0x20 alone keeps the primary cell");
    }

    #[test]
    fn distant_records_decode() {
        let mut m = FakeMemory::default();
        let list = 0x4000_0000usize;
        let base = 0x4100_0000usize;
        m.put_u64(m.g(DISTANT_OBJECTS_LIST), list as u64).unwrap();
        m.put_u32(list + 4, 3).unwrap();
        m.put_u64(list + 8, base as u64).unwrap();
        for (i, (object, count, b32, b48)) in [(1u64, 5u32, 1u64, 1u64), (1, 0, 1, 1), (1, 5, 0, 1)].into_iter().enumerate() {
            let r = base + 72 * i;
            m.put_u64(r, object).unwrap();
            m.put_u32(r + 56, count).unwrap();
            m.put_u64(r + 32, b32).unwrap();
            m.put_u64(r + 48, b48).unwrap();
        }
        let records = distant_records(&m).unwrap();
        assert_eq!(records.iter().map(DistantRecord::dispatches).collect::<Vec<_>>(), [true, false, false]);
        let empty = FakeMemory::default();
        assert!(distant_records(&empty).unwrap().is_empty());
    }

    #[test]
    fn weather_draw_is_one_indirect_draw_at_offset_zero() {
        let mut m = FakeMemory::default();
        assert_eq!(weather_draw(&m, 0xE000_0000).unwrap(), None, "null args object");
        m.put_u64(m.g(WEATHER_ARGS), 0x5000).unwrap();
        assert_eq!(
            weather_draw(&m, 0xE000_0000).unwrap(),
            Some(GeomOp::DrawIndirect { args: super::super::draw_ops::ArgsRef::Object(0x5000), offset: 0 })
        );
        assert_eq!(weather_draw(&m, 0).unwrap(), None, "draw-enable gate");
    }
}
