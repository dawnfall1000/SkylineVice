//! Live C90510 inputs captured under the gather job's producer borrow.
use super::light_numeric::numeric_api::{NumericEnvironment, TimecycleNumeric};
use crate::native_geometry::title_mem::{TitleMemory, tls};
use anyhow::{Context, Result, ensure};

fn timecycle(m: &dyn TitleMemory, base: u32) -> Result<TimecycleNumeric> {
    let value = |offset: u32| m.f32_at(m.global(base + offset));
    Ok(TimecycleNumeric {
        signed_radius_scale: [[value(0x3d0)?, value(0x3d4)?], [value(0x3d8)?, value(0x3dc)?]],
        ordinary_radius_scale: [value(0x3c8)?, value(0x3cc)?],
        classified_radius_scale: [value(0x440)?, value(0x444)?],
        classified_tail_scale: value(0x43c)?,
        aux_enable_threshold: value(0x434)?,
        tail_limit: value(0x420)?,
        interior_tail_limit: value(0x424)?,
        special_tail_limit: value(0x428)?,
        reserved: [0; 12],
    })
}

pub(super) fn capture(
    m: &dyn TitleMemory,
    tls: usize,
    camera_origin: [f32; 4],
) -> Result<NumericEnvironment> {
    let flags = tls.checked_sub(tls::THREAD_FLAGS).context("missing lighting TLS")?;
    // C90735, C91C41 and C91FE0 use fields of the same publication.
    let aux = m.global_ptr(0x0CC3_60C0)?;
    ensure!(aux != 0, "missing CC360C0 lighting publication");
    aux.checked_add(0x18e).context("lighting publication address overflow")?;
    let mut enabled = [0];
    let mut bit = [0];
    let mut gate = [0];
    let mut scale = [0; 4];
    m.read_gpu_input(aux + 0x18d, &mut enabled)?;
    m.read_gpu_input(aux + 0x160, &mut gate)?;
    m.read_gpu_input(aux + 0x16d, &mut bit)?;
    m.read_gpu_input(aux + 0x15c, &mut scale)?;
    let words = |va: u32| -> Result<[u32; 4]> {
        let mut values = [0; 4];
        let base = m.global(va);
        for (i, value) in values.iter_mut().enumerate() {
            *value = m.u32_at(base + 4 * i)?;
        }
        Ok(values)
    };
    Ok(NumericEnvironment {
        camera_origin,
        cpu_thread_flags: m.u32_at(flags)?,
        scalar_gate_a90e4b0: m.u8_at(m.global(0x0A90_E4B0))?,
        class_gate_b3f073c: m.u8_at(m.global(0x0B3F_073C))?,
        class_gate_b3f073d: m.u8_at(m.global(0x0B3F_073D))?,
        colour_gate_b4237f0: m.u8_at(m.global(0x0B42_37F0))?,
        profile_c167119: m.u8_at(m.global(0x0C16_7119))?,
        profile_c16711a: m.u8_at(m.global(0x0C16_711A))?,
        aux_enabled_18d: enabled[0],
        aux_enabled_160: gate[0],
        aux_bit_16d: bit[0],
        reserved0: [0; 3],
        aux_scale_15c: f32::from_le_bytes(scale),
        fallback_scalar_a912620: m.f32_at(m.global(0x0A91_2620))?,
        reserved1: [0; 8],
        colour_scale_main: words(0x0C15_F300 + 0x740)?.map(f32::from_bits),
        colour_scale_worker: words(0x0D6F_F4F0 + 0x740)?.map(f32::from_bits),
        zero_colour_fallback_be4cc40: words(0x0BE4_CC40)?.map(f32::from_bits),
        packed_world_origin: words(0x0D82_69A0)?,
        main: timecycle(m, 0x0D79_9580)?,
        worker: timecycle(m, 0x0D79_9580 + 0x16c0)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn missing_aux_publication_never_uses_root_bytes() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(m.g(0x0CC3_60C0) + 0x18d, 1)?;
        assert!(capture(&m, 0x40000, [0.; 4]).is_err());
        m.put_u64(m.g(0x0CC3_60C0), u64::MAX)?;
        assert!(capture(&m, 0x40000, [0.; 4]).is_err());
        Ok(())
    }

    #[test]
    fn captures_both_banks_and_preserves_raw_bits() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u32(0x40000 - 0xf0, 0x8000_0024)?;
        m.put_u64(m.g(0x0CC3_60C0), 0x50000)?;
        m.put_u8(0x5018d, 11)?;
        m.put_u8(0x50160, 12)?;
        m.put_u8(0x5016d, 0x81)?;
        m.put_u32(0x5015c, 0x7fc0_4321)?;
        m.put_u32(m.g(0x0A91_2620), 0x8000_0000)?;
        m.put_u8(m.g(0x0C16_711A), 0xfe)?;
        m.put_u32(m.g(0x0C15_FA40), 0x8000_0000)?;
        m.put_u32(m.g(0x0D6F_FC30), 0x7fc0_5678)?;
        m.put_u32(m.g(0x0BE4_CC4C), 0x4000_0000)?;
        m.put_u32(m.g(0x0D82_69AC), 0xffff_8000)?;
        m.put_f32(m.g(0x0D79_995C), 1.)?;
        m.put_f32(m.g(0x0D79_B01C), 2.)?;
        m.put_f32(m.g(0x0D79_99C0), 3.)?;
        m.put_f32(m.g(0x0D79_B074), 4.)?;
        let v = capture(&m, 0x40000, [5.; 4])?;
        assert_eq!(v.camera_origin, [5.; 4]);
        assert_eq!(v.cpu_thread_flags, 0x8000_0024);
        assert_eq!((v.aux_enabled_18d, v.aux_enabled_160, v.aux_bit_16d), (11, 12, 0x81));
        assert_eq!(v.aux_scale_15c.to_bits(), 0x7fc0_4321);
        assert_eq!(v.fallback_scalar_a912620.to_bits(), 0x8000_0000);
        assert_eq!(v.profile_c16711a, 0xfe);
        assert_eq!(v.colour_scale_main[0].to_bits(), 0x8000_0000);
        assert_eq!(v.colour_scale_worker[0].to_bits(), 0x7fc0_5678);
        assert_eq!(v.zero_colour_fallback_be4cc40[3], 2.);
        assert_eq!(v.packed_world_origin[3], 0xffff_8000);
        assert_eq!(v.main.signed_radius_scale[1][1], 1.);
        assert_eq!(v.worker.signed_radius_scale[1][1], 2.);
        assert_eq!(v.main.classified_radius_scale[0], 3.);
        assert_eq!(v.worker.aux_enable_threshold, 4.);
        Ok(())
    }
}
