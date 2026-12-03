//! Scheduler-owned placement and target modules.

pub(crate) mod archive_services;
pub(crate) mod effect_services;
pub(crate) mod renderer_banks;

#[allow(dead_code)]
#[path = "startup_row252_placement.rs"]
pub(crate) mod row252_placement;

#[path = "startup_row180_nested_subsurface.rs"]
pub(crate) mod startup_row180_nested_subsurface;
#[path = "startup_row180_subsurface_half_target.rs"]
pub(crate) mod startup_row180_subsurface_half_target;
#[path = "startup_row180_scaled_targets.rs"]
pub(crate) mod startup_row180_scaled_targets;
#[allow(dead_code)] // The pass/placement consumers remain guarded.
#[path = "startup_row189_visibility_attachment.rs"]
pub(crate) mod startup_row189_visibility_attachment;
#[path = "startup_row181_terrain_ped.rs"]
pub(crate) mod startup_row181_terrain_ped;
#[path = "startup_row181_river.rs"]
pub(crate) mod startup_row181_river;
#[path = "startup_row180_hair_target_bank.rs"]
pub(crate) mod startup_row180_hair_target_bank;
#[path = "startup_row180_ph_g4.rs"]
pub(crate) mod startup_row180_ph_g4;
#[path = "startup_row180_ph_g1.rs"]
pub(crate) mod startup_row180_ph_g1;
