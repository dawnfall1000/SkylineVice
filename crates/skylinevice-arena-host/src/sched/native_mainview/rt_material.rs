//! Geometry bits (0xC1C) of the effect flags built by 064D2A90.
use anyhow::{Context, Result};

/// The slice starts at the effect's parameter table, including its header.
pub(super) fn geometry_flags(key: u32, parameters: &[u8]) -> Result<u32> {
    let header = parameters
        .get(..24)
        .context("truncated RT parameter header")?;
    let count = usize::from(header[11]);
    let mut flags = match key {
        282_539_382 => 8,
        k if k == (-1_700_590_211i32) as u32 => 12,
        _ => 0,
    };
    if count == 0 {
        return Ok(flags);
    }

    // The offset is relative to table+8. The u16 offset and u8 count bound
    // both arithmetic operations. Validate all rows before any early return.
    let start = 8 + usize::from(u16::from_le_bytes([header[22], header[23]]));
    let rows = parameters
        .get(start..start + 8 * count)
        .context("truncated RT parameter rows")?;
    let mut special = 0;
    for row in rows.chunks_exact(8) {
        let name = u32::from_le_bytes([row[0], row[1], row[2], row[3]]) & !3;
        // Stock searches the whole table for each special in priority order.
        // Each hit skips the key and modifier path regardless of row order.
        match name {
            0x15ca_2d70 => return Ok(4),
            0xbbcf_d2a8 => special = 0x10,
            0x949a_5744 if special == 0 => special = 0x14,
            0xb72d_9558 => flags |= 0x400,
            0x636d_d170 => flags |= 0x800,
            _ => (),
        }
    }
    Ok(if special != 0 { special } else { flags })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(names: &[u32]) -> Vec<u8> {
        let mut bytes = vec![0; 32];
        bytes[11] = names.len() as u8;
        bytes[22..24].copy_from_slice(&24u16.to_le_bytes());
        for name in names {
            bytes.extend_from_slice(&name.to_le_bytes());
            bytes.extend_from_slice(&0x15ca_2d70u32.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn special_priority_ignores_row_order_key_and_modifiers() -> Result<()> {
        let key = 282_539_382;
        let mut names = vec![0xb72d_9559, 0x949a_5747, 0x636d_d170];
        assert_eq!(geometry_flags(key, &table(&names))?, 0x14);
        names.push(0xbbcf_d2aa);
        assert_eq!(geometry_flags(key, &table(&names))?, 0x10);
        names.reverse();
        assert_eq!(geometry_flags(key, &table(&names))?, 0x10);
        names.push(0x15ca_2d73);
        assert_eq!(geometry_flags(key, &table(&names))?, 4);
        Ok(())
    }

    #[test]
    fn modifiers_accumulate_only_on_the_key_path() -> Result<()> {
        assert_eq!(geometry_flags(0, &table(&[]))?, 0);
        assert_eq!(geometry_flags(282_539_382, &table(&[]))?, 8);
        let key = (-1_700_590_211i32) as u32;
        assert_eq!(geometry_flags(key, &table(&[0x636d_d173]))?, 0x80c);
        let rows = table(&[0xb72d_9558, 0x636d_d171, 0xb72d_955a]);
        assert_eq!(geometry_flags(key, &rows)?, 0xc0c);
        assert_eq!(geometry_flags(0, &rows)?, 0xc00);
        Ok(())
    }

    #[test]
    fn truncation_is_rejected_even_after_a_priority_hit() {
        let rows = table(&[0x15ca_2d70, 0]);
        for end in 0..rows.len() {
            assert!(geometry_flags(0, &rows[..end]).is_err());
        }
    }
}
