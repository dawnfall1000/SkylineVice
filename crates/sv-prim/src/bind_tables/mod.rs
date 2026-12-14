//! S3 (native-renderer-spec): native per-context bind tables, the constant frame ring with
//! opaque tokens, the mapped transient vertex streams, and the resolution the reader chokes
//! re-base onto. Library code: no title hook is installed here (the entry points are wired
//! when S5's dispatcher lands); the existing installers keep their behaviour.
//!
//! * [`table`]: `BindTables { gfx, compute }`, `Domain`, slot classes C0/C12/C3, the F1 idiom.
//! * [`resolve`]: §2.3 resolution of a pass slot (what `classify_slot` did over title words).
//! * [`ring`]: frame-owned persistently mapped upload ring (alignment, fence retirement).
//! * [`constants`]: CN-A publish / tokens, CN-G typed views, CN-C scalars, CN-D rows, CN-F.
//! * [`vertex`]: CN-B `000FC310` transient vertex streams.
//! * [`entries`]: BN-A / BN-A2 / BN-C / BN-D / BN-E operations.
//! * [`context`]: context identity (S5 trait) and the transitional per-thread registry.

pub mod constants;
pub mod context;
pub mod entries;
pub mod resolve;
pub mod ring;
pub mod table;
pub mod vertex;

pub use constants::{ConstToken, FrameRows, SlotRefFinal, finalize_slot_ref, publish_transient, publish_typed_view, retain_slot_token};
pub use context::{ContextKey, NativeRendererContext};
pub use resolve::{Resolution, SlotResolver, resolve};
pub use ring::{FrameRing, RingLimits, RingSlice, SharedRing, VkRingMemory};
pub use table::{BindTables, Bound, Domain, NativeStorage, Route, SlotClass, SlotEntry, Snapshot, StorageAccess};
pub use vertex::{VertexReservation, VertexStreams};

#[cfg(test)]
mod tests;
