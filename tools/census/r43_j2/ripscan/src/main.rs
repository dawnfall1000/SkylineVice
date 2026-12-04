// ripscan <elf> <lo_hex> <hi_hex>: positions p (VA) of a disp32 whose rip-relative target (p+4+extra, extra 0..=5)
// lands in [lo, hi). Candidates only; confirm with a disassembler.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let b = std::fs::read(&a[1]).unwrap();
    let lo = u64::from_str_radix(&a[2], 16).unwrap();
    let hi = u64::from_str_radix(&a[3], 16).unwrap();
    let phoff = u64::from_le_bytes(b[0x20..0x28].try_into().unwrap()) as usize;
    let phnum = u16::from_le_bytes(b[0x38..0x3a].try_into().unwrap()) as usize;
    for k in 0..phnum {
        let o = phoff + k * 56;
        let t = u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let fl = u32::from_le_bytes(b[o + 4..o + 8].try_into().unwrap());
        if t != 1 || fl & 1 == 0 { continue; }
        let off = u64::from_le_bytes(b[o + 8..o + 16].try_into().unwrap()) as usize;
        let va = u64::from_le_bytes(b[o + 16..o + 24].try_into().unwrap());
        let fs = u64::from_le_bytes(b[o + 32..o + 40].try_into().unwrap()) as usize;
        let seg = &b[off..off + fs];
        for p in 0..fs.saturating_sub(4) {
            let d = i32::from_le_bytes(seg[p..p + 4].try_into().unwrap()) as i64;
            let base = (va + p as u64 + 4) as i64 + d;
            for extra in 0..=4i64 {
                let t = (base + extra) as u64;
                if t >= lo && t < hi { println!("{:08X} {} {:08X}", va + p as u64, extra, t); }
            }
        }
    }
}
