use crate::image::{Image, leaf_len};
use anyhow::{Context, Result, ensure};
use iced_x86::{Decoder, DecoderOptions, FlowControl, OpKind};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub struct Fingerprint {
    pub rva: u32,
    pub extent: &'static str,
    pub raw: String,
    pub normalized: String,
    pub fixed: usize,
    pub instructions: usize,
    pub refs: Vec<String>,
    pub class: &'static str,
    pattern: Vec<u8>,
    mask: Vec<bool>,
}

impl Fingerprint {
    pub fn len(&self) -> usize {
        self.pattern.len()
    }

    // Include overlapping and unaligned windows. An accidental second
    // occurrence suppresses validation even if its operand semantics differ.
    pub fn occurrences(&self, image: &Image) -> Result<Vec<u32>> {
        let mut hits = Vec::new();
        for section in image.code_sections() {
            for (pos, window) in image
                .section_bytes(section)?
                .windows(self.len())
                .enumerate()
            {
                if window
                    .iter()
                    .zip(&self.pattern)
                    .zip(&self.mask)
                    .all(|((&x, &y), &variable)| variable || x == y)
                {
                    hits.push(section.virtual_address + u32::try_from(pos)?);
                }
            }
        }
        Ok(hits)
    }
}

struct CanonicalBody {
    pattern: Vec<u8>,
    mask: Vec<bool>,
    refs: Vec<String>,
}

impl CanonicalBody {
    fn operand(
        &mut self,
        offset: usize,
        size: usize,
        kind: &str,
        dest: u64,
        image: &Image,
    ) -> Result<()> {
        ensure!(
            size > 0
                && offset + size <= self.mask.len()
                && !self.mask[offset..offset + size].contains(&true),
            "overlapping or invalid address field"
        );
        let target = if let Some(i) = image.pe.imports.iter().find(|i| i.offset as u64 == dest) {
            format!("iat.{}.{}", i.dll.to_ascii_lowercase(), i.name)
        } else if let Some(e) = image
            .pe
            .exports
            .iter()
            .find(|e| e.rva as u64 == dest && e.name.is_some())
        {
            format!("export.{}", e.name.unwrap())
        } else {
            // Conservatively require identical RVAs for unnamed external targets.
            format!("rva.{dest:x}")
        };
        self.refs.push(format!("{offset}.{size}.{kind}.{target}"));
        self.pattern[offset..offset + size].fill(0);
        self.mask[offset..offset + size].fill(true);
        Ok(())
    }
}

pub fn catalog(image: &Image) -> Result<BTreeMap<String, Fingerprint>> {
    let exports = image.exports()?;
    let unwinds = image.unwind_extents()?;
    let relocs = image.relocations()?;
    let mut result = BTreeMap::new();
    for (name, &start) in &exports {
        let data = image.code_at(start)?;
        let (extent, n) = if let Some(end) = unwinds.get(&start) {
            ("pdata-chain", (end - start) as usize)
        } else {
            let bound = exports
                .values()
                .chain(unwinds.keys())
                .filter(|&&r| r > start)
                .min()
                .map_or(data.len(), |r| data.len().min((r - start) as usize));
            (
                "leaf-cfg",
                leaf_len(&data[..bound], start).with_context(|| format!("leaf {name}"))?,
            )
        };
        let raw = data.get(..n).context("out-of-section body")?;
        let mut body = CanonicalBody {
            pattern: raw.to_vec(),
            mask: vec![false; n],
            refs: vec![],
        };
        let end = start
            .checked_add(n.try_into()?)
            .context("extent overflow")?;
        let mut decoder = Decoder::with_ip(64, raw, u64::from(start), DecoderOptions::NONE);
        let mut instructions = 0;
        let mut has_jump = false;
        while decoder.can_decode() {
            let pos = decoder.position();
            let i = decoder.decode();
            ensure!(!i.is_invalid(), "invalid instruction in {name} at {pos}");
            let constants = decoder.get_constant_offsets(&i);
            if i.is_ip_rel_memory_operand() {
                let dest = i.ip_rel_memory_address();
                if !(u64::from(start)..u64::from(end)).contains(&dest) {
                    body.operand(
                        pos + constants.displacement_offset(),
                        constants.displacement_size(),
                        "rip",
                        dest,
                        image,
                    )?;
                }
            }
            if matches!(
                i.op0_kind(),
                OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
            ) {
                let dest = i.near_branch_target();
                if !(u64::from(start)..u64::from(end)).contains(&dest) {
                    body.operand(
                        pos + constants.immediate_offset(),
                        constants.immediate_size(),
                        "branch",
                        dest,
                        image,
                    )?;
                }
            }
            instructions += 1;
            has_jump |= matches!(
                i.flow_control(),
                FlowControl::IndirectBranch | FlowControl::UnconditionalBranch
            );
        }
        for (&rva, &kind) in relocs.range(start.saturating_sub(7)..end) {
            if rva < start && kind == 10 && rva + 8 <= start {
                continue;
            }
            ensure!(
                rva >= start && kind == 10,
                "unsupported or partial base relocation in {name}"
            );
            let pos = (rva - start) as usize;
            let value =
                u64::from_le_bytes(raw.get(pos..pos + 8).context("split DIR64")?.try_into()?);
            let dest = value
                .checked_sub(image.pe.image_base)
                .context("DIR64 outside image")?;
            body.operand(pos, 8, "dir64", dest, image)?;
        }
        let fixed = body.mask.iter().filter(|&&m| !m).count();
        let distinct = raw
            .iter()
            .zip(&body.mask)
            .filter_map(|(&b, &masked)| (!masked).then_some(b))
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        let class = if has_jump && instructions <= 3 {
            "thunk"
        } else if fixed < 48 || instructions < 12 {
            "short"
        } else if distinct < 12 {
            "common"
        } else {
            "eligible"
        };
        let mut digest = Sha256::new();
        digest.update(b"sdk-fingerprints/1\0");
        digest.update((n as u64).to_le_bytes());
        digest.update(&body.pattern);
        for reference in &body.refs {
            digest.update((reference.len() as u64).to_le_bytes());
            digest.update(reference.as_bytes());
        }
        result.insert(
            name.to_string(),
            Fingerprint {
                rva: start,
                extent,
                raw: hash(raw),
                normalized: format!("{:x}", digest.finalize()),
                fixed,
                instructions,
                refs: body.refs,
                class,
                pattern: body.pattern,
                mask: body.mask,
            },
        );
    }
    Ok(result)
}
