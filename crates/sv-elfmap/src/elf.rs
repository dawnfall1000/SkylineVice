//! Minimal ELF64 reader for PS5 retail eboots (already unwrapped from SELF, VA-based dynamic).
use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const PT_LOAD: u32 = 1;
pub const PT_DYNAMIC: u32 = 2;
pub const PT_GNU_EH_FRAME: u32 = 0x6474_e550;

#[derive(Clone, Debug, serde::Serialize)]
pub struct Seg {
    pub idx: usize,
    pub ptype: u32,
    pub flags: u32,
    pub va: u64,
    pub off: u64,
    pub filesz: u64,
    pub memsz: u64,
}

#[derive(Clone, Debug)]
pub struct Rela {
    pub off: u64,
    pub typ: u32,
    pub sym: u32,
    pub addend: i64,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Import {
    pub slot: u64,
    pub nid: String,
    pub plt: u64,
}

pub struct Elf {
    pub data: Vec<u8>,
    pub sha256: String,
    pub entry: u64,
    pub phdrs: Vec<Seg>,
    pub loads: Vec<Seg>,
    pub dynamic: Vec<(i64, u64)>,
}

fn u16le(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes(b[o..o + 2].try_into().unwrap())
}
fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64le(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

pub fn sha256_hex(b: &[u8]) -> String {
    let d = Sha256::digest(b);
    d.iter().map(|x| format!("{x:02x}")).collect()
}

impl Elf {
    pub fn open(p: &Path) -> Result<Elf> {
        let data = std::fs::read(p).with_context(|| format!("read {}", p.display()))?;
        Elf::from_bytes(data)
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Elf> {
        if data.len() < 64 || &data[..4] != b"\x7fELF" || data[4] != 2 {
            bail!("not an ELF64 file (SELF containers must be unwrapped first)");
        }
        let entry = u64le(&data, 0x18);
        let phoff = u64le(&data, 0x20) as usize;
        let phentsize = u16le(&data, 0x36) as usize;
        let phnum = u16le(&data, 0x38) as usize;
        let mut phdrs = Vec::new();
        for i in 0..phnum {
            let o = phoff + i * phentsize;
            phdrs.push(Seg {
                idx: i,
                ptype: u32le(&data, o),
                flags: u32le(&data, o + 4),
                off: u64le(&data, o + 8),
                va: u64le(&data, o + 16),
                filesz: u64le(&data, o + 32),
                memsz: u64le(&data, o + 40),
            });
        }
        let loads: Vec<Seg> = phdrs
            .iter()
            .filter(|s| s.ptype == PT_LOAD && s.memsz > 0)
            .cloned()
            .collect();
        let sha256 = sha256_hex(&data);
        let mut elf = Elf {
            data,
            sha256,
            entry,
            phdrs,
            loads,
            dynamic: vec![],
        };
        if let Some(d) = elf.phdrs.iter().find(|s| s.ptype == PT_DYNAMIC).cloned() {
            let mut o = d.off as usize;
            let end = (d.off + d.filesz) as usize;
            while o + 16 <= end {
                let t = u64le(&elf.data, o) as i64;
                let v = u64le(&elf.data, o + 8);
                if t == 0 {
                    break;
                }
                elf.dynamic.push((t, v));
                o += 16;
            }
        }
        Ok(elf)
    }

    pub fn dyn_tag(&self, t: i64) -> Option<u64> {
        self.dynamic.iter().find(|(k, _)| *k == t).map(|(_, v)| *v)
    }

    pub fn file_off(&self, va: u64, n: u64) -> Option<usize> {
        for s in &self.loads {
            if va >= s.va && va + n <= s.va + s.filesz {
                return Some((s.off + va - s.va) as usize);
            }
        }
        None
    }

    pub fn read(&self, va: u64, n: usize) -> Option<&[u8]> {
        self.file_off(va, n as u64).map(|o| &self.data[o..o + n])
    }

    pub fn seg_of(&self, va: u64) -> Option<&Seg> {
        self.loads
            .iter()
            .find(|s| va >= s.va && va < s.va + s.memsz)
    }

    pub fn is_exec(&self, va: u64) -> bool {
        self.seg_of(va).map(|s| s.flags & 1 != 0).unwrap_or(false)
    }

    pub fn exec_segs(&self) -> Vec<Seg> {
        self.loads
            .iter()
            .filter(|s| s.flags & 1 != 0)
            .cloned()
            .collect()
    }

    pub fn image_end(&self) -> u64 {
        self.loads.iter().map(|s| s.va + s.memsz).max().unwrap_or(0)
    }

    /// Dynamic relocations (DT_RELA) and PLT relocations (DT_JMPREL), VA-addressed tables.
    pub fn relas(&self, plt: bool) -> Vec<Rela> {
        let (tab, sz) = if plt {
            (self.dyn_tag(23), self.dyn_tag(2))
        } else {
            (self.dyn_tag(7), self.dyn_tag(8))
        };
        let (Some(tab), Some(sz)) = (tab, sz) else {
            return vec![];
        };
        let Some(b) = self.read(tab, sz as usize) else {
            return vec![];
        };
        b.chunks_exact(24)
            .map(|c| {
                let info = u64le(c, 8);
                Rela {
                    off: u64le(c, 0),
                    typ: info as u32,
                    sym: (info >> 32) as u32,
                    addend: u64le(c, 16) as i64,
                }
            })
            .collect()
    }

    pub fn sym_name(&self, sym: u32) -> Option<String> {
        let symtab = self.dyn_tag(6)?;
        let strtab = self.dyn_tag(5)?;
        let strsz = self.dyn_tag(10)?;
        let ent = self.read(symtab + sym as u64 * 24, 24)?;
        let name = u32le(ent, 0) as u64;
        if name >= strsz {
            return None;
        }
        let s = self.read(strtab + name, (strsz - name) as usize)?;
        let n = s.iter().position(|&c| c == 0)?;
        Some(String::from_utf8_lossy(&s[..n]).into_owned())
    }

    /// PLT/JUMP_SLOT imports with their NID strings (`nid#lib#module`).
    pub fn imports(&self) -> Vec<Import> {
        self.relas(true)
            .iter()
            .map(|r| Import {
                slot: r.off,
                nid: self
                    .sym_name(r.sym)
                    .unwrap_or_else(|| format!("sym{}", r.sym)),
                plt: 0,
            })
            .collect()
    }

    /// Function ranges from PT_GNU_EH_FRAME (.eh_frame_hdr binary search table + FDE pc ranges).
    pub fn eh_functions(&self) -> Result<Vec<(u64, u64)>> {
        let Some(h) = self.phdrs.iter().find(|s| s.ptype == PT_GNU_EH_FRAME) else {
            return Ok(vec![]);
        };
        let hva = h.va;
        let hb = self
            .read(hva, h.filesz as usize)
            .context("eh_frame_hdr not file-backed")?;
        if hb[0] != 1 {
            bail!("eh_frame_hdr version {}", hb[0]);
        }
        let (ptr_enc, cnt_enc, tab_enc) = (hb[1], hb[2], hb[3]);
        let mut cur = 4usize;
        let _eh_frame = self.read_enc(hb, &mut cur, ptr_enc, hva, hva)?;
        let count = self.read_enc(hb, &mut cur, cnt_enc, hva, hva)?;
        let mut out = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let loc = self.read_enc(hb, &mut cur, tab_enc, hva, hva)?;
            let fde = self.read_enc(hb, &mut cur, tab_enc, hva, hva)?;
            match self.fde_range(fde) {
                Ok((b, r)) => {
                    if b != loc {
                        bail!("FDE {fde:#x} pc_begin {b:#x} != table {loc:#x}");
                    }
                    out.push((b, r));
                }
                Err(e) => bail!("FDE {fde:#x}: {e}"),
            }
        }
        Ok(out)
    }

    fn read_enc(
        &self,
        b: &[u8],
        cur: &mut usize,
        enc: u8,
        base_va: u64,
        datarel: u64,
    ) -> Result<u64> {
        if enc == 0xff {
            return Ok(0);
        }
        let field_va = base_va + *cur as u64;
        let v: i64 = match enc & 0x0f {
            0x00 | 0x04 => {
                let v = u64le(b, *cur) as i64;
                *cur += 8;
                v
            }
            0x01 => uleb(b, cur) as i64,
            0x02 => {
                let v = u16le(b, *cur) as i64;
                *cur += 2;
                v
            }
            0x03 => {
                let v = u32le(b, *cur) as i64;
                *cur += 4;
                v
            }
            0x09 => sleb(b, cur),
            0x0a => {
                let v = u16le(b, *cur) as i16 as i64;
                *cur += 2;
                v
            }
            0x0b => {
                let v = u32le(b, *cur) as i32 as i64;
                *cur += 4;
                v
            }
            0x0c => {
                let v = u64le(b, *cur) as i64;
                *cur += 8;
                v
            }
            x => bail!("pointer encoding {x:#x}"),
        };
        Ok(match enc & 0x70 {
            0x00 => v as u64,
            0x10 => (field_va as i64 + v) as u64,
            0x30 => (datarel as i64 + v) as u64,
            x => bail!("pointer application {x:#x}"),
        })
    }

    fn fde_range(&self, fde: u64) -> Result<(u64, u64)> {
        let hdr = self.read(fde, 8).context("fde")?;
        let len = u32le(hdr, 0) as u64;
        let cie_ptr = u32le(hdr, 4) as u64;
        let b = self.read(fde, (len + 4) as usize).context("fde body")?;
        let cie = fde + 4 - cie_ptr;
        let enc = self.cie_fde_enc(cie)?;
        let mut cur = 8usize;
        let begin = self.read_enc(b, &mut cur, enc, fde, 0)?;
        let range = self.read_enc(b, &mut cur, enc & 0x0f, fde, 0)?;
        Ok((begin, range))
    }

    fn cie_fde_enc(&self, cie: u64) -> Result<u8> {
        let hdr = self.read(cie, 4).context("cie")?;
        let len = u32le(hdr, 0) as usize;
        let b = self.read(cie, len + 4).context("cie body")?;
        let mut cur = 9usize; // len(4) id(4) version(1)
        let aug_end = cur + b[cur..].iter().position(|&c| c == 0).context("aug")?;
        let aug = b[cur..aug_end].to_vec();
        cur = aug_end + 1;
        let _ = uleb(b, &mut cur);
        let _ = sleb(b, &mut cur);
        if b[8] == 1 {
            cur += 1
        } else {
            let _ = uleb(b, &mut cur);
        }
        let mut enc = 0u8;
        if aug.first() == Some(&b'z') {
            let _ = uleb(b, &mut cur);
            for &c in &aug[1..] {
                match c {
                    b'R' => {
                        enc = b[cur];
                        cur += 1;
                    }
                    b'L' => {
                        cur += 1;
                    }
                    b'P' => {
                        let pe = b[cur];
                        cur += 1;
                        let _ = self.read_enc(b, &mut cur, pe & 0x7f, cie, 0)?;
                    }
                    b'S' | b'B' => {}
                    _ => bail!("aug {}", c as char),
                }
            }
        }
        Ok(enc)
    }
}

pub fn uleb(b: &[u8], cur: &mut usize) -> u64 {
    let (mut r, mut s) = (0u64, 0u32);
    loop {
        let c = b[*cur];
        *cur += 1;
        if s < 64 {
            r |= ((c & 0x7f) as u64) << s;
        }
        s += 7;
        if c & 0x80 == 0 {
            return r;
        }
    }
}

pub fn sleb(b: &[u8], cur: &mut usize) -> i64 {
    let (mut r, mut s) = (0i64, 0u32);
    loop {
        let c = b[*cur];
        *cur += 1;
        if s < 64 {
            r |= ((c & 0x7f) as i64) << s;
        }
        s += 7;
        if c & 0x80 == 0 {
            if s < 64 && c & 0x40 != 0 {
                r |= -1i64 << s;
            }
            return r;
        }
    }
}
