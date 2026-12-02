//! Standalone DLL/test root for the named-scope fixture (no arena main wiring).
#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code)]
#[path = "../src/startup_frame_commands.rs"]
mod startup_frame_commands;
#[path = "../src/startup_named_scope_registry.rs"]
mod startup_named_scope_registry;
#[path = "../src/startup_row180_named_scopes.rs"]
mod startup_row180_named_scopes;
