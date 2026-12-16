//! Scene 26 optical pass gate, constants and dispatch at 036A13C5..036A1575.
use super::{water_inputs, water_ocean_resources, water_patch_record};
use crate::{
    native_geometry::title_mem::{TitleMemory, guest_tls},
    startup_deferred_tiled_vk::Resource,
    startup_reader_chokes::Lease,
};
use anyhow::{Context, Result, bail, ensure};

const FRAME_BLOCK: u32 = 0xB78C_557C;
const HEIGHTMAP: u32 = 0xADED_FF3F;

/// CS137..154 USER[2]+6C0h inherits the same ADEDFF3F row as CS289.
pub(crate) fn reveal_heightmap(m: &dyn TitleMemory, tls: usize, slot: u16) -> Result<Vec<u8>> {
    let id = m.u16_at(m.global(0x0BF6_9600))?;
    ensure!(
        slot != 0 && id >> 2 == slot,
        "reveal F{slot} mismatched {HEIGHTMAP:08X} semantic ID {id:#x}"
    );
    Ok(heightmap_bytes(m, tls, slot, None)?.to_vec())
}

fn heightmap_bytes(
    m: &dyn TitleMemory,
    tls: usize,
    slot: u16,
    expected: Option<usize>,
) -> Result<[u8; 48]> {
    let row = water_inputs::rotating_shell(m, tls, 0x0BF6_9608)?;
    ensure!(row != 0, "missing heightmap F{slot} row");
    if let Some(record) = expected {
        ensure!(
            record == row,
            "CS289 stale F{slot} row {record:#x}, expected {row:#x}"
        );
    }
    water_patch_record::address_prefix::<48>(m, row)
}

pub(super) fn inherited(
    m: &dyn TitleMemory,
    hash: u32,
    slot: u16,
    record: usize,
) -> Result<(Resource, Lease)> {
    snapshot(
        m,
        hash,
        slot,
        record,
        guest_tls(),
        water_ocean_resources::constants,
    )
}

pub(super) fn snapshot<T>(
    m: &dyn TitleMemory,
    hash: u32,
    slot: u16,
    record: usize,
    tls: Option<usize>,
    upload: impl FnOnce(&[u8]) -> Result<T>,
) -> Result<T> {
    let semantic = match hash {
        FRAME_BLOCK => 0x0BE4_542E,
        HEIGHTMAP => 0x0BF6_9600,
        _ => bail!("CS289 unknown inherited F{slot} semantic {hash:08X}"),
    };
    let id = m.u16_at(m.global(semantic))?;
    ensure!(
        id != 0 && id >> 2 == slot,
        "CS289 F{slot} mismatched {hash:08X} semantic ID {id:#x}"
    );
    if hash == FRAME_BLOCK {
        // F12 is the CPU block itself. CS289 reads +AB8h.
        let cell = m.global(0x0BE3_CE20);
        ensure!(
            record == cell,
            "CS289 stale F{slot} block {record:#x}, expected {cell:#x}"
        );
        let mut bytes = [0; 0xb20];
        m.read_gpu_input(cell, &mut bytes)?;
        upload(&bytes)
    } else {
        // F14 is a rotating record. CS289 +43Ch reads the first 32 bytes
        // of the 48-byte heightmap row addressed by the selected record.
        let tls = tls.context("CS289 missing worker TLS")?;
        upload(&heightmap_bytes(m, tls, slot, Some(record))?)
    }
}

pub(super) fn enabled(m: &dyn TitleMemory) -> Result<bool> {
    Ok(m.u8_at(m.global(0x0BF5_F4DC))? == 1 && m.u8_at(m.global(0x0BF5_F4DE))? & 1 != 0)
}

pub(super) fn pack(m: &dyn TitleMemory) -> Result<([u8; 128], [u32; 3])> {
    let wrapper = m.global_ptr(0x0BF6_3DB8)?;
    ensure!(
        wrapper != 0 && wrapper.checked_add(0x12).is_some(),
        "invalid optical wrapper {wrapper:#x}"
    );
    let root = m.u64_at(wrapper + 8)? as usize;
    ensure!(
        root != 0 && root.checked_add(0x3b).is_some(),
        "invalid optical backing {root:#x}"
    );
    let mip = (m.u8_at(wrapper + 0x12)? >> 1) & 15;
    let width = u32::from(m.u16_at(root + 0x38)?) >> mip;
    let height = u32::from(m.u16_at(root + 0x3a)?) >> mip;
    // 036A16BC and 036A16BF halve the mip dimensions before the
    // +7 and >>3 sequence. The reciprocals still use the full mip.
    let groups = [(width >> 1).div_ceil(8), (height >> 1).div_ceil(8), 1];

    let index = m.u32_at(m.global(0x0E6B_6FEC))? as i32;
    let camera = m
        .global(0x0DCC_8350)
        .checked_add_signed(index as isize * 0x730)
        .filter(|&p| p != 0 && p.checked_add(0x714).is_some())
        .context("optical camera address")?;
    let a = m.f32_at(camera + 0x6d0)?;
    let b = m.f32_at(camera + 0x6d4)?;
    let (x0, x1) = if m.u8_at(camera + 0x714)? == 1 {
        let scale = b / (b - a);
        (scale * -a, -scale)
    } else {
        (a, b - a)
    };

    // 036A1557 broadcasts [09C7B1B0] to xmm1. The two globals are xmm0,
    // the denominator of vdivps xmm0,xmm1,xmm0 at 036A1571.
    let numerator = f32::from_bits(0x409a_818c);
    let mut bytes = [0; 128];
    for (word, value) in [
        (0, (width.max(1) as f32).recip()),
        (1, (height.max(1) as f32).recip()),
        (2, x0),
        (3, x1),
        (4, numerator / m.f32_at(m.global(0x0D79_C06C))?),
        (5, numerator / m.f32_at(m.global(0x0D79_C070))?),
        (10, 1.0),
        (11, 1.0),
    ] {
        bytes[word * 4..word * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    Ok((bytes, groups))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const WRAPPER: usize = 0x20000;
    const ROOT: usize = 0x30000;

    #[test]
    fn inherited_frame_block_keeps_the_shader_offset() -> Result<()> {
        let mut m = FakeMemory::default();
        let block = m.g(0x0BE3_CE20);
        m.write(m.g(0x0BE4_542E), &(12u16 << 2).to_le_bytes())?;
        m.put_u32(block + 0xab8, 0x1234_5678)?;
        snapshot(&m, FRAME_BLOCK, 12, block, None, |bytes| {
            assert_eq!(bytes.len(), 0xb20);
            assert_eq!(&bytes[0xab8..0xabc], &0x1234_5678u32.to_le_bytes());
            Ok(())
        })?;
        for (hash, slot, record) in [
            (FRAME_BLOCK, 11, block),
            (FRAME_BLOCK, 12, block + 8),
            (0, 12, block),
        ] {
            assert!(snapshot(&m, hash, slot, record, None, |_| Ok(())).is_err());
        }
        Ok(())
    }

    #[test]
    fn inherited_heightmap_follows_the_current_ticket_and_record_backing() -> Result<()> {
        let mut m = FakeMemory::default();
        let tls = Some(0x50000);
        m.write(m.g(0x0BF6_9600), &(14u16 << 2).to_le_bytes())?;
        m.put_u64(m.g(0x0BF6_9608), WRAPPER as u64)?;
        m.put_u64(WRAPPER, ROOT as u64)?;
        m.put_u64(WRAPPER + 8, 0x60000)?;
        m.put_u64(ROOT + 0x18, 0x40000)?;
        m.write(0x40000, &[0x5a; 48])?;
        snapshot(&m, HEIGHTMAP, 14, ROOT, tls, |bytes| {
            assert_eq!(bytes, &[0x5a; 48]);
            Ok(())
        })?;
        assert!(snapshot(&m, HEIGHTMAP, 14, ROOT, None, |_| Ok(())).is_err());
        assert!(snapshot(&m, HEIGHTMAP, 12, ROOT, tls, |_| Ok(())).is_err());
        m.put_u32(m.g(0x0E7C_53BC), 1)?;
        assert!(snapshot(&m, HEIGHTMAP, 14, ROOT, tls, |_| Ok(())).is_err());
        Ok(())
    }

    #[test]
    fn reveal_heightmap_checks_slot_and_reads_all_bytes_of_selected_row() -> Result<()> {
        let mut m = FakeMemory::default();
        let tls = 0x50000;
        m.write(m.g(0x0BF6_9600), &((14u16 << 2) | 3).to_le_bytes())?;
        m.put_u64(m.g(0x0BF6_9608), WRAPPER as u64)?;
        m.put_u64(WRAPPER + 8, ROOT as u64)?;
        m.put_u64(ROOT + 0x18, 0x40000)?;
        let bytes = std::array::from_fn::<_, 48, _>(|i| i as u8);
        m.write(0x40000, &bytes)?;
        assert!(reveal_heightmap(&m, tls, 14).is_err());
        m.put_u32(m.g(0x0E7C_53BC), 1)?;
        assert_eq!(reveal_heightmap(&m, tls, 14)?, bytes);
        assert!(reveal_heightmap(&m, tls, 15).is_err());
        m.write(m.g(0x0BF6_9600), &3u16.to_le_bytes())?;
        assert!(reveal_heightmap(&m, tls, 0).is_err());
        Ok(())
    }

    fn fixture() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0BF6_3DB8), WRAPPER as u64)?;
        m.put_u64(WRAPPER + 8, ROOT as u64)?;
        m.put_u8(WRAPPER + 0x12, 0xe3)?; // mip 1 with unrelated bits set
        m.write(ROOT + 0x38, &35u16.to_le_bytes())?;
        m.write(ROOT + 0x3a, &33u16.to_le_bytes())?;
        m.put_u32(m.g(0x0E6B_6FEC), (-1i32) as u32)?;
        let camera = m.g(0x0DCC_8350) - 0x730;
        m.put_f32(camera + 0x6d0, 2.0)?;
        m.put_f32(camera + 0x6d4, 10.0)?;
        m.put_u8(camera + 0x714, 1)?;
        m.put_f32(m.g(0x0D79_C06C), 2.0)?;
        m.put_f32(m.g(0x0D79_C070), 8.0)?;
        Ok(m)
    }

    #[test]
    fn gate_requires_exact_mode_and_low_flag_bit() -> Result<()> {
        let mut m = FakeMemory::default();
        for (mode, flags, expected) in [
            (0, 1, false),
            (3, 1, false),
            (1, 0xfe, false),
            (1, 0x81, true),
        ] {
            m.put_u8(m.g(0x0BF5_F4DC), mode)?;
            m.put_u8(m.g(0x0BF5_F4DE), flags)?;
            assert_eq!(enabled(&m)?, expected);
        }
        Ok(())
    }

    #[test]
    fn perspective_halves_before_rounding_and_divides_by_each_global() -> Result<()> {
        let (bytes, groups) = pack(&fixture()?)?;
        assert_eq!(groups, [1, 1, 1]);
        let mut expected = [0.0f32; 32];
        expected[..6].copy_from_slice(&[
            1.0 / 17.0,
            1.0 / 16.0,
            -2.5,
            -1.25,
            4.828_314 / 2.0,
            4.828_314 / 8.0,
        ]);
        expected[10..12].fill(1.0);
        for (raw, value) in bytes.chunks_exact(4).zip(expected) {
            assert_eq!(raw, value.to_le_bytes());
        }
        Ok(())
    }

    #[test]
    fn city90_dispatch_matches_the_mask_and_keeps_source_reciprocals() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(WRAPPER + 0x12, 0)?;
        m.write(ROOT + 0x38, &2560u16.to_le_bytes())?;
        m.write(ROOT + 0x3a, &1440u16.to_le_bytes())?;
        let (bytes, groups) = pack(&m)?;
        assert_eq!(groups, [160, 90, 1]);
        assert_eq!(bytes[..4], (1.0f32 / 2560.).to_le_bytes());
        assert_eq!(bytes[4..8], (1.0f32 / 1440.).to_le_bytes());
        Ok(())
    }

    #[test]
    fn linear_depth_only_clamps_reciprocal_dimensions() -> Result<()> {
        let mut m = fixture()?;
        m.put_u8(m.g(0x0DCC_8350) - 0x730 + 0x714, 2)?;
        m.put_u8(WRAPPER + 0x12, 15 << 1)?;
        let (bytes, groups) = pack(&m)?;
        assert_eq!(groups, [0, 0, 1]);
        for (raw, value) in bytes.chunks_exact(4).zip([1.0f32, 1.0, 2.0, 8.0]) {
            assert_eq!(raw, value.to_le_bytes());
        }
        Ok(())
    }
}
