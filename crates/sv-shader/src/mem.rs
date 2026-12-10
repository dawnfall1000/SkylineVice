//! Memory and resource instructions of the general RDNA2 transformer (r31 x3).
//!
//! * [`model`]: strict decode and semantic model of SMEM / MUBUF / MTBUF / MIMG / DS / FLAT-GLOBAL-SCRATCH.
//! * [`lower`]: the lowering of those instructions, generic over an [`lower::Emit`] backend (the x1 `Ctx`
//!   adapter implements it), driven by the resource sites of [`crate::reflect::Reflection`].
//!
//! Descriptor identity and Vulkan/engine mapping live in [`crate::reflect`].

pub mod lower;
pub(crate) mod bindless;
pub(crate) mod arm_grad;
pub mod model;
mod spirv;

pub use model::*;
pub use spirv::HANDLER;
