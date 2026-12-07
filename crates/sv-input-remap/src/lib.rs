//! Input remapping for SkylineVice.
//!
//! sv-input reads a device, builds a [`PadSample`] in the PS5 layout (`SCE_PAD_BUTTON_*` bits,
//! sticks 0..255 with 128 centre, y down, triggers 0..255), and calls
//! [`SharedRemap::process`] before publishing `SvPadState`: the engine sees the remapped bits.
//! The overlay Controls page edits the same [`SharedRemap`] live.
//!
//! Layers: [`profile`] (data), [`transform`] (pure remap), [`kbm`] (keyboard+mouse for port 0),
//! [`toml`] (persistence), [`shared`] (live handle, snapshot for the UI, overlay gate, reserved
//! open/close chord), [`ffi`] (optional C entries).

pub mod btn;
pub mod kbm;
pub mod profile;
pub mod shared;
pub mod toml;
pub mod transform;

#[cfg(feature = "c-abi")]
pub mod ffi;

pub use kbm::{KbmProfile, KbmState, KbmTarget, StickDir};
pub use profile::{
    ButtonMap, Chord, DeviceClass, DeviceId, Lightbar, Profile, ProfileSet, Scope, StickConfig,
    TriggerConfig,
};
pub use shared::{DeviceInfo, DeviceSnapshot, PORTS, SharedRemap, global, global_is_open};

/// One port's pad state in the engine's own units. Everything the remap touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadSample {
    pub buttons: u32,
    pub lx: u8,
    pub ly: u8,
    pub rx: u8,
    pub ry: u8,
    pub l2: u8,
    pub r2: u8,
}

impl Default for PadSample {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

impl PadSample {
    pub const NEUTRAL: Self = Self {
        buttons: 0,
        lx: 128,
        ly: 128,
        rx: 128,
        ry: 128,
        l2: 0,
        r2: 0,
    };

    /// Combine two sources of one port (pad and keyboard): buttons OR, triggers max, each stick
    /// axis takes the value farther from the centre.
    pub fn merge(self, other: Self) -> Self {
        let far = |a: u8, b: u8| {
            if (i16::from(b) - 128).abs() > (i16::from(a) - 128).abs() {
                b
            } else {
                a
            }
        };
        Self {
            buttons: self.buttons | other.buttons,
            lx: far(self.lx, other.lx),
            ly: far(self.ly, other.ly),
            rx: far(self.rx, other.rx),
            ry: far(self.ry, other.ry),
            l2: self.l2.max(other.l2),
            r2: self.r2.max(other.r2),
        }
    }
}
