//! Self-test fixture: insert `pad` bytes of int3 into the executable segment at a function start `at`
//! and re-link everything that encodes a distance across the insertion (rel8/rel32 branches, rip-relative
//! operands, .eh_frame_hdr table, FDE pc_begin, RELATIVE relocation addends and their stored values,
//! entry, DT_INIT). Must fit in the slack before the next segment's file offset; no other segment moves.
use crate::elf::{Elf, PT_GNU_EH_FRAME};
use crate::scan::{Map, decode};
use anyhow::{Result, bail};

pub fn shift(elf: &Elf, map: &Map, at: u64, pad: u64) -> Result<Vec<u8>> {
    if !map.starts.contains_key(&at) {
        bail!("{at:#x} is not a function start");
    }
    let text = elf.exec_segs().into_iter().next().unwrap();
    let tend = text.va + text.filesz;
    let next_off = elf
        .loads
        .iter()
        .filter(|s| s.off > text.off)
        .map(|s| s.off)
        .min()
        .unwrap();
    if text.off + text.filesz + pad > next_off {
        bail!(
            "pad {pad:#x} exceeds slack {:#x}",
            next_off - text.off - text.filesz
        );
    }
    let mv = |v: u64| if v >= at && v < tend { v + pad } else { v };
    let mut out = elf.data.clone();
    let fo = |va: u64| (text.off + va - text.va) as usize;
    // 1. instruction fixups on the original layout (patch in `out` at the *old* offsets first)
    let mut fixed = 0usize;
    for f in &map.funcs {
        let d = decode(elf, f.va, f.size, f.src);
        let bytes = elf.read(f.va, f.size as usize).unwrap();
        for (k, &o) in d.insns.iter().enumerate() {
            let end = d.insns.get(k + 1).copied().unwrap_or(f.size) as usize;
            let a = f.va + o as u64;
            let next = f.va + end as u64;
            let ins = &bytes[o as usize..end];
            // masked spans inside this instruction are its relocatable fields
            let mut s = o as usize;
            while s < end {
                if d.mask[s] == 0 {
                    s += 1;
                    continue;
                }
                let mut e = s;
                while e < end && d.mask[e] != 0 {
                    e += 1;
                }
                let w = e - s;
                let old_rel: i64 = match w {
                    1 => ins[s - o as usize] as i8 as i64,
                    4 => {
                        i32::from_le_bytes(ins[s - o as usize..e - o as usize].try_into().unwrap())
                            as i64
                    }
                    _ => bail!("odd field width {w} at {a:#x}"),
                };
                let tgt = (next as i64 + old_rel) as u64;
                let new_rel = mv(tgt) as i64 - mv(next) as i64;
                if new_rel != old_rel {
                    let p = fo(f.va) + s;
                    match w {
                        1 => {
                            if new_rel < -128 || new_rel > 127 {
                                bail!("rel8 overflow at {a:#x}");
                            }
                            out[p] = new_rel as i8 as u8;
                        }
                        _ => out[p..p + 4].copy_from_slice(&(new_rel as i32).to_le_bytes()),
                    }
                    fixed += 1;
                }
                s = e;
            }
        }
    }
    eprintln!("synth: {fixed} operand fixups");
    // 2. move the text tail
    let (a, e) = (fo(at), fo(tend));
    let tail = out[a..e].to_vec();
    out[a + pad as usize..e + pad as usize].copy_from_slice(&tail);
    for b in &mut out[a..a + pad as usize] {
        *b = 0xcc;
    }
    // 3. program header sizes, entry
    let phoff = u64::from_le_bytes(out[0x20..0x28].try_into().unwrap()) as usize;
    let p = phoff + text.idx * 56;
    for o in [p + 32, p + 40] {
        let v = u64::from_le_bytes(out[o..o + 8].try_into().unwrap()) + pad;
        out[o..o + 8].copy_from_slice(&v.to_le_bytes());
    }
    let ent = mv(elf.entry);
    out[0x18..0x20].copy_from_slice(&ent.to_le_bytes());
    // 4. eh_frame_hdr table (datarel sdata4) and FDE pc_begin (pcrel sdata4)
    let h = elf
        .phdrs
        .iter()
        .find(|s| s.ptype == PT_GNU_EH_FRAME)
        .unwrap();
    let hb = elf.read(h.va, h.filesz as usize).unwrap();
    if hb[1] != 0x1b || hb[2] != 0x03 || hb[3] != 0x3b {
        bail!("unexpected eh_frame_hdr encodings {:x?}", &hb[..4]);
    }
    let count = u32::from_le_bytes(hb[8..12].try_into().unwrap()) as usize;
    for i in 0..count {
        let off = 12 + i * 8;
        let loc =
            (h.va as i64 + i32::from_le_bytes(hb[off..off + 4].try_into().unwrap()) as i64) as u64;
        let fde = (h.va as i64
            + i32::from_le_bytes(hb[off + 4..off + 8].try_into().unwrap()) as i64)
            as u64;
        let nl = (mv(loc) as i64 - h.va as i64) as i32;
        let fp = elf.file_off(h.va, 0).unwrap() + off;
        out[fp..fp + 4].copy_from_slice(&nl.to_le_bytes());
        // FDE pc_begin at fde+8, pcrel sdata4 (verified by eh_functions parse)
        let field = fde + 8;
        let ffo = elf.file_off(field, 4).unwrap();
        let cur = i32::from_le_bytes(elf.data[ffo..ffo + 4].try_into().unwrap()) as i64;
        if (field as i64 + cur) as u64 != loc {
            bail!("FDE {fde:#x} not pcrel sdata4");
        }
        out[ffo..ffo + 4].copy_from_slice(&((mv(loc) as i64 - field as i64) as i32).to_le_bytes());
    }
    // 5. RELATIVE relocations: addend and the stored pointer value
    let rela = elf.dyn_tag(7).unwrap();
    let mut n = 0;
    for (i, r) in elf.relas(false).iter().enumerate() {
        if r.typ != 8 {
            continue;
        }
        let t = r.addend as u64;
        if mv(t) == t {
            continue;
        }
        let ro = elf.file_off(rela + i as u64 * 24 + 16, 8).unwrap();
        out[ro..ro + 8].copy_from_slice(&mv(t).to_le_bytes());
        if let Some(co) = elf.file_off(r.off, 8) {
            let v = u64::from_le_bytes(elf.data[co..co + 8].try_into().unwrap());
            if v == t {
                out[co..co + 8].copy_from_slice(&mv(t).to_le_bytes());
            }
        }
        n += 1;
    }
    // 6. DT_INIT / DT_FINI style code pointers in the dynamic table
    if let Some(d) = elf.phdrs.iter().find(|s| s.ptype == crate::elf::PT_DYNAMIC) {
        let mut o = d.off as usize;
        while o + 16 <= (d.off + d.filesz) as usize {
            let t = i64::from_le_bytes(out[o..o + 8].try_into().unwrap());
            if t == 0 {
                break;
            }
            if t == 12 || t == 13 {
                let v = u64::from_le_bytes(out[o + 8..o + 16].try_into().unwrap());
                out[o + 8..o + 16].copy_from_slice(&mv(v).to_le_bytes());
            }
            o += 16;
        }
    }
    eprintln!(
        "synth: {n} relocations moved, entry {:#x} -> {ent:#x}",
        elf.entry
    );
    Ok(out)
}

/// Change one 8-bit immediate (xor 1) in the function containing each of `keys` (every `every`-th
/// distinct function), at least 32 bytes away from any key in it. Applied to a shifted image `out`
/// built by `shift(.., at, pad)`; returns the mutated function start VAs (old layout).
pub fn mutate(
    elf: &Elf,
    map: &Map,
    out: &mut [u8],
    keys: &[u64],
    every: usize,
    at: u64,
    pad: u64,
) -> Vec<u64> {
    use iced_x86::{Decoder, DecoderOptions, Instruction};
    use std::collections::BTreeMap;
    let text = elf.exec_segs().into_iter().next().unwrap();
    let tend = text.va + text.filesz;
    let mv = |v: u64| if v >= at && v < tend { v + pad } else { v };
    let mut by_func: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for &k in keys {
        if let Some(fi) = map.func_containing(k) {
            by_func.entry(map.funcs[fi].va).or_default().push(k);
        }
    }
    let mut done = vec![];
    for (n, (fva, ks)) in by_func.iter().enumerate() {
        if n % every != 0 {
            continue;
        }
        let f = &map.funcs[map.starts[fva]];
        let bytes = elf.read(f.va, f.size as usize).unwrap();
        let mut dec = Decoder::with_ip(64, bytes, f.va, DecoderOptions::NONE);
        let mut ins = Instruction::default();
        while dec.can_decode() {
            let pos = dec.position();
            dec.decode_out(&mut ins);
            let co = dec.get_constant_offsets(&ins);
            if ins.is_invalid() || !co.has_immediate() || co.immediate_size() != 1 {
                continue;
            }
            let a = f.va + (pos + co.immediate_offset()) as u64;
            if ks.iter().all(|&k| a.abs_diff(k) >= 32) {
                let o = (text.off + mv(a) - text.va) as usize;
                out[o] ^= 1;
                done.push(f.va);
                break;
            }
        }
    }
    done
}
