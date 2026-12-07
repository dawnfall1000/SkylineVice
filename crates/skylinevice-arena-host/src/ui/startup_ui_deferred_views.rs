//! Native-only F08/F18 list ownership at the retail *unlink* boundary.
//! Physical rows, CPU wrappers and stock/mixed enrollments belong to the stock
//! planner. A producer must never call `publish_native_only` for those rows.

use crate::startup_prim_viewlists::{
    self as views, ResidentView, ViewError, ViewKey, ViewLane, ViewRecord,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

const SHIFT: usize = 0x10000;
static F08: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("UiShaderFuseF08Anchor1") as u32);
static F18: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("UiShaderFuseF18Anchor2") as u32);
static F08_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiDeferredViewsF08Return"));
static F18_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("UiDeferredViewsF18Return"));

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Identity {
    image: usize,
    lane: ViewLane,
    wrapper: usize,
}

struct Entry {
    planner_slot: u8,
    key: ViewKey,
    unlinked: bool,
}

static NATIVE: Mutex<BTreeMap<Identity, Entry>> = Mutex::new(BTreeMap::new());

fn identity(image: usize, lane: ViewLane, wrapper: usize) -> Result<Identity, ViewError> {
    if image == 0 || wrapper == 0 || !matches!(lane, ViewLane::List08 | ViewLane::List18) {
        return Err(ViewError::Invalid);
    }
    Ok(Identity {
        image,
        lane,
        wrapper,
    })
}

/// The producer must prove exclusive native enrollment for this wrapper and
/// lane (no guest list node), the actual tag-2 planner slot, and serialization
/// with guest teardown. For F08 only the auxiliary list is ours: the parent
/// still requires its original valid physical F00 row. For F18 the wrapper
/// has one immutable backing/slot for this lifetime. Retaining a recipe does
/// not initialize the guest backing, metadata, or console fields.
///
/// This is the pending/ready publication API, not a drain or a late-build API.
/// Call before releasing the stock CPU shell to its readers. Recipes must not
/// reenter this module; the row-252 owner invokes them outside its own lock.
pub(crate) fn publish_native_only(
    wrapper: usize,
    planner_slot: u8,
    record: ViewRecord,
) -> Result<(), ViewError> {
    let id = identity(record.key.owner.image, record.lane, wrapper)?;
    let mut native = NATIVE.lock().map_err(|_| ViewError::Registry)?;
    if native.contains_key(&id)
        || native
            .iter()
            .any(|(other, entry)| other.lane == id.lane && entry.key == record.key)
    {
        return Err(ViewError::Duplicate);
    }
    let key = record.key;
    views::publish(record)?;
    native.insert(
        id,
        Entry {
            planner_slot,
            key,
            unlinked: false,
        },
    );
    Ok(())
}

/// Only an already-lowered consumer may resolve this tuple. It must keep the
/// returned Arc through GPU last use. No guest descriptor address is returned.
pub(crate) fn resolve_native(
    lane: ViewLane,
    wrapper: usize,
    planner_slot: u8,
    key: ViewKey,
) -> Result<Arc<ResidentView>, ViewError> {
    let id = identity(key.owner.image, lane, wrapper)?;
    let native = NATIVE.lock().map_err(|_| ViewError::Registry)?;
    let entry = native.get(&id).ok_or(ViewError::Missing)?;
    if entry.key != key || entry.planner_slot != planner_slot || entry.unlinked {
        return Err(ViewError::StaleOwner);
    }
    views::resolve(lane, key)
}

/// Release the unlink tombstone after guest unlink callers are quiescent and
/// before recycling the wrapper address. The producer still owns `views::retire`
/// for its generation and retirement of the backing after its aliases.
pub(crate) fn forget_unlinked(
    lane: ViewLane,
    wrapper: usize,
    key: ViewKey,
) -> Result<(), ViewError> {
    let id = identity(key.owner.image, lane, wrapper)?;
    let mut native = NATIVE.lock().map_err(|_| ViewError::Registry)?;
    let entry = native.get(&id).ok_or(ViewError::Missing)?;
    if entry.key != key || !entry.unlinked {
        return Err(ViewError::StaleOwner);
    }
    native.remove(&id);
    Ok(())
}

/// 0: exact stock replay; 1: native unlink (stock caller discards RAX);
/// 2: known native wrapper at an unproved caller/slot or busy drain. Never
/// reenter a console list with a claimed native-only wrapper in those cases.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_unlink_ui_deferred_view(
    image: usize,
    wrapper: usize,
    planner_slot: u32,
    entry_va: u32,
    return_word: usize,
) -> u32 {
    let (lane, continuation) = match entry_va {
        candidate if candidate == *F08 => (ViewLane::List08, *F08_RETURN),
        candidate if candidate == *F18 => (ViewLane::List18, *F18_RETURN),
        _ => return 2,
    };
    let Ok(id) = identity(image, lane, wrapper) else {
        return 0;
    };
    let Ok(mut native) = NATIVE.lock() else {
        return 2;
    };
    let Some(entry) = native.get_mut(&id) else {
        drop(native);
        // w2b (08531875 / 08531907 / 084E54E4 / 084E554A): every caller of the
        // F08/F18 unlink is a destroy of this record (`08531810` view-set
        // release, scene/post-fx target retirement, shutdown). A view the
        // row-252 drain built for a stock-queued record is keyed by that
        // record address; drop the lookup before stock frees and reuses the
        // address. In-flight recordings keep their resource/handle leases
        // (see `remove_placed_view`). The stock unlink still runs.
        return match crate::sched::row252_placement::retire_placed_view(image, wrapper) {
            Ok(_) => 0,
            Err(_) => 2,
        };
    };
    if image.checked_add(SHIFT + continuation) != Some(return_word)
        || u32::from(entry.planner_slot) != planner_slot
    {
        return 2;
    }
    if !entry.unlinked {
        if views::unpublish(lane, entry.key).is_err() {
            return 2;
        }
        entry.unlinked = true;
    }
    1
}

/// Global device shutdown only, after guest callers are quiescent; the row-252
/// owner then drops the actual views. A planner redrain is not shutdown.
pub(crate) fn retire_device() -> bool {
    let mut native = NATIVE.lock().unwrap_or_else(|e| e.into_inner());
    let had_entries = !native.is_empty();
    native.clear();
    had_entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_prim_viewlists::{OwnerKey, ViewBinding, ViewInput};
    use ash::vk;

    #[test]
    fn exclusive_unlinks_are_owner_slot_return_and_generation_qualified() {
        let image = 0x800000;
        let wrapper = 0xf000;
        for (lane, site, ret) in [
            (ViewLane::List08, *F08, *F08_RETURN),
            (ViewLane::List18, *F18, *F18_RETURN),
        ] {
            let key = ViewKey {
                owner: OwnerKey {
                    image,
                    cell: u64::from(site),
                    generation: 1,
                },
                slot: 51,
            };
            let record = || ViewRecord {
                lane,
                key,
                input: ViewInput::Deferred(Arc::new(|| Err(ViewError::NotReady))),
            };
            let call = |view, slot, word| {
                skylinevice_unlink_ui_deferred_view(image, view, slot, site, image + SHIFT + word)
            };
            assert_eq!(call(wrapper, 3, ret), 0);
            publish_native_only(wrapper, 3, record()).unwrap();
            assert_eq!(
                publish_native_only(wrapper, 3, record()),
                Err(ViewError::Duplicate)
            );
            assert_eq!(call(wrapper + 8, 3, ret), 0);
            assert_eq!(call(wrapper, 3, ret + 1), 2);
            assert_eq!(call(wrapper, 259, ret), 2);
            assert!(matches!(
                resolve_native(lane, wrapper, 3, key),
                Err(ViewError::NotReady)
            ));
            assert!(matches!(
                resolve_native(lane, wrapper, 4, key),
                Err(ViewError::StaleOwner)
            ));
            assert_eq!(
                forget_unlinked(lane, wrapper, key),
                Err(ViewError::StaleOwner)
            );
            assert_eq!(call(wrapper, 3, ret), 1);
            assert_eq!(call(wrapper, 3, ret), 1);
            assert!(matches!(views::resolve(lane, key), Err(ViewError::Missing)));
            assert!(matches!(
                resolve_native(lane, wrapper, 3, key),
                Err(ViewError::StaleOwner)
            ));
            forget_unlinked(lane, wrapper, key).unwrap();
            views::retire(key.owner).unwrap();
            assert_eq!(call(wrapper, 3, ret), 0);
            assert_eq!(
                publish_native_only(wrapper, 3, record()),
                Err(ViewError::StaleOwner)
            );
        }
    }

    // Called with a real Vulkan view from the RTX fixture; the image view and
    // backing are represented by a lease owned by the test scope.
    pub(crate) fn retained_view<T: std::any::Any + Send + Sync>(
        view: vk::ImageView,
        lease: Arc<T>,
    ) {
        let image = 0x876000;
        let wrapper = 0xf088;
        let key = ViewKey {
            owner: OwnerKey {
                image,
                cell: 0xf088,
                generation: 1,
            },
            slot: 7,
        };
        let weak = Arc::downgrade(&lease);
        publish_native_only(
            wrapper,
            2,
            ViewRecord {
                lane: ViewLane::List18,
                key,
                input: ViewInput::Ready(ResidentView {
                    binding: ViewBinding::Image {
                        view,
                        layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    },
                    lease,
                }),
            },
        )
        .unwrap();
        let resident = resolve_native(ViewLane::List18, wrapper, 2, key).unwrap();
        assert_eq!(
            skylinevice_unlink_ui_deferred_view(image, wrapper, 2, *F18, image + SHIFT + *F18_RETURN),
            1
        );
        assert!(weak.upgrade().is_some());
        drop(resident);
        assert!(weak.upgrade().is_none());
        forget_unlinked(ViewLane::List18, wrapper, key).unwrap();
        views::retire(key.owner).unwrap();
    }
}

#[cfg(test)]
pub(crate) use tests::retained_view as test_retained_view;
