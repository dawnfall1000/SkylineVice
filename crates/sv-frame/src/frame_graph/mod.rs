//! Native frame graph executor skeleton (spec S5, wave 1 part C).
//!
//! - `jobs`: the render-job dispatcher keyed by job function VA, the
//!   unowned/stock/refusal policy and the title queue protocol model;
//! - `ctx`: `JobCtx` with trait handles for S1 `declare()`, S3 `BindTables`
//!   and the constant ring;
//! - `ranges`: per-frame command-range recorder with the non-decreasing
//!   assertion;
//! - `frame`: FrameBegin / FrameEnd over `FrameCommands`;
//! - `scope`: title-visible job-scope markers;
//! - `gates`: the gate snapshot over the pass-table cells;
//! - `pass`: the `NativePass` trait (D3).
//!
//! No pass owners are registered here.

pub mod ctx;
pub mod frame;
pub mod gate_tables;
pub mod gates;
pub mod job_table;
pub mod jobs;
pub mod pass;
pub mod ranges;
pub mod scope;

pub use ctx::{
    BindTablesHandle, ConstantRing, DeferredJobOp, JobCtx, JobServices, ResourceDeclare, SegmentSource,
    defer_to_running_job, job_running_on_thread,
};
pub use frame::{FrameEndPlan, FrameGraph, FrameSource, QueueObservation, label_bank};
pub use gates::{EngineGlobals, Gate};
pub use jobs::{
    DispatchStats, JobDispatcher, JobRecord, JobRef, JobRegistry, NativeJob, NoopJob, Outcome, Route,
    native_jobs_enabled,
};
pub use pass::{NativePass, PassId, record_scoped, run_passes};
pub use ranges::{JobKey, OrderViolation, RangeId, RangeRecorder};
pub use scope::{JobScope, ScopeMarkers, TitleMarkers};
