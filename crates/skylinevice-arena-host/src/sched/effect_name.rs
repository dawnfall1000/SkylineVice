//! Stock effect objects keep a pointer to their NUL-terminated effect name at `+0xD08`
//! (stored at ELF `085492A6`; read by `00CD62E8`). Native CPU effect objects publish
//! the same field so the first stock reader of the name does not dereference null.
use std::collections::HashMap;
use std::sync::Mutex;

/// Stock effect-object offset of the name pointer.
pub(crate) const FIELD_EFFECT_NAME: usize = 0xD08;

static NAMES: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

/// Address of a process-lifetime NUL-terminated copy of `name`; equal names share one copy.
pub(crate) fn name_pointer(name: &str) -> usize {
    let mut guard = NAMES.lock().unwrap_or_else(|poison| poison.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    if let Some(&address) = map.get(name) {
        return address;
    }
    let mut bytes = Vec::with_capacity(name.len() + 1);
    bytes.extend_from_slice(name.as_bytes());
    bytes.push(0);
    let address = Box::leak(bytes.into_boxed_slice()).as_ptr().addr();
    map.insert(name.to_owned(), address);
    address
}

/// Store the name pointer in a freshly built (all-zero) object.
/// Panics if `+0xD08` is already in use: the layout must keep it free.
pub(crate) fn store_name(object: &mut [u64], name: &str) {
    let slot = &mut object[FIELD_EFFECT_NAME / 8];
    assert_eq!(*slot, 0, "effect object +0xD08 is already in use");
    *slot = name_pointer(name) as u64;
}

/// Test helper: the NUL-terminated string `object+0xD08` points at.
#[cfg(test)]
pub(crate) fn read_name(object_address: usize) -> String {
    // SAFETY: tests pass the address of a live effect object published by this crate.
    let pointer = unsafe { ((object_address + FIELD_EFFECT_NAME) as *const usize).read() };
    assert_ne!(pointer, 0, "+0xD08 is null");
    // SAFETY: `name_pointer` leaks a NUL-terminated copy.
    unsafe { std::ffi::CStr::from_ptr(pointer as *const std::ffi::c_char) }
        .to_str()
        .unwrap()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_is_nul_terminated_and_shared() {
        let a = name_pointer("standard_dynamictint");
        let b = name_pointer("standard_dynamictint");
        assert_eq!(a, b);
        assert_ne!(a, name_pointer("standard_damagemodel"));
        let bytes = unsafe { std::slice::from_raw_parts(a as *const u8, 21) };
        assert_eq!(&bytes[..20], b"standard_dynamictint");
        assert_eq!(bytes[20], 0);
    }

    #[test]
    fn store_name_fills_free_slot() {
        let mut object = vec![0u64; 0x1000 / 8];
        store_name(&mut object, "im");
        assert_eq!(read_name(object.as_ptr().addr()), "im");
    }

    #[test]
    #[should_panic(expected = "already in use")]
    fn store_name_refuses_used_slot() {
        let mut object = vec![0u64; 0x1000 / 8];
        object[FIELD_EFFECT_NAME / 8] = 1;
        store_name(&mut object, "im");
    }
}
