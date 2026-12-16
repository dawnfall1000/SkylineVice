//! Source-pinned CS124 N1 adapter. This is a transform, not a replacement shader.
//! All arithmetic/control flow is lowered by the shared sv-shader owner. Only
//! the proven mixed-word load and native table index convention are changed.
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use sv_shader::{ResourcePath, decode::Enc};

pub(crate) const VERSION: u32 = 1;
pub(crate) const TEXTURELESS_VERSION: u32 = 2;
/// Native-only semantic, never read through title heap memory. Stride is12.
pub(crate) fn remap_path() -> ResourcePath {
    ResourcePath::user(2, 0x10000)
}

const CODE_SHA: [u8; 32] = [
    0xbd, 0x31, 0x83, 0xe0, 0xb4, 0xe1, 0x03, 0xef, 0xa4, 0xe9, 0x81, 0xa4, 0x2f, 0x15, 0xf5, 0xc4,
    0x9f, 0xa4, 0x4a, 0xb6, 0xc7, 0x82, 0x75, 0xf3, 0x81, 0xfb, 0xb3, 0xa1, 0x8e, 0x31, 0x50, 0x76,
];

pub(crate) struct Transformed {
    pub code: Vec<u8>,
    /// Original -> transformed instruction boundary (for source auditing).
    pub pcs: BTreeMap<u32, u32>,
}
/// Exact source digest also proves s100..103 unused: static operand census of
/// all1999 decoded instructions has ordinary SGPRs at most95. EXEC flow and
/// VCC waterfall grouping stay stock; the two VCC_LO descriptor-index shifts
/// get the native zero-based index. These bytes are ONLY lowered to SPIR-V:
/// source waitcnt/prefetch metadata is not valid for executing the edited RDNA.
pub(crate) fn transform(source: &[u8]) -> Result<Transformed> {
    transform_variant(source, false)
}
pub(crate) fn transform_variant(source: &[u8], textureless: bool) -> Result<Transformed> {
    ensure!(
        source.len() == 12240 && super::digest::sha256(source) == CODE_SHA,
        "CS124 N1 transform only admits pinned original source"
    );
    let p = sv_shader::decode::decode_program_general(source)?;
    let at = |pc: u32, words: &[u32]| -> Result<()> {
        let i = p
            .ins
            .iter()
            .find(|i| i.pc == pc)
            .context("CS124 source PC missing")?;
        ensure!(
            &i.w[..usize::from(i.nw)] == words,
            "CS124 source width/word check at {pc:x}"
        );
        Ok(())
    };
    // The sorted ordinal v74 loads N1+0x10 into v19..22. Bits 31:30
    // of v21 (N1+0x18) select the light type, independently of texture ID.
    at(0x1684, &[0xe0382010, 0x800e134a])?;
    at(0x169c, &[0xbec4047e])?; // save EXEC in s68:69
    at(0x16a0, &[0xbf8c3f72])?; // wait for v21
    at(0x16a4, &[0x2c382a9e])?; // v28 = v21 >> 30
    at(0x16a8, &[0x7da43882])?; // type 2
    at(0x16ac, &[0xbf88012b])?; // execz -> 1B5C
    at(0x1b5c, &[0xbefe0444])?; // restore EXEC before the shared load
    at(0x1b60, &[0xe0342030, 0x800e284a])?;
    // Only type 1 lanes enter the query and five 2D samples below.
    at(0x1bd4, &[0x7da43881])?; // exec &= v28 == 1
    at(0x1bd8, &[0xbf880208])?; // execz -> 23FC
    at(0x23fc, &[0xbefe0444])?; // restore EXEC for subsequent types
    at(0x1d70, &[0x365050ff, 0x00ffffff])?;
    for pc in [0x22a4, 0x2320] {
        at(pc, &[0x8f6a856a])?;
    }
    for pc in [0x22a8, 0x2324] {
        at(pc, &[0xf42c081a, 0xd4000000])?;
    }
    // Pin query and all five samples, including both NSA forms.
    for (pc, word) in [
        (0x22b4, 0xf0380308),
        (0x2330, 0xf0900708),
        (0x2338, 0xf090070a),
        (0x2344, 0xf090070a),
        (0x2350, 0xf090070a),
        (0x235c, 0xf0900708),
    ] {
        ensure!(
            p.ins
                .iter()
                .any(|i| i.pc == pc && i.enc == Enc::MIMG && i.w[0] == word),
            "CS124 native array sample/query path differs at {pc:x}"
        );
    }
    ensure!(
        !p.ins.iter().any(|i| matches!(
            i.name,
            "s_getpc_b64" | "s_setpc_b64" | "s_swappc_b64" | "s_call_b64"
        )),
        "CS124 adapter does not relocate PC-relative code/data"
    );
    // Synthetic descriptor load from an explicitly bound native ResourcePath.
    // s_load_dwordx4 s[100:103], s[2:3], 0x10000. It is never executed on RDNA.
    let mut out = if textureless {
        vec![]
    } else {
        vec![0xf4081901, 0xfa010000]
    };
    let mut pcs = BTreeMap::new();
    for i in &p.ins {
        pcs.insert(i.pc, u32::try_from(out.len() * 4)?);
        match i.pc {
            // v41 still loads exactly numeric N1+34. v40 comes from the
            // texture0_plus_one word of the sorted ordinal's12-byte sidecar.
            0x1b60 if textureless => out.extend([0xe0302034, 0x800e294a, 0x7e500280]), // numeric34; v_mov_b32 v40,0
            0x1b60 => out.extend([0xe0302034, 0x800e294a, 0xe0302000, 0x8019284a]),
            // Every source texture is absent: specialize the exact absence
            // branch, not the title gate. The original restore at23F4 stays.
            0x1fe0 if textureless => out.push(0xbf820000),
            // Presence/grouping stays in plus-one space. Only the scalar
            // descriptor-fetch index becomes zero-based AFTER its branch.
            0x22a4 | 0x2320 if !textureless => out.extend([0x80ea816a, i.w[0]]), // s_sub_u32 vcc_lo,vcc_lo,1
            _ => out.extend_from_slice(&i.w[..usize::from(i.nw)]),
        }
    }
    let end = p.ins.last().context("empty CS124")?;
    let source_end = end.pc + u32::from(end.nw) * 4;
    pcs.insert(source_end, u32::try_from(out.len() * 4)?);
    // Relocate every direct relative branch from its original target. A branch
    // to the mixed-load/shift PC reaches the inserted prefix, not its tail.
    for i in &p.ins {
        if i.enc == Enc::SOPP && (i.name == "s_branch" || i.name.starts_with("s_cbranch_")) {
            let target = i64::from(i.pc) + 4 + i64::from(i.w[0] as i16) * 4;
            let target = *pcs
                .get(&u32::try_from(target)?)
                .context("CS124 branch not an instruction boundary")?;
            let pc = pcs[&i.pc];
            let delta = (i64::from(target) - i64::from(pc) - 4) / 4;
            let delta = i16::try_from(delta).context("CS124 relocated branch out of range")?;
            out[pc as usize / 4] = (i.w[0] & 0xffff0000) | u32::from(delta as u16);
        }
    }
    if textureless {
        let pc = pcs[&0x1fe0];
        let target = pcs[&0x23f4];
        let delta = i16::try_from((i64::from(target) - i64::from(pc) - 4) / 4)?;
        out[pc as usize / 4] = 0xbf820000 | u32::from(delta as u16);
    }
    let mut code: Vec<u8> = out.into_iter().flat_map(u32::to_le_bytes).collect();
    code.extend_from_slice(&source[source_end as usize..]);
    let transformed = sv_shader::decode::decode_program_general(&code)?;
    ensure!(
        transformed.ins.len() == p.ins.len() + if textureless { 1 } else { 4 },
        "CS124 N1 instruction cardinality changed"
    );
    Ok(Transformed { code, pcs })
}

/// The remap is a native transport table, not a packed record. Validate every
/// present ordinal against the exact sampled table before uploading bytes.
pub(crate) fn remap_bytes(
    rows: &[super::super::interface::LightResourceRemap],
    count: u32,
) -> Result<Vec<u8>> {
    ensure!(
        rows.len() <= 384 && count <= 0x00ffffff,
        "CS124 remap domain exceeds original capacity"
    );
    let mut out = Vec::with_capacity(rows.len() * 12);
    for r in rows {
        ensure!(
            r.texture0_plus_one <= count,
            "CS124 remap points outside leased native image table"
        );
        for w in [
            r.texture0_plus_one,
            r.texture1_plus_one,
            r.resource2_plus_one,
        ] {
            out.extend_from_slice(&w.to_le_bytes());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_lighting::interface::LightResourceRemap;
    #[test]
    #[ignore = "parent-only original shader archive static fixture; no GPU"]
    fn cs124_original_selected_shader_variants() {
        use std::io::{Read, Seek, SeekFrom};
        let archive = std::env::var("SKYLINEVICE_LIGHTING_SOURCE_ARCHIVE")
            .expect("original shaders.rpf path required");
        let mut f = std::fs::File::open(archive).unwrap();
        f.seek(SeekFrom::Start(147610958)).unwrap();
        let mut sga = vec![0; 16 + 304 + 12240];
        f.read_exact(&mut sga).unwrap();
        assert_eq!(&sga[..8], b"sgaProg\0");
        let header = &sga[16..320];
        let code = &sga[320..];
        let pin = super::super::PINS
            .iter()
            .find(|p| (p.0, p.1) == (5, 124))
            .unwrap();
        assert_eq!(super::super::digest::sha256(header), pin.2);
        let original = sv_shader::decode::decode_program_general(code).unwrap();
        for textureless in [false, true] {
            let native = transform_variant(code, textureless).unwrap();
            let decoded = sv_shader::decode::decode_program_general(&native.code).unwrap();
            let first = decoded
                .ins
                .iter()
                .find(|i| i.pc == native.pcs[&0x1b60])
                .unwrap();
            assert_eq!(&first.w[..2], &[0xe0302034, 0x800e294a]);
            // Both variants move the type guard. Decode the relocated
            // displacement and enumerate the image operations it skips.
            let guard = decoded
                .ins
                .iter()
                .find(|i| i.pc == native.pcs[&0x1bd4])
                .unwrap();
            assert_eq!(guard.w[0], 0x7da43881);
            let branch = decoded.ins.iter().find(|i| i.pc == guard.pc + 4).unwrap();
            assert_eq!(branch.pc, native.pcs[&0x1bd8]);
            assert_eq!(branch.name, "s_cbranch_execz");
            let target =
                u32::try_from(i64::from(branch.pc) + 4 + i64::from(branch.w[0] as i16) * 4)
                    .unwrap();
            assert_eq!(target, native.pcs[&0x23fc]);
            let restore = decoded.ins.iter().find(|i| i.pc == target).unwrap();
            assert_eq!(restore.w[0], 0xbefe0444);
            let skipped: Vec<_> = decoded
                .ins
                .iter()
                .filter(|i| i.pc > branch.pc && i.pc < target && i.enc == Enc::MIMG)
                .map(|i| i.pc)
                .collect();
            assert_eq!(
                skipped,
                [0x22b4, 0x2330, 0x2338, 0x2344, 0x2350, 0x235c].map(|pc| native.pcs[&pc])
            );
            for i in original.ins.iter().filter(|i| i.enc == Enc::MIMG) {
                let kept = decoded
                    .ins
                    .iter()
                    .find(|j| j.pc == native.pcs[&i.pc])
                    .unwrap();
                assert_eq!(&kept.w[..usize::from(kept.nw)], &i.w[..usize::from(i.nw)]);
            }
            for i in original.ins.iter().filter(|i| {
                i.enc == Enc::SOPP && (i.name == "s_branch" || i.name.starts_with("s_cbranch_"))
            }) {
                let old_target = (i64::from(i.pc) + 4 + i64::from(i.w[0] as i16) * 4) as u32;
                let kept = decoded
                    .ins
                    .iter()
                    .find(|j| j.pc == native.pcs[&i.pc])
                    .unwrap();
                let new_target = (i64::from(kept.pc) + 4 + i64::from(kept.w[0] as i16) * 4) as u32;
                assert_eq!(new_target, native.pcs[&old_target]);
            }
            let input = sv_shader::fxdb::extracted_stage_input(
                sv_shader::StageKey {
                    family: 5,
                    ordinal: 124,
                },
                header,
                &native.code,
                None,
            )
            .unwrap();
            let lowered = sv_shader::lower(&input, &Default::default()).unwrap();
            assert_eq!(lowered.workgroup, Some([8, 6, 1]));
            assert_eq!(
                lowered
                    .descriptors
                    .iter()
                    .filter(|d| d.source == remap_path())
                    .count(),
                usize::from(!textureless)
            );
            assert_eq!(
                lowered
                    .descriptors
                    .iter()
                    .filter(|d| matches!(
                        d.detail,
                        sv_shader::BindingDetail::RuntimeSampledImageArray { .. }
                    ))
                    .count(),
                usize::from(!textureless)
            );
            let check = sv_shader::harness::spvcheck::check_module(&lowered.spirv);
            assert!(check.ok(), "{:?}", check.errors);
        }
    }
    #[test]
    fn cs124_n1_refuses_unpinned_program_and_preserves_absence_domain() {
        assert!(transform(&[0; 12240]).is_err());
        let rows = [
            LightResourceRemap {
                texture0_plus_one: 0,
                texture1_plus_one: 17,
                resource2_plus_one: 31,
            },
            LightResourceRemap {
                texture0_plus_one: 2,
                texture1_plus_one: 0,
                resource2_plus_one: 0,
            },
        ];
        let b = remap_bytes(&rows, 2).unwrap();
        assert_eq!(b.len(), 24);
        assert_eq!(&b[..4], &0u32.to_le_bytes());
        assert_eq!(&b[12..16], &2u32.to_le_bytes());
        assert!(remap_bytes(&rows, 1).is_err());
    }
}
