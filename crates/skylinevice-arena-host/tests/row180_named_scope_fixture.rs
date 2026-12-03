//! Standalone DLL/test root for the named-scope fixture (no arena main wiring).
#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code)]
use sv_frame::startup_frame_commands;
use sv_frame::startup_named_scope_registry;
#[path = "../src/sched/startup_row180_named_scopes.rs"]
mod startup_row180_named_scopes;
