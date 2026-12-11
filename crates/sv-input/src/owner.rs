use sv_input_remap::{DeviceClass, DeviceId, DeviceInfo, KbmState, PadSample};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use sdl3::event::{Event, WindowEvent};
use sdl3::gamepad::{Axis, Button, Gamepad, GamepadType};
use sdl3::joystick::JoystickId;
use sdl3::sensor::SensorType;

use crate::{
    PORTS, SvPadState, mask,
    script::Script,
    shared::{self, Command, Recording},
};

const GRAVITY: f32 = 9.80665;
const BUTTONS: [(Button, u32); 14] = [
    (Button::South, mask::CROSS),
    (Button::East, mask::CIRCLE),
    (Button::West, mask::SQUARE),
    (Button::North, mask::TRIANGLE),
    (Button::Start, mask::OPTIONS),
    (Button::LeftStick, mask::L3),
    (Button::RightStick, mask::R3),
    (Button::LeftShoulder, mask::L1),
    (Button::RightShoulder, mask::R1),
    (Button::DPadUp, mask::UP),
    (Button::DPadRight, mask::RIGHT),
    (Button::DPadDown, mask::DOWN),
    (Button::DPadLeft, mask::LEFT),
    (Button::Touchpad, mask::TOUCHPAD),
];

/// Stable SDL identity used at the raw-to-remapped transform seam.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceIdentity {
    pub guid: String,
    pub serial: Option<String>,
    pub class: u8,
    path: Option<String>,
    name: String,
}

impl DeviceIdentity {
    fn score(&self, old: &Self) -> u8 {
        if self.class != old.class {
            return 0;
        }
        if let (Some(a), Some(b)) = (&self.serial, &old.serial) {
            return if a.eq_ignore_ascii_case(b) { 3 } else { 0 };
        }
        if let (Some(a), Some(b)) = (&self.path, &old.path) {
            return if a.eq_ignore_ascii_case(b) { 2 } else { 0 };
        }
        u8::from(self.guid == old.guid && self.name == old.name)
    }
}

#[derive(Default)]
struct Bindings {
    occupied: [bool; PORTS],
    known: Vec<(DeviceIdentity, usize)>,
}

impl Bindings {
    fn bind(&mut self, identity: &DeviceIdentity) -> Option<(usize, usize)> {
        let mut best = 0;
        let mut found = None;
        for (i, (old, _)) in self.known.iter().enumerate() {
            let score = identity.score(old);
            if score > best {
                best = score;
                found = Some(i);
            } else if score == best {
                found = None;
            } // ambiguous devices without unique IDs
        }
        // A GUID is a model identifier, not a physical unit identifier. An
        // otherwise indistinguishable pad cannot claim a live unit's identity.
        if best == 1 && found.is_some_and(|i| self.occupied[self.known[i].1]) {
            found = None;
        }
        let free = |p: usize| !self.occupied[p];
        let port = found
            .map(|i| self.known[i].1)
            .filter(|&p| free(p))
            .or_else(|| {
                (0..PORTS).find(|&p| free(p) && !self.known.iter().any(|entry| entry.1 == p))
            })
            .or_else(|| (0..PORTS).find(|&p| free(p)))?;
        self.occupied[port] = true;
        let index = found.unwrap_or_else(|| {
            let i = self.known.len();
            self.known.push((identity.clone(), port));
            i
        });
        Some((port, index))
    }

    fn remove(&mut self, port: usize) {
        self.occupied[port] = false;
    }
}

fn class(gamepad: &Gamepad) -> u8 {
    match gamepad.real_type() {
        GamepadType::PS5 => 1,
        GamepadType::PS4 => 2,
        GamepadType::Xbox360 | GamepadType::XboxOne => 3,
        _ => 4,
    }
}

fn stick(value: i16) -> u8 {
    ((i32::from(value) + 32_768) >> 8) as u8
}
fn trigger(value: i16) -> u8 {
    ((i32::from(value.max(0)) * 255 + 16_383) / 32_767) as u8
}

struct Device {
    id: JoystickId,
    identity: DeviceIdentity,
    history: usize,
    handle: Gamepad,
    motion: Motion,
    rumble: [u8; 2],
    rumble_at: u64,
}

impl Device {
    fn sample(&self) -> SvPadState {
        let g = &self.handle;
        let mut s = SvPadState {
            connected: 1,
            device_class: self.identity.class,
            ..SvPadState::NEUTRAL
        };
        for (button, mask) in BUTTONS {
            if g.button(button) {
                s.buttons |= mask;
            }
        }
        let emulate_touch = self.identity.class >= 3 && g.button(Button::Back);
        if emulate_touch {
            s.buttons |= mask::TOUCHPAD;
        }
        [s.lx, s.ly, s.rx, s.ry] =
            [Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::RightY].map(|a| stick(g.axis(a)));
        [s.l2, s.r2] = [Axis::TriggerLeft, Axis::TriggerRight].map(|a| trigger(g.axis(a)));
        if s.l2 != 0 {
            s.buttons |= mask::L2;
        }
        if s.r2 != 0 {
            s.buttons |= mask::R2;
        }
        if g.touchpads_count() != 0 {
            for i in 0..g.supported_touchpad_fingers(0).min(2) {
                let (mut down, mut x, mut y) = (false, 0.0, 0.0);
                // SAFETY: the live SDL object and the output scalars are valid on this owner thread.
                let ok = unsafe {
                    sdl3::sys::gamepad::SDL_GetGamepadTouchpadFinger(
                        g.raw(),
                        0,
                        i.into(),
                        &mut down,
                        &mut x,
                        &mut y,
                        std::ptr::null_mut(),
                    )
                };
                if ok && down {
                    s.touch_x[s.touch_count as usize] = (x.clamp(0.0, 1.0) * 1919.0) as u16;
                    s.touch_y[s.touch_count as usize] = (y.clamp(0.0, 1.0) * 1079.0) as u16;
                    s.touch_count += 1;
                }
            }
        }
        if emulate_touch && s.touch_count == 0 {
            s.touch_count = 1;
            s.touch_x[0] = 960;
            s.touch_y[0] = 540;
        }
        // SDL and the referenced pad state use the same axes and rad/s; PS5
        // reports acceleration in g (AnyPS5 libScePad/src/PadState.cpp:224–252).
        s.accel = self.motion.accel.map(|a| a / GRAVITY);
        s.gyro = self.motion.gyro;
        s.orientation = self.motion.orientation;
        s
    }

    fn command(&mut self, command: Command, now: u64) {
        match command {
            Command::Vibration(large, small) => {
                if self.rumble != [large, small] {
                    self.rumble = [large, small];
                    self.rumble(now);
                }
            }
            Command::Lightbar(r, g, b) => {
                let _ = self.handle.set_led(r, g, b);
            }
            Command::Trigger(effect) if self.identity.class == 1 => {
                // SDL wraps this DualSense effect payload for its USB or Bluetooth transport.
                // SAFETY: effect is valid for this call and SDL copies it into its report.
                unsafe {
                    sdl3::sys::gamepad::SDL_SendGamepadEffect(
                        self.handle.raw(),
                        effect.as_ptr().cast(),
                        effect.len() as i32,
                    );
                }
            }
            Command::Trigger(_) => {}
        }
    }

    fn rumble(&mut self, now: u64) {
        let [large, small] = self.rumble.map(|v| u16::from(v) * 257);
        if self.handle.set_rumble(large, small, 500).is_err() {
            self.rumble = [0; 2];
        }
        self.rumble_at = now + 250_000;
    }
}

struct Motion {
    accel: [f32; 3],
    gyro: [f32; 3],
    orientation: [f32; 4],
    last_gyro_ns: Option<u64>,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            accel: [0.0, GRAVITY, 0.0],
            gyro: [0.0; 3],
            orientation: SvPadState::NEUTRAL.orientation,
            last_gyro_ns: None,
        }
    }
}
impl Motion {
    fn update(&mut self, sensor: SensorType, data: [f32; 3], ns: u64) {
        if !data.iter().all(|v| v.is_finite()) {
            return;
        }
        match sensor {
            SensorType::Accelerometer => self.accel = data,
            SensorType::Gyroscope => {
                self.gyro = data;
                let Some(before) = self.last_gyro_ns.replace(ns) else {
                    return;
                };
                let dt = ns.saturating_sub(before).min(100_000_000) as f32 * 1.0e-9;
                let [x, y, z, w] = self.orientation;
                // Gravity feedback removes slow roll/pitch drift; no absolute yaw reference.
                let [mut gx, mut gy, mut gz] = data;
                let mag = self.accel.iter().map(|a| a * a).sum::<f32>().sqrt();
                if (0.8 * GRAVITY..1.2 * GRAVITY).contains(&mag) {
                    let [ax, ay, az] = self.accel.map(|a| a / mag);
                    let [vx, vy, vz] = [
                        2.0 * (x * y + w * z),
                        1.0 - 2.0 * (x * x + z * z),
                        2.0 * (y * z - w * x),
                    ];
                    gx += (ay * vz - az * vy) * 2.0;
                    gy += (az * vx - ax * vz) * 2.0;
                    gz += (ax * vy - ay * vx) * 2.0;
                }
                let h = dt * 0.5;
                let next = [
                    x + h * (w * gx + y * gz - z * gy),
                    y + h * (w * gy + z * gx - x * gz),
                    z + h * (w * gz + x * gy - y * gx),
                    w - h * (x * gx + y * gy + z * gz),
                ];
                let norm = next.iter().map(|v| v * v).sum::<f32>().sqrt();
                if norm.is_finite() && norm > 0.0 {
                    self.orientation = next.map(|v| v / norm);
                }
            }
            _ => {}
        }
    }
}

fn kbm_event(kbm: &mut KbmState, event: &Event) {
    match *event {
        Event::KeyDown { scancode: Some(key), repeat: false, .. } => kbm.key(key as u32, true),
        Event::KeyUp { scancode: Some(key), .. } => kbm.key(key as u32, false),
        Event::MouseMotion { xrel, yrel, .. } => kbm.mouse_motion(xrel, yrel),
        Event::MouseButtonDown { mouse_btn, .. } | Event::MouseButtonUp { mouse_btn, .. } => {
            let button = mouse_btn as u8; // SDL's numbered mouse buttons (1..=5)
            if (1..=5).contains(&button) {
                kbm.mouse_button(button, matches!(event, Event::MouseButtonDown { .. }));
            }
        }
        _ => {}
    }
}

/// Engine keyboard lane: physical key transitions, by SDL scancode (USB HID usage).
fn engine_key_event(event: &Event) {
    match *event {
        Event::KeyDown { scancode: Some(key), repeat: false, .. } => crate::ime::key(key as u32, true),
        Event::KeyUp { scancode: Some(key), .. } => crate::ime::key(key as u32, false),
        _ => {}
    }
}

fn remap_device(id: &DeviceIdentity) -> DeviceInfo {
    DeviceInfo {
        id: DeviceId { guid: id.guid.clone(), serial: id.serial.clone().unwrap_or_default() },
        class: DeviceClass::from_u8(id.class),
        name: id.name.clone(),
    }
}

fn pad_sample(state: SvPadState) -> PadSample {
    PadSample { buttons: state.buttons, lx: state.lx, ly: state.ly, rx: state.rx, ry: state.ry,
        l2: state.l2, r2: state.r2 }
}

// Strength in SDL's Sony payload is packed, not byte-aligned for zone modes.
// The v2 encoder in guest.rs establishes these exact modes and offsets.
fn scale_effect(blob: &mut [u8; shared::EFFECT_SIZE], scale: f32) {
    if scale >= 1.0 { return; }
    let scaled = |force: u32| ((force as f32 * scale).round() as u32).min(8);
    for (enabled, at) in [(0x04, 10), (0x08, 21)] {
        if blob[0] & enabled == 0 { continue; }
        let effect = &mut blob[at..at + 11];
        let disable = match effect[0] {
            _ if scale == 0.0 => true,
            0x25 => {
                let force = scaled(u32::from(effect[3] & 7) + 1);
                effect[3] = force.saturating_sub(1) as u8;
                force == 0
            }
            0x21 | 0x26 => {
                let mut flags = u16::from_le_bytes([effect[1], effect[2]]);
                let old = u32::from_le_bytes(effect[3..7].try_into().unwrap());
                let mut new = 0;
                for zone in 0..10 {
                    if flags & (1 << zone) != 0 {
                        let force = scaled(((old >> (3 * zone)) & 7) + 1);
                        if force == 0 { flags &= !(1 << zone); }
                        else { new |= (force - 1) << (3 * zone); }
                    }
                }
                effect[1..3].copy_from_slice(&flags.to_le_bytes());
                effect[3..7].copy_from_slice(&new.to_le_bytes());
                flags == 0
            }
            _ => false, // opaque v1 effects: no inferred strength field
        };
        if disable { effect.fill(0); effect[0] = 5; }
    }
}

pub type RemapTransform = fn(&DeviceIdentity, &mut SvPadState);

static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Window-thread owner. The caller supplies the existing SDL event pump;
/// this type neither creates one nor consumes events from SDL itself.
pub struct InputOwner {
    pads: [Option<Device>; PORTS],
    ordered: Vec<JoystickId>,
    bindings: Bindings,
    gamepads: sdl3::GamepadSubsystem,
    raw: [SvPadState; PORTS],
    published: [SvPadState; PORTS],
    generation: [u64; PORTS],
    desktop: KbmState,
    sampled_kbm: Option<PadSample>,
    last_pump_us: u64,
    keyboard: bool,
    engine_keys: bool,
    fallback: bool,
    window: Option<u32>,
    focused: bool,
    closed: bool,
    recorder: Option<Recording>,
    pump_count: u64,
    button_trace_left: u32,
    remap: Option<RemapTransform>,
}

impl InputOwner {
    /// Configure Sony HIDAPI before initializing the SDL gamepad subsystem.
    pub fn new(sdl: &sdl3::Sdl) -> Result<Self, String> {
        if !unsafe { sdl3::sys::init::SDL_IsMainThread() } {
            return Err("input requires the SDL window thread".into());
        }
        for hint in [
            "SDL_JOYSTICK_HIDAPI",
            "SDL_JOYSTICK_HIDAPI_PS4",
            "SDL_JOYSTICK_HIDAPI_PS5",
            "SDL_JOYSTICK_ENHANCED_REPORTS",
        ] {
            sdl3::hint::set(hint, "1");
        }
        // SDL filters background joystick input before updating button/axis
        // state, not just before queueing events. These two hints are part of
        // the input contract; a normal-priority hint can silently lose to an
        // environment override. Focus below remains a desktop-only gate.
        for hint in ["SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "SDL_AUTO_UPDATE_JOYSTICKS"] {
            if !sdl3::hint::set_with_priority(hint, "1", &sdl3::hint::Hint::Override) {
                return Err(format!("cannot enable {hint}: {}", sdl3::get_error()));
            }
        }
        let keyboard = std::env::var_os("SV_INPUT_NO_KEYBOARD").is_none_or(|v| v != "1");
        let script = std::env::var_os("SV_INPUT_SCRIPT")
            .filter(|p| !p.is_empty())
            .map(|value| {
                let path = PathBuf::from(value);
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("SV_INPUT_SCRIPT {}: {e}", path.display()))?;
                Script::parse(&text).map_err(|e| format!("SV_INPUT_SCRIPT {}: {e}", path.display()))
            })
            .transpose()?;
        let fallback = keyboard || script.is_some();
        let gamepads = sdl.gamepad().map_err(|e| e.to_string())?;
        let ordered = gamepads.gamepads().map_err(|e| e.to_string())?;
        if ACTIVE.swap(true, Ordering::AcqRel) {
            return Err("SDL input already owned".into());
        }
        let script_set = script.is_some();
        shared::prepare(script);
        let recorder = std::env::var_os("SV_INPUT_RECORD")
            .filter(|p| !p.is_empty())
            .map(|value| {
                let path = PathBuf::from(value);
                Recording::open(&path)
                    .map_err(|e| format!("SV_INPUT_RECORD {}: {e}", path.display()))
            })
            .transpose()
            .inspect_err(|_| ACTIVE.store(false, Ordering::Release))?;
        let mut owner = Self {
            pads: std::array::from_fn(|_| None),
            ordered,
            bindings: Bindings::default(),
            gamepads,
            raw: [SvPadState::NEUTRAL; PORTS],
            published: [SvPadState::NEUTRAL; PORTS],
            generation: std::array::from_fn(|p| {
                shared::read_raw(p as i32).map_or(0, |s| s.connect_generation)
            }),
            desktop: KbmState::default(),
            sampled_kbm: None,
            last_pump_us: shared::clock_us(),
            keyboard,
            engine_keys: crate::ime::enabled(),
            fallback,
            window: None,
            focused: false,
            closed: false,
            recorder,
            pump_count: 0,
            button_trace_left: 64,
            remap: None,
        };
        owner.bind_waiting();
        owner.publish(); // Enumerated pads are visible even before the first SDL event pump.
        crate::guest::remember_startup_port0(owner.raw[0]);
        // One line per owner lifetime: proves the SDL input owner exists in this process and what
        // it enumerated (the title-side reads are traced separately by SV_INPUT_TRACE=1).
        eprintln!(
            "SkylineVice sv-input owner started: enumerated_gamepads={} bound_ports={:?} keyboard_fallback={} engine_keyboard={} script={} record={}",
            owner.ordered.len(),
            std::array::from_fn::<bool, PORTS, _>(|p| owner.pads[p].is_some()),
            owner.keyboard,
            owner.engine_keys,
            script_set,
            owner.recorder.is_some()
        );
        Ok(owner)
    }

    pub fn set_window(&mut self, window: &sdl3::video::Window) {
        self.window = Some(window.id());
        self.focused = window.has_input_focus();
        eprintln!(
            "SkylineVice sv-input window bound: id={} input_focus={} (keyboard fallback samples only while focused)",
            window.id(),
            self.focused
        );
    }

    /// Freeze guest controls without disconnecting devices. The raw snapshot
    /// remains available to the overlay and device lifecycle still runs.
    pub fn set_ui_capture(&mut self, captured: bool) {
        if captured {
            self.desktop.clear();
            self.sampled_kbm = None;
            crate::ime::release_all();
        }
        shared::set_captured(captured && !self.closed);
    }

    pub fn set_remap_transform(&mut self, remap: Option<RemapTransform>) {
        self.remap = remap;
        self.publish();
    }

    pub fn device_identity(&self, port: i32) -> Option<&DeviceIdentity> {
        self.pads
            .get(port as usize)?
            .as_ref()
            .map(|pad| &pad.identity)
    }

    /// Forward events from the existing window pump; set `desktop_captured`
    /// for events consumed by an overlay. Device lifecycle remains global.
    pub fn handle_event(&mut self, event: &Event, desktop_captured: bool) {
        if self.closed {
            return;
        }
        match *event {
            Event::Quit { .. } => self.close(),
            Event::GamepadAdded { which, .. } => {
                if !self.ordered.contains(&which) {
                    self.ordered.push(which);
                }
                self.bind_waiting();
                self.publish();
            }
            Event::GamepadRemoved { which, .. } => {
                self.ordered.retain(|&id| id != which);
                if let Some(port) = self.port(which) {
                    eprintln!("SkylineVice sv-input gamepad removed from port {port}");
                    self.pads[port] = None;
                    sv_input_remap::global().set_device(port, None);
                    self.bindings.remove(port);
                    self.bind_waiting();
                    self.publish();
                }
            }
            Event::GamepadButtonDown { which, button, .. }
            | Event::GamepadButtonUp { which, button, .. } => {
                // SDL has already updated the mapped device state. Sample it
                // in finish_pump, independently of focus/desktop capture.
                if self.button_trace_left != 0 && crate::guest::tracing() {
                    self.button_trace_left -= 1;
                    let down = matches!(event, Event::GamepadButtonDown { .. });
                    eprintln!(
                        "SV_INPUT_TRACE gamepad_button pump={} port={:?} button={button:?} down={down} focus={}",
                        self.pump_count + 1, self.port(which), self.focused
                    );
                }
            }
            Event::GamepadSensorUpdated {
                timestamp,
                which,
                sensor,
                data,
            } => {
                if let Some(pad) = self.port(which).and_then(|p| self.pads[p].as_mut()) {
                    pad.motion.update(sensor, data, timestamp);
                }
            }
            Event::Window {
                window_id,
                win_event,
                ..
            } if Some(window_id) == self.window => match win_event {
                WindowEvent::FocusLost => self.update_focus(false, "event"),
                WindowEvent::FocusGained => self.update_focus(true, "event"),
                WindowEvent::CloseRequested => self.close(),
                _ => {}
            },
            _ if (self.keyboard || self.engine_keys)
                && self.focused
                && event.get_window_id().is_some()
                && event.get_window_id() == self.window =>
            {
                if desktop_captured {
                    self.desktop.clear();
                    self.sampled_kbm = None;
                    crate::ime::release_all();
                } else {
                    if self.keyboard {
                        kbm_event(&mut self.desktop, event);
                    }
                    if self.engine_keys && !shared::controls_captured() {
                        engine_key_event(event);
                    }
                }
            }
            _ => {}
        }
    }

    fn port(&self, id: JoystickId) -> Option<usize> {
        self.pads
            .iter()
            .position(|p| p.as_ref().is_some_and(|p| p.id == id))
    }

    fn bind_waiting(&mut self) {
        for id in self.ordered.iter().copied() {
            if self.bindings.occupied.iter().all(|&bound| bound) {
                break;
            }
            if self.port(id).is_some() {
                continue;
            }
            let Ok(handle) = self.gamepads.open(id) else {
                continue;
            };
            let identity = DeviceIdentity {
                guid: self.gamepads.guid_for_id(id).to_string(),
                serial: handle.serial_number().filter(|v| !v.is_empty()),
                class: class(&handle),
                path: handle.path(),
                name: handle.name().unwrap_or_default(),
            };
            let Some((port, history)) = self.bindings.bind(&identity) else {
                continue;
            };
            for sensor in [SensorType::Accelerometer, SensorType::Gyroscope] {
                // SAFETY: this live gamepad is used only on the owning SDL thread.
                if unsafe { handle.has_sensor(sensor) } {
                    let _ = handle.sensor_set_enabled(sensor, true);
                }
            }
            sv_input_remap::global().set_device(port, Some(remap_device(&identity)));
            self.pads[port] = Some(Device {
                id,
                identity,
                history,
                handle,
                motion: Motion::default(),
                rumble: [0; 2],
                rumble_at: 0,
            });
            self.generation[port] += 1;
            eprintln!(
                "SkylineVice sv-input bound port {port}: {:?} class={} generation={}",
                self.pads[port].as_ref().map(|d| d.identity.name.as_str()),
                self.pads[port].as_ref().map_or(0, |d| d.identity.class),
                self.generation[port]
            );
        }
    }

    fn publish(&mut self) {
        let now = shared::clock_us();
        for port in 0..PORTS {
            let mut raw = self.pads[port]
                .as_ref()
                .map_or(SvPadState::NEUTRAL, Device::sample);
            let fallback = port == 0 && self.fallback && !self.closed && raw.connected == 0;
            if fallback && self.published[port].device_class != 5 {
                self.generation[port] += 1;
            }
            raw.connect_generation = self.generation[port];
            raw.timestamp_us = self.raw[port].timestamp_us;
            if raw != self.raw[port] {
                raw.timestamp_us = now;
            }
            let mut state = raw;
            if let Some(device) = &self.pads[port] {
                // Single physical input transform seam. Preserve the owner metadata.
                if let Some(remap) = self.remap {
                    remap(&device.identity, &mut state);
                }
                state.version = raw.version;
                state.connected = raw.connected;
                state.device_class = raw.device_class;
                state.connect_generation = raw.connect_generation;
            } else if fallback {
                state.connected = 1;
                state.device_class = 5;
            }
            let raw_pad = (raw.connected != 0).then(|| pad_sample(raw));
            let kbm = (port == 0).then_some(self.sampled_kbm).flatten();
            let map_source = raw_pad.map(|_| pad_sample(state));
            let remapped = sv_input_remap::global().process_with_source(
                port, raw_pad.as_ref(), map_source.as_ref(), kbm.as_ref(),
            );
            state.buttons = remapped.buttons;
            (state.lx, state.ly, state.rx, state.ry) = (remapped.lx, remapped.ly, remapped.rx, remapped.ry);
            (state.l2, state.r2) = (remapped.l2, remapped.r2);
            state.timestamp_us = self.published[port].timestamp_us;
            if state != self.published[port] || self.raw[port].timestamp_us != raw.timestamp_us {
                state.timestamp_us = now;
            }
            if raw != self.raw[port] || state != self.published[port] {
                shared::publish(port, raw, state);
                if port == 0 {
                    if (raw.buttons != self.raw[port].buttons
                        || state.buttons != self.published[port].buttons)
                        && crate::guest::tracing()
                    {
                        eprintln!(
                            "SV_INPUT_TRACE pad_publish pump={} focus={} captured={} raw={:#x} published={:#x}",
                            self.pump_count, self.focused, shared::controls_captured(),
                            raw.buttons, state.buttons,
                        );
                    }
                    crate::guest::physical_change(self.raw[port], raw);
                }
                self.raw[port] = raw;
                self.published[port] = state;
            }
        }
    }

    fn update_focus(&mut self, focused: bool, source: &str) {
        if !focused {
            self.desktop.clear();
            self.sampled_kbm = None;
            crate::ime::release_all();
        }
        if self.focused != focused && crate::guest::tracing() {
            eprintln!(
                "SV_INPUT_TRACE window_focus pump={} window={:?} focus={focused} source={source}",
                self.pump_count + 1,
                self.window,
            );
        }
        self.focused = focused;
    }

    /// Finish the production window pump, using its current SDL focus state as
    /// the authority before publishing keyboard/mouse. Keep event-order focus
    /// changes in handle_event; the snapshot also handles a missed transition.
    pub fn finish_window_pump(&mut self, window: &sdl3::video::Window) {
        if !self.closed && Some(window.id()) == self.window {
            let focused = window.has_input_focus();
            if self.focused != focused {
                self.update_focus(focused, "snapshot");
            }
        }
        self.finish_pump();
    }

    /// Sample and publish after the caller drains its SDL events.
    pub fn finish_pump(&mut self) {
        if self.closed {
            return;
        }
        self.pump_count += 1;
        // A Sony serial may become available only after enhanced BT reports.
        for (port, pad) in self.pads.iter_mut().enumerate().filter_map(|(p, d)| d.as_mut().map(|d| (p, d))) {
            if pad.identity.serial.is_none() {
                pad.identity.serial = pad.handle.serial_number().filter(|v| !v.is_empty());
                self.bindings.known[pad.history]
                    .0
                    .serial
                    .clone_from(&pad.identity.serial);
                if pad.identity.serial.is_some() { sv_input_remap::global().set_device(port, Some(remap_device(&pad.identity))); }
            }
        }
        let now = shared::clock_us();
        let dt = (now.saturating_sub(self.last_pump_us) as f32 * 0.000001).max(0.001);
        self.last_pump_us = now;
        self.sampled_kbm = (self.keyboard && self.focused).then(|| self.desktop.sample(&sv_input_remap::global().current().kbm, dt));
        self.publish();
        for _ in 0..256 {
            let Some(output) = shared::next_output() else {
                break;
            };
            if output.generation == self.generation[output.port]
                && let Some(pad) = &mut self.pads[output.port]
            {
                let remap = sv_input_remap::global();
                let command = match output.command {
                    Command::Vibration(large, small) => {
                        let (large, small) = remap.scale_vibration(output.port, large, small);
                        Command::Vibration(large, small)
                    }
                    Command::Lightbar(r, g, b) => {
                        let [r, g, b] = remap.lightbar(output.port, [r, g, b]);
                        Command::Lightbar(r, g, b)
                    }
                    Command::Trigger(mut effect) => {
                        scale_effect(&mut effect, remap.trigger_strength(output.port));
                        Command::Trigger(effect)
                    }
                };
                pad.command(command, now);
            }
        }
        for pad in self.pads.iter_mut().flatten() {
            if pad.rumble != [0; 2] && now >= pad.rumble_at {
                pad.rumble(now);
            }
        }
        if self.pump_count.is_power_of_two() && crate::guest::tracing() {
            eprintln!(
                "SV_INPUT_TRACE pump_complete count={} focus={} captured={} port0_bound={}",
                self.pump_count, self.focused, shared::controls_captured(), self.pads[0].is_some()
            );
        }
    }

    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.desktop.clear();
        self.sampled_kbm = None;
        crate::ime::release_all();
        self.pads = std::array::from_fn(|_| None);
        for port in 0..PORTS { sv_input_remap::global().set_device(port, None); }
        self.publish();
        shared::set_captured(false);
        self.recorder.take();
    }
}

#[cfg(test)]
#[path = "owner_tests.rs"]
mod tests;

impl Drop for InputOwner {
    fn drop(&mut self) {
        self.close();
        ACTIVE.store(false, Ordering::Release);
    }
}
