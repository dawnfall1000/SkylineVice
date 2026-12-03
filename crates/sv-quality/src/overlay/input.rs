//! SDL3 input for the overlay.
//!
//! F10 (or Insert) toggles the panel; Escape closes it. While the panel is open the overlay
//! consumes mouse and keyboard events (`handle_event` returns `true`) so the title never sees
//! them; while it is closed every event passes through untouched except the toggle keys.

use sdl3::event::{Event, WindowEvent};
use sdl3::gamepad::Button as Pad;
use sdl3::joystick::JoystickId;
use sdl3::keyboard::{Keycode, Mod};
use sdl3::mouse::MouseButton;

pub const HOTKEY_LABEL: &str = "F10";
/// SDL wheel notches to egui points.
const WHEEL_POINTS_PER_NOTCH: f32 = 40.0;

/// One pointer fact in swapchain pixels, queued until the next egui frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputEvent {
    Moved([f32; 2]),
    Button {
        pos: [f32; 2],
        button: egui::PointerButton,
        pressed: bool,
    },
    Wheel(f32),
    Key {
        key: Option<egui::Key>,
        scancode: Option<u32>,
        modifiers: egui::Modifiers,
        pressed: bool,
        repeat: bool,
    },
    Left,
}

impl InputEvent {
    pub fn binding_key(scancode: u32) -> Self {
        Self::Key {
            key: None,
            scancode: Some(scancode),
            modifiers: egui::Modifiers::NONE,
            pressed: true,
            repeat: false,
        }
    }
}

#[derive(Default)]
pub(crate) struct OverlayInput {
    open: bool,
    /// Window size in SDL window coordinates, and the swapchain extent in pixels.
    window_logical: Option<(f32, f32)>,
    pixel_extent: Option<(f32, f32)>,
    pos: [f32; 2],
    held: u8,
    /// Buttons whose press the overlay consumed, so the release is consumed too.
    consumed: u8,
    pending: Vec<InputEvent>,
    toggled: bool,
    pad_consumed: Vec<(JoystickId, Pad)>,
    /// The Controls page is waiting for a key: Escape cancels that, it does not close the panel.
    capturing: bool,
    controls_tab: bool,
}

const BUTTONS: [(u8, egui::PointerButton); 3] = [
    (1, egui::PointerButton::Primary),
    (2, egui::PointerButton::Secondary),
    (4, egui::PointerButton::Middle),
];

impl OverlayInput {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn cancel_capture(&mut self) {
        self.pending.push(InputEvent::binding_key(41)); // SDL scancode Escape
    }

    pub fn set_capturing(&mut self, capturing: bool) {
        self.capturing = capturing;
    }

    pub fn set_controls_tab(&mut self, active: bool) {
        self.controls_tab = active;
    }

    pub fn take_toggled(&mut self) -> bool {
        std::mem::take(&mut self.toggled)
    }

    pub fn set_window_logical_size(&mut self, width: f32, height: f32) {
        self.window_logical = (width > 0.0 && height > 0.0).then_some((width, height));
    }

    pub fn set_pixel_extent(&mut self, width: u32, height: u32) {
        self.pixel_extent = Some((width as f32, height as f32));
    }

    pub fn cursor(&self) -> [f32; 2] {
        self.pos
    }

    pub fn set_open(&mut self, open: bool) {
        if open == self.open {
            return;
        }
        self.open = open;
        self.toggled = true;
        if open {
            self.pending.push(InputEvent::Moved(self.pos));
        } else {
            // Finish presses the panel was holding; the title never saw them.
            for (mask, button) in BUTTONS {
                if self.held & mask != 0 && self.consumed & mask != 0 {
                    self.pending.push(InputEvent::Button {
                        pos: self.pos,
                        button,
                        pressed: false,
                    });
                }
            }
            self.pending.push(InputEvent::Left);
        }
    }

    pub fn take_events(&mut self) -> Vec<InputEvent> {
        std::mem::take(&mut self.pending)
    }

    fn to_pixels(&self, x: f32, y: f32) -> [f32; 2] {
        match (self.window_logical, self.pixel_extent) {
            (Some((lw, lh)), Some((pw, ph))) => [x * pw / lw, y * ph / lh],
            _ => [x, y],
        }
    }

    /// Feed one SDL event. Returns true if the overlay consumed it.
    pub fn handle_event(&mut self, event: &Event) -> bool {
        match event {
            Event::KeyDown {
                keycode: Some(key),
                repeat,
                ..
            } if is_toggle(*key) => {
                if !*repeat {
                    self.set_open(!self.open);
                }
                true
            }
            Event::KeyUp {
                keycode: Some(key), ..
            } if is_toggle(*key) => true,
            Event::KeyDown {
                keycode: Some(Keycode::Escape),
                repeat,
                ..
            } if self.open => {
                if self.capturing {
                    if !*repeat {
                        self.pending.push(InputEvent::binding_key(41));
                    }
                } else {
                    self.set_open(false);
                }
                true
            }
            Event::Window {
                win_event: WindowEvent::FocusLost,
                ..
            } => {
                if self.open {
                    self.pending.push(InputEvent::Left);
                }
                false
            }
            Event::MouseMotion { x, y, .. } => {
                self.pos = self.to_pixels(*x, *y);
                if self.open {
                    self.pending.push(InputEvent::Moved(self.pos));
                }
                self.open
            }
            Event::MouseButtonDown {
                mouse_btn, x, y, ..
            } => {
                self.pos = self.to_pixels(*x, *y);
                let Some((mask, button)) = button_of(*mouse_btn) else {
                    return self.open;
                };
                self.held |= mask;
                if self.open {
                    self.consumed |= mask;
                    self.pending.push(InputEvent::Moved(self.pos));
                    self.pending.push(InputEvent::Button {
                        pos: self.pos,
                        button,
                        pressed: true,
                    });
                }
                self.open
            }
            Event::MouseButtonUp {
                mouse_btn, x, y, ..
            } => {
                self.pos = self.to_pixels(*x, *y);
                let Some((mask, button)) = button_of(*mouse_btn) else {
                    return self.open;
                };
                self.held &= !mask;
                let consumed = self.consumed & mask != 0;
                self.consumed &= !mask;
                if consumed {
                    self.pending.push(InputEvent::Button {
                        pos: self.pos,
                        button,
                        pressed: false,
                    });
                }
                consumed
            }
            Event::MouseWheel { y, .. } => {
                if self.open {
                    self.pending
                        .push(InputEvent::Wheel(*y * WHEEL_POINTS_PER_NOTCH));
                }
                self.open
            }
            Event::KeyDown {
                keycode,
                scancode,
                keymod,
                repeat,
                ..
            } if self.open => {
                self.keyboard(*keycode, scancode.map(|s| s as u32), *keymod, true, *repeat);
                true
            }
            Event::KeyUp {
                keycode,
                scancode,
                keymod,
                ..
            } if self.open => {
                self.keyboard(*keycode, scancode.map(|s| s as u32), *keymod, false, false);
                true
            }
            Event::GamepadButtonDown { which, button, .. } if self.open => {
                if !self.pad_consumed.contains(&(*which, *button)) {
                    self.pad_consumed.push((*which, *button));
                }
                if !self.controls_tab && !self.capturing {
                    match button {
                        Pad::DPadUp | Pad::DPadLeft => self.pulse(egui::Key::Tab, true),
                        Pad::DPadDown | Pad::DPadRight => self.pulse(egui::Key::Tab, false),
                        Pad::South => self.pulse(egui::Key::Enter, false),
                        _ => {}
                    }
                }
                true
            }
            Event::GamepadButtonUp { which, button, .. } => {
                let old = self.pad_consumed.len();
                self.pad_consumed.retain(|pair| *pair != (*which, *button));
                old != self.pad_consumed.len()
            }
            Event::GamepadRemoved { which, .. } => {
                self.pad_consumed.retain(|(pad, _)| pad != which);
                false
            }
            Event::GamepadAxisMotion { .. } | Event::KeyDown { .. } | Event::KeyUp { .. } => {
                self.open
            }
            _ => false,
        }
    }

    fn keyboard(
        &mut self,
        key: Option<Keycode>,
        scancode: Option<u32>,
        mods: Mod,
        pressed: bool,
        repeat: bool,
    ) {
        let key = match key.unwrap_or(Keycode::Escape) {
            Keycode::Tab => Some(egui::Key::Tab),
            Keycode::Return | Keycode::KpEnter => Some(egui::Key::Enter),
            Keycode::Space => Some(egui::Key::Space),
            Keycode::Left => Some(egui::Key::ArrowLeft),
            Keycode::Right => Some(egui::Key::ArrowRight),
            Keycode::Up => Some(egui::Key::ArrowUp),
            Keycode::Down => Some(egui::Key::ArrowDown),
            Keycode::PageUp => Some(egui::Key::PageUp),
            Keycode::PageDown => Some(egui::Key::PageDown),
            _ => None,
        };
        let ctrl = mods.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
        let modifiers = egui::Modifiers {
            shift: mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD),
            alt: mods.intersects(Mod::LALTMOD | Mod::RALTMOD),
            ctrl,
            command: ctrl,
            ..Default::default()
        };
        self.pending.push(InputEvent::Key {
            key: if self.capturing { None } else { key },
            scancode,
            modifiers,
            pressed,
            repeat,
        });
    }

    fn pulse(&mut self, key: egui::Key, shift: bool) {
        let modifiers = egui::Modifiers {
            shift,
            ..Default::default()
        };
        for pressed in [true, false] {
            self.pending.push(InputEvent::Key {
                key: Some(key),
                scancode: None,
                modifiers,
                pressed,
                repeat: false,
            });
        }
    }
}

fn is_toggle(key: Keycode) -> bool {
    matches!(key, Keycode::F10 | Keycode::Insert)
}

fn button_of(button: MouseButton) -> Option<(u8, egui::PointerButton)> {
    match button {
        MouseButton::Left => Some(BUTTONS[0]),
        MouseButton::Right => Some(BUTTONS[1]),
        MouseButton::Middle => Some(BUTTONS[2]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_down(key: Keycode) -> Event {
        Event::KeyDown {
            timestamp: 0,
            window_id: 0,
            keycode: Some(key),
            scancode: None,
            keymod: sdl3::keyboard::Mod::empty(),
            repeat: false,
            which: 0,
            raw: 0,
        }
    }

    #[test]
    fn gamepad_navigation_and_release_ownership() {
        let mut input = OverlayInput::default();
        let which = JoystickId::new(1);
        let down = |button| Event::GamepadButtonDown {
            timestamp: 0,
            which,
            button,
        };
        let up = |button| Event::GamepadButtonUp {
            timestamp: 0,
            which,
            button,
        };
        assert!(!input.handle_event(&down(Pad::DPadDown)));
        assert!(!input.handle_event(&down(Pad::Guide)));
        assert!(input.handle_event(&key_down(Keycode::F10)));
        assert!(input.is_open());
        input.take_events();
        assert!(input.handle_event(&down(Pad::DPadUp)));
        assert_eq!(
            input.take_events(),
            [true, false].map(|pressed| InputEvent::Key {
                key: Some(egui::Key::Tab),
                scancode: None,
                modifiers: egui::Modifiers::SHIFT,
                pressed,
                repeat: false,
            })
        );
        assert!(input.handle_event(&down(Pad::East)));
        assert!(input.is_open()); // pad back is handled by the raw remap feed
        assert!(input.handle_event(&key_down(Keycode::Escape)));
        assert!(!input.is_open());
        assert!(input.handle_event(&up(Pad::DPadUp)));
        assert!(input.handle_event(&up(Pad::East)));
        assert!(!input.handle_event(&up(Pad::South)));
    }

    #[test]
    fn closed_overlay_passes_everything_but_the_toggle() {
        let mut input = OverlayInput::default();
        assert!(!input.handle_event(&key_down(Keycode::A)));
        assert!(input.handle_event(&key_down(Keycode::F10)));
        assert!(input.is_open());
        assert!(input.handle_event(&key_down(Keycode::A)));
        assert!(input.handle_event(&key_down(Keycode::Escape)));
        assert!(!input.is_open());
        assert!(!input.handle_event(&key_down(Keycode::A)));
    }
}
