//! 02349A02..02349A54 publishes row 22 resources after 01648150.
use crate::native_geometry::title_mem::TitleMemory;
use anyhow::{Context, Result, ensure};
use sv_prim::bind_tables::{BindTables, Bound, Route, SlotClass};

fn wrapped_texture(mem: &dyn TitleMemory, wrapper: usize) -> Result<usize> {
    ensure!(wrapper != 0, "missing row 22 resource wrapper");
    let address = wrapper.checked_add(8).context("row 22 wrapper address")?;
    address
        .checked_add(7)
        .context("row 22 wrapper pointer overflow")?;
    Ok(mem.u64_at(address)? as usize)
}

fn record(mem: &dyn TitleMemory, texture: usize) -> Result<usize> {
    if texture == 0 {
        return Ok(0);
    }
    let address = texture
        .checked_add(0x28)
        .context("row 22 resource view address")?;
    address
        .checked_add(7)
        .context("row 22 resource view overflow")?;
    Ok(mem.u64_at(address)? as usize)
}

// The title sees the primary token, which is an address of a native
// VkImageView. Neither it nor the adjacent fields are a guest wrapper.
pub(super) fn scene(index: usize, token: usize) -> Result<Bound> {
    use crate::startup_reader_chokes::{ImageRole, NativeBinding};
    use ash::vk;
    use std::sync::Arc;
    use sv_frame::startup_scene_registry::SCENE_TARGETS;
    let (generation, publication) = {
        let owners = SCENE_TARGETS
            .lock()
            .ok()
            .context("scene registry poisoned")?;
        let owner = owners[index]
            .as_ref()
            .with_context(|| format!("scene {index} unpublished"))?;
        ensure!(
            token != 0 && owner.publication[0] == token,
            "scene {index} primary {token:#x} mismatch"
        );
        (owner.output_generation, owner.resource_publication())
    };
    Ok(Bound::NativeSampledImage(Arc::new(move || {
        let owners = SCENE_TARGETS
            .lock()
            .ok()
            .context("scene registry poisoned")?;
        let owner = owners[index].as_ref().context("water scene retired")?;
        ensure!(
            owner.output_generation == generation
                && owner.resource_publication() == publication
                && owner.publication[0] == token,
            "water scene {index} changed before use"
        );
        let target = owner
            .target
            .targets()
            .first()
            .context("empty scene batch")?;
        let primary = target.primary();
        let (view, format, aspect, usage) = match index {
            13 => (
                target.primary(),
                vk::Format::R32_SFLOAT,
                vk::ImageAspectFlags::COLOR,
                0x88,
            ),
            19 => (
                target.primary(),
                vk::Format::R32G32_SFLOAT,
                vk::ImageAspectFlags::COLOR,
                0x88,
            ),
            26 => (
                target.primary(),
                vk::Format::R8_UINT,
                vk::ImageAspectFlags::COLOR,
                0x88,
            ),
            15 => (
                target.companion(),
                vk::Format::D32_SFLOAT,
                vk::ImageAspectFlags::DEPTH,
                0x48,
            ),
            _ => anyhow::bail!("no sampled water view for scene {index}"),
        };
        ensure!(
            primary.title == token
                && owner.inputs.1 == usage
                && view.title == owner.publication[usize::from(index == 15)]
                && view.image == primary.image
                && view.format == format
                && view.samples == vk::SampleCountFlags::TYPE_1
                && view.range.aspect_mask == aspect
                && view.range.base_mip_level == 0
                && view.range.level_count == 1
                && view.range.base_array_layer == 0
                && view.range.layer_count == 1,
            "water scene {index} sampled view mismatch"
        );
        Ok(NativeBinding::Image {
            owner: match index {
                19 => "scene tile depth",
                26 => "scene tail mask",
                _ => "water frame scene",
            },
            role: ImageRole::Sampled,
            image: *view.image,
            view: *view.view,
            format,
            range: view.range,
            extent: vk::Extent3D {
                width: view.extent.width,
                height: view.extent.height,
                depth: 1,
            },
            usage: vk::ImageUsageFlags::SAMPLED,
            dimensions: (1, 1),
            clear: if matches!(index, 19 | 26) { None } else { Some([0.0; 4]) },
            lease: owner.target.clone(),
        })
    })))
}

pub(super) fn depth(mem: &dyn TitleMemory) -> Result<usize> {
    let first = mem.global_ptr(0x0BF1_A428)?;
    let texture = if first == 0 {
        0
    } else {
        wrapped_texture(mem, first)?
    };
    record(mem, texture)
}

pub(super) fn indexed(mem: &dyn TitleMemory, index: u32) -> Result<usize> {
    ensure!(
        matches!(index, 0 | 1 | 3),
        "unsupported frame wrapper {index}"
    );
    let wrapper = mem.global_ptr(0x0D6F_ABC0 + index * 8)?;
    let texture = if wrapper == 0 {
        mem.global_ptr(0x0E77_D1F8)?
    } else {
        wrapped_texture(mem, wrapper)?
    };
    record(mem, texture)
}

pub(super) fn publish(mem: &dyn TitleMemory, tables: &mut BindTables) -> Result<()> {
    publish_with(mem, tables, scene)
}

fn publish_with(
    mem: &dyn TitleMemory,
    tables: &mut BindTables,
    view: impl Fn(usize, usize) -> Result<Bound>,
) -> Result<()> {
    let mut bind = |semantic: u32, bound: Bound| -> Result<()> {
        let id = mem.u16_at(mem.global(semantic))?;
        tables.bind(Route::Graphics, SlotClass::C0, id, bound)?;
        Ok(())
    };

    // 00927560 accepts an absent first wrapper. The third global already
    // holds a record and never goes through the texture view lookup.
    bind(0x0C03_69D0, Bound::record(depth(mem)?))?;
    bind(0x0C03_69D4, view(15, mem.global_ptr(0x0BF1_A5E8)?)?)?;
    bind(0x0C03_69D6, Bound::record(mem.global_ptr(0x0D6F_ABF8)?))?;

    // 0092A540 mode zero takes the 0092A77F fallback only for an absent
    // wrapper. A present wrapper with a null texture clears the binding.
    for index in [0, 1, 3] {
        bind(0x0C03_69C2 + index * 2, Bound::record(indexed(mem, index)?))?;
    }
    bind(0x0C03_69D2, view(13, mem.global_ptr(0x0C04_2D08)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const SEMANTICS: [u32; 7] = [
        0x0C03_69D0,
        0x0C03_69D4,
        0x0C03_69D6,
        0x0C03_69C2,
        0x0C03_69C4,
        0x0C03_69C8,
        0x0C03_69D2,
    ];

    fn inputs() -> Result<FakeMemory> {
        let mut mem = FakeMemory::default();
        for (i, va) in SEMANTICS.into_iter().enumerate() {
            mem.write(mem.g(va), &(((i + 1) as u16) << 2).to_le_bytes())?;
        }
        for (slot, va) in [
            (1, 0x0BF1_A428),
            (2, 0x0BF1_A5E8),
            (4, 0x0D6F_ABC0),
            (5, 0x0D6F_ABC8),
            (6, 0x0D6F_ABD8),
            (7, 0x0C04_2D08),
        ] {
            let wrapper = 0x10000 + slot * 0x100;
            mem.put_u64(mem.g(va), wrapper as u64)?;
            mem.put_u64(wrapper + 8, (wrapper + 0x40) as u64)?;
            mem.put_u64(wrapper + 0x68, slot as u64)?;
        }
        mem.put_u64(mem.g(0x0D6F_ABF8), 3)?;
        mem.put_u64(mem.g(0x0E77_D1F8), 0x20000)?;
        mem.put_u64(0x20028, 8)?;
        Ok(mem)
    }

    #[test]
    fn mirrored_records_distinguish_absent_wrappers_and_null_textures() -> Result<()> {
        let mut mem = inputs()?;
        let mut tables = BindTables::new(true);
        let check = |tables: &BindTables, expected: [usize; 7]| {
            for domain in [&tables.gfx, tables.compute.as_ref().unwrap()] {
                for (i, word) in expected.into_iter().enumerate() {
                    assert_eq!(domain.get(SlotClass::C0, i + 1).unwrap().word(), word);
                }
            }
        };
        publish_with(&mem, &mut tables, |index, token| {
            let slot = if index == 15 { 2 } else { 7 };
            ensure!(token == 0x10000 + slot * 0x100, "wrong scene token");
            Ok(Bound::record(slot))
        })?;
        check(&tables, [1, 2, 3, 4, 5, 6, 7]);
        mem.put_u64(mem.g(0x0BF1_A428), 0)?;
        mem.put_u64(0x10208, 2)?;
        mem.put_u64(mem.g(0x0D6F_ABF8), 0)?;
        mem.put_u64(mem.g(0x0D6F_ABC0), 0)?;
        mem.put_u64(0x10508, 0)?;
        mem.put_u64(mem.g(0x0D6F_ABD8), 0)?;
        mem.put_u64(0x10708, 0)?;
        publish_with(&mem, &mut tables, |index, token| {
            let slot = if index == 15 { 2 } else { 7 };
            ensure!(token == 0x10000 + slot * 0x100, "wrong scene token");
            Ok(Bound::record(slot))
        })?;
        check(&tables, [0, 2, 0, 8, 0, 8, 7]);
        Ok(())
    }

    #[test]
    fn later_semantic_wins_each_adjacent_alias() -> Result<()> {
        for (i, pair) in SEMANTICS.windows(2).enumerate() {
            let mut mem = inputs()?;
            let mut tables = BindTables::new(false);
            mem.write(mem.g(pair[1]), &(((i + 1) as u16) << 2).to_le_bytes())?;
            publish_with(&mem, &mut tables, |index, token| {
                let slot = if index == 15 { 2 } else { 7 };
                ensure!(token == 0x10000 + slot * 0x100, "wrong scene token");
                Ok(Bound::record(slot))
            })?;
            assert_eq!(tables.gfx.get(SlotClass::C0, i + 1).unwrap().word(), i + 2);
        }
        Ok(())
    }
}
