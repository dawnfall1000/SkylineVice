//! Preflight and capture of the regular frame’s stock CPU projection parameters.

use anyhow::{Result, ensure};

static PUBLICATION: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("RetailCameraProjectionCallbackPublication") + 0x10000
    });
static CALLBACK: sv_core::startup_symbols::Address = sv_core::startup_symbols::Address::new(|| {
    sv_core::sym!("RetailFullReadyCameraProjectionCallback") + 0x10000
});
static PARAMETERS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("RetailCameraProjectionParameterRows") + 0x10000
    });
static PHASE_MASKS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("OutputSkylinevicePublishFrameConstantsImageOperand21") + 0x10000
    });
pub const NATIVE_PARAMETER_DIRTY: u64 = 1 << 40;

/// A preflight for the byte-verified stock CPU-only activation. The caller
/// owns the admitted frame and has validated the title and native camera slots.
pub struct RegularProjectionActivation {
    expected_initialized: u8,
    expected_flags: u16,
}

#[derive(Debug)]
pub struct RegularProjectionParameters {
    pub bytes: [u8; 0x120],
    pub phase_masks: [u32; 15],
}

impl RegularProjectionActivation {
    /// `image` and `tls` are the pinned title image and this worker's TLS.
    /// The zero-selector regular route has parameter row zero and camera slot one.
    pub unsafe fn prepare(image: *const u8, tls: *const u8) -> Result<Option<Self>> {
        let word = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        let callback = word(*PUBLICATION);
        if callback == 0 {
            return Ok(None);
        }
        ensure!(
            callback == image.wrapping_add(*CALLBACK).addr(),
            "unknown camera parameter publication"
        );
        ensure!(
            [
                sv_core::sym!("ArenaAttachGlobal934") + 0x10000,
                sv_core::sym!("ThirdFinishWeakCell") + 0x10000,
                sv_core::sym!("ArenaAttachGlobal1411") + 0x10000,
                sv_core::sym!("FrameProjectionGlobal0A3E9CD0") + 0x10000,
                sv_core::sym!("FrameProjectionGlobal0A3E9CD8") + 0x10000,
                sv_core::sym!("FrameProjectionGlobal0A3E9D68") + 0x10000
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
    pub unsafe fn capture(
        self,
        image: *const u8,
        tls: *const u8,
    ) -> Result<RegularProjectionParameters> {
        ensure!(
            unsafe {
                image.add(*PUBLICATION).cast::<usize>().read_unaligned()
                    == image.wrapping_add(*CALLBACK).addr()
                    && tls.sub(0x10c1).read() == self.expected_initialized
                    && tls.sub(0x1190).cast::<u16>().read_unaligned() == self.expected_flags
            },
            "stock camera parameter publication or TLS handshake changed"
        );
        Ok(unsafe {
            RegularProjectionParameters {
                bytes: image
                    .add(*PARAMETERS)
                    .cast::<[u8; 0x120]>()
                    .read_unaligned(),
                phase_masks: image.add(*PHASE_MASKS).cast::<[u32; 15]>().read_unaligned(),
            }
        })
    }
}
