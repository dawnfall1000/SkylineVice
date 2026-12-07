//! PS5 `SCE_PAD_BUTTON_*` bits (the layout the engine's own tables use) and their names.

pub const L3: u32 = 0x0000_0002;
pub const R3: u32 = 0x0000_0004;
pub const OPTIONS: u32 = 0x0000_0008;
pub const UP: u32 = 0x0000_0010;
pub const RIGHT: u32 = 0x0000_0020;
pub const DOWN: u32 = 0x0000_0040;
pub const LEFT: u32 = 0x0000_0080;
pub const L2: u32 = 0x0000_0100;
pub const R2: u32 = 0x0000_0200;
pub const L1: u32 = 0x0000_0400;
pub const R1: u32 = 0x0000_0800;
pub const TRIANGLE: u32 = 0x0000_1000;
pub const CIRCLE: u32 = 0x0000_2000;
pub const CROSS: u32 = 0x0000_4000;
pub const SQUARE: u32 = 0x0000_8000;
pub const TOUCH_PAD: u32 = 0x0010_0000;

/// Every remappable button, in the order the UI lists them.
pub const ALL: [u32; 16] = [
    CROSS, CIRCLE, SQUARE, TRIANGLE, L1, R1, L2, R2, UP, DOWN, LEFT, RIGHT, L3, R3, OPTIONS,
    TOUCH_PAD,
];
pub const ALL_MASK: u32 = CROSS
    | CIRCLE
    | SQUARE
    | TRIANGLE
    | L1
    | R1
    | L2
    | R2
    | UP
    | DOWN
    | LEFT
    | RIGHT
    | L3
    | R3
    | OPTIONS
    | TOUCH_PAD;

/// `(key, label, bit)`; keys are the TOML spelling.
pub const NAMES: [(&str, &str, u32); 16] = [
    ("cross", "Cross", CROSS),
    ("circle", "Circle", CIRCLE),
    ("square", "Square", SQUARE),
    ("triangle", "Triangle", TRIANGLE),
    ("l1", "L1", L1),
    ("r1", "R1", R1),
    ("l2", "L2", L2),
    ("r2", "R2", R2),
    ("up", "D-pad Up", UP),
    ("down", "D-pad Down", DOWN),
    ("left", "D-pad Left", LEFT),
    ("right", "D-pad Right", RIGHT),
    ("l3", "L3", L3),
    ("r3", "R3", R3),
    ("options", "Options", OPTIONS),
    ("touchpad", "Touchpad", TOUCH_PAD),
];

/// The reserved overlay chord: L3 + R3 + Options. Detected on the raw device state, before any
/// remap, so no profile can bind it away.
pub const OVERLAY_CHORD: u32 = L3 | R3 | OPTIONS;

/// Index of a single button bit in [`ALL`] order of [`NAMES`].
pub fn index(bit: u32) -> Option<usize> {
    NAMES.iter().position(|(_, _, b)| *b == bit)
}

pub fn label(bit: u32) -> &'static str {
    NAMES
        .iter()
        .find(|(_, _, b)| *b == bit)
        .map_or("?", |(_, l, _)| l)
}

pub fn key(bit: u32) -> &'static str {
    NAMES
        .iter()
        .find(|(_, _, b)| *b == bit)
        .map_or("?", |(k, _, _)| k)
}

pub fn from_key(key: &str) -> Option<u32> {
    NAMES.iter().find(|(k, _, _)| *k == key).map(|(_, _, b)| *b)
}

/// `"cross+circle"`; `"none"` for an empty mask.
pub fn mask_to_key(mask: u32) -> String {
    let parts: Vec<&str> = NAMES
        .iter()
        .filter(|(_, _, b)| mask & b != 0)
        .map(|(k, _, _)| *k)
        .collect();
    if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join("+")
    }
}

pub fn mask_from_key(text: &str) -> Option<u32> {
    let text = text.trim();
    if text == "none" {
        return Some(0);
    }
    let mut mask = 0;
    for part in text.split('+') {
        mask |= from_key(part.trim())?;
    }
    Some(mask)
}

/// `"Cross + Circle"` for display; `"unbound"` for none.
pub fn mask_label(mask: u32) -> String {
    let parts: Vec<&str> = NAMES
        .iter()
        .filter(|(_, _, b)| mask & b != 0)
        .map(|(_, l, _)| *l)
        .collect();
    if parts.is_empty() {
        "unbound".to_owned()
    } else {
        parts.join(" + ")
    }
}
