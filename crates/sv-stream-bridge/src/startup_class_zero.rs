//! The independent mode-two geometry class-zero CPU span.
//!
//! The request at ELF 064D31B2 queues its original token. 064D31CF
//! commits category 2, and 064D31F5 resolves the token to the CPU address
//! published at E639D00. The original 064E4FB4 release remains its lifetime
//! boundary. This reader never publishes or retires an allocation.
//!
//! The 014A85A9 reservation uses the active base at E639E30 and its
//! capacity/cursor at E639E60. The geometry build at 028C7E20..028C7EA6
//! reserves a 16-byte-aligned span and publishes it at +68/+70 of a
//! 0xA8 geometry row. Its 028C7F5F and 028C803F stores populate dwords
//! from stock object records.
//!
//! r152: the span is the title's own allocation (stock streaming allocator
//! on the base's AMPR). It is keyed by the title's published address, size
//! and token; the consumer reads it only between the stock commit and the
//! stock 064E4FB4 release.

use anyhow::{Result, ensure};

static POINTER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoGeometryClassSlots") + 0x10000);
static CAPACITY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoGeometryClassCapacities") + 0x10000);
static TOKEN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailModeTwoGeometryClassZeroAllocationToken") + 0x10000);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassZeroSpan {
    pub base: usize,
    pub bytes: usize,
    pub token: u32,
}

fn class_zero(token: u32, base: usize, bytes: usize) -> Result<ClassZeroSpan> {
    ensure!(
        token & 0x1000_0000 != 0 && token & 0x0fff_ffff != 0x0fff_ffff,
        "unresolved class-zero token {token:#x}"
    );
    ensure!(
        base != 0 && base.is_multiple_of(16) && bytes != 0 && base.checked_add(bytes).is_some(),
        "invalid class-zero publication {base:#x}+{bytes:#x}"
    );
    Ok(ClassZeroSpan { base, bytes, token })
}

/// Read the exact original publication. The result is metadata.
///
/// # Safety
/// The byte-checked geometry preparation supplies the live mapped PE base
/// after the original commit and resolve. Stock must serialize this read
/// with geometry writers and with the original token release.
pub unsafe fn verify_class_zero(image: *const u8) -> Result<ClassZeroSpan> {
    ensure!(!image.is_null(), "missing class-zero title image");
    let token = unsafe { image.add(*TOKEN).cast::<u32>().read_unaligned() };
    let base = unsafe { image.add(*POINTER).cast::<usize>().read_unaligned() };
    let bytes = unsafe { image.add(*CAPACITY).cast::<u32>().read_unaligned() } as usize;
    class_zero(token, base, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_zero_is_keyed_by_the_title_publication() {
        // A title AMPR address on Kyty (0x806xxxxxxxx) is accepted as published.
        let span = class_zero(0x1000_0007, 0x806_1234_0000, 0x4000).unwrap();
        assert_eq!(span, ClassZeroSpan { base: 0x806_1234_0000, bytes: 0x4000, token: 0x1000_0007 });
        assert!(class_zero(0x0000_0007, 0x806_1234_0000, 0x4000).is_err(), "unresolved token");
        assert!(class_zero(0x1fff_ffff, 0x806_1234_0000, 0x4000).is_err(), "sentinel token");
        assert!(class_zero(0x1000_0007, 0, 0x4000).is_err());
        assert!(class_zero(0x1000_0007, 0x806_1234_0008, 0x4000).is_err(), "unaligned");
        assert!(class_zero(0x1000_0007, 0x806_1234_0000, 0).is_err());
    }
}
