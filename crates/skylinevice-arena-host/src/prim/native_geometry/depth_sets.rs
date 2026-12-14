//! One job 65 descriptor pool per prepared packet batch. The recording owner
//! must retain the batch through completion of every command using its sets.
use super::depth_techniques::Packet;
use crate::startup_reader_chokes::{ImageUse, Lease, NativeBinding};
use crate::startup_reader_draws::{DescriptorResource, DescriptorWrite};
use crate::startup_sv_pixel_binding::binder::{Source, SvPipeline};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::Arc;
use sv_frame::FrameGeneration;

const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
const PER_SET: usize = 4;

pub(super) struct Batch {
    device: Device,
    pool: vk::DescriptorPool,
    sets: Vec<Option<vk::DescriptorSet>>,
    pipelines: Vec<Arc<SvPipeline>>,
    leases: Vec<Lease>,
    /// Packets refused before any descriptor write, by packet index.
    refusals: std::collections::BTreeMap<usize, String>,
}

impl Batch {
    /// Why packet `index` was refused (buffer creation usage), if it was.
    pub(super) fn refusal(&self, index: usize) -> Option<&str> {
        self.refusals.get(&index).map(String::as_str)
    }

    pub(super) fn set(&self, index: usize) -> Option<vk::DescriptorSet> {
        self.sets.get(index).copied().flatten()
    }

    pub(super) fn len(&self) -> usize {
        self.pipelines.len()
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        if self.pool != vk::DescriptorPool::null() {
            // SAFETY: this pool is private to the batch. Its layouts and
            // descriptor resources stay alive until after pool destruction.
            unsafe { self.device.destroy_descriptor_pool(self.pool, None) };
        }
    }
}

const SAMPLED: vk::DescriptorType = vk::DescriptorType::SAMPLED_IMAGE;
const SAMPLER: vk::DescriptorType = vk::DescriptorType::SAMPLER;
const MATERIAL: usize = 18;
const BANK: usize = 5;

#[derive(Debug, PartialEq)]
struct Counts {
    sets: u32,
    storage: u32,
    sampled: u32,
    samplers: u32,
    total: u32,
}

fn counts(ordinary: usize, material: usize) -> Result<Counts> {
    let ordinary = u32::try_from(ordinary)?;
    let material = u32::try_from(material)?;
    let sets = ordinary
        .checked_add(material)
        .context("depth set count overflow")?;
    let storage = ordinary
        .checked_mul(PER_SET as u32)
        .and_then(|n| n.checked_add(material.checked_mul(11)?))
        .context("depth buffer descriptor count overflow")?;
    let sampled = material
        .checked_mul(BANK as u32 + 3)
        .context("depth image descriptor count overflow")?;
    let samplers = material
        .checked_mul(3)
        .context("depth sampler descriptor count overflow")?;
    let total = storage
        .checked_add(sampled)
        .and_then(|n| n.checked_add(samplers))
        .context("depth descriptor count overflow")?;
    Ok(Counts {
        sets,
        storage,
        sampled,
        samplers,
        total,
    })
}

fn material_type(binding: u32) -> Result<vk::DescriptorType> {
    match binding {
        0..=7 | 9 | 13 | 17 => Ok(STORAGE),
        8 | 10..=12 => Ok(SAMPLED),
        14..=16 => Ok(SAMPLER),
        _ => bail!("unexpected material binding {binding}"),
    }
}

fn image_info(binding: &NativeBinding) -> Result<(vk::DescriptorImageInfo, Lease)> {
    let NativeBinding::Image {
        view,
        image,
        usage,
        lease,
        ..
    } = binding
    else {
        bail!("buffer in depth sampled image descriptor");
    };
    ensure!(
        *image != vk::Image::null()
            && *view != vk::ImageView::null()
            && usage.contains(vk::ImageUsageFlags::SAMPLED),
        "missing sampled depth descriptor view"
    );
    Ok((
        vk::DescriptorImageInfo::default()
            .image_view(*view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
        lease.clone(),
    ))
}

/// The first storage buffer whose creation usage cannot back its descriptor
/// type, named with the creating owner. Never writes the descriptor.
fn usage_refusal(writes: &[DescriptorWrite]) -> Option<String> {
    writes.iter().find_map(|w| match &w.resource {
        DescriptorResource::Buffer(slice) => sv_vkcore::vk_buffers::check_descriptor_usage(slice.buffer, w.ty)
            .err()
            .map(|why| format!("binding {}: {why}", w.binding)),
        _ => None,
    })
}

// Store indices only until every packet has appended its buffer/image infos.
struct Destination {
    set: usize,
    binding: u32,
    ty: vk::DescriptorType,
    first: usize,
    count: usize,
}

#[derive(Default)]
struct Updates {
    buffers: Vec<vk::DescriptorBufferInfo>,
    images: Vec<vk::DescriptorImageInfo>,
    destinations: Vec<Destination>,
    leases: Vec<Lease>,
}

impl Updates {
    fn image(&mut self, binding: &NativeBinding) -> Result<()> {
        let (info, lease) = image_info(binding)?;
        self.images.push(info);
        self.leases.push(lease);
        Ok(())
    }

    fn append(
        &mut self,
        set: usize,
        frame: FrameGeneration,
        storage_frame: FrameGeneration,
        bindings: impl ExactSizeIterator<Item = (u32, vk::DescriptorType, bool)>,
        writes: &[DescriptorWrite],
    ) -> Result<()> {
        ensure!(frame == storage_frame, "depth descriptor recording changed");
        let material = bindings.len() == MATERIAL;
        ensure!(
            (material || bindings.len() == PER_SET) && bindings.len() == writes.len(),
            "incomplete depth descriptor plan"
        );
        let mut expected = [None; MATERIAL];
        for (i, (binding, ty, bank)) in bindings.enumerate() {
            let want = if material {
                material_type(binding)?
            } else {
                STORAGE
            };
            ensure!(
                ty == want && bank == (material && binding == 8),
                "unexpected layout at {binding} type {ty:?} bank={bank}"
            );
            ensure!(
                !expected[..i].contains(&Some(binding)),
                "duplicate layout binding {binding}"
            );
            expected[i] = Some(binding);
        }
        for w in writes {
            let at = expected
                .iter_mut()
                .find(|b| **b == Some(w.binding))
                .with_context(|| format!("unplanned or duplicate depth binding {}", w.binding))?;
            *at = None;
            let ty = if material {
                material_type(w.binding)?
            } else {
                STORAGE
            };
            ensure!(
                w.set == 0 && w.ty == ty && (w.sampler != vk::Sampler::null()) == (ty == SAMPLER),
                "invalid depth write set {} binding {}",
                w.set,
                w.binding
            );
            let first = if ty == STORAGE {
                self.buffers.len()
            } else {
                self.images.len()
            };
            let array = ty == SAMPLED && w.binding == 8;
            match &w.resource {
                DescriptorResource::Buffer(slice) if ty == STORAGE => {
                    ensure!(
                        slice.buffer != vk::Buffer::null()
                            && slice.range != 0
                            && slice.range != vk::WHOLE_SIZE
                            && slice.offset.checked_add(slice.range).is_some(),
                        "invalid depth storage range at binding {}",
                        w.binding
                    );
                    self.buffers.push(
                        vk::DescriptorBufferInfo::default()
                            .buffer(slice.buffer)
                            .offset(slice.offset)
                            .range(slice.range),
                    );
                    self.leases.push(slice.lease.clone());
                }
                DescriptorResource::Image {
                    binding,
                    layout_use: ImageUse::Sampled,
                } if ty == SAMPLED && !array => self.image(binding)?,
                DescriptorResource::ImageArray(elements) if array => {
                    ensure!(
                        elements.len() == BANK,
                        "material bank needs {BANK} images, got {}",
                        elements.len()
                    );
                    for binding in elements.iter() {
                        self.image(binding)?;
                    }
                }
                DescriptorResource::Sampler(lease) if ty == SAMPLER => {
                    self.images
                        .push(vk::DescriptorImageInfo::default().sampler(w.sampler));
                    self.leases.push(lease.clone());
                }
                _ => bail!("wrong depth resource at binding {}", w.binding),
            }
            self.destinations.push(Destination {
                set,
                binding: w.binding,
                ty,
                first,
                count: if array { BANK } else { 1 },
            });
        }
        Ok(())
    }

    fn writes(&self, sets: &[vk::DescriptorSet]) -> Vec<vk::WriteDescriptorSet<'_>> {
        self.destinations
            .iter()
            .map(|d| {
                let write = vk::WriteDescriptorSet::default()
                    .dst_set(sets[d.set])
                    .dst_binding(d.binding)
                    .descriptor_type(d.ty);
                if d.ty == STORAGE {
                    write.buffer_info(std::slice::from_ref(&self.buffers[d.first]))
                } else {
                    write.image_info(&self.images[d.first..d.first + d.count])
                }
            })
            .collect()
    }
}

pub(super) fn allocate(
    device: &Device,
    frame: FrameGeneration,
    packets: &[Packet],
) -> Result<Batch> {
    let mut refusals = std::collections::BTreeMap::new();
    for (index, packet) in packets.iter().enumerate() {
        let (Some(_), Some(storage)) = (&packet.pipeline, &packet.storage) else {
            continue;
        };
        if let Some(why) = usage_refusal(&storage.writes) {
            sv_core::startup_guard_log::observe_once("depth descriptor buffer usage refusal", {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                why.hash(&mut h);
                h.finish()
            }, || format!("depth packet {index} refused: {why}"));
            refusals.insert(index, why);
        }
    }
    let (ordinary, material) = packets
        .iter()
        .enumerate()
        .filter(|(i, _)| !refusals.contains_key(i))
        .filter_map(|(_, p)| p.pipeline.as_ref().and(p.storage.as_ref()))
        .fold((0, 0), |(o, m), storage| {
            if storage.plan.bindings.len() == MATERIAL {
                (o, m + 1)
            } else {
                (o + 1, m)
            }
        });
    let count = counts(ordinary, material)?;
    let eligible = count.sets as usize;
    let mut batch = Batch {
        device: device.clone(),
        pool: vk::DescriptorPool::null(),
        sets: vec![None; packets.len()],
        pipelines: Vec::with_capacity(eligible),
        leases: Vec::new(),
        refusals,
    };
    if eligible == 0 {
        return Ok(batch);
    }
    let mut layouts = Vec::with_capacity(eligible);
    let mut indices = Vec::with_capacity(eligible);
    let mut updates = Updates {
        buffers: Vec::with_capacity(count.storage as usize),
        images: Vec::with_capacity((count.sampled + count.samplers) as usize),
        destinations: Vec::with_capacity(count.total as usize),
        leases: Vec::with_capacity(count.total as usize),
    };
    for (index, packet) in packets.iter().enumerate() {
        let (Some(pipeline), Some(storage)) = (&packet.pipeline, &packet.storage) else {
            continue;
        };
        if batch.refusals.contains_key(&index) {
            continue;
        }
        let sets = pipeline.set_layouts();
        ensure!(
            sets.len() == 1
                && sets[0] != vk::DescriptorSetLayout::null()
                && pipeline.layouts.samplers.is_empty(),
            "packet {index} needs one descriptor set without immutable samplers"
        );
        ensure!(
            storage.plan.owner_claims.is_empty()
                && storage.plan.bindings.iter().all(|b| b.immutable.is_none()
                    && b.source != Source::GlobalSamplers
                    && b.stages == vk::ShaderStageFlags::MESH_EXT),
            "packet {index} does not have a complete mesh layout"
        );
        updates
            .append(
                layouts.len(),
                frame,
                storage.frame,
                storage
                    .plan
                    .bindings
                    .iter()
                    .map(|b| (b.binding, b.ty, b.source == Source::MaterialImageBank)),
                &storage.writes,
            )
            .with_context(|| format!("depth packet {index}"))?;
        layouts.push(sets[0]);
        indices.push(index);
        batch.pipelines.push(pipeline.clone());
    }
    ensure!(
        updates.leases.len() == count.total as usize,
        "depth descriptor count changed"
    );
    let sizes: Vec<_> = [
        (STORAGE, count.storage),
        (SAMPLED, count.sampled),
        (SAMPLER, count.samplers),
    ]
    .into_iter()
    .filter(|&(_, n)| n != 0)
    .map(|(ty, n)| vk::DescriptorPoolSize::default().ty(ty).descriptor_count(n))
    .collect();
    let pool_info = vk::DescriptorPoolCreateInfo::default()
        .max_sets(count.sets)
        .pool_sizes(&sizes);
    // SAFETY: counts cover every validated layout. Assign directly to the
    // owner so any subsequent failure also frees the entire pool.
    batch.pool = unsafe { device.create_descriptor_pool(&pool_info, None) }?;
    let allocation = vk::DescriptorSetAllocateInfo::default()
        .descriptor_pool(batch.pool)
        .set_layouts(&layouts);
    // SAFETY: the pipelines own all the layouts and outlive the private pool.
    let sets = unsafe { device.allocate_descriptor_sets(&allocation) }?;
    ensure!(
        sets.len() == eligible,
        "depth descriptor allocation count changed"
    );
    for (index, &set) in indices.into_iter().zip(&sets) {
        batch.sets[index] = Some(set);
    }
    // SAFETY: updates owns all backing vectors. Borrow only after the final
    // append and keep every resource lease alive through pool retirement.
    let writes = updates.writes(&sets);
    unsafe { device.update_descriptor_sets(&writes, &[]) };
    batch.leases = updates.leases;
    Ok(batch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_reader_draws::BufferSlice;
    use ash::vk::Handle;

    #[test]
    fn exact_pool_counts_and_overflow() -> Result<()> {
        assert_eq!(counts(0, 0)?.total, 0);
        assert_eq!(counts(957, 0)?.storage, 3828);
        assert_eq!(
            counts(957, 3)?,
            Counts {
                sets: 960,
                storage: 3861,
                sampled: 24,
                samplers: 9,
                total: 3894
            }
        );
        assert!(counts(u32::MAX as usize / 4 + 1, 0).is_err());
        assert!(counts(0, u32::MAX as usize / 22 + 1).is_err());
        Ok(())
    }

    fn write(binding: u32) -> DescriptorWrite {
        DescriptorWrite {
            set: 0,
            binding,
            ty: STORAGE,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(BufferSlice {
                buffer: vk::Buffer::from_raw(1),
                offset: 256,
                range: 128,
                lease: Arc::new(()),
            }),
        }
    }

    #[test]
    fn distinct_set_zero_buffers_match_layout_and_frame() -> Result<()> {
        let frame = FrameGeneration::synthetic(1, 7);
        let layout = [2, 4, 6, 9].map(|b| (b, STORAGE, false));
        let writes = [9, 2, 6, 4].map(write);
        let check = |w: &[DescriptorWrite]| {
            Updates::default().append(0, frame, frame, layout.into_iter(), w)
        };
        check(&writes)?;
        assert!(
            Updates::default()
                .append(
                    0,
                    frame,
                    FrameGeneration::synthetic(2, 7),
                    layout.into_iter(),
                    &writes
                )
                .is_err()
        );
        assert!(check(&writes[..3]).is_err());
        let mut bad = layout;
        bad[1] = bad[0];
        assert!(
            Updates::default()
                .append(0, frame, frame, bad.into_iter(), &writes)
                .is_err()
        );
        let mut bad = writes.clone();
        bad[1].binding = 9;
        assert!(check(&bad).is_err());
        bad[1].binding = 3;
        assert!(check(&bad).is_err());
        let mut bad = writes.clone();
        bad[0].set = 1;
        assert!(check(&bad).is_err());
        bad[0].set = 0;
        bad[0].ty = vk::DescriptorType::UNIFORM_BUFFER;
        assert!(check(&bad).is_err());
        let mut bad = writes;
        bad[0].resource = DescriptorResource::Sampler(Arc::new(()));
        assert!(check(&bad).is_err());
        Ok(())
    }

    fn image() -> NativeBinding {
        NativeBinding::Image {
            owner: "depth test",
            role: crate::startup_reader_chokes::ImageRole::Sampled,
            image: vk::Image::from_raw(2),
            view: vk::ImageView::from_raw(3),
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D {
                width: 8,
                height: 8,
                depth: 1,
            },
            usage: vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(()),
        }
    }

    #[test]
    fn material_descriptors_cover_all_elements_and_reject_wrong_shapes() -> Result<()> {
        let frame = FrameGeneration::synthetic(1, 7);
        let layout: [_; MATERIAL] = std::array::from_fn(|i| {
            let binding = i as u32;
            (binding, material_type(binding).unwrap(), binding == 8)
        });
        let mut writes = layout.map(|(binding, ty, bank)| {
            let mut w = write(binding);
            w.ty = ty;
            if bank {
                w.resource = DescriptorResource::ImageArray(vec![image(); 5].into());
            } else if ty == SAMPLED {
                w.resource = DescriptorResource::Image {
                    binding: image(),
                    layout_use: ImageUse::Sampled,
                };
            } else if ty == SAMPLER {
                w.sampler = vk::Sampler::from_raw(4);
                w.resource = DescriptorResource::Sampler(Arc::new(()));
            }
            w
        });
        let mut updates = Updates::default();
        updates.append(0, frame, frame, layout.into_iter(), &writes)?;
        assert_eq!(
            (
                updates.buffers.len(),
                updates.images.len(),
                updates.leases.len()
            ),
            (11, 11, 22)
        );
        let vk_writes = updates.writes(&[vk::DescriptorSet::from_raw(1)]);
        assert_eq!(vk_writes.len(), 18);
        assert_eq!(vk_writes[8].descriptor_count, 5);
        assert_eq!(vk_writes[8].p_image_info, updates.images.as_ptr());
        assert_eq!(vk_writes[10].p_image_info, &updates.images[5] as *const _);
        assert_eq!(
            updates.images[5].image_layout,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
        );
        assert_eq!(updates.images[8].sampler, vk::Sampler::from_raw(4));
        let mut bad = layout;
        bad[8].2 = false;
        assert!(
            Updates::default()
                .append(0, frame, frame, bad.into_iter(), &writes)
                .is_err()
        );
        let check = |w: &[DescriptorWrite]| {
            Updates::default().append(0, frame, frame, layout.into_iter(), w)
        };
        writes[14].sampler = vk::Sampler::null();
        assert!(check(&writes).is_err());
        writes[14].sampler = vk::Sampler::from_raw(4);
        for n in [4, 6] {
            writes[8].resource = DescriptorResource::ImageArray(vec![image(); n].into());
            assert!(check(&writes).is_err());
        }
        writes[8].resource = DescriptorResource::ImageArray(vec![image(); 5].into());
        writes[10].resource = DescriptorResource::Image {
            binding: image(),
            layout_use: ImageUse::Storage,
        };
        assert!(check(&writes).is_err());
        Ok(())
    }
}
