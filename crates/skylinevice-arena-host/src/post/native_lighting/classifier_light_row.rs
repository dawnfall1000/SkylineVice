//! CS124 USER2+0xD0, semantic 8B4F7D5F. 02522950 creates two grids.
//! 009293E0 selects one by index. The current graphics publication records
//! that decision even when a later bind supersedes row 22.
use super::title::{Addr, TitleRead};
use crate::{
    startup_prim_grid_roots,
    startup_reader_chokes::{NativeBinding, resolve_binding},
    startup_reader_draws::BufferSlice,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_prim::bind_tables::{BindTables, Bound, SlotClass};

const SEMANTIC: u32 = 0x0C03_6AB4;
const ROOTS: [u32; 2] = [0x0B5E_8ED0, 0x0B5E_8ED8];

#[derive(Debug, PartialEq, Eq)]
struct Selection {
    word: u16,
    root: usize,
    record: usize,
    stride: u32,
    size: u64,
}

fn select(t: &dyn TitleRead, tables: &BindTables) -> Result<Selection> {
    let mut bytes = [0; 2];
    t.bytes(Addr::Global(SEMANTIC), &mut bytes)?;
    let word = u16::from_le_bytes(bytes);
    ensure!(word != 0, "8B4F7D5F semantic is unpublished");
    let slot = usize::from(word >> 2);
    let Some(Bound::Record(record)) = tables.gfx.get(SlotClass::C0, slot) else {
        bail!("8B4F7D5F A{slot} has no graphics record")
    };
    let record = record.get();
    let mut selected = None;
    for cell in ROOTS {
        let root = t.u64(Addr::Global(cell))?;
        if root == 0 {
            continue;
        }
        root.checked_add(0x2f)
            .context("classifier grid address overflow")?;
        if t.u64(Addr::Ptr(root + 0x28))? == record as u64 {
            ensure!(
                selected.is_none(),
                "8B4F7D5F A{slot} ambiguous record {record:#x}"
            );
            selected = Some(root);
        }
    }
    let root = selected.with_context(|| format!("8B4F7D5F A{slot} stale record {record:#x}"))?;
    let count = t.u32(Addr::Ptr(root + 8))?;
    t.bytes(Addr::Ptr(root + 0xc), &mut bytes)?;
    let stride = u32::from(u16::from_le_bytes(bytes) & 0xfff);
    ensure!(count != 0 && stride != 0, "empty classifier grid {root:#x}");
    Ok(Selection {
        word,
        root: usize::try_from(root)?,
        record,
        stride,
        size: u64::from(count) * u64::from(stride),
    })
}

pub(super) fn resolve(
    t: &dyn TitleRead,
    image: usize,
    tables: &BindTables,
) -> Result<(u16, BufferSlice, u32)> {
    let row = select(t, tables)?;
    let binding = resolve_binding(image, row.record)?
        .with_context(|| format!("missing 8B4F7D5F native binding {row:?}"))?;
    let NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset,
        element_stride,
        lease,
        ..
    } = binding
    else {
        bail!("8B4F7D5F expected a structured buffer {row:?}")
    };
    let root = startup_prim_grid_roots::resolve_root(image, row.root)
        .with_context(|| format!("missing 8B4F7D5F grid owner {row:?}"))?;
    ensure!(
        buffer != vk::Buffer::null()
            && buffer == root.buffer
            && offset == root.base
            && range == root.size
            && range == row.size
            && offset.checked_add(range).is_some()
            && shader_offset == 0
            && element_stride == Some(row.stride),
        "8B4F7D5F {row:?} binding {buffer:?} {offset}+{range} bias {shader_offset} stride {element_stride:?} differs from grid {:?} {}+{}",
        root.buffer,
        root.base,
        root.size
    );
    Ok((
        row.word,
        BufferSlice {
            buffer,
            offset,
            range,
            lease,
        },
        row.stride,
    ))
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;

    fn fixture() -> (FakeTitle, BindTables) {
        let mut t = FakeTitle::default();
        for (cell, root, record) in [
            (0x0B5E_8ED0, 0x20000, 0x40000),
            (0x0B5E_8ED8, 0x30000, 0x50000),
        ] {
            t.put_u64(Addr::Global(cell), root);
            t.put_u64(Addr::Ptr(root + 0x28), record);
            t.put_u32(Addr::Ptr(root + 8), 0x180);
            t.put(Addr::Ptr(root + 0xc), &0xf010u16.to_le_bytes());
        }
        (t, BindTables::new(true))
    }

    #[test]
    fn follows_the_current_graphics_slot_and_second_grid() -> Result<()> {
        let (mut t, mut tables) = fixture();
        let word = (178u16 << 2) | 1;
        t.put(Addr::Global(SEMANTIC), &word.to_le_bytes());
        assert!(select(&t, &tables).is_err());
        tables
            .gfx
            .bind(SlotClass::C0, word, Bound::record(0x40000))?;
        assert_eq!(
            select(&t, &tables)?,
            Selection {
                word,
                root: 0x20000,
                record: 0x40000,
                stride: 16,
                size: 0x1800
            }
        );
        tables
            .gfx
            .bind(SlotClass::C0, word, Bound::record(0x50000))?;
        assert_eq!(select(&t, &tables)?.root, 0x30000);
        let changed = (117u16 << 2) | 3;
        t.put(Addr::Global(SEMANTIC), &changed.to_le_bytes());
        assert!(select(&t, &tables).is_err());
        tables
            .gfx
            .bind(SlotClass::C0, changed, Bound::record(0x50000))?;
        let row = select(&t, &tables)?;
        assert_eq!((row.word, row.root), (changed, 0x30000));
        Ok(())
    }

    #[test]
    fn rejects_stale_and_ambiguous_grid_publications() -> Result<()> {
        let (mut t, mut tables) = fixture();
        let word = 178u16 << 2;
        tables
            .gfx
            .bind(SlotClass::C0, word, Bound::record(0x40000))?;
        assert!(select(&t, &tables).is_err());
        t.put(Addr::Global(SEMANTIC), &word.to_le_bytes());
        t.put_u64(Addr::Ptr(0x20028), 0x40008);
        assert!(select(&t, &tables).is_err());
        t.put_u64(Addr::Ptr(0x20028), 0x40000);
        t.put_u64(Addr::Ptr(0x30028), 0x40000);
        assert!(select(&t, &tables).is_err());
        t.put_u64(Addr::Global(ROOTS[1]), 0);
        assert_eq!(select(&t, &tables)?.root, 0x20000);
        t.put_u32(Addr::Ptr(0x20008), 0);
        assert!(select(&t, &tables).is_err());
        Ok(())
    }
}
