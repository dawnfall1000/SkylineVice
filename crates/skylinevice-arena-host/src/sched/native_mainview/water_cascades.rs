//! Row 22 at 02349DE2 calls 00930E30 to publish four cascade records.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

const SEMANTICS: [u32; 4] = [0x0C03_69EA, 0x0C03_69EC, 0x0C03_69E8, 0x0C03_69EE];
const PARITY: u32 = 0x0BED_0A50;
const BANK: u32 = 0x0BE8_5980;
const SHARED: u32 = 0x0E3D_1C30;

fn field(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    ensure!(base != 0, "missing cascade source at +{offset:#x}");
    let address = base.checked_add(offset).context("cascade field address")?;
    address.checked_add(7).context("cascade pointer overflow")?;
    Ok(mem.u64_at(address)? as usize)
}

// 00930E41 sign-extends before XOR. Keep the bank and the scalar
// selection together so the mesh reader can use the same source.
struct CascadeSource {
    bank: usize,
    flags: u16,
    shared: usize,
    scalar: usize,
}

fn cascade_source(mem: &dyn TitleMemory) -> Result<CascadeSource> {
    let parity = mem.u32_at(mem.global(PARITY))? as i32;
    let delta = ((parity as isize) ^ 1).checked_mul(0x3360).context("cascade bank offset")?;
    let bank = mem.global(BANK).checked_add_signed(delta).context("cascade bank address")?;
    let shared = mem.global_ptr(SHARED)?;
    let flags = mem.u16_at(bank.checked_add(0x61b0).context("cascade flags")?)?;
    let wrapper = if flags & 3 == 3 { field(mem, bank, 0x61b8)? } else { 0 };
    // Unlike the first two slots, a present wrapper with a null child
    // explicitly clears the scalar binding at 0093141D.
    let scalar = if wrapper == 0 { shared } else { field(mem, wrapper, 8)? };
    Ok(CascadeSource { bank, flags, shared, scalar })
}

pub(super) fn publish(mem: &dyn TitleMemory, tables: &mut BindTables) -> Result<()> {
    let CascadeSource { bank, flags, shared, scalar } = cascade_source(mem)?;
    let default = field(mem, shared, 0x28)?;
    let mut records = [default; 4];
    if flags & 3 == 3 {
        let child = |offset| field(mem, field(mem, bank, offset)?, 8);
        for (i, offset) in [0x6218, 0x61c8].into_iter().enumerate() {
            let texture = child(offset)?;
            if texture != 0 {
                records[i] = field(mem, texture, 0x28)?;
            }
        }
        records[2] = if scalar == 0 { 0 } else { field(mem, scalar, 0x28)? };
        if child(0x6270)? != 0 {
            records[3] = field(mem, bank, 0x6290)?;
        }
    }
    for (semantic, record) in SEMANTICS.into_iter().zip(records) {
        let id = mem.u16_at(mem.global(semantic))?;
        tables.bind(Route::Graphics, SlotClass::C0, id, Bound::record(record))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    fn inputs() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        for (i, semantic) in SEMANTICS.into_iter().enumerate() {
            mem.write(mem.g(semantic), &(((i + 1) as u16) << 2).to_le_bytes())?;
        }
        mem.put_u64(mem.g(SHARED), 0x10000)?;
        mem.put_u64(0x10028, 99)?;
        Ok(mem)
    }

    fn active(mem: &mut FakeMemory, bank: usize) -> Result<()> {
        mem.write(bank + 0x61b0, &0x103u16.to_le_bytes())?;
        for (i, offset) in [0x6218, 0x61c8, 0x61b8, 0x6270].into_iter().enumerate() {
            let wrapper = 0x20000 + i * 0x100;
            mem.put_u64(bank + offset, wrapper as u64)?;
            mem.put_u64(wrapper + 8, (wrapper + 0x40) as u64)?;
            mem.put_u64(wrapper + 0x68, i as u64 + 1)?;
        }
        mem.put_u64(bank + 0x6290, 44)?;
        Ok(())
    }

    fn check(mem: &FakeMemory, tables: &mut BindTables, expected: [usize; 4]) -> Result<()> {
        publish(mem, tables)?;
        for domain in [&tables.gfx, tables.compute.as_ref().unwrap()] {
            for (i, record) in expected.into_iter().enumerate() {
                assert_eq!(domain.get(SlotClass::C0, i + 1).unwrap().word(), record);
            }
        }
        Ok(())
    }

    #[test]
    fn cascade_selection_distinguishes_null_children_from_absent_scalar() -> Result<()> {
        let mut mem = inputs()?;
        let mut tables = BindTables::new(true);
        let bank = mem.g(BANK) + 0x3360;
        for flags in [0, 1, 2, 0xfc] {
            mem.put_u8(bank + 0x61b0, flags)?;
            check(&mem, &mut tables, [99; 4])?;
        }
        active(&mut mem, bank)?;
        check(&mem, &mut tables, [1, 2, 3, 44])?;
        for address in [0x20008, 0x20108, 0x20208, 0x20308] {
            mem.put_u64(address, 0)?;
        }
        check(&mem, &mut tables, [99, 99, 0, 99])?;
        mem.put_u64(bank + 0x61b8, 0)?;
        check(&mem, &mut tables, [99; 4])
    }

    #[test]
    fn cascade_signed_bank_and_aliased_semantics_follow_title_order() -> Result<()> {
        let mut mem = inputs()?;
        let mut tables = BindTables::new(true);
        let bank = mem.g(BANK) - 2 * 0x3360;
        active(&mut mem, bank)?;
        mem.put_u32(mem.g(PARITY), u32::MAX)?;
        check(&mem, &mut tables, [1, 2, 3, 44])?;
        mem.write(mem.g(SEMANTICS[1]), &4u16.to_le_bytes())?;
        mem.write(mem.g(SEMANTICS[3]), &12u16.to_le_bytes())?;
        check(&mem, &mut tables, [2, 2, 44, 44])?;
        mem.put_u64(bank + 0x6290, 0)?;
        check(&mem, &mut tables, [2, 2, 0, 44])
    }
}
