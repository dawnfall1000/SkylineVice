//! sv-stream-bridge: readers of the title's streaming nodes for the native GPU
//! consumers, the startup FXDB composition slot, GDeflate/detile decode assets,
//! surface layout and eager texture uploads. Depends on sv-core, sv-vkcore and
//! skylinevice-native-streaming only.
//!
//! r152: the title's streaming allocator and its AppApr lanes are stock title
//! code. Under them, `ampr_provider` is the native libSceAmpr provider (AMPR
//! window, AMM/APR command buffers, residency, IOCP file reads).
#![cfg(all(windows, target_arch = "x86_64"))]


pub mod ampr_provider;
pub mod startup_archive_stream;
pub mod startup_eager_texture_host;
pub mod startup_full_effect_io;
pub mod startup_stream_nodes;
pub mod startup_surface_layout;
pub mod startup_txd_layout;
pub mod stream_decode;
pub mod stream_upload;
