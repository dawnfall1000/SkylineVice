//! Row-179 common vertex layout consumed by post-effect warmups.
//!
//! The layout is published by the row-179 scheduler recipe owner. Post reads it
//! through a lookup the arena registers at startup, so post does not import the
//! scheduler. The lookup locks only the recipe owner and is called with no post
//! or frame lock held.

use anyhow::{Context, Result};
use ash::vk;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
#[allow(dead_code)] // The pass selects the Vulkan binding when it is recorded.
pub(crate) struct Row179VertexLayout {
    pub(crate) stride: u32,
    pub(crate) format: vk::Format,
}

static LOOKUP: OnceLock<fn(usize) -> Result<Row179VertexLayout>> = OnceLock::new();

pub(crate) fn register(lookup: fn(usize) -> Result<Row179VertexLayout>) {
    LOOKUP.get_or_init(|| lookup);
}

pub(crate) fn common_vertex_layout(image: usize) -> Result<Row179VertexLayout> {
    let lookup = *LOOKUP
        .get()
        .context("missing row-179 common vertex layout lookup")?;
    lookup(image)
}
