//! The regular frame's accepted-present pacing policy: the stock arm at
//! ELF 0x0852221C..0x0852235A of `FinalizeRetailPrimaryOutputFrame`, for every
//! period, request and pacing mode (r24-g1; previously only 33333 us / 2|FF).

use anyhow::{Result, ensure};

/// Mode-2 bookkeeping of 0x085222CF..0x08522315.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct ModeTwoPacing {
    /// u32 0x0E3BF1C0: frame-interval remainder (zero on an exact multiple).
    pub remainder_us: u32,
    /// u32 0x0AB1F9FC: interval count, at least 2.
    pub intervals: u32,
}

/// A changed request or frequency: the stock rate-change arm.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct PacingArm {
    /// Decoded engine rate (VideoOut receives `rate - 1`, floored at zero).
    pub rate: u32,
    pub period_us: u32,
    pub frequency: u32,
    pub mode_two: Option<ModeTwoPacing>,
}

/// Decoded engine rates, not VideoOut's rate-minus-one argument.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum RegularPacing {
    Unchanged,
    Arm(PacingArm),
}

const MICROS: f32 = 1_000_000.0; // rodata 0x09C7C76C

impl RegularPacing {
    /// The pinned 30 Hz arm (period 33333 us, request 2 or FF).
    pub const ARM_30HZ: Self = Self::Arm(PacingArm { rate: 2, period_us: 33_333, frequency: 30, mode_two: None });

    pub unsafe fn read(image: *mut u8) -> Result<Self> {
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let byte = |rva| unsafe { image.add(rva).read() };
        let period = word(sv_core::sym!("RetailAppPacingIntervalUsec") + 0x10000);
        // vcvtsi2ss of the zero-extended period, then vcvttss2si.
        let frequency = if period == 0 { 0 } else { (MICROS / period as f32) as u32 };
        // A zero frequency would fault in stock's `div esi` (FF or mode 2).
        ensure!(frequency != 0, "invalid regular output pacing period {period}");
        let request = u32::from(byte(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand30") + 0x10000));
        // 0x0852222F/0x0852224E compare the request *before* translating FF.
        if request == word(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand34") + 0x10000) && frequency == word(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand31") + 0x10000) {
            return Ok(Self::Unchanged);
        }
        let rate = if request == 0xff {
            if frequency < 61 { (60 / frequency).min(4) } else { 1 }
        } else {
            request
        };
        let mode_two = (byte(sv_core::sym!("PrimAgcdirectArmStockOrderAndSteadyNoopImageOperand2") + 0x10000) == 2).then(|| {
            let interval = (MICROS / frequency as f32) as u32;
            let (quotient, remainder) = (period / interval, period % interval);
            let remainder_us = if remainder == 0 { 0 } else { interval - remainder };
            let count = quotient + u32::from(remainder_us >= 1);
            ModeTwoPacing { remainder_us, intervals: if count >= 3 { count } else { 2 } }
        });
        Ok(Self::Arm(PacingArm { rate, period_us: period, frequency, mode_two }))
    }

    /// Run only after native present returns an accepted receipt. On a host
    /// pacing error do not publish the two fields from stock's success arm.
    /// `set_pacing(rate, period_us, refresh_hz)`.
    pub unsafe fn after_present(
        self,
        image: *mut u8,
        set_pacing: impl FnOnce(u32, u32, u32) -> Result<()>,
    ) -> Result<()> {
        let Self::Arm(arm) = self else {
            return Ok(());
        };
        unsafe {
            image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand29") + 0x10000)).cast::<u64>().write_unaligned(0x1_0000_003c);
            image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand30") + 0x10000)).write(arm.rate as u8);
            image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand31") + 0x10000)).cast::<u32>().write_unaligned(arm.frequency);
            image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand32") + 0x10000)).cast::<u32>().write_unaligned(arm.period_us);
            image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand33") + 0x10000)).write(u8::from(arm.mode_two.is_some()));
            if let Some(two) = arm.mode_two {
                image.add((sv_core::sym!("FramePacingAfterPresentImageOperand6") + 0x10000)).cast::<u32>().write_unaligned(1);
                image.add((sv_core::sym!("FramePacingAfterPresentImageOperand7") + 0x10000)).cast::<u32>().write_unaligned(two.remainder_us);
                image.add((sv_core::sym!("FramePacingAfterPresentImageOperand8") + 0x10000)).cast::<u32>().write_unaligned(two.intervals);
            }
        }
        set_pacing(arm.rate, arm.period_us, 60)?;
        unsafe {
            image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand34") + 0x10000)).cast::<u32>().write_unaligned(arm.rate);
            image
                .add(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand35") + 0x10000)
                .cast::<u32>()
                .write_unaligned(if arm.rate == 0 { 2 } else { 1 });
        }
        Ok(())
    }
}
