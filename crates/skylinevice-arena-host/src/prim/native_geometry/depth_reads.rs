//! Job 65 reads the meshlet and raw vertex buffers in the mesh shader.
//! Resolve all selected roots before placing any barriers in the recording.
use super::depth_techniques::Packet;
use crate::native_geometry::mesh_draw;
use crate::startup_reader_chokes::{NativeBinding, Recording};
use crate::startup_reader_draws::{DescriptorResource, prepare_mesh_images};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::{HashMap, hash_map::Entry};
use sv_prim::startup_resource_access::{self as access, Declared, Resolved};

#[derive(Default)]
struct Roots {
    keys: Vec<u64>,
    buffers: HashMap<u64, vk::Buffer>,
}

impl Roots {
    fn shadow(selected: &[(usize, vk::Buffer)]) -> Result<Self> {
        ensure!(!selected.is_empty(), "missing shadow geometry read roots");
        let mut roots = Self::default();
        for &(root, buffer) in selected {
            roots.add(root, buffer)?;
        }
        Ok(roots)
    }

    fn add(&mut self, root: usize, buffer: vk::Buffer) -> Result<()> {
        ensure!(root != 0 && buffer != vk::Buffer::null(), "missing depth read root or buffer");
        let key = root as u64;
        match self.buffers.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert(buffer);
                self.keys.push(key);
            }
            Entry::Occupied(slot) => ensure!(
                *slot.get() == buffer,
                "depth root {root:#x} retained with different buffers {:?} and {buffer:?}",
                slot.get()
            ),
        }
        Ok(())
    }

    fn validate(&self, resolve: impl Fn(u64) -> Option<Resolved>) -> Result<()> {
        for &key in &self.keys {
            let Some(Resolved::Buffer { buffer, .. }) = resolve(key) else {
                bail!("depth root {key:#x} has no live buffer");
            };
            let expected = self.buffers[&key];
            ensure!(buffer == expected, "depth root {key:#x} rebound from {expected:?} to {buffer:?}");
        }
        Ok(())
    }

    fn replay(&self, image: usize, rec: &mut Recording<'_>) -> Result<()> {
        self.validate(|key| access::resolve(image, key))?;
        let lane = u8::try_from(sv_frame::renderer_context::thread_context_id())?;
        for op in mesh_draw::read_declares(lane, &self.keys) {
            let result = access::replay(rec, image, &op)?;
            ensure!(
                matches!(result, Declared::Recorded { .. }),
                "depth read {:#x} was not recorded: {result:?}", op.key
            );
        }
        Ok(())
    }
}

/// VS5146 reads the selected Execute geometry. The caller separately prepares
/// the complete descriptor set through prepare_mesh_reads.
pub(super) fn shadow_roots(
    image: usize,
    rec: &mut Recording<'_>,
    roots: &[(usize, vk::Buffer)],
) -> Result<()> {
    Roots::shadow(roots)?.replay(image, rec)
}

pub(super) fn prepare(
    image: usize,
    rec: &mut Recording<'_>,
    packets: &[Packet],
    indices: impl Iterator<Item = usize>,
) -> Result<usize> {
    prepare_selected(image, rec, packets, indices, true)
}

/// Cascade draws prepare the complete descriptor set through prepare_mesh_reads.
pub(super) fn prepare_roots(
    image: usize,
    rec: &mut Recording<'_>,
    packets: &[Packet],
    indices: impl Iterator<Item = usize>,
) -> Result<usize> {
    prepare_selected(image, rec, packets, indices, false)
}

fn prepare_selected(
    image: usize,
    rec: &mut Recording<'_>,
    packets: &[Packet],
    indices: impl Iterator<Item = usize>,
    include_images: bool,
) -> Result<usize> {
    let mut roots = Roots::default();
    let mut image_writes = Vec::new();
    for index in indices {
        let packet = packets.get(index).with_context(|| format!("missing depth packet {index}"))?;
        let mesh = packet.mesh.as_ref().context("missing depth mesh inputs")?;
        let NativeBinding::Buffer { buffer, .. } = &mesh.meshlet else {
            bail!("depth meshlet root {:#x} is not a buffer", mesh.meshlet_root);
        };
        roots.add(mesh.meshlet_root, *buffer)?;
        roots.add(mesh.vertex_root, mesh.vertex.buffer)?;
        let storage = packet.storage.as_ref().context("missing depth storage writes")?;
        if include_images && storage.writes.iter().any(|write| matches!(
            write.resource, DescriptorResource::Image { .. } | DescriptorResource::ImageArray(_)
        )) {
            image_writes.push((index, storage.writes.as_slice()));
        }
    }
    if roots.keys.is_empty() {
        return Ok(0);
    }
    roots.replay(image, rec)?;
    for (index, writes) in image_writes {
        prepare_mesh_images(rec, image, writes).with_context(|| {
            format!("depth packet {index} material {:#x}", packets[index].item.material)
        })?;
    }
    Ok(roots.keys.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use std::sync::Arc;

    #[test]
    fn shadow_reads_require_nonempty_consistent_output_roots() -> Result<()> {
        let meshlets = vk::Buffer::from_raw(1);
        let vertices = vk::Buffer::from_raw(2);
        assert!(Roots::shadow(&[]).is_err());
        assert!(Roots::shadow(&[(0, meshlets)]).is_err());
        assert!(Roots::shadow(&[(30, meshlets), (10, vk::Buffer::null())]).is_err());
        assert!(Roots::shadow(&[(30, meshlets), (30, vertices)]).is_err());
        let roots = Roots::shadow(&[(30, meshlets), (10, vertices), (30, meshlets)])?;
        assert_eq!(roots.keys, [30, 10]);
        assert!(roots.validate(|_| Some(Resolved::Buffer {
            owner: "fixture", buffer: meshlets, lease: Arc::new(()),
        })).is_err());
        Ok(())
    }

    #[test]
    fn depth_reads_deduplicate_in_first_use_order_and_reject_rebinding() -> Result<()> {
        let mut roots = Roots::default();
        let a = vk::Buffer::from_raw(1);
        let b = vk::Buffer::from_raw(2);
        roots.add(30, a)?;
        roots.add(10, b)?;
        roots.add(30, a)?;
        roots.add(20, b)?;
        assert_eq!(roots.keys, [30, 10, 20]);
        assert!(roots.add(30, b).is_err());
        assert!(roots.add(0, a).is_err());
        assert!(roots.add(40, vk::Buffer::null()).is_err());
        let live = |buffer| Some(Resolved::Buffer { owner: "fixture", buffer, lease: Arc::new(()) });
        roots.validate(|key| live(if key == 30 { a } else { b }))?;
        assert!(roots.validate(|_| live(b)).is_err());
        assert!(roots.validate(|_| None).is_err());
        Ok(())
    }
}
