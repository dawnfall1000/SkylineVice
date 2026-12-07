//! Native frame recording, synchronization and render-pass bookkeeping.
#![cfg(all(windows, target_arch = "x86_64"))]

pub mod frame_primary;
pub mod output_receipt;
pub mod renderer_context;
pub mod startup_archive_facts;
pub mod startup_callback_render;
pub mod startup_clear;
pub mod startup_cmd_recorders;
pub mod startup_frame_capture;
pub mod startup_frame_commands;
mod startup_recording_labels;
pub mod startup_frame_completion;
pub mod startup_frame_end_timing;
pub mod startup_frame_pacing;
pub mod startup_frame_projection;
pub mod startup_frame_record_buffer;
pub mod startup_frame_ring_lock;
pub mod startup_frame_work;
pub mod startup_lane_tickets;
pub mod startup_acb_stream;
pub mod startup_sync_contexts;
pub mod startup_sync_owner;
pub mod startup_mode2_structured_bank;
pub mod startup_mode_two_uniforms;
pub mod startup_named_scope_registry;
#[path = "startup_output/startup_nested_display_buffers.rs"]
pub mod startup_nested_display_buffers;
#[path = "startup_output/startup_nested_display_grid_buffers.rs"]
pub mod startup_nested_display_grid_buffers;
pub mod startup_regular_blit_state;
pub mod startup_regular_pass;
pub mod startup_regular_targets;
pub mod startup_scene_registry;
pub mod startup_scene_retire;
pub mod startup_unlit_boxes;
pub mod startup_witness_trace;

pub use frame_primary::PrimarySubmission;
pub use renderer_context::Viewport;
pub use startup_frame_commands::{FrameCommands, FrameGeneration, GenerationStatus, RecordingFrame};
pub mod worker_recording;
pub mod startup_regular_context_constants;
pub mod startup_regular_decoration_mode;
pub mod startup_standard_rdp;
pub mod startup_regular_finish;
pub mod worker_defaults;
