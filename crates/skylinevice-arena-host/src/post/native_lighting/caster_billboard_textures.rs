//! 06509C70 resolves the three ordered texture keys before 06349693 checks the first.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use std::collections::HashSet;

const TREES: u32 = 0x0e55_6f70;
const SLOTS: u32 = 0x0e55_6f78;
const NODES: u32 = 0x0e55_6f80;
const BANKS: u32 = 0x0e56_07f0;
const REFERENCES: u32 = 0x0e76_f230;

fn element(base: usize, index: usize, stride: usize) -> Result<usize> {
    ensure!(base != 0, "missing billboard texture table");
    let start = index
        .checked_mul(stride)
        .and_then(|n| base.checked_add(n))
        .context("billboard texture address overflow")?;
    start
        .checked_add(stride)
        .context("billboard texture span overflow")?;
    Ok(start)
}

struct Node {
    keys: [u64; 4],
    slots: [u16; 4],
    last: usize,
    left: usize,
    right: usize,
}

struct Tree<'a> {
    m: &'a dyn TitleMemory,
    root: usize,
    nodes: usize,
    slots: usize,
}

impl Tree<'_> {
    fn node(&self, id: usize, visited: &mut HashSet<usize>) -> Result<Node> {
        ensure!(visited.insert(id), "repeated billboard texture node {id}");
        let mut bytes = [0; 48];
        self.m.read(element(self.nodes, id - 1, 48)?, &mut bytes)?;
        let last = usize::from(bytes[37]);
        ensure!(last < 4, "billboard texture node {id} last index {last}");
        let word = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let high = usize::from(bytes[36]);
        Ok(Node {
            keys: std::array::from_fn(|i| {
                u64::from_le_bytes(bytes[8 * i..8 * i + 8].try_into().unwrap())
            }),
            slots: std::array::from_fn(|i| word(38 + 2 * i)),
            last,
            left: usize::from(word(32)) | ((high & 3) << 16),
            right: usize::from(word(34)) | ((high & 12) << 14),
        })
    }

    // Missing slot or bank ends the key sequence. A nonresident reference in
    // direct mode still consumes the key and produces a null texture.
    fn reference(&self, slot: u16, require_resident: bool) -> Result<Option<usize>> {
        if slot == 0 || self.slots == 0 {
            return Ok(None);
        }
        let m = self.m;
        let handle = m.u32_at(element(self.slots, usize::from(slot - 1), 16)? + 4)?;
        if require_resident
            && (handle < 0x2000_0000
                || handle & 0x7f_ffff == 0
                || handle & 0x1c00_0000 == 0x1000_0000)
        {
            return Ok(None);
        }
        let bank = m.u64_at(element(
            m.global(BANKS),
            ((handle >> 15) & 255) as usize,
            8,
        )?)? as usize;
        if bank == 0 {
            return Ok(None);
        }
        let index = m.u16_at(element(bank, (handle & 0x7fff) as usize, 8)? + 6)?;
        let row = element(m.global_ptr(REFERENCES)?, usize::from(index), 16)?;
        if m.u8_at(row + 12)? == 0 || m.u8_at(row + 14)? == 0 {
            return Ok((!require_resident).then_some(0));
        }
        Ok(Some(row))
    }

    fn resident(&self) -> Result<bool> {
        let mut visited = HashSet::new();
        let mut stack = Vec::new();
        let mut next = self.root;
        loop {
            while next != 0 {
                let node = self.node(next, &mut visited)?;
                next = node.left;
                stack.push(node);
            }
            let Some(node) = stack.pop() else {
                return Ok(true);
            };
            for &slot in &node.slots[..=node.last] {
                if self.reference(slot, true)?.is_none() {
                    return Ok(false);
                }
            }
            next = node.right;
        }
    }

    fn lookup(&self, key: u64) -> Result<Option<usize>> {
        let mut visited = HashSet::new();
        let mut next = self.root;
        while next != 0 {
            let node = self.node(next, &mut visited)?;
            if key < node.keys[0] {
                next = node.left;
            } else if key > node.keys[node.last] {
                next = node.right;
            } else {
                let Some(i) = node.keys[..=node.last].iter().position(|&k| k == key) else {
                    return Ok(None);
                };
                return match self.reference(node.slots[i], false)? {
                    Some(0) => Ok(Some(0)),
                    Some(row) => Ok(Some(self.m.u64_at(row)? as usize)),
                    None => Ok(None),
                };
            }
        }
        Ok(None)
    }
}

pub(super) fn select(m: &dyn TitleMemory, row: usize) -> Result<[usize; 3]> {
    let mut out = [0; 3];
    let row = element(row, 0, 0x1c)?;
    let id = (m.u32_at(row + 0x18)? & 0x1fff_ffff) as usize;
    let trees = m.global_ptr(TREES)?;
    if id == 0 || trees == 0 {
        return Ok(out);
    }
    let entry = element(trees, id - 1, 16)?;
    let root = (m.u32_at(entry + 8)? & 0x3_ffff) as usize;
    if root == 0 {
        return Ok(out);
    }
    let tree = Tree {
        m,
        root,
        nodes: m.global_ptr(NODES)?,
        slots: m.global_ptr(SLOTS)?,
    };
    if m.u8_at(entry + 13)? & 1 == 0 && !tree.resident()? {
        return Ok(out);
    }
    for (i, dst) in out.iter_mut().enumerate() {
        let Some(texture) = tree.lookup(m.u64_at(row + 8 * i)?)? else {
            break;
        };
        *dst = texture;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    const ROW: usize = 0x10000;
    const ENTRY: usize = 0x20010;
    const ROOT: usize = 0x30000;
    const REFS: usize = 0x40000;
    const SLOT: usize = 0x50000;

    fn setup() -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u32(ROW + 0x18, 0xe000_0002)?;
        m.put_u64(m.g(TREES), (ENTRY - 16) as u64)?;
        m.put_u64(m.g(NODES), ROOT as u64)?;
        m.put_u64(m.g(SLOTS), SLOT as u64)?;
        m.put_u64(m.g(BANKS) + 8, 0x60000)?;
        m.put_u64(m.g(REFERENCES), REFS as u64)?;
        m.put_u32(ENTRY + 8, 0xfffc_0001)?;
        m.put_u32(ROOT + 32, 0x0003_0002)?;
        for (i, key) in [20, 10, 30].into_iter().enumerate() {
            m.put_u64(ROW + 8 * i, key)?;
            m.put_u64(ROOT + 48 * i, key)?;
            m.put_u8(ROOT + 48 * i + 38, i as u8 + 1)?;
            m.put_u32(SLOT + 16 * i + 4, 0x2000_8000 + i as u32)?;
            m.put_u8(0x60006 + 8 * i, i as u8)?;
            m.put_u64(REFS + 16 * i, 101 + i as u64)?;
            m.put_u32(REFS + 16 * i + 12, 0x10001)?;
        }
        Ok(m)
    }

    #[test]
    fn residency_checks_even_unrequested_children() -> Result<()> {
        let mut m = setup()?;
        assert_eq!(select(&m, ROW)?, [101, 102, 103]);
        m.put_u64(ROW + 16, 20)?;
        m.put_u8(REFS + 32 + 14, 0)?;
        assert_eq!(select(&m, ROW)?, [0; 3]);
        m.put_u8(ENTRY + 13, 1)?;
        assert_eq!(select(&m, ROW)?, [101, 102, 101]);
        m.put_u8(REFS + 12, 0)?;
        assert_eq!(select(&m, ROW)?, [0, 102, 0]);
        Ok(())
    }

    #[test]
    fn missing_key_slot_and_bank_preserve_the_prefix() -> Result<()> {
        let mut m = setup()?;
        m.put_u8(ENTRY + 13, 1)?;
        m.put_u64(ROW + 8, 11)?;
        assert_eq!(select(&m, ROW)?, [101, 0, 0]);
        m.put_u64(ROW + 8, 10)?;
        m.put_u8(ROOT + 48 + 38, 0)?;
        assert_eq!(select(&m, ROW)?, [101, 0, 0]);
        m.put_u8(ROOT + 48 + 38, 2)?;
        m.put_u32(SLOT + 20, 0x2001_0001)?;
        assert_eq!(select(&m, ROW)?, [101, 0, 0]);
        Ok(())
    }

    #[test]
    fn multiple_keys_and_packed_right_child() -> Result<()> {
        let mut m = setup()?;
        m.put_u64(ROOT + 8, 25)?;
        m.put_u8(ROOT + 37, 1)?;
        m.put_u8(ROOT + 40, 2)?;
        m.put_u64(ROW + 8, 25)?;
        m.put_u8(ROOT + 36, 4)?;
        let right = ROOT + 48 * 0x10002;
        m.put_u64(right, 30)?;
        m.put_u8(right + 38, 3)?;
        assert_eq!(select(&m, ROW)?, [101, 102, 103]);
        Ok(())
    }

    #[test]
    fn invalid_handles_differ_from_cycles_and_overflow() -> Result<()> {
        let mut m = setup()?;
        for h in [0x8001, 0x2000_0000, 0x3000_8001] {
            m.put_u32(SLOT + 20, h)?;
            assert_eq!(select(&m, ROW)?, [0; 3]);
        }
        m.put_u8(ROOT + 32, 1)?;
        assert!(select(&m, ROW).is_err());
        m.put_u8(ENTRY + 13, 1)?;
        assert!(select(&m, ROW).is_err());
        m.put_u64(m.g(NODES), u64::MAX)?;
        assert!(select(&m, ROW).is_err());
        m.put_u32(ROW + 0x18, 0)?;
        assert_eq!(select(&m, ROW)?, [0; 3]);
        Ok(())
    }
}
