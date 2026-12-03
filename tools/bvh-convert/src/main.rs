//! bvh-convert: standalone prototype for the PS5 retail baked BVH4 resources (`*.zbdr`, "PSR_BVHL").
//! Reads a decoded resource (virtual segment + physical segment), validates the parts of the layout that are
//! verified (see target/handoff-bvh4-format.md), and writes the neutral `BVHN` container.
//! It does NOT emit triangles: the blob carries no vertex data (see the handoff); the geometry sections are
//! reserved with status `absent` so a later join with the geometry pack can fill them without a format change.
use std::{env, fs, io::Read, process::ExitCode};

mod sha256;

const MAGIC: &[u8; 8] = b"PSR_BVHL";

#[derive(Debug, Default, Clone)]
pub struct Parsed {
    pub len: usize,
    pub phys_base: usize,      // offset of "PSR_BVHL" = size of the virtual segment
    pub vptrs: [u64; 8],       // virtual-segment pointer words at 0x00..0x40 (0x5000_0000 = virtual, 0x6000_0000 = physical)
    pub name_hash: u64,        // u64 at 0x40
    pub xform: [f32; 12],      // three 16-byte rows at 0x50/0x60/0x70 (xyz + pad)
    pub vflags: [u8; 2],       // bytes at 0x88/0x89
    pub data_size: u32,        // u32 at 0xa0 (physical bytes in use, rounded to 0x100)
    pub aux_size: u32,         // u32 at 0xa4
    pub magic_f32: f32,        // +0x08
    pub size_a: u64,           // +0x10 (physical bytes in use)
    pub flags: u32,            // +0x18
    pub size_b: u64,           // +0x28 (end of non-zero payload)
    pub cnt_sum: u32,          // +0x58
    pub w60: u64,              // +0x60 (unknown)
    pub cnt_a: u32,            // +0x68
    pub geom_count: u32,       // +0x6c
    pub cnt_b: u32,            // +0x7c
    pub list_bytes: u32,       // +0x8c (== 8*cnt_sum)
    pub n90: u32,              // +0x90
    pub n94: u32,              // +0x94
    pub bounds: [f32; 6],      // +0x98 min xyz, max xyz
}

fn u32at(d: &[u8], o: usize) -> u32 { u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) }
fn u64at(d: &[u8], o: usize) -> u64 { u64::from_le_bytes(d[o..o + 8].try_into().unwrap()) }
fn f32at(d: &[u8], o: usize) -> f32 { f32::from_bits(u32at(d, o)) }

pub fn parse(d: &[u8]) -> Result<Parsed, String> {
    if d.len() < 0x200 { return Err("too short".into()); }
    let mut base = None;
    let mut o = 0x40;
    while o + 8 <= d.len().min(0x800) { if &d[o..o + 8] == MAGIC { base = Some(o); break; } o += 8; }
    let b = base.ok_or("PSR_BVHL magic not found in first 0x800 bytes")?;
    if d.len() < b + 0xc0 { return Err("physical header truncated".into()); }
    let mut p = Parsed { len: d.len(), phys_base: b, ..Default::default() };
    for i in 0..8 { p.vptrs[i] = u64at(d, i * 8); }
    p.name_hash = u64at(d, 0x40);
    for r in 0..3 { for c in 0..3 { p.xform[r * 4 + c] = f32at(d, 0x50 + r * 16 + c * 4); } p.xform[r * 4 + 3] = f32at(d, 0x50 + r * 16 + 12); }
    p.vflags = [d[0x88], d[0x89]];
    p.data_size = u32at(d, 0xa0); p.aux_size = u32at(d, 0xa4);
    p.magic_f32 = f32at(d, b + 0x08);
    p.size_a = u64at(d, b + 0x10); p.flags = u32at(d, b + 0x18); p.size_b = u64at(d, b + 0x28);
    p.cnt_sum = u32at(d, b + 0x58); p.w60 = u64at(d, b + 0x60); p.cnt_a = u32at(d, b + 0x68);
    p.geom_count = u32at(d, b + 0x6c); p.cnt_b = u32at(d, b + 0x7c); p.list_bytes = u32at(d, b + 0x8c);
    p.n90 = u32at(d, b + 0x90); p.n94 = u32at(d, b + 0x94);
    for i in 0..6 { p.bounds[i] = f32at(d, b + 0x98 + 4 * i); }
    Ok(p)
}

/// Returns a list of (check name, ok, detail). Only checks that the sample evidence supports.
pub fn validate(d: &[u8], p: &Parsed) -> Vec<(String, bool, String)> {
    let b = p.phys_base;
    let phys = d.len() - b;
    let mut v = vec![];
    let mut add = |n: &str, ok: bool, s: String| v.push((n.to_string(), ok, s));
    add("virtual pointers in range", [0usize,1,3,4,5,6,7].iter().all(|&i| { let x = p.vptrs[i]; x == 0 || (matches!(x >> 28, 5 | 6) && (x & 0x0fff_ffff) < d.len() as u64) }), format!("{:x?}", p.vptrs));
    add("cnt_sum == cnt_a + cnt_b", p.cnt_sum == p.cnt_a + p.cnt_b, format!("{} vs {}+{}", p.cnt_sum, p.cnt_a, p.cnt_b));
    add("list_bytes == 8*cnt_sum", p.list_bytes as u64 == 8 * p.cnt_sum as u64, format!("{} vs {}", p.list_bytes, 8 * p.cnt_sum as u64));
    add("size_b <= size_a <= data_size <= physical", p.size_b <= p.size_a && p.size_a <= p.data_size as u64 && (p.data_size as usize) <= phys, format!("{:#x} {:#x} {:#x} {:#x}", p.size_b, p.size_a, p.data_size, phys));
    add("bounds finite & min<=max", p.bounds.iter().all(|x| x.is_finite()) && (0..3).all(|i| p.bounds[i] <= p.bounds[3 + i]), format!("{:?}", p.bounds));
    add("transform finite", p.xform.iter().all(|x| x.is_finite()), format!("{:?}", &p.xform[..]));
    let tail_ok = d[(b + p.size_b as usize).min(d.len())..].iter().all(|&x| x == 0);
    add("zero tail after size_b", tail_ok, String::new());
    add("magic float 0x3cd39e36", p.magic_f32.to_bits() == 0x3cd39e36, format!("{:#x}", p.magic_f32.to_bits()));
    v
}

// ---------------- neutral container ----------------
// BVHN v1 (LE): magic "BVHN", u16 version, u16 header_size(=96), u64 source_len, [u8;32] source_sha256,
// u8 source_kind (1 = ps5 bvh4 zbdr), u8[3] pad, u32 flags, u32 section_count, u32 label_len, u32 pad, [u8;..] label
// -> fixed 96-byte header then label, then section table (32 B each: tag[4], u32 status, u64 off, u64 len, u32 stride, u32 count),
// then payloads (8-byte aligned). status: 0 absent (reserved), 1 raw/opaque, 2 decoded.
const TAGS: [&str; 13] = ["META", "BNDS", "XFRM", "VHDR", "RAWP", "NODE", "PRIM", "FANV", "OPAQ", "INST", "GEOR", "TRIS", "PGRP"];

pub fn write_bvhn(d: &[u8], p: &Parsed, label: &str) -> Vec<u8> {
    let b = p.phys_base;
    let mut meta = String::new();
    use std::fmt::Write;
    let _ = write!(meta, "phys_base={:#x}\nname_hash={:#018x}\nflags={:#x}\ncnt_a={}\ncnt_b={}\ngeom_count={}\nsize_a={:#x}\nsize_b={:#x}\nw60={:#x}\nn90={}\nn94={}\n", p.phys_base, p.name_hash, p.flags, p.cnt_a, p.cnt_b, p.geom_count, p.size_a, p.size_b, p.w60, p.n90, p.n94);
    let mut secs: Vec<(&str, u32, Vec<u8>, u32, u32)> = vec![];
    secs.push(("META", 2, meta.into_bytes(), 1, 0));
    secs.push(("BNDS", 2, p.bounds.iter().flat_map(|x| x.to_le_bytes()).collect(), 24, 1));
    secs.push(("XFRM", 2, p.xform.iter().flat_map(|x| x.to_le_bytes()).collect(), 48, 1));
    secs.push(("VHDR", 1, d[..b].to_vec(), 1, b as u32));
    secs.push(("RAWP", 1, d[b..b + (p.size_b as usize).min(d.len() - b)].to_vec(), 1, 0));
    for t in &TAGS[5..] { secs.push((t, 0, vec![], 0, 0)); }
    match bvh_convert::bvh4_prims::decode(&d[b..]) {
        Ok(list) => {
            for s in list.bvhn_sections() {
                if let Some(slot) = secs.iter_mut().find(|row| row.0 == s.tag) {
                    *slot = (s.tag, 2, s.bytes, s.stride, s.count);
                }
            }
        }
        Err(reason) => eprintln!("{label}: no decoded PRIM/PGRP ({reason:?}); retaining RAWP"),
    }
    let hdr = 96usize; let tbl = secs.len() * 32;
    let mut off = (hdr + label.len() + tbl + 7) & !7;
    let mut table = vec![]; let mut payload = vec![];
    for (tag, st, data, stride, count) in &secs {
        let o = if data.is_empty() { 0 } else { off };
        table.extend_from_slice(tag.as_bytes()); table.extend_from_slice(&st.to_le_bytes());
        table.extend_from_slice(&(o as u64).to_le_bytes()); table.extend_from_slice(&(data.len() as u64).to_le_bytes());
        table.extend_from_slice(&stride.to_le_bytes());
        let c = if *tag == "RAWP" { (data.len()) as u32 } else if *count == 0 { data.len() as u32 } else { *count };
        table.extend_from_slice(&c.to_le_bytes());
        if !data.is_empty() { payload.extend_from_slice(data); while payload.len() % 8 != 0 { payload.push(0); } off += (data.len() + 7) & !7; }
    }
    let mut out = vec![];
    out.extend_from_slice(b"BVHN"); out.extend_from_slice(&1u16.to_le_bytes()); out.extend_from_slice(&96u16.to_le_bytes());
    out.extend_from_slice(&(d.len() as u64).to_le_bytes()); out.extend_from_slice(&sha256::sha256(d));
    out.push(1); out.extend_from_slice(&[0, 0, 0]); out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(secs.len() as u32).to_le_bytes()); out.extend_from_slice(&(label.len() as u32).to_le_bytes());
    out.resize(hdr, 0); out.extend_from_slice(label.as_bytes());
    out.extend_from_slice(&table);
    while out.len() % 8 != 0 { out.push(0); }
    out.extend_from_slice(&payload);
    // content hash of everything above, appended as the trailer
    let h = sha256::sha256(&out); out.extend_from_slice(&h);
    out
}

/// Sample-only member walker for concat packs: slots at 0x20000 + k*0x40000, raw deflate at slot+16.
/// Production extraction must use the RPF9 TOC (see handoff). Returns (offset, decoded bytes).
fn scan_concat(path: &str, max: usize) -> std::io::Result<Vec<(u64, Vec<u8>)>> {
    use std::io::{Seek, SeekFrom};
    let mut f = fs::File::open(path)?;
    let len = f.metadata()?.len();
    let mut out = vec![];
    let mut base = 0x60000u64;
    while base < len && out.len() < max && base < 0x4000_0000 {
        f.seek(SeekFrom::Start(base))?;
        let mut buf = vec![0u8; 0x40000.min((len - base) as usize)];
        f.read_exact(&mut buf)?;
        if buf[..64].iter().any(|&x| x != 0) {
            if let Ok(r) = miniz_oxide::inflate::decompress_to_vec_with_limit(&buf[16..], 16 << 20) {
                if r.len() >= 0x200 && parse(&r).is_ok() { out.push((base, r)); }
            }
        }
        base += 0x40000;
    }
    Ok(out)
}

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }

fn report(d: &[u8], label: &str) -> bool {
    match parse(d) {
        Err(e) => { println!("{label}: PARSE FAIL {e}"); false }
        Ok(p) => {
            let v = validate(d, &p);
            let ok = v.iter().all(|x| x.1);
            println!("{label}: len={:#x} phys_base={:#x} flags={:#x} geoms={} cnt={}+{}={} bounds={:?} {}", p.len, p.phys_base, p.flags, p.geom_count, p.cnt_a, p.cnt_b, p.cnt_sum, p.bounds, if ok { "OK" } else { "FAIL" });
            for (n, o, s) in v { if !o { println!("   FAIL {n}: {s}"); } }
            ok
        }
    }
}

fn main() -> ExitCode {
    let a: Vec<String> = env::args().collect();
    let cmd = a.get(1).map(|s| s.as_str()).unwrap_or("");
    match cmd {
        "parse" => { let mut ok = true; for f in &a[2..] { ok &= report(&fs::read(f).unwrap(), f); } if ok { ExitCode::SUCCESS } else { ExitCode::from(1) } }
        "convert" => {
            let d = fs::read(&a[2]).unwrap(); let p = parse(&d).unwrap();
            let o = write_bvhn(&d, &p, &a[2]); fs::write(&a[3], &o).unwrap();
            println!("wrote {} bytes, source sha256 {}", o.len(), hex(&sha256::sha256(&d))); ExitCode::SUCCESS
        }
        "scan-concat" => {
            let max: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(8);
            let outdir = a.get(4);
            let m = scan_concat(&a[2], max).unwrap(); let mut ok = true;
            for (off, d) in &m { ok &= report(d, &format!("{}@{:#x}", a[2], off)); if let Some(od) = outdir { fs::create_dir_all(od).unwrap(); fs::write(format!("{od}/m_{off:x}.bin"), d).unwrap(); } }
            println!("members: {}", m.len()); if ok && !m.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) }
        }
        "selftest" => { println!("sha256(abc)={}", hex(&sha256::sha256(b"abc"))); ExitCode::SUCCESS }
        _ => { eprintln!("usage: bvh-convert parse <res.bin>.. | convert <res.bin> <out.bvhn> | scan-concat <concat.rpf> [max] [outdir] | selftest"); ExitCode::from(2) }
    }
}
