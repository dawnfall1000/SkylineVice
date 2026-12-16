//! Shared view selection in 07D12840 and 03749568..037495E7.
use super::*;

fn any_mask(m: &dyn TitleMemory, address: usize) -> Result<bool> {
    let mut bytes = [0; 0x80];
    m.read(address, &mut bytes)?;
    Ok(bytes.iter().any(|&byte| byte != 0))
}

pub(super) fn force(m: &dyn TitleMemory, obj: usize) -> Result<bool> {
    obj.checked_add(0x377).context("caster view object overflow")?;
    if m.u8_at(obj + 0x331)? & 8 != 0 {
        return Ok(true);
    }
    let flags = m.u32_at(obj + 0x374)?;
    if flags & 0x200 != 0 || (flags & 0x840 == 0x840 && m.u8_at(obj + 0x1cd)? != 1) {
        return Ok(true);
    }

    // View type five bypasses only the mask decision. The linked object
    // can still force the low byte at 03749A9A.
    let masked = any_mask(m, obj + 0x218)?
        || (flags & 0x800 != 0 && any_mask(m, obj + 0x298)?)
        || flags & 0x400 != 0;
    if masked && m.u8_at(obj + 0x122)? != 5 {
        return Ok(true);
    }
    let linked = m.u64_at(obj + 0x148)? as usize;
    if linked == 0 {
        return Ok(false);
    }
    let field = linked.checked_add(0x40).context("caster view link overflow")?;
    Ok(m.u8_at(field)? & 8 != 0)
}

pub(super) fn selected(m: &dyn TitleMemory, obj: usize, view: u32) -> Result<u32> {
    Ok(if force(m, obj)? {
        (view & 0xff) | 0x100
    } else {
        view
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const OBJ: usize = 0x10000;
    const VIEW: u32 = 0xdead_beab;
    const FORCED: u32 = 0x1ab;

    #[test]
    fn direct_flags_override_type_five_but_combined_bits_check_the_exception() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(OBJ + 0x122, 5)?;
        assert_eq!(selected(&m, OBJ, VIEW)?, VIEW);
        m.put_u8(OBJ + 0x331, 8)?;
        assert_eq!(selected(&m, OBJ, VIEW)?, FORCED);
        m.put_u8(OBJ + 0x331, 0)?;
        for flags in [0x200, 0x840] {
            m.put_u32(OBJ + 0x374, flags)?;
            assert_eq!(selected(&m, OBJ, VIEW)?, FORCED);
        }
        m.put_u8(OBJ + 0x1cd, 1)?;
        assert_eq!(selected(&m, OBJ, VIEW)?, VIEW);
        Ok(())
    }

    #[test]
    fn second_mask_requires_bit_eleven_and_both_masks_stop_at_their_boundaries() -> Result<()> {
        for offset in [0x217, 0x218, 0x297, 0x298, 0x317, 0x318] {
            let mut m = FakeMemory::default();
            m.put_u8(OBJ + offset, 0x80)?;
            for flags in [0, 0x800] {
                m.put_u32(OBJ + 0x374, flags)?;
                let end = if flags == 0 { 0x298 } else { 0x318 };
                let forced = (0x218..end).contains(&offset);
                assert_eq!(selected(&m, OBJ, VIEW)?, if forced { FORCED } else { VIEW });
            }
        }
        Ok(())
    }

    #[test]
    fn type_five_falls_through_to_linked_view() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(OBJ + 0x374, 0x400)?;
        assert_eq!(selected(&m, OBJ, VIEW)?, FORCED);
        m.put_u8(OBJ + 0x122, 5)?;
        m.put_u64(OBJ + 0x148, 0x20000)?;
        m.put_u8(0x20040, 4)?;
        assert_eq!(selected(&m, OBJ, VIEW)?, VIEW);
        m.put_u8(0x20040, 8)?;
        assert_eq!(selected(&m, OBJ, VIEW)?, FORCED);
        Ok(())
    }
}
