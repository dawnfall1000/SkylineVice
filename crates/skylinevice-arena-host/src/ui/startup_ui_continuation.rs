//! Read-only model of the command-ring branch at retail ELF 01A2127B.
//! A CPU-tail receipt is not a native rollover implementation: the original
//! continuation still owns the cache reference exchange and promotion.

use anyhow::{Context, Result, ensure};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UiCommandContinuation {
    CpuCacheTail,
    LegacyRollover,
    LegacyPoll,
}

impl UiCommandContinuation {
    pub(crate) fn inspect_with(
        image: usize,
        ctx: usize,
        header: Option<usize>,
        mut dword: impl FnMut(usize) -> Result<u32>,
    ) -> Result<Self> {
        let at = |base: usize, offset| {
            base.checked_add(offset)
                .context("UI command field address overflow")
        };
        let header = header
            .filter(|&value| value != 0)
            .context("UI command header absent")?;
        let flags = dword(header)?;
        if flags & 0x0c00_0000 != 0 {
            return Ok(Self::CpuCacheTail);
        }
        // 01A213E1: reread the header for the high-byte watermark.
        let limit = dword(at(
            image,
            sv_core::sym!(
                "UiContinuationUiContinuationPreservesHeaderShortCircuitAndRereadsImageOperand1"
            ) + 0x10000,
        )?)? >> 1;
        if (dword(header)? >> 8) & 0xff <= limit {
            let head = dword(at(ctx, 0x12140)?)?;
            let capacity = dword(at(ctx, 0x12138)?)?;
            let tail = dword(at(ctx, 0x1213c)?)?;
            let used = head
                .wrapping_sub(tail)
                .wrapping_add(if head < tail { capacity } else { 0 });
            // A zero-size or out-of-range ring is not a live publication,
            // even if its raw words would pass the stock comparison.
            ensure!(
                capacity != 0 && head < capacity && tail < capacity,
                "invalid UI command ring bounds"
            );
            if used <= capacity >> 1 {
                return Ok(Self::CpuCacheTail);
            }
        }
        // 01A21421 rereads the phase before deciding whether to poll.
        Ok(if dword(header)? & 0x0e00_0000 == 0x0200_0000 {
            Self::LegacyRollover
        } else {
            Self::LegacyPoll
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_continuation_preserves_header_short_circuit_and_rereads() -> Result<()> {
        let image = 0x1000_0000;
        let ctx = 0x2000_0000;
        let header = 0x3000_0000;
        let model = |reads: &[(usize, u32)]| -> Result<_> {
            let mut reads = reads.iter();
            let decision = UiCommandContinuation::inspect_with(image, ctx, Some(header), |addr| {
                let (expected, value) = reads.next().context("extra command read")?;
                assert_eq!(addr, *expected);
                Ok(*value)
            })?;
            assert!(reads.next().is_none());
            Ok(decision)
        };
        assert_eq!(
            model(&[(header, 0x0400_ff00)])?,
            UiCommandContinuation::CpuCacheTail
        );
        let limit = image + (sv_core::sym!("UiContinuationUiContinuationPreservesHeaderShortCircuitAndRereadsImageOperand1") + 0x10000);
        assert_eq!(
            model(&[
                (header, 0),
                (limit, 20),
                (header, 0xb00),
                (header, 0x0200_0000)
            ])?,
            UiCommandContinuation::LegacyRollover,
        );
        assert!(
            model(&[
                (header, 0),
                (limit, 20),
                (header, 0),
                (ctx + 0x12140, 0),
                (ctx + 0x12138, 0),
                (ctx + 0x1213c, 0)
            ])
            .is_err()
        );
        assert!(UiCommandContinuation::inspect_with(image, ctx, None, |_| unreachable!()).is_err());
        Ok(())
    }
}
