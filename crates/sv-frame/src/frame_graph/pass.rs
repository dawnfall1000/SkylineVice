//! Pass = native object with a gate and declared engine inputs (spec S5 D3).

use anyhow::Result;

use super::ctx::JobCtx;
use super::gates::{EngineGlobals, Gate};
use super::ranges::RangeId;
use crate::recording_scope::{Domain, Producer, with_child};

/// Stable pass id, e.g. `MV-06` or `PO-20`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct PassId(pub &'static str);

pub trait NativePass: Send + Sync {
    fn id(&self) -> PassId;
    /// Legacy command range (the order key).
    fn range(&self) -> RangeId;
    /// Pure function of the title snapshot.
    fn gate(&self, globals: &EngineGlobals) -> Gate;
    fn record(&self, ctx: &mut JobCtx<'_>) -> Result<()>;
    /// Renderer domain of the pass's operation (recording scope, t_44dcb2dd). The default is a
    /// deliberately unspecified mixed body: producers inside it declare their own narrower scope.
    fn domain(&self) -> Domain {
        Domain::Unspecified
    }
}

/// Record `pass` inside a child recording scope of the running job (same recorder, owner and
/// frame; the pass's declared domain).
pub fn record_scoped(pass: &dyn NativePass, ctx: &mut JobCtx<'_>) -> Result<()> {
    with_child(pass.domain(), Producer::Pass(pass.id().0), || pass.record(ctx))?
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PassRunStats {
    pub recorded: u32,
    pub gated_off: u32,
}

/// Runs a pass list in code order: gate, select the range, record.
pub fn run_passes(passes: &[&dyn NativePass], ctx: &mut JobCtx<'_>) -> Result<PassRunStats> {
    let mut stats = PassRunStats::default();
    for pass in passes {
        if pass.gate(ctx.gates) == Gate::Skip {
            stats.gated_off += 1;
            continue;
        }
        ctx.select_range(pass.range())?;
        record_scoped(*pass, ctx)?;
        stats.recorded += 1;
    }
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_graph::{JobKey, JobRef, RangeRecorder};

    struct Fixed(&'static str, RangeId, Gate);
    impl NativePass for Fixed {
        fn id(&self) -> PassId {
            PassId(self.0)
        }
        fn range(&self) -> RangeId {
            self.1
        }
        fn gate(&self, _: &EngineGlobals) -> Gate {
            self.2
        }
        fn record(&self, _: &mut JobCtx<'_>) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn passes_gate_then_select_range() {
        let gates = EngineGlobals::default();
        let mut ranges = RangeRecorder::new();
        let job = JobRef { fn_va: 0x0369E590, job_type: 1, argument: 0, flags: 1, serial: 0 };
        let a = Fixed("MV-01", 62, Gate::Run);
        let b = Fixed("MV-12", 75, Gate::Skip);
        let c = Fixed("MV-17", 83, Gate::Run);
        let stats = {
            let mut ctx = JobCtx::new(job, JobKey { seq: 0, job_type: 1 }, &gates, &mut ranges);
            let stats = run_passes(&[&a, &b, &c], &mut ctx).unwrap();
            ctx.end_job();
            stats
        };
        assert_eq!(stats, PassRunStats { recorded: 2, gated_off: 1 });
        assert_eq!(ranges.touched().collect::<Vec<_>>(), [62, 83]);
    }
}
