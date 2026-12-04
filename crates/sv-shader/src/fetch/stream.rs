//! Recognise the embedded stream fetch by its values, not by shader ID.
//!
//! The ordinary engine declaration path (ELF 0012B247..0012B364) converts
//! each semantic to its FXDB slot and writes its stream, routing, format and
//! byte offset to W. That path clears W[26]; no inherited format, remapped
//! layout or instance divisor is admitted by the native declaration resolver.
//! The shader may select either hardware index in its stock code. We prove
//! that the ordinary declaration arm selects the unmodified VertexID,
//! then replace that arm and its data dependencies with a Vulkan attribute.
use super::{Fetch, FetchSource, component, nop};
use crate::api::StageInput;
use crate::cfg::{self, Cfg};
use crate::decode::{Enc, Inst, Program, Src, src9};
use crate::regs::Access;
use crate::vs_inputs::access;
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Value {
    #[default]
    Unknown,
    K(u32),
    User(u32),
    Attr(u8),
    ShiftedAttr(u8),
    StreamOffset(u8),
    Bits(u8, u32),
    Format(u8),
    RouteIndex(u8),
    Patch(u8, usize, u8), // slot, descriptor load, terms present (1=old high bits, 2=format, 4=route)
    Descriptor(u8, usize, u8), // slot, descriptor load, dword number
    Patched(u8, usize),
    IndexMask(u8, usize, bool), // slot, EXEC version, upper half
}

const ROUTE_LOW: u32 = 0x022c0204;
const ROUTE_HIGH: u32 = 0x0fac03ac;
const EXEC: u32 = 126;

struct Scan {
    s: [Value; 128],
    v_index: [Option<(u8, usize, usize)>; 256],
    vertex_id: bool, // v5 still holds the vertex ABI value
    scc: Value,
    exec: usize,
}

#[derive(Clone, Copy)]
struct Load {
    slot: u8,
    components: u8,
    dst: u32,
    mux: usize,
}

#[derive(Default)]
struct Found {
    loads: BTreeMap<usize, Load>,
    removable: BTreeSet<usize>,
    stream_reads: BTreeSet<usize>,
}

fn bits(slot: u8, control: u32) -> Value {
    match control {
        0x1001a | 0x70007 | 0x20005 | 0x0c000e => Value::Bits(slot, control),
        _ => Value::Unknown,
    }
}

fn or_patch(a: Value, b: Value) -> Value {
    use Value::*;
    match (a, b) {
        (Patch(s, d, terms), Format(t)) | (Format(t), Patch(s, d, terms))
            if s == t && terms & 2 == 0 =>
        {
            Patch(s, d, terms | 2)
        }
        (Patch(s, d, terms), Bits(t, 0x04_00)) | (Bits(t, 0x04_00), Patch(s, d, terms))
            if s == t && terms & 4 == 0 =>
        {
            Patch(s, d, terms | 4)
        }
        _ => Unknown,
    }
}

impl Scan {
    fn raw(&self, i: &Inst, field: u32) -> Value {
        match src9(field, i.lit()) {
            Ok(Src::K(lo, _)) => Value::K(lo),
            Ok(Src::S(s)) => self.s[s as usize],
            _ => Value::Unknown,
        }
    }

    fn step(
        &mut self,
        found: &mut Found,
        i: &Inst,
        idx: usize,
        vertex_table: u32,
        attr_table: u32,
    ) {
        use Value::*;
        let [w, w1, ..] = i.w;
        let mut a = access(i);
        if i.name == "s_lshl4_add_u32" {
            if let Some(a) = &mut a {
                a.scc_write = true;
            }
        }
        let mut scc = Unknown;
        let mut s_out = [Unknown; 16];
        let mut v_out = None;
        let mut d = ((w >> 16) & 127) as usize;
        let x = self.raw(i, w & 255);
        let y = self.raw(i, (w >> 8) & 255);
        let mut is_stream_read = false;
        // Only ordinary SMEM pointers with two undisturbed user dwords.
        if i.enc == Enc::SMEM && i.nw == 2 && w & (1 << 14 | 1 << 16 | 1 << 17) == 0 {
            let base = ((w & 63) * 2) as usize;
            let has_root = |r| self.s[base] == User(r) && self.s[base + 1] == User(r + 1);
            let soff = w1 >> 25;
            let imm = w1 & 0x1f_ffff;
            d = ((w >> 6) & 127) as usize;
            let count = match i.name {
                "s_load_dword" => 1,
                "s_load_dwordx2" => 2,
                "s_load_dwordx4" => 4,
                "s_load_dwordx8" => 8,
                "s_load_dwordx16" => 16,
                _ => 0,
            };
            if count > 0
                && d + count as usize <= 106
                && has_root(attr_table)
                && soff == 125
                && imm % 4 == 0
                && imm / 4 + count <= 32
            {
                for j in 0..count {
                    s_out[j as usize] = Attr((imm / 4 + j) as u8);
                }
                is_stream_read = true;
            } else if count == 4 && d + 4 <= 106 && has_root(vertex_table) && imm == 0 {
                if let StreamOffset(slot) = self.s[soff as usize] {
                    for j in 0..4 {
                        s_out[j] = Descriptor(slot, idx, j as u8);
                    }
                    is_stream_read = true;
                }
            }
        } else {
            match (i.enc, i.name, x, y) {
                (Enc::SOP1, "s_mov_b32", K(k), _) => s_out[0] = K(k),
                (Enc::SOP2, "s_lshl_b32", Attr(s), K(4)) => s_out[0] = ShiftedAttr(s),
                (Enc::SOP2, "s_and_b32", ShiftedAttr(s), K(0x1f0))
                | (Enc::SOP2, "s_and_b32", K(0x1f0), ShiftedAttr(s)) => s_out[0] = StreamOffset(s),
                (Enc::SOP2, "s_bfe_u32", Attr(s), K(k)) => s_out[0] = bits(s, k),
                (Enc::SOP2, "s_lshl_b32", Bits(s, 0x70007), K(12)) => s_out[0] = Format(s),
                (Enc::SOP2, "s_lshl4_add_u32", Bits(s, 0x20005), K(0xc0000)) => {
                    s_out[0] = RouteIndex(s)
                }
                (Enc::SOP2, "s_bfe_u64", K(ROUTE_LOW), RouteIndex(s))
                    if (w & 255) < 105 && self.s[((w & 255) + 1) as usize] == K(ROUTE_HIGH) =>
                {
                    s_out[0] = Bits(s, 0x04_00); // 12-bit routing from the packed four-entry LUT
                    s_out[1] = K(0);
                }
                (Enc::SOP2, "s_and_b32", Descriptor(s, ld, 3), K(0xfff80000))
                | (Enc::SOP2, "s_and_b32", K(0xfff80000), Descriptor(s, ld, 3)) => {
                    s_out[0] = Patch(s, ld, 1)
                }
                (Enc::SOP2, "s_or_b32", a, b) => {
                    // The compiler can OR the route and format before OR'ing the high bits.
                    s_out[0] = match (a, b) {
                        (Bits(s, 0x04_00), Format(t)) | (Format(t), Bits(s, 0x04_00)) if s == t => {
                            Patch(s, usize::MAX, 6)
                        }
                        (Patch(s, ld, 1), Patch(t, usize::MAX, 6))
                        | (Patch(t, usize::MAX, 6), Patch(s, ld, 1))
                            if s == t =>
                        {
                            Patch(s, ld, 7)
                        }
                        _ => or_patch(a, b),
                    };
                }
                (Enc::SOPC, "s_cmp_eq_u32", v @ Bits(_, 0x1001a | 0x70007), K(0))
                | (Enc::SOPC, "s_cmp_eq_u32", K(0), v @ Bits(_, 0x1001a | 0x70007)) => scc = v,
                (Enc::SOP2, "s_cselect_b64", _, _) if w & 255 == EXEC && (w >> 8) & 255 == 128 => {
                    if let Bits(s, 0x1001a) = self.scc {
                        s_out[0] = IndexMask(s, self.exec, false);
                        s_out[1] = IndexMask(s, self.exec, true);
                    }
                }
                (Enc::SOP2, "s_cselect_b32", Descriptor(s, ld, 3), Patch(t, pd, 7))
                    if s == t && ld == pd && self.scc == Bits(s, 0x70007) =>
                {
                    s_out[0] = Patched(s, ld)
                }
                _ => {}
            }
        }
        // The native ordinary declaration has W[26] clear. The decoded
        // mux must select the original VertexID v5 on that arm; its other
        // input is not read for this restricted engine layout.
        if self.vertex_id && i.name == "v_cndmask_b32" {
            let mask = match i.enc {
                Enc::VOP2 if i.nw == 1 && (w & 0x1ffff) == (5 << 9) | 264 => Some(106),
                Enc::VOP3
                    if i.nw == 2
                        && w & !255 == 0xd501_0000
                        && w1 & 0xf803_ffff == 264 | 261 << 9 =>
                {
                    Some((w1 >> 18) & 511)
                }
                _ => None,
            };
            if let Some(m) = mask.filter(|&m| m < 127) {
                if let IndexMask(s, e, false) = self.s[m as usize] {
                    if e == self.exec && self.s[m as usize + 1] == IndexMask(s, e, true) {
                        let dst = if i.enc == Enc::VOP2 {
                            (w >> 17) & 255
                        } else {
                            w & 255
                        };
                        v_out = Some((dst as usize, s));
                    }
                }
            }
        }
        if i.enc == Enc::MUBUF && i.nw == 2 && w & !0xc0000 == 0xe000_2000 && w1 & 0x00e0_0000 == 0
        {
            let base = (((w1 >> 16) & 31) * 4) as usize;
            if let Patched(slot, ld) = self.s[base + 3]
                && let Some((index_slot, epoch, mux)) = self.v_index[(w1 & 255) as usize]
            {
                if self.s[base..base + 3]
                    == [
                        Descriptor(slot, ld, 0),
                        Descriptor(slot, ld, 1),
                        Descriptor(slot, ld, 2),
                    ]
                    && self.s[(w1 >> 24) as usize] == Bits(slot, 0x0c000e)
                    && index_slot == slot
                    && epoch == self.exec
                {
                    found.loads.insert(
                        idx,
                        Load {
                            slot,
                            components: ((w >> 18) & 3) as u8 + 1,
                            dst: (w1 >> 8) & 255,
                            mux,
                        },
                    );
                }
            }
        }
        let Some(a) = a else {
            self.s.fill(Unknown);
            self.v_index.fill(None);
            self.scc = Unknown;
            self.exec = idx + 1;
            self.vertex_id = false;
            return;
        };
        let pure_candidate =
            (is_stream_read || scc != Unknown || s_out.iter().any(|&v| v != Unknown))
                && a.swrite & ((1 << EXEC) | (1 << (EXEC + 1)) | (1 << 124)) == 0;
        if pure_candidate {
            found.removable.insert(idx);
        }
        if is_stream_read {
            found.stream_reads.insert(idx);
        }
        for r in 0..128 {
            if a.writes_s(r as u32) {
                self.s[r] = Unknown;
            }
        }
        for (r, value) in s_out.into_iter().enumerate() {
            if value != Unknown && d + r < 128 && a.writes_s((d + r) as u32) {
                self.s[d + r] = value;
            }
        }
        if a.scc_write {
            self.scc = scc;
        }
        if a.writes_s(EXEC) || a.writes_s(EXEC + 1) {
            self.exec = idx + 1;
        }
        // Remove a selected index after any possibly partial write as well.
        for (r, v) in self.v_index.iter_mut().enumerate() {
            if v.is_some() && may_write_v(i, &a, r as u32) {
                *v = None;
            }
        }
        self.vertex_id &= !may_write_v(i, &a, 5);
        if let Some((r, s)) = v_out {
            self.v_index[r] = Some((s, self.exec, idx));
        }
    }
}

fn may_write_v(i: &Inst, a: &Access, r: u32) -> bool {
    if a.writes_v(r) {
        return true;
    }
    let [w, w1, ..] = i.w;
    // These are may-defs: accumulators, partial VALU and unmodelled returns
    // must kill provenance even though Access cannot mark a full definition.
    let run = match i.enc {
        Enc::VOP1 | Enc::VOP2 if a.vwrite == [0; 2] => Some(((w >> 17) & 255, 2)),
        Enc::VOP3 if i.op >= 0x100 && a.vwrite == [0; 2] => Some((w & 255, 4)),
        Enc::VOP3P if a.vwrite == [0; 2] => Some((w & 255, 2)),
        Enc::MUBUF | Enc::MTBUF | Enc::MIMG if !i.name.contains("store") && a.vwrite == [0; 2] => {
            Some(((w1 >> 8) & 255, 5))
        }
        Enc::FLAT | Enc::DS if !i.name.contains("store") && a.vwrite == [0; 2] => {
            Some((w1 >> 24, 4))
        }
        _ => None,
    };
    let relative = i.name.contains("movrel") || i.name.contains("swaprel");
    relative || run.is_some_and(|(first, n)| (first..first + n).contains(&r))
}

// Track only untouched input roots and builtins across edges. All other
// recipe facts must be constructed inside one basic block, not guessed at joins.
fn entry_abi(prog: &Program, cfg: &Cfg, from: usize, roots: u128) -> Vec<(u128, bool)> {
    let mut entry = vec![(roots, true); cfg.blocks.len()];
    loop {
        let mut changed = false;
        for &b in &cfg.rpo {
            let block = &cfg.blocks[b];
            let mut out = entry[b];
            for i in &prog.ins[block.first.max(from)..=block.last] {
                let Some(a) = access(i) else {
                    out = (0, false);
                    break;
                };
                out.0 &= !a.swrite;
                out.1 &= !may_write_v(i, &a, 5);
            }
            for &n in &block.succ {
                let old = entry[n];
                entry[n].0 &= out.0;
                entry[n].1 &= out.1;
                changed |= entry[n] != old;
            }
        }
        if !changed {
            return entry;
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Live {
    s: u128,
    scc: bool,
}

impl Live {
    fn merge(&mut self, rhs: Self) {
        self.s |= rhs.s;
        self.scc |= rhs.scc;
    }
    fn transfer(&mut self, i: &Inst) {
        let Some(a) = access(i) else {
            *self = Self { s: !0, scc: true };
            return;
        };
        self.s = (self.s & !a.swrite) | a.sread;
        self.scc = (self.scc && !writes_scc(i, &a)) || a.scc_read;
    }
}

fn writes_scc(i: &Inst, a: &Access) -> bool {
    a.scc_write || i.name == "s_lshl4_add_u32"
}

fn exit_live(cfg: &Cfg, b: usize, entries: &[Live]) -> Live {
    let mut live = Live::default();
    for &n in &cfg.blocks[b].succ {
        live.merge(entries[n]);
    }
    live
}

fn block_live(prog: &Program, cfg: &Cfg, from: usize, removed: &BTreeSet<usize>) -> Vec<Live> {
    let mut entries = vec![Live::default(); cfg.blocks.len()];
    loop {
        let mut changed = false;
        for &b in cfg.rpo.iter().rev() {
            let block = &cfg.blocks[b];
            let mut live = exit_live(cfg, b, &entries);
            for idx in (block.first.max(from)..=block.last).rev() {
                if !removed.contains(&idx) {
                    live.transfer(&prog.ins[idx]);
                }
            }
            changed |= entries[b] != live;
            entries[b] = live;
        }
        if !changed {
            return entries;
        }
    }
}

fn dead_recipe(prog: &Program, cfg: &Cfg, from: usize, found: &Found) -> BTreeSet<usize> {
    let mut removed = BTreeSet::new();
    loop {
        let entry = block_live(prog, cfg, from, &removed);
        let count = removed.len();
        for &b in cfg.rpo.iter().rev() {
            let block = &cfg.blocks[b];
            let mut live = exit_live(cfg, b, &entry);
            for idx in (block.first.max(from)..=block.last).rev() {
                if removed.contains(&idx) {
                    continue;
                }
                let i = &prog.ins[idx];
                // The index mux is replaced by a VertexID move. This pass
                // removes only pure scalar recipe nodes, never vector defs.
                if found.removable.contains(&idx)
                    && access(i).is_some_and(|a| {
                        a.vwrite == [0; 2]
                            && a.swrite & live.s == 0
                            && !(writes_scc(i, &a) && live.scc)
                    })
                {
                    removed.insert(idx);
                } else {
                    live.transfer(i);
                }
            }
        }
        if removed.len() == count {
            return removed;
        }
    }
}

fn vertex_index_move(i: Inst) -> Inst {
    let dst = if i.enc == Enc::VOP2 {
        (i.w[0] >> 17) & 255
    } else {
        i.w[0] & 255
    };
    Inst {
        pc: i.pc,
        enc: Enc::VOP1,
        op: 1,
        nw: i.nw,
        name: "v_mov_b32",
        w: [0x7e00_0200 | (dst << 17) | 261, 0, 0, 0, 0],
    }
}

pub(super) fn prepare(input: &StageInput<'_>, prog: Program) -> Result<(Program, Vec<Fetch>)> {
    let (Some(v), Some(a)) = (input.direct_user_dwords[8], input.direct_user_dwords[10]) else {
        return Ok((prog, vec![]));
    };
    let (v, a) = (u32::from(v) + 8, u32::from(a) + 8);
    if input.wave32
        || input
            .register(crate::ngg::RSRC2_GS)
            .is_none_or(|r| (r >> 16) & 3 != 3)
        || v == a
        || v % 2 != 0
        || a % 2 != 0
        || v + 1 >= 106
        || a + 1 >= 106
        || v.max(a) + 1 >= 8 + u32::from(input.user_sgprs)
    {
        return Ok((prog, vec![]));
    }
    // This matcher rewrites indices to native vertex input. The biased ABI has
    // a shader-side index adjustment and does not prove that replacement exact.
    if crate::ngg_forms::biased(&prog).is_some() {
        return Ok((prog, vec![]));
    }
    let Some((_, last)) = crate::ngg::prologue(&prog) else {
        return Ok((prog, vec![]));
    };
    let cfg = cfg::build(&prog)?;
    if cfg.blocks[0].last < last
        || !cfg.blocks[0].pred.is_empty()
        || cfg.blocks.iter().any(|b| {
            prog.ins[b.first..=b.last].iter().any(|i| {
                i.name.starts_with("s_cmov")
                    || i.name.starts_with("s_set_gpr_idx")
                    || matches!(i.name, "s_setpc_b64" | "s_swappc_b64" | "s_call_b64")
            })
        })
    {
        return Ok((prog, vec![]));
    }
    let abi = entry_abi(&prog, &cfg, last + 1, (3 << v) | (3 << a));
    let mut found = Found::default();
    for &b in &cfg.rpo {
        let block = &cfg.blocks[b];
        let mut scan = Scan {
            s: [Value::Unknown; 128],
            v_index: [None; 256],
            vertex_id: abi[b].1,
            scc: Value::Unknown,
            exec: 0,
        };
        for r in [v, v + 1, a, a + 1] {
            if abi[b].0 >> r & 1 == 1 {
                scan.s[r as usize] = Value::User(r);
            }
        }
        for idx in block.first.max(last + 1)..=block.last {
            scan.step(&mut found, &prog.ins[idx], idx, v, a);
        }
    }
    if found.loads.is_empty() {
        return Ok((prog, vec![]));
    }
    let mut lowered = Program {
        ins: prog.ins.clone(),
        code_len: prog.code_len,
        stop: prog.stop.clone(),
    };
    let mut extra = BTreeMap::new();
    let mut slots: BTreeMap<u8, Fetch> = BTreeMap::new();
    for (&idx, load) in &found.loads {
        let Load {
            slot,
            components,
            dst,
            mux,
        } = *load;
        if dst + u32::from(components) > 256 {
            return Ok((prog, vec![]));
        }
        let fetch = Fetch {
            location: u32::from(slot),
            source: FetchSource::TableSlot(slot),
            components,
        };
        if slots.insert(slot, fetch).is_some_and(|old| old != fetch) {
            return Ok((prog, vec![]));
        }
        lowered.ins[mux] = vertex_index_move(prog.ins[mux]);
        let pc = lowered.ins[idx].pc;
        lowered.ins[idx] = component(pc, dst, fetch, 0);
        if components > 2 {
            extra.insert(idx, component(pc, dst, fetch, 2));
        }
    }
    let removed = dead_recipe(&lowered, &cfg, last + 1, &found);
    if !found.stream_reads.is_subset(&removed) {
        // The runtime layout words/console descriptors remain observable by
        // non-fetch code, or a separately unsupported fetch consumes them.
        // Roll the whole transaction back; reflection diagnoses the actual use.
        return Ok((prog, vec![]));
    }
    for idx in removed {
        ensure!(
            !found.loads.contains_key(&idx),
            "native fetch rewrite removed its result at {idx}"
        );
        lowered.ins[idx] = nop(&lowered.ins[idx]);
    }
    for (idx, i) in extra.into_iter().rev() {
        lowered.ins.insert(idx + 1, i);
    }
    Ok((lowered, slots.into_values().collect()))
}
