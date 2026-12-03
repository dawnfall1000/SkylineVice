//! The live handle: sv-input publishes through it, the overlay edits through it.
//!
//! * [`SharedRemap::process`] remaps one port and applies the overlay gate.
//! * [`SharedRemap::snapshot`] gives the Controls page the device list and raw/remapped states.
//! * [`SharedRemap::edit`] swaps in a new [`ProfileSet`] live and bumps [`SharedRemap::version`].
//! * The overlay gate: while the overlay is open (and, after closing, until the buttons that
//!   were held at that moment are released) the engine sees a neutral pad.
//! * The reserved chord ([`btn::OVERLAY_CHORD`]) is detected on the raw device state, so no
//!   profile can remap it away; it raises [`SharedRemap::take_toggle_request`].

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use crate::PadSample;
use crate::btn;
use crate::profile::{DeviceClass, DeviceId, Profile, ProfileSet, Scope};
use crate::toml;
use crate::transform;

pub const PORTS: usize = 4;

/// What sv-input knows about the device bound to a port.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceInfo {
    pub id: DeviceId,
    pub class: DeviceClass,
    pub name: String,
}

/// One row of the Controls page's device list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceSnapshot {
    pub port: usize,
    pub connected: bool,
    pub info: DeviceInfo,
    /// Pad state as the device reports it (PS5 layout), before remap.
    pub raw: PadSample,
    /// Keyboard+mouse contribution (port 0 only), before merge.
    pub kbm_raw: Option<PadSample>,
    /// What was handed to the gate (pad remapped, merged with keyboard+mouse).
    pub remapped: PadSample,
    /// Profile the device resolved to.
    pub scope: Option<Scope>,
    /// Times the device was bound to this port.
    pub generation: u64,
}

#[derive(Default)]
struct Slot {
    snap: DeviceSnapshot,
    chord_held: bool,
    /// After the overlay closed with buttons held: the engine stays neutral until they release.
    latched: bool,
}

pub struct SharedRemap {
    set: RwLock<Arc<ProfileSet>>,
    version: AtomicU64,
    slots: Mutex<[Slot; PORTS]>,
    open: AtomicBool,
    toggle: AtomicBool,
    path: Mutex<Option<PathBuf>>,
    dirty: AtomicBool,
}

impl Default for SharedRemap {
    fn default() -> Self {
        Self::new(ProfileSet::default())
    }
}

impl SharedRemap {
    pub fn new(set: ProfileSet) -> Self {
        Self {
            set: RwLock::new(Arc::new(set)),
            version: AtomicU64::new(1),
            slots: Mutex::new(Default::default()),
            open: AtomicBool::new(false),
            toggle: AtomicBool::new(false),
            path: Mutex::new(None),
            dirty: AtomicBool::new(false),
        }
    }

    /// Load profiles from `path` (identity when missing) and remember it for [`Self::save`].
    pub fn load(path: PathBuf) -> Self {
        let this = Self::new(toml::load(&path));
        *lock(&this.path) = Some(path);
        this
    }

    pub fn path(&self) -> Option<PathBuf> {
        lock(&self.path).clone()
    }

    pub fn set_path(&self, path: Option<PathBuf>) {
        *lock(&self.path) = path;
    }

    /// Re-read the file; applies live. Returns false when there is no path.
    pub fn reload(&self) -> bool {
        let Some(path) = self.path() else {
            return false;
        };
        self.replace(toml::load(&path));
        self.dirty.store(false, Ordering::Release);
        true
    }

    pub fn current(&self) -> Arc<ProfileSet> {
        Arc::clone(&self.set.read().unwrap_or_else(|e| e.into_inner()))
    }

    /// Bumped on every change to the profiles.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    pub fn replace(&self, mut set: ProfileSet) {
        set.sanitize();
        *self.set.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(set);
        self.version.fetch_add(1, Ordering::AcqRel);
        self.dirty.store(true, Ordering::Release);
    }

    /// Edit a copy of the profiles and publish it; the next `process` call sees it.
    pub fn edit<R>(&self, change: impl FnOnce(&mut ProfileSet) -> R) -> R {
        let mut set = (*self.current()).clone();
        let result = change(&mut set);
        self.replace(set);
        result
    }

    /// Write the file if something changed since the last save. Returns whether it wrote.
    pub fn save_if_dirty(&self) -> std::io::Result<bool> {
        if !self.dirty.load(Ordering::Acquire) {
            return Ok(false);
        }
        self.save().map(|()| true)
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = self.path() else {
            return Ok(());
        };
        toml::save(&self.current(), &path)?;
        self.dirty.store(false, Ordering::Release);
        Ok(())
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::Acquire)
    }

    // ---- device side (sv-input) --------------------------------------------------------

    /// A device was bound to, or unbound from, `port`.
    pub fn set_device(&self, port: usize, device: Option<DeviceInfo>) {
        let mut slots = lock(&self.slots);
        let Some(slot) = slots.get_mut(port) else {
            return;
        };
        match device {
            Some(info) => {
                if !slot.snap.connected || slot.snap.info != info {
                    slot.snap.generation += 1;
                }
                slot.snap.connected = true;
                slot.snap.info = info;
            }
            None => {
                slot.snap.connected = false;
                slot.snap.raw = PadSample::NEUTRAL;
                slot.snap.remapped = PadSample::NEUTRAL;
                slot.snap.kbm_raw = None;
                slot.snap.scope = None;
                slot.chord_held = false;
            }
        }
    }

    /// Remap one port's state and apply the overlay gate. `pad` is the device sample (None when
    /// no pad is bound), `kbm` the keyboard+mouse sample (port 0). Cheap, never blocks on I/O.
    pub fn process(
        &self,
        port: usize,
        pad: Option<&PadSample>,
        kbm: Option<&PadSample>,
    ) -> PadSample {
        self.process_with_source(port, pad, pad, kbm)
    }

    /// Keep the reserved chord and the snapshot on the unmodified physical source.
    pub fn process_with_source(
        &self,
        port: usize,
        pad: Option<&PadSample>,
        source: Option<&PadSample>,
        kbm: Option<&PadSample>,
    ) -> PadSample {
        let set = self.current();
        let mut slots = lock(&self.slots);
        let Some(slot) = slots.get_mut(port) else {
            return PadSample::NEUTRAL;
        };
        let mut merged = PadSample::NEUTRAL;
        if let Some(raw) = pad {
            slot.snap.raw = *raw;
            let (profile, scope) = set.resolve(&slot.snap.info.id, slot.snap.info.class);
            slot.snap.scope = Some(scope);
            merged = transform::apply(profile, source.unwrap_or(raw));
            // The reserved chord looks at the raw buttons, never the remapped ones.
            let held = raw.buttons & btn::OVERLAY_CHORD == btn::OVERLAY_CHORD;
            if held && !slot.chord_held {
                self.toggle.store(true, Ordering::Release);
                slot.latched = true; // never publish the raw toggle press before the window observes it
            }
            slot.chord_held = held;
        } else {
            slot.snap.raw = PadSample::NEUTRAL;
            slot.chord_held = false;
        }
        slot.snap.kbm_raw = kbm.copied();
        if let Some(k) = kbm {
            merged = merged.merge(*k);
        }
        slot.snap.remapped = merged;
        let raw_down = pad.map_or(0, |p| p.buttons) | kbm.map_or(0, |k| k.buttons);
        if slot.latched && raw_down == 0 {
            slot.latched = false;
        }
        if self.open.load(Ordering::Acquire) || slot.latched {
            PadSample::NEUTRAL
        } else {
            merged
        }
    }

    // ---- overlay side ------------------------------------------------------------------

    pub fn snapshot(&self) -> Vec<DeviceSnapshot> {
        lock(&self.slots).iter().map(|s| s.snap.clone()).collect()
    }

    /// True once per reserved-chord press (raw L3+R3+Options).
    pub fn take_toggle_request(&self) -> bool {
        self.toggle.swap(false, Ordering::AcqRel)
    }

    pub fn overlay_open(&self) -> bool {
        self.open.load(Ordering::Acquire)
    }

    /// The overlay opened or closed. Closing latches every port that still has buttons held so
    /// the release of the open chord (or a navigation press) never reaches the game.
    pub fn set_overlay_open(&self, open: bool) {
        let was = self.open.swap(open, Ordering::AcqRel);
        if was && !open {
            for slot in lock(&self.slots).iter_mut() {
                let raw = slot.snap.raw.buttons | slot.snap.kbm_raw.map_or(0, |k| k.buttons);
                slot.latched = raw != 0;
            }
        }
    }

    // ---- feedback (output side) ----------------------------------------------------------

    fn profile_of(&self, port: usize) -> Profile {
        let set = self.current();
        let slots = lock(&self.slots);
        slots.get(port).map_or_else(Profile::default, |slot| {
            set.resolve(&slot.snap.info.id, slot.snap.info.class)
                .0
                .clone()
        })
    }

    pub fn scale_vibration(&self, port: usize, large: u8, small: u8) -> (u8, u8) {
        transform::scale_vibration(&self.profile_of(port), large, small)
    }

    pub fn lightbar(&self, port: usize, game: [u8; 3]) -> [u8; 3] {
        transform::lightbar_color(&self.profile_of(port), game)
    }

    /// Profile strength for a transport with packed rather than byte-aligned fields.
    pub fn trigger_strength(&self, port: usize) -> f32 {
        self.profile_of(port).trigger_effect
    }

    pub fn scale_trigger_effect(&self, port: usize, effect: &mut [u8], strength_offsets: &[usize]) {
        transform::scale_effect_bytes(&self.profile_of(port), effect, strength_offsets);
    }
}

static GLOBAL: std::sync::OnceLock<Arc<SharedRemap>> = std::sync::OnceLock::new();

/// Query on a guest reader thread without initializing the profile, taking a lock or doing I/O.
pub fn global_is_open() -> bool {
    GLOBAL.get().is_some_and(|handle| handle.overlay_open())
}

/// The process-wide instance sv-input, the overlay and the C entries share. Loaded on first use
/// from `skylinevice-controls.toml` beside the executable (identity when absent).
pub fn global() -> &'static Arc<SharedRemap> {
    GLOBAL.get_or_init(|| match toml::default_path(None) {
        Some(path) => Arc::new(SharedRemap::load(path)),
        None => Arc::new(SharedRemap::default()),
    })
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Scope;

    fn dualsense() -> DeviceInfo {
        DeviceInfo {
            id: DeviceId {
                guid: "g".into(),
                serial: "s1".into(),
            },
            class: DeviceClass::DualSense,
            name: "DualSense".into(),
        }
    }

    fn pad(buttons: u32) -> PadSample {
        PadSample {
            buttons,
            ..PadSample::NEUTRAL
        }
    }

    #[test]
    fn live_edit_applies_without_restart() {
        let shared = SharedRemap::default();
        shared.set_device(0, Some(dualsense()));
        assert_eq!(
            shared.process(0, Some(&pad(btn::CROSS)), None).buttons,
            btn::CROSS
        );
        let v = shared.version();
        shared.edit(|set| {
            set.profile_mut(&Scope::Class(DeviceClass::DualSense), "")
                .buttons
                .bind_output(btn::CIRCLE, btn::CROSS, true)
        });
        assert!(shared.version() > v);
        assert_eq!(
            shared.process(0, Some(&pad(btn::CROSS)), None).buttons,
            btn::CIRCLE
        );
        // A different class still sees the identity default.
        shared.set_device(
            1,
            Some(DeviceInfo {
                class: DeviceClass::Xbox,
                ..dualsense()
            }),
        );
        let snap = shared.snapshot();
        assert!(snap[1].connected);
        assert_eq!(
            shared.process(1, Some(&pad(btn::CROSS)), None).buttons,
            btn::CROSS,
            "Xbox class has no override: identity default"
        );
    }

    #[test]
    fn chord_cannot_be_remapped_away_and_gate_blocks_game_while_open() {
        let shared = SharedRemap::default();
        shared.set_device(0, Some(dualsense()));
        shared.edit(|set| {
            let p = set.profile_mut(&Scope::Default, "");
            for b in [btn::L3, btn::R3, btn::OPTIONS] {
                p.buttons.unbind_output(b);
            }
        });
        let chord = pad(btn::OVERLAY_CHORD);
        assert_eq!(
            shared.process(0, Some(&chord), None).buttons,
            0,
            "unbound for the game"
        );
        assert!(
            shared.take_toggle_request(),
            "but the overlay still sees it"
        );
        assert!(!shared.take_toggle_request(), "once per press");
        shared.process(0, Some(&pad(0)), None);

        shared.set_overlay_open(true);
        assert_eq!(
            shared.process(0, Some(&pad(btn::CROSS)), None),
            PadSample::NEUTRAL
        );
        assert_eq!(
            shared.snapshot()[0].raw.buttons,
            btn::CROSS,
            "overlay still reads raw"
        );
        assert_eq!(shared.snapshot()[0].remapped.buttons, btn::CROSS);

        // Close while Cross is held: stays neutral until it is released.
        shared.set_overlay_open(false);
        assert_eq!(
            shared.process(0, Some(&pad(btn::CROSS)), None),
            PadSample::NEUTRAL
        );
        assert_eq!(shared.process(0, Some(&pad(0)), None), PadSample::NEUTRAL);
        assert_eq!(
            shared.process(0, Some(&pad(btn::CROSS)), None).buttons,
            btn::CROSS
        );
    }

    #[test]
    fn feedback_follows_the_resolved_profile() {
        let shared = SharedRemap::default();
        shared.set_device(0, Some(dualsense()));
        shared.edit(|set| {
            let p = set.profile_mut(&Scope::Default, "");
            p.vibration = 0.5;
            p.lightbar = crate::profile::Lightbar::Fixed([1, 2, 3]);
        });
        assert_eq!(shared.scale_vibration(0, 100, 10), (50, 5));
        assert_eq!(shared.lightbar(0, [9, 9, 9]), [1, 2, 3]);
    }

    #[test]
    fn kbm_merges_into_the_port() {
        let shared = SharedRemap::default();
        let key = pad(btn::SQUARE);
        let out = shared.process(0, None, Some(&key));
        assert_eq!(out.buttons, btn::SQUARE);
        assert_eq!(shared.snapshot()[0].kbm_raw, Some(key));
    }
}
