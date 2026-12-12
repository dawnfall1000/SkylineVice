//! Stock 00329E30 publishes the 20 hashes before the plain count store at
//! 0032AC9A. Effect loading observes a prefix once per effect, with no backfill.
use crate::native_geometry::title_mem::PE_BIAS;
use crate::native_geometry::world_select::{MAX_PROFILES, PROFILE_COLUMNS, ProfileKeys};
use crate::startup_effect_db::EffectCatalog;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};

#[derive(Clone)]
struct Prefix {
    count: usize,
    keys: Arc<ProfileKeys>,
}

type Registry = BTreeMap<usize, Prefix>;
static REGISTRAR: Mutex<Registry> = Mutex::new(BTreeMap::new());
static MEMBERS: Mutex<Vec<Member<EffectCatalog>>> = Mutex::new(Vec::new());

fn register(
    registry: &mut Registry,
    image: usize,
    count: impl Fn() -> usize,
    gateway: impl FnOnce() -> u32,
    capture: impl FnOnce(usize) -> Option<ProfileKeys>,
) -> u32 {
    let before = count();
    let result = gateway();
    let after = count();
    if after != before {
        registry.remove(&image);
        if after > before && after <= MAX_PROFILES {
            if let Some(keys) = capture(after) {
                registry.insert(
                    image,
                    Prefix {
                        count: after,
                        keys: Arc::new(keys),
                    },
                );
            }
        }
    }
    result
}

/// # Safety
/// The installer supplies the live retail image with aligned technique globals
/// and a call-free gateway to the original registrar. All appends enter here.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_register_world_profile(
    seed: u32,
    image: usize,
    gateway: unsafe extern "sysv64" fn(u32) -> u32,
) -> u32 {
    let base = image + PE_BIAS;
    let count = (base + sv_core::sym!("g_RetailTechniqueGroupCount")) as *const u32;
    let rows =
        (base + sv_core::sym!("g_RetailTechniqueGroupRows")) as *const [u32; PROFILE_COLUMNS];
    let mut registry = REGISTRAR.lock().unwrap_or_else(|e| e.into_inner());
    register(
        &mut registry,
        image,
        || unsafe { count.read_volatile() as usize },
        || unsafe { gateway(seed) },
        |n| {
            // The lock spans the original call and the copy. No borrowed row escapes.
            ProfileKeys::new(unsafe { std::slice::from_raw_parts(rows, n) }).ok()
        },
    )
}

struct Member<T> {
    image: usize,
    catalog: Weak<T>,
    effects: Vec<Option<Prefix>>,
}

impl<T> Member<T> {
    fn matches(&self, image: usize, catalog: &T) -> bool {
        self.image == image
            && self
                .catalog
                .upgrade()
                .is_some_and(|c| std::ptr::eq(&*c, catalog))
    }

    fn admit(
        members: &mut Vec<Self>,
        image: usize,
        catalog: &Arc<T>,
        count: usize,
        mut sample: impl FnMut() -> Option<Prefix>,
    ) -> Option<(Option<usize>, Option<usize>)> {
        members.retain(|m| m.catalog.strong_count() != 0);
        if members.iter().any(|m| m.matches(image, catalog)) {
            return None;
        }
        let effects: Vec<_> = (0..count).map(|_| sample()).collect();
        let size = |p: &Option<Prefix>| p.as_ref().map(|p| p.count);
        let sizes = (
            effects.first().and_then(size),
            effects.last().and_then(size),
        );
        members.push(Self {
            image,
            catalog: Arc::downgrade(catalog),
            effects,
        });
        Some(sizes)
    }

    fn lookup(
        members: &[Self],
        image: usize,
        catalog: &T,
        ordinal: usize,
    ) -> Option<Arc<ProfileKeys>> {
        let member = members.iter().find(|m| m.matches(image, catalog))?;
        Some(Arc::clone(&member.effects.get(ordinal)?.as_ref()?.keys))
    }
}

/// Both FXDB members may coexist. Keep original member ordinals even if later
/// readiness construction requests only one effect. No archive lock needed.
pub(crate) fn admit_member(image: usize, catalog: &Arc<EffectCatalog>) {
    let sizes = Member::admit(
        &mut MEMBERS.lock().unwrap_or_else(|e| e.into_inner()),
        image,
        catalog,
        catalog.effects.len(),
        || {
            // Release between effects so an intervening append can reach the next ordinal.
            REGISTRAR
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&image)
                .cloned()
        },
    );
    if let Some((first, last)) = sizes {
        eprintln!(
            "SkylineVice FXDB profile admission {} effects={} first={first:?} last={last:?}",
            catalog.logical_path,
            catalog.effects.len()
        );
    }
}

pub(super) fn admitted(
    image: usize,
    catalog: &EffectCatalog,
    ordinal: usize,
) -> Option<Arc<ProfileKeys>> {
    Member::lookup(
        &MEMBERS.lock().unwrap_or_else(|e| e.into_inner()),
        image,
        catalog,
        ordinal,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::world_select::ProfileId;
    use std::cell::Cell;

    #[test]
    fn append_freezes_prefix_and_hit_keeps_identity_and_gateway_return() {
        let mut registry = Registry::new();
        let n = Cell::new(0);
        let rows = [[1; PROFILE_COLUMNS], [2; PROFILE_COLUMNS]];
        let copy = |len| ProfileKeys::new(&rows[..len]).ok();
        assert_eq!(
            register(
                &mut registry,
                7,
                || n.get(),
                || {
                    n.set(1);
                    0
                },
                copy
            ),
            0
        );
        let first = registry[&7].keys.clone();
        assert_eq!(
            register(
                &mut registry,
                7,
                || n.get(),
                || 0x1234,
                |_| panic!("recopied hit")
            ),
            0x1234
        );
        assert!(Arc::ptr_eq(&first, &registry[&7].keys));
        register(
            &mut registry,
            7,
            || n.get(),
            || {
                n.set(2);
                1
            },
            copy,
        );
        assert!(first.row(ProfileId(1)).is_err());
        assert_eq!(registry[&7].keys.row(ProfileId(1)).unwrap(), &rows[1]);
        register(
            &mut registry,
            7,
            || n.get(),
            || {
                n.set(MAX_PROFILES + 1);
                155
            },
            |_| panic!("overrun"),
        );
        assert!(!registry.contains_key(&7));
    }

    #[test]
    fn original_ordinals_are_frozen_per_live_member_and_image() {
        let mut members = Vec::new();
        let a = Arc::new(5u8);
        let b = Arc::new(5u8);
        let prefix = |count| Prefix {
            count,
            keys: Arc::new(ProfileKeys::new(&vec![[1; PROFILE_COLUMNS]; count]).unwrap()),
        };
        let mut samples = [None, Some(prefix(1)), Some(prefix(2))].into_iter();
        assert_eq!(
            Member::admit(&mut members, 1, &a, 3, || samples.next().unwrap()),
            Some((None, Some(2)))
        );
        assert!(Member::admit(&mut members, 1, &a, 3, || panic!("backfill")).is_none());
        assert!(Member::lookup(&members, 1, &a, 0).is_none());
        assert!(Member::lookup(&members, 1, &a, 3).is_none());
        assert!(Member::lookup(&members, 2, &a, 1).is_none());
        assert!(Member::lookup(&members, 1, &b, 1).is_none());
        Member::admit(&mut members, 1, &b, 2, || Some(prefix(2)));
        assert!(
            Member::lookup(&members, 1, &a, 1)
                .unwrap()
                .row(ProfileId(1))
                .is_err()
        );
        assert!(
            Member::lookup(&members, 1, &a, 2)
                .unwrap()
                .row(ProfileId(1))
                .is_ok()
        );
        assert!(
            Member::lookup(&members, 1, &b, 1)
                .unwrap()
                .row(ProfileId(1))
                .is_ok()
        );
        drop(a);
        assert!(members[0].catalog.upgrade().is_none());
    }
}
