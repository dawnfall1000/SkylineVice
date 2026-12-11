//! Voice lifecycle and port bookkeeping at the Kyty guest ABI. No capture, codecs, or
//! device I/O; no guest callbacks are invoked. Keep a single owner for all port IDs.

use std::ffi::c_void;
use std::sync::{Mutex, MutexGuard};

const NOT_INITIALIZED: i32 = 0x804e0801_u32 as i32;
const ALREADY_INITIALIZED: i32 = 0x804e0802_u32 as i32;
const PORT_INVALID: i32 = 0x804e0804_u32 as i32;
const ARGUMENT_INVALID: i32 = 0x804e0805_u32 as i32;
const TOPOLOGY: i32 = 0x804e0807_u32 as i32;
const RESOURCE_INSUFFICIENT: i32 = 0x804e0808_u32 as i32;
const PORT_MAX: usize = 128;
const DEFAULT_BIT_RATE: u32 = 48_000;

#[repr(C)]
pub struct VoiceInitParam {
    pub app_type: i32,
    pub on_event: u64,
    pub user_data: *mut c_void,
    pub reserved: [u8; 12],
}

#[repr(C)]
pub struct VoiceStartParam {
    pub container: *mut c_void,
    pub mem_size: u32,
    pub reserved: [u8; 20],
}

#[repr(C)]
pub struct VoicePortParam {
    pub port_type: i32,
    pub threshold: u16,
    pub mute: u16,
    pub volume: f32,
    /// Voice bitrate, PCM fields, or device fields, according to `port_type`.
    pub config: [u32; 3],
}

const _: () = {
    assert!(size_of::<VoiceInitParam>() == 40);
    assert!(std::mem::offset_of!(VoiceInitParam, on_event) == 8);
    assert!(std::mem::offset_of!(VoiceInitParam, user_data) == 16);
    assert!(size_of::<VoiceStartParam>() == 32);
    assert!(std::mem::offset_of!(VoiceStartParam, mem_size) == 8);
    assert!(size_of::<VoicePortParam>() == 24);
    assert!(std::mem::offset_of!(VoicePortParam, config) == 12);
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Uninitialized,
    Initialized,
    Started,
}

struct Voice {
    phase: Phase,
    bit_rates: [Option<u32>; PORT_MAX],
    next: usize,
}

impl Default for Voice {
    fn default() -> Self {
        Self::new()
    }
}

impl Voice {
    const fn new() -> Self {
        Self {
            phase: Phase::Uninitialized,
            bit_rates: [None; PORT_MAX],
            next: 0,
        }
    }

    fn init(&mut self, has_param: bool) -> i32 {
        if self.phase != Phase::Uninitialized {
            return ALREADY_INITIALIZED;
        }
        if !has_param {
            return ARGUMENT_INVALID;
        }
        self.phase = Phase::Initialized;
        0
    }

    fn start(&mut self, has_container: bool) -> i32 {
        if self.phase == Phase::Uninitialized {
            return NOT_INITIALIZED;
        }
        if !has_container {
            return ARGUMENT_INVALID;
        }
        self.phase = Phase::Started;
        0
    }

    fn stop(&mut self) -> i32 {
        if self.phase == Phase::Started {
            self.phase = Phase::Initialized;
        }
        0
    }

    fn end(&mut self) -> i32 {
        if self.phase == Phase::Uninitialized {
            return NOT_INITIALIZED;
        }
        *self = Self::new();
        0
    }

    fn create(&mut self, port_type: i32, bit_rate: i32) -> Result<u32, i32> {
        if self.phase == Phase::Uninitialized {
            return Err(NOT_INITIALIZED);
        }
        for _ in 0..PORT_MAX {
            let id = self.next;
            self.next = (id + 1) % PORT_MAX;
            if self.bit_rates[id].is_none() {
                self.bit_rates[id] = Some(if port_type == 2 && bit_rate > 0 {
                    bit_rate as u32
                } else {
                    DEFAULT_BIT_RATE
                });
                return Ok(id as u32);
            }
        }
        Err(RESOURCE_INSUFFICIENT)
    }

    fn delete(&mut self, port: u32) -> i32 {
        if self.phase == Phase::Uninitialized {
            return NOT_INITIALIZED;
        }
        match self.bit_rates.get_mut(port as usize) {
            None => PORT_INVALID,
            Some(None) => TOPOLOGY,
            Some(slot) => {
                *slot = None;
                0
            }
        }
    }

    fn bit_rate(&self, port: u32, has_output: bool) -> Result<u32, i32> {
        if self.phase == Phase::Uninitialized {
            return Err(NOT_INITIALIZED);
        }
        let slot = self.bit_rates.get(port as usize).ok_or(PORT_INVALID)?;
        if !has_output {
            return Err(ARGUMENT_INVALID);
        }
        slot.ok_or(TOPOLOGY)
    }
}

fn owner() -> MutexGuard<'static, Voice> {
    static VOICE: Mutex<Voice> = Mutex::new(Voice::new());
    VOICE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// VoiceInit (both Kyty aliases `9TrhuGzberQ`, `IPHvnM5+g04`).
pub extern "sysv64" fn skylinevice_native_voice_init(
    param: *mut VoiceInitParam,
    _version: i32,
) -> i32 {
    owner().init(!param.is_null())
}

/// `54phPH2LZls` sceVoiceStart.
///
/// # Safety
/// A non-null `param` must point to a readable guest `VoiceStartParam`.
pub unsafe extern "sysv64" fn skylinevice_native_voice_start(param: *const VoiceStartParam) -> i32 {
    let mut voice = owner();
    if voice.phase == Phase::Uninitialized {
        return NOT_INITIALIZED;
    }
    // SAFETY: null is rejected before reading the caller-owned field.
    let valid =
        !param.is_null() && !unsafe { (&raw const (*param).container).read_unaligned() }.is_null();
    voice.start(valid)
}

/// `Ao2YNSA7-Qo` sceVoiceStop.
pub extern "sysv64" fn skylinevice_native_voice_stop() -> i32 {
    owner().stop()
}

/// `Oo0S5PH7FIQ` sceVoiceEnd.
pub extern "sysv64" fn skylinevice_native_voice_end() -> i32 {
    owner().end()
}

/// `nXpje5yNpaE` sceVoiceCreatePort. This must use the same owner as DeletePort/GetBitRate.
///
/// # Safety
/// Non-null `param` and `port` must point to readable parameters and writable ID storage,
/// respectively; for a voice port the first config word must be initialized.
pub unsafe extern "sysv64" fn skylinevice_native_voice_create_port(
    port: *mut u32,
    param: *const VoicePortParam,
) -> i32 {
    let mut voice = owner();
    if voice.phase == Phase::Uninitialized {
        return NOT_INITIALIZED;
    }
    if param.is_null() || port.is_null() {
        return ARGUMENT_INVALID;
    }
    // SAFETY: read only the fields used for port bookkeeping, not unused union words.
    let port_type = unsafe { (&raw const (*param).port_type).read_unaligned() };
    let bit_rate = if port_type == 2 {
        unsafe { (&raw const (*param).config).cast::<i32>().read_unaligned() }
    } else {
        0
    };
    match voice.create(port_type, bit_rate) {
        Ok(id) => {
            // SAFETY: the caller provided writable ID storage.
            unsafe { port.write_unaligned(id) };
            0
        }
        Err(code) => code,
    }
}

/// `b7kJI+nx2hg` sceVoiceDeletePort.
pub extern "sysv64" fn skylinevice_native_voice_delete_port(port: u32) -> i32 {
    owner().delete(port)
}

/// `cJLufzou6bc` sceVoiceGetBitRate.
///
/// # Safety
/// Non-null `bit_rate` must point to writable guest `u32` storage.
pub unsafe extern "sysv64" fn skylinevice_native_voice_get_bit_rate(
    port: u32,
    bit_rate: *mut u32,
) -> i32 {
    match owner().bit_rate(port, !bit_rate.is_null()) {
        Ok(rate) => {
            // SAFETY: `bit_rate` is non-null and writable by the ABI contract.
            unsafe { bit_rate.write_unaligned(rate) };
            0
        }
        Err(code) => code,
    }
}

#[cfg(test)]
mod tests;
