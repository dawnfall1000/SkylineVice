//! CPU effect decoding, readiness, semantics, parameter layout and registration.
#![cfg(all(windows, target_arch = "x86_64"))]

pub mod startup_cbuffer_registry;
pub mod startup_effect_db;
pub mod startup_effect_host;
pub mod startup_effect_params;
pub mod startup_effect_readiness;
pub mod startup_effect_registry;
pub mod startup_effect_semantics;
pub mod startup_default_tail;
pub mod startup_full_effects;
