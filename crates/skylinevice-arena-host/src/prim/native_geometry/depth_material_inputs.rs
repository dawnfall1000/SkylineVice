//! Mounted stage 0-5136. Publish only a fully served mesh plan while keeping
//! per-supplier evidence for rejected materials.
use super::{
    Banks, BindPlan, Class, DepthProjection, DescriptorResource, DescriptorWrite, Packet,
    PassUserData, PlannedBinding, SlotKey, Slots, Source, Table, TitleMemory, check, common,
    depth_extras, depth_images, depth_push, depth_samplers, inline,
};
use crate::native_geometry::world_material::MaterialOp;
use crate::startup_reader_chokes::{ImageUse, NativeBinding, resolve_binding};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

#[derive(Default)]
pub(super) struct Inputs {
    material: usize,
    plan: Option<BindPlan>,
    promoted: bool,
    writes: BTreeMap<u32, (String, DescriptorWrite)>,
    pending: BTreeSet<u32>,
    push: Option<depth_push::Push>,
    errors: Vec<String>,
    textures: Vec<(u16, usize, Result<Option<NativeBinding>>)>,
    constants: Vec<(u16, usize)>,
}

const OWNERS: [u32; 5] = [8, 14, 15, 16, 17];

fn claims<'a>(
    sources: impl Iterator<Item = (u32, &'a Source)>,
    claims: &[(vk::ShaderStageFlags, String)],
) -> Result<()> {
    ensure!(
        claims.len() == OWNERS.len(),
        "unexpected material claims {claims:?}"
    );
    let mut unmatched = BTreeSet::from(OWNERS);
    for (number, source) in sources {
        if let Source::Owner(what) = source {
            let text = format!("binding {number}: {what}");
            ensure!(
                unmatched.remove(&number)
                    && claims
                        .iter()
                        .any(|(stage, name)| *stage == vk::ShaderStageFlags::MESH_EXT
                            && *name == text),
                "unverified material owner {text}"
            );
        }
    }
    ensure!(
        unmatched.is_empty(),
        "missing material owners {unmatched:?}"
    );
    Ok(())
}

fn fill_bank<T: Clone>(live: &[T]) -> Result<Vec<T>> {
    ensure!(
        (1..=5).contains(&live.len()),
        "invalid live material bank size {}",
        live.len()
    );
    let mut elements = live.to_vec();
    elements.resize(5, live[0].clone());
    Ok(elements)
}

fn validated_write(b: &PlannedBinding, write: &DescriptorWrite) -> Result<()> {
    ensure!(
        b.stages == vk::ShaderStageFlags::MESH_EXT
            && b.immutable.is_none()
            && write.set == 0
            && b.binding == write.binding
            && b.ty == write.ty,
        "material binding {} differs from its write",
        b.binding
    );
    let valid = match (b.binding, b.ty, &write.resource) {
        (8, vk::DescriptorType::SAMPLED_IMAGE, DescriptorResource::ImageArray(elements)) => {
            elements.len() == 5
                && elements
                    .iter()
                    .all(|v| matches!(v, NativeBinding::Image { .. }))
        }
        (
            10..=12,
            vk::DescriptorType::SAMPLED_IMAGE,
            DescriptorResource::Image {
                binding: NativeBinding::Image { .. },
                layout_use: ImageUse::Sampled,
            },
        ) => true,
        (14..=16, vk::DescriptorType::SAMPLER, DescriptorResource::Sampler(_)) => {
            write.sampler != vk::Sampler::null()
        }
        (
            0..=7 | 9 | 13 | 17,
            vk::DescriptorType::STORAGE_BUFFER,
            DescriptorResource::Buffer(_),
        ) => true,
        _ => false,
    };
    ensure!(valid, "wrong resource for binding {}", b.binding);
    Ok(())
}

impl Inputs {
    pub(super) fn promote(&mut self, camera: Option<&DepthProjection>) -> Result<super::Storage> {
        let frame = camera.context("missing material recording frame")?.frame;
        ensure!(
            self.errors.is_empty() && self.pending.is_empty(),
            "material suppliers incomplete"
        );
        let push = self.push.as_ref().context("missing material push")?;
        ensure!(!push.is_empty(), "empty material push");
        let mut plan = self
            .plan
            .take()
            .context("missing populated material plan")?;
        ensure!(
            self.writes.len() == 18
                && self.writes.keys().copied().eq(0..18)
                && plan.bindings.len() == 18
                && plan.bindings.iter().map(|b| b.binding).eq(0..18),
            "material bindings do not exactly cover set zero 0..18"
        );
        for (binding, (_, write)) in plan.bindings.iter().zip(self.writes.values()) {
            validated_write(binding, write)?;
        }
        claims(
            plan.bindings.iter().map(|b| (b.binding, &b.source)),
            &plan.owner_claims,
        )?;
        // All five claims and all eighteen writes were verified above. Only
        // this populated clone is promoted, never the shared reflection plan.
        plan.owner_claims.clear();
        plan.bindings[8].source = Source::MaterialImageBank;
        self.promoted = true;
        Ok(super::Storage {
            push: push.clone(),
            selector_dword: 10,
            plan,
            writes: self
                .writes
                .values()
                .map(|(_, write)| write.clone())
                .collect(),
            frame,
        })
    }

    fn add(&mut self, slot: String, write: DescriptorWrite) {
        if self.pending.remove(&write.binding) {
            self.writes.insert(write.binding, (slot, write));
        } else {
            self.errors
                .push(format!("unexpected or duplicate binding {}", write.binding));
        }
    }

    fn result<T>(&mut self, supplier: &str, result: Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.errors.push(format!("{supplier}: {error:#}"));
                None
            }
        }
    }
}

fn material_field(user: &PassUserData, source: &Source, key: Option<SlotKey>) -> bool {
    user.block_owner(2) == Some(0)
        && matches!(
            source,
            Source::Block {
                dword: 2,
                field: 172,
                class: Class::Buffer16
            }
        )
        && matches!(
            key,
            Some(SlotKey {
                stage: 0,
                table: Table::A,
                slot: 150,
                dword: 172
            })
        )
}

fn record(
    packet: &Packet,
    b: &PlannedBinding,
    user: &PassUserData,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<DescriptorWrite> {
    ensure!(
        packet.plan.ops.contains(&MaterialOp::DepthPayloadRequired),
        "no material payload request"
    );
    ensure!(
        b.binding == 7
            && b.stages == vk::ShaderStageFlags::MESH_EXT
            && b.ty == vk::DescriptorType::STORAGE_BUFFER
            && material_field(user, &b.source, b.slot),
        "binding 7 is not the reflected USER[2]+560h A150 record"
    );
    let binding = packet.binding.as_ref().context("missing material slice")?;
    let (number, info, scalar) = binding.mesh_inputs();
    let slice = binding.slice().buffer_slice();
    ensure!(
        number == b.binding
            && scalar == (11, 0)
            && slice.range == 80
            && (info.buffer, info.offset, info.range) == (slice.buffer, slice.offset, slice.range),
        "material slice and relative USER[11] disagree"
    );
    check(&slice, limits)?;
    Ok(DescriptorWrite {
        set: 0,
        binding: b.binding,
        ty: b.ty,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Buffer(slice),
    })
}

fn bank_descriptor(user: &PassUserData, d: &sv_shader::Descriptor) -> Result<()> {
    use sv_shader::{BindingDetail, DescKind, ImageDim};
    let path = &d.source;
    ensure!(
        user.global == Some(0)
            && user.block_owner(0).is_none()
            && d.set == 0
            && !d.writable
            && path.user_sgpr == 0
            && path.chain == [(0x10, true)]
            && path.byte == 0
            && path.dynamic,
        "unexpected material bank path {:?}",
        path
    );
    ensure!(
        matches!(
            (d.binding, &d.kind, d.detail),
            (
                8,
                DescKind::SampledImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    ..
                },
                BindingDetail::RuntimeSampledImageArray {
                    entry_bytes: 32,
                    dim: ImageDim::D2
                }
            ) | (
                17,
                DescKind::StorageBuffer,
                BindingDetail::RuntimeSampledImageCount { array_binding: 8 }
            )
        ),
        "unexpected material bank descriptor {:?}",
        d
    );
    Ok(())
}

fn bank_pair(
    packet: &Packet,
    plan: &BindPlan,
    inputs: &Inputs,
    index: usize,
    banks: &mut Banks,
    limits: &Result<vk::PhysicalDeviceLimits>,
    user: Option<PassUserData>,
) -> Result<(DescriptorWrite, DescriptorWrite, Vec<u32>)> {
    let bank = banks
        .entries
        .remove(&index)
        .context("missing material bank resolution")??;
    let validate = || -> Result<DescriptorWrite> {
        ensure!(
            inputs.writes.contains_key(&7)
                && inputs.pending.contains(&8)
                && inputs.pending.contains(&17),
            "bank requires this packet's bound record and both pending destinations"
        );
        let user = user.context("missing material user data")?;
        let program = packet
            .program
            .as_ref()
            .context("missing material program")?;
        let stage = &program.pass.mesh().lowered;
        ensure!(
            (stage.key.family, stage.key.ordinal) == (0, 5136),
            "unexpected material bank stage"
        );
        let flags = vk::ShaderStageFlags::MESH_EXT;
        let remap = &plan.stage(flags)?.remap;
        for (number, ty) in [
            (8, vk::DescriptorType::SAMPLED_IMAGE),
            (17, vk::DescriptorType::STORAGE_BUFFER),
        ] {
            let d = stage
                .descriptors
                .iter()
                .find(|d| d.set == 0 && d.binding == number)
                .with_context(|| format!("missing reflected binding {number}"))?;
            bank_descriptor(&user, d)?;
            let b = plan
                .bindings
                .iter()
                .find(|b| b.binding == number)
                .with_context(|| format!("missing planned binding {number}"))?;
            ensure!(
                remap.contains(&(number, number))
                    && b.stages == flags
                    && b.ty == ty
                    && b.slot.is_none()
                    && matches!(b.source, Source::Owner(_))
                    && b.kind == d.kind
                    && b.detail == d.detail,
                "material binding {number} differs from reflection"
            );
        }
        ensure!(
            !bank.elements.is_empty()
                && bank.elements.len() == bank.ids.len()
                && u32::from_le_bytes(bank.count) as usize == bank.elements.len(),
            "material count differs from dense bank"
        );
        ensure!(
            bank.elements
                .iter()
                .all(|v| matches!(v, NativeBinding::Image { .. })),
            "material bank contains non-image"
        );
        if let Some(error) = &banks.upload_error {
            anyhow::bail!("count upload: {error}");
        }
        let count = banks
            .counts
            .get(&index)
            .context("missing matching bank count slice")?;
        ensure!(count.range == 4, "bank count range is not four bytes");
        check(
            count,
            limits.as_ref().map_err(|why| anyhow::anyhow!("{why:#}"))?,
        )?;
        Ok(DescriptorWrite {
            set: 0,
            binding: 17,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Buffer(count.clone()),
        })
    };
    let count = validate().with_context(|| format!("heap IDs {:x?}", bank.ids))?;
    let images = DescriptorWrite {
        set: 0,
        binding: 8,
        ty: vk::DescriptorType::SAMPLED_IMAGE,
        sampler: vk::Sampler::null(),
        // The layout is fixed at five, while b17 retains the original live count.
        resource: DescriptorResource::ImageArray(fill_bank(&bank.elements)?.into()),
    };
    Ok((images, count, bank.ids))
}

pub(super) fn prepare(
    mem: &dyn TitleMemory,
    packet: &Packet,
    camera: Option<&DepthProjection>,
    limits: &Result<vk::PhysicalDeviceLimits>,
    rows: &depth_extras::Rows,
    index: usize,
    banks: &mut Banks,
) -> Inputs {
    let mut out = Inputs {
        material: packet.item.material,
        ..Default::default()
    };
    out.errors.extend(rows.errors.iter().cloned());
    for op in &packet.plan.ops {
        match op {
            MaterialOp::Texture { slot, texture } => {
                out.textures.push((
                    *slot,
                    texture.record,
                    resolve_binding(packet.plan.image, texture.record),
                ));
            }
            MaterialOp::Constant { slot, bytes } => out.constants.push((*slot, bytes.len())),
            _ => {}
        }
    }
    let Some(linked) = packet.linked.as_ref() else {
        out.errors.push("missing material link".into());
        return out;
    };
    if !linked.link.misses.is_empty() {
        out.errors.push(format!(
            "unresolved FXDB semantics {:?}",
            linked.link.misses
        ));
    }
    let mut plan = linked.plan.clone();
    out.pending.extend(plan.bindings.iter().map(|b| b.binding));
    let user = out.result(
        "user layout",
        PassUserData::from_link_bytes(linked.link.user),
    );
    let slots = out.result(
        "camera slots",
        camera
            .context("missing projection")
            .and_then(|c| Slots::new(linked.slot, c.t_id, c.p_id)),
    );
    if let Err(error) = limits {
        out.errors.push(format!("device limits: {error:#}"));
    }
    if let (Some(user), Ok(limits)) = (user, limits) {
        if let Some(writes) = out.result("inline", inline(packet, &mut plan, &user, limits)) {
            for w in writes {
                out.add("inline[0][0]".into(), w);
            }
        }
        let payload = plan
            .bindings
            .iter()
            .find(|b| b.binding == 7)
            .context("missing binding 7")
            .and_then(|b| record(packet, b, &user, limits));
        if let Some(w) = out.result("A150", payload) {
            out.add("A[150]".into(), w);
        }
        for spec in depth_extras::SPECS {
            let slot = format!("{:?}[{}]", spec.key.table, spec.key.slot);
            if let Some(write) = out.result(&slot, rows.write(index, &spec, &plan, &user, limits)) {
                out.add(slot, write);
            }
        }
        if let (Some(camera), Some(slots)) = (camera, slots) {
            for b in &plan.bindings {
                let Some(key) = b.slot else { continue };
                let Ok(role) = slots.role(&user, &b.source, key) else {
                    continue;
                };
                let slot = format!("{:?}[{}]", key.table, key.slot);
                if let Some(w) = out.result(&slot, common(packet, camera, role, b, limits)) {
                    out.add(slot, w);
                }
            }
        }
    }
    if let Some(user) = user {
        for number in [10, 11, 12] {
            let fixed = plan
                .bindings
                .iter()
                .find(|b| b.binding == number)
                .context("missing fixed image binding")
                .and_then(|b| {
                    Ok((
                        b.slot.context("missing fixed image slot")?,
                        depth_images::fixed(mem, packet.plan.image, &user, b)?,
                    ))
                });
            if let Some((key, write)) = out.result(&format!("image b{number}"), fixed) {
                out.add(format!("{:?}[{}]", key.table, key.slot), write);
            }
        }
    }
    let pair = bank_pair(packet, &plan, &out, index, banks, limits, user);
    if let Some((images, count, ids)) = out.result("image bank", pair) {
        out.add(format!("bank IDs {ids:x?}"), images);
        out.add(format!("bank count {}", ids.len()), count);
    }
    if let Some(writes) = out.result("samplers", depth_samplers::writes(packet, &plan)) {
        for (slot, w) in writes {
            out.add(format!("sampler[{slot}]"), w);
        }
    }
    out.push = out.result("material push", depth_push::material(packet, &plan));
    out.plan = Some(plan);
    out
}

pub(super) fn describe(inputs: &[Inputs], line: &mut String) {
    if inputs.is_empty() {
        return;
    }
    let _ = write!(
        line,
        " material_0_5136={} promoted={} material_writes={} material_pushes={}",
        inputs.len(),
        inputs.iter().filter(|i| i.promoted).count(),
        inputs.iter().map(|i| i.writes.len()).sum::<usize>(),
        inputs.iter().filter(|i| i.push.is_some()).count()
    );
    for i in inputs {
        let served: Vec<_> = i
            .writes
            .iter()
            .map(|(binding, (slot, _))| (*binding, slot))
            .collect();
        let push_bytes = i
            .push
            .as_ref()
            .map(|push| push.iter().map(|(_, _, b)| b.len()).sum::<usize>());
        let _ = write!(
            line,
            " material={:#x} served(binding,slot)={served:?} push_bytes={push_bytes:?} unresolved={:?} errors={:?}",
            i.material, i.pending, i.errors
        );
        for (id, record, state) in &i.textures {
            let _ = write!(
                line,
                " texture(id={id:#x} record={record:#x} state={state:?})"
            );
        }
        for (id, len) in &i.constants {
            let _ = write!(line, " constant(id={id:#x} bytes={len})");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_claims_require_exact_stage_text_and_binding_set() {
        let sources = OWNERS.map(|n| (n, Source::Owner(format!("path{n}"))));
        let bindings = || sources.iter().map(|(n, s)| (*n, s));
        let mut names = OWNERS.map(|n| {
            (
                vk::ShaderStageFlags::MESH_EXT,
                format!("binding {n}: path{n}"),
            )
        });
        assert!(claims(bindings(), &names).is_ok());
        assert!(claims(bindings(), &names[..4]).is_err());
        names[1].0 = vk::ShaderStageFlags::FRAGMENT;
        assert!(claims(bindings(), &names).is_err());
        names[1].0 = vk::ShaderStageFlags::MESH_EXT;
        names[1].1.push('!');
        assert!(claims(bindings(), &names).is_err());
        names[1] = names[2].clone();
        assert!(claims(bindings(), &names).is_err());
    }

    #[test]
    fn fixed_material_layout_repeats_first_live_image_without_changing_live_count() {
        let live = vec![3, 4, 9];
        assert_eq!(fill_bank(&live).unwrap(), [3, 4, 9, 3, 3]);
        assert_eq!(live.len(), 3);
        assert_eq!(fill_bank(&[1, 2, 3, 4, 5]).unwrap(), [1, 2, 3, 4, 5]);
        assert!(fill_bank::<u32>(&[]).is_err());
        assert!(fill_bank(&[0; 6]).is_err());
    }

    #[test]
    fn bank_requires_exact_runtime_image_and_count_path() -> Result<()> {
        use sv_shader::{BindingDetail, DescKind, Descriptor, ImageDim, ResourcePath};
        let user = PassUserData {
            global: Some(0),
            ..Default::default()
        };
        let mut d = Descriptor {
            set: 0,
            binding: 8,
            writable: false,
            kind: DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                comp: sv_shader::Comp::Float,
            },
            detail: BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim: ImageDim::D2,
            },
            source: ResourcePath {
                user_sgpr: 0,
                chain: vec![(16, true)],
                byte: 0,
                dynamic: true,
            },
        };
        bank_descriptor(&user, &d)?;
        d.detail = BindingDetail::RuntimeSampledImageArray {
            entry_bytes: 16,
            dim: ImageDim::D2,
        };
        assert!(bank_descriptor(&user, &d).is_err());
        d.binding = 17;
        d.kind = DescKind::StorageBuffer;
        d.detail = BindingDetail::RuntimeSampledImageCount { array_binding: 8 };
        bank_descriptor(&user, &d)?;
        d.source.dynamic = false;
        assert!(bank_descriptor(&user, &d).is_err());
        d.source.dynamic = true;
        d.detail = BindingDetail::RuntimeSampledImageCount { array_binding: 9 };
        assert!(bank_descriptor(&user, &d).is_err());
        Ok(())
    }

    #[test]
    fn material_requires_exact_pointer_field_and_mesh_slot() {
        let mut user = PassUserData::default();
        user.tables[0] = Some(2);
        let source = Source::Block {
            dword: 2,
            field: 172,
            class: Class::Buffer16,
        };
        let key = SlotKey {
            stage: 0,
            table: Table::A,
            slot: 150,
            dword: 172,
        };
        assert!(material_field(&user, &source, Some(key)));
        for wrong in [
            SlotKey { slot: 146, ..key },
            SlotKey {
                table: Table::C,
                ..key
            },
            SlotKey { dword: 171, ..key },
            SlotKey { stage: 1, ..key },
        ] {
            assert!(!material_field(&user, &source, Some(wrong)));
        }
        assert!(!material_field(
            &user,
            &Source::InlineBuffer { dword: 2 },
            Some(key)
        ));
        user.tables[0] = Some(4);
        assert!(!material_field(&user, &source, Some(key)));
    }

    #[test]
    fn partial_failures_preserve_other_evidence_without_payload_bytes() {
        let mut inputs = Inputs::default();
        inputs.pending.extend([7, 8]);
        assert!(
            inputs
                .result::<()>("inline", Err(anyhow::anyhow!("no vertex")))
                .is_none()
        );
        assert!(
            inputs
                .result::<()>("sampler", Err(anyhow::anyhow!("no bank")))
                .is_none()
        );
        inputs.constants.push((0x45, 80));
        inputs.push = Some(vec![(vk::ShaderStageFlags::MESH_EXT, 0, vec![0xab; 4])]);
        let mut text = String::new();
        describe(&[inputs], &mut text);
        assert!(text.contains("no vertex") && text.contains("no bank"));
        assert!(text.contains("unresolved={7, 8}") && text.contains("id=0x45 bytes=80"));
        assert!(text.contains("push_bytes=Some(4)") && !text.contains("171"));
    }
}
