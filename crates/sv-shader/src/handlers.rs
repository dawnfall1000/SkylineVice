//! Instruction handler trait and the ordered handler list (first claimant wins).
//!
//! Integration point for the sibling modules (r31 x2..x5): each adds `pub mod <module>;` to `lib.rs` and its
//! `HANDLER` to `HANDLERS` at the position given in the comments below. Keep `cf` first and `base_alu` last.
use crate::ctx::Ctx;
use crate::decode::{Inst, Program};
use anyhow::Result;

pub trait InstLower: Sync {
    fn name(&self) -> &'static str;
    /// Pure and cheap: whether this handler lowers `i` (also used for coverage reports without emission).
    /// Stage-dependent refusals belong in `prepare`/`lower` (`cx.unsupported`).
    fn claims(&self, i: &Inst) -> bool;
    /// After the entry state (lane id, EXEC, user SGPRs, compute ids) and before the body, in the entry block:
    /// declare descriptors / IO / LDS, initialise system VGPRs/SGPRs (VS vertex id, PS barycentrics, ...) and call
    /// `cx.require_workgroup_wave(why)` when the program needs exact Wave64 lane semantics. With `WaveModel::Auto`
    /// the driver runs every `prepare` once on a throwaway probe context to resolve the model, then again for real,
    /// so `prepare` must be deterministic.
    fn prepare(&self, _cx: &mut Ctx<'_>, _prog: &Program) -> Result<()> {
        Ok(())
    }
    fn lower(&self, cx: &mut Ctx<'_>, idx: usize, i: &Inst) -> Result<()>;
    /// Emitted before every `OpReturn` (s_endpgm): e.g. pixel discard of lanes that did not export.
    fn at_end(&self, _cx: &mut Ctx<'_>) -> Result<()> {
        Ok(())
    }
    /// After the body, before assembly: declarations only (no body code), e.g. execution modes.
    fn finish(&self, _cx: &mut Ctx<'_>) -> Result<()> {
        Ok(())
    }
}

pub static HANDLERS: &[&dyn InstLower] = &[
    &crate::cf::HANDLER,
    // x4: &crate::wave::HANDLER, &crate::io::HANDLER,
    // x3: &crate::mem::HANDLER,
    // x2: &crate::alu::HANDLER,
    &crate::base_alu::HANDLER,
];

/// First handler claiming `i`.
pub fn claimant(i: &Inst) -> Option<&'static dyn InstLower> {
    HANDLERS.iter().copied().find(|h| h.claims(i))
}
