//! DLL exports: native callers use Win64 C; engine detours use PS5 SysV64.

use sv_input::{SvPadState, guest};

/// Host C ABI, called by the Kyty bridge before installing guest Pad/UserService cuts.
/// The argument order is Kyty player/SDL port 0 through 3. Returns 1 on success.
#[unsafe(no_mangle)]
pub extern "C" fn sv_input_bind_kyty_users(p0: i32, p1: i32, p2: i32, p3: i32) -> i32 {
    i32::from(guest::bind_kyty_user_ids([p0, p1, p2, p3]))
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_input_port_count() -> i32 {
    sv_input::PORT_COUNT
}

/// # Safety
/// Non-null `out` must be writable for one snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sv_input_read(port: i32, out: *mut SvPadState) -> i32 {
    // SAFETY: this wrapper forwards the identical C ABI pointer contract.
    unsafe { sv_input::sv_input_read(port, out) }
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_input_set_vibration(port: i32, large: u8, small: u8) -> i32 {
    sv_input::set_vibration(port, large, small)
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_input_set_lightbar(port: i32, r: u8, g: u8, b: u8) -> i32 {
    sv_input::set_lightbar(port, r, g, b)
}

/// # Safety
/// When a DualSense is bound and size is 47, non-null `effect` must be readable for 47 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sv_input_set_trigger_effect(
    port: i32,
    effect: *const u8,
    size: u32,
) -> i32 {
    // SAFETY: the C caller provides the specified readable effect payload.
    unsafe { sv_input::set_trigger_effect(port, effect, size) }
}

#[unsafe(no_mangle)]
pub extern "C" fn sv_input_user_for_port(port: i32) -> i32 {
    sv_input::user_for_port(port)
}

macro_rules! engine_exports {
    (safe $( $name:ident => $call:ident ($( $arg:ident: $type:ty ),*) );* $(;)?) => {$ (
        #[unsafe(no_mangle)]
        pub extern "sysv64" fn $name($( $arg: $type ),*) -> i32 {
            guest::$call($( $arg ),*)
        }
    )*};
    (unsafe $( $name:ident => $call:ident ($( $arg:ident: $type:ty ),*) );* $(;)?) => {$ (
        /// # Safety
        /// Non-null guest pointers must satisfy the extents of the corresponding pad/user call.
        #[unsafe(no_mangle)]
        pub unsafe extern "sysv64" fn $name($( $arg: $type ),*) -> i32 {
            // SAFETY: the engine installer uses the verified console call and pointer layout.
            unsafe { guest::$call($( $arg ),*) }
        }
    )*};
}

engine_exports! { safe
    sv_input_pad_init => pad_init();
    sv_input_pad_open => pad_open(user: i32, kind: i32, index: i32, param: *const u8);
    sv_input_pad_close => pad_close(handle: i32);
    sv_input_pad_reset_light_bar => pad_reset_light_bar(handle: i32);
    sv_input_user_initialize => user_initialize(param: u64);
}

engine_exports! { unsafe
    sv_input_pad_read_state => pad_read_state(handle: i32, out: *mut u8);
    sv_input_pad_get_controller_information => pad_get_controller_information(handle: i32, out: *mut u8);
    sv_input_pad_is_remote => pad_is_remote(handle: i32, out: *mut u8);
    sv_input_pad_set_vibration => pad_set_vibration(handle: i32, param: *const u8);
    sv_input_pad_set_light_bar => pad_set_light_bar(handle: i32, param: *const u8);
    sv_input_pad_set_trigger_effect => pad_set_trigger_effect(handle: i32, param: *const u8);
    sv_input_pad_get_trigger_effect_state => pad_get_trigger_effect_state(handle: i32, out: *mut u8);
    sv_input_user_get_initial_user => user_get_initial_user(out: *mut i32);
    sv_input_user_get_login_user_id_list => user_get_login_user_id_list(out: *mut [i32; 4]);
    sv_input_user_get_event => user_get_event(out: *mut [i32; 2]);
}

// Engine keyboard lane (the three keyboard calls of the title's frame poll), PS5 SysV64.

/// # Safety
/// Non-null `param` must be readable for the 0x20-byte keyboard open parameter block.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn sv_input_ime_keyboard_open(user: i32, param: *const u8) -> i32 {
    // SAFETY: the engine installer retargets the verified console call with its arguments.
    unsafe { sv_input::ime::keyboard_open(user, param) }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn sv_input_ime_keyboard_close(user: i32) -> i32 {
    sv_input::ime::keyboard_close(user)
}

/// # Safety
/// `handler` must be the SysV64 event handler the title registered at open.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn sv_input_ime_update(handler: usize) -> i32 {
    // SAFETY: the lane calls the handler only when it equals the registered one.
    unsafe { sv_input::ime::update(handler) }
}
