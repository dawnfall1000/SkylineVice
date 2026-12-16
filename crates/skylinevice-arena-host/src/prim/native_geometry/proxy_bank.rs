//! 001AE14C primary list, USER[10] bits 28 and 27 set. Both
//! selection and output are the retained results of the matching flush.
//! 001AE178 uses the cleared list's selection alone.
//! 00300D96 single-list models set bit 28 alone and read the queue directly.
use crate::sched::startup_instance_culling::ProxyRows;
use crate::startup_reader_chokes as chokes;
use crate::startup_reader_draws::{self as draws, DescriptorResource, DescriptorWrite, SlotTarget};
use crate::startup_sv_pixel_binding::binder::{self, BindPlan, Source};
use crate::vk_device::{self, EnabledShaderFeatures};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_shader::{BindingDetail, Comp, DescKind, Descriptor, Lowered, Stage};

const MESH: vk::ShaderStageFlags = vk::ShaderStageFlags::MESH_EXT;
const FRAGMENT: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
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

// Both paths bind the same pair. The count references the original SPIR-V
// binding, before the per-stage layout remap.
fn queue_descriptors(descriptors: &[Descriptor]) -> Result<[&Descriptor; 2]> {
    let mut found = [None; 2];
    for d in descriptors.iter().filter(|d| d.set == 0) {
        let path = &d.source;
        if path.user_sgpr != 0
            || path.chain.as_slice() != [(0x20, true)]
            || !path.dynamic
            || path.byte != 0
        {
            continue;
        }
        let index = match d.detail {
            BindingDetail::RuntimeUniformTexelArray { .. } => 0,
            BindingDetail::RuntimeUniformTexelCount { .. } => 1,
            _ => bail!("mesh list malformed {BANK} binding {d:?}"),
        };
        ensure!(
            found[index].replace(d).is_none(),
            "primary mesh list duplicate source {} {:?}",
            path.key(),
            d.detail
        );
    }
    let [Some(bank), Some(count)] = found else {
        bail!("mesh list missing {BANK} array or count");
    };
    verify(bank, Role::Bank)?;
    verify(count, Role::Count(bank.binding))?;
    unique_binding(descriptors, bank.binding)?;
    unique_binding(descriptors, count.binding)?;
    Ok([bank, count])
}

fn unique_binding(descriptors: &[Descriptor], id: u32) -> Result<()> {
    ensure!(
        descriptors
            .iter()
            .filter(|d| d.set == 0 && d.binding == id)
            .count()
            == 1,
        "mesh list ambiguous set 0 binding {id}"
    );
    Ok(())
}

fn block_descriptor(descriptors: &[Descriptor], offset: u32) -> Result<&Descriptor> {
    let path = sv_shader::ResourcePath::user(2, offset);
    let mut matches = descriptors.iter().filter(|d| d.set == 0 && d.source == path);
    let d = matches
        .next()
        .with_context(|| format!("primary mesh list missing {}", path.key()))?;
    ensure!(
        matches.next().is_none(),
        "primary mesh list duplicate {}",
        path.key()
    );
    verify(d, Role::Block(offset))?;
    unique_binding(descriptors, d.binding)?;
    Ok(d)
}

// Only the primary proxy list uses both pass side-table fields.
fn descriptor_indices(descriptors: &[Descriptor], offsets: (u32, u32)) -> Result<[u32; 4]> {
    ensure!(
        offsets.0 != offsets.1,
        "primary mesh list overlapping fields {offsets:x?}"
    );
    let [bank, count] = queue_descriptors(descriptors)?;
    Ok([
        block_descriptor(descriptors, offsets.0)?.binding,
        block_descriptor(descriptors, offsets.1)?.binding,
        bank.binding,
        count.binding,
    ])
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
    detach_for_proxy(plan, d, role, None)
}

// 0048742C can be a single engine slot read by both stages. The mesh
// shader's private queue index at +7F8 is zero, but PS2489 reads live
// scalar fields from this same row. Keep the original target for the pixel
// stage and redirect only the mesh descriptor to the private table.
// USER[2]+560h has the opposite split for LOD. The mesh selection
// remains at the old binding and the pixel program gets a private record.
fn split_block(plan: &mut BindPlan, index: usize, original: u32, key: draws::SlotKey,
    private_stage: vk::ShaderStageFlags) -> Result<u32> {
    let shared = &plan.bindings[index];
    let binding = shared.binding;
    let fresh = plan.bindings.iter().map(|b| b.binding).max()
        .and_then(|last| last.checked_add(1)).context("proxy queue binding overflow")?;
    ensure!(
        plan.bindings.iter().filter(|b| b.slot == Some(key)).count() == 1
            && plan.slots.iter().filter(|(k, _)| *k == key).count() == 1
            && plan.slots.iter().filter(|(_, target)| matches!(target,
                SlotTarget::Descriptor { set: 0, binding: n, .. }
                | SlotTarget::ReadOnlyFrameRoot { binding: n, .. } if *n == binding || *n == fresh
            )).count() == 1,
        "ambiguous proxy queue slot {key:?}"
    );
    for flags in [MESH, FRAGMENT] {
        let stage = plan.stage(flags)?;
        let mut aliases = stage.remap.iter().filter(|(_, dst)| *dst == binding);
        let &(local, _) = aliases.next().context("missing shared queue remap")?;
        ensure!(
            plan.stages.iter().filter(|s| s.flags == flags).count() == 1
                && aliases.next().is_none()
                && stage.remap.iter().filter(|(src, _)| *src == local).count() == 1,
            "ambiguous {flags:?} proxy queue remap"
        );
    }
    ensure!(
        plan.stages.iter().all(|s| s.remap.iter().all(|&(_, dst)| {
            dst != fresh && (dst != binding || s.flags == MESH || s.flags == FRAGMENT)
        })),
        "unrelated proxy queue remap at {binding} or {fresh}"
    );
    let mut private = shared.clone();
    private.binding = fresh;
    private.stages = private_stage;
    private.slot = None;
    let (_, dst) = plan.stages.iter_mut().find(|s| s.flags == private_stage)
        .and_then(|s| s.remap.iter_mut().find(|(src, _)| *src == original))
        .context("missing private block source")?;
    *dst = fresh;
    plan.bindings[index].stages &= !private_stage;
    plan.bindings.push(private);
    Ok(fresh)
}

fn lod_record_field(mesh: u32, pixel: u32) -> u32 {
    // The linked selection semantic moves in the 1846/1982 global block.
    match (mesh, pixel) {
        // Dirt PS2313/2240 PC4/PC10 use the private USER11 scalar from A150.
        (1955, 2313) | (2076, 2240) => 0x3a0,
        (1850, 1984) | (1852, 1986) | (6401 | 6471, 6423) | (6441, 6390) | (6442, 6391) | (484, 490) => 0x3a0,
        (1846, 1982) => 0x540,
        _ => 0x560,
    }
}

pub(in crate::native_geometry) fn split_lod_record(plan: &mut BindPlan, mesh: &Lowered, pixel: &Lowered) -> Result<u32> {
    let field = lod_record_field(mesh.key.ordinal, pixel.key.ordinal);
    let a = block_descriptor(&mesh.descriptors, field)?;
    let b = block_descriptor(&pixel.descriptors, field)?;
    let source = binder::classify(b).map_err(anyhow::Error::msg)?;
    let mut matched = plan.bindings.iter().enumerate().filter(|(_, row)| row.source == source);
    let (index, row) = matched.next().context("missing shared proxy material slot")?;
    let key = row.slot.context("missing proxy material slot")?;
    ensure!(
        matched.next().is_none() && row.stages == (MESH | FRAGMENT)
            && row.kind == b.kind && row.detail == b.detail && row.ty == STORAGE
            && row.immutable.is_none() && key.stage == 0 && u32::from(key.dword) == field / 8
            && key.table == draws::Table::A
            && plan.stage(MESH)?.remap.contains(&(a.binding, row.binding))
            && plan.stage(FRAGMENT)?.remap.contains(&(b.binding, row.binding)),
        "unexpected proxy material slot {row:?}"
    );
    split_block(plan, index, b.binding, key, FRAGMENT)
}

fn detach_for_proxy(
    plan: &mut BindPlan,
    d: &Descriptor,
    role: Role,
    queue_offset: Option<u32>,
) -> Result<u32> {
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
    let mut destinations = plan.bindings.iter().enumerate().filter(|(_, b)| b.binding == binding);
    let (index, planned) = destinations
        .next()
        .with_context(|| format!("primary mesh list b{original} missing destination {binding}"))?;
    let split = matches!(role, Role::Block(byte) if Some(byte) == queue_offset)
        && planned.stages == (MESH | FRAGMENT)
        && matches!(planned.source, Source::Block { .. })
        && planned.slot.is_some();
    ensure!(
        destinations.next().is_none()
            && planned.kind == d.kind
            && planned.detail == d.detail
            && (planned.stages == MESH || split)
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
            if split {
                return split_block(plan, index, original, key, MESH);
            }
            *target = SlotTarget::Unused;
            plan.bindings[index].slot = None;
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

pub(in crate::native_geometry) fn claim(
    plan: &BindPlan,
    programs: &[binder::StageProgram<'_>],
    lowered: &Lowered,
    offsets: (u32, u32),
) -> Result<(BindPlan, [u32; 4])> {
    let [selection, queue, bank, count] = indices(lowered, offsets)?;
    // Splitting the private mesh table is valid only when the original
    // slot is a read-only frame input for every stage that shares it.
    for &(local, merged) in &plan.stage(MESH)?.remap {
        if local != queue {
            continue;
        }
        for b in plan.bindings.iter().filter(|b| b.binding == merged && b.stages == (MESH | FRAGMENT)) {
            let key = b.slot.context("missing shared queue slot")?;
            ensure!(binder::read_only_frame_buffer(plan, programs, key).is_some(),
                "shared queue slot {key:?} is not a read-only frame row");
        }
    }
    let mut next = plan.clone();
    let mut resolve = |n, role| {
        let d = lowered
            .descriptors
            .iter()
            .find(|d| d.binding == n && d.set == 0)
            .with_context(|| format!("primary mesh list missing descriptor {n}"))?;
        detach_for_proxy(&mut next, d, role, Some(offsets.1))
    };
    let ids = [
        resolve(selection, Role::Block(offsets.0))?,
        resolve(queue, Role::Block(offsets.1))?,
        resolve(bank, Role::Bank)?,
        resolve(count, Role::Count(bank))?,
    ];
    Ok((next, ids))
}

pub(in crate::native_geometry) fn claim_cleared(
    plan: &BindPlan,
    lowered: &Lowered,
    offset: u32,
) -> Result<(BindPlan, u32)> {
    ensure!(
        lowered.stage == Stage::Mesh && lowered.key.family == 0,
        "unsupported cleared proxy mesh program {}",
        lowered.key
    );
    let selection = block_descriptor(&lowered.descriptors, offset)?;
    let mut next = plan.clone();
    let binding = detach(&mut next, selection, Role::Block(offset))?;
    Ok((next, binding))
}

fn claim_queue(plan: &BindPlan, descriptors: &[Descriptor]) -> Result<(BindPlan, [u32; 2])> {
    let [bank, count] = queue_descriptors(descriptors)?;
    let mut next = plan.clone();
    let ids = [
        detach(&mut next, bank, Role::Bank)?,
        detach(&mut next, count, Role::Count(bank.binding))?,
    ];
    Ok((next, ids))
}

pub(super) fn claim_model(plan: &BindPlan, lowered: &Lowered) -> Result<(BindPlan, [u32; 2])> {
    ensure!(
        lowered.stage == Stage::Mesh && lowered.key.family == 0,
        "unsupported model mesh program {}",
        lowered.key
    );
    claim_queue(plan, &lowered.descriptors)
}

pub(super) fn queue_limits(
    rec: &chokes::Recording<'_>,
    enabled: EnabledShaderFeatures,
) -> Result<vk::PhysicalDeviceLimits> {
    ensure!(
        enabled.runtime_descriptor_array()
            && enabled.uniform_texel_buffer_array_non_uniform_indexing(),
        "mesh list needs runtimeDescriptorArray and shaderUniformTexelBufferArrayNonUniformIndexing"
    );
    recording_limits(rec)
}

fn recording_limits(rec: &chokes::Recording<'_>) -> Result<vk::PhysicalDeviceLimits> {
    rec.key.context("missing mesh list frame generation")?;
    vk_device::with_startup_device(|instance, physical, device| {
        ensure!(
            device.handle() == rec.device.handle(),
            "mesh list recording device mismatch"
        );
        // SAFETY: this physical device belongs to the live renderer.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    })
}

pub(in crate::native_geometry) fn metadata(
    image: usize,
    bytes: &[u8],
    limits: &vk::PhysicalDeviceLimits,
) -> Result<draws::BufferSlice> {
    let slice = draws::upload(image, bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?;
    ensure!(
        slice.range == bytes.len() as u64,
        "mesh list short metadata upload"
    );
    storage(
        vk::DescriptorBufferInfo::default()
            .buffer(slice.buffer)
            .offset(slice.offset)
            .range(slice.range),
        limits,
    )?;
    Ok(slice)
}

fn validate_queue(output: &chokes::NativeBinding) -> Result<()> {
    let chokes::NativeBinding::Buffer {
        buffer,
        offset,
        range,
        shader_offset: 0,
        element_stride: Some(4),
        format: Some(vk::Format::R32_UINT),
        ..
    } = output
    else {
        bail!("mesh list requires a stride-4 R32_UINT queue without shader bias");
    };
    ensure!(
        *buffer != vk::Buffer::null()
            && *range != 0
            && *range % 4 == 0
            && *offset % 4 == 0
            && offset.checked_add(*range).is_some(),
        "invalid mesh queue buffer {buffer:?} at {offset} size {range}"
    );
    Ok(())
}

fn queue_resources(
    image: usize,
    rec: &mut chokes::Recording<'_>,
    output: &chokes::NativeBinding,
    bank_count: u32,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<[(vk::DescriptorType, DescriptorResource); 2]> {
    validate_queue(output)?;
    let texel = draws::texel_binding(output, TEXEL).context("mesh list queue view")?;
    let count = metadata(image, &bank_count.to_le_bytes(), limits).context("mesh list queue count")?;
    (rec.retain)(texel.lease.clone())?;
    Ok([
        (TEXEL, DescriptorResource::Texel(texel)),
        (STORAGE, DescriptorResource::Buffer(count)),
    ])
}

fn writes<const N: usize>(
    ids: [u32; N],
    resources: [(vk::DescriptorType, DescriptorResource); N],
) -> Vec<DescriptorWrite> {
    ids.into_iter()
        .zip(resources)
        .map(|(binding, (ty, resource))| DescriptorWrite {
            set: 0,
            binding,
            ty,
            resource,
            sampler: vk::Sampler::null(),
        })
        .collect()
}

/// VS6303 PC80..C4 selects a single private bank at index zero.
pub(super) fn bind_model(
    image: usize,
    rec: &mut chokes::Recording<'_>,
    output: &chokes::NativeBinding,
    plan: &mut BindPlan,
    lowered: &Lowered,
    enabled: EnabledShaderFeatures,
) -> Result<Vec<DescriptorWrite>> {
    let limits = queue_limits(rec, enabled)?;
    let (next, ids) = claim_model(plan, lowered)?;
    let resources = queue_resources(image, rec, output, 1, &limits).context("model mesh list")?;
    *plan = next;
    Ok(writes(ids, resources))
}

fn selection_slice(rows: &ProxyRows, limits: &vk::PhysicalDeviceLimits) -> Result<draws::BufferSlice> {
    storage(rows.selection, limits)?;
    Ok(draws::BufferSlice {
        buffer: rows.selection.buffer,
        offset: rows.selection.offset,
        range: rows.selection.range,
        lease: rows.lease.clone(),
    })
}

/// Mesh 2305/2306 consume the retained selection without a private texel queue.
pub(in crate::native_geometry) fn bind_cleared(
    rec: &chokes::Recording<'_>,
    rows: &ProxyRows,
    plan: &mut BindPlan,
    lowered: &Lowered,
    offset: u32,
) -> Result<Vec<DescriptorWrite>> {
    let limits = recording_limits(rec)?;
    let (next, binding) = claim_cleared(plan, lowered, offset)?;
    let selection = selection_slice(rows, &limits).context("cleared mesh list selection")?;
    *plan = next;
    Ok(writes([binding], [(STORAGE, DescriptorResource::Buffer(selection))]))
}

pub(in crate::native_geometry) fn bind(
    image: usize,
    rec: &mut chokes::Recording<'_>,
    rows: &ProxyRows,
    plan: &mut BindPlan,
    programs: &[binder::StageProgram<'_>],
    lowered: &Lowered,
    enabled: EnabledShaderFeatures,
    offsets: (u32, u32),
) -> Result<Vec<DescriptorWrite>> {
    let limits = queue_limits(rec, enabled)?;
    let (next, ids) = claim(plan, programs, lowered, offsets)?;
    let selection = selection_slice(rows, &limits).context("primary mesh list PC164 selection")?;
    let output = rows.output;
    ensure!(
        output.buffer != vk::Buffer::null() && output.offset == 0 && matches!((rows.bank_count, output.range), (1, 0x100000) | (0, 4)),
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
    // PC1B8 reads only the dword at +7F8. Queue index zero is the
    // descriptor used for size queries even when the bank is empty. No title metadata is patched.
    let table =
        metadata(image, &[0; 2048], &limits).context("primary mesh list queue index table")?;
    let [texel, count] =
        queue_resources(image, rec, &native, rows.bank_count, &limits).context("primary mesh list PC1E8")?;
    let resources = [
        (STORAGE, DescriptorResource::Buffer(selection)),
        (STORAGE, DescriptorResource::Buffer(table)),
        texel,
        count,
    ];
    *plan = next;
    Ok(writes(ids, resources))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use sv_shader::ResourcePath;

    #[test]
    fn dirt_lod_field_requires_the_linked_stage_pair() {
        assert_eq!(lod_record_field(1955, 2313), 0x3a0);
        assert_eq!(lod_record_field(2076, 2240), 0x3a0);
        assert_eq!(lod_record_field(1955, 2240), 0x560);
        assert_eq!(lod_record_field(2076, 2313), 0x560);
        assert_eq!(lod_record_field(1846, 1982), 0x540);
    }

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

    fn shared_queue() -> (BindPlan, Descriptor) {
        let d = Descriptor {
            set: 0,
            binding: 2,
            source: ResourcePath::user(2, 0x320),
            kind: DescKind::StorageBuffer,
            detail: BindingDetail::Single,
            writable: false,
        };
        let mut plan = fixture(&d);
        plan.bindings[0].stages |= FRAGMENT;
        plan.stages.push(binder::StagePlan {
            flags: FRAGMENT,
            remap: vec![(7, 12)],
            meshlet_base: None,
            ..plan.stages[0].clone()
        });
        (plan, d)
    }

    #[test]
    fn shared_queue_preserves_fragment_row_and_only_relocates_mesh() -> Result<()> {
        let (original, d) = shared_queue();
        let mut plan = original.clone();
        let id = detach_for_proxy(&mut plan, &d, Role::Block(0x320), Some(0x320))?;
        assert_eq!(id, 13);
        let mut expected = original.clone();
        expected.bindings[0].stages = FRAGMENT;
        expected.bindings.push(binder::PlannedBinding {
            binding: 13,
            stages: MESH,
            slot: None,
            ..original.bindings[0].clone()
        });
        expected.stages[0].remap = vec![(2, 13)];
        assert_eq!(plan, expected);
        Ok(())
    }

    #[test]
    fn shared_queue_rejects_ambiguous_destinations_without_mutating_the_plan() {
        let (plan, d) = shared_queue();
        let reject = |change: fn(&mut BindPlan)| {
            let mut bad = plan.clone();
            change(&mut bad);
            let before = bad.clone();
            assert!(detach_for_proxy(&mut bad, &d, Role::Block(0x320), Some(0x320)).is_err());
            assert_eq!(bad, before);
        };
        reject(|p| p.stages[0].remap.push((5, 12)));
        reject(|p| p.stages[1].remap.clear());
        reject(|p| p.stages[1].remap.push((5, 12)));
        reject(|p| p.stages[1].remap.push((7, 1)));
        reject(|p| p.stages[1].remap.push((8, 13)));
        reject(|p| p.stages.push(p.stages[1].clone()));
        reject(|p| p.bindings.push(p.bindings[0].clone()));
        reject(|p| p.slots.push(p.slots[0]));
        reject(|p| p.slots[0].1 = SlotTarget::Unused);
        reject(|p| p.bindings[0].stages |= vk::ShaderStageFlags::VERTEX);
        reject(|p| p.bindings[0].slot.as_mut().unwrap().dword += 1);
        reject(|p| p.bindings[0].source = Source::Owner("unrelated".into()));
        reject(|p| p.bindings[0].ty = vk::DescriptorType::UNIFORM_BUFFER);
        reject(|p| p.bindings[0].immutable = Some([0; 4]));
    }

    #[test]
    fn only_the_proven_queue_field_can_be_split() {
        let (mut plan, mut d) = shared_queue();
        let before = plan.clone();
        assert!(detach(&mut plan, &d, Role::Block(0x320)).is_err());
        assert!(detach_for_proxy(&mut plan, &d, Role::Block(0x320), Some(0x560)).is_err());
        d.writable = true;
        assert!(detach_for_proxy(&mut plan, &d, Role::Block(0x320), Some(0x320)).is_err());
        assert_eq!(plan, before);
    }

    #[test]
    fn cleared_proxy_detaches_only_the_exclusive_selection_without_a_queue() -> Result<()> {
        let selection = Descriptor {
            set: 0,
            binding: 1,
            source: ResourcePath::user(2, 0x560),
            kind: DescKind::StorageBuffer,
            detail: BindingDetail::Single,
            writable: false,
        };
        let plan = fixture(&selection);
        let mut mesh = Lowered {
            stage: Stage::Mesh,
            key: sv_shader::StageKey { family: 0, ordinal: 2305 },
            spirv: vec![], workgroup: None, wave: sv_shader::WaveModel::Subgroup,
            required_subgroup_size: None, descriptors: vec![selection.clone()],
            push: Default::default(), vertex_inputs: vec![], vertex_fetches: vec![],
            inputs: vec![], outputs: vec![], uses_lds_dwords: 0, fingerprint: 0,
            notes: vec![], single_sample_contract: false, requires_fragment_quad_control: false,
        };
        let mut expected = plan.clone();
        expected.slots[0].1 = SlotTarget::Unused;
        expected.bindings[0].slot = None;
        for ordinal in [2305, 2306] {
            mesh.key.ordinal = ordinal;
            let (next, binding) = claim_cleared(&plan, &mesh, 0x560)?;
            assert_eq!(binding, 12);
            assert_eq!(next, expected);
        }
        let mut alias = plan.clone();
        alias.bindings[0].stages |= FRAGMENT;
        assert!(claim_cleared(&alias, &mesh, 0x560).is_err());
        assert!(claim_cleared(&plan, &mesh, 0x320).is_err());
        mesh.descriptors.push(Descriptor { binding: 7, ..selection.clone() });
        assert!(claim_cleared(&plan, &mesh, 0x560).is_err());
        mesh.descriptors[1].source.byte = 0x320;
        mesh.descriptors[1].binding = selection.binding;
        assert!(claim_cleared(&plan, &mesh, 0x560).is_err());
        mesh.descriptors.pop();
        mesh.descriptors[0].writable = true;
        assert!(claim_cleared(&plan, &mesh, 0x560).is_err());
        mesh.descriptors[0].writable = false;
        mesh.key.family = 1;
        assert!(claim_cleared(&plan, &mesh, 0x560).is_err());
        assert_eq!(plan, fixture(&selection));
        Ok(())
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

    fn queue_pair() -> [Descriptor; 2] {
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
        [bank, count]
    }

    #[test]
    fn model_queue_uses_only_array_and_count() {
        let [bank, count] = queue_pair();
        let mut plan = fixture(&bank);
        let mut metadata = fixture(&count);
        metadata.bindings[0].binding = 4;
        plan.bindings.extend(metadata.bindings);
        plan.stages[0].remap.push((count.binding, 4));
        plan.owner_claims
            .extend(metadata.owner_claims.into_iter().skip(1));
        let descriptors = [count, bank];
        let original = plan.owner_claims.clone();
        let (next, ids) = claim_queue(&plan, &descriptors).unwrap();
        assert_eq!(ids, [12, 4]);
        assert_eq!(
            next.owner_claims,
            [
                original[0].clone(),
                original[2].clone(),
                original[4].clone()
            ]
        );
        assert_eq!(plan.owner_claims, original);
        assert!(claim_queue(&next, &descriptors).is_err());
        assert!(claim_queue(&plan, &descriptors[..1]).is_err());
        let mut bad = descriptors.clone();
        bad[0].detail = BindingDetail::RuntimeUniformTexelCount { array_binding: 12 };
        assert!(claim_queue(&plan, &bad).is_err());
        let mut bad = descriptors.clone();
        bad[1].source.chain[0].1 = false;
        assert!(claim_queue(&plan, &bad).is_err());
        let mut bad = descriptors.to_vec();
        bad.push(Descriptor {
            binding: 18,
            ..descriptors[0].clone()
        });
        assert!(claim_queue(&plan, &bad).is_err());
        let mut bad_plan = plan.clone();
        bad_plan.bindings.push(plan.bindings[1].clone());
        assert!(claim_queue(&bad_plan, &descriptors).is_err());
        plan.stages[0].remap.push((19, 4));
        assert!(claim_queue(&plan, &descriptors).is_err());
        assert_eq!(plan.owner_claims, original);
    }

    #[test]
    fn model_queue_checks_texel_window_and_format() {
        let queue = |offset, range, stride, format, shader_offset| chokes::NativeBinding::Buffer {
            owner: "model queue test",
            buffer: vk::Buffer::from_raw(1),
            offset,
            range,
            shader_offset,
            element_stride: Some(stride),
            format: Some(format),
            lease: std::sync::Arc::new(()),
        };
        let uint = vk::Format::R32_UINT;
        assert!(validate_queue(&queue(16, 7 * 4, 4, uint, 0)).is_ok());
        assert!(validate_queue(&queue(0, 0, 4, uint, 0)).is_err());
        assert!(validate_queue(&queue(0, 7, 4, uint, 0)).is_err());
        assert!(validate_queue(&queue(0, 28, 8, uint, 0)).is_err());
        assert!(validate_queue(&queue(0, 28, 4, vk::Format::R32_SINT, 0)).is_err());
        assert!(validate_queue(&queue(0, 28, 4, uint, 4)).is_err());
        assert!(validate_queue(&queue(u64::MAX - 3, 4, 4, uint, 0)).is_err());
    }

    #[test]
    fn proxy_bank_indices_follow_semantic_offsets_and_array_reference() {
        let [bank, count] = queue_pair();
        let block = |binding, offset| Descriptor {
            set: 0,
            binding,
            source: ResourcePath::user(2, offset),
            kind: DescKind::StorageBuffer,
            detail: BindingDetail::Single,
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
