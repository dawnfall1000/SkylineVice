//! sv-stream-bridge: archive/APR streaming transactions, header and texture I/O,
//! streaming memory and scratch, GDeflate/detile decode assets, surface layout and
//! eager texture uploads. Depends on sv-core, sv-vkcore and skylinevice-native-streaming only.
#![cfg(all(windows, target_arch = "x86_64"))]


pub mod engine_streaming;
pub mod startup_apr_bank;
pub mod startup_archive_stream;
pub mod startup_eager_texture_host;
pub mod startup_full_effect_io;
pub mod startup_header_reads;
pub mod startup_payload_reads;
pub mod startup_stream_scratch;
pub mod startup_surface_layout;
pub mod startup_texture_io;
pub mod startup_txd_layout;
pub mod stream_decode;
pub mod stream_upload;
pub mod streaming_memory;
