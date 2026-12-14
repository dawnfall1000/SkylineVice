//! Mesh 0-5136, bindings 8 and 17. The five material dwords feed T32
//! lookups through USER[0]+10h, in the shader's first-use order.
use super::{TitleMemory, depth_images};
use depth_images::MaterialView;
use crate::native_geometry::world_material::TAG_TABLE_VA;
use anyhow::{Context, Result, ensure};
use sv_prim::startup_default_cells::{
    HEAP_BASE, HEAP_COUNT, descriptor_address, resolve_heap_index, stock_heap_index,
};
use sv_prim::startup_reader_chokes::NativeBinding;

// 738/75C/774, 7C0/848/850 and 84C/868, 7C8/840/888 and 8A4/8B0.
const OFFSETS: [usize; 5] = [8, 16, 20, 0, 4];

pub(crate) struct Bank {
    pub(crate) record: [u8; 80],
    pub(crate) count: [u8; 4],
    pub(crate) ids: Vec<u32>,
    pub(crate) elements: Vec<NativeBinding>,
}

// Validate each title pointer before following the next producer field. Array
// indices below are bounded by the layout's byte count or the full u16 tag.
fn field(base: usize, offset: usize) -> Result<usize> {
    ensure!(base >= 0x10000, "invalid material pointer {base:#x}");
    let at = base.checked_add(offset).context("material address overflow")?;
    ensure!(at <= 0x7fff_ffff_fff8, "invalid material field address {at:#x}");
    Ok(at)
}

// 0854A0F3..0854A19F selects a view for each destination dword. Later
// assignments replace earlier ones, including null (the engine fallback).
#[derive(Clone, Copy, Debug)]
struct MaterialSource {
    record: usize,
    index: usize,
    tagged: Option<TaggedSource>,
}

#[derive(Clone, Copy, Debug)]
struct TaggedSource {
    object: usize,
    tag: u16,
    entry: usize,
    owner: usize,
}

fn source(
    mem: &dyn TitleMemory,
    material: usize,
    effect: usize,
    dest: usize,
) -> Result<MaterialSource> {
    let actual = mem.u64_at(field(material, 0)?)? as usize;
    ensure!(actual == effect, "material effect {actual:#x} differs from {effect:#x}");
    let layout = mem.u64_at(field(effect, 0)?)? as usize;
    let count = usize::from(mem.u8_at(field(layout, 1)?)?);
    let destinations = mem.u64_at(field(layout, 8)?)? as usize;
    let handles = mem.u64_at(field(material, 16)?)? as usize;
    let mut matched = None;
    for i in 0..count {
        let d = mem.u8_at(field(destinations, i)?)?;
        if d != 0xff && usize::from(d) == dest {
            matched = Some(i);
        }
    }
    let index = matched.context("no matching material destination")?;
    let handle = mem.u64_at(field(handles, index * 8)?)?;
    ensure!(handle != 0, "null handle at material index {index} uses engine fallback");
    const TAG: u64 = 1 << 63;
    if handle & TAG == 0 {
        return Ok(MaterialSource { record: handle as usize, index, tagged: None });
    }
    let object = (handle & !TAG) as usize;
    let tag = mem.u16_at(field(object, 6)?)?;
    let table = mem.global_ptr(TAG_TABLE_VA)?;
    let entry = field(table, 16 * usize::from(tag))?;
    let owner = mem.u64_at(entry)? as usize;
    let record = field(owner, 0x28).and_then(|at| mem.u64_at(at))
        .with_context(|| format!("tag={tag} owner={owner:#x}"))?;
    Ok(MaterialSource { record: record as usize, index, tagged: Some(TaggedSource { object, tag, entry, owner }) })
}

fn from_source<T>(
    mem: &dyn TitleMemory,
    material: usize,
    effect: usize,
    dest: usize,
    id: u32,
    sampled: impl FnOnce(usize) -> Result<T>,
    dictionary: impl FnOnce(Option<usize>, usize, usize) -> Result<T>,
) -> Result<T> {
    let MaterialSource { record, index, tagged } = source(mem, material, effect, dest)?;
    let owner = tagged.map(|t| t.owner);
    let resolve = || -> Result<T> {
        let token = mem.u64_at(field(record, 0x18)?)? as usize;
        let base = mem.global_ptr(HEAP_BASE as u32)?;
        let count = mem.u32_at(mem.global(HEAP_COUNT as u32))?;
        let computed = stock_heap_index(token, base);
        ensure!(computed == id,
            "token={token:#x} computed ID={computed:#x} does not match material ID={id:#x}");
        // 0854A19F..0854A1F1 also runs for mounted dictionary handles.
        // Their truncated dword verifies the payload but cannot identify a
        // view. Only the original record and a live issued token can do so.
        if id >= count {
            return dictionary(owner, record, token)
                .with_context(|| format!("material ID={id:#x} outside heap base={base:#x} count={count}"));
        }
        base.checked_add((id as usize) << 5).context("T32 address overflow")?;
        ensure!(descriptor_address(base, count, id, HEAP_BASE, 5) == Some(token),
            "token={token:#x} is not the exact T32 slot ID={id:#x} base={base:#x} count={count}");
        sampled(record).with_context(|| format!("token={token:#x} computed ID={computed:#x}"))
    };
    resolve().with_context(|| match tagged {
        Some(TaggedSource { object, tag, entry, owner }) => {
            // Diagnostics must not dereference an expired title allocation.
            let word = |at: usize| {
                let mut bytes = [0; 8];
                sv_core::startup_title_memory::read_title_memory(at as *const u8, &mut bytes)
                    .ok().map(|()| u64::from_le_bytes(bytes))
            };
            format!("tag owner={owner:#x} record={record:#x} source={index} tag={tag:#x} object={object:#x} key={:x?} entry={entry:#x} metadata={:x?}",
                word(object), word(entry + 8))
        }
        None => format!("direct record={record:#x} source={index}"),
    })
}

pub(crate) fn resolve(
    mem: &dyn TitleMemory,
    image: usize,
    material: usize,
    effect: usize,
    raw: &[u8; 80],
) -> Result<Bank> {
    dense(raw, mem.u32_at(mem.global(HEAP_COUNT as u32))?, |id, dest| {
        material_image(mem, image, material, effect, dest, id, ash::vk::ImageViewType::TYPE_2D)
    })
}

/// Shared T32 lookup. Match the live heap token and lease the native view
/// before the caller remaps any indices in its private record.
pub(in crate::native_geometry) fn material_image(
    mem: &dyn TitleMemory,
    image: usize,
    material: usize,
    effect: usize,
    dest: usize,
    id: u32,
    dimension: ash::vk::ImageViewType,
) -> Result<NativeBinding> {
    let (binding, _) = lookup_material(mem, image, material, effect, dest, id, MaterialView::Exact(dimension))?;
    Ok(binding)
}

/// For a verified gradient site, keep the selected shape together with
/// the same leased image that will be installed in the material bank.
pub(in crate::native_geometry) fn material_gradient_image(
    mem: &dyn TitleMemory,
    image: usize,
    material: usize,
    effect: usize,
    dest: usize,
    id: u32,
) -> Result<(NativeBinding, bool)> {
    lookup_material(mem, image, material, effect, dest, id, MaterialView::Gradient)
}

#[path = "terrain_textures.rs"]
mod terrain_textures;
pub(in crate::native_geometry) use terrain_textures::TerrainTextures;

pub(super) fn workspace_images<'a>(
    mem: &'a dyn TitleMemory, image: usize, ids: &[u32],
) -> Result<impl Fn(u32) -> Result<NativeBinding> + 'a> {
    let base = mem.global_ptr(HEAP_BASE as u32)?;
    let count = mem.u32_at(mem.global(HEAP_COUNT as u32))?;
    let token = move |id| descriptor_address(base, count, id, HEAP_BASE, 5);
    let tokens: Vec<_> = ids.iter().copied().filter_map(token).collect();
    let streamed = sv_prim::startup_prim_texfamily::streamed_descriptors(image, &tokens);
    Ok(move |id| {
        let ty = ash::vk::ImageViewType::TYPE_2D;
        let address = token(id).context("T32 outside active heap")?;
        let owner = streamed.get(&address);
        if let Some(target) = resolve_heap_index(image, id) {
            ensure!(owner.is_none() && target.token == address, "ambiguous workspace T32");
            return terrain_image(image, id, ty, target);
        }
        let (backing, record) = owner.copied().context("unpublished workspace T32")?
            .context("ambiguous streamed T32")?;
        let check = || -> Result<()> {
            ensure!(mem.global_ptr(HEAP_BASE as u32)? == base
                && mem.u64_at(field(backing, 0x28)?)? as usize == record
                && mem.u64_at(field(record, 0x18)?)? as usize == address,
                "streamed workspace T32 changed");
            Ok(())
        };
        check()?;
        let (binding, _) = depth_images::sample_material(image, record, MaterialView::Exact(ty))?;
        check()?;
        Ok(binding)
    })
}

fn terrain_image(image: usize, id: u32, ty: ash::vk::ImageViewType,
    target: sv_prim::startup_default_cells::HeapIndexTarget) -> Result<NativeBinding> {
    let (binding, _) = depth_images::sample_material(image, target.record, MaterialView::Exact(ty))?;
    ensure!(matches!(&binding, NativeBinding::Image { image, view, .. }
        if *view == target.view && *image == target.image.image), "stale terrain T32 {id:#x}");
    Ok(binding)
}

fn lookup_material(
    mem: &dyn TitleMemory,
    image: usize,
    material: usize,
    effect: usize,
    dest: usize,
    id: u32,
    expected: MaterialView,
) -> Result<(NativeBinding, bool)> {
    let sample = |record| {
        depth_images::sample_material(image, record, expected).map_err(|error| {
            match sv_prim::startup_prim_texfamily::streamed_view_diagnostic(image, record) {
                Some(detail) => error.context(detail),
                None => error,
            }
        })
    };
    let Some(target) = resolve_heap_index(image, id) else {
        return from_source(mem, material, effect, dest, id, sample, |owner, record, token| {
            // Mounted dictionaries never qualify for the streamed cube route.
            let dimension = match expected {
                MaterialView::Exact(dimension) => dimension,
                MaterialView::Gradient => ash::vk::ImageViewType::TYPE_2D,
            };
            let binding = depth_images::dictionary_image(owner, record, token, dimension)?;
            sv_core::startup_guard_log::observe_once("material dictionary view", dimension.as_raw() as u64, ||
                format!("material={material:#x} destination={dest} record={record:#x} token={token:#x} id={id:#x} {dimension:?}"));
            Ok((binding, false))
        }).with_context(|| format!("material={material:#x} destination={dest}"));
    };
    let (binding, cube) = sample(target.record)?;
    ensure!(
        matches!(&binding, NativeBinding::Image { image, view, .. }
            if *view == target.view && *image == target.image.image),
        "T32 record {:#x} no longer matches image {:?} view {:?}",
        target.record, target.image.image, target.view
    );
    Ok((binding, cube))
}

fn dense(raw: &[u8; 80], heap_count: u32, mut lookup: impl FnMut(u32, usize) -> Result<NativeBinding>) -> Result<Bank> {
    let source = OFFSETS.map(|at| u32::from_le_bytes(raw[at..at + 4].try_into().unwrap()));
    let mut record = *raw;
    let mut ids = Vec::with_capacity(OFFSETS.len());
    let mut elements = Vec::with_capacity(OFFSETS.len());
    for (index, (&at, id)) in OFFSETS.iter().zip(source).enumerate() {
        let slot = if let Some(slot) = ids.iter().position(|&prior| id < heap_count && prior == id) {
            slot
        } else {
            let binding = lookup(id, at / 4).with_context(|| format!(
                "depth T32 ids={source:x?} index={index} offset={at:#x} heap index={id:#x}"
            ))?;
            ids.push(id);
            elements.push(binding);
            elements.len() - 1
        };
        record[at..at + 4].copy_from_slice(&(slot as u32).to_le_bytes());
    }
    let count = (elements.len() as u32).to_le_bytes();
    Ok(Bank { record, count, ids, elements })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use ash::vk::{self, Handle};
    use sv_prim::startup_reader_chokes::ImageRole;
    use std::sync::Arc;

    const MATERIAL: usize = 0x10000;
    const EFFECT: usize = 0x20000;
    const HANDLES: usize = 0x50000;
    const HEAP: usize = 0x400000;

    fn fixture() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        mem.put_u64(MATERIAL, EFFECT as u64)?;
        mem.put_u64(EFFECT, 0x30000)?;
        mem.put_u8(0x30001, 4)?;
        mem.put_u64(0x30008, 0x40000)?;
        mem.write(0x40000, &[2, 0xff, 2, 5])?;
        mem.put_u64(MATERIAL + 16, HANDLES as u64)?;
        mem.put_u64(HANDLES, 0x60000)?;
        mem.put_u64(HANDLES + 16, 0x70000)?;
        mem.put_u64(0x70018, (HEAP + 32 * 9) as u64)?;
        mem.put_u64(mem.g(HEAP_BASE as u32), HEAP as u64)?;
        mem.put_u32(mem.g(HEAP_COUNT as u32), 10)?;
        Ok(mem)
    }

    fn streamed<T>(
        mem: &dyn TitleMemory, material: usize, effect: usize, dest: usize, id: u32,
        sampled: impl FnOnce(usize) -> Result<T>,
    ) -> Result<T> {
        from_source(mem, material, effect, dest, id, sampled,
            |_, _, _| anyhow::bail!("no matching dictionary publication"))
    }

    #[test]
    fn material_dictionary_requires_exact_record_and_token_even_for_equal_packed_ids() -> Result<()> {
        let mut mem = fixture()?;
        let base = 0x10042730e0;
        let token = 0x10c7c8c2610;
        mem.put_u64(mem.g(HEAP_BASE as u32), base)?;
        mem.put_u32(mem.g(HEAP_COUNT as u32), 131072)?;
        let id = 0xe3c327a9;
        let direct = |mem: &FakeMemory, id| from_source(mem, MATERIAL, EFFECT, 2, id,
            |_| panic!("dictionary token used as a heap slot"),
            |owner, record, actual| {
                ensure!(owner.is_none() && record == 0x70000 && actual == token as usize, "stale");
                Ok(record)
            });
        mem.put_u64(0x70018, token)?;
        assert_eq!(direct(&mem, id)?, 0x70000);
        assert!(direct(&mem, id + 1).is_err());
        mem.put_u64(0x70018, token + 1)?;
        assert!(direct(&mem, id).is_err());
        Ok(())
    }

    #[test]
    fn depth_bank_streamed_uses_last_match_and_exact_token() -> Result<()> {
        let mut mem = fixture()?;
        assert_eq!(streamed(&mem, MATERIAL, EFFECT, 2, 9, Ok)?, 0x70000);
        assert!(streamed(&mem, MATERIAL, EFFECT + 8, 2, 9, Ok).is_err());
        assert!(streamed(&mem, MATERIAL, EFFECT, 4, 9, Ok).is_err());
        mem.put_u64(0x70018, (HEAP + 32 * 9 + 1) as u64)?;
        assert!(streamed(&mem, MATERIAL, EFFECT, 2, 9, Ok).is_err());
        mem.put_u64(0x70018, (HEAP + 32 * 10) as u64)?;
        assert!(streamed(&mem, MATERIAL, EFFECT, 2, 10, Ok).is_err());
        mem.put_u64(HANDLES + 16, 0)?;
        assert!(source(&mem, MATERIAL, EFFECT, 2).is_err());
        Ok(())
    }

    #[test]
    fn depth_bank_streamed_follows_full_tag_index_and_reports_owner() -> Result<()> {
        let mut mem = fixture()?;
        mem.put_u64(HANDLES + 24, (1 << 63) | 0x80000)?;
        mem.write(0x80006, &0x8001u16.to_le_bytes())?;
        mem.put_u64(mem.g(TAG_TABLE_VA), 0x90000)?;
        mem.put_u64(0x90000 + 16 * 0x8001, 0xa0000)?;
        mem.put_u64(0xa0028, 0x70000)?;
        assert_eq!(streamed(&mem, MATERIAL, EFFECT, 5, 9, Ok)?, 0x70000);
        let err = streamed(&mem, MATERIAL, EFFECT, 5, 8, Ok).unwrap_err();
        let message = format!("{err:#}");
        assert!(message.contains("tag owner=0xa0000 record=0x70000"));
        assert!(message.contains("source=3 tag=0x8001 object=0x80000"));
        assert!(message.contains("token=0x400120 computed ID=0x9"));
        mem.put_u64(0xa0028, 0)?;
        assert!(streamed(&mem, MATERIAL, EFFECT, 5, 9, Ok).is_err());
        Ok(())
    }

    fn sample(id: u32) -> Result<NativeBinding> {
        Ok(NativeBinding::Image {
            owner: "fixture",
            role: ImageRole::Sampled,
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(u64::from(id)),
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D { width: 1, height: 1, depth: 1 },
            usage: vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(()),
        })
    }

    fn record() -> [u8; 80] {
        let mut bytes = std::array::from_fn(|i| (i + 1) as u8);
        for (at, id) in [(0, 2u32), (4, 9), (8, 9), (16, 5), (20, 2)] {
            bytes[at..at + 4].copy_from_slice(&id.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn depth_bank_rewrites_only_five_words_in_shader_order() -> Result<()> {
        let raw = record();
        let mut looked_up = Vec::new();
        let bank = dense(&raw, 10, |id, _| {
            looked_up.push(id);
            sample(id)
        })?;
        assert_eq!(looked_up, [9, 5, 2]);
        assert_eq!(bank.ids, looked_up);
        assert_eq!(bank.count, 3u32.to_le_bytes());
        assert_eq!(bank.elements.len(), 3);
        let mut expected = record();
        for (at, slot) in [(0, 2u32), (4, 0), (8, 0), (16, 1), (20, 2)] {
            expected[at..at + 4].copy_from_slice(&slot.to_le_bytes());
        }
        assert_eq!(bank.record, expected);
        assert_eq!(raw, record());
        Ok(())
    }

    #[test]
    fn dictionary_dwords_do_not_deduplicate_distinct_records() -> Result<()> {
        let bank = dense(&record(), 9, |_, dest| sample(dest as u32))?;
        assert_eq!(bank.ids, [9, 5, 2, 9]);
        assert_eq!(bank.count, 4u32.to_le_bytes());
        Ok(())
    }

    #[test]
    fn depth_bank_missing_heap_entry_reports_raw_indices() {
        let mut raw = record();
        raw[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        let err = dense(&raw, 10, |id, _| {
            ensure!(id != u32::MAX, "outside heap");
            sample(id)
        }).err().unwrap();
        let message = format!("{err:#}");
        assert!(message.contains("ids=[9, 5, ffffffff, 2, 9]"));
        assert!(message.contains("index=2 offset=0x14 heap index=0xffffffff"));
        assert!(message.contains("outside heap"));
    }
}
