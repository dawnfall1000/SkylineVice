//! USER[2]+560h addresses a single read-only byte buffer. CS619 PC 2C
//! fetches an item byte offset from the work list, then PC 38 reads item+3C.

use super::{batch::Prepared, inputs::Inputs, mesh_lists::MeshLists, phase_images, read_items};
use anyhow::{Context, Result, bail, ensure};
use sv_prim::startup_prim_texfamily::OwnedSampledView;

const ITEM: u32 = 23 * 4;
const CONSTANTS: u32 = 0x8c;

#[derive(Debug)]
pub(crate) struct Sections {
    pub(crate) worker: u32,
    pub(crate) shared: u32,
    pub(crate) constants: u32,
    pub(crate) direct: u32,
    pub(crate) masks: u32,
    pub(crate) counts: u32,
    pub(crate) triples: u32,
}

pub(crate) struct Layout {
    pub(crate) sections: Sections,
    pub(crate) views: Vec<OwnedSampledView>,
    pub(crate) records: u32,
    pub(crate) list_count: u32,
    pub(crate) bytes: u32,
    /// Slot zero binds this blob. Slot n+1 uses Inputs.leases[n].
    pub(crate) descriptors: u32,
}

pub(super) struct Packed {
    pub(super) layout: Layout,
    pub(super) bytes: Vec<u8>,
    pub(super) indices: Vec<u32>,
}

fn section(cursor: &mut u32, bytes: usize) -> Result<u32> {
    let base = cursor
        .checked_add(3)
        .context("read-only alignment overflow")?
        & !3;
    *cursor = base
        .checked_add(u32::try_from(bytes)?)
        .context("read-only section overflow")?;
    Ok(base)
}

fn work_offsets(indices: &[u32], records: u32) -> Result<Vec<u32>> {
    u32::try_from(std::mem::size_of_val(indices)).context("work list byte length overflow")?;
    let mut list = Vec::new();
    list.try_reserve_exact(indices.len())?;
    for &index in indices {
        ensure!(
            index < records,
            "work index {index} outside {records} records"
        );
        list.push(
            index
                .checked_mul(ITEM)
                .context("work item offset overflow")?,
        );
    }
    Ok(list)
}

fn fits(offset: u32, count: u32, stride: u32, len: usize) -> bool {
    offset % 4 == 0
        && count
            .checked_mul(stride)
            .and_then(|bytes| offset.checked_add(bytes))
            .is_some_and(|end| end as usize <= len)
}

fn validate_source(inputs: &Inputs, row: &[u32]) -> Result<()> {
    let (count, offset, stride) = (row[1], row[3], row[4]);
    ensure!(matches!(stride, 16 | 64), "invalid source stride {stride}");
    match row[2] {
        0 => ensure!(count == 0, "missing source for {count} instances"),
        1 => ensure!(
            fits(offset, count, stride, inputs.data.len()),
            "direct offset={offset} count={count} stride={stride} bytes={}",
            inputs.data.len()
        ),
        2 => {
            // Inputs::acquire proves count * stride against the initialized
            // alias range while holding the same generation used by this lease.
            ensure!(
                inputs
                    .leases
                    .get(offset as usize)
                    .is_some_and(Option::is_some),
                "missing structured source lease {offset}"
            );
            ensure!(
                count.checked_mul(stride).is_some(),
                "structured source extent overflow"
            );
        }
        kind => bail!("invalid source kind {kind}"),
    }
    Ok(())
}

// CS621 PCs 614/688 and 508/5A4/5AC pack mesh and source indices in
// separate work words. CS665 PCs 80..148 use both in a single descriptor
// array, masking each shifted byte offset with 0x1fffff0.
pub(crate) fn mesh_index(source_count: usize, local_id: u32, mesh_count: usize) -> Result<u32> {
    ensure!(
        source_count
            .checked_add(mesh_count)
            .is_some_and(|last| last <= 0x1f_ffff),
        "CS665 source count {source_count} and mesh count {mesh_count} exceed 21-bit indices"
    );
    ensure!(
        local_id as usize <= mesh_count,
        "mesh resource ID {local_id} outside {mesh_count} entries"
    );
    // Slot zero is the blob itself, including simple triples without a mesh.
    Ok(if local_id == 0 {
        0
    } else {
        source_count as u32 + local_id
    })
}

fn append_triples(bytes: &mut Vec<u8>, source_count: usize, mesh: &MeshLists) -> Result<()> {
    for triple in mesh.triples.chunks_exact(3) {
        let index = mesh_index(source_count, triple[0], mesh.resources.len())?;
        for word in [index, triple[1], triple[2]] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
    }
    Ok(())
}

fn validate_mesh(mesh: &MeshLists, span: &[u32]) -> Result<()> {
    let len = match span[0] {
        0 => 0,
        1 => mesh.counts.len(),
        2 => mesh.triples.len() / 3,
        kind => bail!("invalid mesh kind {kind}"),
    };
    ensure!(
        span[1]
            .checked_add(span[2])
            .is_some_and(|end| end as usize <= len),
        "mesh span {span:?} outside {len} elements"
    );
    Ok(())
}

pub(super) fn build(
    batch: &Prepared,
    rows: &[u32],
    lanes: &[u32],
    arguments: u32,
) -> Result<Packed> {
    let schedule = batch.schedule.as_ref().context("missing schedule")?;
    let inputs = batch.inputs.as_ref().context("missing instance inputs")?;
    let mesh = batch.mesh_lists.as_ref().context("missing mesh lists")?;
    ensure!(
        batch.mesh_views.len() == mesh.resources.len(),
        "mesh lease array length mismatch"
    );
    if let Some(index) = batch.mesh_views.iter().position(Option::is_none) {
        bail!(
            "missing mesh lease {} object={:#x}",
            index + 1,
            mesh.resources[index]
        );
    }
    let phase = phase_images::table(
        batch
            .phase_inputs
            .as_ref()
            .context("missing phase inputs")?,
    )?;
    pack(
        batch.records.len(),
        &schedule.indices,
        inputs,
        mesh,
        phase,
        rows,
        lanes,
        arguments,
    )
}

fn pack(
    n: usize,
    work: &[u32],
    inputs: &Inputs,
    mesh: &MeshLists,
    phase: phase_images::PhaseTable,
    rows: &[u32],
    lanes: &[u32],
    arguments: u32,
) -> Result<Packed> {
    let records = u32::try_from(n)?;
    let item_bytes = records.checked_mul(ITEM).context("item table overflow")?;
    let constants_bytes = records
        .checked_mul(CONSTANTS)
        .context("item constants overflow")?;
    ensure!(
        inputs.words.len() == 8 * n,
        "input words {} expected {}",
        inputs.words.len(),
        8 * n
    );
    ensure!(
        inputs.item_constants.len() == constants_bytes as usize,
        "constant bytes {} expected {constants_bytes}",
        inputs.item_constants.len()
    );
    ensure!(
        inputs.mask_offsets.len() == n,
        "mask offsets {} expected {n}",
        inputs.mask_offsets.len()
    );
    ensure!(
        rows.len() == 2 * n,
        "row span words {} expected {}",
        rows.len(),
        2 * n
    );
    ensure!(
        lanes.len() == 5 * n,
        "lane slots {} expected {}",
        lanes.len(),
        5 * n
    );
    ensure!(
        mesh.spans.len() == 4 * n,
        "mesh span words {} expected {}",
        mesh.spans.len(),
        4 * n
    );
    ensure!(mesh.triples.len() % 3 == 0, "incomplete mesh triple");
    // Check the full array budget even when there are no detailed triples.
    mesh_index(inputs.leases.len(), 0, mesh.resources.len())?;
    ensure!(
        inputs.resources.len() == inputs.leases.len(),
        "structured lease array length mismatch"
    );
    if let Some(index) = inputs.leases.iter().position(Option::is_none) {
        bail!(
            "missing structured lease {index} object={:#x}",
            inputs.resources[index]
        );
    }
    let descriptors = u32::try_from(inputs.leases.len())?
        .checked_add(1)
        .context("descriptor count overflow")?;
    let indices = work_offsets(work, records)?;
    let mut size = item_bytes;
    let sections = Sections {
        worker: section(&mut size, phase.worker.len())?,
        shared: section(&mut size, phase.shared.len())?,
        constants: section(&mut size, inputs.item_constants.len())?,
        direct: section(&mut size, inputs.data.len())?,
        masks: section(&mut size, inputs.mask_data.len())?,
        counts: section(&mut size, std::mem::size_of_val(mesh.counts.as_slice()))?,
        triples: section(&mut size, std::mem::size_of_val(mesh.triples.as_slice()))?,
    };
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(size as usize)?;
    for i in 0..n {
        let row = &inputs.words[8 * i..8 * i + 8];
        let span = &mesh.spans[4 * i..4 * i + 4];
        validate_source(inputs, row).with_context(|| format!("source record {i}"))?;
        validate_mesh(mesh, span).with_context(|| format!("mesh record {i}"))?;
        let relative = inputs.mask_offsets[i];
        let mask = if relative == u32::MAX {
            relative
        } else {
            ensure!(
                fits(relative, row[1].div_ceil(32), 4, inputs.mask_data.len()),
                "mask record {i} offset={relative} count={} bytes={}",
                row[1],
                inputs.mask_data.len()
            );
            sections
                .masks
                .checked_add(relative)
                .context("mask offset overflow")?
        };
        // Section construction already checked the complete constants range.
        let addr = read_items::Addresses {
            worker: sections.worker,
            shared: sections.shared,
            constants: sections.constants + i as u32 * CONSTANTS,
            rows: rows[2 * i],
            mask,
            direct: sections.direct,
            counts: sections.counts,
            triples: sections.triples,
            arguments,
        };
        let words = read_items::encode(row, span, &lanes[5 * i..5 * i + 5], addr)
            .with_context(|| format!("encoding item {i}"))?;
        for word in words {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
    }
    for (base, data) in [
        (sections.worker, phase.worker.as_slice()),
        (sections.shared, phase.shared.as_slice()),
        (sections.constants, inputs.item_constants.as_slice()),
        (sections.direct, inputs.data.as_slice()),
        (sections.masks, inputs.mask_data.as_slice()),
    ] {
        bytes.resize(base as usize, 0);
        bytes.extend_from_slice(data);
    }
    bytes.resize(sections.counts as usize, 0);
    for word in &mesh.counts {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.resize(sections.triples as usize, 0);
    append_triples(&mut bytes, inputs.leases.len(), mesh)?;
    let layout = Layout {
        sections,
        views: phase.views,
        records,
        list_count: indices.len() as u32,
        bytes: size,
        descriptors,
    };
    Ok(Packed {
        layout,
        bytes,
        indices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs() -> Inputs {
        Inputs {
            words: vec![0, 1, 1, 0, 64, 3, 1, 11, 64, 1, 1, 64, 16, 5, 1, 22],
            item_constants: vec![0xa7; 280],
            data: vec![0xd1; 80],
            mask_offsets: vec![0, u32::MAX],
            mask_data: vec![0x70; 4],
            ..Default::default()
        }
    }

    fn meshes() -> MeshLists {
        MeshLists {
            spans: vec![1, 0, 1, 1, 2, 1, 1, 1],
            counts: vec![0x1234],
            triples: vec![0, 1, 0, 1, 0x03000001, 56],
            resources: vec![0x12000],
            ..Default::default()
        }
    }

    fn fixture(inputs: &Inputs, mesh: &MeshLists) -> Result<Packed> {
        // Stand in for the already validated phase table. Short blocks
        // exercise byte alignment independently of the real 0x3cc size.
        let phase = phase_images::PhaseTable {
            views: vec![],
            worker: vec![0xab; 3],
            shared: vec![0xcd; 4],
        };
        pack(
            2,
            &[1, 0, 1],
            inputs,
            mesh,
            phase,
            &[200, 1, u32::MAX, 0],
            &[400, 404, 408, 412, 416, 420, 424, 428, 432, u32::MAX],
            0,
        )
    }

    #[test]
    fn serialized_mesh_ids_follow_source_slots_and_preserve_simple_zero() -> Result<()> {
        let mut mesh = meshes();
        mesh.resources.resize(1845, 0x12000);
        mesh.triples.extend([1845, 0x1234, 17]);
        let original = mesh.triples.clone();
        let mut bytes = Vec::new();
        append_triples(&mut bytes, 1194, &mesh)?;
        let words: Vec<_> = bytes
            .chunks_exact(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect();
        assert_eq!(words, [0, 1, 0, 1195, 0x03000001, 56, 3039, 0x1234, 17]);
        assert_eq!(mesh.triples, original);
        Ok(())
    }

    #[test]
    fn mesh_indices_check_local_and_combined_21_bit_bounds() -> Result<()> {
        assert_eq!(mesh_index(0, 1, 1)?, 1);
        assert_eq!(mesh_index(0x1f_ffff, 0, 0)?, 0);
        assert_eq!(mesh_index(0x1f_fffe, 1, 1)?, 0x1f_ffff);
        assert!(mesh_index(1194, 1846, 1845).is_err());
        assert!(mesh_index(0x1f_ffff, 1, 1).is_err());
        assert!(mesh_index(0x20_0000, 0, 0).is_err());
        assert!(mesh_index(usize::MAX, 0, 1).is_err());
        Ok(())
    }

    #[test]
    fn one_blob_addresses_records_sections_and_writable_ranges() -> Result<()> {
        let p = fixture(&inputs(), &meshes())?;
        assert_eq!(p.indices, [92, 0, 92]);
        assert_eq!(p.layout.descriptors, 1);
        assert_eq!(p.layout.list_count, 3);
        assert_eq!(p.layout.bytes as usize, p.bytes.len());
        let s = &p.layout.sections;
        assert_eq!((s.worker, s.shared, s.constants), (184, 188, 192));
        assert_eq!(
            (s.direct, s.masks, s.counts, s.triples),
            (472, 552, 556, 560)
        );
        let word =
            |offset: usize| u32::from_le_bytes(p.bytes[offset..offset + 4].try_into().unwrap());
        assert_eq!(&p.bytes[184..188], &[0xab, 0xab, 0xab, 0]);
        assert_eq!(word(0x08), s.constants);
        assert_eq!(word(92 + 0x08), s.constants + 140);
        assert_eq!(word(0x0c), 400);
        assert_eq!(word(0x24), 200);
        assert_eq!(word(92 + 0x24), u32::MAX);
        assert_eq!(word(0x2c), s.direct);
        assert_eq!(word(92 + 0x2c), s.direct + 64);
        assert_eq!(word(0x34), s.masks);
        assert_eq!(word(92 + 0x34), u32::MAX);
        assert_eq!(word(92 + 0x3c), 64);
        assert_eq!(word(0x54), s.counts);
        assert_eq!(word(s.counts as usize), 0x1234);
        assert_eq!(word(92 + 0x4c), s.triples + 12);
        assert_eq!(word(s.triples as usize + 12), 1);
        assert_eq!(word(92 + 0x58), 5 * 16);
        Ok(())
    }

    #[test]
    fn rejects_incomplete_or_unleased_sources_and_invalid_masks() {
        let mut i = inputs();
        let m = meshes();
        i.data.pop();
        assert!(fixture(&i, &m).is_err());
        i.data.push(0);
        i.words[2] = 0;
        assert!(fixture(&i, &m).is_err());
        i.words[2] = 2;
        i.resources.push(0x40000);
        i.leases.push(None);
        assert!(fixture(&i, &m).is_err());
        let mut i = inputs();
        i.mask_offsets[0] = 4;
        assert!(fixture(&i, &m).is_err());
        i.mask_offsets[0] = 0;
        i.item_constants.pop();
        assert!(fixture(&i, &m).is_err());
    }

    #[test]
    fn rejects_mesh_list_and_offset_overflows() {
        let mut m = meshes();
        m.spans[5] = u32::MAX;
        assert!(fixture(&inputs(), &m).is_err());
        m.spans[5] = 1;
        m.triples[3] = 2;
        assert!(fixture(&inputs(), &m).is_err());
        assert!(work_offsets(&[2], 2).is_err());
        assert!(work_offsets(&[u32::MAX - 1], u32::MAX).is_err());
        let mut cursor = u32::MAX - 3;
        assert!(section(&mut cursor, 4).is_err());
        assert!(fits(0, 0, 64, 0));
        assert!(!fits(0, u32::MAX, 64, usize::MAX));
    }
}
