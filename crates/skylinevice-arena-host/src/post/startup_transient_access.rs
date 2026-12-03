//! Transient-texture publication access for post/sched/prim consumers.
//!
//! The owner (`startup_transient_transition`, with `row252_placement`) is still
//! mounted under the `startup_output` module tree until the post split moves
//! it. Consumers import from here so only this re-export changes then.
pub(crate) use crate::startup_output::startup_transient_transition::row252_placement;
pub(crate) use crate::startup_output::startup_transient_transition::{
    TransientTexture, TransientViews, acquire_transient_texture, publish_transient_texture,
    retire_transient_texture,
};
