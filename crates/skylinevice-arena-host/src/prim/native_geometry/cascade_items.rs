//! Composite drawable route 003235F0 -> 00328120 -> 0031CB40.
use super::{TitleMemory, depth_item::Item};
use crate::native_geometry::world_select::{kind_0009b250, kind_00301320};
use anyhow::{Context, Result, ensure};
use std::ops::Range;

fn field<const N: usize>(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<[u8; N]> {
    ensure!(base != 0, "missing cascade item base for +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("cascade item address overflow")?;
    address
        .checked_add(N)
        .context("cascade item span overflow")?;
    let mut bytes = [0; N];
    m.read_gpu_input(address, &mut bytes)?;
    Ok(bytes)
}

fn pointer(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    Ok(usize::from_le_bytes(field(m, base, offset)?))
}

fn indices(count: u16, index: u32, kind: &str) -> Result<Range<u16>> {
    if index == u32::MAX {
        return Ok(0..count);
    }
    ensure!(
        index < u32::from(count),
        "cascade {kind} index {index} outside {count}"
    );
    Ok(index as u16..index as u16 + 1)
}

pub(super) fn select(
    m: &dyn TitleMemory,
    tls: usize,
    proxy: usize,
    drawable: usize,
    lod: u8,
    group: usize,
    view: u32,
) -> Result<Vec<(Item, u8)>> {
    ensure!(tls >= 0x12d8, "missing cascade item TLS");
    let list = pointer(m, drawable, 0x50 + 8 * usize::from(lod))?;
    let count = u16::from_le_bytes(field(m, list, 8)?);
    let entries = pointer(m, list, 0)?;
    let mut items = Vec::new();
    for index in indices(count, m.u32_at(tls - 0x12d4)?, "model")? {
        let model = pointer(m, entries, 8 * usize::from(index))?;
        if model == 0 {
            continue;
        }
        let callback = m.u64_at(tls - 0xab0)?;
        ensure!(
            callback == 0,
            "00328120 cascade model callback {callback:#x}"
        );
        let selector = m.u32_at(tls - 0x12d0)?;
        let skin = u16::from_le_bytes(field(m, model, 0x14)?);
        let flags = field::<1>(m, model, 0x35)?[0];
        let skinned = skin != 0 || flags & 1 != 0;
        ensure!(
            selector == 4 || (selector == 3 && skinned),
            "00328120 cascade model {model:#x} selector={selector} skin={skin} flags={flags:#x}"
        );
        if u32::from(field::<1>(m, model, 0x34)?[0]) & (view >> 8) == 0 {
            continue;
        }
        if !skinned && pointer(m, model, 0x18)? != 0 {
            let bounds = m.u64_at(tls - 0x12c8)?;
            ensure!(bounds == 0, "0031CB40 cascade bounds callback {bounds:#x}");
        }
        // 003288C8 and 00328A7C both use mode zero for selector four.
        // Visit the prefix and tail together in their original order.
        let total = u16::from_le_bytes(field(m, model, 0x36)?);
        let mut spans = Vec::with_capacity(2);
        if skinned {
            // 003287F0 / 0032879E. Each nonempty span independently checks
            // TLS -12D8, even when it specifies an index in the other span.
            let tail = super::depth_models::tail_count(m, model)?;
            let split = total
                .checked_sub(tail)
                .context("skinned tail exceeds model")?;
            for (span, mode) in [
                (0..split, 1),
                (split..total, if selector == 3 { 5 } else { 1 }),
            ] {
                if span.is_empty() {
                    continue;
                }
                let index = m.u32_at(tls - 0x12d8)?;
                spans.push((
                    if index == u32::MAX {
                        span
                    } else {
                        indices(total, index, "geometry")?
                    },
                    mode,
                ));
            }
        } else {
            let selected = if total > 1 {
                indices(total, m.u32_at(tls - 0x12d8)?, "geometry")?
            } else {
                0..total
            };
            spans.push((selected, 0));
        }
        let geometries = pointer(m, model, 8)?;
        let mut mapping = None;
        for (source_index, mode) in spans
            .into_iter()
            .flat_map(|(r, mode)| r.map(move |i| (i, mode)))
        {
            let i = usize::from(source_index);
            let source_geometry = pointer(m, geometries, 8 * i)?;
            ensure!(
                source_geometry != 0,
                "missing cascade geometry {i} on {model:#x}"
            );
            let flags = if !skinned && total > 1 {
                u32::from_le_bytes(field(m, source_geometry, 0x30)?) & 0xc0
            } else {
                0
            };
            if flags == 0x40 {
                continue;
            }
            let (slots, materials) = match mapping {
                Some(pair) => pair,
                None => {
                    let group = if group == 0 {
                        pointer(m, drawable, 0x10)?
                    } else {
                        group
                    };
                    let pair = (pointer(m, model, 0x20)?, pointer(m, group, 0x10)?);
                    mapping = Some(pair);
                    pair
                }
            };
            let slot = u16::from_le_bytes(field(m, slots, 2 * i)?);
            let material = pointer(m, materials, 8 * usize::from(slot))?;
            if skinned {
                let callback = m.u64_at(tls - 0xac8)?;
                ensure!(callback == 0, "00312650 effect callback {callback:#x}");
            }
            let mask = u32::from_le_bytes(field(m, material, 0x3c)?) & view;
            if mask < 256 || mask & 0xff == 0 {
                continue;
            }
            let callback = m.u64_at(tls - 0xa50)?;
            ensure!(
                callback == 0,
                "0031CB40 cascade material callback {callback:#x}"
            );
            let column = if skinned {
                // 00301371..1393. A null subobject contributes zero bias.
                let sub = pointer(m, source_geometry, 0x40)?;
                let word = (sub != 0).then(|| m.u64_at(sub + 8)).transpose()?;
                kind_00301320(mode, word)
            } else {
                kind_0009b250(mode)
            };
            items.push((
                Item {
                    proxy,
                    drawable,
                    model,
                    material,
                    source_geometry,
                    source_index,
                    output_index: u32::from(source_index) + u32::from(flags == 0x80),
                },
                column,
            ));
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x20000;
    const DRAWABLE: usize = 0x30000;
    const MODEL: usize = 0x40000;
    const GROUP: usize = 0x50000;

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(TLS - 0x12d0, 4)?;
        m.put_u32(TLS - 0x12d4, u32::MAX)?;
        m.put_u32(TLS - 0x12d8, u32::MAX)?;
        m.put_u64(DRAWABLE + 0x58, 0x31000)?;
        m.put_u64(0x31000, 0x32000)?;
        m.put_u32(0x31008, 2)?;
        m.put_u64(0x32008, MODEL as u64)?;
        m.put_u8(MODEL + 0x34, 2)?;
        m.put_u32(MODEL + 0x36, 3)?;
        m.put_u64(MODEL + 8, 0x41000)?;
        m.put_u64(0x41000, 0x42000)?;
        m.put_u64(0x41008, 0x43000)?;
        m.put_u64(0x41010, 0x44000)?;
        m.put_u32(0x42030, 0x80)?;
        m.put_u32(0x43030, 0x40)?;
        m.put_u64(MODEL + 0x20, 0x45000)?;
        m.put_u32(0x45000, 0xffff0001)?;
        m.put_u64(GROUP + 0x10, 0x51000)?;
        m.put_u64(0x51000, 0x52000)?;
        m.put_u64(0x51008, 0x53000)?;
        m.put_u32(0x5203c, 0x202)?;
        m.put_u32(0x5303c, 0x202)?;
        Ok(m)
    }

    fn items(m: &FakeMemory, group: usize) -> Result<Vec<Item>> {
        Ok(select(m, TLS, 0x10000, DRAWABLE, 1, group, 0x202)?
            .into_iter()
            .map(|(item, _)| item)
            .collect())
    }

    #[test]
    fn selector_three_skin_uses_distinct_columns_and_preserves_ordinals() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(TLS - 0x12d0, 3)?;
        m.put_u32(MODEL + 0x14, 2 | (1 << 16))?;
        m.put_u8(MODEL + 0x35, 1)?;
        m.put_u32(0x45000, 1)?;
        m.put_u64(0x43040, 0x56000)?;
        m.put_u64(0x56008, 1 << 39)?;
        let columns = |m: &FakeMemory| -> Result<Vec<_>> {
            Ok(select(m, TLS, 0x10000, DRAWABLE, 1, GROUP, 0x202)?
                .into_iter()
                .map(|(item, k)| (item.output_index, k))
                .collect())
        };
        assert_eq!(columns(&m)?, [(0, 9), (1, 10), (2, 13)]);
        m.put_u32(TLS - 0x12d8, 1)?;
        assert_eq!(columns(&m)?, [(1, 10), (1, 14)]);
        Ok(())
    }

    #[test]
    fn keeps_source_material_and_output_ordinal_distinct() -> Result<()> {
        let mut m = fixture()?;
        let selected = items(&m, GROUP)?;
        assert_eq!(selected.len(), 2);
        assert_eq!(selected[0].material, 0x53000);
        assert_eq!(selected[0].source_geometry, 0x42000);
        assert_eq!(selected[0].source_index, 0);
        assert_eq!(selected[0].output_index, 1);
        assert_eq!(selected[1].source_index, 2);
        assert_eq!(selected[1].output_index, 2);
        m.put_u64(DRAWABLE + 0x10, GROUP as u64)?;
        assert_eq!(items(&m, 0)?, selected);
        m.put_u32(0x5203c, 0x200)?;
        m.put_u32(0x5303c, 2)?;
        assert!(items(&m, GROUP)?.is_empty());
        Ok(())
    }

    #[test]
    fn honors_explicit_indices_and_single_geometry_path() -> Result<()> {
        let mut m = fixture()?;
        m.put_u32(TLS - 0x12d4, 0)?;
        assert!(items(&m, GROUP)?.is_empty());
        m.put_u32(TLS - 0x12d4, 1)?;
        m.put_u32(TLS - 0x12d8, 2)?;
        assert_eq!(items(&m, GROUP)?[0].source_index, 2);
        m.put_u32(MODEL + 0x36, 1)?;
        assert_eq!(items(&m, GROUP)?[0].output_index, 0);
        m.put_u8(MODEL + 0x34, 1)?;
        assert!(items(&m, GROUP)?.is_empty());
        Ok(())
    }

    #[test]
    fn refuses_unresolved_callbacks_and_other_model_routes() -> Result<()> {
        let mut m = fixture()?;
        m.put_u64(MODEL + 0x18, 0x55000)?;
        for offset in [0x12c8, 0xab0, 0xa50] {
            m.put_u64(TLS - offset, 0x56000)?;
            assert!(
                items(&m, GROUP)
                    .unwrap_err()
                    .to_string()
                    .contains("callback")
            );
            m.put_u64(TLS - offset, 0)?;
        }
        m.put_u8(MODEL + 0x35, 1)?;
        m.put_u64(TLS - 0xac8, 0x56000)?;
        assert!(items(&m, GROUP).is_err());
        m.put_u8(MODEL + 0x35, 0)?;
        m.put_u32(TLS - 0x12d0, 3)?;
        assert!(items(&m, GROUP).is_err());
        Ok(())
    }
}
