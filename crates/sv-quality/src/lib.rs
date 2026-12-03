//! sv-quality: PC quality-settings model (engine knob table, PS5 admission,
//! apply plan) and the in-game Vulkan overlay. Private library, not mounted by
//! the arena cdylib. `overlay` and the two knob modules sit at one parent so
//! `startup_quality_knobs_overlay`'s `super::overlay` / `super::startup_quality_knobs`
//! paths resolve unchanged.
pub mod overlay;
pub mod live;
pub mod startup_quality_knobs;
pub mod startup_quality_knobs_overlay;
