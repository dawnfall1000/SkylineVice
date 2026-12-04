//! Validation harness for sv-shader (x5): reader for local FXDB stage blobs, SPIR-V validation, the CPU
//! reference interpreter and the adapter that binds the harness to x1's lowering API.
pub mod adapter;
pub mod refinterp;
pub mod sga;
pub mod spvcheck;
