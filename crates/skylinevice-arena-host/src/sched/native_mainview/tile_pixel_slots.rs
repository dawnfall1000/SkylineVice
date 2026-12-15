//! The tiled lighting projection and the two shadow inputs have native producers.
//! Require both the reflected load and the cooked semantic of the linked pass.
use super::tile_graphics::Linked;
use crate::startup_reader_draws::Table;
use anyhow::{Context, Result, ensure};
use ash::vk;
use sv_shader::{Comp, DescKind, ImageDim, ResourcePath};

pub(super) fn slots(link: &Linked, variant:u32, mut semantic: impl FnMut(u8, u32) -> u16) -> Result<Vec<u32>> {
    let flags = vk::ShaderStageFlags::FRAGMENT;
    let shader = &link
        .program
        .stages
        .iter()
        .find(|s| s.flags == flags)
        .context("no pixel stage")?
        .lowered;
    let ordinal = shader.key.ordinal;
    ensure!(
        shader.key.family == 1 && super::tile_readers::verified(ordinal),
        "unexpected tile reader {}",
        shader.key
    );
    let plan = &link.program.plan;
    let remap = &plan
        .stages
        .iter()
        .find(|s| s.flags == flags)
        .context("missing PS remap")?
        .remap;
    let mut join = |user, byte, hash, table, kind| -> Result<u32> {
        let path = ResourcePath::user(user, byte);
        let mut ds = shader.descriptors.iter().filter(|d| d.source == path);
        let d = ds
            .next()
            .with_context(|| format!("missing {}", path.key()))?;
        ensure!(
            ds.next().is_none() && d.set == 0 && !d.writable && d.kind == kind,
            "invalid PS{ordinal} read {d:?}"
        );
        let &(_, id) = remap
            .iter()
            .find(|&&(local, _)| local == d.binding)
            .with_context(|| format!("missing PS{ordinal} remap"))?;
        let b = plan
            .bindings
            .get(id as usize)
            .with_context(|| format!("invalid PS{ordinal} remap"))?;
        let key = b
            .slot
            .with_context(|| format!("missing PS{ordinal} slot"))?;
        let expected = semantic(0, hash);
        ensure!(
            b.binding == id
                && b.stages.contains(flags)
                && b.kind == kind
                && key.table == table
                && u32::from(key.dword) * 8 == byte
                && expected != 0
                && key.slot == expected >> 2,
            "PS{ordinal} {hash:08X} at {} got {key:?}",
            path.key()
        );
        Ok(id)
    };
    let image = |comp| DescKind::SampledImage {
        dim: ImageDim::D2,
        arrayed: false,
        ms: false,
        comp,
    };
    // Both technique-zero resources disappear together in technique one.
    ensure!(variant<=1,"invalid tiled variant {variant}");
    for offset in [0x40,0x900] {
        let reads=shader.descriptors.iter().any(|d| d.source==ResourcePath::user(2,offset));
        ensure!(reads==(variant==0),"PS{ordinal} unexpected USER2+{offset:x} for technique {variant}");
    }
    if variant==0 {join(
        2,
        0x40,
        0x5414ef43,
        Table::A,
        DescKind::TexelBuffer {
            storage: false,
            comp: Comp::Uint,
        },
    )?;}
    join(2, 0x4c0, 0xbc851c9b, Table::B, image(Comp::Uint))?;
    let mut owned=vec![join(2, 0xca0, 0x0cde1598, Table::B, image(Comp::Float))?];
    if variant==0 {owned.push(join(2, 0x900, 0x754943fc, Table::B, image(Comp::Float))?);}
    owned.push(join(4, 0x40, 0x314b8c17, Table::A, DescKind::StorageBuffer)?);
    Ok(owned)
}
