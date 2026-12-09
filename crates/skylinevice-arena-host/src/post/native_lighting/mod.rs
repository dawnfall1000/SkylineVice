//! Stub provided by wave 2-B1 for the B3 lighting (S6b T2) pass module; the owning worker replaces this body.
//! Contract: export the module's native passes; ids are S5 pass-list ids (MV-xx / PO-xx).

use std::sync::Arc;

use sv_frame::frame_graph::NativePass;

pub fn native_passes() -> Vec<Arc<dyn NativePass>> {
    Vec::new()
}
