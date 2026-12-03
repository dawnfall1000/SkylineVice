//! Round-25 witness trace (diagnostic only, package r25-w1).
//!
//! Off unless `SKYLINEVICE_TRACE_WITNESS=1`. When on, native owners print one
//! line per first-seen key in the format of `tools/boot/r25-witness.cdb`:
//!
//! `R25W pkg=<r24 package> site=<ELF VA> tag=<name> k=v ...`
//!
//! `tools/boot/r25_witness_parse.py` joins these lines with the CDB witness
//! lines by `(pkg, site)`. Nothing here changes an owner's decision; each call
//! site checks [`enabled`] first, so the normal frame path pays one relaxed
//! load. Lines are formatted before the single write so that concurrent
//! stderr writers (providers, CDB) cannot split them.
use std::collections::HashMap;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

/// Upper bound on distinct keys remembered per tag.
const KEYS_PER_TAG: usize = 256;

static STATE: AtomicU8 = AtomicU8::new(0); // 0 unknown, 1 off, 2 on
static SEEN: Mutex<Option<HashMap<&'static str, Vec<u64>>>> = Mutex::new(None);

/// True when `SKYLINEVICE_TRACE_WITNESS=1` (read once).
#[inline]
pub(crate) fn enabled() -> bool {
    match STATE.load(Ordering::Relaxed) {
        2 => true,
        1 => false,
        _ => {
            let on = std::env::var_os("SKYLINEVICE_TRACE_WITNESS").is_some_and(|v| v == "1");
            STATE.store(if on { 2 } else { 1 }, Ordering::Relaxed);
            on
        }
    }
}

/// True the first time `(tag, key)` is seen, while fewer than
/// [`KEYS_PER_TAG`] keys are remembered for `tag`.
pub(crate) fn first(tag: &'static str, key: u64) -> bool {
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let keys = seen.get_or_insert_with(HashMap::new).entry(tag).or_default();
    if keys.len() >= KEYS_PER_TAG || keys.contains(&key) {
        return false;
    }
    keys.push(key);
    true
}

/// Stable 64-bit key for a `Debug` value (FNV-1a over its text).
pub(crate) fn key_of(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Emit one witness line. `site` is an ELF VA (0 for owner-level rows).
pub(crate) fn emit(pkg: &str, site: u32, tag: &str, fields: std::fmt::Arguments<'_>) {
    let line = format!("R25W pkg={pkg} site={site:08X} tag={tag} src=native {fields}\n");
    let _ = std::io::stderr().lock().write_all(line.as_bytes());
}

/// Convert an absolute guest address to an ELF VA (PE RVA - 0x10000), or 0
/// when it is outside the first 4 GiB of the image.
pub(crate) fn elf_va(image: usize, address: usize) -> u32 {
    address
        .checked_sub(image + 0x10000)
        .filter(|&va| va < 0x1_0000_0000)
        .map_or(0, |va| va as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_is_once_per_key_and_bounded() {
        assert!(first("unit-a", 1));
        assert!(!first("unit-a", 1));
        assert!(first("unit-a", 2));
        for k in 3..(KEYS_PER_TAG as u64 + 10) {
            first("unit-b", k);
        }
        assert!(!first("unit-b", 100_000));
    }

    #[test]
    fn elf_va_is_relative_to_the_elf_base() {
        assert_eq!(elf_va(0x1_4000_0000, 0x1_4001_0000 + 0x0113_C928), 0x0113_C928);
        assert_eq!(elf_va(0x1_4000_0000, 0x1000), 0);
    }
}
