//! Opt-in engine-side RT observations. No guest reads/writes or PSR status shim.
//! Arg0 is opaque and must be supplied by the caller that owns the exact operation;
//! it is not an inferred BvhDrawableStore object or persistent identity.

use std::sync::Mutex;

const PE_SHIFT: usize = 0x10000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Entry {
    Configure = 0x0136_6fc0,
    Geometry = 0x0640_60f0,
    Record = 0x063f_4480,
}

impl Entry {
    fn callers(self) -> &'static [usize] {
        match self {
            Self::Configure => &[
                0x063fb111, 0x063fb362, 0x064019e5, 0x064021d0, 0x064028b2, 0x064039bb, 0x0640521e,
                0x0640814a, 0x0640a6b5, 0x0640d68d, 0x0640ff8f, 0x06411816, 0x0641349a,
            ],
            Self::Geometry => &[
                0x032335f2, 0x063f83d3, 0x063f8f89, 0x063f9ae8, 0x063fa573, 0x06411c33, 0x06412987,
            ],
            Self::Record => &[0x03235da5, 0x0323677c],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Observation {
    pub(crate) call_elf: usize,
    /// Configure only: arg2 low 26 bits is the incoming primitive count;
    /// arg3 selects the refit path. Preserve the raw bits for other entries.
    pub(crate) arg2: u32,
    pub(crate) arg3: u32,
    pub(crate) count: u64,
}

struct Owner {
    image: usize,
    entry: Entry,
    arg0: usize,
    sample: Option<Observation>,
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

/// One diagnostic scope at a time; it must not outlive the arg0 object's lifetime.
/// Do not arm by address reuse or before the engine object is identified.
/// Normal startup does not arm it. This scope grants no native producer ownership.
#[must_use]
pub(crate) struct ObservationScope(());

impl ObservationScope {
    pub(crate) fn arm(image: usize, entry: Entry, arg0: usize) -> Option<Self> {
        let mut slot = OWNER.try_lock().ok()?;
        if image == 0 || arg0 == 0 || slot.is_some() {
            return None;
        }
        *slot = Some(Owner {
            image,
            entry,
            arg0,
            sample: None,
        });
        Some(Self(()))
    }

    pub(crate) fn sample(&self) -> Option<Observation> {
        OWNER.lock().ok()?.as_ref()?.sample
    }
}

impl Drop for ObservationScope {
    fn drop(&mut self) {
        if let Ok(mut slot) = OWNER.lock() {
            *slot = None;
        }
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_observe_rt_scene_entry(
    image: usize,
    return_pc: usize,
    arg0: usize,
    entry: u32,
    arg2: u32,
    arg3: u32,
) {
    // Never block a recording thread. Contention can only lose a sample.
    let Ok(mut slot) = OWNER.try_lock() else {
        return;
    };
    let Some(owner) = slot.as_mut() else { return };
    if owner.image != image || owner.entry as u32 != entry || owner.arg0 != arg0 {
        return;
    }
    let Some(call_elf) = return_pc
        .checked_sub(image)
        .and_then(|x| x.checked_sub(PE_SHIFT + 5))
    else {
        return;
    };
    if !owner.entry.callers().contains(&call_elf) {
        return;
    }
    let count = owner.sample.map_or(1, |x| x.count.saturating_add(1));
    owner.sample = Some(Observation {
        call_elf,
        arg2,
        arg3,
        count,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_owner_and_caller_scope() {
        let image = 0x1_4000_0000;
        let owner = 0x1234;
        let call = 0x063fb111;
        let ret = image + PE_SHIFT + call + 5;
        let entry = Entry::Configure as u32;
        assert!(ObservationScope::arm(image, Entry::Configure, 0).is_none());
        let scope = ObservationScope::arm(image, Entry::Configure, owner).unwrap();
        assert!(ObservationScope::arm(image, Entry::Configure, owner).is_none());
        for (i, p, a, e) in [
            (0, ret, owner, entry),
            (image, ret, owner + 1, entry),
            (image, ret, owner, Entry::Geometry as u32),
            (image, ret - 1, owner, entry),
            (image, 0, owner, entry),
        ] {
            skylinevice_observe_rt_scene_entry(i, p, a, e, 123, 456);
        }
        assert_eq!(scope.sample(), None);
        skylinevice_observe_rt_scene_entry(image, ret, owner, entry, 0xABC, 2);
        assert_eq!(
            scope.sample(),
            Some(Observation {
                call_elf: call,
                arg2: 0xABC,
                arg3: 2,
                count: 1
            })
        );
        skylinevice_observe_rt_scene_entry(image, ret, owner, entry, 0xDEF, 3);
        assert_eq!(scope.sample().unwrap().count, 2);
        drop(scope);
        skylinevice_observe_rt_scene_entry(image, ret, owner, entry, 1, 1);
        assert_eq!(
            ObservationScope::arm(image, Entry::Configure, owner)
                .unwrap()
                .sample(),
            None
        );
    }
}
