//! Native cascade compute ownership. This module has no title hook/registry and
//! no TLS context: the parent supplies the source-selected invocation and actual
//! leased camera/depth/RT/GI inputs. It does not own caster geometry or silently
//! admit composite pixel stages unsupported by the common shader lowerer.
#![allow(dead_code)]

use super::shadow_arguments::{
    ArgumentWrites, BufferSpan, ClassifierKernel, ClassifierStorage, RevealSlot, StorageLayout,
};
use super::shadow_quads::{self, ShadowQuad};
use crate::startup_deferred_tiled_vk::{
    Binding, PreparedTiledBindings, Resource, StageBindings, TiledPipeline,
};
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_reader_chokes::{self, Lease, Recording};
use crate::vk_device::EnabledShaderFeatures;
use anyhow::{Context, Result, bail, ensure};
use ash::vk::Handle;
use ash::{Device, Instance, vk};
use std::num::{NonZeroU32, NonZeroU64};
use std::sync::{
    Arc,
    atomic::{AtomicU8, AtomicU64, Ordering},
};
use sv_frame::resource_access::{AccessState, AspectClass, SubRange, Want};
use sv_prim::bind_tables::ring::{FrameRing, RingSlice};
use crate::startup_sv_pixel_binding::binder;
use sv_shader::{Comp, DescKind, Lowered, Options, ResourcePath};
use sv_vkcore::vk_buffers::OwnedBuffer;

#[cfg(test)]
#[path = "cascade_record/plane_owner_tests.rs"]
mod plane_owner_tests;

#[path = "cascade_record/programs.rs"]
mod programs;
#[cfg(test)]
#[path = "cascade_record/comp_signature_tests.rs"]
mod comp_signature_tests;
#[path = "cascade_record/receipt_joins.rs"]
mod receipt_joins;
pub use receipt_joins::{
    PreparedProcessing, ProcessingOutput, ProcessingResult, ProcessingSite,
    record_processing_outputs,
};
use receipt_joins::{ReservedProcessingWrite, validate_directional_path};
#[path = "cascade_record/reveal_adapter.rs"]
pub mod reveal_adapter;
#[path = "cascade_record/reveal_paths.rs"]
pub(super) mod reveal_paths;

#[derive(Clone, Copy, Debug)]
struct ProgramSpec {
    ordinal: u32,
    code_fnv: u64,
    header_fnv: u64,
    local: [u32; 3],
    technique: &'static str,
    variation: u16,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShadowProgram {
    Classifier(ClassifierKernel),
    Reveal(RevealSlot),
    /// Original RTDistantShadow4/5 share their finalizer between Base/BVH8.
    Directional {
        copy: bool,
        bvh8: bool,
    },
    /// Source-selected min/max/dilate/copy/mip compute. Runtime dispatch grids
    /// remain inputs; no fixed 'x3+x2' recipe is synthesized from static sites.
    Processing(u32),
}
impl ShadowProgram {
    pub fn ordinal(self) -> Result<u32> {
        Ok(match self {
            Self::Classifier(k) => k.stage(),
            Self::Reveal(s) => 137 + s.index(),
            Self::Directional { copy, .. } => {
                if copy {
                    1144
                } else {
                    1143
                }
            }
            Self::Processing(n @ 131..=136) => n,
            Self::Processing(_) => bail!("unclosed cascade processing program"),
        })
    }
    fn spec(self) -> Result<&'static ProgramSpec> {
        let ordinal = self.ordinal()?;
        programs::PROGRAMS
            .iter()
            .find(|p| p.ordinal == ordinal)
            .context("unknown selected shadow stage")
    }
    pub fn effect(self) -> &'static str {
        match self {
            Self::Classifier(_) => "cascadeshadows_classify",
            Self::Reveal(_) => "cascadeshadows_rendering",
            Self::Processing(_) => "cascadeshadows_processing",
            Self::Directional { bvh8: false, .. } => "rtdirectionalshadows",
            Self::Directional { bvh8: true, .. } => "rtdirectionalshadows_bvh8",
        }
    }
    pub fn local(self) -> Result<[u32; 3]> {
        Ok(self.spec()?.local)
    }
}

/// Data selection is independent of readiness. In particular slot0 chooses
/// variation4/5; the selected update slot independently chooses the input image.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectionalSource {
    ProducedDirectional,
    OptionalContextFallback,
}
pub fn directional_selection(
    slot0_present: bool,
    aux_mode: i32,
    selected_slot_present: bool,
    bvh8: bool,
) -> (ShadowProgram, DirectionalSource) {
    (
        ShadowProgram::Directional {
            copy: slot0_present && aux_mode >= 5,
            bvh8,
        },
        if selected_slot_present {
            DirectionalSource::ProducedDirectional
        } else {
            DirectionalSource::OptionalContextFallback
        },
    )
}
pub fn directional_groups(backing_extent: [u32; 2], view_mip: u32) -> Result<[u32; 3]> {
    ensure!(
        !backing_extent.contains(&0) && view_mip < 32,
        "invalid directional destination extent/mip"
    );
    let [w, h] = backing_extent.map(|x| (x >> view_mip).max(1));
    Ok([w.div_ceil(8), h.div_ceil(4), 1])
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RevealBehavior {
    pub local: [u32; 3],
    pub cpu_planes: bool,
    pub list_write: bool,
}
pub fn reveal_behavior(slot: RevealSlot) -> RevealBehavior {
    let i = slot.index();
    RevealBehavior {
        local: if matches!(i, 2 | 3 | 5 | 11 | 12 | 14) {
            [8, 16, 1]
        } else {
            [16, 16, 1]
        },
        cpu_planes: i >= 9,
        list_write: matches!(i, 0 | 2 | 4 | 5 | 8 | 9 | 11 | 13 | 14 | 17),
    }
}

/// Owns a shared-allocator buffer and its unsigned-bit alias. Separate from any
/// registry: this is the native lifetime of an actual classifier allocation.
pub struct StorageBuffer {
    device: Device,
    buffer: OwnedBuffer,
    view: vk::BufferView,
    span: BufferSpan,
}
impl StorageBuffer {
    /// # Safety
    /// Device and physical memory properties must match and outlive all leases.
    unsafe fn allocate(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        bytes: u64,
        publication: NonZeroU64,
        indirect: bool,
    ) -> Result<Arc<Self>> {
        let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
            | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;
        if indirect {
            usage |= vk::BufferUsageFlags::INDIRECT_BUFFER;
        }
        let buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                memory,
                bytes,
                usage,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )
        }?;
        let view = unsafe {
            device.create_buffer_view(
                &vk::BufferViewCreateInfo::default()
                    .buffer(buffer.handle())
                    .format(vk::Format::R32_UINT)
                    .offset(0)
                    .range(bytes),
                None,
            )
        }?;
        let span = BufferSpan {
            allocation: buffer.handle().as_raw(),
            publication: publication.get(),
            offset: 0,
            bytes,
            capacity: bytes,
            storage: true,
            indirect,
        };
        Ok(Arc::new(Self {
            device: device.clone(),
            buffer,
            view,
            span,
        }))
    }
    pub fn span(&self) -> BufferSpan {
        self.span
    }
    pub fn handle(&self) -> vk::Buffer {
        self.buffer.handle()
    }
    pub fn resource(&self, kind: &DescKind) -> Result<Resource> {
        Ok(match kind {
            DescKind::StorageBuffer => Resource::Buffer(
                vk::DescriptorBufferInfo::default()
                    .buffer(self.handle())
                    .offset(self.span.offset)
                    .range(self.span.bytes),
            ),
            DescKind::TexelBuffer {
                storage,
                comp: Comp::Uint,
            } => Resource::Texel {
                view: self.view,
                format: vk::Format::R32_UINT,
                comp: Comp::Uint,
                components: 1,
                storage: *storage,
            },
            _ => bail!("shadow unsigned storage bound to incompatible descriptor {kind:?}"),
        })
    }
}
impl StorageBuffer {
    pub fn binding(
        self: &Arc<Self>,
        path: ResourcePath,
        binding: u32,
        kind: &DescKind,
    ) -> Result<Binding> {
        Ok(Binding {
            source: path,
            binding,
            resource: self.resource(kind)?,
            lease: self.clone(),
        })
    }
    pub fn input(
        self: &Arc<Self>,
        path: ResourcePath,
        write: bool,
        dependency: Option<Arc<WrittenDependency>>,
    ) -> InputUse {
        InputUse::Buffer {
            path,
            span: self.span,
            buffer: self.handle(),
            texel_view: Some(self.view),
            lease: self.clone(),
            dependency,
            write,
        }
    }
}
impl Drop for StorageBuffer {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.view, None) }
    }
}

/// New content generation per prepared invocation; never overwritten while a
/// consumer holds it. All engine aliases resolve into these four real owners.
pub struct ClassifierOwner {
    pub layout: StorageLayout,
    pub arguments: Arc<StorageBuffer>,
    pub list: Arc<StorageBuffer>,
    pub counters: Arc<StorageBuffer>,
    pub intermediate: Arc<StorageBuffer>,
    pub publication: NonZeroU64,
    queue_family: u32,
    recording: RecordingAdmission,
}
impl ClassifierOwner {
    /// The family captured at allocation is checked again at recording.
    pub(super) fn queue_family(&self) -> u32 {
        self.queue_family
    }

    /// # Safety
    /// Matching device/memory properties. The parent must honor its allocation
    /// budget before calling. No all-zero initialization replaces shader work.
    pub unsafe fn allocate(
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
        extent: [u32; 2],
        publication: NonZeroU64,
        queue_family: u32,
    ) -> Result<Arc<Self>> {
        ensure!(
            queue_family != vk::QUEUE_FAMILY_IGNORED,
            "classifier queue family must be explicit"
        );
        let layout = StorageLayout::for_extent(extent)?;
        let arguments = unsafe {
            StorageBuffer::allocate(device, memory, layout.argument_bytes, publication, true)
        }?;
        let list = unsafe {
            StorageBuffer::allocate(device, memory, layout.list_bytes, publication, false)
        }?;
        let counters = unsafe {
            StorageBuffer::allocate(device, memory, layout.counter_bytes, publication, false)
        }?;
        let intermediate = unsafe {
            StorageBuffer::allocate(
                device,
                memory,
                layout.intermediate_bytes,
                publication,
                false,
            )
        }?;
        let owner = Arc::new(Self {
            layout,
            arguments,
            list,
            counters,
            intermediate,
            publication,
            queue_family,
            recording: RecordingAdmission::default(),
        });
        owner.aliases().validate(layout, 1)?;
        Ok(owner)
    }
    pub fn aliases(&self) -> ClassifierStorage {
        let a = self.arguments.span();
        let l = self.list.span();
        let c = self.counters.span();
        let i = self.intermediate.span();
        ClassifierStorage {
            arguments: a,
            arguments_writable: a,
            list: l,
            list_writable: l,
            list_sampled: l,
            counters: c,
            counters_writable: c,
            counters_sampled: c,
            intermediate: i,
            intermediate_writable: i,
            intermediate_sampled: i,
        }
    }
    pub fn field(&self, offset: u32) -> Result<&Arc<StorageBuffer>> {
        Ok(match offset {
            0x10 | 0x18 => &self.arguments,
            0x20 | 0x28 | 0x30 => &self.list,
            0x38 | 0x40 | 0x48 => &self.counters,
            0x50 | 0x58 | 0x60 => &self.intermediate,
            _ => bail!("unknown classifier storage field {offset:#x}"),
        })
    }
}

/// Coherent snapshot supplied by the existing plane allocation/view owner.
/// `lease` keeps the view alive; the separate RingSlice pins its actual bytes.
#[derive(Clone)]
pub struct PlaneViewFacts {
    pub buffer: vk::Buffer,
    pub generation: u64,
    pub offset: u64,
    pub range: u64,
    pub view: vk::BufferView,
    pub format: vk::Format,
    pub buffer_usage: vk::BufferUsageFlags,
    /// Effective view usage (including a restricted usage pNext, if present).
    pub view_usage: vk::BufferUsageFlags,
    pub lease: Lease,
}

/// Ring upload is a separate producer, never argument storage. Retains actual
/// initialized bytes and a matching view, including when source count is zero.
pub struct QuadUpload {
    // Only freshly created views are destroyed here. Adopted views belong to
    // their retained owner, never to this wrapper.
    device: Option<Device>,
    // None is the explicit clear performed by 00090C43 -> 0009114B.
    // A real retained allocation with zero active quads remains distinct.
    slice: Option<RingSlice>,
    view: vk::BufferView,
    view_lease: Option<Lease>,
    buffer_usage: vk::BufferUsageFlags,
    bound_bytes: u64,
    initialized_prefix: u64,
    count: u32,
}

fn validate_plane_owner(
    slice: &RingSlice,
    source_count: u32,
    initialized_prefix: u64,
    facts: &PlaneViewFacts,
) -> Result<()> {
    ensure!(source_count as usize <= shadow_quads::MAX_SHADOW_QUADS, "shadow plane clamp not applied");
    ensure!(slice.buffer != vk::Buffer::null() && slice.generation != 0, "missing actual plane allocation");
    ensure!(facts.buffer == slice.buffer && facts.generation == slice.generation,
        "plane view/allocation identity mismatch");
    ensure!(facts.view != vk::BufferView::null(), "missing existing plane view");
    ensure!(facts.format == vk::Format::R32G32B32A32_SFLOAT, "plane view is not four float lanes");
    ensure!(facts.offset == slice.offset, "plane view does not start at the source prefix");
    ensure!(facts.range != 0 && facts.range != vk::WHOLE_SIZE && facts.range % 16 == 0,
        "plane binding needs an explicit nonempty float4 range");
    ensure!(slice.offset.checked_add(slice.range).is_some(), "plane allocation range overflow");
    ensure!(initialized_prefix <= slice.range, "plane initialized prefix exceeds allocation");
    // No claim that count0 skips reads: conservatively require the ENTIRE
    // descriptor-visible footprint to have actual producer-initialized bytes.
    ensure!(facts.range <= initialized_prefix, "plane binding exposes uninitialized source bytes");
    ensure!(u64::from(source_count) * 64 <= facts.range, "plane source count exceeds binding footprint");
    ensure!(facts.buffer_usage.contains(vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER)
        && facts.view_usage.contains(vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER)
        && facts.buffer_usage.contains(facts.view_usage), "plane view usage does not match allocation");
    Ok(())
}

/// Copy only the producer-authored prefix. No fill, including unused capacity.
fn upload_plane_prefix(ring: &mut FrameRing, quads: &[ShadowQuad]) -> Result<RingSlice> {
    ensure!(quads.len() <= shadow_quads::MAX_SHADOW_QUADS, "shadow plane clamp not applied");
    ensure!(!quads.is_empty(), "cleared plane slot has no upload prefix");
    let data = shadow_quads::bytes(quads);
    let slice = ring.alloc(data.len() as u64, 16)?;
    // SAFETY: fresh exclusively written allocation, exactly the source length.
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), slice.cpu_ptr(), data.len()) };
    Ok(slice)
}

impl QuadUpload {
    /// Both 0643BA40 and 0643D44B pass quad_count << 6 as the byte count.
    /// Zero bytes clear the slot. Keep one shared publication for both passes.
    fn cleared() -> Arc<Self> {
        Arc::new(Self {
            device: None,
            slice: None,
            view: vk::BufferView::null(),
            view_lease: None,
            buffer_usage: vk::BufferUsageFlags::empty(),
            bound_bytes: 0,
            initialized_prefix: 0,
            count: 0,
        })
    }

    /// Acquire a real existing plane allocation without allocating, copying,
    /// clearing, or creating a view. Zero source count is valid; zero initialized
    /// bytes are not a valid nonempty descriptor. The original shader is unchanged.
    ///
    /// # Safety
    /// All facts must come from ONE coherent live owner snapshot on the consuming
    /// device. `facts.lease` must retain the actual view and its allocation, and
    /// `slice` must name that same generation/range. The initialized prefix must
    /// contain actual source-producer bytes, not invented padding. Keep them
    /// immutable through all uses of the returned Arc; coordinate host visibility
    /// (including noncoherent flushes), prior device writers, queue ownership and
    /// completion with the real recording. View creation/format support/alignment
    /// and device limits must already be valid. A lease is not a readiness proof.
    pub unsafe fn acquire_existing(
        slice: RingSlice,
        source_count: u32,
        initialized_prefix: u64,
        facts: PlaneViewFacts,
    ) -> Result<Arc<Self>> {
        validate_plane_owner(&slice, source_count, initialized_prefix, &facts)?;
        Ok(Arc::new(Self {
            device: None,
            slice: Some(slice),
            view: facts.view,
            view_lease: Some(facts.lease),
            buffer_usage: facts.buffer_usage,
            bound_bytes: facts.range,
            initialized_prefix,
            count: source_count,
        }))
    }

    /// The descriptor writer checks device support for the cleared case.
    pub fn prepare(
        device: &Device,
        ring: &mut FrameRing,
        quads: &[ShadowQuad],
    ) -> Result<Arc<Self>> {
        if quads.is_empty() {
            return Ok(Self::cleared());
        }
        let slice = upload_plane_prefix(ring, quads)?;
        let bound_bytes = slice.range;
        // The plane is read through a uniform texel descriptor only: restrict the view's usage to it.
        let view = unsafe {
            sv_vkcore::vk_device::create_texel_buffer_view(
                device,
                slice.buffer,
                Some(sv_prim::bind_tables::ring::VkRingMemory::USAGE),
                vk::Format::R32G32B32A32_SFLOAT,
                slice.offset,
                bound_bytes,
                vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
            )
        }?;
        Ok(Arc::new(Self {
            device: Some(device.clone()),
            slice: Some(slice),
            view,
            view_lease: None,
            buffer_usage: sv_prim::bind_tables::ring::VkRingMemory::USAGE,
            bound_bytes,
            initialized_prefix: bound_bytes,
            count: quads.len() as u32,
        }))
    }
    pub fn resource(&self, kind: &DescKind) -> Result<Resource> {
        ensure!(self.bound_bytes <= self.initialized_prefix, "plane binding exposes uninitialized bytes");
        let Some(slice) = &self.slice else {
            return Ok(match kind {
                DescKind::StorageBuffer => Resource::NullPlaneBuffer,
                DescKind::TexelBuffer { storage: false, comp: Comp::Float } => Resource::NullPlaneTexel,
                _ => bail!("incompatible cleared shadow-plane descriptor {kind:?}"),
            });
        };
        Ok(match kind {
            DescKind::StorageBuffer => {
                ensure!(self.buffer_usage.contains(vk::BufferUsageFlags::STORAGE_BUFFER),
                    "existing plane allocation lacks storage-buffer usage");
                Resource::Buffer(
                    vk::DescriptorBufferInfo::default()
                        .buffer(slice.buffer)
                        .offset(slice.offset)
                        .range(self.bound_bytes),
                )
            },
            DescKind::TexelBuffer {
                storage: false,
                comp: Comp::Float,
            } => Resource::Texel {
                view: self.view,
                format: vk::Format::R32G32B32A32_SFLOAT,
                comp: Comp::Float,
                components: 4,
                storage: false,
            },
            _ => bail!("incompatible CPU shadow-plane descriptor {kind:?}"),
        })
    }
    pub fn count(&self) -> u32 {
        self.count
    }
    /// Current source-authored planes, not the descriptor or allocation size.
    pub fn published_bytes(&self) -> u64 {
        u64::from(self.count) * 64
    }
    pub fn initialized_prefix(&self) -> u64 {
        self.initialized_prefix
    }
    pub fn binding_bytes(&self) -> u64 {
        self.bound_bytes
    }
    pub fn binding(
        self: &Arc<Self>,
        path: ResourcePath,
        binding: u32,
        kind: &DescKind,
    ) -> Result<Binding> {
        if self.slice.is_none() {
            ensure!(
                path == ResourcePath::user(2, 0x10) || path == ResourcePath::user(4, 0x30),
                "cleared planes outside classifier/reveal plane path"
            );
        }
        Ok(Binding {
            source: path,
            binding,
            resource: self.resource(kind)?,
            lease: self.clone(),
        })
    }
}
/// Four-byte scalar publications, separate from the CPU plane allocation and
/// the GPU arguments. Their retained ring slices are verified at reveal prepare.
pub fn reveal_scalars(ring: &mut FrameRing, quad_count: u32) -> Result<Vec<RingSlice>> {
    (0..18)
        .map(|i| {
            let scalar = RevealSlot::new(i)?
                .variation_constant(quad_count)?
                .to_le_bytes();
            ring.write(&scalar, 4)
        })
        .collect()
}
/// A typed texel view created over one immutable ring publication. Only this
/// owner destroys the view; recordings retain it through completion.
pub struct RingTexelView {
    device: Device,
    pub slice: RingSlice,
    pub view: vk::BufferView,
    pub format: vk::Format,
}
impl RingTexelView {
    /// # Safety
    /// `slice` belongs to `device`'s ring (created with UNIFORM_TEXEL_BUFFER
    /// usage), its bytes stay immutable through every use, and the caller checked
    /// `format`'s UNIFORM_TEXEL_BUFFER buffer feature on the physical device.
    pub unsafe fn create(device: &Device, slice: RingSlice, format: vk::Format, texel_bytes: u64) -> Result<Arc<Self>> {
        ensure!(
            slice.buffer != vk::Buffer::null() && texel_bytes != 0 && slice.range != 0
                && slice.range % texel_bytes == 0,
            "ring texel view range {:#x} is not a multiple of the {texel_bytes}-byte texel",
            slice.range
        );
        // Ring texel views serve a uniform texel descriptor; the ring buffer also carries STORAGE_TEXEL usage that
        // formats such as R32G32B32_SFLOAT lack (VUID-VkBufferViewCreateInfo-format-08779).
        let view = unsafe {
            sv_vkcore::vk_device::create_texel_buffer_view(
                device,
                slice.buffer,
                Some(sv_prim::bind_tables::ring::VkRingMemory::USAGE),
                format,
                slice.offset,
                slice.range,
                vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
            )
        }?;
        Ok(Arc::new(Self {
            device: device.clone(),
            slice,
            view,
            format,
        }))
    }
}
impl Drop for RingTexelView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.view, None) }
    }
}
impl Drop for QuadUpload {
    fn drop(&mut self) {
        if let Some(device) = &self.device {
            unsafe { device.destroy_buffer_view(self.view, None) }
        }
    }
}

/// A producer must issue this capability *after* encoding its actual writes.
/// No safe constructor accepts a ready flag. Same-command prerequisites include
/// the exact command segment, not just FrameGeneration (submit_prefix reuses it).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WrittenResource {
    Buffer(u64),
    Image { backing: u64, image: u64 },
}
impl ImageInput {
    pub fn written_resource(&self) -> WrittenResource {
        WrittenResource::Image {
            backing: self.engine_backing,
            image: self.image.as_raw(),
        }
    }
}

/// Minted monotonic output capability. A prepared writer cannot choose an old
/// epoch or duplicate the primary epoch for its companion. IDs are local native
/// shadow content revisions; the dependency also carries exact resource identity.
pub struct OutputPublication(NonZeroU64);
static OUTPUT_EPOCH: AtomicU64 = AtomicU64::new(1);
pub fn next_output_publication(previous: NonZeroU64) -> Result<OutputPublication> {
    let old = OUTPUT_EPOCH
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |v| {
            v.max(previous.get()).checked_add(1)
        })
        .map_err(|_| anyhow::anyhow!("native shadow content epoch exhausted"))?;
    Ok(OutputPublication(
        NonZeroU64::new(old.max(previous.get()) + 1).context("zero output epoch")?,
    ))
}
impl OutputPublication {
    pub fn value(&self) -> NonZeroU64 {
        self.0
    }
}

pub struct WrittenDependency {
    segment: std::sync::OnceLock<(sv_frame::FrameGeneration, vk::CommandBuffer)>,
    publication: NonZeroU64,
    retired: std::sync::atomic::AtomicBool,
    queue_family: u32,
    resource: WrittenResource,
    produced: std::sync::atomic::AtomicBool,
    processing: Option<ReservedProcessingWrite>,
}
impl WrittenDependency {
    /// A reservation is an admission-time dependency, NOT a produced receipt.
    /// Only the integrated real CS280 recorder can fulfill it. require() and
    /// prove_retired() refuse it until that exact writer actually records.
    pub(super) fn reserve_scene13(
        rec: &Recording<'_>,
        publication: NonZeroU64,
        queue_family: u32,
        resource: WrittenResource,
    ) -> Result<Self> {
        ensure!(
            rec.key.is_some(),
            "scene13 plan needs real completion owner"
        );
        Ok(Self {
            segment: std::sync::OnceLock::new(),
            publication,
            retired: std::sync::atomic::AtomicBool::new(false),
            queue_family,
            resource,
            produced: std::sync::atomic::AtomicBool::new(false),
            processing: None,
        })
    }
    pub(super) fn preflight_scene13_family(&self, family: u32) -> Result<()> {
        ensure!(
            self.queue_family == family,
            "scene13 writer device family changed"
        );
        Ok(())
    }
    pub(super) fn fulfill_scene13(&self, rec: &Recording<'_>, queue_family: u32) -> Result<()> {
        ensure!(
            queue_family == self.queue_family,
            "scene13 writer changed device family"
        );
        let key = rec
            .key
            .context("scene13 writer lacks real completion owner")?;
        self.segment
            .set((key, rec.command))
            .map_err(|_| anyhow::anyhow!("scene13 writer already fulfilled"))?;
        self.produced.store(true, Ordering::Release);
        Ok(())
    }
    /// # Safety
    /// The named resource publication was actually written on this exact command
    /// segment, all native producer leases retained, and any queue-family release
    /// complete. This is the cross-module producer ABI, not a way to bless labels.
    pub unsafe fn after_write(
        rec: &Recording<'_>,
        publication: NonZeroU64,
        queue_family: u32,
        resource: WrittenResource,
    ) -> Result<Self> {
        Ok(Self {
            segment: std::sync::OnceLock::from((
                rec.key
                    .context("shadow dependency needs real frame owner")?,
                rec.command,
            )),
            publication,
            retired: std::sync::atomic::AtomicBool::new(false),
            queue_family,
            resource,
            produced: std::sync::atomic::AtomicBool::new(true),
            processing: None,
        })
    }
    /// Query the executing frame owner; Pending/Recording/Aborted/unknown are
    /// NOT completion. Cross-queue callers must also finish ownership transfer.
    pub fn prove_retired(
        self,
        owner: &mut sv_frame::startup_frame_commands::FrameCommands,
    ) -> Result<Self> {
        self.mark_retired(owner)?;
        Ok(self)
    }
    pub(crate) fn is_produced(&self) -> bool {
        self.produced.load(Ordering::Acquire)
    }
    /// Content publication a consumer's ImageInput/BufferSpan must carry.
    pub fn publication(&self) -> NonZeroU64 {
        self.publication
    }
    pub(crate) fn mark_retired(
        &self,
        owner: &mut sv_frame::startup_frame_commands::FrameCommands,
    ) -> Result<()> {
        ensure!(self.is_produced(), "planned source write has not recorded");
        let (key, _) = self
            .segment
            .get()
            .context("missing actual writer segment")?;
        receipt_joins::require_retirement(owner.generation_status(*key)?)?;
        self.retired.store(true, Ordering::Release);
        Ok(())
    }
    pub(super) fn require(
        &self,
        rec: &Recording<'_>,
        publication: u64,
        queue_family: u32,
        resource: WrittenResource,
    ) -> Result<()> {
        ensure!(
            self.produced.load(Ordering::Acquire),
            "planned source write has not recorded"
        );
        ensure!(
            self.resource == resource,
            "shadow completion belongs to another native resource/backing"
        );
        ensure!(
            self.queue_family == queue_family,
            "foreign-family shadow ownership transfer has no native owner; not admitted"
        );
        ensure!(
            self.publication.get() == publication,
            "stale shadow producer publication"
        );
        ensure!(
            self.retired.load(Ordering::Acquire)
                || self
                    .segment
                    .get()
                    .is_some_and(|(key, command)| rec.key == Some(*key) && rec.command == *command),
            "shadow input needs real cross-recording completion/ownership dependency"
        );
        Ok(())
    }
}

/// One real image-view snapshot, acquired with its allocation lease. Dimensions
/// and range are normalized by the owner; creator sentinels are not accepted.
#[derive(Clone)]
pub struct ImageInput {
    pub engine_backing: u64,
    pub publication: NonZeroU64,
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub usage: vk::ImageUsageFlags,
    pub range: vk::ImageSubresourceRange,
    pub total_mips: u32,
    pub total_layers: u32,
    pub backing_extent: [u32; 2],
    pub lease: Lease,
}
impl ImageInput {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.engine_backing != 0
                && self.image != vk::Image::null()
                && self.view != vk::ImageView::null()
                && self.format != vk::Format::UNDEFINED,
            "missing shadow image owner"
        );
        ensure!(
            !self.backing_extent.contains(&0)
                && self.range.level_count != 0
                && self.range.layer_count != 0
                && !self.range.aspect_mask.is_empty(),
            "empty shadow image range"
        );
        ensure!(
            self.range
                .base_mip_level
                .checked_add(self.range.level_count)
                .is_some_and(|e| e <= self.total_mips)
                && self
                    .range
                    .base_array_layer
                    .checked_add(self.range.layer_count)
                    .is_some_and(|e| e <= self.total_layers),
            "shadow image range is not normalized"
        );
        Ok(())
    }
    fn use_on(
        &self,
        rec: &mut Recording<'_>,
        image_base: usize,
        storage: bool,
        write: bool,
    ) -> Result<()> {
        let depth = self
            .range
            .aspect_mask
            .intersects(vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL);
        let state = AccessState {
            layout: if storage {
                vk::ImageLayout::GENERAL
            } else {
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
            },
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: if storage {
                vk::AccessFlags2::SHADER_STORAGE_READ
                    | if write {
                        vk::AccessFlags2::SHADER_STORAGE_WRITE
                    } else {
                        vk::AccessFlags2::empty()
                    }
            } else {
                vk::AccessFlags2::SHADER_SAMPLED_READ
            },
        };
        startup_reader_chokes::apply_image_access(
            rec,
            image_base,
            self.image,
            self.format,
            Some((self.total_mips, self.total_layers)),
            Some(SubRange {
                mip0: self.range.base_mip_level,
                mips: self.range.level_count,
                layer0: self.range.base_array_layer,
                layers: self.range.layer_count,
                aspect: if depth {
                    AspectClass::DepthStencil
                } else {
                    AspectClass::Color
                },
            }),
            Want::State(state),
            &self.lease,
        )?;
        Ok(())
    }
    /// Write-only storage use. An untracked range has no contents to keep, so
    /// it is discarded (UNDEFINED -> GENERAL after all earlier memory writes,
    /// covering aliased placements). A tracked range keeps its layout edge.
    fn overwrite_on(&self, rec: &mut Recording<'_>, image_base: usize) -> Result<()> {
        let state = AccessState {
            layout: vk::ImageLayout::GENERAL,
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::SHADER_STORAGE_WRITE,
        };
        let range = SubRange {
            mip0: self.range.base_mip_level,
            mips: self.range.level_count,
            layer0: self.range.base_array_layer,
            layers: self.range.layer_count,
            aspect: AspectClass::Color,
        };
        ensure!(
            self.range.aspect_mask == vk::ImageAspectFlags::COLOR,
            "write-only storage overwrite needs a color range, got {:?}",
            self.range.aspect_mask
        );
        let dims = Some((self.total_mips, self.total_layers));
        let runs = startup_reader_chokes::tracked_runs(image_base, self.image)?;
        if range_untracked(self.range, &runs) {
            startup_reader_chokes::apply_image_discard(
                rec,
                image_base,
                self.image,
                self.format,
                dims,
                range,
                state,
                &self.lease,
            )?;
        } else {
            startup_reader_chokes::apply_image_access(
                rec,
                image_base,
                self.image,
                self.format,
                dims,
                Some(range),
                Want::State(state),
                &self.lease,
            )?;
        }
        Ok(())
    }
    /// Channel-preserving storage write: the lowered stage reads each texel
    /// only to write its unselected channels back (RDNA partial-dmask store),
    /// so the bound range keeps its previous contents. Tracked contents
    /// transition from their tracked layout (never UNDEFINED). A range that
    /// never had contents is first offered to its creating owner's pending
    /// first-init clear; otherwise it is cleared once to zero here (stock
    /// preserves the allocation's contents there; a native allocation has
    /// none), then used as GENERAL storage read/write.
    fn preserve_on(
        &self,
        rec: &mut Recording<'_>,
        image_base: usize,
        path: &ResourcePath,
    ) -> Result<()> {
        let runs = startup_reader_chokes::tracked_runs(image_base, self.image)?;
        if preserved_contents_plan(self.range, &runs)? == PreservedPlan::FirstUseClear {
            ensure_first_use_clearable(self)?;
            let owner_cleared =
                startup_reader_chokes::drain_first_init_of(rec, image_base, self.image)?;
            let runs = startup_reader_chokes::tracked_runs(image_base, self.image)?;
            let cleared_here = if owner_cleared
                && preserved_contents_plan(self.range, &runs)? == PreservedPlan::Tracked
            {
                false
            } else {
                self.clear_first_use(rec, image_base)?;
                true
            };
            let (image, format, range) = (self.image, self.format, self.range);
            sv_core::startup_guard_log::observe_once(
                "shadow channel-preserving storage first use",
                image.as_raw(),
                || {
                    format!(
                        "{path:?} image {image:?} {format:?} mip{}+{} layer{}+{}: no previous contents; \
                         {} before the read-modify-write dispatch (stock preserves allocation contents)",
                        range.base_mip_level,
                        range.level_count,
                        range.base_array_layer,
                        range.layer_count,
                        if cleared_here {
                            "cleared to zero"
                        } else {
                            "initialised by its owner's pending first-init clear"
                        }
                    )
                },
            );
        }
        self.use_on(rec, image_base, true, true)
    }
    /// UNDEFINED -> TRANSFER_DST_OPTIMAL (discard: nothing to keep, after all
    /// earlier memory writes), vkCmdClearColorImage of exactly the bound
    /// range. The tracker then holds CLEAR/TRANSFER_WRITE, so the following
    /// use_on emits the TRANSFER_DST -> GENERAL compute read/write barrier.
    fn clear_first_use(&self, rec: &mut Recording<'_>, image_base: usize) -> Result<()> {
        let state = AccessState {
            layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            stage: vk::PipelineStageFlags2::CLEAR,
            access: vk::AccessFlags2::TRANSFER_WRITE,
        };
        startup_reader_chokes::apply_image_discard(
            rec,
            image_base,
            self.image,
            self.format,
            Some((self.total_mips, self.total_layers)),
            SubRange {
                mip0: self.range.base_mip_level,
                mips: self.range.level_count,
                layer0: self.range.base_array_layer,
                layers: self.range.layer_count,
                aspect: AspectClass::Color,
            },
            state,
            &self.lease,
        )?;
        // All-zero bits are zero in every float, UNORM/SNORM and integer
        // interpretation of the clear color union.
        unsafe {
            rec.device.cmd_clear_color_image(
                rec.command,
                self.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &vk::ClearColorValue { uint32: [0; 4] },
                &[self.range],
            )
        };
        Ok(())
    }
}

/// How a channel-preserving storage write gets its previous contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PreservedPlan {
    /// Every bound cell has tracked contents (any earlier frame or pass).
    Tracked,
    /// No bound cell ever had contents: clear once before the dispatch.
    FirstUseClear,
}

/// Partially tracked ranges are refused by name: a clear would destroy the
/// tracked cells and an UNDEFINED transition would discard them.
fn preserved_contents_plan(
    range: vk::ImageSubresourceRange,
    runs: &[(u32, u32, u32, u32, Option<vk::ImageLayout>)],
) -> Result<PreservedPlan> {
    if require_tracked_image_range(range, runs).is_ok() {
        return Ok(PreservedPlan::Tracked);
    }
    ensure!(
        range.level_count != 0 && range.layer_count != 0,
        "empty channel-preserving storage range"
    );
    ensure!(
        range_untracked(range, runs),
        "channel-preserving storage range mip{}+{} layer{}+{} is only partly tracked; \
         neither a clear nor an UNDEFINED transition keeps the tracked cells",
        range.base_mip_level,
        range.level_count,
        range.base_array_layer,
        range.layer_count
    );
    Ok(PreservedPlan::FirstUseClear)
}

/// vkCmdClearColorImage needs a color image created with TRANSFER_DST.
fn ensure_first_use_clearable(image: &ImageInput) -> Result<()> {
    ensure!(
        image.range.aspect_mask == vk::ImageAspectFlags::COLOR,
        "first-use clear needs a color range, got {:?}",
        image.range.aspect_mask
    );
    ensure!(
        image.usage.contains(vk::ImageUsageFlags::TRANSFER_DST),
        "first-use clear of {:?} needs TRANSFER_DST usage, image has {:?}",
        image.image,
        image.usage
    );
    Ok(())
}

/// Immutable mounted texture publication. This preserves the existing upload
/// owner's exception: its already-uploaded layout is not initialized again by
/// the mutable target tracker and needs no fabricated frame-write receipt.
/// Use the family already captured by the renderer or classifier. Descriptor
/// packing can run while the caller owns the renderer pool mutex.
#[derive(Clone)]
pub struct MountedSample {
    access: super::record::Access,
    queue_family: u32,
}
impl MountedSample {
    pub(super) fn from_classifier_access(
        frame: super::interface::FrameIdentity,
        access: &super::record::Access,
        family: u32,
    ) -> Result<Self> {
        access.validate(frame)?;
        validate_mounted_access(access)?;
        ensure!(family != vk::QUEUE_FAMILY_IGNORED, "mounted sample missing queue family");
        Ok(Self {
            access: access.clone(),
            queue_family: family,
        })
    }
    fn lease(&self) -> &Lease {
        match &self.access {
            super::record::Access::Image {
                binding: startup_reader_chokes::NativeBinding::Image { lease, .. },
                ..
            } => lease,
            _ => unreachable!("checked mounted sampled image"),
        }
    }
}
fn validate_mounted_access(access: &super::record::Access) -> Result<()> {
    use startup_reader_chokes::NativeBinding;
    ensure!(
        matches!(access, super::record::Access::Image {
        binding: NativeBinding::Image { owner, role: startup_reader_chokes::ImageRole::Sampled, usage, .. },
        stage, access, layout, reads_old: true, ..
    } if *owner == crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER
        && *usage == vk::ImageUsageFlags::SAMPLED
        && *stage == vk::PipelineStageFlags2::COMPUTE_SHADER
        && *access == vk::AccessFlags2::SHADER_SAMPLED_READ
        && *layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
        "shadow mounted sample must be a real immutable mounted-TXD compute read"
    );
    Ok(())
}

#[derive(Clone, Copy)]
pub struct FeedbackTarget {
    pub(super) shell: u64,
    pub(super) lane: usize,
    pub(super) root: u64,
    pub(super) generation: u64,
}

/// Full source-selected bindings including constants/camera and helper sampler.
/// Every reflected *resource* (including array elements) has a corresponding
/// access here. The common backend retains samplers/descriptor pools too.
pub enum InputUse {
    Buffer {
        path: ResourcePath,
        span: BufferSpan,
        buffer: vk::Buffer,
        texel_view: Option<vk::BufferView>,
        lease: Lease,
        dependency: Option<Arc<WrittenDependency>>,
        write: bool,
    },
    Image {
        path: ResourcePath,
        image: ImageInput,
        dependency: Option<Arc<WrittenDependency>>,
        storage: bool,
        write: bool,
    },
    MountedSample {
        path: ResourcePath,
        sample: MountedSample,
    },
    /// CS124 reads the resident mip suffix through the shared image tracker.
    StreamedSample {
        path: ResourcePath,
        sample: super::record::StreamedLightSample,
    },
    Ring {
        path: ResourcePath,
        slice: RingSlice,
    },
    Planes {
        path: ResourcePath,
        upload: Arc<QuadUpload>,
    },
    /// 0643AE48 and 08526A19 explicitly clear D122. CS123 samples a
    /// null descriptor with no image, producer receipt or backing lease.
    EmptyClassifierAux {
        path: ResourcePath,
    },
    /// City127 observed cleared sampled slots in both classifier contexts.
    EmptyClassifierSample {
        path: ResourcePath,
    },
    /// The shader still issues its storage write, but the null descriptor
    /// discards it. No backing, transition or content publication exists.
    EmptyClassifierStorage {
        path: ResourcePath,
    },
    /// CS124 reads the absent A623 and A624 slots as null storage buffers.
    EmptyClassifierBuffer {
        path: ResourcePath,
    },
    /// A typed texel view of immutable host-written ring bytes (the CS123 light
    /// arrays 7DB0A16B / 8360B569, 0643B3A0 `UploadAndBindTransientBufferViewDcb`).
    /// Host visibility as [`InputUse::Ring`]; the view is owned by `texel`.
    RingTexel {
        path: ResourcePath,
        texel: Arc<RingTexelView>,
    },
    /// Contents written earlier in this frame's recording by `producer`, an
    /// earlier processing dispatch whose output is the same backing image
    /// through a different wrapper (so neither its view, lease nor receipt is
    /// this binding's). Admission is the image tracker's tracked contents over
    /// the whole bound range at record time; only processing programs use it.
    Tracked {
        path: ResourcePath,
        image: ImageInput,
        producer: ProcessingSite,
        storage: bool,
        write: bool,
    },
    /// An image another native owner published earlier in this frame (scene
    /// depth, G-buffers, water targets, engine defaults) joined by engine
    /// semantic `hash`. CS121/CS122 may also bind a read-write aux storage
    /// view whose previous contents stock keeps; the classifier CS123..CS130
    /// and the reveal CS137..CS154 admit it read-only only
    /// ([`scene_input_admitted`]). Admission is the image tracker's contents
    /// over the whole bound range at record time; an untracked range is
    /// refused by name, never UNDEFINED-discarded.
    SceneImage {
        path: ResourcePath,
        image: ImageInput,
        hash: u32,
        storage: bool,
        write: bool,
    },
    /// Read-only bytes of another native owner (the A146 rotating root, the
    /// scene tail buffer, frame rows) behind a conservative all-prior-writes
    /// to compute-read barrier. Classifier (CS121..CS130) and reveal only.
    Eye {
        path: ResourcePath,
        buffer: crate::startup_reader_draws::BufferSlice,
        view: vk::BufferView,
    },
    SceneBuffer {
        path: ResourcePath,
        buffer: crate::startup_reader_draws::BufferSlice,
        hash: u32,
    },
    /// CS130 (0643BEE0) writes one float to the selected owner+B0 lane.
    /// This is a dedicated output, separate from read-only scene buffers.
    Feedback {
        target: FeedbackTarget,
        path: ResourcePath,
        view: vk::BufferView,
        buffer: crate::startup_reader_draws::BufferSlice,
    },
}

// Only direct, non-array paths match. USER2 and USER4 belong to the two
// different classifier stages, even when both sampled slots are empty.
fn empty_classifier_kernel(path: &ResourcePath, storage: bool) -> Option<ClassifierKernel> {
    if path.dynamic || !path.chain.is_empty() {
        return None;
    }
    match (path.user_sgpr, path.byte, storage) {
        (2, 0x70, false) | (2, 0xf0, true) => Some(ClassifierKernel::ClassifyTiles),
        (4, 0xb0 | 0x130, false) | (4, 0x220, true) => Some(ClassifierKernel::BalanceCost),
        _ => None,
    }
}

fn empty_classifier_buffer(path: &ResourcePath) -> bool {
    *path == ResourcePath::user(4, 0x20) || *path == ResourcePath::user(4, 0x30)
}

/// Scene-input admission policy (brief X decision 1): CS121/CS122 keep their
/// read-write scene views; the classifier CS123..CS130 and the reveal
/// CS137..CS154 admit sampled / read-only scene inputs under the same tracker
/// rule (contents for every bound cell at record time, never discarded).
/// Every other program refuses scene inputs.
pub(super) fn scene_input_admitted(program: ShadowProgram, usage: &InputUse) -> bool {
    use ClassifierKernel::{UnifiedClearRaster, UnifiedClearRay};
    match usage {
        InputUse::EmptyClassifierAux { path } =>
            program == ShadowProgram::Classifier(ClassifierKernel::ClassifyTiles)
                && *path == ResourcePath::user(2, 0x110),
        InputUse::EmptyClassifierSample { path } =>
            empty_classifier_kernel(path, false).map(ShadowProgram::Classifier) == Some(program),
        InputUse::EmptyClassifierStorage { path } =>
            empty_classifier_kernel(path, true).map(ShadowProgram::Classifier) == Some(program),
        InputUse::EmptyClassifierBuffer { path } =>
            program == ShadowProgram::Classifier(ClassifierKernel::BalanceCost)
                && empty_classifier_buffer(path),
        InputUse::StreamedSample { .. } =>
            program == ShadowProgram::Classifier(ClassifierKernel::BalanceCost),
        InputUse::SceneImage { hash: 0xAAB0_CCB1, path, storage, write, .. } =>
            matches!(program, ShadowProgram::Reveal(_)) && !*storage && !*write
                && *path == ResourcePath::user(2, 0x1c0),
        InputUse::SceneImage { write, .. } => match program {
            ShadowProgram::Classifier(UnifiedClearRaster | UnifiedClearRay) => true,
            ShadowProgram::Classifier(_) | ShadowProgram::Reveal(_) => !*write,
            _ => false,
        },
        InputUse::Eye { path, .. } => matches!(program, ShadowProgram::Reveal(_))
            && *path == ResourcePath::user(2, 0x50),
        InputUse::SceneBuffer { .. } => {
            matches!(program, ShadowProgram::Classifier(_) | ShadowProgram::Reveal(_))
        }
        InputUse::Feedback { path, buffer, view, .. } => {
            program == ShadowProgram::Classifier(ClassifierKernel::SetDirectionalVisible)
                && validate_feedback_slice(path, buffer, *view).is_ok()
        }
        _ => true,
    }
}
impl InputUse {
    fn path(&self) -> &ResourcePath {
        match self {
            Self::Buffer { path, .. }
            | Self::Image { path, .. }
            | Self::Tracked { path, .. }
            | Self::SceneImage { path, .. }
            | Self::Eye { path, .. }
            | Self::SceneBuffer { path, .. }
            | Self::Feedback { path, .. }
            | Self::MountedSample { path, .. }
            | Self::StreamedSample { path, .. }
            | Self::Ring { path, .. }
            | Self::RingTexel { path, .. }
            | Self::EmptyClassifierAux { path }
            | Self::EmptyClassifierSample { path }
            | Self::EmptyClassifierStorage { path }
            | Self::EmptyClassifierBuffer { path }
            | Self::Planes { path, .. } => path,
        }
    }
}

pub struct BindingPacket {
    pub bindings: Vec<Binding>,
    pub push: Vec<u32>,
    pub uses: Vec<InputUse>,
}

fn validate_scene_inputs(program: ShadowProgram, packet: &BindingPacket) -> Result<()> {
    for usage in &packet.uses {
        ensure!(
            scene_input_admitted(program, usage),
            "scene input {:?} not admitted for {program:?}",
            usage.path()
        );
        if matches!(usage, InputUse::EmptyClassifierAux { .. }
            | InputUse::EmptyClassifierSample { .. } | InputUse::EmptyClassifierStorage { .. }
            | InputUse::EmptyClassifierBuffer { .. }) {
            ensure!(
                packet.uses.iter().filter(|u| u.path() == usage.path()).count() == 1
                    && packet.bindings.iter().filter(|b| &b.source == usage.path()).count() == 1,
                "{program:?} null descriptor requires exactly one binding at {:?}", usage.path()
            );
        }
    }
    Ok(())
}

pub struct DeviceInputs<'a> {
    pub instance: &'a Instance,
    pub physical: vk::PhysicalDevice,
    pub device: &'a Device,
    pub features: &'a vk::PhysicalDeviceFeatures,
    pub shader_features: EnabledShaderFeatures,
}

/// Prepared immutable descriptors from the SAME mounted selected stage. No
/// caller can claim a random ready pipeline has a shadow identity.
pub struct PreparedCompute {
    program: ShadowProgram,
    bound: Arc<PreparedTiledBindings>,
    uses: Vec<InputUse>,
    bindings: Vec<Binding>,
    groups: [u32; 3],
    mounted_publication: NonZeroU64,
    writable_paths: Vec<ResourcePath>,
    /// Reflected storage images the lowered SPIR-V only writes (never reads),
    /// and those it rewrites while preserving unselected channels. Only these
    /// may be admitted without an earlier content producer this frame.
    storage_writes: StorageWrites,
    indirect_limits: [u32; 3],
    balance: Option<(Arc<super::interface::SelectedPass>, Arc<()>)>,
    frame: Option<super::interface::FrameIdentity>,
    reveal: Option<(
        reveal_adapter::PipelineIdentity,
        Arc<reveal_adapter::RevealSamplingInput>,
    )>,
    /// Component signature the program was lowered for (AA3c; empty = owner hints only).
    comps: binder::CompSignature,
}
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
impl PreparedCompute {
    /// Uses the mounted FXDB, existing lowerer and shared TiledPipeline. `make`
    /// packs actual native BindTables/ring bindings after exact reflection. It
    /// does not load its own shader copy or construct another GPU backend.
    pub fn prepare(
        device: DeviceInputs<'_>,
        db: &EffectReadiness,
        mounted_publication: NonZeroU64,
        program: ShadowProgram,
        source_selector: u16,
        groups: [u32; 3],
        hints: &sv_shader::reflect::ReflectOptions,
        make: impl FnOnce(&Lowered) -> Result<BindingPacket>,
    ) -> Result<Self> {
        ensure!(
            !matches!(program, ShadowProgram::Reveal(_)),
            "reveal requires prepare_reveal with the checked direct-source adapter"
        );
        Self::prepare_inner(
            device,
            db,
            mounted_publication,
            program,
            source_selector,
            groups,
            hints,
            None,
            make,
        )
    }
    /// Checked all18 source adapter. `make` resolves normal reflected paths only:
    /// skip reveal_adapter::sampled_path BEFORE BindTables lookup. This owner
    /// injects that binding/use from the coherent scene13 snapshot itself.
    pub fn prepare_reveal(
        device: DeviceInputs<'_>,
        db: &EffectReadiness,
        mounted_publication: NonZeroU64,
        slot: RevealSlot,
        source_selector: u16,
        frame: super::interface::FrameIdentity,
        source: Arc<reveal_adapter::RevealSamplingInput>,
        hints: &sv_shader::reflect::ReflectOptions,
        make: impl FnOnce(&Lowered) -> Result<BindingPacket>,
    ) -> Result<Self> {
        source.preflight(frame)?;
        Self::prepare_inner(
            device,
            db,
            mounted_publication,
            ShadowProgram::Reveal(slot),
            source_selector,
            [1, 1, 1],
            hints,
            Some(source),
            make,
        )
    }
    pub fn reveal_identity(&self) -> Option<&reveal_adapter::PipelineIdentity> {
        self.reveal.as_ref().map(|(key, _)| key)
    }
    fn prepare_inner(
        device: DeviceInputs<'_>,
        db: &EffectReadiness,
        mounted_publication: NonZeroU64,
        program: ShadowProgram,
        source_selector: u16,
        groups: [u32; 3],
        hints: &sv_shader::reflect::ReflectOptions,
        source: Option<Arc<reveal_adapter::RevealSamplingInput>>,
        make: impl FnOnce(&Lowered) -> Result<BindingPacket>,
    ) -> Result<Self> {
        ensure!(
            program != ShadowProgram::Classifier(ClassifierKernel::BalanceCost),
            "CS124 must use prepare_balance with the checked SelectedPipeline and source-derived ClassifierN1; stock console-record ABI is not admitted"
        );
        let spec = program.spec()?;
        let effect = db
            .effect(program.effect())
            .context("selected shadow effect not mounted")?;
        let technique = effect
            .techniques
            .get(usize::from(source_selector))
            .context("source-selected shadow selector missing")?;
        let name = db
            .catalog()
            .bytes()
            .get(technique.name.clone())
            .context("shadow technique name outside mounted metadata")?;
        ensure!(
            name.strip_suffix(&[0]).unwrap_or(name) == spec.technique.as_bytes(),
            "source-selected shadow technique does not match closed program"
        );
        let pass = effect
            .pass(usize::from(source_selector), usize::from(spec.variation))
            .context("selected shadow variation missing")?;
        let PassStages::Compute(id) = pass.stages else {
            bail!("selected shadow pass is not compute")
        };
        ensure!(
            id.family == 5 && id.ordinal == spec.ordinal,
            "selected shadow stage identity changed"
        );
        let mounted_stage = db
            .stage(id)
            .and_then(|s| s.program.as_ref())
            .context("selected shadow header missing")?;
        let header = db
            .catalog()
            .bytes()
            .get(mounted_stage.header.clone())
            .context("selected shadow header range")?;
        ensure!(
            fnv(header) == spec.header_fnv,
            "selected shadow header differs from evidence"
        );
        let mut input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
        ensure!(
            fnv(input.code) == spec.code_fnv,
            "selected shadow code digest differs from evidence"
        );
        let transformed = if matches!(program, ShadowProgram::Reveal(_)) {
            ensure!(source.is_some(), "reveal has no coherent native source");
            Some(reveal_adapter::transform(spec.ordinal, header, input.code)?)
        } else {
            ensure!(
                source.is_none(),
                "reveal source supplied to another program"
            );
            None
        };
        if let Some((code, _)) = &transformed {
            input.code = code;
        }
        // Supply the owner's initial component types before constructing the packet.
        // The bound views' component signature overrides them below (AA3c).
        let mut hints = hints.clone();
        match program {
            ShadowProgram::Classifier(k) => classifier_hints(k, &mut hints),
            ShadowProgram::Reveal(_) => {
                hints
                    .comp_hints
                    .insert(ResourcePath::user(2, 0x620).key(), Comp::Uint);
                // CS137..154 use D6FABF8 as stencil. CS137 00E0/00F0
                // loads the value masked by 7, 8 and 64 at 010C/1704/27B0.
                hints.comp_hints.insert(ResourcePath::user(2, 0x1c0).key(), Comp::Uint);
            }
            _ => {}
        }
        let mut lowered = crate::startup_sv_pixel_binding::lower_stage_with_reflection(
            &input,
            &Options::default(),
            &hints,
            device.shader_features,
        )?;
        ensure!(
            lowered.workgroup == Some(spec.local),
            "selected shadow local size changed"
        );
        ensure!(
            !groups.contains(&0),
            "selected shadow dispatch grid is empty; not a recorded output"
        );
        require_original_stage_without_arrays(&lowered)?;
        let mut packet = make(&lowered)?;
        ensure!(
            matches!(program, ShadowProgram::Processing(_))
                || !packet.uses.iter().any(|u| matches!(u, InputUse::Tracked { .. })),
            "tracked same-backing admission is limited to processing dispatches"
        );
        if let Some(s) = &source {
            s.bind(&lowered, &mut packet)?;
        }
        validate_scene_inputs(program, &packet)?;
        // AA3c: the declared Sampled Type follows the resolved native views
        // (VUID-vkCmdDispatch-format-07753). A differing signature lowers its
        // variant lazily; the packet adopts its declarations, then the shared
        // component refusal checks every bound view before any pipeline exists.
        let comps = dispatch_signature(&packet.bindings)
            .with_context(|| format!("{program:?} component signature"))?;
        let variant_hints = signature_hints(&hints, &packet.bindings, &comps);
        if variant_hints.comp_hints != hints.comp_hints
            || variant_hints.storage_formats != hints.storage_formats
        {
            let variant = crate::startup_sv_pixel_binding::lower_stage_with_reflection(
                &input,
                &Options::default(),
                &variant_hints,
                device.shader_features,
            )
            .with_context(|| format!("{program:?} component variant {comps:?}"))?;
            adopt_components(&lowered, &variant, &mut packet.bindings)
                .with_context(|| format!("{program:?} component variant {comps:?}"))?;
            super::log_once(
                &format!("cascade-comp-variant-{program:?}-{source_selector}-{comps:?}"),
                || format!("MV-08 {program:?} selector={source_selector} lowered component variant {comps:?}"),
            );
            lowered = variant;
        }
        let refused = component_refusals(&packet.bindings);
        ensure!(
            refused.is_empty(),
            "{program:?} selector={source_selector}: {}",
            refused.join("; ")
        );
        let storage_writes = StorageWrites::of(&lowered);
        validate_feedback(program, &packet)?;
        validate_packet(&packet, &storage_writes)?;
        let writable_paths = lowered
            .descriptors
            .iter()
            .filter(|d| d.writable)
            .map(|d| d.source.clone())
            .collect();
        let pipeline = TiledPipeline::build_with_features(
            device.instance,
            device.physical,
            device.device,
            device.features,
            device.shader_features,
            &[lowered],
            None,
        )?;
        let bound = pipeline.prepare_bindings(&[StageBindings {
            bindings: &packet.bindings,
            push: &packet.push,
        }])?;
        let indirect_limits = unsafe {
            device
                .instance
                .get_physical_device_properties(device.physical)
        }
        .limits
        .max_compute_work_group_count;
        Ok(Self {
            program,
            bound,
            uses: packet.uses,
            bindings: packet.bindings,
            groups,
            mounted_publication,
            writable_paths,
            storage_writes,
            indirect_limits,
            balance: None,
            frame: source.as_ref().map(|s| s.frame()),
            reveal: transformed.map(|(_, key)| (key, source.expect("checked source"))),
            comps,
        })
    }
    /// Prepare mandatory CS124 through the GPU sibling's source-pinned N1
    /// transform. The ordinary original-ISA preparation above deliberately cannot
    /// construct this pass. Build/cache `selected` with the actual unique texture
    /// count (or the proved all-source-absent no-array variant), using the existing
    /// SelectedPipeline owner; never run console records through the stock code.
    ///
    /// `packet.uses` must describe EVERY actual bound array element separately,
    /// with its exact ImageInput and real WrittenDependency, plus the immutable
    /// numeric/remap/count RingSlice publications and all other reflected inputs.
    /// Duplicate ResourcePaths for finite sampled-array elements are intentional.
    ///
    /// # Safety
    /// The selected pipeline, frame, sorted numeric upload, immutable classifier
    /// proof and resource snapshots belong to this same source invocation. Ring
    /// bytes are frozen
    /// through completion; supplied view facts are coherent native-owner snapshots.
    pub(crate) unsafe fn prepare_balance(
        frame: super::interface::FrameIdentity,
        mounted_publication: NonZeroU64,
        source_selector: u16,
        selected: &Arc<super::record::SelectedPipeline>,
        classifier: &super::record::n1::ClassifierN1,
        groups: [u32; 3],
        packet: BindingPacket,
    ) -> Result<Self> {
        validate_balance_selection(&selected.selection, mounted_publication, source_selector)?;
        ensure!(
            !groups.contains(&0),
            "selected CS124 grid is empty; not a recorded output"
        );
        ensure!(
            selected.numeric_identity.len() == 1
                && selected.numeric_identity[0].source == selected.selection.stages[0],
            "CS124 selected source differs from its immutable transformed identity"
        );
        // The balance stage keeps its producer requirement for every backed image.
        validate_scene_inputs(ShadowProgram::Classifier(ClassifierKernel::BalanceCost), &packet)?;
        validate_feedback(ShadowProgram::Classifier(ClassifierKernel::BalanceCost), &packet)?;
        validate_packet(&packet, &StorageWrites::default())?;
        let list = selected
            .descriptors(0)
            .iter()
            .find(|d| d.source == ResourcePath::user(2, 0x620))
            .context("CS124 classifier list reflection missing")?;
        ensure!(
            matches!(
                list.kind,
                DescKind::StorageBuffer
                    | DescKind::TexelBuffer {
                        comp: Comp::Uint,
                        ..
                    }
            ),
            "CS124 list requires the recovered UINT owner hint, not Float bit conversion"
        );
        let mut proofs = Vec::new();
        if !classifier.textures.is_empty() {
            let array = selected
                .descriptors(0)
                .iter()
                .find(|d| {
                    matches!(
                        d.detail,
                        sv_shader::BindingDetail::RuntimeSampledImageArray { .. }
                    )
                })
                .context("CS124 selected native sampled array missing")?;
            for texture in &classifier.textures {
                ensure!(
                    packet
                        .uses
                        .iter()
                        .filter(|usage| usage.path() == &array.source
                            && classifier_texture_matches(usage, texture))
                        .count()
                        == 1,
                    "CS124 array image does not have its exact source generation/range/dimensions/lease access"
                );
            }
            proofs.push(classifier.array_proof(array.binding));
        }
        // This verifies the actual transformed variant, frame/scene publication,
        // numeric512/remap12 push strides and bindings, ordered real textures and
        // immutable count. It rejects a no-array variant for present source data.
        let writable_paths = selected
            .descriptors(0)
            .iter()
            .filter(|d| d.writable)
            .map(|d| d.source.clone())
            .collect();
        let bound = unsafe {
            selected.prepare_bindings(
                frame,
                &[StageBindings {
                    bindings: &packet.bindings,
                    push: &packet.push,
                }],
                &proofs,
                Some(classifier),
            )
        }?;
        let pool = crate::vk_device::lock_renderer_pool()?;
        let pool = pool.as_ref().context("CS124 renderer disappeared")?;
        let indirect_limits = unsafe {
            pool.owner
                .instance
                .get_physical_device_properties(pool.physical)
        }
        .limits
        .max_compute_work_group_count;
        Ok(Self {
            program: ShadowProgram::Classifier(ClassifierKernel::BalanceCost),
            bound,
            uses: packet.uses,
            bindings: packet.bindings,
            groups,
            mounted_publication,
            writable_paths,
            storage_writes: StorageWrites::default(),
            indirect_limits,
            balance: Some((selected.selection.clone(), classifier.identity.clone())),
            frame: Some(frame),
            reveal: None,
            comps: binder::CompSignature::default(),
        })
    }

    pub fn program(&self) -> ShadowProgram {
        self.program
    }
    /// Bound-view component signature of the lowered program (AA3c).
    pub(crate) fn component_signature(&self) -> &binder::CompSignature {
        &self.comps
    }
}

fn require_original_stage_without_arrays(lowered: &Lowered) -> Result<()> {
    require_original_descriptors_without_arrays(&lowered.descriptors)
}
fn require_original_descriptors_without_arrays(
    descriptors: &[sv_shader::Descriptor],
) -> Result<()> {
    ensure!(
        !descriptors.iter().any(|d| d.source.dynamic
            || matches!(
                d.detail,
                sv_shader::BindingDetail::RuntimeSampledImageArray { .. }
                    | sv_shader::BindingDetail::RuntimeSampledImageCount { .. }
            )),
        "shadow stage retains an unadapted dynamic descriptor; count/order alone is not native index provenance; checked reveal must eliminate its runtime sampled bank"
    );
    Ok(())
}

fn classifier_texture_matches(usage: &InputUse, source: &super::record::Access) -> bool {
    use super::record::Access;
    use startup_reader_chokes::NativeBinding;
    let Access::Image {
        publication,
        binding:
            NativeBinding::Image {
                owner,
                image,
                view,
                format,
                usage: image_usage,
                range,
                extent,
                lease,
                ..
            },
        dimensions,
        ..
    } = source
    else {
        return false;
    };
    if matches!(*owner, crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER
        | sv_prim::startup_prim_texfamily::STREAMED_OWNER)
    {
        let captured = match usage {
            InputUse::MountedSample { sample, .. } if validate_mounted_access(&sample.access).is_ok() =>
                &sample.access,
            InputUse::StreamedSample { sample, .. } => sample.access(),
            _ => return false,
        };
        let Access::Image {
            publication: actual,
            binding:
                NativeBinding::Image {
                    owner: o,
                    image: i,
                    view: v,
                    format: f,
                    usage: u,
                    range: r,
                    extent: e,
                    lease: l,
                    ..
                },
            dimensions: d,
            ..
        } = captured
        else {
            return false;
        };
        return actual == publication
            && o == owner
            && i == image
            && v == view
            && f == format
            && u == image_usage
            && same_range(*r, *range)
            && e == extent
            && d == dimensions
            && Arc::ptr_eq(l, lease);
    }
    matches!(usage, InputUse::Image { image: actual, storage: false, write: false,
        dependency: Some(_), .. }
        if actual.publication.get() == publication.generation
            && actual.image == *image && actual.view == *view && actual.format == *format
            && actual.usage == *image_usage && same_range(actual.range, *range)
            && [actual.total_mips, actual.total_layers] == *dimensions
            && actual.backing_extent == [extent.width, extent.height]
            && Arc::ptr_eq(&actual.lease, lease))
}

fn validate_balance_selection(
    selection: &super::interface::SelectedPass,
    mounted_publication: NonZeroU64,
    source_selector: u16,
) -> Result<()> {
    let spec = ShadowProgram::Classifier(ClassifierKernel::BalanceCost).spec()?;
    ensure!(
        selection.effect == "cascadeshadows_classify"
            && selection.mounted_publication == mounted_publication.get()
            && selection.selector == source_selector
            && selection.variation == spec.variation
            && selection.stages.len() == 1
            && selection.stages[0].family == 5
            && selection.stages[0].ordinal == 124,
        "CS124 source selection/effect/mount/variation differs from the checked classifier"
    );
    Ok(())
}

// ------------------------------------------------------------------ component signature (AA3c)

/// Combined depth/stencil formats: the numeric class depends on the view
/// aspect, which a `Resource` does not carry. Left to the owner's declaration.
fn aspect_dependent(format: vk::Format) -> bool {
    matches!(
        format,
        vk::Format::D16_UNORM_S8_UINT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT
    )
}

/// Typed view facts of one resolved binding: (format, declared comp, storage image).
fn typed_view(resource: &Resource) -> Option<(vk::Format, Comp, bool)> {
    match *resource {
        Resource::Image { format, comp, storage, .. } => Some((format, comp, storage)),
        Resource::Texel { format, comp, .. } => Some((format, comp, false)),
        _ => None,
    }
    .filter(|(format, ..)| *format != vk::Format::UNDEFINED && !aspect_dependent(*format))
}

/// Component signature of one cascade dispatch from its resolved native views:
/// every non-Float view by resource path (compute stage), with the typed
/// storage format of a static integer storage image. Views of one path must
/// share a numeric class; a disagreement is a named refusal.
fn dispatch_signature(bindings: &[Binding]) -> Result<binder::CompSignature> {
    let stage = vk::ShaderStageFlags::COMPUTE.as_raw();
    let mut hints: std::collections::BTreeMap<String, (Comp, Option<vk::Format>)> =
        Default::default();
    let mut conflicts = Vec::new();
    for b in bindings {
        let Some((format, _, storage)) = typed_view(&b.resource) else {
            continue;
        };
        let comp = binder::format_component(format);
        let typed = (storage && !b.source.dynamic && binder::storage_image_format(format).is_some())
            .then_some(format);
        let key = b.source.key();
        match hints.get_mut(&key) {
            // One declaration per path: the numeric class must agree.
            Some((previous, _)) if *previous != comp => conflicts.push(format!(
                "{key}: bound views disagree ({previous:?} and {comp:?} {format:?})"
            )),
            // A typed storage format is kept only while every view of the path is
            // that same typed storage view (a sampled view keeps its own contract).
            Some((_, kept)) => {
                if *kept != typed {
                    *kept = None;
                }
            }
            None => {
                hints.insert(key, (comp, typed));
            }
        }
    }
    ensure!(conflicts.is_empty(), "{}", conflicts.join("; "));
    Ok(binder::CompSignature(
        hints
            .into_iter()
            .filter(|(_, (comp, _))| *comp != Comp::Float)
            .map(|(path, (comp, storage))| binder::CompHint { stage, path, comp, storage })
            .collect(),
    ))
}

/// Owner hints with the bound types winning: a path bound to a Float view
/// drops any hard-coded integer hint; the signature adds every integer view.
/// Hard-coded hints survive only for paths without a typed view.
fn signature_hints(
    base: &sv_shader::reflect::ReflectOptions,
    bindings: &[Binding],
    comps: &binder::CompSignature,
) -> sv_shader::reflect::ReflectOptions {
    let mut hints = base.clone();
    for b in bindings {
        if let Some((format, ..)) = typed_view(&b.resource)
            && binder::format_component(format) == Comp::Float
        {
            hints.comp_hints.remove(&b.source.key());
        }
    }
    comps.apply(&mut hints, vk::ShaderStageFlags::COMPUTE);
    hints
}

fn with_comp(kind: &DescKind, value: Comp) -> DescKind {
    let mut kind = kind.clone();
    if let DescKind::SampledImage { comp, .. }
    | DescKind::StorageImage { comp, .. }
    | DescKind::TexelBuffer { comp, .. } = &mut kind
    {
        *comp = value;
    }
    kind
}

/// The packet was resolved against `base`; adopt the component declarations
/// of `variant` (the same stage lowered for the bound signature). Any other
/// interface difference is a named refusal, so the resolved bindings stay valid.
fn adopt_components(base: &Lowered, variant: &Lowered, bindings: &mut [Binding]) -> Result<()> {
    ensure!(
        base.push == variant.push
            && base.workgroup == variant.workgroup
            && base.descriptors.len() == variant.descriptors.len(),
        "component variant changed the stage interface"
    );
    for (bd, vd) in base.descriptors.iter().zip(&variant.descriptors) {
        ensure!(
            bd.set == vd.set
                && bd.binding == vd.binding
                && bd.source == vd.source
                && bd.writable == vd.writable
                && bd.detail == vd.detail
                && with_comp(&bd.kind, Comp::Float) == with_comp(&vd.kind, Comp::Float),
            "component variant changed descriptor {} ({:?} -> {:?})",
            bd.binding,
            bd.kind,
            vd.kind
        );
    }
    for b in bindings.iter_mut() {
        let Some(declared) = variant
            .descriptors
            .iter()
            .find(|d| d.binding == b.binding && d.source == b.source)
            .and_then(|d| binder::declared_component(&d.kind))
        else {
            continue;
        };
        if let Resource::Image { comp, .. } | Resource::Texel { comp, .. } = &mut b.resource {
            *comp = declared;
        }
    }
    Ok(())
}

/// Shared component-type refusal for the resolved dispatch: every typed view's
/// numeric class must equal its declaration. All mismatches are reported together.
fn component_refusals(bindings: &[Binding]) -> Vec<String> {
    let mut refused = Vec::new();
    for b in bindings {
        let Some((format, declared, _)) = typed_view(&b.resource) else {
            continue;
        };
        let bound = binder::format_component(format);
        if bound != declared {
            let line = format!(
                "component type refusal: binding {} {} declares {declared:?}, bound view {format:?} is {bound:?}",
                b.binding,
                b.source.key()
            );
            if !refused.contains(&line) {
                refused.push(line);
            }
        }
    }
    refused
}

fn validate_feedback_slice(
    path: &ResourcePath,
    buffer: &crate::startup_reader_draws::BufferSlice,
    view: vk::BufferView,
) -> Result<()> {
    ensure!(
        *path == ResourcePath::user(2, 0x10)
            && view != vk::BufferView::null()
            && buffer.buffer != vk::Buffer::null()
            && buffer.range == 4
            && buffer.offset.checked_add(buffer.range).is_some(),
        "CS130 feedback requires USER[2]+0x10 and a four-byte texel view"
    );
    Ok(())
}

fn validate_feedback(program: ShadowProgram, packet: &BindingPacket) -> Result<()> {
    let mut feedback = packet.uses.iter().filter(|u| matches!(u, InputUse::Feedback { .. }));
    if program != ShadowProgram::Classifier(ClassifierKernel::SetDirectionalVisible) {
        ensure!(feedback.next().is_none(), "{program:?} cannot write CS130 feedback");
        return Ok(());
    }
    let usage = feedback.next().context("missing CS130 feedback output")?;
    ensure!(
        scene_input_admitted(program, usage)
            && packet.uses.iter().filter(|u| u.path() == usage.path()).count() == 1
            && packet.bindings.iter().filter(|b| &b.source == usage.path()).count() == 1
            && feedback.next().is_none(),
        "CS130 requires exactly one feedback output at USER[2]+0x10"
    );
    Ok(())
}

fn validate_packet(packet: &BindingPacket, writes: &StorageWrites) -> Result<()> {
    for binding in &packet.bindings {
        if matches!(binding.resource, Resource::Sampler(_)) {
            continue;
        }
        let mut why = Vec::new();
        let matched = packet.uses.iter().filter(|u| u.path() == &binding.source).any(|u| {
            validate_one(binding, u, writes)
                .map_err(|e| why.push(format!("{e:#}")))
                .is_ok()
        });
        ensure!(
            matched,
            "shadow binding {:?} has no matching retained range/publication {why:?}",
            binding.source
        );
    }
    for usage in &packet.uses {
        ensure!(
            packet
                .bindings
                .iter()
                .any(|b| usage.path() == &b.source && validate_one(b, usage, writes).is_ok()),
            "shadow dependency {:?} is not an actually bound resource",
            usage.path()
        );
    }
    Ok(())
}
fn validate_one(binding: &Binding, usage: &InputUse, writes: &StorageWrites) -> Result<()> {
    match (usage, binding.resource) {
        (InputUse::EmptyClassifierBuffer { path }, Resource::NullClassifierBuffer) => {
            ensure!(
                binding.source == *path && empty_classifier_buffer(path)
                    && !writes.write_only.contains(path) && !writes.preserving.contains(path),
                "CS124 null buffer requires read-only USER[4]+0x20 or +0x30"
            );
        }
        (InputUse::EmptyClassifierSample { path }, Resource::NullClassifierSample) => {
            ensure!(
                binding.source == *path && empty_classifier_kernel(path, false).is_some()
                    && !writes.write_only.contains(path) && !writes.preserving.contains(path),
                "null classifier sample requires a verified read-only path"
            );
        }
        (InputUse::EmptyClassifierStorage { path }, Resource::NullClassifierStorage) => {
            // Write-only and channel-preserving stores both discard into a
            // null view. CS124 does not supply a StorageWrites analysis.
            ensure!(
                binding.source == *path && empty_classifier_kernel(path, true).is_some(),
                "null classifier storage requires a verified discard path"
            );
        }
        (InputUse::EmptyClassifierAux { path }, Resource::NullClassifierAux) => {
            ensure!(
                *path == ResourcePath::user(2, 0x110)
                    && binding.source == *path
                    && !writes.write_only.contains(path)
                    && !writes.preserving.contains(path),
                "CS123 null D122 requires read-only USER[2]+0x110"
            );
        }
        (
            InputUse::Buffer {
                span,
                buffer,
                lease,
                ..
            },
            Resource::Buffer(info),
        ) => {
            ensure!(
                *buffer == info.buffer
                    && span.allocation == buffer.as_raw()
                    && span.offset == info.offset
                    && span.bytes == info.range
                    && Arc::ptr_eq(lease, &binding.lease),
                "shadow buffer binding/range/lease mismatch"
            );
            span.validate(1, 1, false)?;
        }
        // Texel resources are joined against the native owner's view below;
        // a VkBufferView cannot be decoded into its buffer after creation.
        (
            InputUse::Buffer {
                span,
                lease,
                texel_view,
                buffer,
                ..
            },
            Resource::Texel { view, .. },
        ) => {
            span.validate(1, 1, false)?;
            ensure!(
                Arc::ptr_eq(lease, &binding.lease)
                    && *texel_view == Some(view)
                    && span.allocation == buffer.as_raw(),
                "shadow texel view/backing/range lease mismatch"
            );
        }
        (
            InputUse::Image {
                path,
                image,
                dependency,
                storage,
                write,
            },
            Resource::Image {
                info,
                format,
                storage: actual,
                ..
            },
        ) => {
            image.validate()?;
            ensure!(
                image.view == info.image_view
                    && image.format == format
                    && storage == &actual
                    && Arc::ptr_eq(&image.lease, &binding.lease),
                "shadow image binding/owner mismatch"
            );
            let expected = if *storage {
                vk::ImageUsageFlags::STORAGE
            } else {
                vk::ImageUsageFlags::SAMPLED
            };
            ensure!(
                image.usage.contains(expected),
                "shadow image view lacks effective usage"
            );
            ensure!(
                dependency.is_some()
                    || overwrites_without_producer(path, *storage, *write, &writes.write_only)
                    || preserves_previous_contents(path, *storage, *write, writes),
                "shadow image input/output has no real initialization/producer dependency"
            );
        }
        (
            InputUse::Tracked { image, storage, .. },
            Resource::Image {
                info,
                format,
                storage: actual,
                ..
            },
        ) => {
            image.validate()?;
            ensure!(
                image.view == info.image_view
                    && image.format == format
                    && storage == &actual
                    && Arc::ptr_eq(&image.lease, &binding.lease),
                "tracked shadow image binding/owner mismatch"
            );
            let expected = if *storage {
                vk::ImageUsageFlags::STORAGE
            } else {
                vk::ImageUsageFlags::SAMPLED
            };
            ensure!(
                image.usage.contains(expected),
                "tracked shadow image view lacks effective usage"
            );
        }
        (
            InputUse::SceneImage {
                image,
                storage,
                write,
                hash,
                path,
            },
            Resource::Image {
                info,
                format,
                storage: actual,
                comp,
                dim,
                arrayed,
                multisampled,
                mip_count,
            },
        ) => {
            image.validate()?;
            if *hash == 0xAAB0_CCB1 {
                ensure!(
                    *path == ResourcePath::user(2, 0x1c0) && binding.source == *path
                        && !*storage && !*write && !actual
                        && !writes.write_only.contains(path) && !writes.preserving.contains(path)
                        && info.image_layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                        && format == vk::Format::D32_SFLOAT_S8_UINT && comp == Comp::Uint
                        && dim == sv_shader::ImageDim::D2 && !arrayed && !multisampled
                        && image.range.aspect_mask == vk::ImageAspectFlags::STENCIL
                        && image.range.layer_count == 1 && image.range.level_count == mip_count,
                    "AAB0CCB1 requires the read-only USER[2]+0x1c0 Uint 2D stencil sample"
                );
            }
            ensure!(
                image.view == info.image_view
                    && image.format == format
                    && storage == &actual
                    && (*storage || !*write)
                    && Arc::ptr_eq(&image.lease, &binding.lease),
                "scene image {hash:08x} binding/owner mismatch"
            );
            let expected = if *storage {
                vk::ImageUsageFlags::STORAGE
            } else {
                vk::ImageUsageFlags::SAMPLED
            };
            ensure!(
                image.usage.contains(expected),
                "scene image {hash:08x} view lacks effective usage"
            );
        }
        (
            InputUse::Feedback { path, buffer, view, .. },
            Resource::Texel {
                view: bound,
                format: vk::Format::R32_SFLOAT,
                comp: Comp::Float,
                components: 1,
                storage: true,
            },
        ) => {
            validate_feedback_slice(path, buffer, *view)?;
            ensure!(
                *view == bound && Arc::ptr_eq(&buffer.lease, &binding.lease),
                "CS130 feedback storage texel view/lease mismatch"
            );
        }
        (InputUse::Eye { buffer, view, .. }, Resource::Texel {
            view: bound, format: vk::Format::R32_UINT, comp: Comp::Uint, components: 1, storage: false,
        }) => ensure!(*view == bound && Arc::ptr_eq(&buffer.lease, &binding.lease),
            "eye flag texel view/lease mismatch"),
        (InputUse::SceneBuffer { buffer, hash, .. }, Resource::Buffer(info)) => {
            ensure!(
                buffer.buffer == info.buffer
                    && buffer.offset == info.offset
                    && buffer.range == info.range
                    && buffer.range != 0
                    && Arc::ptr_eq(&buffer.lease, &binding.lease),
                "scene buffer {hash:08x} binding/range/lease mismatch"
            );
        }
        (
            InputUse::StreamedSample { sample, .. },
            Resource::Image {
                info, format, storage: false, dim: sv_shader::ImageDim::D2,
                arrayed: false, multisampled: false, mip_count, ..
            },
        ) => {
            let super::record::Access::Image {
                binding: startup_reader_chokes::NativeBinding::Image {
                    view, format: f, range, lease, ..
                }, ..
            } = sample.access() else {
                bail!("invalid streamed light sample")
            };
            ensure!(*view == info.image_view && *f == format && range.level_count == mip_count
                && info.image_layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                && Arc::ptr_eq(lease, &binding.lease),
                "CS124 streamed view, mip suffix or lease mismatch");
        }
        (
            InputUse::MountedSample { sample, .. },
            Resource::Image {
                info,
                format,
                storage: false,
                ..
            },
        ) => {
            validate_mounted_access(&sample.access)?;
            let super::record::Access::Image {
                binding:
                    startup_reader_chokes::NativeBinding::Image {
                        view,
                        format: f,
                        lease,
                        ..
                    },
                ..
            } = &sample.access
            else {
                bail!("invalid mounted sample")
            };
            ensure!(
                *view == info.image_view
                    && *f == format
                    && info.image_layout == vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                    && Arc::ptr_eq(lease, &binding.lease),
                "mounted texture binding is not its immutable upload lease/view/layout"
            );
        }
        (InputUse::Ring { slice, .. }, Resource::Buffer(info)) => {
            ensure!(
                info.buffer == slice.buffer
                    && info.offset == slice.offset
                    && info.range == slice.range
                    && Arc::ptr_eq(&slice.lease, &binding.lease),
                "shadow ring bytes do not match bound publication"
            );
        }
        (
            InputUse::RingTexel { texel, .. },
            Resource::Texel {
                view,
                format,
                storage: false,
                ..
            },
        ) => {
            ensure!(
                view == texel.view && format == texel.format && {
                    let expected: Lease = texel.clone();
                    Arc::ptr_eq(&expected, &binding.lease)
                },
                "ring texel binding is not this exact typed view publication"
            );
        }
        (InputUse::Planes { upload, .. }, resource) => {
            let matches = match resource {
                Resource::NullPlaneBuffer | Resource::NullPlaneTexel => upload.slice.is_none(),
                Resource::Buffer(info) => upload.slice.as_ref().is_some_and(|slice|
                    info.buffer == slice.buffer && info.offset == slice.offset && info.range == slice.range
                ),
                Resource::Texel {
                    view,
                    comp: Comp::Float,
                    components: 4,
                    storage: false,
                    ..
                } => upload.slice.is_some() && view == upload.view,
                _ => false,
            };
            ensure!(
                matches && {
                    let expected: Lease = upload.clone();
                    Arc::ptr_eq(&expected, &binding.lease)
                },
                "PPPC binding is not this exact plane upload"
            );
        }
        _ => bail!("shadow binding/use kind or array contract is unsupported"),
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn reveal_stencil_rejects_depth_float_and_write_access() -> Result<()> {
    let path = ResourcePath::user(2, 0x1c0);
    let image = ImageInput {
        engine_backing: 1,
        publication: NonZeroU64::new(1).unwrap(),
        image: vk::Image::from_raw(2),
        view: vk::ImageView::from_raw(3),
        format: vk::Format::D32_SFLOAT_S8_UINT,
        usage: vk::ImageUsageFlags::SAMPLED,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::STENCIL).level_count(1).layer_count(1),
        total_mips: 1,
        total_layers: 1,
        backing_extent: [64, 64],
        lease: Arc::new(()),
    };
    let binding = |comp| Binding {
        source: path.clone(),
        binding: 7,
        resource: Resource::Image {
            info: vk::DescriptorImageInfo::default().image_view(image.view)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
            format: image.format,
            comp,
            dim: sv_shader::ImageDim::D2,
            arrayed: false,
            multisampled: false,
            storage: false,
            mip_count: 1,
        },
        lease: image.lease.clone(),
    };
    let usage = |aspect, write| {
        let mut sample = image.clone();
        sample.range.aspect_mask = aspect;
        InputUse::SceneImage {
            path: path.clone(), image: sample, hash: 0xAAB0_CCB1, storage: false, write,
        }
    };
    let stencil = vk::ImageAspectFlags::STENCIL;
    let read = usage(stencil, false);
    let writes = StorageWrites::default();
    for slot in 0..18 {
        assert!(scene_input_admitted(ShadowProgram::Reveal(RevealSlot::new(slot).unwrap()), &read));
    }
    assert!(!scene_input_admitted(ShadowProgram::Classifier(ClassifierKernel::BalanceCost), &read));
    validate_one(&binding(Comp::Uint), &read, &writes)?;
    assert!(validate_one(&binding(Comp::Float), &read, &writes).is_err());
    assert!(validate_one(&binding(Comp::Uint), &usage(stencil, true), &writes).is_err());
    for aspect in [vk::ImageAspectFlags::DEPTH, vk::ImageAspectFlags::DEPTH | stencil] {
        assert!(validate_one(&binding(Comp::Uint), &usage(aspect, false), &writes).is_err());
    }
    Ok(())
}

#[cfg(test)]
mod empty_classifier_aux_tests {
    use super::*;

    const CLASSIFY: ShadowProgram = ShadowProgram::Classifier(ClassifierKernel::ClassifyTiles);

    fn packet(path: ResourcePath) -> BindingPacket {
        BindingPacket {
            bindings: vec![Binding {
                source: path.clone(),
                binding: 7,
                resource: Resource::NullClassifierAux,
                lease: Arc::new(()),
            }],
            uses: vec![InputUse::EmptyClassifierAux { path }],
            push: Vec::new(),
        }
    }

    #[test]
    fn null_sample_has_no_typed_view_or_signature_and_is_scoped_to_cs123() -> Result<()> {
        let mut p = packet(ResourcePath::user(2, 0x110));
        validate_scene_inputs(CLASSIFY, &p)?;
        validate_packet(&p, &StorageWrites::default())?;
        assert!(typed_view(&p.bindings[0].resource).is_none());
        assert!(dispatch_signature(&p.bindings)?.0.is_empty());
        assert!(component_refusals(&p.bindings).is_empty());
        for program in [
            ShadowProgram::Classifier(ClassifierKernel::BalanceCost),
            ShadowProgram::Classifier(ClassifierKernel::UnifiedClearRaster),
            ShadowProgram::Processing(131),
        ] {
            assert!(validate_scene_inputs(program, &p).is_err());
        }
        p.uses.push(InputUse::EmptyClassifierAux { path: ResourcePath::user(2, 0x110) });
        assert!(validate_scene_inputs(CLASSIFY, &p).is_err());
        Ok(())
    }

    #[test]
    fn null_aux_rejects_other_slots_writes_and_other_null_resources() {
        let writes = StorageWrites::default();
        let mut dynamic = ResourcePath::user(2, 0x110);
        dynamic.dynamic = true;
        for path in [ResourcePath::user(0, 0x110), ResourcePath::user(2, 0x10), dynamic] {
            let p = packet(path);
            assert!(validate_scene_inputs(CLASSIFY, &p).is_err());
            assert!(validate_packet(&p, &writes).is_err());
        }
        let path = ResourcePath::user(2, 0x110);
        let mut p = packet(path.clone());
        let mut output = StorageWrites::default();
        output.write_only.push(path.clone());
        assert!(validate_packet(&p, &output).is_err());
        for other in [Resource::NullPlaneBuffer, Resource::NullPlaneTexel, Resource::NullSampledSlot] {
            p.bindings[0].resource = other;
            assert!(validate_packet(&p, &writes).is_err());
        }
        p.bindings[0].resource = Resource::NullClassifierAux;
        p.uses[0] = InputUse::Planes { path, upload: QuadUpload::cleared() };
        assert!(validate_packet(&p, &writes).is_err());
    }
}

#[cfg(test)]
mod empty_classifier_view_tests {
    use super::*;
    use ClassifierKernel::{BalanceCost, ClassifyTiles};

    fn packet(path: ResourcePath, storage: bool) -> BindingPacket {
        let binding = Binding {
            source: path.clone(),
            binding: 3,
            resource: if storage { Resource::NullClassifierStorage } else { Resource::NullClassifierSample },
            lease: Arc::new(()),
        };
        let usage = if storage {
            InputUse::EmptyClassifierStorage { path }
        } else {
            InputUse::EmptyClassifierSample { path }
        };
        BindingPacket { bindings: vec![binding], uses: vec![usage], push: vec![] }
    }

    #[test]
    fn null_buffers_only_admit_the_two_direct_balance_reads() -> Result<()> {
        let balance = ShadowProgram::Classifier(BalanceCost);
        let writes = StorageWrites::default();
        let buffer = |path: ResourcePath| BindingPacket {
            bindings: vec![Binding {
                source: path.clone(),
                binding: 3,
                resource: Resource::NullClassifierBuffer,
                lease: Arc::new(()),
            }],
            uses: vec![InputUse::EmptyClassifierBuffer { path }],
            push: vec![],
        };
        for byte in [0x20, 0x30] {
            let path = ResourcePath::user(4, byte);
            let mut p = buffer(path.clone());
            validate_scene_inputs(balance, &p)?;
            validate_packet(&p, &writes)?;
            assert!(dispatch_signature(&p.bindings)?.0.is_empty());
            assert!(validate_scene_inputs(ShadowProgram::Classifier(ClassifyTiles), &p).is_err());
            let output = StorageWrites { write_only: vec![path.clone()], ..Default::default() };
            assert!(validate_packet(&p, &output).is_err());
            p.uses.extend(buffer(path.clone()).uses);
            assert!(validate_scene_inputs(balance, &p).is_err());
            p.uses.pop();
            for other in [Resource::NullPlaneBuffer, Resource::NullClassifierStorage, Resource::NullClassifierSample] {
                p.bindings[0].resource = other;
                assert!(validate_packet(&p, &writes).is_err());
            }
            let mut dynamic = path.clone();
            dynamic.dynamic = true;
            let mut indirect = path;
            indirect.chain.push((0, false));
            for invalid in [dynamic, indirect, ResourcePath::user(2, byte), ResourcePath::user(4, byte + 8)] {
                let wrong = buffer(invalid);
                assert!(validate_scene_inputs(balance, &wrong).is_err());
                assert!(validate_packet(&wrong, &writes).is_err());
            }
        }
        Ok(())
    }

    #[test]
    fn null_views_are_stage_specific_and_do_not_create_typed_views() -> Result<()> {
        for (kernel, user, byte, storage) in [
            (ClassifyTiles, 2, 0x70, false),
            (ClassifyTiles, 2, 0xf0, true),
            (BalanceCost, 4, 0xb0, false),
            (BalanceCost, 4, 0x130, false),
            (BalanceCost, 4, 0x220, true),
        ] {
            let program = ShadowProgram::Classifier(kernel);
            let path = ResourcePath::user(user, byte);
            let mut p = packet(path.clone(), storage);
            validate_scene_inputs(program, &p)?;
            validate_packet(&p, &StorageWrites::default())?;
            assert!(dispatch_signature(&p.bindings)?.0.is_empty());
            assert!(component_refusals(&p.bindings).is_empty());
            let other = if kernel == ClassifyTiles { BalanceCost } else { ClassifyTiles };
            assert!(validate_scene_inputs(ShadowProgram::Classifier(other), &p).is_err());
            for writes in [
                StorageWrites { write_only: vec![path.clone()], ..Default::default() },
                StorageWrites { preserving: vec![path.clone()], ..Default::default() },
            ] {
                assert_eq!(validate_packet(&p, &writes).is_ok(), storage);
            }
            p.bindings.extend(packet(path.clone(), storage).bindings);
            assert!(validate_scene_inputs(program, &p).is_err());
            p.bindings.pop();
            p.uses.extend(packet(path, storage).uses);
            assert!(validate_scene_inputs(program, &p).is_err());
        }
        Ok(())
    }

    #[test]
    fn null_samples_and_discard_outputs_cannot_substitute_for_other_slots() {
        let writes = StorageWrites::default();
        let program = ShadowProgram::Classifier(ClassifyTiles);
        for (byte, storage) in [(0x70, false), (0xf0, true)] {
            let path = ResourcePath::user(2, byte);
            let mut p = packet(path.clone(), storage);
            p.bindings = packet(path.clone(), !storage).bindings;
            assert!(validate_packet(&p, &writes).is_err());
            p.bindings[0].resource = Resource::NullClassifierAux;
            assert!(validate_packet(&p, &writes).is_err());
            let mut dynamic = path.clone();
            dynamic.dynamic = true;
            let mut indirect = path.clone();
            indirect.chain.push((0, false));
            for bad in [dynamic, indirect, ResourcePath::user(2, 0x110), ResourcePath::user(0, byte)] {
                let p = packet(bad, storage);
                assert!(validate_scene_inputs(program, &p).is_err());
                assert!(validate_packet(&p, &writes).is_err());
            }
        }
    }
}

/// One-shot ownership of a native content generation. Failed recordings stay
/// poisoned; neither an old receipt nor an Arc clone can authorize a rewrite.
#[derive(Default)]
struct RecordingAdmission(AtomicU8);
impl RecordingAdmission {
    fn claim(&self, from: u8, to: u8) -> Result<()> {
        ensure!(
            self.0
                .compare_exchange(from, to, Ordering::AcqRel, Ordering::Acquire)
                .is_ok(),
            "classifier allocation already recorded/in-flight or producer order invalid"
        );
        Ok(())
    }
    fn publish(&self, state: u8) {
        self.0.store(state, Ordering::Release);
    }
}

/// The selected unified clear belongs to range70, not an invented adjacent
/// prefix to the later123/124 work. Simple-clear120 never initializes args.
pub struct PreparedInitialization {
    frame: super::interface::FrameIdentity,
    kernel: ClassifierKernel,
    owner: Arc<ClassifierOwner>,
    pass: PreparedCompute,
    outputs: Vec<(InitializationOutput, OutputPublication)>,
}
/// One storage image 0643AC90 hands the clear for writing (aux record views,
/// BE85BF0), joined to its reflected descriptor by engine semantic `hash`.
#[derive(Clone)]
pub struct InitializationOutput {
    pub hash: u32,
    pub path: ResourcePath,
    pub image: ImageInput,
}
/// A storage image the recorded clear wrote: the publication CS123/CS124 and
/// the reveal consume, with the receipt of this exact command segment.
#[derive(Clone)]
pub struct InitializedImage {
    pub hash: u32,
    pub path: ResourcePath,
    pub image: ImageInput,
    pub written: Arc<WrittenDependency>,
}
pub struct ArgumentsInitialized {
    frame: super::interface::FrameIdentity,
    kernel: ClassifierKernel,
    owner: Arc<ClassifierOwner>,
    dependency: WrittenDependency,
    written: Vec<InitializedImage>,
}
impl ArgumentsInitialized {
    /// Storage images written by the clear, in reflected descriptor order.
    pub fn written(&self) -> &[InitializedImage] {
        &self.written
    }
    pub(crate) fn owner(&self) -> &Arc<ClassifierOwner> {
        &self.owner
    }
    pub(crate) fn try_retire(
        &mut self,
        owner: &mut sv_frame::startup_frame_commands::FrameCommands,
    ) -> Result<()> {
        self.dependency.mark_retired(owner)
    }
    pub fn prove_retired(
        mut self,
        owner: &mut sv_frame::startup_frame_commands::FrameCommands,
    ) -> Result<Self> {
        self.dependency = self.dependency.prove_retired(owner)?;
        Ok(self)
    }
}
impl PreparedInitialization {
    pub(crate) fn owner(&self) -> &Arc<ClassifierOwner> {
        &self.owner
    }
    /// `outputs` are every storage image the selected stage writes besides the
    /// owned buffers; each must be the exact bound view, and no reflected
    /// written image may be left without its publication.
    pub fn prepare(
        frame: super::interface::FrameIdentity,
        owner: Arc<ClassifierOwner>,
        pass: PreparedCompute,
        outputs: Vec<InitializationOutput>,
    ) -> Result<Self> {
        pass.preflight_frame(frame)?;
        let ShadowProgram::Classifier(
            k @ (ClassifierKernel::UnifiedClearRaster | ClassifierKernel::UnifiedClearRay),
        ) = pass.program
        else {
            bail!(
                "selected clear does not initialize args: CS120/labels cannot stand in for CS121/122"
            )
        };
        ensure!(
            pass.groups == classifier_groups(owner.layout, k),
            "unified-clear grid differs from source"
        );
        for (path, field) in classifier_bindings(k) {
            require_owned_binding(&pass, path, owner.field(field)?)?;
        }
        for o in &outputs {
            o.image.validate()?;
            ensure!(
                pass.writable_paths.contains(&o.path)
                    && pass.uses.iter().any(|u| written_image(u).is_some_and(|(p, i)| {
                        p == &o.path
                            && i.engine_backing == o.image.engine_backing
                            && i.publication == o.image.publication
                            && i.image == o.image.image
                            && i.view == o.image.view
                            && same_range(i.range, o.image.range)
                            && Arc::ptr_eq(&i.lease, &o.image.lease)
                    })),
                "initialization output {:08x} {:?} is not the bound written view",
                o.hash,
                o.path
            );
        }
        for u in &pass.uses {
            if let Some((path, _)) = written_image(u) {
                ensure!(
                    outputs.iter().filter(|o| &o.path == path).count() == 1,
                    "written initialization image {path:?} has no single publication"
                );
            }
        }
        let outputs = outputs
            .into_iter()
            .map(|o| {
                let p = next_output_publication(o.image.publication)?;
                Ok((o, p))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            frame,
            kernel: k,
            owner,
            pass,
            outputs,
        })
    }
    /// # Safety
    /// Active outside-scope recording on the owner's *same queue family*; all
    /// external publications acquired from actual producers. No partial retry.
    pub unsafe fn record(
        self,
        rec: &mut Recording<'_>,
        image_base: usize,
        queue_family: u32,
    ) -> Result<ArgumentsInitialized> {
        require_recording(rec)?;
        ensure!(
            queue_family == self.owner.queue_family,
            "classifier queue ownership mismatch"
        );
        self.pass.bound.validate_recording(rec, false)?;
        self.pass.bound.validate_grid(self.pass.groups)?;
        preflight_dependencies(
            rec,
            image_base,
            &self.pass.uses,
            &self.pass.storage_writes,
            Some(&self.owner),
            queue_family,
        )?;
        (rec.retain)(self.owner.clone())?;
        retain_inputs(rec, &self.pass)?;
        self.owner.recording.claim(0, 1)?;
        transition_inputs(rec, image_base, &self.pass.uses, &self.pass.storage_writes)?;
        unsafe { self.pass.bound.dispatch(rec, self.pass.groups) }?;
        self.owner.recording.publish(2);
        let dependency = unsafe {
            WrittenDependency::after_write(
                rec,
                self.owner.publication,
                queue_family,
                WrittenResource::Buffer(self.owner.arguments.handle().as_raw()),
            )
        }?;
        let mut written = Vec::with_capacity(self.outputs.len());
        for (o, publication) in self.outputs {
            let mut image = o.image;
            image.publication = publication.value();
            // SAFETY: the dispatch above wrote this exact bound view on this
            // segment; its lease is retained by retain_inputs.
            let receipt = unsafe {
                WrittenDependency::after_write(
                    rec,
                    image.publication,
                    queue_family,
                    image.written_resource(),
                )
            }?;
            written.push(InitializedImage {
                hash: o.hash,
                path: o.path,
                image,
                written: Arc::new(receipt),
            });
        }
        Ok(ArgumentsInitialized {
            frame: self.frame,
            kernel: self.kernel,
            owner: self.owner,
            dependency,
            written,
        })
    }
}

/// A storage image use the dispatch writes (fresh write-only overwrite or a
/// kept-contents scene view).
fn written_image(u: &InputUse) -> Option<(&ResourcePath, &ImageInput)> {
    match u {
        InputUse::Image {
            path,
            image,
            storage: true,
            write: true,
            ..
        }
        | InputUse::SceneImage {
            path,
            image,
            storage: true,
            write: true,
            ..
        } => Some((path, image)),
        _ => None,
    }
}

/// 0643B3A0 then0643BEE0:123 and124 are sequential, not alternatives.
#[derive(Clone, Copy, Debug)]
pub struct ClassificationSelection {
    pub ray_counts: bool,
    pub directional_visible: bool,
}
pub fn classification_sequence(s: ClassificationSelection) -> Vec<ClassifierKernel> {
    use ClassifierKernel::*;
    let mut result = vec![
        ClassifyTiles,
        BalanceCost,
        if s.ray_counts {
            ReduceRay
        } else {
            ReduceRaster
        },
        CopyCounts,
        if s.ray_counts {
            WriteRayList
        } else {
            WriteRasterList
        },
    ];
    if s.directional_visible {
        result.push(SetDirectionalVisible);
    }
    result
}
pub struct PreparedClassification {
    selection: ClassificationSelection,
    frame: super::interface::FrameIdentity,
    owner: Arc<ClassifierOwner>,
    passes: Vec<PreparedCompute>,
    quads: Arc<QuadUpload>,
}
impl PreparedClassification {
    pub fn prepare(
        owner: Arc<ClassifierOwner>,
        passes: Vec<PreparedCompute>,
        source: ClassificationSelection,
        quads: Arc<QuadUpload>,
    ) -> Result<Self> {
        let expected = classification_sequence(source);
        ensure!(
            passes
                .iter()
                .map(|p| p.program)
                .eq(expected.iter().copied().map(ShadowProgram::Classifier)),
            "classification omitted/reordered CS123→CS124→matching reduce→127→matching list→source-selected130"
        );
        let frame = passes[1]
            .frame
            .context("CS124 classification has no source frame identity")?;
        // Preflight assumes a capability will be supplied at record time. This
        // does NOT produce an initialization token or perform a fake clear.
        let mut writes = ArgumentWrites::default();
        writes.emitted(source.clear_kernel())?;
        for pass in &passes {
            let ShadowProgram::Classifier(kernel) = pass.program else {
                unreachable!("checked sequence")
            };
            writes.emitted(kernel)?;
            ensure!(
                pass.groups == classifier_groups(owner.layout, kernel),
                "shadow classifier grid differs from source operation"
            );
            for (path, field) in classifier_bindings(kernel) {
                require_owned_binding(pass, path, owner.field(field)?)?;
            }
        }
        writes.reveal()?;
        let first = &passes[0];
        ensure!(first.uses.iter().any(|u|matches!(u,InputUse::Planes{path,upload} if path==&ResourcePath::user(2,0x10)&&Arc::ptr_eq(upload,&quads))),
            "CS123 must classify the exact PPPC plane payload, not a separate generation");
        let path = ResourcePath {
            user_sgpr: 2,
            chain: vec![(0x140, false)],
            byte: 0,
            dynamic: false,
        };
        let constants = first
            .uses
            .iter()
            .find(|u| u.path() == &path)
            .context("CS123 80-byte numeric constants missing")?;
        let InputUse::Ring { slice, .. } = constants else {
            bail!("CS123 constants must be actual numeric ring publication")
        };
        // SAFETY: immutable retained ring publication, not submitted yet.
        ensure!(
            unsafe { slice.bytes() }.get(0x4c..0x50) == Some(quads.count.to_le_bytes().as_slice()),
            "classifier/PPPC quad-count mismatch"
        );
        for pass in &passes {
            pass.preflight_frame(frame)?;
        }
        Ok(Self {
            selection: source,
            frame,
            owner,
            passes,
            quads,
        })
    }
    pub(crate) fn join_cpu(&self, cpu: &super::integration_cpu::CpuPayload) -> Result<()> {
        ensure!(
            self.frame == cpu.batch.frame,
            "classification and CPU frame differ"
        );
        let balance = &self.passes[1];
        super::integration_cpu::require_buffer(
            &balance.bindings,
            &ResourcePath::user(2, 0xb0),
            cpu.uploads
                .numeric
                .as_ref()
                .context("selected CS124 requires real existing/nonempty numerical publication")?,
        )?;
        let classifier = cpu
            .classifier
            .as_ref()
            .context("CPU payload did not prepare mandatory CS124")?;
        ensure!(
            classifier.frame == self.frame
                && balance
                    .balance
                    .as_ref()
                    .is_some_and(|(_, token)| Arc::ptr_eq(token, &classifier.identity)),
            "classifier sidecar is not this CPU resource/remap publication"
        );
        Ok(())
    }
    pub(crate) fn frame(&self) -> super::interface::FrameIdentity {
        self.frame
    }
    pub(crate) fn numeric_selection(&self) -> &super::interface::SelectedPass {
        &self.passes[1]
            .balance
            .as_ref()
            .expect("prepare_balance checked")
            .0
    }
    pub(crate) fn owner(&self) -> &Arc<ClassifierOwner> {
        &self.owner
    }

    /// # Safety
    /// Same queue family, active outside-scope recording. A real clear receipt
    /// from range70 is consumed; failed suffixes are not completed or retried.
    pub unsafe fn record(
        self,
        rec: &mut Recording<'_>,
        image_base: usize,
        queue_family: u32,
        initialized: ArgumentsInitialized,
    ) -> Result<ArgumentsProduced> {
        require_recording(rec)?;
        ensure!(
            queue_family == self.owner.queue_family,
            "classifier queue ownership mismatch"
        );
        self.preflight_initialized(&initialized)?;
        initialized.dependency.require(
            rec,
            self.owner.publication.get(),
            queue_family,
            WrittenResource::Buffer(self.owner.arguments.handle().as_raw()),
        )?;
        // All classifier passes see the same pre-dispatch scene. Check each
        // view now, sharing one tracker snapshot per image across the passes.
        preflight_classifier_scenes(
            self.passes.iter().map(|p| (p.program, p.uses.as_slice())),
            |image| startup_reader_chokes::tracked_runs(image_base, image),
        )?;
        for p in &self.passes {
            p.bound.validate_recording(rec, false)?;
            p.bound.validate_grid(p.groups)?;
            preflight_dependencies(
                rec,
                image_base,
                p.uses.iter().filter(|u| !matches!(u, InputUse::SceneImage { .. })),
                &p.storage_writes,
                Some(&self.owner),
                queue_family,
            )?;
        }
        (rec.retain)(self.owner.clone())?;
        (rec.retain)(self.quads.clone())?;
        for p in &self.passes {
            retain_inputs(rec, p)?;
        }
        self.owner.recording.claim(2, 3)?;
        let mut commands = 0;
        for p in &self.passes {
            transition_inputs(rec, image_base, &p.uses, &p.storage_writes)?;
            let mut gate = if p.program == ShadowProgram::Classifier(ClassifierKernel::SetDirectionalVisible) {
                Some(super::classifier_receipts::exclusive()?)
            } else {
                None
            };
            unsafe { p.bound.dispatch(rec, p.groups) }?;
            if let Some(trusted) = gate.as_mut() {
                **trusted = false;
                for usage in &p.uses {
                    if let InputUse::Feedback { buffer, target, .. } = usage {
                        let barrier = feedback_host_barrier(buffer);
                        // SAFETY: this recording retained the validated CS130 slice
                        // and the preceding dispatch wrote it on this command buffer.
                        unsafe {
                            rec.device.cmd_pipeline_barrier2(
                                rec.command,
                                &vk::DependencyInfo::default().buffer_memory_barriers(&[barrier]),
                            )
                        };
                        super::classifier_receipts::encoded(image_base, target.shell, target.lane,
                            target.root, target.generation, rec.key.context("missing CS130 recording")?)?;
                        **trusted = true;
                    }
                }
            }
            commands += 1;
        }
        self.owner.recording.publish(4);
        let dependency = unsafe {
            WrittenDependency::after_write(
                rec,
                self.owner.publication,
                queue_family,
                WrittenResource::Buffer(self.owner.arguments.handle().as_raw()),
            )
        }?;
        Ok(ArgumentsProduced {
            frame: self.frame,
            owner: self.owner,
            quads: self.quads,
            dependency,
            commands: NonZeroU32::new(commands).context("empty classifier recording")?,
        })
    }
}
/// Non-Copy capability issued only after all required actual writes, including
/// mandatory CS124. An old ready label cannot construct it.
pub struct ArgumentsProduced {
    frame: super::interface::FrameIdentity,
    owner: Arc<ClassifierOwner>,
    quads: Arc<QuadUpload>,
    dependency: WrittenDependency,
    pub commands: NonZeroU32,
}
impl ArgumentsProduced {
    pub(crate) fn try_retire(
        &mut self,
        owner: &mut sv_frame::startup_frame_commands::FrameCommands,
    ) -> Result<()> {
        self.dependency.mark_retired(owner)
    }
    pub fn prove_retired(
        mut self,
        owner: &mut sv_frame::startup_frame_commands::FrameCommands,
    ) -> Result<Self> {
        self.dependency = self.dependency.prove_retired(owner)?;
        Ok(self)
    }
}

pub fn classifier_groups(layout: StorageLayout, kernel: ClassifierKernel) -> [u32; 3] {
    use ClassifierKernel::*;
    match kernel {
        UnifiedClearRaster | UnifiedClearRay => [layout.tiles[0], layout.tiles[1], 1],
        ClassifyTiles | BalanceCost => {
            [layout.tiles[0].div_ceil(8), layout.tiles[1].div_ceil(6), 1]
        }
        ReduceRaster | ReduceRay | WriteRasterList | WriteRayList => {
            [layout.tile_count.div_ceil(1024) as u32, 1, 1]
        }
        CopyCounts | SetDirectionalVisible => [1, 1, 1],
    }
}
fn classifier_hints(kernel: ClassifierKernel, hints: &mut sv_shader::reflect::ReflectOptions) {
    for (path, _) in classifier_bindings(kernel) {
        hints.comp_hints.insert(path.key(), Comp::Uint);
    }
    if kernel == ClassifierKernel::ClassifyTiles {
        // CS123 A617 (8360B569) reads the R16_UINT light array through a
        // uniform texel view. The array lives outside classifier storage.
        hints.comp_hints.insert(ResourcePath::user(2, 0x30).key(), Comp::Uint);
    }
}

fn classifier_bindings(kernel: ClassifierKernel) -> Vec<(ResourcePath, u32)> {
    use ClassifierKernel::*;
    let rows: &[(u16, u32, u32)] = match kernel {
        UnifiedClearRaster | UnifiedClearRay => &[
            (0, 0x630, 0x18),
            (0, 0x620, 0x28),
            (2, 0x10, 0x40),
            (2, 0x20, 0x58),
        ],
        ClassifyTiles => &[(0, 0x620, 0x28)],
        BalanceCost => &[(2, 0x620, 0x28)],
        SetDirectionalVisible => &[],
        ReduceRaster | ReduceRay => &[(0, 0x620, 0x30), (2, 0x20, 0x58)],
        CopyCounts => &[(0, 0x630, 0x18), (2, 0, 0x40), (2, 0x10, 0x58)],
        WriteRasterList | WriteRayList => &[(0, 0x620, 0x28), (2, 0x10, 0x40), (2, 0x20, 0x58)],
    };
    rows.iter()
        .map(|(root, byte, field)| (ResourcePath::user(*root, *byte), *field))
        .collect()
}

/// The exact selected 18-way consumer. Prepared before producer recording;
/// consumes its unforgeable actual-write token only when commands are emitted.
pub struct PreparedReveal {
    frame: super::interface::FrameIdentity,
    owner: Arc<ClassifierOwner>,
    passes: Vec<PreparedCompute>,
    quad_count: u32,
    primary: ImageInput,
    sampled_primary: ImageInput,
    output_publications: [OutputPublication; 2],
    companion: ImageInput,
    plane_upload: Option<Arc<QuadUpload>>,
}
impl PreparedReveal {
    pub(crate) fn source(&self) -> &Arc<reveal_adapter::RevealSamplingInput> {
        &self.passes[0]
            .reveal
            .as_ref()
            .expect("all18 source identities checked")
            .1
    }
    pub(crate) fn join_classification(
        &self,
        classification: &PreparedClassification,
    ) -> Result<()> {
        ensure!(
            self.frame == classification.frame
                && Arc::ptr_eq(&self.owner, &classification.owner)
                && self.quad_count == classification.quads.count(),
            "reveal uses another frame/argument/quad producer"
        );
        if let Some(planes) = &self.plane_upload {
            ensure!(
                Arc::ptr_eq(planes, &classification.quads),
                "reveal PPPC upload differs from classifier"
            );
        }
        Ok(())
    }
    pub fn prepare(
        frame: super::interface::FrameIdentity,
        owner: Arc<ClassifierOwner>,
        passes: Vec<PreparedCompute>,
        quad_count: u32,
        plane_upload: Option<Arc<QuadUpload>>,
        primary: ImageInput,
        sampled_primary: ImageInput,
        output_publications: [OutputPublication; 2],
        companion: ImageInput,
    ) -> Result<Self> {
        ensure!(
            passes.len() == 18 && quad_count <= 350,
            "reveal must preserve all18 source slots and clamped CPU count"
        );
        primary.validate()?;
        companion.validate()?;
        validate_resolve_alias(&primary, &sampled_primary)?;
        ensure!(
            output_publications[0].0 > primary.publication
                && output_publications[1].0 > companion.publication
                && output_publications[0].0 != output_publications[1].0,
            "output content epochs must be fresh, not initialization receipts"
        );
        ensure!(
            primary.image != companion.image,
            "resolve and packed-scene outputs are not interchangeable"
        );
        if let Some(upload) = &plane_upload {
            ensure!(
                upload.count == quad_count,
                "quad count/upload generation mismatch"
            );
        }
        let (_, source) = passes[0]
            .reveal
            .as_ref()
            .context("reveal lacks checked transform/source")?;
        let source = source.clone();
        source.preflight(frame)?;
        ensure!(
            source.sampled().image != primary.image && source.sampled().image != companion.image,
            "reveal sampled scene13 input cannot alias storage outputs"
        );
        for (i, p) in passes.iter().enumerate() {
            let (identity, actual_source) = p.reveal.as_ref().context("unadapted reveal stage")?;
            ensure!(
                identity.ordinal == 137 + i as u32
                    && identity.version == reveal_adapter::VERSION
                    && Arc::ptr_eq(actual_source, &source)
                    && p.mounted_publication == passes[0].mounted_publication,
                "all18 reveal stages must share one coherent source/frame/mount publication"
            );
            require_image_binding(p, &reveal_adapter::sampled_path(), source.sampled(), false)?;
            require_owned_binding(p, ResourcePath::user(4, 0x10), &owner.counters)?;
            ensure!(p.uses.iter().any(|u|matches!(u, InputUse::Buffer{path,write:false,..} if *path==ResourcePath::user(4,0x10))),
                "reveal counter prefix sampled alias must be read-only");
            let slot = RevealSlot::new(i as u32)?;
            ensure!(
                p.program == ShadowProgram::Reveal(slot),
                "reveal variations were dropped/reordered"
            );
            require_owned_binding(p, ResourcePath::user(2, 0x620), &owner.list)?;
            require_image_binding(p, &ResourcePath::user(2, 0x660), &primary, true)?;
            require_image_binding(p, &ResourcePath::user(2, 0x640), &companion, true)?;
            // Every reveal class0..17 has factor1 in pinned CS127; other class
            // namespace scales18..24 remain shader-selected and are not revealed
            // here. One class cannot contain more records than the actual list
            // allocation. Conservative bound refuses unsupported device extents
            // instead of clamping/fabricating GPU-generated dimensions.
            ensure!(
                owner.layout.list_bytes / 4 <= u64::from(p.indirect_limits[0])
                    && p.indirect_limits[1] >= 1
                    && p.indirect_limits[2] >= 1,
                "shadow indirect dimensions lack a device-limit proof for this source extent"
            );
            let behavior = reveal_behavior(slot);
            let list_use = p
                .uses
                .iter()
                .find(|u| u.path() == &ResourcePath::user(2, 0x620))
                .context("missing reveal class-list use")?;
            ensure!(
                matches!(list_use,InputUse::Buffer{write,..} if *write==behavior.list_write),
                "reveal variant list access differs from actual ISA stores"
            );
            if behavior.cpu_planes {
                let upload = plane_upload
                    .as_ref()
                    .context("selected PPPC needs its real plane allocation, including count0")?;
                ensure!(p.uses.iter().any(|u|matches!(u,InputUse::Planes{path,upload:actual} if path==&ResourcePath::user(4,0x30)&&Arc::ptr_eq(actual,upload))),"PPPC does not consume this four-plane payload");
            }
            // Scalar 00AF7035 is uploaded independently, not inferred from a
            // descriptor or BE846A0 ready label. Its pointer is USER4[70]+0.
            let scalar_path = ResourcePath {
                user_sgpr: 4,
                chain: vec![(0x70, false)],
                byte: 0,
                dynamic: false,
            };
            let scalar = p
                .uses
                .iter()
                .find(|u| u.path() == &scalar_path)
                .context("reveal variation scalar missing")?;
            let InputUse::Ring { slice, .. } = scalar else {
                bail!("reveal scalar must be actual ring publication")
            };
            ensure!(slice.range >= 4, "reveal scalar range is short");
            let expected = slot.variation_constant(quad_count)?.to_le_bytes();
            // SAFETY: immutable retained ring slice, prepared before submission.
            ensure!(
                unsafe { slice.bytes() }.get(..4) == Some(expected.as_slice()),
                "reveal scalar differs from i+32*quad_count"
            );
        }
        for pass in &passes {
            pass.preflight_frame(frame)?;
        }
        Ok(Self {
            frame,
            owner,
            passes,
            quad_count,
            primary,
            sampled_primary,
            output_publications,
            companion,
            plane_upload,
        })
    }
    /// # Safety
    /// Same live native device and valid frame-owned compute segment. Parent
    /// aborts/retains a failed suffix; this never publishes partial completion.
    pub unsafe fn record(
        self,
        rec: &mut Recording<'_>,
        image_base: usize,
        produced: ArgumentsProduced,
        queue_family: u32,
    ) -> Result<ShadowResult> {
        require_recording(rec)?;
        ensure!(
            queue_family == self.owner.queue_family,
            "reveal queue-family ownership mismatch"
        );
        ensure!(
            self.plane_upload
                .as_ref()
                .is_some_and(|p| Arc::ptr_eq(p, &produced.quads)),
            "reveal plane generation differs from CS123 classification"
        );
        ensure!(
            Arc::ptr_eq(&self.owner, &produced.owner),
            "reveal uses another allocation/content generation"
        );
        reveal_adapter::require_frame(self.frame, produced.frame)?;
        produced.dependency.require(
            rec,
            self.owner.publication.get(),
            queue_family,
            WrittenResource::Buffer(self.owner.arguments.handle().as_raw()),
        )?;
        let argument_slice = crate::startup_reader_draws::BufferSlice {
            buffer: self.owner.arguments.handle(),
            offset: self.owner.arguments.span.offset,
            range: self.owner.arguments.span.bytes,
            lease: self.owner.arguments.clone(),
        };
        let argument_usage =
            vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::INDIRECT_BUFFER;
        for (i, p) in self.passes.iter().enumerate() {
            let (_, source) = p
                .reveal
                .as_ref()
                .context("reveal source missing at recording")?;
            source.preflight(produced.frame)?;
            let slot = RevealSlot::new(i as u32)?;
            self.owner.arguments.span.indirect_offset(slot)?;
            p.bound
                .validate_indirect(rec, &argument_slice, argument_usage, slot.offset())?;
            preflight_dependencies(
                rec,
                image_base,
                &p.uses,
                &p.storage_writes,
                Some(&self.owner),
                queue_family,
            )?;
        }
        (rec.retain)(self.owner.clone())?;
        if let Some(upload) = &self.plane_upload {
            (rec.retain)(upload.clone())?;
        }
        for p in &self.passes {
            retain_inputs(rec, p)?;
        }
        self.owner.recording.claim(4, 5)?;
        for (i, p) in self.passes.iter().enumerate() {
            transition_inputs(rec, image_base, &p.uses, &p.storage_writes)?;
            let slot = RevealSlot::new(i as u32)?;
            // The shared prepared owner retains both descriptor and argument
            // leases and emits the precise COMPUTE storage-write -> DRAW_INDIRECT
            // read dependency for this12-byte slot before the actual command.
            unsafe {
                p.bound.dispatch_indirect(
                    rec,
                    argument_slice.clone(),
                    argument_usage,
                    slot.offset(),
                )
            }?;
        }
        let mut primary = self.primary;
        primary.publication = self.output_publications[0].0;
        let mut sampled_primary = self.sampled_primary;
        sampled_primary.publication = primary.publication;
        let mut companion = self.companion;
        companion.publication = self.output_publications[1].0;
        let written = unsafe {
            WrittenDependency::after_write(
                rec,
                primary.publication,
                queue_family,
                primary.written_resource(),
            )
        }?;
        let companion_written = Some(unsafe {
            WrittenDependency::after_write(
                rec,
                companion.publication,
                queue_family,
                companion.written_resource(),
            )
        }?);
        Ok(ShadowResult {
            primary,
            sampled_primary,
            companion: Some(companion),
            written: Arc::new(written),
            companion_written: companion_written.map(Arc::new),
            commands: NonZeroU32::new(18).expect("18 actual indirect calls"),
        })
    }
}

pub struct ShadowResult {
    pub primary: ImageInput,
    pub sampled_primary: ImageInput,
    pub companion: Option<ImageInput>,
    pub written: Arc<WrittenDependency>,
    pub companion_written: Option<Arc<WrittenDependency>>,
    pub commands: NonZeroU32,
}

/// Exact alternate async route. Source selection and slot0 variation selection
/// are independent; nonnull intermediates need their actual pixel producer.
pub struct PreparedDirectional {
    frame: super::interface::FrameIdentity,
    ray_path: super::interface::RayPath,
    pass: PreparedCompute,
    source: ImageInput,
    destination: ImageInput,
    sampled_destination: ImageInput,
    output_publication: OutputPublication,
    source_kind: DirectionalSource,
}
impl PreparedDirectional {
    pub fn prepare(
        frame: super::interface::FrameIdentity,
        pass: PreparedCompute,
        slot0_present: bool,
        aux_mode: i32,
        selected_slot_present: bool,
        ray_path: super::interface::RayPath,
        source_kind: DirectionalSource,
        source_access: &super::record::Access,
        source: ImageInput,
        destination: ImageInput,
        sampled_destination: ImageInput,
        output_publication: OutputPublication,
    ) -> Result<Self> {
        validate_directional_path(ray_path)?;
        pass.preflight_frame(frame)?;
        let bvh8 = ray_path == super::interface::RayPath::TrinityBvh8;
        let (expected, expected_kind) =
            directional_selection(slot0_present, aux_mode, selected_slot_present, bvh8);
        ensure!(
            pass.program == expected && source_kind == expected_kind,
            "directional source-selected branch/variation changed"
        );
        source_access.validate(frame)?;
        ensure!(
            pass.uses
                .iter()
                .any(|u| u.path() == &ResourcePath::user(2, 0x30)
                    && classifier_texture_matches(u, source_access)),
            "directional actual source publication/frame/range/lease mismatch"
        );
        source.validate()?;
        destination.validate()?;
        validate_resolve_alias(&destination, &sampled_destination)?;
        ensure!(
            output_publication.0 > destination.publication,
            "directional output content epoch must be fresh"
        );
        ensure!(
            destination.range.base_mip_level == sampled_destination.range.base_mip_level,
            "BE8 selected mip differs from BF0 writable mip"
        );
        ensure!(
            pass.groups
                == directional_groups(
                    sampled_destination.backing_extent,
                    sampled_destination.range.base_mip_level
                )?,
            "directional8x4 grid/mip differs from source"
        );
        require_image_binding(&pass, &ResourcePath::user(2, 0x30), &source, false)?;
        require_image_binding(&pass, &ResourcePath::user(2, 0x50), &destination, true)?;
        ensure!(pass.uses.iter().any(|u|matches!(u,InputUse::Image{path,dependency:Some(_),..} if path==&ResourcePath::user(2,0x10))),"directional finalizer needs real scene-depth producer");
        Ok(Self {
            frame,
            ray_path,
            pass,
            source,
            destination,
            sampled_destination,
            output_publication,
            source_kind,
        })
    }
    /// # Safety
    /// Exact native source/destination owners, queue ownership and recording.
    pub unsafe fn record(
        self,
        rec: &mut Recording<'_>,
        image_base: usize,
        queue_family: u32,
    ) -> Result<ShadowResult> {
        require_recording(rec)?;
        self.pass.bound.validate_recording(rec, false)?;
        self.pass.bound.validate_grid(self.pass.groups)?;
        preflight_dependencies(
            rec,
            image_base,
            &self.pass.uses,
            &self.pass.storage_writes,
            None,
            queue_family,
        )?;
        retain_inputs(rec, &self.pass)?;
        transition_inputs(rec, image_base, &self.pass.uses, &self.pass.storage_writes)?;
        unsafe { self.pass.bound.dispatch(rec, self.pass.groups) }?;
        let mut primary = self.destination;
        primary.publication = self.output_publication.0;
        let mut sampled_primary = self.sampled_destination;
        sampled_primary.publication = self.output_publication.0;
        let written = unsafe {
            WrittenDependency::after_write(
                rec,
                self.output_publication.0,
                queue_family,
                primary.written_resource(),
            )
        }?;
        Ok(ShadowResult {
            primary,
            sampled_primary,
            companion: None,
            written: Arc::new(written),
            companion_written: None,
            commands: NonZeroU32::new(1).expect("one actual dispatch"),
        })
    }
}

fn validate_resolve_alias(writable: &ImageInput, sampled: &ImageInput) -> Result<()> {
    writable.validate()?;
    sampled.validate()?;
    ensure!(
        writable.engine_backing == sampled.engine_backing
            && writable.image == sampled.image
            && writable.publication == sampled.publication,
        "BF0/BE8 do not share the same actual backing/content publication"
    );
    ensure!(
        writable.range.base_mip_level < sampled.range.base_mip_level + sampled.range.level_count
            && sampled.range.base_mip_level
                < writable.range.base_mip_level + writable.range.level_count,
        "BF0/BE8 mip ranges do not overlap"
    );
    ensure!(
        writable.range.base_array_layer
            < sampled.range.base_array_layer + sampled.range.layer_count
            && sampled.range.base_array_layer
                < writable.range.base_array_layer + writable.range.layer_count
            && writable
                .range
                .aspect_mask
                .intersects(sampled.range.aspect_mask)
            && writable.backing_extent == sampled.backing_extent
            && writable.total_mips == sampled.total_mips
            && writable.total_layers == sampled.total_layers,
        "BF0/BE8 layer/aspect/backing dimensions mismatch"
    );
    Ok(())
}

/// Ranges 78 and 80 read BE85BE8 after reveal. The sampled view must
/// cover exactly the BE85BF0 subresources written by the selected shadow pass.
pub(super) fn validate_tile_alias(writable: &ImageInput, sampled: &ImageInput) -> Result<()> {
    // Checks backing, publication, extent and the full mip and layer counts.
    validate_resolve_alias(writable, sampled)?;
    ensure!(
        same_range(writable.range, sampled.range),
        "shadow tile BF0/BE8 range mismatch {:?} -> {:?}",
        writable.range,
        sampled.range
    );
    ensure!(
        writable.usage.contains(vk::ImageUsageFlags::STORAGE)
            && sampled.usage.contains(vk::ImageUsageFlags::SAMPLED),
        "shadow tile BF0/BE8 require storage and sampled usage, got {:?} -> {:?}",
        writable.usage,
        sampled.usage
    );
    Ok(())
}

fn same_range(a: vk::ImageSubresourceRange, b: vk::ImageSubresourceRange) -> bool {
    a.aspect_mask == b.aspect_mask
        && a.base_mip_level == b.base_mip_level
        && a.level_count == b.level_count
        && a.base_array_layer == b.base_array_layer
        && a.layer_count == b.layer_count
}

fn require_image_binding(
    pass: &PreparedCompute,
    path: &ResourcePath,
    image: &ImageInput,
    write: bool,
) -> Result<()> {
    ensure!(pass.uses.iter().any(|u|matches!(u,InputUse::Image{path:p,image:i,write:w,..} if p==path&&i.engine_backing==image.engine_backing&&i.publication==image.publication
        &&i.image==image.image&&i.view==image.view&&same_range(i.range,image.range)&&*w==write&&Arc::ptr_eq(&i.lease,&image.lease))),"shadow view alias/publication/range/consumer join missing");
    Ok(())
}

/// Same source-ordered compute owner for processing. Caster draws and composite
/// raster remain with their actual native owners, never successful no-work.
pub unsafe fn record_processing(
    pass: PreparedCompute,
    rec: &mut Recording<'_>,
    image_base: usize,
    queue_family: u32,
) -> Result<NonZeroU32> {
    let _ = (pass, rec, image_base, queue_family);
    bail!(
        "count-only processing cannot publish selected outputs; prepare exact reservations and call record_processing_outputs"
    )
}

fn require_owned_binding(
    pass: &PreparedCompute,
    path: ResourcePath,
    owner: &Arc<StorageBuffer>,
) -> Result<()> {
    let binding = pass
        .bindings
        .iter()
        .find(|b| b.source == path)
        .context("required shadow owner binding missing")?;
    let actual = match binding.resource {
        Resource::Buffer(info) => {
            info.buffer == owner.handle()
                && info.offset == owner.span.offset
                && info.range >= owner.span.bytes
        }
        Resource::Texel { view, comp, .. } => view == owner.view && comp == Comp::Uint,
        _ => false,
    };
    ensure!(
        actual,
        "shadow descriptor does not reference its actual owned allocation"
    );
    ensure!(pass.uses.iter().any(|u|matches!(u,InputUse::Buffer{path:p,span,buffer,..} if p==&path&&span.aliases(owner.span)&&*buffer==owner.handle())),"shadow native use/allocation join missing");
    Ok(())
}
fn require_recording(rec: &Recording<'_>) -> Result<()> {
    ensure!(
        rec.key.is_some() && rec.command != vk::CommandBuffer::null(),
        "shadow needs an active frame-owned compute segment outside rendering"
    );
    Ok(())
}
fn preflight_dependencies<'a>(
    rec: &Recording<'_>,
    image_base: usize,
    uses: impl IntoIterator<Item = &'a InputUse>,
    writes: &StorageWrites,
    internal: Option<&Arc<ClassifierOwner>>,
    queue_family: u32,
) -> Result<()> {
    for u in uses {
        match u {
            InputUse::Buffer {
                span,
                dependency: Some(d),
                ..
            } => d.require(
                rec,
                span.publication,
                queue_family,
                WrittenResource::Buffer(span.allocation),
            )?,
            InputUse::Buffer {
                span,
                buffer,
                lease,
                dependency: None,
                ..
            } => {
                let o = internal.context("external buffer has no producer completion")?;
                ensure!(
                    [&o.arguments, &o.list, &o.counters, &o.intermediate]
                        .into_iter()
                        .any(|b| {
                            let expected: Lease = b.clone();
                            span.aliases(b.span)
                                && *buffer == b.handle()
                                && Arc::ptr_eq(lease, &expected)
                        }),
                    "uninitialized buffer is not owned by this classifier invocation"
                );
            }
            InputUse::StreamedSample { path, sample } => sample.preflight(image_base, queue_family)
                .with_context(|| format!("CS124 streamed sample {:?}", path.key()))?,
            InputUse::MountedSample { sample, .. } => {
                validate_mounted_access(&sample.access)?;
                ensure!(
                    sample.queue_family == queue_family,
                    "immutable mounted sample requires its real upload graphics family"
                );
            }
            InputUse::Ring { .. } | InputUse::RingTexel { .. } | InputUse::Planes { .. }
            | InputUse::EmptyClassifierAux { .. } | InputUse::EmptyClassifierSample { .. }
            | InputUse::EmptyClassifierStorage { .. } | InputUse::EmptyClassifierBuffer { .. } => {}
            InputUse::Image {
                image,
                dependency: Some(d),
                ..
            } => {
                d.require(
                    rec,
                    image.publication.get(),
                    queue_family,
                    image.written_resource(),
                )?;
                // Consuming frame is joined by the prepared owner; generic access
                // rechecks the exact actual resource/range/lease, not its own frame.
                d.preflight_image_identity(image)?;
                // A receipt proves writes/order but cannot seed the image tracker.
                // Refuse a missing prior layout rather than letting apply_image_access
                // synthesize UNDEFINED and discard required produced contents.
                let runs = startup_reader_chokes::tracked_image_runs(
                    image_base, image.image, (image.total_mips, image.total_layers),
                )?;
                require_tracked_image_range(image.range, &runs)?;
            }
            // Reflected write-only storage: the dispatch overwrites the bound
            // range and never reads it, so no earlier content producer exists.
            // transition_inputs discards an untracked range (UNDEFINED -> GENERAL).
            InputUse::Image {
                path,
                image,
                dependency: None,
                storage,
                write,
            } if overwrites_without_producer(path, *storage, *write, &writes.write_only) => {
                image.validate()?;
            }
            // Channel-preserving storage write (partial-dmask store lowered as
            // OpImageRead + OpImageWrite at one coordinate): it needs the
            // image's previous contents, not a producer this frame. Tracked
            // contents (any earlier frame or pass) keep their layout edge; a
            // never-written range gets one zero clear in transition_inputs.
            InputUse::Image {
                path,
                image,
                dependency: None,
                storage,
                write,
            } if preserves_previous_contents(path, *storage, *write, writes) => {
                image.validate()?;
                let runs = startup_reader_chokes::tracked_image_runs(
                    image_base, image.image, (image.total_mips, image.total_layers),
                )?;
                if preserved_contents_plan(image.range, &runs)
                    .with_context(|| format!("{path:?} channel-preserving storage write"))?
                    == PreservedPlan::FirstUseClear
                {
                    ensure_first_use_clearable(image)
                        .with_context(|| format!("{path:?} channel-preserving first use"))?;
                }
            }
            // Same backing written by an earlier dispatch of this frame: the
            // tracker must hold contents for every bound cell; never UNDEFINED.
            InputUse::Tracked {
                path,
                image,
                producer,
                ..
            } => {
                image.validate()?;
                let runs = startup_reader_chokes::tracked_image_runs(
                    image_base, image.image, (image.total_mips, image.total_layers),
                )?;
                require_tracked_image_range(image.range, &runs).with_context(|| {
                    format!(
                        "{path:?} producer {:#x}#{}",
                        producer.source_va, producer.invocation
                    )
                })?;
            }
            // Another native owner's earlier publication: its tracked
            // contents are the admission; never synthesize a first layout.
            InputUse::SceneImage {
                path, image, hash, ..
            } => {
                image.validate()?;
                let runs = startup_reader_chokes::tracked_image_runs(
                    image_base, image.image, (image.total_mips, image.total_layers),
                )?;
                require_tracked_image_range(image.range, &runs)
                    .with_context(|| format!("{path:?} scene semantic {hash:08x}"))?;
            }
            InputUse::Feedback { path, buffer, view, .. } => validate_feedback_slice(path, buffer, *view)?,
            InputUse::Eye { buffer, view, .. } => ensure!(
                buffer.buffer != vk::Buffer::null() && buffer.range != 0 && buffer.range % 4 == 0
                    && *view != vk::BufferView::null(), "invalid eye flag allocation"
            ),
            InputUse::SceneBuffer { buffer, hash, .. } => ensure!(
                buffer.buffer != vk::Buffer::null() && buffer.range != 0,
                "scene buffer {hash:08x} has no native allocation"
            ),
            _ => bail!("shadow input has no producer completion"),
        }
    }
    Ok(())
}
/// A storage image use may lack an earlier producer only when the lowered
/// stage writes it and never reads it.
fn overwrites_without_producer(
    path: &ResourcePath,
    storage: bool,
    write: bool,
    write_only: &[ResourcePath],
) -> bool {
    storage && write && write_only.contains(path)
}

/// No cell of `range` carries tracked contents (absent or UNDEFINED).
fn range_untracked(
    range: vk::ImageSubresourceRange,
    runs: &[(u32, u32, u32, u32, Option<vk::ImageLayout>)],
) -> bool {
    let mip_end = range.base_mip_level.saturating_add(range.level_count);
    let layer_end = range.base_array_layer.saturating_add(range.layer_count);
    !runs.iter().any(|(m, mc, l, lc, state)| {
        state.is_some_and(|s| s != vk::ImageLayout::UNDEFINED)
            && *m < mip_end
            && range.base_mip_level < m.saturating_add(*mc)
            && *l < layer_end
            && range.base_array_layer < l.saturating_add(*lc)
    })
}

/// Reflected writable storage images whose lowered SPIR-V variable is only
/// loaded into OpImageWrite or a size query. Any other use (OpImageRead,
/// texel pointers/atomics, access chains, copies, calls) counts as a read.
pub(super) fn write_only_storage_paths(lowered: &Lowered) -> Vec<ResourcePath> {
    storage_paths_with(lowered, StorageAccess::WriteOnly)
}

/// Reflected writable storage images the lowered SPIR-V rewrites while
/// preserving unselected channels (partial-dmask store lowered as
/// OpImageRead + OpImageWrite of the same texel). They need the image's
/// previous contents, not a producer this frame.
pub(super) fn channel_preserving_storage_paths(lowered: &Lowered) -> Vec<ResourcePath> {
    storage_paths_with(lowered, StorageAccess::ChannelPreserving)
}

fn storage_paths_with(lowered: &Lowered, access: StorageAccess) -> Vec<ResourcePath> {
    lowered
        .descriptors
        .iter()
        .filter(|d| d.writable && matches!(d.kind, DescKind::StorageImage { .. }))
        .filter(|d| spirv_storage_access(&lowered.spirv, d.set, d.binding) == access)
        .map(|d| d.source.clone())
        .collect()
}

/// Storage outputs of one prepared dispatch that may lack an earlier
/// content producer this frame, decided from the lowered SPIR-V.
#[derive(Clone, Debug, Default)]
pub(super) struct StorageWrites {
    /// Overwritten, never read: an untracked range is discarded.
    pub(super) write_only: Vec<ResourcePath>,
    /// Read only to write unselected channels back: previous contents kept.
    pub(super) preserving: Vec<ResourcePath>,
}
impl StorageWrites {
    fn of(lowered: &Lowered) -> Self {
        Self {
            write_only: write_only_storage_paths(lowered),
            preserving: channel_preserving_storage_paths(lowered),
        }
    }
}

/// A channel-preserving storage write has no producer this frame; its
/// admission is the image's tracked previous contents (or a first-use clear).
fn preserves_previous_contents(
    path: &ResourcePath,
    storage: bool,
    write: bool,
    writes: &StorageWrites,
) -> bool {
    storage && write && writes.preserving.contains(path)
}

/// How a lowered stage accesses one storage image binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StorageAccess {
    /// Only OpImageWrite (plus size queries): contents are overwritten.
    WriteOnly,
    /// Every OpImageRead feeds, through composite extract/construct/shuffle/
    /// insert/copy only, the texel of an OpImageWrite to the same image at
    /// the same coordinate id: an RDNA partial-dmask store that keeps the
    /// unselected channels of each written texel.
    ChannelPreserving,
    /// Any other use, an unwritten or unparseable binding.
    ReadsContents,
}

#[cfg(test)]
fn spirv_binding_write_only(words: &[u32], set: u32, binding: u32) -> bool {
    spirv_storage_access(words, set, binding) == StorageAccess::WriteOnly
}

/// Id operands of a value-forwarding composite instruction (literal indices
/// excluded). Their result is derived from these operands only.
fn forwarding_operands(i: &[u32]) -> Option<&[u32]> {
    const OP_VECTOR_SHUFFLE: u32 = 79;
    const OP_COMPOSITE_CONSTRUCT: u32 = 80;
    const OP_COMPOSITE_EXTRACT: u32 = 81;
    const OP_COMPOSITE_INSERT: u32 = 82;
    const OP_COPY_OBJECT: u32 = 83;
    match i[0] & 0xffff {
        OP_VECTOR_SHUFFLE | OP_COMPOSITE_INSERT if i.len() >= 5 => Some(&i[3..5]),
        OP_COMPOSITE_CONSTRUCT if i.len() >= 3 => Some(&i[3..]),
        OP_COMPOSITE_EXTRACT | OP_COPY_OBJECT if i.len() >= 4 => Some(&i[3..4]),
        _ => None,
    }
}

pub(super) fn spirv_storage_access(words: &[u32], set: u32, binding: u32) -> StorageAccess {
    use StorageAccess::*;
    const OP_NAME: u32 = 5;
    const OP_MEMBER_NAME: u32 = 6;
    const OP_ENTRY_POINT: u32 = 15;
    const OP_DECORATE: u32 = 71;
    const OP_MEMBER_DECORATE: u32 = 72;
    const OP_VARIABLE: u32 = 59;
    const OP_LOAD: u32 = 61;
    const OP_IMAGE_READ: u32 = 98;
    const OP_IMAGE_WRITE: u32 = 99;
    const OP_IMAGE_QUERY_SIZE_LOD: u32 = 103;
    const OP_IMAGE_QUERY_SIZE: u32 = 104;
    const DESCRIPTOR_SET: u32 = 34;
    const BINDING: u32 = 33;
    let Some(body) = words.get(5..) else {
        return ReadsContents;
    };
    let mut insts = Vec::new();
    let mut at = 0;
    while at < body.len() {
        let count = (body[at] >> 16) as usize;
        if count == 0 || at + count > body.len() {
            return ReadsContents;
        }
        insts.push(&body[at..at + count]);
        at += count;
    }
    let mut sets = std::collections::BTreeMap::new();
    let mut bindings = std::collections::BTreeMap::new();
    for i in &insts {
        if i[0] & 0xffff == OP_DECORATE && i.len() >= 4 {
            match i[2] {
                DESCRIPTOR_SET => {
                    sets.insert(i[1], i[3]);
                }
                BINDING => {
                    bindings.insert(i[1], i[3]);
                }
                _ => {}
            }
        }
    }
    let vars: Vec<u32> = bindings
        .iter()
        .filter(|(id, b)| **b == binding && sets.get(*id) == Some(&set))
        .map(|(id, _)| *id)
        .collect();
    let [var] = vars.as_slice() else {
        return ReadsContents;
    };
    let var = *var;
    let mut images = std::collections::BTreeSet::new();
    for i in &insts {
        if i[0] & 0xffff == OP_LOAD && i.len() >= 4 && i[3] == var {
            images.insert(i[2]);
        }
    }
    // Plain reads of this image (no image operands): result id -> coordinate.
    let mut reads = std::collections::BTreeMap::new();
    for i in &insts {
        if i[0] & 0xffff == OP_IMAGE_READ && i.len() == 5 && images.contains(&i[3]) {
            reads.insert(i[2], i[4]);
        }
    }
    // Values derived from a read only by forwarding: id -> originating read.
    let mut derived: std::collections::BTreeMap<u32, u32> =
        reads.keys().map(|r| (*r, *r)).collect();
    loop {
        let mut changed = false;
        for i in &insts {
            let Some(operands) = forwarding_operands(i) else {
                continue;
            };
            let roots: std::collections::BTreeSet<u32> =
                operands.iter().filter_map(|w| derived.get(w).copied()).collect();
            match roots.len() {
                0 => {}
                1 => {
                    let root = *roots.iter().next().expect("one root");
                    match derived.insert(i[2], root) {
                        None => changed = true,
                        Some(old) if old != root => return ReadsContents,
                        Some(_) => {}
                    }
                }
                // Channels of two different texels mixed into one value.
                _ => return ReadsContents,
            }
        }
        if !changed {
            break;
        }
    }
    let mut written = false;
    let mut preserved = std::collections::BTreeSet::new();
    for i in &insts {
        let op = i[0] & 0xffff;
        // Debug/annotation records name ids without accessing them; type and
        // constant declarations cannot reference a variable or loaded value.
        if matches!(
            op,
            OP_NAME | OP_MEMBER_NAME | OP_ENTRY_POINT | OP_DECORATE | OP_MEMBER_DECORATE
        ) || (19..=46).contains(&op)
            || (48..=50).contains(&op)
        {
            continue;
        }
        let allowed = match op {
            OP_LOAD if i.len() >= 4 && i[3] == var => Some(3),
            OP_VARIABLE if i.len() >= 3 && i[2] == var => Some(2),
            OP_IMAGE_WRITE if i.len() >= 2 && images.contains(&i[1]) => {
                written = true;
                Some(1)
            }
            OP_IMAGE_READ if reads.contains_key(&i.get(2).copied().unwrap_or(0)) => Some(3),
            OP_IMAGE_QUERY_SIZE | OP_IMAGE_QUERY_SIZE_LOD
                if i.len() >= 4 && images.contains(&i[3]) =>
            {
                Some(3)
            }
            _ => None,
        };
        // Result ids of OpLoad (word 2) are the tracked values themselves.
        let skip_result = (op == OP_LOAD && allowed.is_some()).then_some(2);
        for (k, w) in i.iter().enumerate().skip(1) {
            if Some(k) == allowed || Some(k) == skip_result {
                continue;
            }
            if *w == var || images.contains(w) {
                return ReadsContents;
            }
        }
        // Uses of read-derived values: forwarding operands, or the texel of
        // the write back to the same image at the read's coordinate.
        // (Forwarding operands were already followed by the derivation pass.)
        if forwarding_operands(i).is_some() {
            continue;
        }
        if op == OP_IMAGE_READ && reads.contains_key(&i[2]) {
            if derived.contains_key(&i[4]) {
                return ReadsContents;
            }
            continue;
        }
        if op == OP_IMAGE_WRITE && i.len() >= 4 && images.contains(&i[1]) {
            if derived.contains_key(&i[1]) || derived.contains_key(&i[2]) {
                return ReadsContents;
            }
            if let Some(root) = derived.get(&i[3]) {
                if reads.get(root) != Some(&i[2]) {
                    return ReadsContents;
                }
                preserved.insert(*root);
            }
            if i[4..].iter().any(|w| derived.contains_key(w)) {
                return ReadsContents;
            }
            continue;
        }
        if i.iter().skip(1).any(|w| derived.contains_key(w)) {
            return ReadsContents;
        }
    }
    if !written {
        ReadsContents
    } else if reads.is_empty() {
        WriteOnly
    } else if reads.keys().all(|r| preserved.contains(r)) {
        ChannelPreserving
    } else {
        ReadsContents
    }
}

type TrackedRun = (u32, u32, u32, u32, Option<vk::ImageLayout>);

fn tracked_cell(runs: &[TrackedRun], mip: u32, layer: u32) -> bool {
    runs.iter().any(|(m, mc, l, lc, state)| {
        *m <= mip && m.checked_add(*mc).is_some_and(|e| mip < e)
            && *l <= layer && l.checked_add(*lc).is_some_and(|e| layer < e)
            && state.is_some_and(|s| s != vk::ImageLayout::UNDEFINED)
    })
}

fn preflight_classifier_scenes<'a>(
    passes: impl IntoIterator<Item = (ShadowProgram, &'a [InputUse])>,
    mut tracked: impl FnMut(vk::Image) -> Result<Vec<TrackedRun>>,
) -> Result<()> {
    let mut snapshots = std::collections::BTreeMap::new();
    let mut checks = Vec::new();
    for (program, uses) in passes {
        for usage in uses {
            let InputUse::SceneImage { path, image, hash, .. } = usage else { continue };
            let result = (|| -> Result<()> {
                image.validate()?;
                let runs = match snapshots.entry(image.image.as_raw()) {
                    std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::btree_map::Entry::Vacant(e) => e.insert(tracked(image.image)?),
                };
                require_tracked_image_range(image.range, runs).with_context(|| {
                    format!("{path:?} scene semantic {hash:08x}")
                })
            })();
            checks.push((program, path, hash, image, result));
        }
    }
    if checks.iter().all(|(_, _, _, _, check)| check.is_ok()) {
        return Ok(());
    }
    // Build the detailed cell lists only on failure. Never enumerate a
    // malformed range or infer missing cells when the tracker read failed.
    let mut failed = Vec::new();
    let mut resolved = Vec::new();
    let mut first = None;
    for (program, path, hash, image, check) in checks {
        let r = image.range;
        let label = format!(
            "CS{} {program:?} {hash:08X} {} {:?} image={:?} range={r:?}",
            program.ordinal()?, path.key(), image.format, image.image
        );
        if let Err(error) = check {
            let mut cells = Vec::new();
            if image.validate().is_ok()
                && let Some(runs) = snapshots.get(&image.image.as_raw())
            {
                for mip in r.base_mip_level..r.base_mip_level + r.level_count {
                    for layer in r.base_array_layer..r.base_array_layer + r.layer_count {
                        if !tracked_cell(runs, mip, layer) {
                            cells.push(format!("mip{mip}/layer{layer}"));
                        }
                    }
                }
            }
            failed.push(format!("{label} missing=[{}] {error:#}", cells.join(",")));
            first.get_or_insert(error);
        } else {
            resolved.push(label);
        }
    }
    Err(first.expect("at least one failed scene check")).with_context(|| format!(
        "classifier scene inputs failed=[{}] resolved=[{}]", failed.join(" | "), resolved.join(" | ")
    ))
}

fn require_tracked_image_range(
    range: vk::ImageSubresourceRange,
    runs: &[TrackedRun],
) -> Result<()> {
    let mip_end = range
        .base_mip_level
        .checked_add(range.level_count)
        .context("shadow tracked mip range overflow")?;
    let layer_end = range
        .base_array_layer
        .checked_add(range.layer_count)
        .context("shadow tracked layer range overflow")?;
    ensure!(
        range.level_count != 0 && range.layer_count != 0,
        "empty shadow tracked range"
    );
    for mip in range.base_mip_level..mip_end {
        for layer in range.base_array_layer..layer_end {
            ensure!(
                tracked_cell(runs, mip, layer),
                "shadow image producer has no tracked contents at mip{mip}/layer{layer}; do not discard with UNDEFINED"
            );
        }
    }
    Ok(())
}

fn retain_inputs(rec: &mut Recording<'_>, p: &PreparedCompute) -> Result<()> {
    (rec.retain)(p.bound.clone())?;
    if let Some((_, source)) = &p.reveal {
        (rec.retain)(source.clone())?;
    }
    for u in &p.uses {
        let l = match u {
            InputUse::Buffer { lease, .. } => lease,
            InputUse::Image { image, .. }
            | InputUse::Tracked { image, .. }
            | InputUse::SceneImage { image, .. } => &image.lease,
            InputUse::Eye { buffer, .. } | InputUse::SceneBuffer { buffer, .. } | InputUse::Feedback { buffer, .. } => &buffer.lease,
            InputUse::MountedSample { sample, .. } => sample.lease(),
            InputUse::StreamedSample { sample, .. } => sample.lease(),
            InputUse::Ring { slice, .. } => &slice.lease,
            InputUse::EmptyClassifierAux { .. } | InputUse::EmptyClassifierSample { .. }
            | InputUse::EmptyClassifierStorage { .. } | InputUse::EmptyClassifierBuffer { .. } => continue,
            InputUse::Planes { upload, .. } => {
                (rec.retain)(upload.clone())?;
                continue;
            }
            // The view owner also holds the ring slice (and its page lease).
            InputUse::RingTexel { texel, .. } => {
                (rec.retain)(texel.clone())?;
                continue;
            }
        };
        (rec.retain)(l.clone())?;
    }
    Ok(())
}
fn transition_inputs(
    rec: &mut Recording<'_>,
    image_base: usize,
    uses: &[InputUse],
    writes: &StorageWrites,
) -> Result<()> {
    for u in uses {
        match u {
            InputUse::Image {
                path,
                image,
                storage: true,
                write: true,
                ..
            } if writes.write_only.contains(path) => image.overwrite_on(rec, image_base)?,
            InputUse::Image {
                path,
                image,
                storage: true,
                write: true,
                dependency: None,
            } if writes.preserving.contains(path) => image.preserve_on(rec, image_base, path)?,
            InputUse::Image {
                image,
                storage,
                write,
                ..
            }
            | InputUse::Tracked {
                image,
                storage,
                write,
                ..
            }
            | InputUse::SceneImage {
                image,
                storage,
                write,
                ..
            } => image.use_on(rec, image_base, *storage, *write)?,
            // FrameRing flushes non-coherent ranges before submit. Its lease pins
            // actual bytes; implicit host-write submission visibility applies.
            InputUse::MountedSample { .. } => {} // already uploaded; never UNDEFINED-discard it
            InputUse::StreamedSample { sample, .. } => sample.apply(rec, image_base)?,
            InputUse::Ring { .. } | InputUse::RingTexel { .. } | InputUse::Planes { .. }
            | InputUse::EmptyClassifierAux { .. } | InputUse::EmptyClassifierSample { .. }
            | InputUse::EmptyClassifierStorage { .. } | InputUse::EmptyClassifierBuffer { .. } => {}
            InputUse::Buffer {
                span,
                buffer,
                write,
                ..
            } => buffer_barrier(rec, *buffer, span.offset, span.bytes, *write),
            InputUse::Eye { buffer, .. } | InputUse::SceneBuffer { buffer, .. } => {
                buffer_barrier(rec, buffer.buffer, buffer.offset, buffer.range, false)
            }
            InputUse::Feedback { buffer, .. } => {
                buffer_barrier(rec, buffer.buffer, buffer.offset, buffer.range, true)
            }
        }
    }
    Ok(())
}

/// Visibility for row 88's later read. The reader must still prove completion
/// and invalidate non-coherent mapped memory before touching the sample.
fn feedback_host_barrier(
    buffer: &crate::startup_reader_draws::BufferSlice,
) -> vk::BufferMemoryBarrier2<'static> {
    vk::BufferMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .src_access_mask(vk::AccessFlags2::SHADER_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::HOST)
        .dst_access_mask(vk::AccessFlags2::HOST_READ)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(buffer.buffer)
        .offset(buffer.offset)
        .size(buffer.range)
}

/// Conservative source includes every actual previous queue use and host
/// writes; destination is the precise compute storage read (and write) of
/// this dispatch, separate from any indirect-command read. No host readback.
fn buffer_barrier(
    rec: &mut Recording<'_>,
    buffer: vk::Buffer,
    offset: u64,
    size: u64,
    write: bool,
) {
    let barrier = vk::BufferMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS | vk::PipelineStageFlags2::HOST)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE | vk::AccessFlags2::HOST_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
        .dst_access_mask(
            vk::AccessFlags2::SHADER_READ
                | if write {
                    vk::AccessFlags2::SHADER_WRITE
                } else {
                    vk::AccessFlags2::empty()
                },
        )
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(buffer)
        .offset(offset)
        .size(size);
    unsafe {
        rec.device.cmd_pipeline_barrier2(
            rec.command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&[barrier]),
        )
    };
}

#[cfg(test)]
#[path = "cascade_record/tests.rs"]
mod tests;

#[cfg(test)]
mod classifier_scene_tests {
    use super::*;

    fn scene(handle: u64, hash: u32, base: u32, count: u32) -> InputUse {
        InputUse::SceneImage {
            path: ResourcePath::user(0, 0x3c0),
            hash,
            storage: false,
            write: false,
            image: ImageInput {
                engine_backing: handle,
                publication: NonZeroU64::new(1).unwrap(),
                image: vk::Image::from_raw(handle),
                view: vk::ImageView::from_raw(handle + 1),
                format: vk::Format::R16_UNORM,
                usage: vk::ImageUsageFlags::SAMPLED,
                range: vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .base_mip_level(base).level_count(count).layer_count(2),
                total_mips: 3,
                total_layers: 2,
                backing_extent: [64, 64],
                lease: Arc::new(()),
            },
        }
    }

    #[test]
    fn classifier_reports_all_missing_cells_and_resolved_peers_with_original_cause() {
        let classify = [scene(10, 0x8144_66D0, 0, 3)];
        let balance = [scene(10, 0xABCD_0001, 0, 1), scene(20, 0xABCD_0002, 1, 1)];
        let mut reads = Vec::new();
        let err = preflight_classifier_scenes(
            [
                (ShadowProgram::Classifier(ClassifierKernel::ClassifyTiles), classify.as_slice()),
                (ShadowProgram::Classifier(ClassifierKernel::BalanceCost), balance.as_slice()),
            ],
            |image| {
                reads.push(image.as_raw());
                if image.as_raw() == 20 {
                    bail!("tracker unavailable");
                }
                Ok(vec![
                    (0, 1, 0, 2, Some(vk::ImageLayout::GENERAL)),
                    (1, 1, 0, 1, None),
                    (1, 1, 1, 1, Some(vk::ImageLayout::UNDEFINED)),
                    (2, 1, 1, 1, Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)),
                ])
            },
        ).unwrap_err();
        assert_eq!(reads, [10, 20]);
        let message = err.to_string();
        let (failed, resolved) = message.split_once("resolved=[").unwrap();
        for expected in ["CS123", "814466D0", "R16_UNORM", "image=", "range=",
            "missing=[mip1/layer0,mip1/layer1,mip2/layer0]", "CS124", "ABCD0002", "tracker unavailable"]
        {
            assert!(failed.contains(expected), "{message}");
        }
        assert!(failed.contains(&ResourcePath::user(0, 0x3c0).key()));
        assert!(resolved.contains("ABCD0001"), "{message}");
        assert!(err.root_cause().to_string().contains("no tracked contents at mip1/layer0"));
    }

    #[test]
    fn classifier_validates_each_view_even_when_the_backing_is_tracked() -> Result<()> {
        let program = ShadowProgram::Classifier(ClassifierKernel::ClassifyTiles);
        let views = [scene(10, 1, 0, 3), scene(10, 2, 2, 2)];
        let tracked = |_| Ok(vec![(0, 3, 0, 2, Some(vk::ImageLayout::GENERAL))]);
        preflight_classifier_scenes([(program, &views[..1])], tracked)?;
        let err = preflight_classifier_scenes([(program, views.as_slice())], tracked).unwrap_err();
        assert!(err.root_cause().to_string().contains("range is not normalized"));
        Ok(())
    }
}

#[cfg(test)]
mod tile_alias_tests {
    use super::*;

    fn aliases() -> (ImageInput, ImageInput) {
        let writable = ImageInput {
            engine_backing: 0x40,
            publication: NonZeroU64::new(3).unwrap(),
            image: vk::Image::from_raw(31),
            view: vk::ImageView::from_raw(32),
            format: vk::Format::R16_UNORM,
            usage: vk::ImageUsageFlags::STORAGE,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
            total_mips: 3,
            total_layers: 2,
            backing_extent: [512, 2048],
            lease: Arc::new(()),
        };
        let sampled = ImageInput {
            view: vk::ImageView::from_raw(33),
            usage: vk::ImageUsageFlags::SAMPLED,
            ..writable.clone()
        };
        (writable, sampled)
    }

    #[test]
    fn different_views_must_cover_the_exact_written_range_after_reveal() -> Result<()> {
        let (writable, sampled) = aliases();
        validate_tile_alias(&writable, &sampled)?;
        for range in [sampled.range.level_count(2), sampled.range.layer_count(2)] {
            let broader = ImageInput { range, ..sampled.clone() };
            validate_resolve_alias(&writable, &broader)?;
            assert!(validate_tile_alias(&writable, &broader).is_err());
        }
        Ok(())
    }

    #[test]
    fn requires_matching_backing_publication_dimensions_and_effective_usage() {
        let (writable, sampled) = aliases();
        for bad in [
            ImageInput { engine_backing: 0x41, ..sampled.clone() },
            ImageInput { image: vk::Image::from_raw(34), ..sampled.clone() },
            ImageInput { publication: NonZeroU64::new(4).unwrap(), ..sampled.clone() },
            ImageInput { total_mips: 4, ..sampled.clone() },
            ImageInput { total_layers: 3, ..sampled.clone() },
            ImageInput { usage: vk::ImageUsageFlags::STORAGE, ..sampled.clone() },
        ] {
            assert!(validate_tile_alias(&writable, &bad).is_err());
        }
        assert!(validate_tile_alias(&sampled, &sampled).is_err());
    }
}
