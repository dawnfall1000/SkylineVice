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

fn verify(d: &Descriptor) -> Result<()> {
    use BindingDetail::*;
    let (key, kind, detail) = match d.binding {
        1 => ("USER[2]+0x560", DescKind::StorageBuffer, Single),
        2 => ("USER[2]+0x320", DescKind::StorageBuffer, Single),
        3 => (
            BANK,
            DescKind::TexelBuffer {
                storage: false,
                comp: Comp::Uint,
            },
            RuntimeUniformTexelArray { entry_bytes: 16 },
        ),
        9 => (
            BANK,
            DescKind::StorageBuffer,
            RuntimeUniformTexelCount { array_binding: 3 },
        ),
        n => bail!("unowned proxy mesh binding {n}"),
    };
    ensure!(
        d.set == 0 && !d.writable && d.kind == kind && d.detail == detail && d.source.key() == key,
        "primary mesh list expected read-only binding {} {key} {kind:?} {detail:?}, received {d:?}",
        d.binding
    );
    Ok(())
}

// Work on a private plan. An error in a later descriptor or upload must
// never leave an unserved binding marked as supplied.
fn detach(plan: &mut BindPlan, d: &Descriptor) -> Result<u32> {
    verify(d)?;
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
                original <= 2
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
                Source::Block { dword: 2, .. } if original <= 2 => format!(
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

pub(super) fn bind(
    image: usize,
    rec: &mut chokes::Recording<'_>,
    rows: &ProxyRows,
    plan: &mut BindPlan,
    lowered: &Lowered,
    enabled: EnabledShaderFeatures,
) -> Result<Vec<DescriptorWrite>> {
    rec.key.context("missing proxy frame generation")?;
    ensure!(
        lowered.stage == Stage::Mesh && lowered.key.family == 0,
        "unsupported proxy mesh program {}",
        lowered.key
    );
    ensure!(
        enabled.runtime_descriptor_array()
            && enabled.uniform_texel_buffer_array_non_uniform_indexing(),
        "primary mesh list needs runtimeDescriptorArray and shaderUniformTexelBufferArrayNonUniformIndexing"
    );
    let mut next = plan.clone();
    let mut resolve = |n| {
        let d = lowered
            .descriptors
            .iter()
            .find(|d| d.binding == n && d.set == 0)
            .with_context(|| format!("primary mesh list missing descriptor {n}"))?;
        detach(&mut next, d)
    };
    let ids = [resolve(1)?, resolve(2)?, resolve(3)?, resolve(9)?];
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
    let texel = draws::texel_binding(&native, TEXEL).context("primary mesh list PC1E8 queue view")?;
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
        for (binding, offset) in [(1, 0x560), (2, 0x320)] {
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
            assert_eq!(detach(&mut p, &d).unwrap(), 12);
            assert_eq!(p.slots[0].1, SlotTarget::Unused);
            assert!(p.bindings[0].slot.is_none());
            assert_eq!(p.owner_claims, claims);
            let mut p = fixture(&d);
            p.stages[0].remap.push((4, 12));
            assert!(detach(&mut p, &d).is_err());
            let mut bad = d.clone();
            bad.source.byte += 8;
            assert!(verify(&bad).is_err());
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
            let mut expected = p.owner_claims.clone();
            expected.remove(1);
            assert_eq!(detach(&mut p, &d).unwrap(), 12);
            assert_eq!(p.owner_claims, expected);
            let mut p = fixture(&d);
            p.owner_claims[1].1.push('!');
            assert!(detach(&mut p, &d).is_err());
            let mut bad = d.clone();
            bad.writable = true;
            assert!(verify(&bad).is_err());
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
