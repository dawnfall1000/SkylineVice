//! Verification of the independent mode-two geometry class-zero CPU span.
//!
//! The request at ELF 064D31B2 queues its original token. 064D31CF
//! commits category 2, and 064D31F5 resolves the token to the CPU address
//! published at E639D00. The original 064E4FB4 release remains its lifetime
//! boundary. This verifier never publishes or retires a second allocation.
//!
//! The 014A85A9 reservation uses the active base at E639E30 and its
//! capacity/cursor at E639E60. The geometry build at 028C7E20..028C7EA6
//! reserves a 16-byte-aligned span and publishes it at +68/+70 of a
//! 0xA8 geometry row. Its 028C7F5F and 028C803F stores populate dwords
//! from stock object records. A CPU lease proves the startup span only.

use super::{LEASES, STREAMING_MEMORY};
use anyhow::{Context, Result, ensure};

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

/// Verify that the exact original publication belongs to a still-live
/// CPU allocation in the production scratch owner. The result is metadata.
///
/// # Safety
/// The byte-checked geometry preparation supplies the live mapped PE base
/// after the original commit and resolve. Stock must serialize this check
/// with geometry writers and with the original token release.
pub unsafe fn verify_class_zero(image: *const u8) -> Result<ClassZeroSpan> {
    ensure!(!image.is_null(), "missing class-zero title image");
    let token = unsafe { image.add((*TOKEN)).cast::<u32>().read_unaligned() };
    let base = unsafe { image.add((*POINTER)).cast::<usize>().read_unaligned() };
    let bytes = unsafe { image.add((*CAPACITY)).cast::<u32>().read_unaligned() } as usize;
    ensure!(
        token & 0x1000_0000 != 0 && token & 0x0fff_ffff != 0x0fff_ffff,
        "unresolved class-zero token {token:#x}"
    );
    ensure!(
        base != 0 && base.is_multiple_of(16) && bytes != 0 && base.checked_add(bytes).is_some(),
        "invalid class-zero publication {base:#x}+{bytes:#x}"
    );

    // Publication and retirement take these locks in the same order.
    let leases = LEASES
        .lock()
        .ok()
        .context("class-zero scratch lease lock poisoned")?;
    let live = leases
        .live
        .get(&base)
        .context("class-zero address lacks a live native scratch lease")?;
    ensure!(
        !live.exchanging && !live.read_pinned && live.segment.bytes == bytes as u64,
        "class-zero lease is unavailable or has a different extent"
    );
    let mut memory = STREAMING_MEMORY
        .lock()
        .ok()
        .context("class-zero streaming owner lock poisoned")?;
    let backing = memory
        .owner_mut()
        .context("missing class-zero streaming owner")?
        .cpu_bytes(live.reservation.id)
        .map_err(|error| anyhow::anyhow!("class-zero CPU backing: {error:?}"))?;
    ensure!(
        backing.as_ptr().addr() == base && backing.len() >= bytes,
        "class-zero mapping changed after publication"
    );
    Ok(ClassZeroSpan { base, bytes, token })
}
