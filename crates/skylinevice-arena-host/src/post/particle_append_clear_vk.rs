//! Job 62, 06F6D282. GpuParticleEmit selector 18, variation 0 clears a
//! scalar and 512 append records. The engine supplies the two leased views.

use crate::startup_deferred_tiled_vk::{Binding, Resource, StageBindings, TiledPipeline};
use crate::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use crate::startup_reader_chokes::Recording;
use crate::startup_sv_pixel_binding::lower_stage_with_reflection;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::sync::Arc;
use sv_prim::startup_prim_rawview::NativeRawView;
use sv_shader::{BindingDetail, Comp, DescKind, Descriptor, Options, PushLayout, ResourcePath};

const GROUPS: [u32; 3] = [8, 1, 1];
const LOCAL: [u32; 3] = [64, 1, 1];
const STRIDE: u32 = 8;
const RECORD_BYTES: u64 = (GROUPS[0] * LOCAL[0] * STRIDE) as u64;
const SCALAR_FORMAT: vk::Format = vk::Format::R32_SFLOAT;

// The underlying grid buffer must outlive the texel view. The prepared set
// retains this object and the other raw view through the recording fence.
struct ScalarView {
    device: Device,
    view: vk::BufferView,
    _owner: Arc<NativeRawView>,
}

impl Drop for ScalarView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.view, None) };
    }
}

fn validate_abi(descriptors: &[Descriptor], push: &PushLayout) -> Result<[u32; 5]> {
    let [scalar, records] = descriptors else {
        bail!("CS401 needs the scalar and structured append output");
    };
    ensure!(
        scalar.set == 0
            && scalar.binding == 0
            && scalar.writable
            && scalar.kind
                == (DescKind::TexelBuffer {
                    storage: true,
                    comp: Comp::Float
                })
            && scalar.detail == (BindingDetail::TexelStoreChannels { channels: 1 })
            && scalar.source == ResourcePath::user(2, 0x10)
            && records.set == 0
            && records.binding == 1
            && records.writable
            && records.kind == DescKind::StorageBuffer
            && records.detail == BindingDetail::Single
            && records.source == ResourcePath::user(2, 0),
        "CS401 append output ABI mismatch: {descriptors:?}"
    );
    // The four reserved user SGPR words carry no live scalar values. Only
    // the stride at dword four is consumed for structured element addressing.
    ensure!(
        push.dwords == 5
            && matches!(push.fields.as_slice(), [user, stride]
            if user.name == "user" && user.at == 0 && user.dwords == 4
                && stride.name == "buffer_stride_1" && stride.at == 4 && stride.dwords == 1),
        "CS401 unresolved push fields: {push:?}"
    );
    Ok([0, 0, 0, 0, STRIDE])
}

fn validate_ranges([scalar, records]: &[vk::DescriptorBufferInfo; 2]) -> Result<()> {
    ensure!(
        scalar.buffer != vk::Buffer::null()
            && records.buffer != vk::Buffer::null()
            && scalar.range == 4
            && records.range == RECORD_BYTES,
        "CS401 requires one scalar and 512 eight-byte records"
    );
    let scalar_end = scalar
        .offset
        .checked_add(scalar.range)
        .context("CS401 scalar overflow")?;
    let records_end = records
        .offset
        .checked_add(records.range)
        .context("CS401 record overflow")?;
    ensure!(
        scalar.buffer != records.buffer
            || scalar_end <= records.offset
            || records_end <= scalar.offset,
        "CS401 scalar and append output overlap"
    );
    Ok(())
}

fn synchronize(rec: &Recording<'_>, spans: &[vk::DescriptorBufferInfo; 2], before: bool) {
    // Limit both dependencies to the two outputs, which may share a larger
    // slab with unrelated jobs. Previous readers finish before the clear;
    // later consumers see both the scalar and the initialized records.
    let all = (
        vk::PipelineStageFlags2::ALL_COMMANDS,
        vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE,
    );
    let write = (
        vk::PipelineStageFlags2::COMPUTE_SHADER,
        vk::AccessFlags2::SHADER_STORAGE_WRITE,
    );
    let (src, dst) = if before { (all, write) } else { (write, all) };
    let barriers = spans.map(|span| {
        vk::BufferMemoryBarrier2::default()
            .src_stage_mask(src.0)
            .src_access_mask(src.1)
            .dst_stage_mask(dst.0)
            .dst_access_mask(dst.1)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .buffer(span.buffer)
            .offset(span.offset)
            .size(span.range)
    });
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
        );
    }
}

pub(crate) fn dispatch(
    image: usize,
    rec: &mut Recording<'_>,
    db: &EffectReadiness,
    pass: &PassReadiness,
    scalar: Arc<NativeRawView>,
    records: Arc<NativeRawView>,
) -> Result<()> {
    let PassStages::Compute(id) = pass.stages else {
        bail!("particle append clear requires compute")
    };
    ensure!(
        (id.family, id.ordinal) == (5, 401),
        "append clear expected CS401, got {id:?}"
    );
    ensure!(
        [&scalar, &records].iter().all(|v| v.image == image
            && v.shader_offset == 0
            && v.shape.offset == 0
            && v.shape.range == v.range),
        "CS401 requires full native grid views without a shader byte offset"
    );
    let spans = [scalar.descriptor(), records.descriptor()];
    validate_ranges(&spans)?;
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    let prepared = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard
            .as_ref()
            .context("missing particle append renderer pool")?;
        ensure!(
            pool.device.handle() == rec.device.handle(),
            "CS401 recording device mismatch"
        );
        let instance = &pool.owner.instance;
        let physical = pool.physical;
        let device = &pool.device;
        let features =
            unsafe { instance.get_physical_device_format_properties(physical, SCALAR_FORMAT) };
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            features
                .buffer_features
                .contains(vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER)
                && scalar
                    .offset
                    .is_multiple_of(limits.min_texel_buffer_offset_alignment.max(1)),
            "CS401 requires an aligned R32_SFLOAT storage texel view"
        );
        let cs = lower_stage_with_reflection(
            &input,
            &Options::default(),
            &Default::default(),
            pool.enabled_shader_features,
        )?;
        ensure!(
            cs.workgroup == Some(LOCAL),
            "CS401 unexpected workgroup {:?}",
            cs.workgroup
        );
        let push = validate_abi(&cs.descriptors, &cs.push)?;
        let pipeline = TiledPipeline::build_with_features(
            instance,
            physical,
            device,
            &pool.core_features,
            pool.enabled_shader_features,
            std::slice::from_ref(&cs),
            None,
        )?;
        // CS401 bitcasts 0u into its float texel store. The R32_SFLOAT
        // interpretation writes exactly the four zero bytes of the scalar.
        let info = vk::BufferViewCreateInfo::default()
            .buffer(scalar.buffer)
            .format(SCALAR_FORMAT)
            .offset(scalar.offset)
            .range(scalar.range);
        let view = unsafe { device.create_buffer_view(&info, None) }
            .context("create CS401 scalar view")?;
        let owned = Arc::new(ScalarView {
            device: device.clone(),
            view,
            _owner: scalar,
        });
        let bindings = [
            Binding {
                source: cs.descriptors[0].source.clone(),
                binding: 0,
                resource: Resource::Texel {
                    view,
                    format: SCALAR_FORMAT,
                    comp: Comp::Float,
                    components: 1,
                    storage: true,
                },
                lease: owned,
            },
            Binding {
                source: cs.descriptors[1].source.clone(),
                binding: 1,
                resource: Resource::Buffer(spans[1]),
                lease: records,
            },
        ];
        pipeline.prepare_bindings(&[StageBindings {
            bindings: &bindings,
            push: &push,
        }])?
    };
    prepared.validate_dispatch(rec, GROUPS)?;
    synchronize(rec, &spans, true);
    // Job 62 calls this outside rendering. dispatch retains the prepared
    // pipeline, descriptor set, typed view and both backing generations.
    unsafe { prepared.dispatch(rec, GROUPS)? };
    synchronize(rec, &spans, false);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;
    use sv_shader::PushField;

    #[test]
    fn particle_append_clear_output_ranges() {
        let span = |offset, range| {
            vk::DescriptorBufferInfo::default()
                .buffer(vk::Buffer::from_raw(1))
                .offset(offset)
                .range(range)
        };
        let scalar = span(0, 4);
        assert!(validate_ranges(&[scalar, span(256, 4096)]).is_ok());
        assert!(validate_ranges(&[span(4096, 4), span(0, 4096)]).is_ok());
        assert!(validate_ranges(&[scalar, span(0, 4096)]).is_err());
        assert!(validate_ranges(&[scalar, span(256, 4095)]).is_err());
        assert!(validate_ranges(&[scalar, span(u64::MAX - 4, 4096)]).is_err());
    }

    #[test]
    fn particle_append_clear_reflection() {
        let mut descriptors = [
            Descriptor {
                set: 0,
                binding: 0,
                kind: DescKind::TexelBuffer {
                    storage: true,
                    comp: Comp::Float,
                },
                source: ResourcePath::user(2, 0x10),
                writable: true,
                detail: BindingDetail::TexelStoreChannels { channels: 1 },
            },
            Descriptor {
                set: 0,
                binding: 1,
                kind: DescKind::StorageBuffer,
                source: ResourcePath::user(2, 0),
                writable: true,
                detail: BindingDetail::Single,
            },
        ];
        let mut push = PushLayout {
            dwords: 5,
            fields: vec![
                PushField {
                    name: "user".into(),
                    at: 0,
                    dwords: 4,
                },
                PushField {
                    name: "buffer_stride_1".into(),
                    at: 4,
                    dwords: 1,
                },
            ],
        };
        assert_eq!(validate_abi(&descriptors, &push).unwrap(), [0, 0, 0, 0, 8]);
        descriptors[1].writable = false;
        assert!(validate_abi(&descriptors, &push).is_err());
        descriptors[1].writable = true;
        push.fields[1].at = 3;
        assert!(validate_abi(&descriptors, &push).is_err());
    }
}
