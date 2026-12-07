//! Alternate retail NGG entry points. Keep topology-producing shaders out of the
//! passthrough-to-vertex path; there is no per-vertex equivalent of their LDS
//! compaction and primitive export.
use crate::decode::{Enc, Inst, Program};

pub(crate) const COMPACTING_CONFIG: u32 = 0x0008_2030;

// Same allocation and hardware connectivity export as the unadjusted prologue,
// but two VALU operations first compute the ES indices from user dwords. The
// whole-wave EXEC at those operations covers every ES lane, and the final shift
// reinstates the ES mask. The two VALU writes must survive lowering.
const BIASED_PREFIX: [(u32, Option<u32>); 15] = [
    (0x9380_ff03, Some(0x0008_0008)), // GS thread count into s0
    (0xbefe_04c1, None),              // all lanes
    (0x8f6a_8c00, None),              // GS thread count << 12
    (0xd55d_0005, None),              // v_sad_u32 v5, USER, 0, v5 (second word checked separately)
    (0xd55d_0008, None),              // v_sad_u32 v8, USER, 0, v8
    (0x876b_ff03, Some(0x0000_00ff)), // ES thread count into vcc_hi
    (0x887c_6a6b, None),              // m0 = gs << 12 | es
    (0xbf80_0000, None),
    (0xbf90_0009, None),
    (0x81ea_00c0, None),
    (0x90fe_6ac1, None),
    (0xf800_0941, Some(0)), // unmodified hardware connectivity (v0)
    (0x81ea_6bc0, None),
    (0xbf8c_ff0f, None),
    (0x90fe_6ac1, None),
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Biased {
    pub(crate) first: usize,
    pub(crate) last: usize,
    pub(crate) vertex_src: u32,
    pub(crate) instance_src: u32,
}

pub(crate) fn biased(prog: &Program) -> Option<Biased> {
    let first = usize::from(
        prog.ins
            .first()
            .is_some_and(|i| i.name == "s_inst_prefetch"),
    );
    let ins = prog.ins.get(first..first + BIASED_PREFIX.len())?;
    for (j, (i, &(w0, w1))) in ins.iter().zip(&BIASED_PREFIX).enumerate() {
        if matches!(j, 3 | 4) {
            let dest = if j == 3 { 5 } else { 8 };
            let w1 = (256 + dest) << 18 | (128 << 9); // src2 = vDst; src1 = inline zero
            if i.enc != Enc::VOP3
                || i.name != "v_sad_u32"
                || i.nw != 2
                || i.w[0] != w0
                || i.w[1] & !511 != w1
                || !(8..106).contains(&i.vop3_src_raw(0))
            {
                return None;
            }
        } else if !super::ngg::words_match(i, (w0, w1)) {
            return None;
        }
    }
    Some(Biased {
        first,
        last: first + BIASED_PREFIX.len() - 1,
        vertex_src: ins[3].vop3_src_raw(0),
        instance_src: ins[4].vop3_src_raw(0),
    })
}

/// A verified passthrough prologue leaves native vertex lane EXEC in place.
/// The EXEC planner starts after it, with SCC=true, instead of trying to
/// represent its temporary console thread-count masks. `ngg::prove` still
/// checks metadata and the entry ABI before a module can be emitted.
pub(crate) fn projected_entry(prog: &Program) -> Option<usize> {
    let (_, last) = crate::ngg::prologue(prog)?;
    let cfg = crate::cfg::build(prog).ok()?;
    let entry = cfg.blocks.first()?;
    (entry.first == 0 && entry.last >= last && entry.pred.is_empty()).then_some(last + 1)
}

/// These prefix instructions may need intercepting before the ordinary ALU.
/// Outside a fully proved prefix their normal claimant still handles them.
pub(crate) fn claims(i: &Inst) -> bool {
    BIASED_PREFIX.iter().enumerate().any(|(j, &w)| {
        if matches!(j, 3 | 4) {
            i.enc == Enc::VOP3 && i.name == "v_sad_u32" && i.w[0] == w.0
        } else {
            super::ngg::words_match(i, w)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u32> {
        let mut words = Vec::new();
        for (j, (w0, w1)) in BIASED_PREFIX.into_iter().enumerate() {
            words.push(w0);
            words.extend(match j {
                3 => Some(0x0415_0012),
                4 => Some(0x0421_0013),
                _ => w1,
            });
        }
        words.push(0xbf81_0000);
        words
    }

    fn decode(words: &[u32]) -> Program {
        crate::decode::decode_program_general(
            &words
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .unwrap()
    }

    #[test]
    fn preserves_both_biased_index_operands_and_rejects_modified_connectivity() {
        let mut words = fixture();
        let p = decode(&words);
        let form = biased(&p).unwrap();
        assert_eq!(
            (form.first, form.last, form.vertex_src, form.instance_src),
            (0, 14, 18, 19)
        );
        let pos = words.iter().position(|&w| w == 0xf800_0941).unwrap();
        words[pos + 1] = 2;
        assert!(biased(&decode(&words)).is_none());
    }

    #[test]
    fn rejects_non_user_and_different_seed_operands() {
        let mut words = fixture();
        let src = words.iter().position(|&w| w == 0x0415_0012).unwrap();
        words[src] = 0x0415_0003; // merged_wave_info, not user data
        assert!(biased(&decode(&words)).is_none());
        words[src] = 0x0419_0012; // v6 instead of v5
        assert!(biased(&decode(&words)).is_none());
    }
}
