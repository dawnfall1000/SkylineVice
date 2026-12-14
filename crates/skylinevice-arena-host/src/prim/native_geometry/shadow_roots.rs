//! Recheck the VS5146 Execute geometry against both leased descriptor ranges
//! before declaring mesh shader reads for the selected roots.
use super::{TitleMemory, depth_bindings::ShadowBins, depth_item::Item, depth_mesh};
use crate::native_geometry::{inline_vertex, mesh_draw, meshlet_inputs, title_mem::guest_tls};
use crate::startup_reader_chokes::NativeBinding;
use crate::startup_reader_draws::{BufferSlice, DescriptorResource, DescriptorWrite};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_prim::startup_rawview_pool::placed_view_snapshot;

fn retained(
    remap: &[(u32, u32)],
    writes: &[DescriptorWrite],
    original: u32,
    root: usize,
    current: &BufferSlice,
) -> Result<(usize, vk::Buffer)> {
    let mut mapped = remap.iter().filter(|(src, _)| *src == original);
    let &(_, binding) = mapped.next().context("missing shadow root remap")?;
    ensure!(
        mapped.next().is_none() && remap.iter().filter(|(_, dst)| *dst == binding).count() == 1,
        "ambiguous shadow root b{original} -> {binding}"
    );
    let mut matching = writes.iter().filter(|w| w.set == 0 && w.binding == binding);
    let write = matching.next().context("missing shadow root write")?;
    ensure!(
        matching.next().is_none() && write.ty == vk::DescriptorType::STORAGE_BUFFER,
        "invalid shadow root write b{original} -> {binding}"
    );
    let DescriptorResource::Buffer(saved) = &write.resource else {
        bail!("shadow root b{original} is not a buffer");
    };
    ensure!(
        root != 0
            && current.buffer != vk::Buffer::null()
            && current.range != 0
            && current.offset.checked_add(current.range).is_some()
            && (saved.buffer, saved.offset, saved.range)
                == (current.buffer, current.offset, current.range),
        "stale shadow root {root:#x} b{original} -> {binding}: {:?}+{}:{} now {:?}+{}:{}",
        saved.buffer,
        saved.offset,
        saved.range,
        current.buffer,
        current.offset,
        current.range
    );
    Ok((root, saved.buffer))
}

pub(super) fn selected(
    mem: &dyn TitleMemory,
    image: usize,
    item: Item,
    bins: &ShadowBins,
) -> Result<[(usize, vk::Buffer); 2]> {
    let geometry = depth_mesh::shadow_geometry(mem, item, guest_tls())?;
    ensure!(
        bins.geometry == Some(geometry),
        "VS5146 Execute geometry changed to {geometry:#x}"
    );
    let wrapper = mem.u64_at(
        geometry
            .checked_add(mesh_draw::GEOMETRY_MESHLET_WRAPPER)
            .context("shadow wrapper address overflow")?,
    )? as usize;
    ensure!(wrapper != 0, "missing shadow meshlet wrapper");
    let root = mem.u64_at(wrapper)? as usize;
    let object = mesh_draw::meshlet_buffer_object(mem, geometry)?;
    let placed =
        placed_view_snapshot(image, object)?.context("missing shadow placed meshlet view")?;
    ensure!(
        root != 0 && placed.root == root,
        "shadow placed root {:#x} differs from {root:#x}",
        placed.root
    );
    let NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset,
        lease,
        ..
    } = placed.binding
    else {
        bail!("shadow meshlet view is not a buffer");
    };
    ensure!(
        shader_offset == 0 && placed.range == range,
        "changed shadow meshlet extent or bias"
    );
    let meshlets = BufferSlice {
        buffer,
        offset,
        range,
        lease,
    };
    let (vertex_root, bytes) = meshlet_inputs::vertex(mem, geometry)?;
    ensure!(
        vertex_root != root,
        "shadow meshlet and vertex roots alias at {root:#x}"
    );
    let vertex = inline_vertex::acquire(image, vertex_root, bytes)?;
    let remap = &bins.plan.stage(vk::ShaderStageFlags::MESH_EXT)?.remap;
    Ok([
        retained(remap, &bins.writes, 3, root, &meshlets)?,
        retained(remap, &bins.writes, 4, vertex_root, &vertex)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use std::sync::Arc;

    fn slice() -> BufferSlice {
        BufferSlice {
            buffer: vk::Buffer::from_raw(7),
            offset: 64,
            range: 128,
            lease: Arc::new(()),
        }
    }

    fn write() -> DescriptorWrite {
        DescriptorWrite {
            set: 0,
            binding: 12,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(slice()),
        }
    }

    #[test]
    fn relocated_root_requires_exact_retained_range() -> Result<()> {
        let check = |current: &BufferSlice| retained(&[(3, 12)], &[write()], 3, 0x10000, current);
        assert_eq!(check(&slice())?, (0x10000, vk::Buffer::from_raw(7)));
        assert!(
            check(&BufferSlice {
                buffer: vk::Buffer::from_raw(8),
                ..slice()
            })
            .is_err()
        );
        assert!(
            check(&BufferSlice {
                offset: 0,
                ..slice()
            })
            .is_err()
        );
        assert!(
            check(&BufferSlice {
                range: 64,
                ..slice()
            })
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn shadow_root_rejects_missing_or_ambiguous_identity() {
        let remap = [(4, 12)];
        assert!(retained(&remap, &[write()], 4, 0, &slice()).is_err());
        assert!(retained(&remap, &[write()], 3, 1, &slice()).is_err());
        assert!(retained(&remap, &[], 4, 1, &slice()).is_err());
        assert!(retained(&remap, &[write(), write()], 4, 1, &slice()).is_err());
        for ambiguous in [[(4, 12), (4, 13)], [(4, 12), (3, 12)]] {
            assert!(retained(&ambiguous, &[write()], 4, 1, &slice()).is_err());
        }
    }
}
