//! Read the engine's current ripple rows before the material owner resolves T32.
//! Both snapshots retain the engine bytes. Only the current half of the 90h
//! records participates in the PS6064 loop at PC148/150/19C.
use super::model_material::ripple_lane;
use crate::native_geometry::title_mem::{TitleMemory, tls};
use anyhow::{Context, Result, ensure};
use sv_core::startup_title_memory::read_title_memory;

const CONSTANTS: u32 = 0x0D06_8620;
const RECORDS: u32 = 0x0D06_8628;
const IDS: u32 = 0x0D06_8658;
const SERIAL: u32 = 0x0E7C_53BC;
const WORKER_SERIAL: u32 = 0x0E7C_53C8;
const SOURCE_COUNT: u32 = 0x0D03_D98C;
const SOURCES: u32 = 0x0D03_D990;
const FALLBACK: u32 = 0x0E76_9EF0;
const CONSTANT_STRIDE: usize = 0x2a8;
const RECORD_STRIDE: usize = 0x90;

pub(super) struct Snapshot {
    pub constants: Vec<u8>,
    pub records: Vec<u8>,
    pub textures: Vec<usize>,
}

fn address(base: usize, offset: usize, bytes: usize) -> Result<usize> {
    ensure!(base != 0, "missing ripple source at +{offset:#x}");
    let at = base.checked_add(offset).context("ripple address overflow")?;
    at.checked_add(bytes).context("ripple range overflow")?;
    Ok(at)
}

struct Reader<R>(R);

impl<R: Fn(usize, &mut [u8]) -> Result<()>> Reader<R> {
    fn field<const N: usize>(&self, base: usize, offset: usize) -> Result<[u8; N]> {
        let mut bytes = [0; N];
        (self.0)(address(base, offset, N)?, &mut bytes)?;
        Ok(bytes)
    }

    fn ptr(&self, base: usize, offset: usize) -> Result<usize> {
        Ok(usize::try_from(u64::from_le_bytes(self.field(base, offset)?))?)
    }

    fn word(&self, base: usize, offset: usize) -> Result<u32> {
        Ok(u32::from_le_bytes(self.field(base, offset)?))
    }

    // 00938B10 selects the shell child. 0133E672/681..6BE uses the child
    // element count, low 12 stride bits and CPU mapping, independent of +28.
    fn rows(&self, root: usize, serial: u32, stride: usize) -> Result<(usize, usize)> {
        let shell = self.ptr(root, 0)?;
        let mode = self.word(shell, 0x18)?;
        let stamp = if mode & 1 != 0 {
            u64::from_le_bytes(self.field(shell, 0x20)?)
        } else {
            0
        };
        let lane = ripple_lane(mode, stamp, serial);
        let child = self.ptr(shell, lane * 8)?;
        let count = self.word(child, 8)? as usize;
        let actual = self.word(child, 0xc)? as usize & 0xfff;
        ensure!(actual == stride, "ripple child {child:#x} stride {actual:#x}, expected {stride:#x}");
        let data = self.ptr(child, 0x18)?;
        Ok((data, count))
    }

    fn copy(&self, data: usize, bytes: usize) -> Result<Vec<u8>> {
        let at = address(data, 0, bytes)?;
        let mut out = Vec::new();
        out.try_reserve_exact(bytes)?;
        out.resize(bytes, 0);
        (self.0)(at, &mut out)?;
        Ok(out)
    }

    fn capture(&self, mem: &dyn TitleMemory, tls: usize, slots: [u16; 2]) -> Result<Snapshot> {
        for (i, slot) in slots.into_iter().enumerate() {
            let id = u16::from_le_bytes(self.field(mem.global(IDS), i * 2)?);
            ensure!(id != 0 && id >> 2 == slot, "ripple semantic {i} id={id:#x} requested A{slot}");
        }
        let flags = tls.checked_sub(tls::THREAD_FLAGS).context("missing ripple TLS")?;
        let [flags] = self.field(flags, 0)?;
        let serial = if flags & 6 == 0 { mem.global(SERIAL) } else { self.ptr(mem.global(WORKER_SERIAL), 0)? };
        let serial = self.word(serial, 0)?;

        // 029A3359 allocates two copies. 081FC104/180 writes the selected
        // records and constants, starting with the current source count.
        let (params, elements) = self.rows(mem.global(CONSTANTS), serial, CONSTANT_STRIDE)?;
        ensure!(elements == 2, "ripple constants have {elements} elements");
        let constants = self.copy(params, 2 * CONSTANT_STRIDE)?;
        let count = u32::from_le_bytes(constants[..4].try_into()?) as usize;
        let (data, capacity) = self.rows(mem.global(RECORDS), serial, RECORD_STRIDE)?;
        let sources = self.word(mem.global(SOURCE_COUNT), 0)? as usize;
        ensure!(
            capacity >= 2 && capacity % 2 == 0 && count <= capacity / 2 && count <= sources,
            "ripple current={count} records={capacity} sources={sources}"
        );
        // The zero-count loop reads no records. Vulkan still needs a
        // nonempty descriptor, so retain the first real row of this lane.
        let bytes = count.max(1).checked_mul(RECORD_STRIDE).context("ripple record span overflow")?;
        let records = self.copy(data, bytes)?;
        let mut textures = Vec::new();
        if count != 0 {
            let table = self.ptr(mem.global(SOURCES), 0)?;
            address(table, 0, count.checked_mul(8).context("ripple source table overflow")?)?;
            textures.try_reserve_exact(count)?;
            for i in 0..count {
                // 081FC5CD selects a texture owner before encoding its T32 ID.
                let source = self.ptr(table, i * 8)?;
                let texture = self.ptr(source, 0xd0)?;
                let texture = if texture == 0 { self.ptr(mem.global(FALLBACK), 0)? } else { texture };
                ensure!(texture != 0, "ripple source {i} has no texture or fallback");
                textures.push(texture);
            }
        }
        Ok(Snapshot { constants, records, textures })
    }
}

pub(super) fn acquire(mem: &dyn TitleMemory, tls: usize, slots: [u16; 2]) -> Result<Snapshot> {
    Reader(|at: usize, bytes: &mut [u8]| read_title_memory(at as *const u8, bytes))
        .capture(mem, tls, slots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x30000;
    const SLOTS: [u16; 2] = [2, 227];

    fn capture(mem: &FakeMemory) -> Result<Snapshot> {
        Reader(|at: usize, bytes: &mut [u8]| mem.read(at, bytes)).capture(mem, TLS, SLOTS)
    }

    fn fixture() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u32(mem.g(IDS), (2 << 2 | 3) | ((227 << 2 | 1) << 16))?;
        mem.put_u32(mem.g(SERIAL), 3)?;
        for (root, shell, child, count, stride, data) in [
            (CONSTANTS, 0x40000, 0x50000, 2, 0x2a8, 0x60000),
            (RECORDS, 0x41000, 0x51000, 4, 0x90, 0x61000),
        ] {
            mem.put_u64(mem.g(root), shell as u64)?;
            mem.put_u64(shell, child as u64)?;
            mem.put_u32(shell + 0x18, 2)?;
            mem.put_u32(child + 8, count)?;
            mem.put_u32(child + 0xc, 0xdead_0000 | stride)?;
            mem.put_u64(child + 0x18, data)?;
            mem.put_u64(child + 0x28, (child + 0x40) as u64)?;
        }
        mem.put_u32(0x60000, 2)?;
        mem.put_u8(0x6054f, 0xa5)?;
        mem.put_u8(0x6111f, 0x44)?;
        mem.put_u8(0x61120, 0xee)?;
        mem.put_u32(mem.g(SOURCE_COUNT), 2)?;
        mem.put_u64(mem.g(SOURCES), 0x70000)?;
        mem.put_u64(0x70000, 0x80000)?;
        mem.put_u64(0x70008, 0x81000)?;
        mem.put_u64(0x800d0, 0x90000)?;
        mem.put_u64(mem.g(FALLBACK), 0x91000)?;
        Ok(mem)
    }

    #[test]
    fn current_rows_keep_both_constant_elements_and_engine_texture_order() -> Result<()> {
        let mem = fixture()?;
        let before = mem.bytes.clone();
        let held = capture(&mem)?;
        assert_eq!(held.constants.len(), 0x550);
        assert_eq!(held.constants[0x54f], 0xa5);
        assert_eq!(held.records.len(), 0x120);
        assert_eq!(held.records[0x11f], 0x44);
        assert_eq!(held.textures, [0x90000, 0x91000]);
        assert_eq!(mem.bytes, before);
        Ok(())
    }

    #[test]
    fn zero_count_keeps_real_storage_without_reading_texture_pointers() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u32(0x60000, 0)?;
        mem.put_u8(0x6108f, 0x73)?;
        mem.put_u64(mem.g(SOURCES), 0)?;
        let held = capture(&mem)?;
        assert_eq!(&held.constants[..4], &[0; 4]);
        assert_eq!(held.records.len(), RECORD_STRIDE);
        assert_eq!(held.records[0x8f], 0x73);
        assert!(held.textures.is_empty());
        mem.put_u32(0x51008, 0)?;
        assert!(capture(&mem).is_err());
        Ok(())
    }

    #[test]
    fn secondary_serial_and_independent_stamped_shells_select_current_children() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u8(TLS - tls::THREAD_FLAGS, 4)?;
        mem.put_u64(mem.g(WORKER_SERIAL), 0x32000)?;
        mem.put_u32(0x32000, 5)?;
        // Mode 2 chooses serial % 3. Mode 3 with a future stamp chooses
        // the predecessor of the stamped lane.
        mem.put_u64(0x40000, 0)?;
        mem.put_u64(0x40010, 0x50000)?;
        mem.put_u32(0x41018, 3)?;
        mem.put_u64(0x41020, (6u64 << 32) | 2)?;
        mem.put_u64(0x41000, 0)?;
        mem.put_u64(0x41008, 0x51000)?;
        assert_eq!(capture(&mem)?.textures.len(), 2);
        mem.put_u32(0x32000, 8)?;
        assert!(capture(&mem).is_err());
        Ok(())
    }

    #[test]
    fn rejects_stale_slot_counts_and_malformed_backings() -> Result<()> {
        let initial = fixture()?;
        for (at, value) in [
            (initial.g(IDS), 0),
            (initial.g(SOURCE_COUNT), 1),
            (0x60000, 3),
            (0x50008, 1),
            (0x51008, 2),
            (0x5000c, 0x90),
            (0x5100c, 0x2a8),
        ] {
            let mut mem = fixture()?;
            mem.put_u32(at, value)?;
            assert!(capture(&mem).is_err(), "accepted {at:#x} = {value:#x}");
        }
        let mut mem = fixture()?;
        mem.put_u64(0x51018, u64::MAX - 0x90)?;
        assert!(capture(&mem).is_err());
        let mut mem = fixture()?;
        mem.put_u64(mem.g(FALLBACK), 0)?;
        assert!(capture(&mem).is_err());
        Ok(())
    }
}
