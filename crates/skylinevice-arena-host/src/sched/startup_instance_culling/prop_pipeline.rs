//! Mounted InstanceCulling pipelines for the seven phase 35 stages.
//! The caller retains the buffers and sampled views through the frame fence.

use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, Weak};
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim, Lowered, Stage};

const MAX_BINDINGS: usize = 16;
const STAGE: vk::ShaderStageFlags = vk::ShaderStageFlags::COMPUTE;
const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
const SAMPLED: vk::DescriptorType = vk::DescriptorType::SAMPLED_IMAGE;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(super) enum WorkRecords {
    Bound,
    /// Caller verified descriptorBindingPartiallyBound and proved that
    /// every work-record write is bypassed for the selected stage and inputs.
    Unused,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Pass {
    Cs621,
    Cs619 { images: u32 },
    Cs624 { images: u32 },
    Cs625 { images: u32 },
    Cs629 { images: u32 },
    Cs634 { images: u32 },
    Cs639 { images: u32 },
}

impl Pass {
    fn ordinal(self) -> u32 {
        match self { Self::Cs621 => 621, Self::Cs619 { .. } => 619, Self::Cs624 { .. } => 624, Self::Cs625 { .. } => 625,
            Self::Cs629 { .. } => 629, Self::Cs634 { .. } => 634, Self::Cs639 { .. } => 639 }
    }

    fn image_count(self) -> u32 {
        match self { Self::Cs621 => 0, Self::Cs619 { images } | Self::Cs624 { images } | Self::Cs625 { images }
            | Self::Cs629 { images } | Self::Cs634 { images } | Self::Cs639 { images } => images }
    }

    fn image_binding(self) -> Option<usize> {
        match self { Self::Cs621 => None, Self::Cs619 { .. } => Some(4), Self::Cs624 { .. } | Self::Cs625 { .. } => Some(6),
            Self::Cs629 { .. } | Self::Cs634 { .. } | Self::Cs639 { .. } => Some(9) }
    }

    fn sources(self) -> usize {
        if matches!(self, Self::Cs634 { .. }) { 3 } else { 2 }
    }

    fn is_image(self, binding: usize) -> bool {
        self.image_binding() == Some(binding)
    }

    fn push_words(self) -> u32 {
        match self { Self::Cs624 { .. } | Self::Cs625 { .. } => 10,
            Self::Cs629 { .. } | Self::Cs639 { .. } => 7, _ => 9 }
    }

    fn strides_binding(self) -> usize {
        self.len() - 1 - usize::from(self.image_binding().is_some())
    }

    fn detail(self, binding: usize) -> BindingDetail {
        match binding {
            i if i == self.sources() => BindingDetail::RuntimeBufferArray { entry_bytes: 16 },
            i if self.is_image(i) => BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::D2 },
            i if i == self.strides_binding() => BindingDetail::RuntimeBufferStrides { array_binding: self.sources() as u32 },
            i if self.image_binding().is_some() && i == self.strides_binding() + 1 => BindingDetail::RuntimeSampledImageCount {
                array_binding: self.image_binding().expect("count follows strides only on image passes") as u32,
            },
            _ => BindingDetail::Single,
        }
    }

    fn writable(self, binding: usize) -> bool {
        match self {
            Self::Cs629 { .. } | Self::Cs639 { .. } => binding == 11,
            Self::Cs634 { .. } => matches!(binding, 2 | 12),
            Self::Cs621 => (3..=6).contains(&binding),
            Self::Cs619 { .. } => (6..=9).contains(&binding),
            Self::Cs624 { .. } | Self::Cs625 { .. } => (9..=13).contains(&binding),
        }
    }

    fn work_binding(self) -> Option<usize> {
        match self {
            Self::Cs621 => Some(6),
            Self::Cs619 { .. } => Some(9),
            Self::Cs624 { .. } | Self::Cs625 { .. } => Some(12),
            Self::Cs629 { .. } | Self::Cs634 { .. } | Self::Cs639 { .. } => None,
        }
    }

    fn len(self) -> usize {
        match self {
            Self::Cs621 => 8,
            Self::Cs619 { .. } => 12,
            Self::Cs624 { .. } | Self::Cs625 { .. } => 16,
            Self::Cs629 { .. } | Self::Cs639 { .. } => 14,
            Self::Cs634 { .. } => 15,
        }
    }

    fn storage_count(self, sources: u32) -> Result<u32> {
        let singles = self.len() as u32 - 1 - u32::from(self.image_binding().is_some());
        sources.checked_add(singles).context("prop storage descriptor count overflow")
    }

    fn bindings(self, mode: WorkRecords) -> impl Iterator<Item = usize> {
        (0..self.len()).filter(move |&i| mode == WorkRecords::Bound || Some(i) != self.work_binding())
    }

    fn check_buffers(
        self, mode: WorkRecords, buffers: &[vk::Buffer], sources: &[vk::Buffer], images: &[vk::ImageView],
    ) -> Result<()> {
        ensure!(buffers.len() == self.len(), "CS{} binding count mismatch", self.ordinal());
        ensure!(
            images.len() == self.image_count() as usize && images.iter().all(|v| *v != vk::ImageView::null()),
            "CS{} sampled image array mismatch", self.ordinal()
        );
        if mode == WorkRecords::Unused {
            ensure!(buffers[self.work_binding().context("stage has no optional work binding")?] == vk::Buffer::null(), "CS{} unexpected work records", self.ordinal());
        }
        ensure!(
            self.bindings(mode).all(|i| i == self.sources() || self.is_image(i) || buffers[i] != vk::Buffer::null())
                && sources.iter().all(|b| *b != vk::Buffer::null()),
            "CS{} missing storage buffer", self.ordinal()
        );
        Ok(())
    }
}

pub(super) struct Pipeline {
    device: Device,
    pass: Pass,
    count: u32,
    work_records: WorkRecords,
    set_layout: vk::DescriptorSetLayout,
    pub(super) layout: vk::PipelineLayout,
    pub(super) handle: vk::Pipeline,
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        // SAFETY: the last frame lease has retired or creation failed. Vulkan
        // destroy calls accept null handles for objects not yet constructed.
        unsafe {
            self.device.destroy_pipeline(self.handle, None);
            self.device.destroy_pipeline_layout(self.layout, None);
            self.device.destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}

pub(super) struct Bound {
    pub(super) pipeline: Arc<Pipeline>,
    pub(super) set: vk::DescriptorSet,
    pool: vk::DescriptorPool,
}

impl Drop for Bound {
    fn drop(&mut self) {
        // SAFETY: the frame retains this owner through the set's last use.
        unsafe { self.pipeline.device.destroy_descriptor_pool(self.pool, None) };
    }
}

type Cache = HashMap<(vk::Device, Pass, u32, WorkRecords), Weak<Pipeline>>;
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn check_limits(limits: &vk::PhysicalDeviceLimits, pass: Pass, count: u32) -> Result<()> {
    let cs = pass.ordinal();
    ensure!(count > 0, "CS{cs} requires a populated source array");
    let storage = pass.storage_count(count)?;
    let images = pass.image_count();
    ensure!(pass.image_binding().is_none() || images > 0, "CS{cs} requires a populated image array");
    let total = storage.checked_add(images).context("prop descriptor count overflow")?;
    ensure!(
        storage <= limits.max_per_stage_descriptor_storage_buffers
            && storage <= limits.max_descriptor_set_storage_buffers
            && images <= limits.max_per_stage_descriptor_sampled_images
            && images <= limits.max_descriptor_set_sampled_images
            && total <= limits.max_per_stage_resources,
        "CS{cs} requires {storage} storage and {images} sampled image descriptors beyond device limits"
    );
    let push_bytes = pass.push_words() * 4;
    ensure!(limits.max_push_constants_size >= push_bytes, "CS{cs} requires {push_bytes} push bytes");
    Ok(())
}

fn check_shader(pass: Pass, shader: &Lowered) -> Result<()> {
    let cs = pass.ordinal();
    ensure!(
        shader.stage == Stage::Compute && shader.key.family == 5 && shader.key.ordinal == cs,
        "expected CS{cs}, got {}", shader.key
    );
    ensure!(shader.workgroup == Some([64, 1, 1]), "CS{cs} workgroup mismatch");
    ensure!(shader.push.dwords == pass.push_words(), "CS{cs} push layout mismatch");
    let fields: &[(&str, u32, u32)] = match pass {
        Pass::Cs624 { .. } | Pass::Cs625 { .. } => &[
            ("user", 0, 7), ("buffer_stride_11", 7, 1),
            ("buffer_stride_12", 8, 1), ("buffer_stride_13", 9, 1),
        ],
        Pass::Cs629 { .. } | Pass::Cs639 { .. } => &[("user", 0, 7)],
        Pass::Cs634 { .. } => &[("user", 0, 7), ("buffer_stride_4", 7, 1), ("buffer_stride_12", 8, 1)],
        _ => &[],
    };
    if !fields.is_empty() {
        ensure!(shader.push.fields.len() == fields.len() && fields.iter().all(|&(name, at, n)| {
            shader.push.field(name).is_some_and(|f| f.at == at && f.dwords == n)
        }), "CS{cs} expected push fields {fields:?}");
    }
    ensure!(shader.descriptors.len() == pass.len(), "CS{cs} binding count mismatch");
    let mut seen = [false; MAX_BINDINGS];
    for d in &shader.descriptors {
        let binding = d.binding as usize;
        ensure!(d.set == 0 && binding < pass.len() && !seen[binding], "CS{cs} unexpected set/binding {}/{}", d.set, binding);
        seen[binding] = true;
        let kind = if pass.is_image(binding) {
            DescKind::SampledImage { dim: ImageDim::D2, arrayed: false, ms: false, comp: Comp::Float }
        } else {
            DescKind::StorageBuffer
        };
        let detail = pass.detail(binding);
        let writable = pass.writable(binding);
        ensure!(d.kind == kind && d.detail == detail && d.writable == writable,
            "CS{cs} binding {binding} contract mismatch: {d:?}");
    }
    Ok(())
}

fn create(device: &Device, pass: Pass, count: u32, work_records: WorkRecords, shader: &Lowered) -> Result<Pipeline> {
    let mut owner = Pipeline {
        device: device.clone(),
        pass,
        count,
        work_records,
        set_layout: vk::DescriptorSetLayout::null(),
        layout: vk::PipelineLayout::null(),
        handle: vk::Pipeline::null(),
    };
    let mut bindings = [vk::DescriptorSetLayoutBinding::default(); MAX_BINDINGS];
    for (i, binding) in bindings[..pass.len()].iter_mut().enumerate() {
        let (ty, size) = match i {
            i if i == pass.sources() => (STORAGE, count),
            _ if pass.is_image(i) => (SAMPLED, pass.image_count()),
            _ => (STORAGE, 1),
        };
        *binding = vk::DescriptorSetLayoutBinding::default()
            .binding(i as u32).descriptor_type(ty).descriptor_count(size).stage_flags(STAGE);
    }
    let mut flags = [vk::DescriptorBindingFlags::empty(); MAX_BINDINGS];
    let mut binding_flags = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default();
    let mut set_info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings[..pass.len()]);
    if work_records == WorkRecords::Unused {
        flags[pass.work_binding().context("stage has no optional work binding")?] = vk::DescriptorBindingFlags::PARTIALLY_BOUND;
        binding_flags = binding_flags.binding_flags(&flags[..pass.len()]);
        set_info = set_info.push_next(&mut binding_flags);
    }
    let ranges = [vk::PushConstantRange::default().stage_flags(STAGE).size(pass.push_words() * 4)];
    // SAFETY: layout and limits were checked against this lowered module.
    // The device owner outlives all pipeline leases. All create-info borrows
    // remain live until the corresponding synchronous creation call returns.
    unsafe {
        owner.set_layout = device.create_descriptor_set_layout(&set_info, None)?;
        let layouts = [owner.set_layout];
        owner.layout = device.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts).push_constant_ranges(&ranges), None,
        )?;
        let module = device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&shader.spirv), None)?;
        let stage = vk::PipelineShaderStageCreateInfo::default().stage(STAGE).module(module).name(c"main");
        let info = vk::ComputePipelineCreateInfo::default().layout(owner.layout).stage(stage);
        let result = device.create_compute_pipelines(sv_vkcore::pipeline_cache::handle(&device), &[info], None);
        device.destroy_shader_module(module, None);
        owner.handle = match result {
            Ok(pipelines) => pipelines[0],
            Err((partial, err)) => {
                for handle in partial {
                    device.destroy_pipeline(handle, None);
                }
                return Err(err).with_context(|| format!("create CS{} pipeline", pass.ordinal()));
            }
        };
    }
    Ok(owner)
}

pub(super) fn pipeline(
    device: &Device,
    limits: &vk::PhysicalDeviceLimits,
    count: u32,
    work_records: WorkRecords,
    lower: impl FnOnce() -> Result<Lowered>,
) -> Result<Arc<Pipeline>> {
    cached(device, limits, Pass::Cs621, count, work_records, lower)
}

pub(super) fn pipeline619(
    device: &Device,
    limits: &vk::PhysicalDeviceLimits,
    count: u32,
    image_count: u32,
    work_records: WorkRecords,
    lower: impl FnOnce() -> Result<Lowered>,
) -> Result<Arc<Pipeline>> {
    cached(device, limits, Pass::Cs619 { images: image_count }, count, work_records, lower)
}

/// Shared descriptor contract, distinct shader identities in the cache.
pub(super) fn phase_pipeline(
    ordinal: u32,
    device: &Device,
    limits: &vk::PhysicalDeviceLimits,
    count: u32,
    image_count: u32,
    mode: WorkRecords,
    lower: impl FnOnce() -> Result<Lowered>,
) -> Result<Arc<Pipeline>> {
    let pass = match ordinal {
        624 => Pass::Cs624 { images: image_count },
        625 => Pass::Cs625 { images: image_count },
        629 => Pass::Cs629 { images: image_count },
        634 => Pass::Cs634 { images: image_count },
        639 => Pass::Cs639 { images: image_count },
        _ => anyhow::bail!("unexpected phase stage CS{ordinal}"),
    };
    ensure!(mode == WorkRecords::Bound || pass.work_binding().is_some(),
        "CS{ordinal} has no optional work records");
    cached(device, limits, pass, count, mode, lower)
}

fn cached(
    device: &Device,
    limits: &vk::PhysicalDeviceLimits,
    pass: Pass,
    count: u32,
    work_records: WorkRecords,
    lower: impl FnOnce() -> Result<Lowered>,
) -> Result<Arc<Pipeline>> {
    check_limits(limits, pass, count)?;
    let key = (device.handle(), pass, count, work_records);
    {
        let cache = CACHE.lock().ok().context("prop pipeline cache poisoned")?;
        if let Some(live) = cache.get(&key).and_then(Weak::upgrade) {
            return Ok(live);
        }
    }
    // Never hold the cache across lowering or device calls.
    let shader = lower()?;
    check_shader(pass, &shader)?;
    let candidate = Arc::new(create(device, pass, count, work_records, &shader)?);
    let mut cache = CACHE.lock().ok().context("prop pipeline cache poisoned")?;
    cache.retain(|_, entry| entry.strong_count() != 0);
    if let Some(live) = cache.get(&key).and_then(Weak::upgrade) {
        return Ok(live);
    }
    cache.insert(key, Arc::downgrade(&candidate));
    Ok(candidate)
}

/// The entire binding 2 array comes from sources. buffers[2] is unused.
pub(super) fn bind(
    device: &Device,
    pipeline: Arc<Pipeline>,
    buffers: [vk::Buffer; 8],
    sources: &[vk::Buffer],
) -> Result<Bound> {
    bind_set(device, pipeline, buffers, sources, &[])
}

/// Binding 2 comes from sources, binding 4 from sampled phase views.
pub(super) fn bind619(
    device: &Device,
    pipeline: Arc<Pipeline>,
    buffers: [vk::Buffer; 12],
    sources: &[vk::Buffer],
    images: &[vk::ImageView],
) -> Result<Bound> {
    bind_set(device, pipeline, buffers, sources, images)
}

pub(super) fn bind_set<const N: usize>(
    device: &Device,
    pipeline: Arc<Pipeline>,
    buffers: [vk::Buffer; N],
    sources: &[vk::Buffer],
    images: &[vk::ImageView],
) -> Result<Bound> {
    let pass = pipeline.pass;
    ensure!(device.handle() == pipeline.device.handle(), "prop descriptor device mismatch");
    ensure!(sources.len() == pipeline.count as usize, "CS{} source count mismatch", pass.ordinal());
    pass.check_buffers(pipeline.work_records, &buffers, sources, images)?;
    let info = |buffer| vk::DescriptorBufferInfo::default().buffer(buffer).offset(0).range(vk::WHOLE_SIZE);
    let singles = buffers.map(info);
    let entries: Vec<_> = sources.iter().copied().map(info).collect();
    let sampled: Vec<_> = images.iter().map(|&view| {
        vk::DescriptorImageInfo::default().image_view(view).image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
    }).collect();
    let sizes = [
        vk::DescriptorPoolSize::default().ty(STORAGE).descriptor_count(pass.storage_count(pipeline.count)?),
        vk::DescriptorPoolSize::default().ty(SAMPLED).descriptor_count(pass.image_count()),
    ];
    let sizes = &sizes[..if images.is_empty() { 1 } else { 2 }];
    let layouts = [pipeline.set_layout];
    // SAFETY: the fresh pool owns exactly one set. Each write covers all
    // descriptors of its binding and the caller owns the live storage buffers.
    unsafe {
        let pool = device.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(sizes), None,
        )?;
        let mut bound = Bound { pipeline, pool, set: vk::DescriptorSet::null() };
        bound.set = device.allocate_descriptor_sets(
            &vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts),
        )?[0];
        let mut writes = [vk::WriteDescriptorSet::default(); N];
        let mut len = 0;
        for i in pass.bindings(bound.pipeline.work_records) {
            let write = vk::WriteDescriptorSet::default().dst_set(bound.set).dst_binding(i as u32);
            writes[len] = match i {
                i if i == pass.sources() => write.descriptor_type(STORAGE).buffer_info(&entries),
                _ if pass.is_image(i) => write.descriptor_type(SAMPLED).image_info(&sampled),
                _ => write.descriptor_type(STORAGE).buffer_info(&singles[i..i + 1]),
            };
            len += 1;
        }
        device.update_descriptor_sets(&writes[..len], &[]);
        Ok(bound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unused_work_records_allow_a_missing_work_binding() {
        use vk::Handle;
        let live = vk::Buffer::from_raw(1);
        let null = vk::Buffer::null();
        let image = vk::ImageView::from_raw(2);
        for pass in [Pass::Cs621, Pass::Cs619 { images: 2 }, Pass::Cs624 { images: 2 }, Pass::Cs625 { images: 2 }] {
            let mut buffers = vec![live; pass.len()];
            let views = vec![image; pass.image_count() as usize];
            buffers[pass.sources()] = null;
            if let Some(index) = pass.image_binding() {
                buffers[index] = null;
                assert!(pass.check_buffers(WorkRecords::Bound, &buffers, &[live], &[image]).is_err());
                assert!(pass.check_buffers(WorkRecords::Bound, &buffers, &[live], &[image, vk::ImageView::null()]).is_err());
            }
            assert!(pass.check_buffers(WorkRecords::Bound, &buffers, &[live], &views).is_ok());
            assert!(pass.check_buffers(WorkRecords::Unused, &buffers, &[live], &views).is_err());
            buffers[pass.work_binding().unwrap()] = null;
            assert!(pass.check_buffers(WorkRecords::Bound, &buffers, &[live], &views).is_err());
            assert!(pass.check_buffers(WorkRecords::Unused, &buffers, &[live], &views).is_ok());
            for mode in [WorkRecords::Bound, WorkRecords::Unused] {
                buffers[pass.work_binding().unwrap()] = if mode == WorkRecords::Bound { live } else { null };
                assert!(pass.check_buffers(mode, &buffers, &[live, null], &views).is_err());
                for i in pass.bindings(mode).filter(|&i| i != pass.sources() && !pass.is_image(i)) {
                    let mut missing = buffers.clone();
                    missing[i] = null;
                    assert!(pass.check_buffers(mode, &missing, &[live], &views).is_err());
                }
            }
        }
        assert!(Pass::Cs621.bindings(WorkRecords::Unused).eq([0, 1, 2, 3, 4, 5, 7]));
        let pass = Pass::Cs619 { images: 2 };
        assert!(pass.bindings(WorkRecords::Unused).eq([0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11]));
    }

    #[test]
    fn lod_layouts_require_every_single_and_use_reflected_array_indices() {
        use vk::Handle;
        let live = vk::Buffer::from_raw(1);
        let views = [vk::ImageView::from_raw(2); 2];
        for pass in [Pass::Cs629 { images: 2 }, Pass::Cs634 { images: 2 }, Pass::Cs639 { images: 2 }] {
            let slod = pass.ordinal() == 634;
            let source = if slod { 3 } else { 2 };
            let n = if slod { 15 } else { 14 };
            assert_eq!(pass.len(), n);
            assert_eq!(pass.work_binding(), None);
            assert_eq!(pass.push_words(), if slod { 9 } else { 7 });
            assert_eq!(pass.detail(source), BindingDetail::RuntimeBufferArray { entry_bytes: 16 });
            assert_eq!(pass.detail(n - 2), BindingDetail::RuntimeBufferStrides { array_binding: source as u32 });
            assert_eq!(pass.detail(n - 1), BindingDetail::RuntimeSampledImageCount { array_binding: 9 });
            let writes: Vec<_> = (0..n).filter(|&i| pass.writable(i)).collect();
            assert_eq!(writes, if slod { vec![2, 12] } else { vec![11] });
            let mut buffers = vec![live; n];
            buffers[source] = vk::Buffer::null();
            buffers[9] = vk::Buffer::null();
            assert!(pass.check_buffers(WorkRecords::Bound, &buffers, &[live], &views).is_ok());
            assert!(pass.check_buffers(WorkRecords::Unused, &buffers, &[live], &views).is_err());
            for i in 0..n {
                if i == source || i == 9 { continue; }
                buffers[i] = vk::Buffer::null();
                assert!(pass.check_buffers(WorkRecords::Bound, &buffers, &[live], &views).is_err());
                buffers[i] = live;
            }
        }
    }

    #[test]
    fn cs624_has_distinct_image_work_and_stride_bindings() {
        let pass = Pass::Cs624 { images: 2 };
        use vk::Handle;
        let buffer = vk::Buffer::from_raw(1);
        let views = [vk::ImageView::from_raw(2); 2];
        let mut buffers = [buffer; 16];
        buffers[2] = vk::Buffer::null();
        buffers[6] = vk::Buffer::null();
        assert!(pass.check_buffers(WorkRecords::Bound, &buffers, &[buffer], &views).is_ok());
        for i in [3, 4, 8, 12, 13] {
            let mut missing = buffers;
            missing[i] = vk::Buffer::null();
            assert!(pass.check_buffers(WorkRecords::Bound, &missing, &[buffer], &views).is_err());
        }
        let other = Pass::Cs625 { images: 2 };
        assert_ne!(pass, other);
        assert_eq!(other.ordinal(), 625);
        assert_eq!(other.len(), pass.len());
        assert_eq!(other.push_words(), pass.push_words());
        assert_eq!(other.work_binding(), pass.work_binding());
        for i in 0..pass.len() {
            assert_eq!(pass.detail(i), other.detail(i));
            assert_eq!(pass.writable(i), other.writable(i));
        }
        assert_ne!(pass, Pass::Cs619 { images: 2 });
        assert_eq!(pass.len(), 16);
        assert_eq!(pass.work_binding(), Some(12));
        assert_eq!(pass.image_binding(), Some(6));
        assert_eq!(pass.detail(2), BindingDetail::RuntimeBufferArray { entry_bytes: 16 });
        assert_eq!(pass.detail(6), BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::D2 });
        assert_eq!(pass.detail(14), BindingDetail::RuntimeBufferStrides { array_binding: 2 });
        assert_eq!(pass.detail(15), BindingDetail::RuntimeSampledImageCount { array_binding: 6 });
        assert!(pass.bindings(WorkRecords::Bound).filter(|&i| pass.writable(i)).eq(9..14));
        let limits = vk::PhysicalDeviceLimits {
            max_per_stage_descriptor_storage_buffers: 18,
            max_descriptor_set_storage_buffers: 18,
            max_per_stage_descriptor_sampled_images: 2,
            max_descriptor_set_sampled_images: 2,
            max_per_stage_resources: 20,
            max_push_constants_size: 40,
            ..Default::default()
        };
        assert!(check_limits(&limits, pass, 4).is_ok());
        assert!(check_limits(&limits, pass, 5).is_err());
        assert!(check_limits(&limits, Pass::Cs624 { images: 0 }, 4).is_err());
        assert!(check_limits(&vk::PhysicalDeviceLimits { max_push_constants_size: 36, ..limits }, pass, 4).is_err());
    }

    #[test]
    fn cs619_counts_storage_and_sampled_descriptors_against_combined_limit() {
        let limits = vk::PhysicalDeviceLimits {
            max_per_stage_descriptor_storage_buffers: 14,
            max_descriptor_set_storage_buffers: 14,
            max_per_stage_descriptor_sampled_images: 2,
            max_descriptor_set_sampled_images: 2,
            max_per_stage_resources: 16,
            max_push_constants_size: 36,
            ..Default::default()
        };
        let pass = Pass::Cs619 { images: 2 };
        assert!(check_limits(&limits, pass, 4).is_ok());
        assert!(check_limits(&limits, pass, 5).is_err());
        assert!(check_limits(&limits, Pass::Cs619 { images: 0 }, 4).is_err());
        assert!(check_limits(&limits, Pass::Cs619 { images: 3 }, 1).is_err());
        for low in [
            vk::PhysicalDeviceLimits { max_per_stage_descriptor_sampled_images: 1, ..limits },
            vk::PhysicalDeviceLimits { max_descriptor_set_sampled_images: 1, ..limits },
            vk::PhysicalDeviceLimits { max_per_stage_resources: 15, ..limits },
        ] {
            assert!(check_limits(&low, pass, 4).is_err());
        }
    }

    #[test]
    fn cs621_limits_include_seven_single_bindings_and_nine_push_words() {
        let limits = vk::PhysicalDeviceLimits {
            max_per_stage_descriptor_storage_buffers: 11,
            max_descriptor_set_storage_buffers: 11,
            max_per_stage_resources: 11,
            max_push_constants_size: 36,
            ..Default::default()
        };
        assert!(check_limits(&limits, Pass::Cs621, 4).is_ok());
        for count in [0, 5, u32::MAX] {
            assert!(check_limits(&limits, Pass::Cs621, count).is_err());
        }
        for low in [
            vk::PhysicalDeviceLimits { max_per_stage_descriptor_storage_buffers: 10, ..limits },
            vk::PhysicalDeviceLimits { max_descriptor_set_storage_buffers: 10, ..limits },
            vk::PhysicalDeviceLimits { max_per_stage_resources: 10, ..limits },
            vk::PhysicalDeviceLimits { max_push_constants_size: 35, ..limits },
        ] {
            assert!(check_limits(&low, Pass::Cs621, 4).is_err());
        }
    }
}
