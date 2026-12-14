//! Model emitter 08D37E60 groups the sorted particle pointers by drawable.
//! The material callback and transform production still follow this selection.
use super::*;
use crate::native_geometry::title_mem::ImageMemory;

pub(super) struct Batch {
    pub drawable: usize,
    pub rows: Vec<usize>,
    pub instanced: bool,
}

pub(super) fn select(
    m: &dyn TitleMemory,
    tls: usize,
    emitter: usize,
    rule: usize,
) -> Result<Vec<Batch>> {
    let mut image = ImageMemory::live()?;
    ensure!(
        m.global(0) == image.global(0),
        "model particle image mismatch"
    );
    let bank = m.u32_at(m.global(0x0abc77f8))? as i32;
    let at = emitter
        .checked_add_signed(0x380 + 4 * bank as isize)
        .context("particle model bank")?;
    let count = usize::try_from(m.u32_at(at)? as i32)?;
    let mut ordered = vec![0usize; count];
    let marker = m.global(0xe7908a0) + usize::from(m.u8_at(tls - 0x144)?);
    let saved = image.u8_at(marker)?;
    image.put_u8(marker, 1)?;
    // SAFETY: 08D37FB2 supplies the current emitter and one pointer per
    // bank entry. 01A17840 sorts CPU records and writes only the pointer
    // list. Preserve its distance ties and the active thread camera.
    unsafe {
        let sort: extern "sysv64" fn(usize, *mut usize) =
            std::mem::transmute(image.global(0x01a17840));
        sort(emitter, ordered.as_mut_ptr());
    }
    image.put_u8(marker, saved)?;
    group(m, rule, &ordered)
}

fn group(m: &dyn TitleMemory, rule: usize, ordered: &[usize]) -> Result<Vec<Batch>> {
    let flags = m.u64_at(rule + 0x180)?;
    let mut list = rule + 0x3c0;
    if flags & (1 << 26) != 0 {
        let rank = (flags & 0x3ffffff).count_ones() as usize;
        let modules = m.u64_at(rule + 0x188)? as usize;
        let owner = m.u64_at(modules + 8 * rank)? as usize;
        if owner != 0 && m.u8_at(owner + 0x4c)? & 1 != 0 {
            list = owner + 0x28;
        }
    }
    let count = usize::from(m.u16_at(list + 8)?);
    if count == 0 {
        return Ok(Vec::new());
    }
    let base = m.u64_at(list)? as usize;
    ensure!(base != 0, "missing particle drawable list");
    let drawables = (0..count)
        .map(|i| Ok(m.u64_at(base + 8 * i)? as usize))
        .collect::<Result<Vec<_>>>()?;
    let mut groups = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    for &row in ordered {
        ensure!(row != 0, "missing particle row");
        let index = usize::from(m.u8_at(row + 0x7c)?).min(count - 1);
        groups.entry(drawables[index]).or_default().push(row);
    }
    let mut out = Vec::new();
    for drawable in drawables {
        if drawable == 0 {
            continue;
        }
        let Some(rows) = groups.get(&drawable) else {
            continue;
        };
        let shader = m.u64_at(drawable + 0x10)? as usize;
        let instanced = shader != 0 && m.u8_at(shader + 0x30)? & 1 != 0;
        for chunk in rows.chunks(256) {
            out.push(Batch {
                drawable,
                rows: chunk.to_vec(),
                instanced,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn model_batches_preserve_sorted_rows_and_slot_order() -> Result<()> {
        let mut m = FakeMemory::default();
        let rule = 0x20000;
        m.put_u64(rule + 0x180, 0)?;
        m.put_u64(rule + 0x3c0, 0x30000)?;
        m.put_u32(rule + 0x3c8, 2)?;
        m.put_u64(0x30000, 0x50000)?;
        m.put_u64(0x30008, 0x40000)?;
        m.put_u64(0x50010, 0x60000)?;
        m.put_u8(0x60030, 1)?;
        m.put_u64(0x40010, 0)?;
        m.put_u8(0x7007c, 255)?;
        m.put_u8(0x7107c, 0)?;
        m.put_u8(0x7207c, 1)?;
        let mut ordered = vec![0x70000, 0x71000, 0x72000];
        ordered.extend([0x71000; 256]);
        let batches = group(&m, rule, &ordered)?;
        assert_eq!(batches.len(), 3);
        assert!(batches[0].instanced);
        assert_eq!(batches[0].rows.len(), 256);
        assert_eq!(batches[1].rows, [0x71000]);
        assert_eq!(batches[2].rows, [0x70000, 0x72000]);
        m.put_u64(rule + 0x180, (1 << 26) | 2)?;
        m.put_u64(rule + 0x188, 0x80000)?;
        m.put_u64(0x80008, 0x90000)?;
        m.put_u8(0x9004c, 1)?;
        m.put_u32(0x90030, 0)?;
        assert!(group(&m, rule, &ordered)?.is_empty());
        Ok(())
    }
}
