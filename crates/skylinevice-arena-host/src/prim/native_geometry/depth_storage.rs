//! Job 65 ordinary and material mesh pass storage inputs. Build complete leased writes
//! without mutating the shared linked plan or touching the context tables.
use super::{TitleMemory, depth_extras, depth_techniques::Packet};
use crate::native_mainview::job::DepthProjection;
use crate::startup_reader_chokes::NativeBinding;
use crate::startup_reader_draws::{
    BufferSlice, DescriptorResource, DescriptorWrite, SlotKey, Table,
};
use crate::startup_sv_pixel_binding::binder::{
    BindPlan, Class, PassUserData, PlannedBinding, Source,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;

#[path = "ordinary_storage.rs"]
pub(super) mod ordinary_storage;
#[path = "shadow_camera.rs"]
mod shadow_camera;
#[path = "shadow_rows.rs"]
mod shadow_rows;
#[path = "shadow_slots.rs"]
mod shadow_slots;
#[cfg(test)]
pub(in crate::native_geometry) use shadow_slots::destination as shadow_destination;
#[path = "shadow_storage.rs"]
pub(super) mod shadow_storage;
#[path = "caster_alpha.rs"]
mod caster_alpha;
#[path = "caster_storage.rs"]
pub(super) mod caster_storage;
pub(in crate::native_geometry) use caster_storage::{billboard_inputs, billboard_stride};
#[path = "cascade_samplers.rs"]
mod cascade_samplers;
#[path = "cascade_scalar.rs"]
mod cascade_scalar;
#[path = "cascade_inputs.rs"]
pub(super) mod cascade_inputs;
#[path = "depth_bank.rs"]
mod depth_bank;
pub(in crate::native_geometry) use depth_bank::{material_image, material_gradient_image, TerrainTextures};
#[path = "depth_images.rs"]
mod depth_images;
pub(crate) use depth_images::dictionary_image;
pub(in crate::native_geometry) use depth_images::{fixed_sampled_as, shared_fixed_texture};
#[path = "depth_material_inputs.rs"]
mod depth_material_inputs;
#[path = "depth_push.rs"]
mod depth_push;
#[path = "depth_samplers.rs"]
mod depth_samplers;

pub(crate) struct Storage {
    pub(crate) push: Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>,
    pub(crate) selector_dword: u16,
    pub(crate) plan: BindPlan,
    pub(crate) writes: Vec<DescriptorWrite>,
    pub(crate) frame: sv_frame::FrameGeneration,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Meshlets,
    Transform,
    Projection,
}

struct Slots {
    meshlets: u16,
    transform: u16,
    projection: u16,
}

impl Slots {
    fn new(meshlets: u16, t_id: u16, p_id: u16) -> Result<Self> {
        ensure!(t_id != 0 && p_id != 0, "unpublished camera semantics");
        ensure!(meshlets != t_id >> 2, "transform and meshlet slots alias");
        Ok(Self {
            meshlets,
            transform: t_id >> 2,
            projection: p_id >> 2,
        })
    }

    fn role(&self, user: &PassUserData, source: &Source, key: SlotKey) -> Result<Role> {
        let Source::Block {
            dword,
            field,
            class,
        } = *source
        else {
            bail!("expected a block source for {key:?}");
        };
        ensure!(
            user.block_owner(dword) == Some(key.stage) && field == key.dword,
            "block field mismatch for {key:?}"
        );
        match (class, key.table, key.slot) {
            (Class::Buffer16, Table::A, slot) if slot == self.meshlets => Ok(Role::Meshlets),
            (Class::Buffer16, Table::A, slot) if slot == self.transform => Ok(Role::Transform),
            (Class::Address8, Table::F, slot) if slot == self.projection => Ok(Role::Projection),
            _ => bail!("unserved storage slot {key:?}"),
        }
    }
}

pub(super) fn check(slice: &BufferSlice, limits: &vk::PhysicalDeviceLimits) -> Result<()> {
    ensure!(slice.buffer != vk::Buffer::null(), "missing storage buffer");
    ensure!(
        slice.range != 0 && slice.offset.checked_add(slice.range).is_some(),
        "empty or overflowing storage range"
    );
    let align = limits.min_storage_buffer_offset_alignment.max(1);
    ensure!(
        slice.offset % align == 0 && slice.range <= u64::from(limits.max_storage_buffer_range),
        "storage {}+{} violates alignment {align} or limit {}",
        slice.offset,
        slice.range,
        limits.max_storage_buffer_range
    );
    Ok(())
}

fn meshlets(binding: &NativeBinding, expected: u64) -> Result<BufferSlice> {
    let NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset,
        lease,
        ..
    } = binding
    else {
        bail!("meshlet view is not a buffer");
    };
    ensure!(
        *shader_offset == 0,
        "unhandled meshlet shader bias {shader_offset}"
    );
    ensure!(
        *range == expected,
        "meshlet extent differs from placed range"
    );
    Ok(BufferSlice {
        buffer: *buffer,
        offset: *offset,
        range: *range,
        lease: lease.clone(),
    })
}

fn inline(
    packet: &Packet,
    plan: &mut BindPlan,
    user: &PassUserData,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<Vec<DescriptorWrite>> {
    let mesh = packet.mesh.as_ref().context("missing mesh inputs")?;
    let writes = plan.bind_inline_buffers(|b, dword| {
        ensure!(
            b.stages == vk::ShaderStageFlags::MESH_EXT
                && b.ty == vk::DescriptorType::STORAGE_BUFFER
                && b.slot.is_none()
                && user.inline_element(dword) == Some((0, 0)),
            "unserved vertex inline source {dword}"
        );
        let vertex = &mesh.vertex;
        ensure!(
            mesh.vertex_bytes <= vertex.size,
            "vertex extent exceeds backing"
        );
        let slice = BufferSlice {
            buffer: vertex.buffer,
            offset: vertex.base,
            range: mesh.vertex_bytes,
            lease: vertex.lease.clone(),
        };
        check(&slice, limits)?;
        Ok(slice)
    })?;
    ensure!(writes.len() == 1, "expected one inline vertex descriptor");
    Ok(writes)
}

fn common(
    packet: &Packet,
    camera: &DepthProjection,
    role: Role,
    b: &PlannedBinding,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<DescriptorWrite> {
    let mesh = packet.mesh.as_ref().context("missing mesh inputs")?;
    let linked = packet.linked.as_ref().context("missing linked plan")?;
    ensure!(
        b.stages == vk::ShaderStageFlags::MESH_EXT && b.ty == vk::DescriptorType::STORAGE_BUFFER,
        "binding {} is not mesh-only storage",
        b.binding
    );
    let slice = match role {
        Role::Meshlets => {
            ensure!(
                linked.meshlet_bindings.contains(&b.binding),
                "unmatched meshlet binding"
            );
            meshlets(&mesh.meshlet, mesh.meshlet_range)?
        }
        Role::Transform => {
            let t = packet
                .transform
                .as_ref()
                .context("missing proxy transform")?;
            ensure!(t.range == 128, "invalid transform range");
            t.buffer_slice()
        }
        Role::Projection => camera.slice.buffer_slice(),
    };
    check(&slice, limits).with_context(|| format!("{role:?} binding {}", b.binding))?;
    Ok(DescriptorWrite {
        set: 0,
        binding: b.binding,
        ty: b.ty,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Buffer(slice),
    })
}

fn build(
    packet: &Packet,
    camera: &DepthProjection,
    limits: &vk::PhysicalDeviceLimits,
    pushes: &mut depth_push::Cache,
) -> Result<Storage> {
    let mesh = packet.mesh.as_ref().context("missing mesh inputs")?;
    let linked = packet.linked.as_ref().context("missing linked plan")?;
    ensure!(
        linked.link.misses.is_empty() && linked.plan.owner_claims.is_empty(),
        "unresolved link misses or owner claims"
    );
    ensure!(
        linked.plan.bindings.len() == 4,
        "expected four ordinary storage reads"
    );
    let user = PassUserData::from_link_bytes(linked.link.user)?;
    let slots = Slots::new(linked.slot, camera.t_id, camera.p_id)?;
    let mut plan = linked.plan.clone();
    for b in &plan.bindings {
        ensure!(
            b.stages == vk::ShaderStageFlags::MESH_EXT
                && b.ty == vk::DescriptorType::STORAGE_BUFFER,
            "binding {} is not mesh-only storage",
            b.binding
        );
    }
    let mut writes = inline(packet, &mut plan, &user, limits)?;
    let mut roles = Vec::with_capacity(3);
    for b in &plan.bindings {
        if matches!(b.source, Source::InlineBuffer { .. }) {
            continue;
        }
        let role = slots.role(
            &user,
            &b.source,
            b.slot.context("missing mesh storage slot")?,
        )?;
        ensure!(!roles.contains(&role), "duplicate storage role {role:?}");
        roles.push(role);
        writes.push(common(packet, camera, role, b, limits)?);
    }
    writes.sort_unstable_by_key(|w| w.binding);
    ensure!(
        writes.len() == 4
            && roles.len() == 3
            && writes.windows(2).all(|p| p[0].binding != p[1].binding),
        "incomplete or overlapping mesh storage bindings"
    );
    let (push, selector_dword) = pushes
        .initial(packet, &plan)
        .with_context(|| format!("depth push VS {}", mesh.vertex_stage.ordinal))?;
    Ok(Storage {
        push,
        selector_dword,
        plan,
        writes,
        frame: camera.frame,
    })
}

#[derive(Default)]
pub(super) struct Summary {
    materials: Vec<depth_material_inputs::Inputs>,
    complete: usize,
    writes: usize,
    push_bytes: usize,
    selector_dword: Option<u16>,
    unserved: usize,
    first: Vec<(u32, vk::Buffer, u64, u64)>,
    frame: Option<sv_frame::FrameGeneration>,
    missing: BTreeMap<String, usize>,
}

/// Packet indices remain stable across depth_techniques::upload, including
/// failed heap lookups and ordinary packets interleaved with material packets.
#[derive(Default)]
pub(super) struct Banks {
    entries: BTreeMap<usize, Result<depth_bank::Bank>>,
    counts: BTreeMap<usize, BufferSlice>,
    upload_error: Option<String>,
}

impl Banks {
    pub(super) fn resolve(mem: &dyn TitleMemory, packets: &mut [Packet]) -> Self {
        let mut banks = Self::default();
        for (index, packet) in packets.iter_mut().enumerate() {
            let image = packet.plan.image;
            let material = packet.item.material;
            let effect = packet.plan.effect;
            let Some(raw) = packet.pending_payload() else {
                continue;
            };
            let bank = depth_bank::resolve(mem, image, material, effect, raw);
            if let Ok(bank) = &bank {
                *raw = bank.record;
            }
            banks.entries.insert(index, bank);
        }
        banks
    }

    pub(super) fn upload(
        &mut self,
        ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
        frame: Option<sv_frame::FrameGeneration>,
        packets: &[Packet],
    ) {
        self.counts.clear();
        self.upload_error = None;
        let (indices, counts): (Vec<_>, Vec<_>) = self
            .entries
            .iter()
            .filter_map(|(&i, entry)| {
                packets.get(i)?.binding.as_ref()?;
                Some((i, entry.as_ref().ok()?.count))
            })
            .unzip();
        if counts.is_empty() {
            return;
        }
        let upload = frame
            .context("missing material bank frame")
            .and_then(|frame| {
                crate::native_mainview::job::upload_depth_material_rows::<4>(ctx, frame, &counts)
            });
        match upload {
            Ok(slices) if slices.len() == indices.len() => {
                for (i, slice) in indices.into_iter().zip(slices) {
                    if slice.generation != 0 && slice.range == 4 {
                        self.counts.insert(i, slice.buffer_slice());
                    }
                }
            }
            Ok(slices) => {
                self.upload_error = Some(format!(
                    "returned {} of {} count slices",
                    slices.len(),
                    indices.len()
                ))
            }
            Err(error) => self.upload_error = Some(format!("{error:#}")),
        }
    }
}

pub(super) fn prepare(
    mem: &dyn TitleMemory,
    camera: Option<&DepthProjection>,
    packets: &mut [Packet],
    rows: &depth_extras::Rows,
    mut banks: Banks,
) -> Summary {
    let mut summary = Summary {
        frame: camera.map(|c| c.frame),
        ..Default::default()
    };
    let limits = crate::vk_device::with_startup_device(|instance, physical, _| {
        // SAFETY: the live startup owner supplies the matching physical device.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    });
    let mut pushes = depth_push::Cache::default();
    for (index, packet) in packets.iter_mut().enumerate() {
        let result =
            if let Some((id, record, size)) = packet.plan.ops.iter().find_map(|op| match op {
                crate::native_geometry::world_material::MaterialOp::PendingScalar { id, record, bytes } =>
                    Some((*id, *record, bytes.len())),
                _ => None,
            }) {
                let window = crate::startup_native_pass_slots::native_pass_link(packet.plan.image, packet.plan.pass)
                    .ok().flatten().map(|link| link.user);
                Err(anyhow::anyhow!("{} pass {} pending scalar {id} prebuilt[{record}] bytes={size} user={window:?}",
                    packet.plan.name, packet.plan.pass_ordinal))
            } else if packet.mesh.as_ref().is_some_and(|mesh| {
                (mesh.vertex_stage.family, mesh.vertex_stage.ordinal) == (0, 5136)
            }) {
                let mut inputs = depth_material_inputs::prepare(
                    mem, packet, camera, &limits, rows, index, &mut banks,
                );
                let result = inputs.promote(camera);
                summary.materials.push(inputs);
                result
            } else {
                (|| {
                    let camera = camera.context("missing active projection")?;
                    let limits = limits.as_ref().map_err(|why| anyhow::anyhow!("{why:#}"))?;
                    build(packet, camera, limits, &mut pushes)
                })()
            };
        packet.storage = match result {
            Ok(storage) => {
                summary.push_bytes += storage
                    .push
                    .iter()
                    .map(|(_, _, bytes)| bytes.len())
                    .sum::<usize>();
                if summary.complete == 0 {
                    summary.selector_dword = Some(storage.selector_dword);
                    for w in &storage.writes {
                        if let DescriptorResource::Buffer(s) = &w.resource {
                            summary.first.push((w.binding, s.buffer, s.offset, s.range));
                        }
                    }
                }
                summary.writes += storage.writes.len();
                summary.complete += 1;
                Some(storage)
            }
            Err(error) => {
                summary.unserved += 1;
                *summary.missing.entry(format!("{error:#}")).or_default() += 1;
                None
            }
        };
    }
    summary
}

impl Summary {
    pub(super) fn describe(&self) -> String {
        let mut line = format!(
            "frame={:?} complete={} writes={} push_bytes={} selector_dword={:?} unserved={} first(binding,buffer,offset,range)={:?} missing={:?}",
            self.frame,
            self.complete,
            self.writes,
            self.push_bytes,
            self.selector_dword,
            self.unserved,
            self.first,
            self.missing.iter().take(12).collect::<Vec<_>>()
        );
        depth_material_inputs::describe(&self.materials, &mut line);
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn roles_follow_dynamic_camera_ids_and_exact_reflection() -> Result<()> {
        let slots = Slots::new(614, 0x469, 0x45)?;
        let mut user = PassUserData::default();
        user.tables[1] = Some(4);
        let role = |table, slot, class| {
            slots.role(
                &user,
                &Source::Block {
                    dword: 4,
                    field: 6,
                    class,
                },
                SlotKey {
                    stage: 1,
                    table,
                    slot,
                    dword: 6,
                },
            )
        };
        assert_eq!(role(Table::A, 614, Class::Buffer16)?, Role::Meshlets);
        assert_eq!(role(Table::A, 282, Class::Buffer16)?, Role::Transform);
        assert_eq!(role(Table::F, 17, Class::Address8)?, Role::Projection);
        assert!(role(Table::F, 282, Class::Address8).is_err());
        assert!(role(Table::A, 282, Class::Address8).is_err());
        assert!(Slots::new(282, 0x469, 0x45).is_err());
        let moved = Slots::new(36, 0x121, 0x41)?;
        let key = SlotKey {
            stage: 1,
            table: Table::A,
            slot: 72,
            dword: 5,
        };
        let source = Source::Block {
            dword: 4,
            field: 5,
            class: Class::Buffer16,
        };
        assert_eq!(moved.role(&user, &source, key)?, Role::Transform);
        assert!(
            moved
                .role(&user, &source, SlotKey { stage: 2, ..key })
                .is_err()
        );
        assert!(
            moved
                .role(&user, &source, SlotKey { dword: 2, ..key })
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn storage_checks_limits_and_pins_exact_unbiased_meshlet() -> Result<()> {
        let limits = vk::PhysicalDeviceLimits {
            min_storage_buffer_offset_alignment: 256,
            max_storage_buffer_range: 512,
            ..Default::default()
        };
        let lease: crate::startup_reader_chokes::Lease = Arc::new(());
        let view = |shader_offset| NativeBinding::Buffer {
            owner: "fixture",
            buffer: vk::Handle::from_raw(1),
            offset: 256,
            range: 512,
            shader_offset,
            element_stride: None,
            format: None,
            lease: lease.clone(),
        };
        let slice = meshlets(&view(0), 512)?;
        assert!(Arc::ptr_eq(&slice.lease, &lease));
        check(&slice, &limits)?;
        assert!(meshlets(&view(4), 512).is_err());
        assert!(meshlets(&view(0), 256).is_err());
        for (offset, range) in [(255, 512), (256, 0), (256, 513), (u64::MAX - 255, 512)] {
            assert!(
                check(
                    &BufferSlice {
                        offset,
                        range,
                        ..slice.clone()
                    },
                    &limits
                )
                .is_err()
            );
        }
        assert!(
            check(
                &BufferSlice {
                    buffer: vk::Buffer::null(),
                    ..slice
                },
                &limits
            )
            .is_err()
        );
        Ok(())
    }
}
