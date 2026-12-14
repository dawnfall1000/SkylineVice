//! 07D1B230 PrepareAlternateMemberDraw and its 07D15DC0 state update, in
//! stock order. The console context parts (`[fs:0]-28h`, `[fs:0]-3F0h`)
//! become native bind-table work in the caller; every CPU store stays here.
use super::*;

/// 063892A0 stores the class-3 (F) semantic for 20E8D04Dh here.
const MEMBER_CONSTANT_ID: u32 = 0x0c62_c1a4;
/// RetailFrameDirtyPhaseMasks: three five-dword rows at +0, +14h, +28h.
const PHASE_MASKS: u32 = 0x0c03_6a00;
/// vbroadcastss source for the all-lane mask update.
const MASK_FILL: u32 = 0x09c7_c770;
/// RetailFrameBitZeroConstantSource: one 80h-byte record per lane.
const BIT_ZERO_SOURCE: u32 = 0x0c03_21b0;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Arm {
    /// (+5D & 0Ah) != 0Ah: no renderer object beyond the null-checked contexts.
    Plain,
    /// Index and companion structured buffers from +78h / +80h.
    Visibility,
}

pub(super) fn arm(flags: u8) -> Arm {
    if flags & 0x0a == 0x0a {
        Arm::Visibility
    } else {
        Arm::Plain
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Member {
    /// 07D1B230 returned zero before any store.
    Skip,
    /// Returned one. The caller marks bind-table dirty bit 40 (07D15DC0) and
    /// publishes F slot `id` from the 48 bytes at `address` (07D1B2D9..).
    Draw { publish: Option<(u16, usize)> },
    /// Returned one after binds that have no native reader.
    Pending(String),
}

fn or_u32(m: &mut dyn TitleMemory, at: usize, bits: u32) -> Result<()> {
    let value = m.u32_at(at)?;
    m.put_u32(at, value | bits)
}

fn or_u8(m: &mut dyn TitleMemory, at: usize, bits: u8) -> Result<()> {
    let value = m.u8_at(at)?;
    m.put_u8(at, value | bits)
}

// vorps ymm/xmm over +0..+2Fh, then qword +30h |= 100000001h and byte +38h |= 1.
fn fill_all(m: &mut dyn TitleMemory, base: usize, fill: u32) -> Result<()> {
    for i in 0..12 {
        or_u32(m, base + 4 * i, fill)?;
    }
    or_u32(m, base + 0x30, 1)?;
    or_u32(m, base + 0x34, 1)?;
    or_u8(m, base + 0x38, 1)
}

/// 07D15DC0 after its optional binds (Hex-Rays lines 225..434), with the
/// weak cells null on PC. TLS-3F8h is the phase byte, TLS-144h the lane.
fn phase_stores(m: &mut dyn TitleMemory, tls: usize) -> Result<()> {
    let phase = m.u8_at(tls - 0x3f8)?;
    let base = m.global(PHASE_MASKS);
    let source = m.global(BIT_ZERO_SOURCE);
    let fill = m.u32_at(m.global(MASK_FILL))?;
    if phase == 0 {
        // Five iterations clear float 21 of every lane record (stride 32 floats).
        for lane in 0..5 {
            fill_all(m, base, fill)?;
            m.put_f32(source + 0x80 * lane + 0x54, 0.)?;
        }
        return Ok(());
    }
    let lane = m.u8_at(tls - 0x144)?;
    let index = usize::from(phase) + usize::from(lane);
    if phase == 1 {
        for row in [0, 0x14, 0x28] {
            or_u8(m, base + 4 * index + row, 1)?;
        }
    } else {
        fill_all(m, base, fill)?;
    }
    m.put_f32(source + 0x80 * index + 0x54, 0.)
}

pub(super) fn prepare(m: &mut dyn TitleMemory, tls: usize, item: usize) -> Result<Member> {
    if m.u64_at(item + 0x18)? == 0 || m.u8_at(item + 0x3c)? == 2 {
        return Ok(Member::Skip);
    }
    // 07D1B25x: the first member with bit 1 set and bits 0 and 2 clear.
    let list = m.u64_at(item + 0x70)? as usize;
    ensure!(list != 0, "missing alternate member list at {item:#x}");
    let mut eligible = false;
    for i in 0..m.u32_at(list + 4)? as usize {
        let member = m.u64_at(list + 8 + 8 * i)? as usize;
        if m.u8_at(member + 0x8c)? & 7 == 2 {
            eligible = true;
            break;
        }
    }
    if !eligible {
        return Ok(Member::Skip);
    }
    match state_update(m, tls, item)? {
        Member::Draw { .. } => {}
        other => return Ok(other),
    }
    let id = m.u16_at(m.global(MEMBER_CONSTANT_ID))?;
    let address = m.u64_at(item + 0x140)? as usize;
    Ok(Member::Draw {
        publish: (id != 0 && address != 0).then_some((id, address)),
    })
}

/// 07D15DC0(item) on its own, as called through vtable slot +120h when the
/// item class installs it directly: no 07D1B230 pre-checks and no F publish.
pub(super) fn state_update(m: &mut dyn TitleMemory, tls: usize, item: usize) -> Result<Member> {
    let arm = arm(m.u8_at(item + 0x5d)?);
    let pending = if arm == Arm::Visibility {
        let index = m.u64_at(item + 0x78)?;
        let count = m.u32_at(item + 0x90)?;
        if index == 0 || count == 0 {
            return Ok(Member::Skip);
        }
        Some(format!(
            "item={item:x} 07D15DC0 caster visibility buffers index={index:x}/{count} companion={:x}/{} have no native reader",
            m.u64_at(item + 0x80)?,
            m.u32_at(item + 0x94)?
        ))
    } else {
        None
    };
    phase_stores(m, tls)?;
    if let Some(reason) = pending {
        return Ok(Member::Pending(reason));
    }
    Ok(Member::Draw { publish: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const ITEM: usize = 0x10000;
    const LIST: usize = 0x20000;
    const MEMBER: usize = 0x30000;
    const TLS: usize = 0x90000;

    fn fixture(flags: u8) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(ITEM + 0x18, 1)?;
        m.put_u64(ITEM + 0x70, LIST as u64)?;
        m.put_u32(LIST + 4, 1)?;
        m.put_u64(LIST + 8, MEMBER as u64)?;
        m.put_u8(MEMBER + 0x8c, 2)?;
        m.put_u8(ITEM + 0x5d, flags)?;
        m.put_u32(m.g(MASK_FILL), 1)?;
        Ok(m)
    }

    #[test]
    fn publication_needs_both_semantic_and_record() -> Result<()> {
        let mut m = fixture(9)?;
        assert_eq!(prepare(&mut m, TLS, ITEM)?, Member::Draw { publish: None });
        m.write(m.g(MEMBER_CONSTANT_ID), &0x0e5u16.to_le_bytes())?;
        assert_eq!(prepare(&mut m, TLS, ITEM)?, Member::Draw { publish: None });
        m.put_u64(ITEM + 0x140, 0x40000)?;
        assert_eq!(prepare(&mut m, TLS, ITEM)?, Member::Draw { publish: Some((0x0e5, 0x40000)) });
        m.write(m.g(MEMBER_CONSTANT_ID), &0u16.to_le_bytes())?;
        assert_eq!(prepare(&mut m, TLS, ITEM)?, Member::Draw { publish: None });
        Ok(())
    }

    #[test]
    fn arm_follows_both_flag_bits() -> Result<()> {
        for (flags, expected) in [(5, Arm::Plain), (9, Arm::Plain), (2, Arm::Plain), (8, Arm::Plain)] {
            assert_eq!(arm(flags), expected, "flags={flags:x}");
        }
        assert_eq!(arm(0x0a), Arm::Visibility);
        assert_eq!(arm(0x0e), Arm::Visibility);
        let mut m = fixture(0x0a)?;
        assert_eq!(prepare(&mut m, TLS, ITEM)?, Member::Skip);
        m.put_u64(ITEM + 0x78, 0x50000)?;
        assert_eq!(prepare(&mut m, TLS, ITEM)?, Member::Skip);
        m.put_u32(ITEM + 0x90, 4)?;
        assert!(matches!(prepare(&mut m, TLS, ITEM)?, Member::Pending(_)));
        Ok(())
    }

    #[test]
    fn ineligible_members_return_before_any_store() -> Result<()> {
        let mut m = fixture(5)?;
        m.put_u8(MEMBER + 0x8c, 6)?;
        assert_eq!(prepare(&mut m, TLS, ITEM)?, Member::Skip);
        assert_eq!(m.u32_at(m.g(PHASE_MASKS))?, 0);
        m.put_u8(MEMBER + 0x8c, 2)?;
        m.put_u8(ITEM + 0x3c, 2)?;
        assert_eq!(prepare(&mut m, TLS, ITEM)?, Member::Skip);
        assert_eq!(m.u32_at(m.g(PHASE_MASKS))?, 0);
        Ok(())
    }

    #[test]
    fn phase_zero_fills_all_lanes_and_phase_one_marks_one_lane() -> Result<()> {
        let mut m = fixture(5)?;
        for lane in 0..5 {
            m.put_f32(m.g(BIT_ZERO_SOURCE) + 0x80 * lane + 0x54, 7.)?;
        }
        prepare(&mut m, TLS, ITEM)?;
        for i in 0..14 {
            assert_eq!(m.u32_at(m.g(PHASE_MASKS) + 4 * i)?, 1, "dword {i}");
        }
        assert_eq!(m.u8_at(m.g(PHASE_MASKS) + 0x38)?, 1);
        for lane in 0..5 {
            assert_eq!(m.f32_at(m.g(BIT_ZERO_SOURCE) + 0x80 * lane + 0x54)?, 0.);
        }

        let mut m = fixture(5)?;
        m.put_u8(TLS - 0x3f8, 1)?;
        m.put_u8(TLS - 0x144, 2)?;
        m.put_f32(m.g(BIT_ZERO_SOURCE) + 0x80 * 3 + 0x54, 7.)?;
        m.put_f32(m.g(BIT_ZERO_SOURCE) + 0x54, 7.)?;
        prepare(&mut m, TLS, ITEM)?;
        let base = m.g(PHASE_MASKS);
        for row in [0, 0x14, 0x28] {
            for index in 0..5 {
                assert_eq!(m.u8_at(base + row + 4 * index)?, u8::from(index == 3));
            }
        }
        assert_eq!(m.f32_at(m.g(BIT_ZERO_SOURCE) + 0x80 * 3 + 0x54)?, 0.);
        assert_eq!(m.f32_at(m.g(BIT_ZERO_SOURCE) + 0x54)?, 7.);

        let mut m = fixture(5)?;
        m.put_u8(TLS - 0x3f8, 2)?;
        prepare(&mut m, TLS, ITEM)?;
        assert_eq!(m.u32_at(m.g(PHASE_MASKS) + 0x2c)?, 1);
        assert_eq!(m.u32_at(m.g(PHASE_MASKS) + 0x34)?, 1);
        Ok(())
    }

    #[test]
    fn direct_state_update_skips_wrapper_checks_and_never_publishes() -> Result<()> {
        let mut m = fixture(5)?;
        // Wrapper pre-checks would skip: item+18h null, +3Ch == 2, ineligible member.
        m.put_u64(ITEM + 0x18, 0)?;
        m.put_u8(ITEM + 0x3c, 2)?;
        m.put_u8(MEMBER + 0x8c, 6)?;
        m.write(m.g(MEMBER_CONSTANT_ID), &0x0e5u16.to_le_bytes())?;
        m.put_u64(ITEM + 0x140, 0x40000)?;
        assert_eq!(prepare(&mut m, TLS, ITEM)?, Member::Skip);
        assert_eq!(state_update(&mut m, TLS, ITEM)?, Member::Draw { publish: None });
        assert_eq!(m.u32_at(m.g(PHASE_MASKS))?, 1);
        Ok(())
    }

    #[test]
    fn direct_visibility_arm_needs_both_buffers() -> Result<()> {
        let mut m = fixture(0x0a)?;
        assert_eq!(state_update(&mut m, TLS, ITEM)?, Member::Skip);
        m.put_u64(ITEM + 0x78, 0x50000)?;
        assert_eq!(state_update(&mut m, TLS, ITEM)?, Member::Skip);
        assert_eq!(m.u32_at(m.g(PHASE_MASKS))?, 0);
        m.put_u32(ITEM + 0x90, 4)?;
        assert!(matches!(state_update(&mut m, TLS, ITEM)?, Member::Pending(_)));
        Ok(())
    }
}
