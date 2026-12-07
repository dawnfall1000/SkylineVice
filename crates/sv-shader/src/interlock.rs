//! Exact retail POPS templates. Remove the console ticket wait and wave collision partition,
//! replacing them with raster-order pixel exclusion. Retain the lane-local RMW and its EXEC
//! policy. Do not interpret arbitrary hardware-register writes or SENDMSGs as interlocks.
use crate::api::{Stage, StageInput, fnv1a64};
use crate::decode::{Enc, Inst, Program, mnemonic_general};
use anyhow::{Result, ensure};

pub(crate) const BEGIN: u16 = 5364;
pub(crate) const END: u16 = 5365;
pub(crate) const ORDERED: u32 = 5366;
pub(crate) const PIXEL_CAP: u32 = 5378;

pub(crate) struct Section {
    pub begin: u32,
    pub end: u32,
}

// Fingerprint, s_endpgm, first ticket instruction, EXEC intersection, save, restore,
// first ticket-release instruction, SENDMSG. The body between save and restore is unmodified.
const TEMPLATES: &[(u32, u64, [u32; 7])] = &[
    (
        6359,
        0x322006befbd26823,
        [0x2dc, 0x1ec, 0x240, 0x25c, 0x2ac, 0x2b8, 0x2c8],
    ),
    (
        6360,
        0x565f7007cb2fa39e,
        [0x288, 0x1a4, 0x1fc, 0x220, 0x258, 0x268, 0x274],
    ),
    (
        6361,
        0x71ff6566e351661f,
        [0x640, 0x564, 0x5c8, 0x5e4, 0x618, 0x624, 0x62c],
    ),
    (
        6363,
        0xbcf25a2ef99ae32a,
        [0x388, 0x298, 0x2ec, 0x308, 0x358, 0x364, 0x374],
    ),
    (
        6364,
        0xca1991ee76118102,
        [0x370, 0x268, 0x2bc, 0x2e8, 0x344, 0x350, 0x35c],
    ),
    (
        6372,
        0x75b3f4bef947c81e,
        [0x28c, 0x1cc, 0x220, 0x240, 0x260, 0x270, 0x278],
    ),
    (
        6375,
        0x82d10e1800c742b3,
        [0x28c, 0x1cc, 0x220, 0x240, 0x260, 0x270, 0x278],
    ),
];

fn replace(i: &mut Inst, enc: Enc, op: u16, w: u32) {
    i.enc = enc;
    i.op = op;
    i.name = mnemonic_general(enc, op).expect("interlock rewrite opcode");
    i.w = [w, 0, 0, 0, 0];
    // Retain original instruction extent so branch PCs and encoded layout never move.
}

pub(crate) fn prepare(input: &StageInput<'_>, prog: &mut Program) -> Result<Option<Section>> {
    if !prog
        .ins
        .iter()
        .any(|i| i.name == "s_setreg_b32" && i.simm16() == 0x1019)
    {
        return Ok(None);
    }
    let &(_, hash, [endpgm, ticket, active, save, restore, release, message]) = TEMPLATES
        .iter()
        .find(|&&(id, _, _)| {
            input.stage == Stage::Pixel && input.key.family == 1 && input.key.ordinal == id
        })
        .ok_or_else(|| {
            anyhow::anyhow!("{}: unsupported POPS ticket/retirement template", input.key)
        })?;
    ensure!(
        input
            .code
            .get(..endpgm as usize + 4)
            .is_some_and(|c| fnv1a64(c) == hash),
        "{}: POPS instruction fingerprint mismatch",
        input.key
    );
    let ix = |pc| {
        prog.index_of(pc)
            .ok_or_else(|| anyhow::anyhow!("{}: missing POPS boundary {pc:#x}", input.key))
    };
    let (a, s, r, e) = (ix(active)?, ix(save)?, ix(restore)?, ix(release)?);
    let ticket = ix(ticket)?;
    let msg = ix(message)?;
    let and = prog.ins[a];
    let scratch = and.sdst7();
    let live = (and.w[0] >> 8) & 0x7f;
    let grass = input.key.ordinal == 6364;
    let ordered_body = prog.ins[s + 1].pc;
    let saved_exec = if grass { scratch } else { 106 }; // VCC is dead across the other six bodies.
    let pre = ticket
        + prog.ins[ticket..a]
            .iter()
            .rposition(|i| i.name == "s_cbranch_scc1")
            .ok_or_else(|| anyhow::anyhow!("{}: missing POPS poll exit", input.key))?
        + 1;
    for (idx, i) in prog.ins.iter_mut().enumerate() {
        if idx < ticket && i.name == "s_cbranch_execz" && i.branch_target() >= release {
            // An empty console wave used to jump straight to release. Vulkan requires the
            // interlock pair on every invocation; route it through the empty EXEC body.
            let rel = ((prog_pc_delta(i.pc, active)) / 4) as i16 as u16;
            i.w[0] = (i.w[0] & !0xffff) | u32::from(rel);
        }
        if (ticket..pre).contains(&idx)
            || idx == a
            || ((a + 1)..s).contains(&idx)
            || idx == r - 1
            || ((r + 1)..e).contains(&idx)
            || idx == msg
        {
            // 6360's v_mul and 6364's v_cmp precede the collision-mask walk and are not ticket ops.
            if !matches!(i.name, "v_mul_f32" | "v_cmp_ge_f32") {
                replace(i, Enc::SOPP, 0, 0xbf80_0000);
            }
        }
    }
    // Save full pre-body EXEC in the dead ticket scratch; use the exact-live intersection
    // for the body, even if a whole wave took the former release shortcut.
    if grass {
        // The grass variant has a second mask: NOR(s[4:5], NAND(exact, partition)).
        // Remove only the partition term, leaving exact & ~s[4:5].
        replace(&mut prog.ins[a], Enc::SOP2, 15, and.w[0]);
        replace(
            &mut prog.ins[s - 1],
            Enc::SOP2,
            21,
            0x8000_0000 | (21 << 23) | (106 << 16) | (4 << 8) | scratch,
        );
    }
    replace(
        &mut prog.ins[s],
        Enc::SOP1,
        36,
        0xbe80_0000 | (saved_exec << 16) | (36 << 8) | if grass { 106 } else { live },
    );
    replace(
        &mut prog.ins[r],
        Enc::SOP1,
        4,
        0xbe80_0000 | (126 << 16) | (4 << 8) | saved_exec,
    );
    Ok(Some(Section {
        begin: ordered_body,
        end: release,
    }))
}

fn prog_pc_delta(branch: u32, target: u32) -> i64 {
    i64::from(target) - (i64::from(branch) + 4)
}
