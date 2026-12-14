//! Alternate model selections and job 65 selector-3 diagnostic candidates.
//! These spans precede material selection. They do not establish that a draw ran.

use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Result, ensure};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) model: usize,
    pub(crate) start: u16,
    pub(crate) end: u16,
    /// 00322D80 uses 0 for the prefix and 4 for the tail. The unsplit
    /// 002E0F30 candidate uses 0 without inferring any material override.
    pub(crate) mode: u32,
}

#[derive(Debug, Default)]
pub(super) struct Models {
    pub(super) exact_mask: u32,
    pub(super) fallback_mask: u32,
    pub(super) lod: Vec<Span>,
    pub(super) pass: Vec<Span>,
}

fn check_range(address: usize, bytes: usize) -> Result<()> {
    ensure!(
        address != 0 && address.checked_add(bytes).is_some(),
        "invalid depth model range {address:#x}+{bytes}"
    );
    Ok(())
}

fn admitted(view_kind: u32, mask: u32) -> bool {
    let common = view_kind & mask;
    common >= 256 && common & 0xff != 0
}

pub(super) fn tail_count(mem: &dyn TitleMemory, model: usize) -> Result<u16> {
    let explicit = mem.u16_at(model + 0x16)?;
    if explicit != 0 {
        return Ok(explicit);
    }
    let packed = mem.u8_at(model + 0x35)?;
    let mut tail = u16::from(packed >> 1);
    if packed & 1 == 0 && mem.u16_at(model + 0x14)? == 0 {
        tail |= u16::from(mem.u8_at(model + 0x30)?) << 7;
    }
    Ok(tail)
}

fn split_model(mem: &dyn TitleMemory, model: usize) -> Result<(u16, u16)> {
    let total = mem.u16_at(model + 0x36)?;
    let tail = tail_count(mem, model)?;
    ensure!(
        tail <= total,
        "depth model {model:#x} tail {tail} exceeds total {total}"
    );
    Ok((total - tail, total))
}

/// 00316860 dispatches the prefix and tail separately even when modes agree.
pub(crate) fn alternate_spans(
    mem: &dyn TitleMemory,
    model: usize,
    selector: u32,
) -> Result<Vec<Span>> {
    let (prefix, tail) = match selector {
        1 => (Some(0), None),
        2 => (None, Some(4)),
        3 => (Some(0), Some(4)),
        4 => (Some(0), Some(0)),
        5 => (None, Some(0)),
        6 => (Some(4), Some(4)),
        _ => return Ok(Vec::new()),
    };
    check_range(model, 0x38)?;
    let (split, total) = split_model(mem, model)?;
    let mut spans = Vec::new();
    for (start, end, mode) in [(0, split, prefix), (split, total, tail)] {
        if let Some(mode) = mode.filter(|_| start < end) {
            spans.push(Span {
                model,
                start,
                end,
                mode,
            });
        }
    }
    Ok(spans)
}

pub(super) fn capture(
    mem: &dyn TitleMemory,
    drawable: usize,
    lane: u32,
    view_kind: u32,
) -> Result<Models> {
    let mut models = Models::default();
    if lane >= 4 {
        return Ok(models);
    }
    check_range(drawable, 0x90)?;
    let lane = lane as usize;
    for i in lane..4 {
        let mask = mem.u32_at(drawable + 0x80 + 4 * i)?;
        if i == lane {
            models.exact_mask = mask;
        }
        // 002E0F7E tests the raw value before 002E0F86 clears bit 16.
        if mask != 0 {
            models.fallback_mask = mask & !0x10000;
            break;
        }
    }
    let lod = admitted(view_kind, models.exact_mask);
    let pass = admitted(view_kind, models.fallback_mask);
    if !lod && !pass {
        return Ok(models);
    }

    // Only the mask lookup advances. Both paths use the original lane list.
    let list = mem.u64_at(drawable + 0x50 + 8 * lane)? as usize;
    check_range(list, 10)?;
    let count = usize::from(mem.u16_at(list + 8)?);
    if count == 0 {
        return Ok(models);
    }
    let array = mem.u64_at(list)? as usize;
    check_range(array, 8 * count)?;
    let model_at = |i: usize| -> Result<usize> {
        let model = mem.u64_at(array + 8 * i)? as usize;
        if model != 0 {
            check_range(model, 0x38)?;
        }
        Ok(model)
    };

    // 00322D80: ascending all-model walk, splitting only nonempty ranges.
    if lod {
        for i in 0..count {
            let model = model_at(i)?;
            if model == 0 {
                continue;
            }
            let (split, total) = split_model(mem, model)?;
            if split != 0 {
                models.lod.push(Span {
                    model,
                    start: 0,
                    end: split,
                    mode: 0,
                });
            }
            if split != total {
                models.lod.push(Span {
                    model,
                    start: split,
                    end: total,
                    mode: 4,
                });
            }
        }
    }
    // 002E0F30: reverse selector-3 order, before the material checks.
    if pass {
        for i in (0..count).rev() {
            let model = model_at(i)?;
            if model == 0 || u32::from(mem.u8_at(model + 0x34)?) & (view_kind >> 8) == 0 {
                continue;
            }
            let total = mem.u16_at(model + 0x36)?;
            if total != 0 {
                models.pass.push(Span {
                    model,
                    start: 0,
                    end: total,
                    mode: 0,
                });
            }
        }
    }
    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const DRAW: usize = 0x10000;
    const LIST: usize = 0x20000;
    const ARRAY: usize = 0x30000;
    const A: usize = 0x40000;
    const B: usize = 0x50000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(DRAW + 0x58, LIST as u64)?;
        m.put_u64(LIST, ARRAY as u64)?;
        m.write(LIST + 8, &3u16.to_le_bytes())?;
        m.put_u64(ARRAY, A as u64)?;
        m.put_u64(ARRAY + 16, B as u64)?;
        for model in [A, B] {
            m.put_u8(model + 0x34, 2)?;
            m.write(model + 0x36, &140u16.to_le_bytes())?;
        }
        Ok(m)
    }

    #[test]
    fn alternate_selectors_keep_distinct_ordered_calls() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(A + 0x35, 7)?;
        let prefix = |mode| Span {
            model: A,
            start: 0,
            end: 137,
            mode,
        };
        let tail = |mode| Span {
            model: A,
            start: 137,
            end: 140,
            mode,
        };
        assert_eq!(alternate_spans(&m, A, 1)?, [prefix(0)]);
        assert_eq!(alternate_spans(&m, A, 2)?, [tail(4)]);
        assert_eq!(alternate_spans(&m, A, 3)?, [prefix(0), tail(4)]);
        assert_eq!(alternate_spans(&m, A, 4)?, [prefix(0), tail(0)]);
        assert_eq!(alternate_spans(&m, A, 5)?, [tail(0)]);
        assert_eq!(alternate_spans(&m, A, 6)?, [prefix(4), tail(4)]);
        Ok(())
    }

    #[test]
    fn alternate_omits_empty_ranges_and_checks_tail_extent() -> Result<()> {
        let mut m = fixture()?;
        assert!(alternate_spans(&m, A, 2)?.is_empty());
        m.write(A + 0x16, &140u16.to_le_bytes())?;
        assert!(alternate_spans(&m, A, 1)?.is_empty());
        assert_eq!(
            alternate_spans(&m, A, 3)?,
            [Span {
                model: A,
                start: 0,
                end: 140,
                mode: 4
            }]
        );
        m.write(A + 0x16, &141u16.to_le_bytes())?;
        assert!(alternate_spans(&m, A, 3).is_err());
        for selector in [0, 7, u32::MAX] {
            assert!(alternate_spans(&m, A, selector)?.is_empty());
        }
        Ok(())
    }

    #[test]
    fn fallback_mask_keeps_original_lane_and_filters_model_flags() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(DRAW + 0x8c, 0x10201)?;
        m.put_u64(DRAW + 0x68, u64::MAX)?;
        m.put_u8(A + 0x34, 1)?;
        let result = capture(&m, DRAW, 1, 0x201)?;
        assert_eq!((result.exact_mask, result.fallback_mask), (0, 0x201));
        assert!(result.lod.is_empty());
        assert_eq!(
            result.pass,
            [Span {
                model: B,
                start: 0,
                end: 140,
                mode: 0
            }]
        );
        Ok(())
    }

    #[test]
    fn raw_bit_16_stops_fallback_before_masking() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(DRAW + 0x84, 0x10000)?;
        m.put_u32(DRAW + 0x88, 0x201)?;
        for lane in [0, 1] {
            let result = capture(&m, DRAW, lane, 0x201)?;
            assert_eq!(result.exact_mask, if lane == 1 { 0x10000 } else { 0 });
            assert_eq!(result.fallback_mask, 0);
            assert!(result.lod.is_empty() && result.pass.is_empty());
        }
        Ok(())
    }

    #[test]
    fn lane_and_both_mask_intersections_gate_list_access() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(capture(&m, usize::MAX, 4, u32::MAX)?.lod.is_empty());
        m.put_u64(DRAW + 0x58, u64::MAX)?;
        m.put_u32(DRAW + 0x84, 0x201)?;
        m.put_u32(DRAW + 0x88, 0x303)?;
        for view in [0x202, 0x101] {
            let result = capture(&m, DRAW, 1, view)?;
            assert_eq!(result.fallback_mask, 0x201);
            assert!(result.lod.is_empty() && result.pass.is_empty());
        }
        assert!(capture(&m, DRAW, 1, 0x201).is_err());
        Ok(())
    }

    #[test]
    fn ascending_lod_splits_and_reverse_pass_skip_nulls() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(DRAW + 0x84, 0x201)?;
        m.put_u8(A + 0x35, 6)?;
        m.put_u8(A + 0x30, 1)?;
        m.write(B + 0x16, &140u16.to_le_bytes())?;
        let result = capture(&m, DRAW, 1, 0x201)?;
        assert_eq!(
            result.lod,
            [
                Span {
                    model: A,
                    start: 0,
                    end: 9,
                    mode: 0
                },
                Span {
                    model: A,
                    start: 9,
                    end: 140,
                    mode: 4
                },
                Span {
                    model: B,
                    start: 0,
                    end: 140,
                    mode: 4
                },
            ]
        );
        assert_eq!(
            result.pass,
            [
                Span {
                    model: B,
                    start: 0,
                    end: 140,
                    mode: 0
                },
                Span {
                    model: A,
                    start: 0,
                    end: 140,
                    mode: 0
                },
            ]
        );
        m.put_u8(A + 0x35, 7)?;
        assert_eq!(tail_count(&m, A)?, 3);
        m.put_u8(A + 0x35, 6)?;
        m.put_u8(A + 0x14, 1)?;
        assert_eq!(tail_count(&m, A)?, 3);
        m.write(A + 0x16, &141u16.to_le_bytes())?;
        assert!(capture(&m, DRAW, 1, 0x201).is_err());
        Ok(())
    }
}
