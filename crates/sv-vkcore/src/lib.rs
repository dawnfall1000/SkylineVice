//! sv-vkcore: native Vulkan device/queue ownership, buffers, uploads, format table,
//! target/attachment primitives, fixed pipeline-state presets and scene mip chains.
//! Depends only on sv-core; no upward edges.
#![cfg(all(windows, target_arch = "x86_64"))]

pub mod pipeline_cache;
pub mod startup_default_clear;
pub mod startup_default_textures;
pub mod startup_fixed_state_presets;
pub mod startup_scene_mips;
pub mod startup_targets;
pub mod startup_vk_map_state_keys;
pub mod vk_buffers;
pub mod vk_debug;
pub mod vk_diag;
pub mod vk_device;
pub mod vk_formats;
pub mod vk_memory;
pub mod vk_targets;
pub mod vk_upload;
pub mod vk_upload_ring;
