//! PS5197/5198 read seventeen T32 IDs at USER[11]+0..40h. Only word 6
//! feeds the array samples (5197 3E4C/3E7C/4354, 5198 3E10/3E38/42EC).
use anyhow::{Context, Result, ensure};
use ash::vk::ImageViewType;

const WORDS: usize = 17;
const ARRAY_WORD: usize = 6;

/// 0091E900..0091E946 publishes the current item to the context's F slot.
/// 0149EDAE..0149EE15 supplies 28 bytes using two overlapping XMM copies.
pub(super) fn item(
    mem: &dyn crate::native_geometry::title_mem::TitleMemory,
    ctx: usize,
    slot: u16,
) -> Result<[u8; 28]> {
    let semantic = mem.u16_at(mem.global(0x0C36_C2A8))?;
    ensure!(semantic != 0 && semantic >> 2 == slot,
        "four-layer item semantic {semantic:#x} does not select F{slot}");
    ensure!(ctx != 0, "missing four-layer item context");
    let entry = ctx.checked_add(0x5540 + 8 * usize::from(slot)).context("four-layer slot overflow")?;
    let record = ctx.checked_add(0x73c0 + 64 * usize::from(slot)).context("four-layer record overflow")?;
    record.checked_add(0x1f).context("four-layer record pointer overflow")?;
    ensure!(mem.u64_at(entry)? == record as u64, "four-layer F{slot} record changed");
    let source = mem.global_ptr(0x0C36_F598)?;
    ensure!(source != 0 && mem.u64_at(record + 0x18)? == source as u64,
        "four-layer F{slot} item publication missing or stale");
    let mut snapshot = [0; 28];
    source.checked_add(snapshot.len() - 1).context("four-layer item overflow")?;
    mem.read_gpu_input(source, &mut snapshot)?;
    Ok(snapshot)
}

/// Prepare private material, item and page uploads with one shared pair of
/// dense banks. The caller supplies the successfully published native views.
pub(super) fn prepare<T>(
    raw: &[u8],
    mut item: [u8; 28],
    mut pages: [Vec<u8>; 2],
    bc: [T; 3],
    material: impl FnMut(usize, u32, ImageViewType) -> Result<T>,
    mut terrain: impl FnMut(u32, ImageViewType) -> Result<T>,
) -> Result<(Vec<u8>, [u8; 28], [Vec<u8>; 2], [Vec<T>; 2])> {
    let (mut record, mut banks) = remap(raw, material)?;
    // Out-of-range tile reads select stock flat T32[0]. The array bank
    // remains independent, with the material's word 6 still at index zero.
    banks[0].insert(0, terrain(0, ImageViewType::TYPE_2D).context("four-layer flat T32[0]")?);
    for (i, word) in record[..4 * WORDS].chunks_exact_mut(4).enumerate() {
        if i != ARRAY_WORD {
            let index = u32::from_le_bytes(word[..].try_into()?);
            word.copy_from_slice(&(index + 1).to_le_bytes());
        }
    }
    for (word, view) in item[..12].chunks_exact_mut(4).zip(bc) {
        word.copy_from_slice(&u32::try_from(banks[0].len())?.to_le_bytes());
        banks[0].push(view);
    }
    // Dedicated one-element UINT indirection and feedback banks.
    item[12..20].fill(0);
    let [constants, rows] = &mut pages;
    super::four_layer_terrain::append(constants, rows, &mut banks, terrain)?;
    // 0643E375 sets only this byte after successful publication.
    item[0x18] = 1;
    Ok((record, item, pages, banks))
}

pub(super) fn remap<T>(
    raw: &[u8],
    mut resolve: impl FnMut(usize, u32, ImageViewType) -> Result<T>,
) -> Result<(Vec<u8>, [Vec<T>; 2])> {
    ensure!(raw.len() >= 4 * WORDS, "short four-layer material");
    ensure!(raw.len() % 4 == 0, "misaligned four-layer material");
    let mut record = raw.to_vec();
    let mut banks = [Vec::with_capacity(WORDS - 1), Vec::with_capacity(1)];
    for (i, word) in record[..4 * WORDS].chunks_exact_mut(4).enumerate() {
        let id = u32::from_le_bytes(word[..].try_into()?);
        let (bank, ty) = if i == ARRAY_WORD {
            (1, ImageViewType::TYPE_2D_ARRAY)
        } else {
            (0, ImageViewType::TYPE_2D)
        };
        let view = resolve(i, id, ty)
            .with_context(|| format!("four-layer dword {i} T32 {id:#x} {ty:?}"))?;
        word.copy_from_slice(&(banks[bank].len() as u32).to_le_bytes());
        banks[bank].push(view);
    }
    Ok((record, banks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::{FakeMemory, TitleMemory};

    #[test]
    fn four_layer_item_requires_the_current_f161_publication() -> Result<()> {
        let mut mem = FakeMemory::default();
        let ctx = 0x10000usize;
        let entry = ctx + 0x5540 + 8 * 161;
        let record = ctx + 0x73c0 + 64 * 161;
        let ptr = 0x30000usize;
        let expected: [u8; 28] = std::array::from_fn(|i| i as u8);
        mem.write(mem.g(0x0C36_C2A8), &((161u16 << 2) | 3).to_le_bytes())?;
        mem.put_u64(entry, record as u64)?;
        mem.put_u64(record + 0x18, ptr as u64)?;
        mem.put_u64(mem.g(0x0C36_F598), ptr as u64)?;
        mem.write(ptr, &expected)?;
        let bytes = item(&mem, ctx, 161)?;
        mem.write(ptr, &[0; 28])?;
        assert_eq!(bytes, expected);
        assert!(item(&mem, ctx, 160).is_err());
        assert!(item(&mem, usize::MAX, 161).is_err());
        mem.put_u64(entry, record as u64 + 64)?;
        assert!(item(&mem, ctx, 161).is_err());
        mem.put_u64(entry, record as u64)?;
        mem.put_u64(mem.g(0x0C36_F598), ptr as u64 + 4)?;
        assert!(item(&mem, ctx, 161).is_err());
        mem.put_u64(mem.g(0x0C36_F598), 0)?;
        mem.put_u64(record + 0x18, 0)?;
        assert!(item(&mem, ctx, 161).is_err());
        Ok(())
    }

    #[test]
    fn four_layer_prepare_keeps_stock_zero_and_shares_dense_banks_with_pages() -> Result<()> {
        let raw = [0xaa; 72];
        let mut pages = [vec![0; 0x174], vec![0; 0x80]];
        pages[0][0x144..0x148].copy_from_slice(&42u32.to_le_bytes());
        pages[0][0x164..0x168].copy_from_slice(&43u32.to_le_bytes());
        pages[1][0x78..0x7c].copy_from_slice(&42u32.to_le_bytes());
        let mut calls = Vec::new();
        let (record, item, [constants, rows], [flat, arrays]) = prepare(
            &raw, [0xab; 28], pages, [21, 22, 23],
            |i, _, _| Ok(i as u32 + 100),
            |id, ty| { calls.push((id, ty)); Ok(id) },
        )?;
        let word = |bytes: &[u8], at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert_eq!(calls, [(0, ImageViewType::TYPE_2D), (42, ImageViewType::TYPE_2D),
            (43, ImageViewType::TYPE_2D_ARRAY)]);
        assert_eq!(flat[0], 0);
        for i in 0..17 {
            let bank = if i == 6 { &arrays } else { &flat };
            assert_eq!(bank[word(&record, i * 4) as usize], i as u32 + 100);
        }
        assert_eq!(&record[68..], &raw[68..]);
        assert_eq!(&flat[17..], &[21, 22, 23, 42]);
        assert_eq!(arrays, [106, 43]);
        assert_eq!([0, 4, 8, 12, 16].map(|i| word(&item, i)), [17, 18, 19, 0, 0]);
        assert_eq!(&item[20..], &[0xab, 0xab, 0xab, 0xab, 1, 0xab, 0xab, 0xab]);
        assert_eq!(word(&constants, 0x144), 20);
        assert_eq!(word(&constants, 0x164), 1);
        assert_eq!(word(&rows, 0x78), 20);
        assert_eq!(word(&rows, 0x70), 0);
        Ok(())
    }

    #[test]
    fn four_layer_prepare_propagates_missing_default_or_page_views() {
        for missing in [0, 42] {
            let mut pages = [vec![0; 0x174], vec![0; 0x80]];
            pages[0][0x144..0x148].copy_from_slice(&42u32.to_le_bytes());
            let error = prepare(&[0; 68], [0; 28], pages, [1, 2, 3], |_, id, _| Ok(id), |id, _| {
                ensure!(id != missing, "missing terrain view");
                Ok(id)
            }).unwrap_err();
            assert_eq!(error.root_cause().to_string(), "missing terrain view");
        }
    }

    #[test]
    fn four_layer_uses_independent_indices_and_preserves_tail() -> Result<()> {
        let mut raw: Vec<u8> = (0x1234_0000u32..0x1234_0011).flat_map(u32::to_le_bytes).collect();
        raw.extend_from_slice(&0xdead_beefu32.to_le_bytes());
        let mut next = 0;
        let (record, [flat, array]) = remap(&raw, |i, id, ty| {
            assert_eq!(i, next);
            next += 1;
            assert_eq!(id, 0x1234_0000 + i as u32);
            assert_eq!(ty, if i == 6 { ImageViewType::TYPE_2D_ARRAY } else { ImageViewType::TYPE_2D });
            Ok(i)
        })?;
        assert_eq!(next, 17);
        assert_eq!(flat, [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
        assert_eq!(array, [6]);
        let words: Vec<_> = record.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect();
        assert_eq!(words, [0, 1, 2, 3, 4, 5, 0, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0xdead_beef]);
        Ok(())
    }

    #[test]
    fn four_layer_requires_whole_words_before_resolving_any_view() {
        for size in [0, 64, 67, 69, 70, 71] {
            assert!(remap::<()>(&vec![0; size], |_, _, _| panic!("invalid record")).is_err());
        }
    }

    #[test]
    fn four_layer_keeps_duplicate_ids_and_stops_at_missing_view() -> Result<()> {
        let (_, [flat, array]) = remap(&[0; 68], |_, id, _| Ok(id))?;
        assert_eq!(flat, [0; 16]);
        assert_eq!(array, [0]);
        let err = remap(&[0; 68], |i, _, _| {
            assert!(i <= 6);
            ensure!(i != 6, "missing array");
            Ok(())
        }).unwrap_err();
        assert!(err.to_string().contains("dword 6"));
        assert_eq!(err.root_cause().to_string(), "missing array");
        Ok(())
    }
}
