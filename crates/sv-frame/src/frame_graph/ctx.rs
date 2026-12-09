//! Native job context (spec S5 D5): what a job owner or pass records with.
//!
//! No `[fs:0]-0x28` renderer context is built. The context carries the popped
//! job, the gate snapshot, the frame's range recorder and handles to the
//! services owned by other specs, as trait objects so this crate does not
//! depend on their types:
//! - S1 `declare(thread_ctx, lane, key, range, kind)` (S1 section 2.2),
//! - S3 `BindTables` (S3 section 2) and the transient constant ring,
//! - a command-segment source for the selected range (Vulkan in the arena).

use std::any::Any;

use anyhow::{Context as _, Result};
use ash::vk;

use super::gates::EngineGlobals;
use super::jobs::JobRef;
use super::ranges::{JobKey, OrderViolation, RangeId, RangeRecorder};

/// S1 resource-access declaration, title encoding in, decoding on the S1 side
/// (`decode_range(a4, record)`, `decode_access(a5, a2)`).
pub trait ResourceDeclare {
    /// `lane` = a2 (0 graphics, 1 compute), `key` = resource registry key,
    /// `range_word` = a4, `kind_word` = a5.
    fn declare_title(&mut self, lane: u32, key: u64, range_word: u64, kind_word: u32) -> Result<()>;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// S3 bind tables of the job's renderer-context identity.
pub trait BindTablesHandle {
    /// The stock worker resets its context before every job (08BD2200..08BD2368:
    /// dirty mask `|= 0xFFFFFFFFFF`, default raster/depth/colour-mask state ids).
    fn reset_for_job(&mut self);
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// S3 transient constant ring (per-frame bump allocator).
pub trait ConstantRing {
    fn begin_job(&mut self, _job: JobKey) {}
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Opens a command segment for `(range, job)`; the arena backs it with Vulkan.
pub trait SegmentSource<S> {
    fn open_segment(&mut self, range: RangeId, job: JobKey) -> Result<S>;
}

/// Service handles; any may be absent until its spec lands.
#[derive(Default)]
pub struct JobServices<'a> {
    pub declare: Option<&'a mut dyn ResourceDeclare>,
    pub binds: Option<&'a mut dyn BindTablesHandle>,
    pub constants: Option<&'a mut dyn ConstantRing>,
}

pub struct JobCtx<'a, S = vk::CommandBuffer> {
    pub job: JobRef,
    pub key: JobKey,
    pub gates: &'a EngineGlobals,
    ranges: &'a mut RangeRecorder<S>,
    segments: Option<&'a mut dyn SegmentSource<S>>,
    pub services: JobServices<'a>,
    violations: Vec<OrderViolation>,
}

impl<'a, S> JobCtx<'a, S> {
    pub fn new(job: JobRef, key: JobKey, gates: &'a EngineGlobals, ranges: &'a mut RangeRecorder<S>) -> Self {
        Self { job, key, gates, ranges, segments: None, services: JobServices::default(), violations: Vec::new() }
    }

    pub fn with_segments(mut self, source: &'a mut dyn SegmentSource<S>) -> Self {
        self.segments = Some(source);
        self
    }

    pub fn with_services(mut self, services: JobServices<'a>) -> Self {
        self.services = services;
        self
    }

    /// Native `SwitchRetailLegacyCommandRange`: selects the range for this job
    /// and, when a segment source exists, opens a segment in it.
    pub fn select_range(&mut self, range: RangeId) -> Result<()> {
        if let Some(violation) = self.ranges.select(self.key, range) {
            self.violations.push(violation);
        }
        if let Some(source) = self.segments.as_deref_mut() {
            let segment = source.open_segment(range, self.key)?;
            self.ranges.push_segment(segment)?;
        }
        Ok(())
    }

    /// The segment the job records into (after `select_range`).
    pub fn segment(&mut self) -> Option<&mut S> {
        self.ranges.current_segment_mut()
    }

    pub fn current_range(&self) -> Option<RangeId> {
        self.ranges.current().map(|(_, range)| range)
    }

    /// Native `EndRenderPhaseJob` range close.
    pub fn end_job(&mut self) {
        self.ranges.end_job();
    }

    /// Ordering violations first seen by this job (to log).
    pub fn take_violations(&mut self) -> Vec<OrderViolation> {
        std::mem::take(&mut self.violations)
    }

    pub fn declare(&mut self) -> Result<&mut (dyn ResourceDeclare + 'a)> {
        self.services.declare.as_deref_mut().context("S1 declare() is not wired into this job context")
    }

    /// The S3 bind tables, downcast to the concrete owner type.
    pub fn binds<T: 'static>(&mut self) -> Option<&mut T> {
        self.services.binds.as_deref_mut()?.as_any_mut().downcast_mut::<T>()
    }

    /// The S3 constant ring, downcast to the concrete owner type.
    pub fn constants<T: 'static>(&mut self) -> Option<&mut T> {
        self.services.constants.as_deref_mut()?.as_any_mut().downcast_mut::<T>()
    }

    /// Stock per-job context reset, applied to the services that exist.
    pub fn reset_for_job(&mut self) {
        if let Some(binds) = self.services.binds.as_deref_mut() {
            binds.reset_for_job();
        }
        if let Some(constants) = self.services.constants.as_deref_mut() {
            constants.begin_job(self.key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeBinds {
        resets: u32,
    }
    impl BindTablesHandle for FakeBinds {
        fn reset_for_job(&mut self) {
            self.resets += 1;
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    }

    #[derive(Default)]
    struct FakeDeclare(Vec<(u32, u64, u64, u32)>);
    impl ResourceDeclare for FakeDeclare {
        fn declare_title(&mut self, lane: u32, key: u64, range_word: u64, kind_word: u32) -> Result<()> {
            self.0.push((lane, key, range_word, kind_word));
            Ok(())
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    }

    struct Counter(u32);
    impl SegmentSource<u32> for Counter {
        fn open_segment(&mut self, range: RangeId, _job: JobKey) -> Result<u32> {
            self.0 += 1;
            Ok(u32::from(range) * 100 + self.0)
        }
    }

    fn job() -> JobRef {
        JobRef { fn_va: 0x011F5B30, job_type: 15, argument: 0, flags: 1, serial: 0 }
    }

    #[test]
    fn services_are_carried_through_traits() {
        let gates = EngineGlobals::default();
        let mut ranges = RangeRecorder::<u32>::new();
        let mut binds = FakeBinds::default();
        let mut declare = FakeDeclare::default();
        let mut source = Counter(0);
        {
            let services = JobServices { declare: Some(&mut declare), binds: Some(&mut binds), constants: None };
            let mut ctx = JobCtx::new(job(), JobKey { seq: 0, job_type: 15 }, &gates, &mut ranges)
                .with_segments(&mut source)
                .with_services(services);
            ctx.reset_for_job();
            ctx.declare().unwrap().declare_title(0, 7, 0xFFFF_FFFF_FFFF, 0x83).unwrap();
            assert_eq!(ctx.binds::<FakeBinds>().unwrap().resets, 1);
            assert!(ctx.binds::<FakeDeclare>().is_none(), "wrong downcast");
            assert!(ctx.constants::<FakeBinds>().is_none());
            ctx.select_range(135).unwrap();
            assert_eq!(ctx.segment().copied(), Some(13501));
            ctx.end_job();
        }
        assert_eq!(declare.0, [(0, 7, 0xFFFF_FFFF_FFFF, 0x83)]);
        assert_eq!(ranges.stitch().len(), 1);
    }

    #[test]
    fn missing_declare_is_a_named_error() {
        let gates = EngineGlobals::default();
        let mut ranges = RangeRecorder::<u32>::new();
        let mut ctx = JobCtx::new(job(), JobKey { seq: 0, job_type: 15 }, &gates, &mut ranges);
        let error = ctx.declare().err().unwrap().to_string();
        assert!(error.contains("S1 declare()"));
    }
}
