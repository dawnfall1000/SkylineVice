//! sv-core: fixed CPU resource arena, title-memory reads, guard/log and Win32
//! resolver/page helpers. No local dependencies; no upward edges.
#![cfg(all(windows, target_arch = "x86_64"))]

pub mod dump;
pub mod startup_core_backing;
pub mod startup_core_win32;
pub mod startup_guard_log;
pub mod startup_heap_slab;
pub mod startup_resource_arena;
pub mod startup_symbols;
pub mod startup_title_memory;
pub mod svtrace;
pub mod terrain_conversion;

/// Title page granule (64 KiB) of the fixed resource arena.
pub const PAGE_BYTES: u64 = 0x10000;
