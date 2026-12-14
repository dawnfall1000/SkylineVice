//! Jobs 23..26 use the 06348130 callback of 001A8C70. Keep both the
//! source lane and the geometry index through the 001AD5D0 material walk.
use super::caster_sources::Layout;
use super::{TitleMemory, depth_item::Item, depth_models::tail_count};
use anyhow::{Context, Result, ensure};

pub(super) fn field<const N: usize>(
    m: &dyn TitleMemory,
    base: usize,
    offset: usize,
) -> Result<[u8; N]> {
    ensure!(base != 0, "missing caster base for +{offset:#x}");
    let address = base.checked_add(offset).context("caster field overflow")?;
    address.checked_add(N).context("caster span overflow")?;
    let mut bytes = [0; N];
    m.read_gpu_input(address, &mut bytes)?;
    Ok(bytes)
}

pub(super) fn ptr(m: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    Ok(usize::from_le_bytes(field(m, base, offset)?))
}

fn admitted(mask: u32, view: u32) -> bool {
    let common = mask & view;
    common >= 256 && common & 0xff != 0
}

fn lane_mask(m: &dyn TitleMemory, drawable: usize, lane: usize) -> Result<u32> {
    for i in lane..4 {
        let mask = u32::from_le_bytes(field(m, drawable, 0x80 + 4 * i)?);
        if mask != 0 {
            return Ok(mask & !0x10000);
        }
    }
    Ok(0)
}

fn override_mask(m: &dyn TitleMemory, tls: usize) -> Result<Option<u32>> {
    let context = m.u64_at(tls - 0xe8)? as usize;
    if context == 0 || field::<1>(m, context, 0x38)?[0] & 1 != 0 {
        return Ok(None);
    }
    let mask = u32::from_le_bytes(field(m, context, 0x3c)?);
    Ok((mask != u32::MAX).then_some(mask))
}

pub(super) fn select(
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    source: usize,
    view: u32,
    layout: Layout,
) -> Result<Vec<(Item, u8, u32, u32)>> {
    ensure!(tls >= 0x12d0, "missing caster TLS");
    ensure!(
        m.u8_at(tls - 0x10be)? == 0,
        "001A8C70 active caster filter requires separate selection"
    );
    let bits = u32::from_le_bytes(field(m, source, 0xa0)?);
    let lanes = (bits >> 15) & 15;
    let first = lanes.trailing_zeros() as usize;
    let mut items = Vec::new();
    if lanes == 0 {
        return Ok(items);
    }
    let drawable = ptr(m, obj, 8)?;
    let zero_selector = (bits >> 23) & 3 == 0;
    let skin_enabled = match layout {
        Layout::Array => u16::from_le_bytes(field(m, obj, 0x334)?) & 0x400 != 0,
        // 06351004 clears EDX. 001A9205 and 001AB793 set the callback
        // skin flag from +2B8h. The transient object has no +334h owner.
        Layout::Transient => field::<1>(m, obj, 0x2b8)?[0] & 0x40 != 0,
    };
    // 0634B544 can force TLS mode 6 for this draw without changing the source selector.
    let force_tail = m.u32_at(tls - 0x12d0)? == 6
        || (layout == Layout::Array
            && view & 0xff == 1
            && u32::from_le_bytes(field(m, obj, 0x123)?) & 0x44000 == 0x44000
            && m.u8_at(m.global(0x0c08_bb1d))? != 0);
    for lane in first..4 {
        // 001A9500..9537 indexes relative to the first lane, including gaps.
        if lanes & (1 << lane) == 0
            || (bits & (1 << 22) != 0 && ptr(m, source, 0x28 + 8 * (lane - first))? == 0)
        {
            continue;
        }
        let list = ptr(m, drawable, 0x50 + 8 * lane)?;
        if list == 0 || !admitted(lane_mask(m, drawable, lane)?, view) {
            continue;
        }
        let count = u16::from_le_bytes(field(m, list, 8)?);
        let models = ptr(m, list, 0)?;
        // 001A993B resets the index per lane. 001A94F3 advances by every
        // non-null model's full geometry count, including hidden models.
        let mut next_base = 0u32;
        for i in 0..usize::from(count) {
            let model = ptr(m, models, 8 * i)?;
            if model == 0 {
                continue;
            }
            let total = u16::from_le_bytes(field(m, model, 0x36)?);
            let model_base = next_base;
            next_base += u32::from(total); // u16 model count times u16 geometry count fits.
            if total == 0 || u32::from(field::<1>(m, model, 0x34)?[0]) & (view >> 8) == 0 {
                continue;
            }
            let skinned = skin_enabled
                && (u16::from_le_bytes(field(m, model, 0x14)?) != 0
                    || field::<1>(m, model, 0x35)?[0] & 1 != 0);
            let split = if force_tail {
                0
            } else if zero_selector {
                total
                    .checked_sub(tail_count(m, model)?)
                    .context("caster tail exceeds geometry count")?
            } else {
                total
            };
            let materials = ptr(m, ptr(m, drawable, 0x10)?, 0x10)?;
            let mapping = ptr(m, model, 0x20)?;
            let geometry = ptr(m, model, 8)?;
            let shared_mask = override_mask(m, tls)?;
            for j in 0..total {
                let slot = u16::from_le_bytes(field(m, mapping, 2 * usize::from(j))?);
                let material = ptr(m, materials, 8 * usize::from(slot))?;
                ensure!(
                    material != 0,
                    "missing caster material {slot} for {model:#x}"
                );
                let mask = match shared_mask {
                    Some(mask) => mask,
                    None => u32::from_le_bytes(field(m, material, 0x3c)?),
                };
                if !admitted(mask, view) {
                    continue;
                }
                let source_geometry = ptr(m, geometry, 8 * usize::from(j))?;
                ensure!(
                    source_geometry != 0,
                    "missing caster geometry {j} on {model:#x}"
                );
                let mode = u8::from(skinned) + 4 * u8::from(j >= split);
                let column = mode + 8 * u8::from(zero_selector);
                items.push((
                    Item {
                        proxy: obj,
                        drawable,
                        model,
                        material,
                        source_geometry,
                        source_index: j,
                        output_index: u32::from(j),
                    },
                    column,
                    lane as u32,
                    model_base,
                ));
            }
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    const TLS: usize = 0x20000;
    const OBJ: usize = 0x30000;
    const SRC: usize = 0x40000;
    const DRAW: usize = 0x50000;
    const MODEL: usize = 0x60000;
    const VIEW: u32 = 0x201;
    const FLAGS: u32 = (0b1010 << 15) | (1 << 22);

    fn setup() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(OBJ + 8, DRAW as u64)?;
        m.put_u8(OBJ + 0x335, 4)?;
        m.put_u32(SRC + 0xa0, FLAGS)?;
        m.put_u64(SRC + 0x28, 1)?;
        m.put_u64(SRC + 0x38, 1)?;
        m.put_u64(DRAW + 0x58, 0x70000)?;
        m.put_u64(DRAW + 0x68, 0x70000)?;
        m.put_u32(DRAW + 0x8c, VIEW)?;
        m.put_u64(0x70000, 0x71000)?;
        m.put_u8(0x70008, 2)?;
        m.put_u64(0x71008, MODEL as u64)?;
        m.put_u8(MODEL + 0x34, 2)?;
        m.put_u8(MODEL + 0x35, 3)?;
        m.put_u8(MODEL + 0x36, 2)?;
        m.put_u64(MODEL + 8, 0x72000)?;
        m.put_u64(0x72000, 0x73000)?;
        m.put_u64(0x72008, 0x74000)?;
        m.put_u64(MODEL + 0x20, 0x75000)?;
        m.put_u8(0x75000, 1)?;
        m.put_u64(DRAW + 0x10, 0x76000)?;
        m.put_u64(0x76010, 0x77000)?;
        m.put_u64(0x77000, 0x78000)?;
        m.put_u64(0x77008, 0x79000)?;
        m.put_u32(0x7803c, VIEW)?;
        m.put_u32(0x7903c, VIEW)?;
        Ok(m)
    }

    fn columns(m: &FakeMemory) -> Result<Vec<(u8, u32)>> {
        Ok(select(m, TLS, OBJ, SRC, VIEW, Layout::Array)?
            .into_iter()
            .map(|(_, column, lane, _)| (column, lane))
            .collect())
    }

    #[test]
    fn transient_skin_uses_callback_flag_instead_of_array_extension() -> Result<()> {
        let mut m = setup()?;
        for flag in [0, 0x40] {
            m.put_u8(OBJ + 0x2b8, flag)?;
            let items = select(&m, TLS, OBJ, SRC, VIEW, Layout::Transient)?;
            assert!(!items.is_empty());
            assert!(
                items
                    .iter()
                    .all(|(_, column, _, _)| column & 1 == u8::from(flag != 0))
            );
        }
        Ok(())
    }

    #[test]
    fn hidden_models_advance_duplicate_draw_offsets_per_lane() -> Result<()> {
        let mut m = setup()?;
        m.put_u8(0x70008, 4)?;
        m.put_u64(0x71010, 0x81000)?;
        m.put_u8(0x81036, 5)?;
        m.put_u64(0x71018, MODEL as u64)?;
        let actual: Vec<_> = select(&m, TLS, OBJ, SRC, VIEW, Layout::Array)?
            .into_iter()
            .map(|(item, _, lane, base)| (lane, base + u32::from(item.source_index)))
            .collect();
        assert_eq!(
            actual,
            [
                (1, 0),
                (1, 1),
                (1, 7),
                (1, 8),
                (3, 0),
                (3, 1),
                (3, 7),
                (3, 8)
            ]
        );
        Ok(())
    }

    #[test]
    fn sparse_lanes_and_first_nonzero_mask() -> Result<()> {
        let mut m = setup()?;
        assert_eq!(columns(&m)?, [(9, 1), (13, 1), (9, 3), (13, 3)]);
        m.put_u32(DRAW + 0x84, 0x10000)?;
        assert_eq!(columns(&m)?, [(9, 3), (13, 3)]);
        m.put_u64(SRC + 0x38, 0)?;
        assert!(columns(&m)?.is_empty());
        m.put_u32(SRC + 0xa0, FLAGS & !(1 << 22))?;
        assert_eq!(columns(&m)?, [(9, 3), (13, 3)]);
        Ok(())
    }

    #[test]
    fn override_preserves_source_geometry_and_slot() -> Result<()> {
        let mut m = setup()?;
        m.put_u32(0x7903c, 0x200)?;
        m.put_u64(TLS - 0xe8, 0x80000)?;
        m.put_u32(0x8003c, u32::MAX)?;
        let items = select(&m, TLS, OBJ, SRC, VIEW, Layout::Array)?;
        let item = items[0].0;
        assert_eq!(
            (
                item.source_index,
                item.output_index,
                item.material,
                item.source_geometry
            ),
            (1, 1, 0x78000, 0x74000)
        );
        m.put_u32(0x8003c, VIEW)?;
        assert_eq!(columns(&m)?.len(), 4);
        m.put_u8(0x80038, 1)?;
        assert_eq!(columns(&m)?.len(), 2);
        Ok(())
    }

    #[test]
    fn selector_and_forced_modes() -> Result<()> {
        let mut m = setup()?;
        m.put_u64(SRC + 0x38, 0)?;
        m.put_u32(SRC + 0xa0, FLAGS | (2 << 23))?;
        assert_eq!(columns(&m)?, [(1, 1), (1, 1)]);
        m.put_u32(TLS - 0x12d0, 6)?;
        assert_eq!(columns(&m)?, [(5, 1), (5, 1)]);
        m.put_u32(TLS - 0x12d0, 0)?;
        m.put_u32(OBJ + 0x123, 0x44000)?;
        m.put_u8(m.g(0x0c08_bb1d), 1)?;
        m.put_u8(OBJ + 0x335, 0)?;
        assert_eq!(columns(&m)?, [(4, 1), (4, 1)]);
        m.put_u8(TLS - 0x10be, 1)?;
        assert!(columns(&m).is_err());
        Ok(())
    }
}
