//! Compound shadow draws at 0634254B..06342578.
use super::Outcome;
use crate::native_geometry::depth_lists::cascade_draw::MissingDraw;
use anyhow::Result;

pub(super) fn record(
    mut draw: impl FnMut(usize) -> Result<Outcome>,
    mut toggle: impl FnMut(u8),
) -> Result<Outcome> {
    let mut recorded = None;
    let mut prepared = false;
    let mut pending = Vec::new();
    for offset in [0x1a8, 0x1d0] {
        let result = if offset == 0x1d0 {
            toggle(1);
            let result = draw(offset);
            toggle(0);
            result
        } else {
            draw(offset)
        };
        let count = match result {
            Ok(Outcome::Empty) => continue,
            Ok(Outcome::Prepared) => {
                prepared = true;
                continue;
            }
            Ok(Outcome::Recorded(n)) => n,
            Ok(Outcome::Partial { draws, reason }) => {
                pending.push(format!("+{offset:X} {reason}"));
                draws
            }
            Err(error) if error.is::<MissingDraw>() => {
                pending.push(format!("+{offset:X} {error:#}"));
                continue;
            }
            Err(error) => return Err(error),
        };
        *recorded.get_or_insert(0) += count;
    }
    if !pending.is_empty() {
        let reason = pending.join(", ");
        // A prepare failure must still invalidate the caller's capture.
        return match recorded {
            Some(draws) => Ok(Outcome::Partial { draws, reason }),
            None => Err(MissingDraw(reason).into()),
        };
    }
    Ok(match recorded {
        Some(draws) => Outcome::Recorded(draws),
        None if prepared => Outcome::Prepared,
        None => Outcome::Empty,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn toggles_only_around_second_draw() -> Result<()> {
        let events = RefCell::new(Vec::new());
        let result = record(
            |offset| {
                events.borrow_mut().push(offset);
                Ok(Outcome::Recorded(if offset == 0x1a8 { 2 } else { 5 }))
            },
            |value| events.borrow_mut().push(value.into()),
        )?;
        assert_eq!(events.into_inner(), [0x1a8, 1, 0x1d0, 0]);
        assert!(matches!(result, Outcome::Recorded(7)));
        Ok(())
    }

    #[test]
    fn empty_and_prepare_keep_their_stage() -> Result<()> {
        for prepared in [false, true] {
            let result = record(
                |offset| Ok(if prepared && offset == 0x1a8 {
                    Outcome::Prepared
                } else {
                    Outcome::Empty
                }),
                |_| {},
            )?;
            assert!(matches!(
                (prepared, result),
                (true, Outcome::Prepared) | (false, Outcome::Empty)
            ));
        }
        Ok(())
    }

    #[test]
    fn preserves_counts_and_both_reasons() -> Result<()> {
        for missing in [0, 0x1a8, 0x1d0] {
            let result = record(
                |offset| {
                    if offset == missing {
                        return Err(MissingDraw("unavailable".into()).into());
                    }
                    Ok(Outcome::Partial { draws: 3, reason: "incomplete".into() })
                },
                |_| {},
            )?;
            let Outcome::Partial { draws, reason } = result else { panic!() };
            assert_eq!(draws, if missing == 0 { 6 } else { 3 });
            assert!(reason.contains("+1A8") && reason.contains("+1D0"));
            assert!(reason.contains("incomplete"));
            assert_eq!(reason.contains("unavailable"), missing != 0);
        }
        Ok(())
    }

    #[test]
    fn missing_preparation_still_fails_capture() {
        let result = record(
            |offset| {
                if offset == 0x1a8 {
                    return Err(MissingDraw("missing".into()).into());
                }
                Ok(Outcome::Prepared)
            },
            |_| {},
        );
        assert!(matches!(result, Err(error) if error.is::<MissingDraw>()));
    }

    #[test]
    fn fatal_error_stops_and_restores_toggle() {
        for fail in [0x1a8, 0x1d0] {
            let mut toggles = Vec::new();
            let result = record(
                |offset| {
                    anyhow::ensure!(offset != fail, "target lost");
                    Ok(Outcome::Recorded(2))
                },
                |value| toggles.push(value),
            );
            assert!(matches!(result, Err(error) if error.to_string() == "target lost"));
            assert_eq!(toggles.as_slice(), if fail == 0x1a8 { &[][..] } else { &[1, 0][..] });
        }
    }
}
