//! Arena facade for the low-level target types owned by `sv_vkcore::startup_targets`.
//! `startup_mirror_targets` below keeps resolving `super::` items through these re-exports.
pub(crate) use sv_vkcore::startup_targets::*;
pub(crate) use crate::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};

#[path = "../sched/startup_mirror_targets.rs"]
pub(crate) mod startup_mirror_targets;

// Host-only compatibility paths; the owning modules are mounted outside vkcore.
pub(crate) use crate::startup_regular_targets;
pub(crate) use crate::sched::startup_row180_nested_subsurface;
pub(crate) use crate::startup_display_direct;
pub(crate) use crate::startup_deferred_frame_targets;
pub(crate) use crate::startup_deferred_lighting_targets;
pub(crate) use crate::sched::startup_row189_visibility_attachment;
pub(crate) use crate::sched::startup_row181_river;
pub(crate) use crate::startup_luminance_resources;
pub(crate) use crate::sched::startup_row180_hair_target_bank;
pub(crate) use crate::sched::startup_row180_ph_g1;
