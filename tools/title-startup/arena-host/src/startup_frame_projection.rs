//! Preflight and capture of the regular frame’s stock CPU projection parameters.

use anyhow::{Result, ensure};

const PUBLICATION: usize = 0x0e3e_03e0;
const CALLBACK: usize = 0x0655_c590;
const PARAMETERS: usize = 0x0c04_6140;
const PHASE_MASKS: usize = 0x0c04_6a00;
pub(crate) const NATIVE_PARAMETER_DIRTY: u64 = 1 << 40;

/// A preflight for the byte-verified stock CPU-only activation. The caller
/// owns the admitted frame and has validated the title and native camera slots.
pub(crate) struct RegularProjectionActivation {
    expected_initialized: u8,
    expected_flags: u16,
}

#[derive(Debug)]
pub(crate) struct RegularProjectionParameters {
    pub(crate) bytes: [u8; 0x120],
    pub(crate) phase_masks: [u32; 15],
}

impl RegularProjectionActivation {
    /// `image` and `tls` are the pinned title image and this worker's TLS.
    /// The zero-selector regular route has parameter row zero and camera slot one.
    pub(crate) unsafe fn prepare(image: *const u8, tls: *const u8) -> Result<Option<Self>> {
        let word = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        let callback = word(PUBLICATION);
        if callback == 0 {
            return Ok(None);
        }
        ensure!(
            callback == image.wrapping_add(CALLBACK).addr(),
            "unknown camera parameter publication"
        );
        ensure!(
            [
                0x0a3f_9c98,
                0x0a3f_9cc0,
                0x0a3f_9cc8,
                0x0a3f_9cd0,
                0x0a3f_9cd8,
                0x0a3f_9d68
            ]
            .into_iter()
            .all(|rva| word(rva) == 0),
            "camera parameter path requires an unported weak override"
        );
        ensure!(
            unsafe {
                tls.sub(0x28).cast::<usize>().read_unaligned() == 0
                    && tls.sub(0x3f0).cast::<usize>().read_unaligned() == 0
                    && tls.sub(0x144).read() == 0
                    && tls.sub(0x3f8).read() == 0
            },
            "camera parameters require the ordinary row and no legacy context"
        );

        let initialized = unsafe { tls.sub(0x10c1).read() };
        let mut flags = unsafe { tls.sub(0x1190).cast::<u16>().read_unaligned() };
        if initialized == 0 {
            flags &= !1;
        }
        if flags & 0x21 == 1 {
            let selector = unsafe { tls.sub(0x118c).cast::<u32>().read_unaligned() };
            let displacement = if selector & 1 == 0 { 0x1150 } else { 0x1170 };
            if unsafe { tls.sub(displacement).cast::<u32>().read_unaligned() } != 0 {
                flags |= 0x20;
            }
        }
        Ok(Some(Self {
            expected_initialized: initialized.max(1),
            expected_flags: flags,
        }))
    }

    /// Call immediately after the retained activation, under the same title
    /// admission. Retain the result by recording generation before another call.
    pub(crate) unsafe fn capture(
        self,
        image: *const u8,
        tls: *const u8,
    ) -> Result<RegularProjectionParameters> {
        ensure!(
            unsafe {
                image.add(PUBLICATION).cast::<usize>().read_unaligned()
                    == image.wrapping_add(CALLBACK).addr()
                    && tls.sub(0x10c1).read() == self.expected_initialized
                    && tls.sub(0x1190).cast::<u16>().read_unaligned() == self.expected_flags
            },
            "stock camera parameter publication or TLS handshake changed"
        );
        Ok(unsafe {
            RegularProjectionParameters {
                bytes: image.add(PARAMETERS).cast::<[u8; 0x120]>().read_unaligned(),
                phase_masks: image.add(PHASE_MASKS).cast::<[u32; 15]>().read_unaligned(),
            }
        })
    }
}
