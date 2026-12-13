//! 032E6690 populates page constants and row IDs through 06444DE0.
//! Streamed records have no ordinary slot owner. Join them to the
//! selected item's live keyed texture entries, once per draw.
#[path = "terrain_named.rs"]
mod terrain_named;
use super::*;
use ash::vk::ImageViewType;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Texture {
    backing: usize,
    record: usize,
    token: usize,
}

fn read_texture(mem: &dyn TitleMemory, backing: usize) -> Result<Texture> {
    let record = mem.u64_at(field(backing, 0x28)?)? as usize;
    ensure!(
        record != 0,
        "terrain backing {backing:#x} lost its sampled record"
    );
    let token = mem.u64_at(field(record, 0x18)?)? as usize;
    Ok(Texture {
        backing,
        record,
        token,
    })
}

#[derive(Default)]
pub(in crate::native_geometry) struct TerrainTextures {
    snapshot: Option<HashMap<u32, Option<Texture>>>,
}

fn capture(mem: &dyn TitleMemory, item: usize) -> Result<HashMap<u32, Option<Texture>>> {
    let count = mem.u32_at(field(item, 0x8c0)?)? as usize;
    let table = mem.u64_at(field(item, 0x8c8)?)? as usize;
    let mut result = HashMap::new();
    if count == 0 {
        return Ok(result);
    }
    ensure!(table != 0, "terrain item {item:#x} missing texture table");
    let base = mem.global_ptr(HEAP_BASE as u32)?;
    let mut seen = HashSet::new();
    let mut bytes = [0; 0x210];
    for i in 0..count {
        let start = field(
            table,
            i.checked_mul(bytes.len())
                .context("terrain bucket overflow")?,
        )?;
        field(start, bytes.len())?;
        mem.read(start, &mut bytes)?;
        for (&control, entry) in bytes[..16].iter().zip(bytes[16..].chunks_exact(32)) {
            // 06444E45 matches seven-bit fingerprints. Deleted and
            // empty lanes cannot match, even if they retain old bytes.
            if control & 0x80 != 0 {
                continue;
            }
            let backing = u64::from_le_bytes(entry[16..24].try_into()?) as usize;
            if backing == 0 || !seen.insert(backing) {
                continue;
            }
            let texture = read_texture(mem, backing)?;
            if texture.token == 0 {
                continue;
            }
            let id = stock_heap_index(texture.token, base);
            result
                .entry(id)
                .and_modify(|v| *v = None)
                .or_insert(Some(texture));
        }
    }
    Ok(result)
}

impl TerrainTextures {
    fn lookup(
        &mut self,
        mem: &dyn TitleMemory,
        id: u32,
        owner: impl FnOnce() -> Result<usize>,
    ) -> Result<Texture> {
        if self.snapshot.is_none() {
            self.snapshot = Some(capture(mem, owner()?)?);
        }
        let table = self.snapshot.as_ref().unwrap();
        let texture = table
            .get(&id)
            .with_context(|| {
                format!(
                    "terrain T32 {id:#x} absent from {} item texture IDs",
                    table.len()
                )
            })?
            .with_context(|| format!("ambiguous terrain T32 {id:#x}"))?;
        ensure!(
            read_texture(mem, texture.backing)? == texture,
            "terrain T32 {id:#x} changed after publication"
        );
        Ok(texture)
    }

    pub(in crate::native_geometry) fn resolve(
        &mut self,
        mem: &dyn TitleMemory,
        image: usize,
        id: u32,
        ty: ImageViewType,
        owner: impl FnOnce() -> Result<usize>,
    ) -> Result<NativeBinding> {
        if let Some(target) = resolve_heap_index(image, id) {
            return terrain_image(image, id, ty, target);
        }
        // Only +164h addresses the array bank. Case 13 of 032E6690
        // selects this backing from the named registry independently.
        let t = if ty == ImageViewType::TYPE_2D_ARRAY {
            let backing = terrain_named::backing(mem)?.context("missing terrain named array")?;
            read_texture(mem, backing)?
        } else {
            self.lookup(mem, id, owner)?
        };
        let base = mem.global_ptr(HEAP_BASE as u32)?;
        let count = mem.u32_at(mem.global(HEAP_COUNT as u32))?;
        ensure!(
            id == stock_heap_index(t.token, base),
            "terrain heap changed for {id:#x}"
        );
        let binding = if id >= count {
            depth_images::dictionary_image(Some(t.backing), t.record, t.token, ty)?
        } else {
            ensure!(
                descriptor_address(base, count, id, HEAP_BASE, 5) == Some(t.token),
                "terrain T32 {id:#x} is not an exact slot"
            );
            depth_images::sample_material(image, t.record, MaterialView::Exact(ty))
                .with_context(|| format!("terrain T32 {id:#x} {t:x?}"))?
                .0
        };
        ensure!(
            read_texture(mem, t.backing)? == t,
            "terrain T32 {id:#x} changed during acquisition"
        );
        Ok(binding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn bucket_identity_and_rebinding() -> Result<()> {
        let mut m = FakeMemory::default();
        let item = 0x10000;
        let table = 0x20000;
        let backing = 0x30000;
        let record = 0x40000;
        let heap = 0x50000;
        m.put_u64(m.g(HEAP_BASE as u32), heap)?;
        m.put_u32(item + 0x8c0, 2)?;
        m.put_u64(item + 0x8c8, table as u64)?;
        m.put_u8(table, 0x80)?;
        m.put_u64(table + 32, 1)?;
        m.put_u8(table + 0x210 + 15, 0x7f)?;
        m.put_u64(table + 0x210 + 32 + 15 * 32, backing as u64)?;
        m.put_u64(backing + 40, record as u64)?;
        m.put_u64(record + 24, heap + 32 * 17)?;
        let mut textures = TerrainTextures::default();
        assert_eq!(textures.lookup(&m, 17, || Ok(item))?.record, record);
        assert!(textures.lookup(&m, 18, || unreachable!()).is_err());
        m.put_u64(record + 24, heap + 32 * 18)?;
        assert!(textures.lookup(&m, 17, || unreachable!()).is_err());
        m.put_u64(table + 64, (backing + 128) as u64)?;
        m.put_u64(backing + 128 + 40, (record + 128) as u64)?;
        m.put_u64(record + 128 + 24, heap + 32 * 18)?;
        assert!(
            TerrainTextures::default()
                .lookup(&m, 18, || Ok(item))
                .unwrap_err()
                .to_string()
                .contains("ambiguous")
        );
        Ok(())
    }
}
