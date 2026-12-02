use anyhow::{Context, Result, bail, ensure};
use goblin::pe::{PE, options::ParseOptions, section_table::SectionTable};
use iced_x86::{Decoder, DecoderOptions, FlowControl};
use std::collections::{BTreeMap, BTreeSet};

pub const MODULE: &str = "amd_fidelityfx_loader_xbox.dll";

pub struct Image<'a> {
    pub pe: PE<'a>,
    bytes: &'a [u8],
}

impl<'a> Image<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self> {
        let opts = ParseOptions::default()
            .with_parse_resources(false)
            .with_parse_tls_data(false);
        let pe = PE::parse_with_opts(bytes, &opts)?;
        ensure!(
            pe.is_64 && pe.header.coff_header.machine == 0x8664,
            "expected AMD64 PE32+"
        );
        Ok(Self { pe, bytes })
    }

    pub fn code_sections(&self) -> impl Iterator<Item = &SectionTable> {
        self.pe
            .sections
            .iter()
            .filter(|s| s.characteristics & 0x20000000 != 0)
    }

    pub fn section_bytes(&self, section: &SectionTable) -> Result<&'a [u8]> {
        let start = section.pointer_to_raw_data as usize;
        let len = section.virtual_size.min(section.size_of_raw_data) as usize;
        self.bytes
            .get(start..start + len)
            .context("invalid section extent")
    }

    pub fn code_at(&self, rva: u32) -> Result<&'a [u8]> {
        for section in self.code_sections() {
            if let Some(delta) = rva.checked_sub(section.virtual_address)
                && let Some(data) = self.section_bytes(section)?.get(delta as usize..)
                && !data.is_empty()
            {
                return Ok(data);
            }
        }
        bail!("RVA {rva:#x} outside file-backed executable sections")
    }

    pub fn exports(&self) -> Result<BTreeMap<&str, u32>> {
        let mut entries = BTreeMap::new();
        ensure!(
            self.pe.is_lib && self.pe.name.is_some_and(|s| s.eq_ignore_ascii_case(MODULE)),
            "expected {MODULE} export directory"
        );
        for export in &self.pe.exports {
            let name = export.name.context("unnamed loader export")?;
            ensure!(export.reexport.is_none(), "forwarded export {name}");
            let rva = export.rva.try_into()?;
            self.code_at(rva)?;
            ensure!(
                entries.insert(name, rva).is_none(),
                "duplicate export {name}"
            );
        }
        ensure!(!entries.is_empty(), "empty export table");
        Ok(entries)
    }

    pub fn relocations(&self) -> Result<BTreeMap<u32, u8>> {
        let mut entries = BTreeMap::new();
        if let Some(table) = &self.pe.relocation_data {
            for block in table.blocks() {
                let block = block?;
                for word in block.words() {
                    let word = word?;
                    if word.reloc_type() != 0 {
                        entries.insert(
                            block
                                .rva
                                .checked_add(word.offset().into())
                                .context("relocation overflow")?,
                            word.reloc_type(),
                        );
                    }
                }
            }
        }
        Ok(entries)
    }

    /// Gather contiguous chained unwind regions under their primary function entry.
    pub fn unwind_extents(&self) -> Result<BTreeMap<u32, u32>> {
        let table = self
            .pe
            .exception_data
            .as_ref()
            .context("missing exception directory")?;
        let mut parents = BTreeMap::new();
        let mut ends = BTreeMap::new();
        for entry in table.functions() {
            let entry = entry?;
            ensure!(
                entry.begin_address < entry.end_address,
                "empty unwind entry"
            );
            let info = table.get_unwind_info(entry, &self.pe.sections)?;
            if let Some(parent) = info.chained_info {
                parents.insert(entry.begin_address, parent.begin_address);
            }
            ensure!(
                ends.insert(entry.begin_address, entry.end_address)
                    .is_none(),
                "duplicate unwind start"
            );
        }
        let mut roots = BTreeMap::new();
        for (&begin, &end) in &ends {
            let mut root = begin;
            let mut seen = BTreeSet::new();
            while let Some(&parent) = parents.get(&root) {
                ensure!(
                    seen.insert(root) && ends.contains_key(&parent),
                    "invalid unwind chain"
                );
                root = parent;
            }
            let previous_end = roots.entry(root).or_insert(root);
            ensure!(
                *previous_end == begin,
                "non-contiguous unwind chain at {root:#x}"
            );
            *previous_end = end;
        }
        Ok(roots)
    }
}

/// Recover a leaf export by following both arms of local branches. Require a
/// contiguous decoded span, bounded by section, next entry and a 512-byte cap.
pub fn leaf_len(bytes: &[u8], start: u32) -> Result<usize> {
    let bytes = &bytes[..bytes.len().min(512)];
    let mut pending = vec![0usize];
    let mut lengths = BTreeMap::new();
    while let Some(pos) = pending.pop() {
        if lengths.contains_key(&pos) {
            continue;
        }
        let mut decoder = Decoder::with_ip(
            64,
            bytes.get(pos..).context("leaf escaped bounds")?,
            start as u64 + pos as u64,
            DecoderOptions::NONE,
        );
        let i = decoder.decode();
        ensure!(!i.is_invalid(), "invalid leaf instruction");
        lengths.insert(pos, i.len());
        match i.flow_control() {
            FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch => {
                let dst = i.near_branch_target();
                if !(u64::from(start)..u64::from(start) + bytes.len() as u64).contains(&dst) {
                    ensure!(
                        i.flow_control() == FlowControl::UnconditionalBranch,
                        "conditional branch escapes leaf"
                    );
                    continue;
                }
                pending.push((dst - u64::from(start)) as usize);
                if i.flow_control() == FlowControl::ConditionalBranch {
                    pending.push(pos + i.len());
                }
            }
            FlowControl::Next => pending.push(pos + i.len()),
            FlowControl::Return | FlowControl::IndirectBranch => (),
            _ => bail!("unsupported leaf control flow"),
        }
    }
    let mut end = 0;
    for (pos, len) in lengths {
        ensure!(pos == end, "gap or overlapping decode in leaf");
        end += len;
    }
    Ok(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaf_covers_both_arms_without_trailing_padding() {
        // Synthetic conditional jump to a second return.
        assert_eq!(leaf_len(&[0x74, 1, 0xc3, 0xc3, 0xcc], 0x1000).unwrap(), 4);
    }

    #[test]
    fn overlapping_instruction_paths_are_rejected() {
        assert!(leaf_len(&[0x74, 1, 0xb0, 0xc3, 0xc3], 0x1000).is_err());
    }
}
