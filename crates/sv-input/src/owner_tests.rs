use super::*;
use crate::{guest, read, read_raw, set_lightbar, set_vibration, sv_input_read};
use sdl3::sys::{gamepad as gp, joystick as joy};
use std::ffi::{CStr, c_void};
use std::sync::atomic::AtomicU32;

fn test_identity(path: &str, serial: Option<&str>) -> DeviceIdentity {
    DeviceIdentity {
        guid: "same-model".into(),
        serial: serial.map(str::to_owned),
        class: 1,
        path: Some(path.into()),
        name: "same-name".into(),
    }
}

#[test]
fn binds_first_present_and_prefers_stable_serial_over_transport_path() {
    let mut bindings = Bindings::default();
    let a_usb = test_identity("usb", Some("00-ab"));
    let b = test_identity("different", Some("00-bc"));
    let a_bt = test_identity("bluetooth", Some("00-AB"));
    assert_eq!(bindings.bind(&a_usb).map(|p| p.0), Some(0));
    assert_eq!(bindings.bind(&b).map(|p| p.0), Some(1));
    bindings.remove(0);
    assert_eq!(
        bindings.bind(&test_identity("third", None)).map(|p| p.0),
        Some(2)
    );
    assert_eq!(bindings.bind(&a_bt).map(|p| p.0), Some(0));
    assert_eq!(bindings.occupied, [true, true, true, false]);
}

#[test]
fn axis_mapping_uses_ps5_orientation_and_exact_endpoints() {
    assert_eq!([i16::MIN, 0, i16::MAX].map(stick), [0, 128, 255]);
    assert_eq!([-1, 0, 16_384, i16::MAX].map(trigger), [0, 0, 128, 255]);
    assert_eq!(
        BUTTONS[..4],
        [
            (Button::South, 0x4000),
            (Button::East, 0x2000),
            (Button::West, 0x8000),
            (Button::North, 0x1000)
        ]
    );
}

static RUMBLE: AtomicU32 = AtomicU32::new(0);
static RGB: AtomicU32 = AtomicU32::new(0);
unsafe extern "C" fn did_rumble(_: *mut c_void, low: u16, high: u16) -> bool {
    RUMBLE.store(u32::from(low) << 16 | u32::from(high), Ordering::Relaxed);
    true
}
unsafe extern "C" fn did_led(_: *mut c_void, r: u8, g: u8, b: u8) -> bool {
    RGB.store(u32::from_be_bytes([0, r, g, b]), Ordering::Relaxed);
    true
}

struct Virtual(joy::SDL_JoystickID);
impl Virtual {
    fn attach(product: u16, name: &'static CStr) -> Self {
        let desc = joy::SDL_VirtualJoystickDesc {
            r#type: joy::SDL_JOYSTICK_TYPE_GAMEPAD.0 as u16,
            vendor_id: 0xf00d,
            product_id: product,
            naxes: 6,
            nbuttons: gp::SDL_GAMEPAD_BUTTON_COUNT.0 as u16,
            axis_mask: 0x3f,
            button_mask: (1 << gp::SDL_GAMEPAD_BUTTON_COUNT.0) - 1,
            name: name.as_ptr(),
            Rumble: Some(did_rumble),
            SetLED: Some(did_led),
            ..Default::default()
        };
        let id = unsafe { joy::SDL_AttachVirtualJoystick(&desc) };
        assert_ne!(id.0, 0, "{}", sdl3::get_error());
        Self(id)
    }

    fn id(&self) -> JoystickId {
        JoystickId::new(self.0.0)
    }
}
impl Drop for Virtual {
    fn drop(&mut self) {
        assert!(unsafe { joy::SDL_DetachVirtualJoystick(self.0) });
    }
}

fn pump(input: &mut InputOwner, pump: &mut sdl3::EventPump) {
    for event in pump.poll_iter() {
        input.handle_event(&event, false);
    }
    input.finish_pump();
}

#[test]
fn virtual_launch_pads_are_connected_on_first_abi_read_then_hotplug_rebinds() {
    // Do not admit unrelated physical gamepads on the machine running this test.
    sdl3::hint::set(
        "SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT",
        "0xf00d/0x0111,0xf00d/0x0222,0xf00d/0x0333",
    );
    let sdl = sdl3::init().unwrap();
    let _joystick_subsystem = sdl.joystick().unwrap();
    let a = Virtual::attach(0x0111, c"SV test pad A");
    let b = Virtual::attach(0x0222, c"SV test pad B");
    const TEST_USER: i32 = 4242;
    assert!(guest::bind_kyty_user_ids([TEST_USER, 4498, 4754, 5010]));
    let mut input = InputOwner::new(&sdl).unwrap();
    // Deliberately do not create or invoke a pump before the first read.
    let mut state = SvPadState::NEUTRAL;
    assert_eq!(unsafe { sv_input_read(0, &mut state) }, 0);
    assert_eq!(
        (state.version, state.connected, state.connect_generation),
        (1, 1, 1)
    );
    assert_eq!(input.port(a.id()), Some(0));
    assert_eq!(input.port(b.id()), Some(1));
    assert_eq!(read_raw(1).unwrap().connected, 1);
    assert_eq!(unsafe { sv_input_read(-1, &mut state) }, -1);
    assert_eq!(unsafe { sv_input_read(0, std::ptr::null_mut()) }, -1);
    let mut launch_user = -1;
    assert_eq!(unsafe { guest::user_get_initial_user(&mut launch_user) }, 0);
    assert_eq!(launch_user, TEST_USER);
    let mut login_users = [-1; 4];
    assert_eq!(
        unsafe { guest::user_get_login_user_id_list(&mut login_users) },
        0
    );
    assert_eq!(login_users, [TEST_USER, 4498, -1, -1]);
    assert_eq!(guest::pad_open(4498, 0, 0, std::ptr::null()), 2);
    assert!(guest::pad_open(TEST_USER + 1, 0, 0, std::ptr::null()) < 0);
    assert!(guest::pad_open(4754, 0, 0, std::ptr::null()) < 0);
    let mut guest_data = [0xffu8; 0x78];
    let handle = guest::pad_open(crate::user_for_port(0), 0, 0, std::ptr::null());
    assert_eq!(handle, 1);
    assert_eq!(
        unsafe { guest::pad_read_state(handle, guest_data.as_mut_ptr()) },
        0
    );
    assert_eq!((guest_data[0x4c], guest_data[0x68]), (1, 1));
    let mut user_event = [-1; 2];
    assert_eq!(unsafe { guest::user_get_event(&mut user_event) }, 0);
    assert_eq!(user_event, [0, TEST_USER]);
    assert_ne!(unsafe { guest::user_get_event(&mut user_event) }, 0);

    // The title's later startup listener needs the edge, not another connected sample.
    let launch = read_raw(0).unwrap();
    guest::arm_startup_pad_login();
    assert_ne!(unsafe { guest::user_get_event(std::ptr::null_mut()) }, 0);
    assert_eq!(unsafe { guest::user_get_event(&mut user_event) }, 0);
    assert_eq!(user_event, [0, TEST_USER]);
    guest::arm_startup_pad_login();
    assert_ne!(unsafe { guest::user_get_event(&mut user_event) }, 0);
    assert_eq!(read_raw(0).unwrap(), launch);
    assert_eq!(read(0).unwrap().buttons, 0);

    let mut events = sdl.event_pump().unwrap();
    let j = unsafe { joy::SDL_GetJoystickFromID(a.0) };
    assert!(!j.is_null());
    unsafe {
        assert!(joy::SDL_SetJoystickVirtualButton(
            j,
            gp::SDL_GAMEPAD_BUTTON_SOUTH.0,
            true
        ));
        assert!(joy::SDL_SetJoystickVirtualAxis(
            j,
            gp::SDL_GAMEPAD_AXIS_LEFTY.0,
            i16::MIN
        ));
        assert!(joy::SDL_SetJoystickVirtualAxis(
            j,
            gp::SDL_GAMEPAD_AXIS_RIGHT_TRIGGER.0,
            i16::MAX
        ));
    }
    assert_eq!(set_vibration(0, 32, 96), 0);
    assert_eq!(set_lightbar(0, 8, 16, 24), 0);
    pump(&mut input, &mut events);
    let raw = read_raw(0).unwrap();
    assert_eq!(raw.buttons, 0x4000 | 0x0200);
    assert_eq!((raw.ly, raw.r2), (0, 255));
    assert_eq!(
        RUMBLE.load(Ordering::Relaxed),
        (32 * 257) << 16 | (96 * 257)
    );
    assert_eq!(RGB.load(Ordering::Relaxed), 0x081018);
    input.set_remap_transform(Some(|identity, pad| {
        assert!(!identity.guid.is_empty());
        if pad.buttons & mask::CROSS != 0 {
            pad.buttons = (pad.buttons & !mask::CROSS) | mask::CIRCLE;
        }
    }));
    assert_eq!(read(0).unwrap().buttons, 0x2000 | 0x0200);
    assert_eq!(read_raw(0).unwrap(), raw);

    let remap = sv_input_remap::global();
    let original = remap.current();
    remap.edit(|set| {
        set.default
            .buttons
            .bind_output(mask::SQUARE, mask::CROSS, false);
        set.default.buttons.unbind_output(mask::OPTIONS);
    });
    input.set_remap_transform(None);
    pump(&mut input, &mut events);
    assert_eq!(read_raw(0).unwrap().buttons & mask::CROSS, mask::CROSS);
    assert_eq!(read(0).unwrap().buttons & mask::SQUARE, mask::SQUARE);
    let chord = [
        gp::SDL_GAMEPAD_BUTTON_LEFT_STICK,
        gp::SDL_GAMEPAD_BUTTON_RIGHT_STICK,
        gp::SDL_GAMEPAD_BUTTON_START,
    ];
    for key in chord {
        assert!(unsafe { joy::SDL_SetJoystickVirtualButton(j, key.0, true) });
    }
    pump(&mut input, &mut events);
    assert!(remap.take_toggle_request());
    assert_eq!(read(0).unwrap().buttons, 0); // before the menu has even opened
    remap.set_overlay_open(true);
    input.set_ui_capture(true);
    assert_eq!(read(0).unwrap().connected, 1);
    assert_eq!(read(0).unwrap().ly, 128);
    assert!(read_raw(0).unwrap().buttons & mask::OPTIONS != 0);
    remap.set_overlay_open(false);
    input.set_ui_capture(false);
    pump(&mut input, &mut events);
    assert_eq!(read(0).unwrap().buttons, 0);
    assert!(!remap.take_toggle_request());
    remap.replace((*original).clone());

    drop(a);
    let c = Virtual::attach(0x0333, c"SV test pad C");
    pump(&mut input, &mut events);
    assert_eq!(read_raw(0).unwrap().connected, 0);
    assert_eq!(input.port(b.id()), Some(1));
    assert_eq!(input.port(c.id()), Some(2));
    assert_eq!(unsafe { guest::user_get_event(&mut user_event) }, 0);
    assert_eq!(user_event, [1, TEST_USER]);
    let a = Virtual::attach(0x0111, c"SV test pad A");
    pump(&mut input, &mut events);
    let rebound = read_raw(0).unwrap();
    assert_eq!(input.port(a.id()), Some(0));
    assert!(rebound.connect_generation > raw.connect_generation);
    assert_eq!((rebound.connected, rebound.buttons), (1, 0));
    assert_eq!(unsafe { guest::user_get_event(&mut user_event) }, 0);
    assert_eq!(user_event, [0, TEST_USER]);
}
