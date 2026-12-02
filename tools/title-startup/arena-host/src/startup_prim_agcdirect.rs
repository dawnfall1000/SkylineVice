//! Engine-side frontiers for the regular frame's CPU wrapper and flip pacing.

use super::WORKER_CONTEXT;
use anyhow::{Result, ensure};

/// True replays stock; false traps before any unported cleanup/callback.
/// Do not require regular admission here: losing admission must not allow
/// legacy cleanup while the renderer still owns an active Vulkan recording.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_agcdirect_wrapper(_image: *const u8) -> bool {
    WORKER_CONTEXT.with(|context| {
        context.try_borrow().is_ok_and(|context| {
            !context
                .first_frame
                .as_ref()
                .is_some_and(|frame| frame.commands.active().is_some())
        })
    })
}

/// Decoded engine rates, not VideoOut's rate-minus-one argument.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(super) enum RegularPacing {
    Unchanged,
    Arm30Hz,
}

impl RegularPacing {
    pub(super) unsafe fn read(image: *mut u8) -> Result<Self> {
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let byte = |rva| unsafe { image.add(rva).read() };
        ensure!(
            word(0x0e3c_e220) == 33_333 && byte(0x0e3c_e228) != 2,
            "unverified regular output pacing period/mode"
        );
        let request = byte(0x0e7c_bb08);
        ensure!(
            matches!(request, 2 | 0xff),
            "unverified regular output pacing request {request}"
        );
        // 0852222F/0852224E compare the request *before* translating FF;
        // the pinned 33333 us arm computes trunc(1e6f/33333) == 30.
        Ok(
            if u32::from(request) == word(0x0e3c_f2d4) && word(0x0e3c_f2d8) == 30 {
                Self::Unchanged
            } else {
                Self::Arm30Hz
            },
        )
    }

    /// Run only after native present returns an accepted receipt. On a host
    /// pacing error do not publish the two fields from stock's success arm.
    pub(super) unsafe fn after_present(
        self,
        image: *mut u8,
        set_pacing: impl FnOnce(u32, u32, u32) -> Result<()>,
    ) -> Result<()> {
        if self == Self::Unchanged {
            return Ok(());
        }
        unsafe {
            image
                .add(0x0e7c_ba8c)
                .cast::<u64>()
                .write_unaligned(0x1_0000_003c);
            image.add(0x0e7c_bb08).write(2);
            image.add(0x0e3c_f2d8).cast::<u32>().write_unaligned(30);
            image.add(0x0e3c_f1ac).cast::<u32>().write_unaligned(33_333);
            image.add(0x0e3c_f1a8).write(0);
        }
        set_pacing(2, 33_333, 60)?;
        unsafe {
            image.add(0x0e3c_f2d4).cast::<u32>().write_unaligned(2);
            image.add(0x0e3c_f2d0).cast::<u32>().write_unaligned(1);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arm_stock_order_and_steady_noop() {
        let mut guest = vec![0u8; 0x0e7c_bb09];
        let image = guest.as_mut_ptr();
        let word = |rva: usize| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let put =
            |rva: usize, value| unsafe { image.add(rva).cast::<u32>().write_unaligned(value) };
        unsafe {
            put(0x0e3c_e220, 33_333);
            put(0x0e3c_f2d4, 17);
            image.add(0x0e7c_bb08).write(0xff);
            assert_eq!(RegularPacing::read(image).unwrap(), RegularPacing::Arm30Hz);
            assert!(
                RegularPacing::Arm30Hz
                    .after_present(image, |rate, us, hz| {
                        assert_eq!((rate, us, hz), (2, 33_333, 60));
                        assert_eq!(word(0x0e3c_f2d4), 17);
                        assert_eq!(word(0x0e3c_f2d8), 30);
                        assert_eq!(word(0x0e3c_f1ac), 33_333);
                        anyhow::bail!("synthetic pacing failure");
                    })
                    .is_err()
            );
            assert_eq!(word(0x0e3c_f2d4), 17);
            assert_eq!(word(0x0e3c_f2d0), 0);
            RegularPacing::Arm30Hz
                .after_present(image, |_, _, _| Ok(()))
                .unwrap();
            assert_eq!(word(0x0e3c_f2d4), 2);
            assert_eq!(word(0x0e3c_f2d0), 1);
            assert_eq!(
                RegularPacing::read(image).unwrap(),
                RegularPacing::Unchanged
            );
            RegularPacing::Unchanged
                .after_present(image, |_, _, _| panic!("steady reset"))
                .unwrap();
            image.add(0x0e3c_e228).write(2);
            assert!(RegularPacing::read(image).is_err());
        }
    }
}
