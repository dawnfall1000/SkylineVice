//! Guest entry point for the observe-TXD relocation classifier (08AE5503).
//!
//! r152: the startup header reads, the alternate streaming worker's scratch
//! scope and the TXD scatter reads run stock on the base; their exports are
//! gone. Only the read-only node classifier remains.
use crate::startup_stream_nodes;

/// # Safety
/// The bridge supplies the current worker-owned node from the relocation call
/// at 08AE5506, before its descriptor set can move to another owner.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_startup_resource_staging(node: *const u8) -> i32 {
    unsafe { startup_stream_nodes::startup_resource_staging(node) }
}
