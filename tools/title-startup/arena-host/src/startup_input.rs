//! SDL3 input for the native window, fed into the pinned AnyPS5 providers.
//! Keep one instance beside the window and dispatch events from its existing
//! main-thread pump. The providers own title handles, queues and guest copies.

use std::ffi::{CStr, c_void};

use sdl3::event::{Event, WindowEvent};
use sdl3::gamepad::{Axis, Button, Gamepad, GamepadType};
use sdl3::joystick::JoystickId;
use sdl3::keyboard::{Mod, Scancode};
use sdl3::mouse::{MouseButton, MouseWheelDirection};
use sdl3::video::Window;

use crate::startup_core_win32::{GetModuleHandleA, GetProcAddress};

const PORTS: usize = 4;
const AXES: [Axis; 6] = [
    Axis::LeftX,
    Axis::LeftY,
    Axis::RightX,
    Axis::RightY,
    Axis::TriggerLeft,
    Axis::TriggerRight,
];
// AnyPS5 PadInput.cpp DefaultControllerButtons and PadInputTypes.hpp.
const BUTTONS: [(Button, u32); 15] = [
    (Button::South, 0x4000),
    (Button::East, 0x2000),
    (Button::West, 0x8000),
    (Button::North, 0x1000),
    (Button::Back, 0x100000),
    (Button::Start, 0x0008),
    (Button::LeftStick, 0x0002),
    (Button::RightStick, 0x0004),
    (Button::LeftShoulder, 0x0400),
    (Button::RightShoulder, 0x0800),
    (Button::DPadUp, 0x0010),
    (Button::DPadRight, 0x0020),
    (Button::DPadDown, 0x0040),
    (Button::DPadLeft, 0x0080),
    (Button::Touchpad, 0x100000),
];

// Host publisher records at AnyPS5 184c5100, with Win64 calling conventions.
// Guest-facing PadData, KeyboardData and MouseData stay in the providers.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Touch {
    active: bool,
    x: u16,
    y: u16,
    id: u8,
}

#[repr(C)]
struct PadSample {
    buttons: u32,
    sticks: [u8; 4],
    triggers: [u8; 2],
    touch_left: bool,
    touch_right: bool,
    has_motion: bool,
    accel: [f32; 3],
    gyro: [f32; 3],
    touch: [Touch; 2],
    kind: u8,
    intercepted: bool,
}

impl PadSample {
    fn neutral(kind: u8) -> Self {
        Self {
            buttons: 0,
            sticks: [128; 4],
            triggers: [0; 2],
            touch_left: false,
            touch_right: false,
            has_motion: false,
            accel: [0.0, 9.80665, 0.0],
            gyro: [0.0; 3],
            touch: [Touch::default(); 2],
            kind,
            intercepted: false,
        }
    }
}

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
    assert!(std::mem::size_of::<Touch>() == 8);
    assert!(std::mem::size_of::<PadSample>() == 60);
    assert!(std::mem::offset_of!(PadSample, accel) == 16);
    assert!(std::mem::offset_of!(PadSample, kind) == 56);
    assert!(std::mem::size_of::<KeyboardSample>() == 12);
    assert!(std::mem::offset_of!(KeyboardSample, led) == 4);
    assert!(std::mem::size_of::<MouseSample>() == 32);
    assert!(std::mem::offset_of!(MouseSample, pressed) == 28);
};

type PublishPad = unsafe extern "C-unwind" fn(i32, &PadSample);
type ConnectPad = unsafe extern "C" fn(i32, bool);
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

struct Pad {
    id: JoystickId,
    handle: Gamepad,
    buttons: [bool; BUTTONS.len()],
    axes: [i16; AXES.len()],
}

impl Pad {
    fn refresh(&mut self) {
        self.buttons = BUTTONS.map(|(button, _)| self.handle.button(button));
        self.axes = AXES.map(|axis| self.handle.axis(axis));
    }

    fn sample(&self) -> PadSample {
        let kind = match self.handle.r#type() {
            GamepadType::PS5 => 1,
            GamepadType::PS4 => 2,
            _ => 3,
        };
        let mut sample = PadSample::neutral(kind);
        let mut simulated_touch = false;
        for ((button, mask), pressed) in BUTTONS.into_iter().zip(self.buttons) {
            if pressed && (button != Button::Back || kind == 3) {
                sample.buttons |= mask;
                simulated_touch |= button == Button::Back;
            }
        }
        if self.handle.touchpads_count() != 0 {
            for (finger, touch) in sample.touch.iter_mut().enumerate() {
                let (mut active, mut x, mut y) = (false, 0.0, 0.0);
                let read = unsafe {
                    sdl3::sys::gamepad::SDL_GetGamepadTouchpadFinger(
                        self.handle.raw(),
                        0,
                        finger as i32,
                        &mut active,
                        &mut x,
                        &mut y,
                        std::ptr::null_mut(),
                    )
                };
                if read && active {
                    *touch = Touch {
                        active,
                        x: (x.clamp(0.0, 1.0) * 1919.0) as u16,
                        y: (y.clamp(0.0, 1.0) * 1079.0) as u16,
                        id: 0,
                    };
                }
            }
        }
        if simulated_touch && !sample.touch.iter().any(|touch| touch.active) {
            sample.touch[0] = Touch {
                active: true,
                x: 960,
                y: 540,
                id: 0,
            };
        }
        let [lx, ly, rx, ry, l2, r2] = self.axes.map(i32::from);
        sample.sticks = [lx, ly, rx, ry].map(|axis| (((axis + 32768) * 255 + 32767) / 65535) as u8);
        sample.triggers = [l2, r2].map(|axis| ((axis.max(0) * 255 + 16383) / 32767) as u8);
        for (mask, trigger) in [0x100, 0x200].into_iter().zip(sample.triggers) {
            if trigger != 0 {
                sample.buttons |= mask;
            }
        }
        sample
    }
}

/// Tie this to the lifetime of the SDL window and its main-thread event pump.
pub(crate) struct StartupInput {
    pads: [Option<Pad>; PORTS],
    gamepads: sdl3::GamepadSubsystem,
    publish_pad: PublishPad,
    connect_pad: ConnectPad,
    keyboard: Option<PublishKeyboard>,
    mouse: Option<PublishMouse>,
    modal: Option<Query>,
    mouse_open: Option<Query>,
    window_id: u32,
    focused: bool,
    closed: bool,
    port0_requires_pad: bool,
    mouse_remainder: [f32; 2],
}

impl StartupInput {
    pub(crate) fn new(sdl: &sdl3::Sdl, window: &Window) -> anyhow::Result<Self> {
        use anyhow::Context;
        anyhow::ensure!(
            unsafe { sdl3::sys::init::SDL_IsMainThread() },
            "startup input must be created on the SDL main thread"
        );
        let publish_pad = bind!(c"libScePad.prx", c"KTIw9yV5T+U", PublishPad)
            .context("pinned libScePad PadPublishInputForPort export is unavailable")?;
        let connect_pad = bind!(c"libScePad.prx", c"tidpjiUgBwU", ConnectPad)
            .context("pinned libScePad PadSetPortConnected export is unavailable")?;
        let mut input = Self {
            pads: std::array::from_fn(|_| None),
            gamepads: sdl.gamepad()?,
            publish_pad,
            connect_pad,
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
            port0_requires_pad: match std::env::var("ANYPS5_PAD_PORT0_STATE") {
                Ok(mode) if mode == "controller" => true,
                Ok(mode) if mode != "default" => anyhow::bail!("invalid ANYPS5_PAD_PORT0_STATE"),
                _ => false,
            },
            mouse_remainder: [0.0; 2],
        };
        input.discover()?;
        if input.pads[0].is_none() {
            unsafe { (input.connect_pad)(0, !input.port0_requires_pad) };
        }
        if input.focused {
            input.connect_desktop();
        }
        Ok(input)
    }

    fn discover(&mut self) -> anyhow::Result<()> {
        for id in self.gamepads.gamepads()? {
            if self.pads.iter().flatten().any(|pad| pad.id == id) {
                continue;
            }
            let Some(port) = self.pads.iter().position(Option::is_none) else {
                break;
            };
            let Ok(handle) = self.gamepads.open(id) else {
                continue; // An enumerated device may have disappeared.
            };
            let mut pad = Pad {
                id,
                handle,
                buttons: [false; BUTTONS.len()],
                axes: [0; AXES.len()],
            };
            pad.refresh();
            self.pads[port] = Some(pad);
            self.publish(port);
            unsafe { (self.connect_pad)(port as i32, true) };
        }
        Ok(())
    }

    fn publish(&self, port: usize) {
        let captured = self.modal.is_some_and(|query| unsafe { query() });
        let sample = self.pads[port]
            .as_ref()
            .map_or_else(|| PadSample::neutral(0), Pad::sample);
        let sample = if captured {
            PadSample {
                intercepted: true,
                ..PadSample::neutral(sample.kind)
            }
        } else {
            sample
        };
        unsafe { (self.publish_pad)(port as i32, &sample) };
    }

    fn disconnect(&mut self, port: usize) {
        if self.pads[port].take().is_some() {
            unsafe {
                (self.connect_pad)(port as i32, port == 0 && !self.port0_requires_pad);
                // Clear any unread press latch before a device can reuse the port.
                let neutral = PadSample::neutral(0);
                (self.publish_pad)(
                    port as i32,
                    &PadSample {
                        intercepted: true,
                        ..neutral
                    },
                );
                (self.publish_pad)(port as i32, &PadSample::neutral(0));
            }
        }
    }

    pub(crate) fn handle_event(&mut self, event: &Event) -> anyhow::Result<()> {
        if self.closed {
            return Ok(());
        }
        match *event {
            Event::GamepadAdded { .. } => self.discover()?,
            Event::GamepadRemoved { which, .. } => {
                if let Some(port) = self.port(which) {
                    self.disconnect(port);
                    self.discover()?;
                }
            }
            Event::GamepadRemapped { which, .. } => {
                if let Some(port) = self.port(which) {
                    self.pads[port].as_mut().unwrap().refresh();
                    self.publish(port);
                }
            }
            Event::GamepadAxisMotion {
                which, axis, value, ..
            } => {
                if let Some(port) = self.port(which)
                    && let Some(index) = AXES.iter().position(|&a| a == axis)
                {
                    self.pads[port].as_mut().unwrap().axes[index] = value;
                    self.publish(port);
                }
            }
            Event::GamepadButtonDown { which, button, .. }
            | Event::GamepadButtonUp { which, button, .. } => {
                if let Some(port) = self.port(which)
                    && let Some(index) = BUTTONS.iter().position(|&(b, _)| b == button)
                {
                    self.pads[port].as_mut().unwrap().buttons[index] =
                        matches!(event, Event::GamepadButtonDown { .. });
                    self.publish(port);
                }
            }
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
            _ if self.focused
                && event.get_window_id() == Some(self.window_id)
                && !self.modal.is_some_and(|query| unsafe { query() }) =>
            {
                self.desktop(event)
            }
            _ => {}
        }
        Ok(())
    }

    fn port(&self, id: JoystickId) -> Option<usize> {
        self.pads
            .iter()
            .position(|pad| pad.as_ref().is_some_and(|pad| pad.id == id))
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
    pub(crate) fn finish_pump(&mut self, window: &Window) {
        let mouse_wanted =
            self.focused && !self.closed && self.mouse_open.is_some_and(|query| unsafe { query() });
        unsafe {
            use sdl3::sys::mouse::{
                SDL_GetWindowRelativeMouseMode, SDL_SetWindowRelativeMouseMode,
            };
            if SDL_GetWindowRelativeMouseMode(window.raw()) != mouse_wanted {
                SDL_SetWindowRelativeMouseMode(window.raw(), mouse_wanted);
                self.mouse_remainder = [0.0; 2];
            }
        }
        for port in 0..PORTS {
            if self.pads[port].is_some() {
                self.publish(port);
            }
        }
    }

    /// Call on the SDL main thread before destroying the window.
    pub(crate) fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.reset_desktop(true);
        for port in 0..PORTS {
            self.disconnect(port);
        }
    }
}
