//! SDL3 input for the overlay.
//!
//! F10 (or Insert) toggles the panel; Escape closes it. While the panel is open the overlay
//! consumes mouse and keyboard events (`handle_event` returns `true`) so the title never sees
//! them; while it is closed every event passes through untouched except the toggle keys.

use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::Keycode;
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
    Left,
    /// A key went down while the panel is open (SDL scancode), for the Controls page capture.
    Key(u32),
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
    /// The Controls page is waiting for a key: Escape cancels that, it does not close the panel.
    capturing: bool,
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

    pub fn set_capturing(&mut self, capturing: bool) {
        self.capturing = capturing;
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
                        self.pending.push(InputEvent::Key(41));
                    }
                } else {
                    self.set_open(false);
                }
                true
            }
            Event::KeyDown {
                scancode: Some(scancode),
                repeat: false,
                ..
            } if self.open => {
                self.pending.push(InputEvent::Key(*scancode as i32 as u32));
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
            Event::KeyDown { .. } | Event::KeyUp { .. } => self.open,
            _ => false,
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
