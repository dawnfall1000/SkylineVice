//! MV-14, 036B6339..036B6430. The order of the two integer publications
//! follows the engine semantic slots, independent of VS6348 descriptor order.
use super::tile_graphics::Linked;
use crate::{
    native_geometry::title_mem::TitleMemory, startup_native_pass_slots::semantic_class,
    startup_reader_draws::Table, startup_sv_pixel_binding::binder::PlannedBinding,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_shader::{BindingDetail, Comp, DescKind, Descriptor, ImageDim, ResourcePath};

const OFFSETS: [u32; 3] = [0x60, 0x80, 0xc0];
// B9AABB8, B9AABE0 and B9AAC00, in publication order.
const SEMANTICS: [u32; 3] = [0x0B9A_AA4C, 0x0B9A_AA50, 0x0B9A_AA4E];

#[derive(Clone, Copy, Debug)]
struct ImageSlot {
    slot: u16,
    binding: u32,
}

fn resolve(
    descriptors: &[Descriptor],
    remap: &[(u32, u32)],
    bindings: &[PlannedBinding],
) -> Result<[ImageSlot; 3]> {
    let mut found = [None; 3];
    for d in descriptors {
        if d.source.user_sgpr != 4 {
            continue;
        }
        let offset = d.source.byte;
        let index = OFFSETS
            .iter()
            .position(|&b| b == offset)
            .with_context(|| format!("unexpected VS6348 path {}", d.source.key()))?;
        let comp = if offset == 0xc0 {
            Comp::Float
        } else {
            Comp::Uint
        };
        let expected = DescKind::SampledImage {
            dim: ImageDim::D2,
            arrayed: false,
            ms: false,
            comp,
        };
        ensure!(
            d.set == 0
                && !d.writable
                && d.detail == BindingDetail::Single
                && d.kind == expected
                && d.source == ResourcePath::user(4, offset),
            "unexpected VS6348 image {d:?}"
        );
        let mut matches = remap.iter().filter(|(local, _)| *local == d.binding);
        let &(_, binding) = matches.next().context("missing VS6348 image remap")?;
        ensure!(
            matches.next().is_none(),
            "duplicate VS6348 remap {}",
            d.binding
        );
        let b = bindings
            .get(binding as usize)
            .context("missing relocated VS6348 image")?;
        let key = b.slot.context("missing VS6348 image semantic")?;
        ensure!(
            b.binding == binding
                && b.stages.contains(vk::ShaderStageFlags::VERTEX)
                && b.ty == vk::DescriptorType::SAMPLED_IMAGE
                && b.kind == d.kind
                && b.detail == d.detail
                && key.table == Table::B
                && semantic_class(key.table) == 0
                && u32::from(key.dword) * 8 == offset,
            "VS6348 image {} -> {binding} slot {key:?} at {offset:#x}",
            d.binding
        );
        ensure!(
            found
                .iter()
                .flatten()
                .all(|other: &ImageSlot| other.slot != key.slot && other.binding != binding),
            "duplicate VS6348 slot {} or binding {binding}",
            key.slot
        );
        ensure!(
            found[index]
                .replace(ImageSlot {
                    slot: key.slot,
                    binding
                })
                .is_none(),
            "duplicate VS6348 USER4+{offset:#x}"
        );
    }
    let [Some(a), Some(b), Some(c)] = found else {
        anyhow::bail!("incomplete VS6348 USER4 images {found:?}")
    };
    Ok([a, b, c])
}

fn linked(link: &Linked) -> Result<[ImageSlot; 3]> {
    let vs = vk::ShaderStageFlags::VERTEX;
    let shader = &link
        .program
        .stages
        .iter()
        .find(|s| s.flags == vs)
        .context("missing tiled vertex shader")?
        .lowered;
    ensure!(
        (shader.key.family, shader.key.ordinal) == (0, 6348),
        "unexpected tiled VS {:?}",
        shader.key
    );
    let plan = &link.program.plan;
    let stage = plan
        .stages
        .iter()
        .find(|s| s.flags == vs)
        .context("missing VS6348 plan")?;
    resolve(&shader.descriptors, &stage.remap, &plan.bindings)
}

/// Cooked semantic slots in USER4 +60, +80, +C0 order.
pub(super) fn paths(link: &Linked) -> Result<[u16; 3]> {
    Ok(linked(link)?.map(|s| s.slot))
}

fn publications(images: [ImageSlot; 3], m: &dyn TitleMemory) -> Result<[u32; 3]> {
    let mut bindings = [None; 3];
    let mut errors = Vec::new();
    for (i, va) in SEMANTICS.into_iter().enumerate() {
        let result = (|| -> Result<u32> {
            let id = m.u16_at(m.global(va))?;
            ensure!(id != 0, "unpublished semantic");
            let candidates = if i == 2 { &images[2..] } else { &images[..2] };
            let image = candidates
                .iter()
                .find(|s| s.slot == id >> 2)
                .with_context(|| format!("unlinked semantic {id:#x}"))?;
            ensure!(
                !bindings.contains(&Some(image.binding)),
                "repeated binding {}",
                image.binding
            );
            Ok(image.binding)
        })();
        match result {
            Ok(binding) => bindings[i] = Some(binding),
            Err(error) => errors.push(format!("{va:08X} {error:#}")),
        }
    }
    let [Some(a), Some(b), Some(c)] = bindings else {
        anyhow::bail!("VS6348 publications {errors:?} resolved {bindings:?} slots {images:?}")
    };
    Ok([a, b, c])
}

/// Relocated bindings in B9AABB8, B9AABE0, B9AAC00 order.
pub(super) fn slots(link: &Linked, m: &dyn TitleMemory) -> Result<[u32; 3]> {
    publications(linked(link)?, m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_sv_pixel_binding::binder::{Class, Source};
    use crate::{native_geometry::title_mem::FakeMemory, startup_reader_draws::SlotKey};

    fn fixture() -> (Vec<Descriptor>, Vec<(u32, u32)>, Vec<PlannedBinding>) {
        let mut descriptors = vec![];
        let mut bindings = vec![];
        let mut remap = vec![];
        for (binding, (local, offset, slot, comp)) in [
            (9, 0xc0, 11, Comp::Float),
            (5, 0x80, 19, Comp::Uint),
            (3, 0x60, 23, Comp::Uint),
        ]
        .into_iter()
        .enumerate()
        {
            let kind = DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp,
            };
            let field = (offset / 8) as u16;
            descriptors.push(Descriptor {
                set: 0,
                binding: local,
                kind: kind.clone(),
                source: ResourcePath::user(4, offset),
                writable: false,
                detail: BindingDetail::Single,
            });
            bindings.push(PlannedBinding {
                binding: binding as u32,
                kind,
                stages: vk::ShaderStageFlags::VERTEX,
                ty: vk::DescriptorType::SAMPLED_IMAGE,
                detail: BindingDetail::Single,
                immutable: None,
                source: Source::Block {
                    dword: 4,
                    field,
                    class: Class::Image32,
                },
                slot: Some(SlotKey {
                    stage: 1,
                    table: Table::B,
                    slot,
                    dword: field,
                }),
            });
            remap.push((local, binding as u32));
        }
        remap.reverse();
        (descriptors, remap, bindings)
    }

    fn memory(ids: [u16; 3]) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        for (va, slot) in SEMANTICS.into_iter().zip(ids) {
            m.write(m.global(va), &((slot << 2) | 1).to_le_bytes())?;
        }
        Ok(m)
    }

    #[test]
    fn semantic_order_controls_uint_pair_only() -> Result<()> {
        let (d, remap, b) = fixture();
        let images = resolve(&d, &remap, &b)?;
        assert_eq!(images.map(|i| i.slot), [23, 19, 11]);
        assert_eq!(publications(images, &memory([23, 19, 11])?)?, [2, 1, 0]);
        assert_eq!(publications(images, &memory([19, 23, 11])?)?, [1, 2, 0]);
        assert!(publications(images, &memory([23, 23, 11])?).is_err());
        assert!(publications(images, &memory([11, 19, 23])?).is_err());
        let err = publications(images, &FakeMemory::default())
            .unwrap_err()
            .to_string();
        assert!(
            SEMANTICS
                .iter()
                .all(|va| err.contains(&format!("{va:08X}")))
        );
        Ok(())
    }

    #[test]
    fn rejects_wrong_direction_type_table_or_ambiguous_link() {
        let (mut d, mut remap, mut b) = fixture();
        d[0].writable = true;
        assert!(resolve(&d, &remap, &b).is_err());
        d[0].writable = false;
        d[1].source.dynamic = true;
        assert!(resolve(&d, &remap, &b).is_err());
        d[1].source.dynamic = false;
        remap.push(remap[0]);
        assert!(resolve(&d, &remap, &b).is_err());
        remap.pop();
        b[1].slot.as_mut().unwrap().table = Table::D;
        assert!(resolve(&d, &remap, &b).is_err());
        b[1].slot.as_mut().unwrap().table = Table::B;
        b[1].slot.as_mut().unwrap().slot = 23;
        assert!(resolve(&d, &remap, &b).is_err());
        b[1].slot.as_mut().unwrap().slot = 19;
        b[1].kind = b[0].kind.clone();
        d[1].kind = b[0].kind.clone();
        assert!(resolve(&d, &remap, &b).is_err());
    }
}
