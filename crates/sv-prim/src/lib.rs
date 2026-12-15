//! Native resource primitives and reader choke points.
#![cfg(all(windows, target_arch = "x86_64"))]

mod device_service;
#[cfg(all(test, feature = "fixture-support"))]
mod test_device;
pub mod host_services;
pub mod entity_assets;
pub mod bind_tables;
pub mod native_raster;
#[cfg(feature = "fixture-support")]
pub use device_service::register_fixture_device;

pub mod startup_bindless_heap;
pub mod startup_ctx_inline_buffer;
pub mod startup_default_cells;
pub mod startup_descriptor_heap;
pub mod startup_direct_compute;
pub mod startup_prim_agcdirect;
pub mod startup_prim_bindreaders;
pub mod startup_prim_keyedtarget;
pub mod startup_prim_misc;
pub mod startup_prim_poolviews;
pub mod startup_prim_rawview;
pub mod startup_prim_texfamily;
pub mod startup_prim_textureview;
pub mod startup_prim_typedgrid;
pub mod startup_prim_viewlists;
pub mod startup_rawview_pool;
pub mod startup_streamed_texture;
pub mod startup_storage_views;
pub mod startup_reader_chokes;
pub mod startup_reader_draws;
pub mod startup_lifetime;
pub mod startup_resource_access;
pub mod startup_state_registry;
pub mod startup_toolkit_ops;
pub mod startup_txd_ingress;
pub mod startup_txd_view;
pub mod startup_txd_views;

// Dormant in the arena production graph.
#[cfg(any(test, feature = "fixture-support"))]
pub mod startup_bindblock;
