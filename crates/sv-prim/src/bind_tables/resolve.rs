//! S3 §2.3: draw/dispatch-time resolution of one pass slot from a [`SlotEntry`].
//!
//! The rule order is the one `startup_reader_draws::classify_slot` applied to the title
//! context words, now over the native entry:
//!
//! 1. table B: the mounted-TXD sample hook (`host_services::take_txd_sample`);
//! 2. tables A / F: a nonzero pending-len cell makes the slot word a CPU constant source
//!    (`SlotView::Cpu`); a zero word with a pending length stays the error
//!    "pending constants without a source" (kept verbatim);
//! 3. a nonzero word is offered to the registered owner resolvers (`SLOT_RESOLVERS`);
//! 4. by `Bound`: `Null` → `Null` (table F: the stock global default address, `0008EB28`);
//!    `Record` / `NativeToken` → the identity resolver (`reader_chokes::resolve_binding`);
//!    `Inline` → the CPU snapshot (`ctx_inline_buffer::bind_cpu`); `Transient` → its slice.

use anyhow::Result;

use super::table::{Bound, SlotEntry, TransientConst, table_has_pending};
use crate::startup_ctx_inline_buffer::InlineBuffer;
use crate::startup_reader_chokes::{ImageRole, NativeBinding};
use crate::startup_reader_draws::{SlotKey, SlotView, Table};

/// Owner tag of bindings served from a transient ring slice.
pub const TRANSIENT_OWNER: &str = "bind-tables.transient";

#[derive(Clone)]
pub enum Resolution {
    Null,
    /// Null class-3 slot: the stock binds the global default address (`0008EB28`).
    DefaultAddress,
    Native(NativeBinding),
    Cpu { ptr: usize, len: usize },
    /// A title record no native owner claims (stock console view).
    Stock,
    Unresolved(String),
}

impl std::fmt::Debug for Resolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Resolution::Null => write!(f, "Null"),
            Resolution::DefaultAddress => write!(f, "DefaultAddress"),
            Resolution::Native(NativeBinding::Image { owner, .. }) => write!(f, "Native(image {owner})"),
            Resolution::Native(NativeBinding::Buffer { owner, offset, range, .. }) => write!(f, "Native(buffer {owner} +{offset:#x}..{range:#x})"),
            Resolution::Cpu { ptr, len } => write!(f, "Cpu({ptr:#x}, {len})"),
            Resolution::Stock => write!(f, "Stock"),
            Resolution::Unresolved(w) => write!(f, "Unresolved({w})"),
        }
    }
}

/// The owners a resolution consults. Production: `startup_reader_draws`' reader resolver;
/// tests: fakes.
pub trait SlotResolver {
    /// Table-B hook for title words (mounted TXD sample of the ordered UI).
    fn sampled_hook(&self, _key: SlotKey, _word: usize) -> Result<Option<NativeBinding>> {
        Ok(None)
    }
    /// Registered owner resolvers (`register_slot_resolver`); `word != 0`.
    fn owner_view(&self, key: SlotKey, word: usize) -> Option<SlotView>;
    /// Identity resolver of a record / token (`reader_chokes::resolve_binding`).
    fn record(&self, key: SlotKey, record: usize) -> Result<Option<NativeBinding>>;
    /// CPU inline buffer snapshot (`ctx_inline_buffer::bind_cpu`).
    fn inline(&self, key: SlotKey, buffer: &InlineBuffer) -> Result<Option<NativeBinding>>;
}

/// The binding of a transient slice (storage/uniform buffer, or texel view format for CN-G).
pub fn transient_binding(t: &TransientConst) -> NativeBinding {
    let slice = t.slice.buffer_slice();
    NativeBinding::Buffer {
        owner: TRANSIENT_OWNER,
        buffer: slice.buffer,
        offset: slice.offset,
        range: slice.range,
        element_stride: None,
        shader_offset: 0,
        format: t.view.and_then(|v| v.format),
        lease: slice.lease,
    }
}

fn from_view(view: SlotView) -> Resolution {
    match view {
        SlotView::Null => Resolution::Null,
        SlotView::Native(b) => Resolution::Native(b),
        SlotView::Cpu { ptr, len } => Resolution::Cpu { ptr, len },
    }
}

fn from_result(r: Result<Option<NativeBinding>>, none: Resolution) -> Resolution {
    match r {
        Ok(Some(b)) => Resolution::Native(b),
        Ok(None) => none,
        Err(e) => Resolution::Unresolved(format!("{e:#}")),
    }
}

/// Resolve one key. `entry == None` = the key's slot is outside the native table.
pub fn resolve(r: &dyn SlotResolver, key: SlotKey, entry: Option<&SlotEntry>) -> Resolution {
    let Some(entry) = entry else {
        return Resolution::Unresolved(format!("{key:?}: slot outside the native bind table"));
    };
    // An owned CPU copy (t_47b44aa2 finding 1) is its own source: no title word.
    if let Bound::OwnedCpu { bytes, len } = &entry.bound {
        return Resolution::Cpu { ptr: bytes.as_ptr() as usize, len: usize::from(*len) };
    }
    // Geometry selection precedes ordinary descriptor resolution. In
    // particular, a table-B fallback must never serve the zero guest word.
    if let Bound::GeometryStorage { .. } = &entry.bound {
        return Resolution::Unresolved(format!("{key:?}: {:?} needs a pass-selected span", entry.bound));
    }
    // A and B share the class-zero table. Never offer a native buffer
    // to the sampled-image hook, even when it would accept a zero word.
    if matches!(&entry.bound, Bound::NativeBuffer(_)) && key.table != Table::A {
        return Resolution::Unresolved(format!("{key:?}: native buffer requires table A"));
    }
    // Class-1 storage ranges are V#s of pass table C only (`ctx+0x39C0`, 16-byte entries).
    if matches!(&entry.bound, Bound::NativeStorage(_)) && key.table != Table::C {
        return Resolution::Unresolved(format!("{key:?}: native storage range requires table C (class 1)"));
    }
    let native_image = matches!(&entry.bound, Bound::NativeSampledImage(_));
    if native_image && key.table != Table::B {
        return Resolution::Unresolved(format!("{key:?}: native sampled image requires table B"));
    }
    let word = entry.bound.word();
    // Deferred scene targets have no title word. A zero-word TXD hook must
    // neither replace the current generation nor hide a retired owner.
    if key.table == Table::B && !native_image {
        match r.sampled_hook(key, word) {
            Ok(Some(b)) => return Resolution::Native(b),
            Ok(None) => (),
            Err(e) => return Resolution::Unresolved(format!("{e:#}")),
        }
    }
    if table_has_pending(key.table) && entry.pending != 0 {
        return if word == 0 {
            Resolution::Unresolved("pending constants without a source".into())
        } else {
            Resolution::Cpu { ptr: word, len: usize::from(entry.pending) }
        };
    }
    if word != 0 {
        if let Some(view) = r.owner_view(key, word) {
            return from_view(view);
        }
    }
    match &entry.bound {
        Bound::GeometryStorage { .. } => unreachable!("checked before sampled hooks"),
        Bound::Null if key.table == Table::F => Resolution::DefaultAddress,
        Bound::Null => Resolution::Null,
        Bound::Record(p) | Bound::NativeToken(p) => from_result(r.record(key, p.get()), Resolution::Stock),
        Bound::Inline(buffer) => from_result(
            r.inline(key, buffer),
            Resolution::Unresolved(format!("{key:?}: inline CPU buffer {buffer:?} not served")),
        ),
        Bound::PendingCpu { ptr, len } => {
            if *ptr == 0 {
                Resolution::Unresolved("pending constants without a source".into())
            } else {
                Resolution::Cpu { ptr: *ptr, len: usize::from(*len) }
            }
        }
        Bound::OwnedCpu { bytes, len } => Resolution::Cpu { ptr: bytes.as_ptr() as usize, len: usize::from(*len) },
        Bound::Transient(t) => Resolution::Native(transient_binding(t)),
        Bound::NativeBuffer(current) => match current() {
            Ok(binding @ NativeBinding::Buffer { .. }) => Resolution::Native(binding),
            Ok(NativeBinding::Image { .. }) => Resolution::Unresolved(format!("{key:?}: native buffer owner returned an image")),
            Err(e) => Resolution::Unresolved(format!("{key:?}: {e:#}")),
        },
        Bound::NativeStorage(storage) => Resolution::Native(storage.binding()),
        Bound::NativeSampledImage(current) => match current() {
            Ok(binding @ NativeBinding::Image { role: ImageRole::Sampled, .. }) => Resolution::Native(binding),
            Ok(NativeBinding::Image { .. }) => Resolution::Unresolved(format!("{key:?}: native sampled image owner returned an attachment")),
            Ok(NativeBinding::Buffer { .. }) => Resolution::Unresolved(format!("{key:?}: native sampled image owner returned a buffer")),
            Err(e) => Resolution::Unresolved(format!("{key:?}: {e:#}")),
        },
    }
}
