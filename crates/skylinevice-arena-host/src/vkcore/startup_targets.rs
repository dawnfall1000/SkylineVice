//! Arena facade for the low-level target types owned by `sv_vkcore::startup_targets`.
//! Children below keep resolving `super::` items through these re-exports.
pub(crate) use sv_vkcore::startup_targets::*;
pub(crate) use crate::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};

#[path = "../frame/startup_regular_targets.rs"]
pub(crate) mod startup_regular_targets;

#[path = "startup_mirror_targets.rs"]
pub(crate) mod startup_mirror_targets;
#[path = "../sched/startup_row180_nested_subsurface.rs"]
pub(crate) mod startup_row180_nested_subsurface;
#[path = "../sched/startup_row180_subsurface_half_target.rs"]
pub(crate) mod startup_row180_subsurface_half_target;
#[allow(dead_code)] // Bound by the row 179 native startup and render cuts.
#[path = "../post/startup_taa_resources.rs"]
pub(crate) mod startup_taa_resources;
#[path = "../post/startup_taa_transient_pair.rs"]
mod startup_taa_transient_pair;
#[path = "../post/startup_display_direct.rs"]
pub(crate) mod startup_display_direct;
#[path = "../post/startup_display_context.rs"]
pub(crate) mod startup_display_context;
#[path = "../post/startup_deferred_frame_targets.rs"]
pub(crate) mod startup_deferred_frame_targets;
#[path = "../post/startup_deferred_lighting_targets.rs"]
pub(crate) mod startup_deferred_lighting_targets;
#[path = "../sched/startup_row180_scaled_targets.rs"]
pub(crate) mod startup_row180_scaled_targets;
#[allow(dead_code)] // The pass/placement consumers remain guarded.
#[path = "../sched/startup_row189_visibility_attachment.rs"]
pub(crate) mod startup_row189_visibility_attachment;
#[path = "../sched/startup_row181_terrain_ped.rs"]
pub(crate) mod startup_row181_terrain_ped;
#[path = "../sched/startup_row181_river.rs"]
pub(crate) mod startup_row181_river;
#[path = "../post/startup_luminance_pyramid.rs"]
pub(crate) mod startup_luminance_pyramid;
#[path = "../post/startup_freeze_frame.rs"]
mod startup_freeze_frame;


#[allow(dead_code)] // Individual consumers are attached at their engine producers.
#[path = "../post/startup_luminance_resources.rs"]
pub(crate) mod startup_luminance_resources;

#[allow(dead_code)] // Typed bindings are consumed by the corresponding frame producers.
#[path = "../post/startup_display_direct_suffix.rs"]
pub(crate) mod startup_display_direct_suffix;
#[path = "../sched/startup_row180_hair_target_bank.rs"]
pub(crate) mod startup_row180_hair_target_bank;
#[path = "../sched/startup_row180_ph_g4.rs"]
pub(crate) mod startup_row180_ph_g4;
#[path = "../sched/startup_row180_ph_g1.rs"]
pub(crate) mod startup_row180_ph_g1;
