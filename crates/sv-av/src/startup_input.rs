//! Keyboard/mouse transport for the existing native SDL window.

use std::ffi::{CStr, c_void};

use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::{Mod, Scancode};
use sdl3::mouse::{MouseButton, MouseWheelDirection};
use sdl3::video::Window;

use sv_core::startup_core_win32::{GetModuleHandleA, GetProcAddress};

#[repr(C)]
#[derive(Default)]
struct KeyboardSample {
    code: u16,
    pressed: bool,
    led: u32,
    reset: bool,
    connection_change: bool,
    connected: bool,
}

#[repr(C)]
#[derive(Default)]
struct MouseSample {
    x: i32,
    y: i32,
    counts_x: i32,
    counts_y: i32,
    wheel: i32,
    tilt: i32,
    button: u32,
    pressed: bool,
    reset: bool,
    connection_change: bool,
    connected: bool,
}

const _: () = {
    assert!(std::mem::size_of::<KeyboardSample>() == 12);
    assert!(std::mem::offset_of!(KeyboardSample, led) == 4);
    assert!(std::mem::size_of::<MouseSample>() == 32);
    assert!(std::mem::offset_of!(MouseSample, pressed) == 28);
};

type PublishKeyboard = unsafe extern "C" fn(&KeyboardSample);
type PublishMouse = unsafe extern "C" fn(&MouseSample);
type Query = unsafe extern "C" fn() -> bool;

fn export(module: &CStr, name: &CStr) -> Option<*const c_void> {
    // The pinned relinker keeps host providers loaded for the title lifetime.
    unsafe {
        let module = GetModuleHandleA(module.as_ptr());
        if module.is_null() {
            return None;
        }
        let address = GetProcAddress(module, name.as_ptr());
        (!address.is_null()).then_some(address)
    }
}

macro_rules! bind {
    ($module:literal, $name:literal, $ty:ty) => {
        export($module, $name).map(|p| unsafe { std::mem::transmute::<*const c_void, $ty>(p) })
    };
}

/// Keep the independently consumed desktop providers alive; pad input belongs
/// solely to sv-input and is never published through libScePad.
pub struct StartupDesktop {
    keyboard: Option<PublishKeyboard>,
    mouse: Option<PublishMouse>,
    modal: Option<Query>,
    mouse_open: Option<Query>,
    window_id: u32,
    focused: bool,
    closed: bool,
    ui_capture: bool,
    mouse_remainder: [f32; 2],
}

impl StartupDesktop {
    pub fn new(window: &Window) -> Self {
        let input = Self {
            keyboard: bind!(c"libSceKeyboard.prx", c"+MeGSDYhP+k", PublishKeyboard),
            mouse: bind!(
                c"libSceMouse.prx",
                c"MousePublishInput_nid_no_patch",
                PublishMouse
            ),
            modal: bind!(c"libSceIme.prx", c"12EC9ManV48", Query),
            mouse_open: bind!(c"libSceMouse.prx", c"MouseIsOpen_nid_no_patch", Query),
            window_id: window.id(),
            focused: window.has_input_focus(),
            closed: false,
            ui_capture: false,
            mouse_remainder: [0.0; 2],
        };
        if input.focused {
            input.connect_desktop();
        }
        input
    }

    pub fn set_ui_capture(&mut self, capture: bool) {
        if capture && !self.ui_capture {
            self.reset_desktop(false);
        }
        self.ui_capture = capture;
    }

    pub fn handle_event(&mut self, event: &Event) {
        if self.closed {
            return;
        }
        match *event {
            Event::Window {
                window_id,
                win_event,
                ..
            } if window_id == self.window_id => match win_event {
                WindowEvent::FocusGained => {
                    self.focused = true;
                    self.connect_desktop();
                }
                WindowEvent::FocusLost => {
                    self.focused = false;
                    self.reset_desktop(false);
                }
                WindowEvent::CloseRequested => self.close(),
                _ => {}
            },
            _ if self.focused && !self.ui_capture
                && event.get_window_id() == Some(self.window_id)
                && !self.modal.is_some_and(|query| unsafe { query() }) =>
            {
                self.desktop(event)
            }
            _ => {}
        }
    }

    fn connect_desktop(&self) {
        unsafe {
            if let Some(publish) = self.keyboard {
                publish(&KeyboardSample {
                    connected: true,
                    connection_change: true,
                    ..Default::default()
                });
            }
            if let Some(publish) = self.mouse {
                publish(&MouseSample {
                    connected: true,
                    connection_change: true,
                    ..Default::default()
                });
            }
        }
    }

    fn reset_desktop(&mut self, disconnect: bool) {
        self.mouse_remainder = [0.0; 2];
        unsafe {
            if let Some(publish) = self.keyboard {
                publish(&KeyboardSample {
                    reset: true,
                    connection_change: disconnect,
                    ..Default::default()
                });
            }
            if let Some(publish) = self.mouse {
                publish(&MouseSample {
                    reset: true,
                    connection_change: disconnect,
                    ..Default::default()
                });
            }
        }
    }

    fn desktop(&mut self, event: &Event) {
        match *event {
            Event::KeyDown {
                scancode: Some(code),
                keymod,
                repeat: false,
                ..
            }
            | Event::KeyUp {
                scancode: Some(code),
                keymod,
                repeat: false,
                ..
            } if code as u16 > 0 && code as u16 <= Scancode::RGui as u16 => {
                if let Some(publish) = self.keyboard {
                    let led = u32::from(keymod.contains(Mod::NUMMOD))
                        | (u32::from(keymod.contains(Mod::CAPSMOD)) << 1)
                        | (u32::from(keymod.contains(Mod::SCROLLMOD)) << 2);
                    unsafe {
                        publish(&KeyboardSample {
                            code: code as u16,
                            pressed: matches!(event, Event::KeyDown { .. }),
                            led,
                            ..Default::default()
                        });
                    }
                }
            }
            _ => {
                let Some(publish) = self.mouse else { return };
                let mut sample = MouseSample::default();
                match *event {
                    Event::MouseMotion { xrel, yrel, .. } => {
                        let [x, y] = std::array::from_fn(|index| {
                            let exact = [xrel, yrel][index] + self.mouse_remainder[index];
                            self.mouse_remainder[index] = exact.fract();
                            exact as i32
                        });
                        sample.x = x;
                        sample.y = y;
                        sample.counts_x = x;
                        sample.counts_y = y;
                    }
                    Event::MouseButtonDown { mouse_btn, .. }
                    | Event::MouseButtonUp { mouse_btn, .. } => {
                        sample.button = match mouse_btn {
                            MouseButton::Left => 1,
                            MouseButton::Right => 2,
                            MouseButton::Middle => 4,
                            _ => return,
                        };
                        sample.pressed = matches!(event, Event::MouseButtonDown { .. });
                    }
                    Event::MouseWheel {
                        integer_x,
                        integer_y,
                        direction,
                        ..
                    } => {
                        let sign = if direction == MouseWheelDirection::Flipped {
                            -1
                        } else {
                            1
                        };
                        sample.wheel = integer_y.saturating_mul(sign);
                        sample.tilt = integer_x.saturating_mul(sign);
                    }
                    _ => return,
                }
                unsafe { publish(&sample) };
            }
        }
    }

    /// Call after draining this window's events. SDL owns event pumping.
    pub fn finish_pump(&mut self, window: &Window) {
        let mouse_wanted =
            self.focused && !self.closed && !self.ui_capture && self.mouse_open.is_some_and(|query| unsafe { query() });
        unsafe {
            use sdl3::sys::mouse::{
                SDL_GetWindowRelativeMouseMode, SDL_SetWindowRelativeMouseMode,
            };
            if SDL_GetWindowRelativeMouseMode(window.raw()) != mouse_wanted {
                SDL_SetWindowRelativeMouseMode(window.raw(), mouse_wanted);
                self.mouse_remainder = [0.0; 2];
            }
        }
    }

    /// Call on the SDL main thread before destroying the window.
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.reset_desktop(true);
    }
}
