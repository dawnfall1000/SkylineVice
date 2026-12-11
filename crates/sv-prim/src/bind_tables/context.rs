//! Renderer-context identity and the per-thread registry of [`BindTables`].
//!
//! S5 owns the native job/thread context (`JobCtx`): it implements [`NativeRendererContext`]
//! and embeds its own `BindTables`; the bind/constant entries take `&mut BindTables` from it.
//! Until S5's dispatcher lands, the adapters that still receive a title context address
//! (`bind_graphics_storage`, `classify_slot`) key a thread-local registry by
//! [`ContextKey::title`]. A registered context becomes the slot source of `classify_slot` only
//! when marked authoritative (by S5 once every bind of that context is native); until then
//! the reader keeps reading the title context words through the transitional adapter.

use std::cell::RefCell;
use std::collections::HashMap;
use std::num::NonZeroU64;

use super::table::{BindTables, SlotEntry};
use crate::startup_reader_draws::SlotKey;

/// Identity of one renderer context (thread/job context). Native ids come from S5's
/// thread-id allocator; title addresses are tagged with bit 63 so the two never collide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContextKey(NonZeroU64);

const TITLE_TAG: u64 = 1 << 63;

impl ContextKey {
    pub const fn new(raw: NonZeroU64) -> Self {
        ContextKey(raw)
    }

    /// A native context id (`1..2^63`).
    pub fn native(id: u64) -> Option<Self> {
        (id & TITLE_TAG == 0).then_some(())?;
        NonZeroU64::new(id).map(ContextKey)
    }

    /// Transitional: the identity of a title renderer context address.
    pub fn title(ctx: usize) -> Option<Self> {
        (ctx != 0).then(|| ContextKey(NonZeroU64::new(ctx as u64 | TITLE_TAG).expect("tagged")))
    }

    pub fn raw(self) -> u64 {
        self.0.get()
    }

    pub fn is_title(self) -> bool {
        self.0.get() & TITLE_TAG != 0
    }
}

/// What S5's job context provides to the bind and constant entries.
pub trait NativeRendererContext {
    fn context_key(&self) -> ContextKey;
    fn bind_tables(&mut self) -> &mut BindTables;
}

struct Registered {
    tables: BindTables,
    authoritative: bool,
}

thread_local! {
    static CONTEXTS: RefCell<HashMap<ContextKey, Registered>> = RefCell::new(HashMap::new());
}

/// Run `f` on the context's tables, creating them (`companion` = compute domain) on first use.
/// `f` must not re-enter the registry.
pub fn with_tables<R>(key: ContextKey, companion: bool, f: impl FnOnce(&mut BindTables) -> R) -> R {
    CONTEXTS.with_borrow_mut(|all| {
        let r = all.entry(key).or_insert_with(|| Registered { tables: BindTables::new(companion), authoritative: false });
        f(&mut r.tables)
    })
}

/// Run `f` on an already registered context.
pub fn with_existing<R>(key: ContextKey, f: impl FnOnce(&mut BindTables) -> R) -> Option<R> {
    CONTEXTS.with_borrow_mut(|all| all.get_mut(&key).map(|r| f(&mut r.tables)))
}

/// S5: the context's binds are all native; readers take its slots from the tables.
pub fn set_authoritative(key: ContextKey, authoritative: bool) {
    CONTEXTS.with_borrow_mut(|all| {
        if let Some(r) = all.get_mut(&key) {
            r.authoritative = authoritative;
        }
    })
}

/// The entry a reader uses when the context is authoritative: `None` = not authoritative
/// (read the title context); `Some(None)` = slot outside the native table.
pub fn authoritative_entry(key: ContextKey, slot: SlotKey, compute: bool) -> Option<Option<SlotEntry>> {
    CONTEXTS.with_borrow(|all| {
        let r = all.get(&key).filter(|r| r.authoritative)?;
        Some(r.tables.domain(compute).and_then(|d| d.entry(slot)))
    })
}

/// The context retired (thread exit / title context teardown).
pub fn retire(key: ContextKey) {
    CONTEXTS.with_borrow_mut(|all| {
        all.remove(&key);
    })
}
