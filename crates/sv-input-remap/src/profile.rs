//! Profile data. A default [`Profile`] is the identity: the transform returns the raw sample
//! unchanged.

use crate::btn;
use crate::kbm::KbmProfile;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DeviceClass {
    #[default]
    None = 0,
    DualSense = 1,
    DualShock4 = 2,
    Xbox = 3,
    Generic = 4,
    KeyboardMouse = 5,
}

impl DeviceClass {
    /// Classes a pad profile can be attached to.
    pub const PADS: [Self; 4] = [Self::DualSense, Self::DualShock4, Self::Xbox, Self::Generic];

    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::DualSense,
            2 => Self::DualShock4,
            3 => Self::Xbox,
            4 => Self::Generic,
            5 => Self::KeyboardMouse,
            _ => Self::None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "No device",
            Self::DualSense => "DualSense",
            Self::DualShock4 => "DualShock 4",
            Self::Xbox => "Xbox",
            Self::Generic => "Generic pad",
            Self::KeyboardMouse => "Keyboard + mouse",
        }
    }
    /// Short text icon (the overlay font has no pictographs).
    pub fn icon(self) -> &'static str {
        match self {
            Self::None => "---",
            Self::DualSense => "DS5",
            Self::DualShock4 => "DS4",
            Self::Xbox => "XBX",
            Self::Generic => "PAD",
            Self::KeyboardMouse => "KBM",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::DualSense => "dualsense",
            Self::DualShock4 => "dualshock4",
            Self::Xbox => "xbox",
            Self::Generic => "generic",
            Self::KeyboardMouse => "kbm",
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::PADS.into_iter().find(|c| c.key() == key)
    }
}

/// Identity of one physical device: the SDL GUID and the serial when the device reports one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceId {
    pub guid: String,
    pub serial: String,
}

impl DeviceId {
    /// Profile key: the serial when there is one (two identical pads stay distinct), else the GUID.
    pub fn key(&self) -> String {
        if !self.serial.is_empty() {
            format!("serial:{}", self.serial)
        } else {
            format!("guid:{}", self.guid)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StickConfig {
    /// Fraction of travel treated as centre, 0..0.9.
    pub dead_inner: f32,
    /// Fraction of travel at which the output saturates, 0.1..1.
    pub dead_outer: f32,
    /// Response exponent: 1 linear, >1 softer near centre, <1 sharper.
    pub curve: f32,
    pub invert_x: bool,
    pub invert_y: bool,
}

impl Default for StickConfig {
    fn default() -> Self {
        Self {
            dead_inner: 0.0,
            dead_outer: 1.0,
            curve: 1.0,
            invert_x: false,
            invert_y: false,
        }
    }
}

impl StickConfig {
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }
    pub fn sanitize(&mut self) {
        self.dead_inner = clean(self.dead_inner, 0.0).clamp(0.0, 0.9);
        self.dead_outer = clean(self.dead_outer, 1.0).clamp(0.1, 1.0);
        if self.dead_outer <= self.dead_inner + 0.05 {
            self.dead_outer = (self.dead_inner + 0.05).min(1.0);
        }
        self.curve = clean(self.curve, 1.0).clamp(0.3, 3.0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriggerConfig {
    pub dead_inner: f32,
    pub dead_outer: f32,
    pub curve: f32,
    /// Analog value (1..=255) from which the digital L2/R2 bit is set. `None` keeps the device's
    /// own digital bit.
    pub threshold: Option<u8>,
}

impl Default for TriggerConfig {
    fn default() -> Self {
        Self {
            dead_inner: 0.0,
            dead_outer: 1.0,
            curve: 1.0,
            threshold: None,
        }
    }
}

impl TriggerConfig {
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }
    pub fn sanitize(&mut self) {
        self.dead_inner = clean(self.dead_inner, 0.0).clamp(0.0, 0.9);
        self.dead_outer = clean(self.dead_outer, 1.0).clamp(0.1, 1.0);
        if self.dead_outer <= self.dead_inner + 0.05 {
            self.dead_outer = (self.dead_inner + 0.05).min(1.0);
        }
        self.curve = clean(self.curve, 1.0).clamp(0.3, 3.0);
        self.threshold = self.threshold.map(|t| t.max(1));
    }
}

/// `inputs` all held produce `output`; the inputs' own mapped outputs are then suppressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub inputs: u32,
    pub output: u32,
}

pub const MAX_CHORDS: usize = 16;

/// Physical input to game output. `targets[i]` is what pressing `btn::ALL[i]` produces: its own
/// bit (identity), `0` (unbound), or any mask (a combo: one press, several buttons).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ButtonMap {
    pub targets: [u32; 16],
    pub chords: Vec<Chord>,
}

impl Default for ButtonMap {
    fn default() -> Self {
        Self {
            targets: btn::ALL,
            chords: Vec::new(),
        }
    }
}

/// Two physical inputs that both produce the same game button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub output: u32,
    /// Inputs (single bits) or chord input masks that produce `output`.
    pub sources: Vec<u32>,
}

impl ButtonMap {
    pub fn is_identity(&self) -> bool {
        self.targets == btn::ALL && self.chords.is_empty()
    }

    pub fn target(&self, input: u32) -> u32 {
        btn::index(input).map_or(0, |i| self.targets[i])
    }

    pub fn set_target(&mut self, input: u32, target: u32) {
        if let Some(i) = btn::index(input) {
            self.targets[i] = target & btn::ALL_MASK;
        }
    }

    /// Physical inputs whose target contains `output`, plus chords producing it (as masks).
    pub fn sources_of(&self, output: u32) -> Vec<u32> {
        let mut out: Vec<u32> = btn::ALL
            .iter()
            .zip(self.targets)
            .filter(|(_, t)| t & output != 0)
            .map(|(b, _)| *b)
            .collect();
        out.extend(
            self.chords
                .iter()
                .filter(|c| c.output & output != 0)
                .map(|c| c.inputs),
        );
        out
    }

    /// Make `output` come from `input` alone. Any other source of `output` stops producing it;
    /// with `swap`, a single-bit target `input` had is handed to the source `output` just lost
    /// (so rebinding Cross<-Circle swaps them instead of leaving Circle unbound).
    pub fn bind_output(&mut self, output: u32, input: u32, swap: bool) {
        let Some(input_index) = btn::index(input) else {
            return;
        };
        let displaced = self.targets[input_index] & !output;
        let old_sources: Vec<usize> = (0..16)
            .filter(|i| *i != input_index && self.targets[*i] & output != 0)
            .collect();
        for i in 0..16 {
            self.targets[i] &= !output;
        }
        self.chords.retain(|c| c.output & output == 0);
        self.targets[input_index] |= output;
        if swap && displaced.count_ones() == 1 && old_sources.len() == 1 {
            self.targets[old_sources[0]] |= displaced;
            self.targets[input_index] &= !displaced;
        }
    }

    /// Make `output` come from the held combination `inputs` (two or more).
    pub fn bind_chord(&mut self, output: u32, inputs: u32) {
        for i in 0..16 {
            self.targets[i] &= !output;
        }
        self.chords
            .retain(|c| c.output & output == 0 && c.inputs != inputs);
        if self.chords.len() < MAX_CHORDS {
            self.chords.push(Chord {
                inputs: inputs & btn::ALL_MASK,
                output,
            });
        }
    }

    /// Nothing produces `output` any more.
    pub fn unbind_output(&mut self, output: u32) {
        for i in 0..16 {
            self.targets[i] &= !output;
        }
        self.chords.retain(|c| c.output & output == 0);
    }

    /// Outputs fed by more than one source. Bits an input's target repeats on purpose (a combo)
    /// are not conflicts; two different inputs reaching one bit are.
    pub fn conflicts(&self) -> Vec<Conflict> {
        btn::ALL
            .iter()
            .filter_map(|&output| {
                let sources = self.sources_of(output);
                (sources.len() > 1).then_some(Conflict { output, sources })
            })
            .collect()
    }

    pub fn sanitize(&mut self) {
        for t in &mut self.targets {
            *t &= btn::ALL_MASK;
        }
        self.chords.retain(|c| {
            c.inputs & btn::ALL_MASK == c.inputs && c.inputs.count_ones() >= 2 && c.output != 0
        });
        self.chords.truncate(MAX_CHORDS);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lightbar {
    /// The game's colour.
    #[default]
    Game,
    Off,
    Fixed([u8; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub buttons: ButtonMap,
    pub left: StickConfig,
    pub right: StickConfig,
    /// Left and right stick outputs trade places (after the per-stick configuration).
    pub swap_sticks: bool,
    pub l2: TriggerConfig,
    pub r2: TriggerConfig,
    /// 0..=2 multiplier on the game's rumble.
    pub vibration: f32,
    /// 0..=1 multiplier on DualSense adaptive-trigger effect strength.
    pub trigger_effect: f32,
    pub lightbar: Lightbar,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            buttons: ButtonMap::default(),
            left: StickConfig::default(),
            right: StickConfig::default(),
            swap_sticks: false,
            l2: TriggerConfig::default(),
            r2: TriggerConfig::default(),
            vibration: 1.0,
            trigger_effect: 1.0,
            lightbar: Lightbar::Game,
        }
    }
}

impl Profile {
    pub fn is_identity(&self) -> bool {
        self.input_is_identity() && self.feedback_is_identity()
    }
    /// Nothing that changes the published state.
    pub fn input_is_identity(&self) -> bool {
        self.buttons.is_identity()
            && self.left.is_identity()
            && self.right.is_identity()
            && !self.swap_sticks
            && self.l2.is_identity()
            && self.r2.is_identity()
    }
    pub fn feedback_is_identity(&self) -> bool {
        self.vibration == 1.0 && self.trigger_effect == 1.0 && self.lightbar == Lightbar::Game
    }
    pub fn sanitize(&mut self) {
        self.buttons.sanitize();
        self.left.sanitize();
        self.right.sanitize();
        self.l2.sanitize();
        self.r2.sanitize();
        self.vibration = clean(self.vibration, 1.0).clamp(0.0, 2.0);
        self.trigger_effect = clean(self.trigger_effect, 1.0).clamp(0.0, 1.0);
    }
}

/// Which profile the page edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Default,
    Class(DeviceClass),
    /// A device key from [`DeviceId::key`].
    Device(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceEntry {
    pub key: String,
    /// Last seen product name, for the page only.
    pub label: String,
    pub profile: Profile,
}

/// Everything persisted: pad profiles at three levels plus the keyboard+mouse profile.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfileSet {
    /// Applies to every pad with no class or device profile. Identity until edited.
    pub default: Profile,
    pub classes: Vec<(DeviceClass, Profile)>,
    pub devices: Vec<DeviceEntry>,
    pub kbm: KbmProfile,
}

impl ProfileSet {
    /// Device profile, else class profile, else default.
    pub fn resolve(&self, id: &DeviceId, class: DeviceClass) -> (&Profile, Scope) {
        let key = id.key();
        if let Some(entry) = self.devices.iter().find(|e| e.key == key) {
            return (&entry.profile, Scope::Device(key));
        }
        if let Some((_, p)) = self.classes.iter().find(|(c, _)| *c == class) {
            return (p, Scope::Class(class));
        }
        (&self.default, Scope::Default)
    }

    pub fn profile(&self, scope: &Scope) -> Option<&Profile> {
        match scope {
            Scope::Default => Some(&self.default),
            Scope::Class(c) => self.classes.iter().find(|(k, _)| k == c).map(|(_, p)| p),
            Scope::Device(key) => self
                .devices
                .iter()
                .find(|e| e.key == *key)
                .map(|e| &e.profile),
        }
    }

    /// Profile for `scope`, created on first use from the profile it would otherwise inherit
    /// (device from its class override or the default, class from the default).
    pub fn profile_mut(&mut self, scope: &Scope, label: &str) -> &mut Profile {
        self.ensure_profile(scope, label, DeviceClass::None)
    }

    /// As [`Self::profile_mut`]; `class` tells a new device profile which class override to
    /// start from.
    pub fn ensure_profile(
        &mut self,
        scope: &Scope,
        label: &str,
        class: DeviceClass,
    ) -> &mut Profile {
        match scope {
            Scope::Default => &mut self.default,
            Scope::Class(c) => {
                if !self.classes.iter().any(|(k, _)| k == c) {
                    let base = self.default.clone();
                    self.classes.push((*c, base));
                }
                &mut self
                    .classes
                    .iter_mut()
                    .find(|(k, _)| k == c)
                    .expect("inserted above")
                    .1
            }
            Scope::Device(key) => {
                if !self.devices.iter().any(|e| e.key == *key) {
                    let base = self
                        .classes
                        .iter()
                        .find(|(k, _)| *k == class)
                        .map_or_else(|| self.default.clone(), |(_, p)| p.clone());
                    self.devices.push(DeviceEntry {
                        key: key.clone(),
                        label: label.to_owned(),
                        profile: base,
                    });
                }
                let entry = self
                    .devices
                    .iter_mut()
                    .find(|e| e.key == *key)
                    .expect("inserted above");
                if !label.is_empty() {
                    entry.label = label.to_owned();
                }
                &mut entry.profile
            }
        }
    }

    /// Reset one scope: the default goes back to identity, class and device overrides are
    /// removed (the device then inherits again).
    pub fn reset(&mut self, scope: &Scope) {
        match scope {
            Scope::Default => self.default = Profile::default(),
            Scope::Class(c) => self.classes.retain(|(k, _)| k != c),
            Scope::Device(key) => self.devices.retain(|e| e.key != *key),
        }
    }

    pub fn reset_kbm(&mut self) {
        self.kbm = KbmProfile::default();
    }

    pub fn is_identity(&self) -> bool {
        self.default.is_identity()
            && self.classes.is_empty()
            && self.devices.is_empty()
            && self.kbm == KbmProfile::default()
    }

    pub fn sanitize(&mut self) {
        self.default.sanitize();
        for (_, p) in &mut self.classes {
            p.sanitize();
        }
        for e in &mut self.devices {
            e.profile.sanitize();
        }
        self.kbm.sanitize();
    }
}

fn clean(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}
