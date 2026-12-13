//! CS2904 and CS2906 read USER4+10h at PC 14h, masks the row index to 16 bits and
//! indexes USER4+0 with stride 54h. Only referenced rows contribute textures.
use anyhow::{Context, Result, ensure};
use std::collections::{HashMap, HashSet};

const STRIDE: usize = 0x54;
// Both 01346732 and 01349671 write the complete row before appending
// its work groups. Lookup PCs are 268h, 400h, DF8h (CS2906 E0Ch).
// Each nonzero ID is shifted
// left five bits by the shader to address the USER0+10h descriptor heap.
const FIELDS: [usize; 3] = [0x34, 0x0C, 0x04];

#[derive(Debug)]
pub(super) struct Bank {
    pub(super) records: Vec<u8>,
    pub(super) indices: Vec<u32>,
    pub(super) rows: usize,
    pub(super) populated: usize,
}

pub(super) fn remap(records: &[u8], work: &[u8], count: u32) -> Result<Bank> {
    ensure!(
        records.len() % STRIDE == 0 && work.len() % 4 == 0,
        "CS2906 misaligned record/work lengths {}/{}",
        records.len(),
        work.len()
    );
    let groups = work.chunks_exact(4);
    ensure!(
        count as usize <= groups.len(),
        "CS2906 needs {count} work words, got {}",
        groups.len()
    );
    let mut records = records.to_vec();
    let mut indices = Vec::new();
    let mut dense = HashMap::new();
    let mut seen = HashSet::new();
    let mut populated = 0;
    for (group, word) in groups.take(count as usize).enumerate() {
        let row = u16::from_le_bytes([word[0], word[1]]) as usize;
        if !seen.insert(row) {
            continue;
        }
        let start = row * STRIDE;
        let data = records
            .get_mut(start..start + STRIDE)
            .with_context(|| format!("CS2906 group {group} references missing row {row}"))?;
        // Observe the vector writes at 01346741/01349680 independently
        // of optional texture IDs. Zero vectors are not a refusal.
        populated += usize::from(data[0x10..0x28].iter().any(|b| *b != 0));
        for offset in FIELDS {
            let field = &mut data[offset..offset + 4];
            let original = u32::from_le_bytes(field[..].try_into()?);
            if original == 0 {
                continue;
            }
            // At most 3 * 65536 unique IDs. Zero remains the no-texture sentinel.
            let id = dense.entry(original).or_insert_with(|| {
                indices.push(original);
                indices.len() as u32
            });
            field.copy_from_slice(&id.to_le_bytes());
        }
    }
    Ok(Bank {
        records,
        indices,
        rows: seen.len(),
        populated,
    })
}

// The rotating 0394FEC0 bank is directly CPU-written. The work list
// instead comes from 01345209. Allocation identity alone is not proof
// that the initial upload still contains this rotation's title bytes.
pub(super) fn snapshot(
    m: &dyn crate::native_geometry::title_mem::TitleMemory,
    image: usize,
    view: usize,
    stride: u32,
) -> Result<Vec<u8>> {
    use sv_prim::startup_prim_misc as misc;
    ensure!(view != 0, "missing CPU patch record view");
    let desc = misc::live_descriptor(image, view)?.context("missing live patch alias")?;
    let root = m.u64_at(view + 8)? as usize;
    ensure!(
        root != 0 && m.u64_at(root + 0x28)? as usize == view,
        "patch view no longer matches root"
    );
    let count = m.u32_at(root + 8)?;
    let pitch = m.u16_at(root + 12)? & 0xfff;
    let backing = m.u64_at(root + 0x18)? as usize;
    let bytes = u64::from(count) * u64::from(stride);
    ensure!(
        stride == u32::from(pitch) && desc.offset == 0 && bytes <= desc.range && backing != 0,
        "invalid patch input root={root:x} count={count} pitch={pitch} backing={backing:x} descriptor={desc:?}"
    );
    let size = usize::try_from(bytes)?;
    backing
        .checked_add(size)
        .context("patch CPU span overflow")?;
    let mut out = Vec::new();
    out.try_reserve_exact(size)?;
    out.resize(size, 0);
    m.read_gpu_input(backing, &mut out)?;
    ensure!(
        misc::live_descriptor(image, view)?
            .is_some_and(|now| now.generation == desc.generation && now.buffer == desc.buffer)
            && m.u64_at(root + 0x18)? as usize == backing,
        "patch backing changed while snapshotting"
    );
    Ok(out)
}

pub(super) struct Inputs {
    pub(super) bank: Bank,
    pub(super) work: std::sync::Arc<[u8]>,
    pub(super) samples: Vec<crate::startup_reader_chokes::NativeBinding>,
}

pub(super) fn acquire(
    m: &dyn crate::native_geometry::title_mem::TitleMemory,
    image: usize,
    frame: sv_frame::FrameGeneration,
    views: [usize; 2],
    count: u32,
) -> Result<Inputs> {
    let records = snapshot(m, image, views[0], STRIDE as u32);
    let work = sv_prim::startup_prim_misc::patch_work_words(image, views[1], frame, count);
    ensure!(
        records.is_ok() && work.is_ok(),
        "patch rows={:?} work={:?}",
        records.as_ref().map(Vec::len),
        work.as_ref().map(|w| w.len())
    );
    let work = work?;
    let bank = remap(&records?, &work, count)?;
    resolve_samples(image, bank, work)
}

pub(super) fn resolve_samples(
    image: usize,
    bank: Bank,
    work: std::sync::Arc<[u8]>,
) -> Result<Inputs> {
    use crate::startup_reader_chokes::{self as chokes, NativeBinding};
    let mut samples = Vec::new();
    let mut failures = Vec::new();
    for &index in &bank.indices {
        let result = (|| -> Result<NativeBinding> {
            let target = sv_prim::startup_default_cells::resolve_heap_index(image, index)
                .context("unresolved T32 index")?;
            let binding =
                chokes::resolve_binding(image, target.record)?.context("unowned T32 view")?;
            ensure!(
                matches!(&binding,NativeBinding::Image{image,view,..} if *image==target.image.image && *view==target.view),
                "stale T32 binding"
            );
            Ok(binding)
        })();
        match result {
            Ok(binding) => samples.push(binding),
            Err(e) => failures.push(format!("{index:x} {e:#}")),
        }
    }
    ensure!(
        failures.is_empty(),
        "patch bank rows={} resolved={}/{} misses={failures:?}",
        bank.rows,
        samples.len(),
        bank.indices.len()
    );
    Ok(Inputs {
        bank,
        work,
        samples,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(row: &mut [u8], ids: [u32; 3]) {
        for (offset, id) in FIELDS.into_iter().zip(ids) {
            row[offset..offset + 4].copy_from_slice(&id.to_le_bytes());
        }
    }

    #[test]
    fn work_order_controls_ids_and_repeated_rows_are_rewritten_once() -> Result<()> {
        let mut src = vec![0xAC; STRIDE * 3];
        set(&mut src, [9, 7, 0]);
        set(&mut src[2 * STRIDE..], [7, 0, 41]);
        let work = [0xFFFF_0002u32, 0, 0x1234_0002, 1]
            .map(u32::to_le_bytes)
            .concat();
        let bank = remap(&src, &work, 3)?;
        assert_eq!(bank.rows, 2);
        assert_eq!(bank.populated, 2);
        assert_eq!(bank.indices, [7, 41, 9]);
        let mut expected = src.clone();
        set(&mut expected, [3, 1, 0]);
        set(&mut expected[2 * STRIDE..], [1, 0, 2]);
        assert_eq!(bank.records, expected);
        Ok(())
    }

    #[test]
    fn zero_count_and_zero_fields_do_not_create_descriptors() -> Result<()> {
        let empty = remap(&[], &[], 0)?;
        assert_eq!(empty.rows, 0);
        assert!(empty.indices.is_empty());
        let bank = remap(&[0; STRIDE], &[0; 4], 1)?;
        assert_eq!(bank.rows, 1);
        assert_eq!(bank.populated, 0);
        assert!(bank.indices.is_empty());
        assert_eq!(bank.records, [0; STRIDE]);
        Ok(())
    }

    #[test]
    fn rejects_short_work_missing_rows_and_misaligned_inputs() {
        assert!(remap(&[0; STRIDE], &[0; 4], 2).is_err());
        assert!(remap(&[0; STRIDE], &1u32.to_le_bytes(), 1).is_err());
        assert!(remap(&[0; STRIDE - 1], &[0; 4], 1).is_err());
        assert!(remap(&[0; STRIDE], &[0; 5], 1).is_err());
    }
}
