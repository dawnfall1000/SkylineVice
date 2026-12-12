//! 001AE14C primary list, USER[10] bits 28 and 27 set. Both
//! selection and output are the retained results of the matching flush.
use crate::sched::startup_instance_culling::ProxyRows;
use crate::startup_reader_chokes as chokes;
use crate::startup_reader_draws::{self as draws, DescriptorResource, DescriptorWrite, SlotTarget};
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, Source};
use crate::vk_device::{self, EnabledShaderFeatures};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_shader::{BindingDetail, Comp, DescKind, Descriptor, Lowered, Stage};

const MESH: vk::ShaderStageFlags = vk::ShaderStageFlags::MESH_EXT;
const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
const TEXEL: vk::DescriptorType = vk::DescriptorType::UNIFORM_TEXEL_BUFFER;
const BANK: &str = "USER[0]{0x20}+0x0[]";

#[derive(Clone, Copy, Debug)]
enum Role {
    Block(u32),
    Bank,
    Count(u32),
}

fn verify(d: &Descriptor, role: Role) -> Result<()> {
    use BindingDetail::*;
    let (kind, detail, source_ok) = match role {
        Role::Block(byte) => (
            DescKind::StorageBuffer,
            Single,
            d.source == sv_shader::ResourcePath::user(2, byte),
        ),
        Role::Bank => (
            DescKind::TexelBuffer {
                storage: false,
                comp: Comp::Uint,
            },
            RuntimeUniformTexelArray { entry_bytes: 16 },
            d.source.key() == BANK,
        ),
        Role::Count(array_binding) => (
            DescKind::StorageBuffer,
            RuntimeUniformTexelCount { array_binding },
            d.source.key() == BANK,
        ),
    };
    ensure!(
        d.set == 0 && !d.writable && d.kind == kind && d.detail == detail && source_ok,
        "primary mesh list expected read-only {role:?} {kind:?} {detail:?}, received {d:?}"
    );
    Ok(())
}

// The two table fields come from the mounted pass side table. Descriptor
// numbers, including the bank count's reference, belong to the lowered variant.
fn descriptor_indices(descriptors: &[Descriptor], offsets: (u32, u32)) -> Result<[u32; 4]> {
    ensure!(
        offsets.0 != offsets.1,
        "primary mesh list overlapping fields {offsets:x?}"
    );
    let mut found = [None; 4];
    for d in descriptors.iter().filter(|d| d.set == 0) {
        let path = &d.source;
        let index = if *path == sv_shader::ResourcePath::user(2, offsets.0) {
            0
        } else if *path == sv_shader::ResourcePath::user(2, offsets.1) {
            1
        } else if path.user_sgpr == 0
            && path.chain.as_slice() == [(0x20, true)]
            && path.dynamic
            && path.byte == 0
        {
            match d.detail {
                BindingDetail::RuntimeUniformTexelArray { .. } => 2,
                BindingDetail::RuntimeUniformTexelCount { .. } => 3,
                _ => bail!("primary mesh list malformed {BANK} binding {d:?}"),
            }
        } else {
            continue;
        };
        ensure!(
            found[index].replace(d).is_none(),
            "primary mesh list duplicate source {} {:?}",
            path.key(),
            d.detail
        );
    }
    let [Some(selection), Some(queue), Some(bank), Some(count)] = found else {
        bail!(
            "primary mesh list missing source for offsets {offsets:x?}, bindings {:?}",
            found.map(|d| d.map(|d| d.binding))
        );
    };
    let ids = [selection, queue, bank, count].map(|d| d.binding);
    for id in ids {
        ensure!(
            descriptors
                .iter()
                .filter(|d| d.set == 0 && d.binding == id)
                .count()
                == 1,
            "primary mesh list ambiguous set 0 binding {id}"
        );
    }
    verify(selection, Role::Block(offsets.0))?;
    verify(queue, Role::Block(offsets.1))?;
    verify(bank, Role::Bank)?;
    verify(count, Role::Count(bank.binding))?;
    Ok(ids)
}

/// Original selection, queue-index table, texel array and array-count bindings.
pub(super) fn indices(lowered: &Lowered, offsets: (u32, u32)) -> Result<[u32; 4]> {
    ensure!(
        lowered.stage == Stage::Mesh && lowered.key.family == 0,
        "unsupported proxy mesh program {}",
        lowered.key
    );
    descriptor_indices(&lowered.descriptors, offsets)
}

// Work on a private plan. An error in a later descriptor or upload must
// never leave an unserved binding marked as supplied.
fn detach(plan: &mut BindPlan, d: &Descriptor, role: Role) -> Result<u32> {
    verify(d, role)?;
    let remap = &plan.stage(MESH)?.remap;
    let original = d.binding;
    let mut resolved = remap.iter().filter(|(n, _)| *n == original);
    let &(_, binding) = resolved
        .next()
        .with_context(|| format!("primary mesh list b{original} missing remap"))?;
    ensure!(
        resolved.next().is_none() && remap.iter().filter(|(_, r)| *r == binding).count() == 1,
        "primary mesh list b{original} shared or ambiguous remap {binding}"
    );
    let planned = plan
        .bindings
        .iter_mut()
        .find(|b| b.binding == binding)
        .with_context(|| format!("primary mesh list b{original} missing destination {binding}"))?;
    ensure!(
        planned.kind == d.kind
            && planned.detail == d.detail
            && planned.stages == MESH
            && planned.ty == binder::descriptor_type(&d.kind)
            && planned.immutable.is_none(),
        "primary mesh list b{original} incompatible destination {planned:?}"
    );
    let source = binder::classify(d).map_err(anyhow::Error::msg)?;
    match (&planned.source, planned.slot) {
        (Source::Block { field, class, .. }, Some(key)) => {
            ensure!(
                matches!(role, Role::Block(_))
                    && source == planned.source
                    && key.dword == *field
                    && class.admits(key.table),
                "primary mesh list b{original} unrelated slot {key:?}"
            );
            let (_, target) = plan
                .slots
                .iter_mut()
                .find(|(k, _)| *k == key)
                .with_context(|| format!("primary mesh list b{original} missing slot {key:?}"))?;
            ensure!(
                matches!(*target,SlotTarget::Descriptor {set:0,binding:n,ty:STORAGE,..}
                | SlotTarget::ReadOnlyFrameRoot {binding:n,ty:STORAGE} if n == binding),
                "primary mesh list b{original} unexpected target {target:?}"
            );
            *target = SlotTarget::Unused;
            planned.slot = None;
        }
        (Source::Owner(what), None) => {
            let expected = match source {
                Source::Owner(text) => text,
                Source::Block { dword: 2, .. } if matches!(role, Role::Block(_)) => format!(
                    "{}: global descriptor bank at user dword 2 ({:#x})",
                    d.source.key(),
                    binder::GLOBAL_BANK_CELL
                ),
                _ => bail!("primary mesh list b{original} unproved owner {what}"),
            };
            ensure!(
                *what == expected,
                "primary mesh list b{original} unexpected owner {what}"
            );
            let claim = (MESH, format!("binding {original}: {what}"));
            let index = plan
                .owner_claims
                .iter()
                .position(|c| *c == claim)
                .with_context(|| format!("primary mesh list missing claim {claim:?}"))?;
            plan.owner_claims.remove(index);
        }
        _ => bail!("primary mesh list b{original} unexpected source {planned:?}"),
    }
    Ok(binding)
}

fn storage(info: vk::DescriptorBufferInfo, limits: &vk::PhysicalDeviceLimits) -> Result<()> {
    ensure!(
        info.buffer != vk::Buffer::null()
            && info.range > 0
            && info.range % 4 == 0
            && info.range <= u64::from(limits.max_storage_buffer_range)
            && info.offset % limits.min_storage_buffer_offset_alignment.max(1) == 0
            && info.offset.checked_add(info.range).is_some(),
        "invalid proxy storage window {info:?}"
    );
    Ok(())
}

pub(super) fn claim(
    plan: &BindPlan,
    lowered: &Lowered,
    offsets: (u32, u32),
) -> Result<(BindPlan, [u32; 4])> {
    let [selection, queue, bank, count] = indices(lowered, offsets)?;
    let mut next = plan.clone();
    let mut resolve = |n, role| {
        let d = lowered
            .descriptors
            .iter()
            .find(|d| d.binding == n && d.set == 0)
            .with_context(|| format!("primary mesh list missing descriptor {n}"))?;
        detach(&mut next, d, role)
    };
    let ids = [
        resolve(selection, Role::Block(offsets.0))?,
        resolve(queue, Role::Block(offsets.1))?,
        resolve(bank, Role::Bank)?,
        resolve(count, Role::Count(bank))?,
    ];
    Ok((next, ids))
}

pub(super) fn bind(
    image: usize,
    rec: &mut chokes::Recording<'_>,
    rows: &ProxyRows,
    plan: &mut BindPlan,
    lowered: &Lowered,
    enabled: EnabledShaderFeatures,
    offsets: (u32, u32),
) -> Result<Vec<DescriptorWrite>> {
    rec.key.context("missing proxy frame generation")?;

    ensure!(
        enabled.runtime_descriptor_array()
            && enabled.uniform_texel_buffer_array_non_uniform_indexing(),
        "primary mesh list needs runtimeDescriptorArray and shaderUniformTexelBufferArrayNonUniformIndexing"
    );
    let (next, ids) = claim(plan, lowered, offsets)?;
    let limits = vk_device::with_startup_device(|instance, physical, device| {
        ensure!(
            device.handle() == rec.device.handle(),
            "primary mesh list recording device mismatch"
        );
        // SAFETY: this physical device belongs to the live renderer.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    })?;
    storage(rows.selection, &limits).context("primary mesh list PC164 selection")?;
    let selection = draws::BufferSlice {
        buffer: rows.selection.buffer,
        offset: rows.selection.offset,
        range: rows.selection.range,
        lease: rows.lease.clone(),
    };
    let output = rows.output;
    ensure!(
        output.buffer != vk::Buffer::null() && output.offset == 0 && output.range == 0x40000 * 4,
        "primary mesh list invalid meshlet queue {output:?}"
    );
    // The grid registry marks dedicated queue buffers texel-capable.
    // The shared provider checks R32_UINT support, alignment and texel count.
    let native = chokes::NativeBinding::Buffer {
        owner: "proxy meshlet queue",
        buffer: output.buffer,
        offset: output.offset,
        range: output.range,
        shader_offset: 0,
        element_stride: Some(4),
        format: Some(vk::Format::R32_UINT),
        lease: rows.output_lease.clone(),
    };
    let texel =
        draws::texel_binding(&native, TEXEL).context("primary mesh list PC1E8 queue view")?;
    let metadata = |bytes: &[u8]| -> Result<draws::BufferSlice> {
        let slice = draws::upload(image, bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?;
        ensure!(
            slice.range == bytes.len() as u64,
            "primary mesh list short metadata upload"
        );
        storage(
            vk::DescriptorBufferInfo::default()
                .buffer(slice.buffer)
                .offset(slice.offset)
                .range(slice.range),
            &limits,
        )?;
        Ok(slice)
    };
    // PC1B8 reads only the dword at +7F8. Queue index zero is the
    // sole element of this private bank. No title metadata is patched.
    let table = metadata(&[0; 2048]).context("primary mesh list queue index table")?;
    let count = metadata(&1u32.to_le_bytes()).context("primary mesh list queue count")?;
    (rec.retain)(texel.lease.clone())?;
    let resources = [
        (STORAGE, DescriptorResource::Buffer(selection)),
        (STORAGE, DescriptorResource::Buffer(table)),
        (TEXEL, DescriptorResource::Texel(texel)),
        (STORAGE, DescriptorResource::Buffer(count)),
    ];
    *plan = next;
    Ok(ids
        .into_iter()
        .zip(resources)
        .map(|(binding, (ty, resource))| DescriptorWrite {
            set: 0,
            binding,
            ty,
            resource,
            sampler: vk::Sampler::null(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use sv_shader::ResourcePath;

    fn fixture(d: &Descriptor) -> BindPlan {
        let source = binder::classify(d).unwrap();
        let mut claims = vec![(MESH, "push field buffer_stride_4".to_owned())];
        let mut slots = vec![];
        let slot = match &source {
            Source::Block { field, .. } => {
                let key = draws::SlotKey {
                    stage: 1,
                    table: draws::Table::A,
                    slot: 150,
                    dword: *field,
                };
                slots.push((
                    key,
                    SlotTarget::Descriptor {
                        set: 0,
                        binding: 12,
                        ty: STORAGE,
                        sampler: vk::Sampler::null(),
                        shader_offset_ok: false,
                    },
                ));
                Some(key)
            }
            Source::Owner(what) => {
                let text = format!("binding {}: {what}", d.binding);
                claims.push((MESH, text.clone()));
                claims.push((vk::ShaderStageFlags::FRAGMENT, text));
                None
            }
            _ => unreachable!(),
        };
        let binding = binder::PlannedBinding {
            binding: 12,
            ty: binder::descriptor_type(&d.kind),
            stages: MESH,
            slot,
            immutable: None,
            source,
            detail: d.detail,
            kind: d.kind.clone(),
        };
        let stage = binder::StagePlan {
            flags: MESH,
            remap: vec![(d.binding, 12)],
            push_offset: 0,
            push_dwords: 15,
            user: vec![],
            user_at: 0,
            strides: vec![],
            meshlet_base: Some(11),
        };
        BindPlan::fixture(vec![binding], slots, vec![stage], claims, vec![])
    }

    #[test]
    fn proxy_slots_detach_only_matching_mesh_remaps() {
        for (binding, offset) in [(1, 0x560), (2, 0x320), (8, 0x140)] {
            let role = Role::Block(offset);
            let d = Descriptor {
                set: 0,
                binding,
                source: ResourcePath::user(2, offset),
                kind: DescKind::StorageBuffer,
                detail: BindingDetail::Single,
                writable: false,
            };
            let mut p = fixture(&d);
            let claims = p.owner_claims.clone();
            assert_eq!(detach(&mut p, &d, role).unwrap(), 12);
            assert_eq!(p.slots[0].1, SlotTarget::Unused);
            assert!(p.bindings[0].slot.is_none());
            assert_eq!(p.owner_claims, claims);
            let mut p = fixture(&d);
            p.stages[0].remap.push((4, 12));
            assert!(detach(&mut p, &d, role).is_err());
            let mut bad = d.clone();
            bad.source.byte += 8;
            assert!(verify(&bad, role).is_err());
        }
    }

    #[test]
    fn proxy_bank_claims_preserve_strides_and_fragment_owners() {
        for (binding, kind, detail) in [
            (
                3,
                DescKind::TexelBuffer {
                    storage: false,
                    comp: Comp::Uint,
                },
                BindingDetail::RuntimeUniformTexelArray { entry_bytes: 16 },
            ),
            (
                9,
                DescKind::StorageBuffer,
                BindingDetail::RuntimeUniformTexelCount { array_binding: 3 },
            ),
        ] {
            let d = Descriptor {
                set: 0,
                binding,
                kind,
                detail,
                writable: false,
                source: ResourcePath {
                    user_sgpr: 0,
                    chain: vec![(0x20, true)],
                    byte: 0,
                    dynamic: true,
                },
            };
            let mut p = fixture(&d);
            let role = if binding == 3 {
                Role::Bank
            } else {
                Role::Count(3)
            };
            let mut expected = p.owner_claims.clone();
            expected.remove(1);
            assert_eq!(detach(&mut p, &d, role).unwrap(), 12);
            assert_eq!(p.owner_claims, expected);
            let mut p = fixture(&d);
            p.owner_claims[1].1.push('!');
            assert!(detach(&mut p, &d, role).is_err());
            let mut bad = d.clone();
            bad.writable = true;
            assert!(verify(&bad, role).is_err());
        }
    }

    #[test]
    fn proxy_bank_indices_follow_semantic_offsets_and_array_reference() {
        let block = |binding, offset| Descriptor {
            set: 0,
            binding,
            source: ResourcePath::user(2, offset),
            kind: DescKind::StorageBuffer,
            detail: BindingDetail::Single,
            writable: false,
        };
        let source = ResourcePath {
            user_sgpr: 0,
            chain: vec![(0x20, true)],
            byte: 0,
            dynamic: true,
        };
        let bank = Descriptor {
            set: 0,
            binding: 17,
            source: source.clone(),
            kind: DescKind::TexelBuffer {
                storage: false,
                comp: Comp::Uint,
            },
            detail: BindingDetail::RuntimeUniformTexelArray { entry_bytes: 16 },
            writable: false,
        };
        let count = Descriptor {
            set: 0,
            binding: 2,
            source,
            kind: DescKind::StorageBuffer,
            detail: BindingDetail::RuntimeUniformTexelCount { array_binding: 17 },
            writable: false,
        };
        for offsets in [
            (0x560, 0x320),
            (0x540, 0x300),
            (0x2b0, 0x140),
            (0x3a0, 0x200),
            (0x70, 0x40),
        ] {
            let descriptors = [
                count.clone(),
                block(8, offsets.1),
                block(1, 0x100),
                bank.clone(),
                block(12, offsets.0),
            ];
            let check = |ds: &[Descriptor]| descriptor_indices(ds, offsets);
            assert_eq!(check(&descriptors).unwrap(), [12, 8, 17, 2]);
            assert!(descriptor_indices(&descriptors, (offsets.0, offsets.0)).is_err());
            assert!(check(&descriptors[..4]).is_err());
            let mut bad = descriptors.clone();
            bad[0].detail = BindingDetail::RuntimeUniformTexelCount { array_binding: 3 };
            assert!(check(&bad).is_err());
            let mut bad = descriptors.clone();
            bad[2].binding = 8;
            assert!(check(&bad).is_err());
            let mut bad = descriptors.clone();
            bad[2].source = bad[4].source.clone();
            assert!(check(&bad).is_err());
            let mut bad = descriptors.clone();
            bad[3].source.dynamic = false;
            assert!(check(&bad).is_err());
            let mut bad = descriptors.clone();
            bad[3].kind = DescKind::TexelBuffer {
                storage: false,
                comp: Comp::Float,
            };
            assert!(check(&bad).is_err());
            let mut bad = descriptors.clone();
            bad[4].writable = true;
            assert!(check(&bad).is_err());
            let mut bad = descriptors.to_vec();
            bad.push(Descriptor {
                binding: 18,
                ..bank.clone()
            });
            assert!(check(&bad).is_err());
        }
    }

    #[test]
    fn proxy_storage_window_obeys_alignment_and_limit() {
        let limits = vk::PhysicalDeviceLimits {
            min_storage_buffer_offset_alignment: 16,
            max_storage_buffer_range: 2048,
            ..Default::default()
        };
        let info = vk::DescriptorBufferInfo::default()
            .buffer(vk::Buffer::from_raw(1))
            .range(2048);
        assert!(storage(info, &limits).is_ok());
        assert!(storage(info.offset(4), &limits).is_err());
        assert!(storage(info.range(2052), &limits).is_err());
        assert!(storage(info.range(0), &limits).is_err());
    }
}
