//! Published scene target registry: one lock per published scene resource and the regular targets.
use sv_vkcore::startup_scene_mips::SceneMipChain;
use crate::startup_regular_targets::RegularTarget;
use sv_vkcore::startup_targets::{
    AttachmentBinding, PackedSceneTarget, SceneAttachment, SceneColorTarget, SceneTargetBatch,
};
use sv_vkcore::vk_buffers::OwnedBuffer;
use ash::vk;
use std::sync::{Arc, Mutex, OnceLock};

pub static SCENE_COLOR: Mutex<Option<Box<PublishedSceneColor>>> = Mutex::new(None);

pub static SCENE_TARGETS: Mutex<[Option<Box<PublishedSceneTarget>>; 27]> =
    Mutex::new([const { None }; 27]);

pub static SCENE_MIPS: Mutex<[Option<Box<SceneMipChain>>; 5]> = Mutex::new([const { None }; 5]);

pub static SCENE_RW_MIPS: Mutex<(Option<Arc<SceneMipChain>>, [usize; 3])> =
    Mutex::new((None, [0; 3]));

/// Lease one exact storage view under the same lock as publication and
/// retirement. The sampled backing token is never a writable descriptor.
pub fn acquire_writable_scene_mip(token: usize) -> anyhow::Result<Option<(Arc<SceneMipChain>, u32)>> {
    let owner = SCENE_RW_MIPS.lock().map_err(|_| anyhow::anyhow!("scene mip owner poisoned"))?;
    let (root, tokens) = &*owner;
    let Some(chain) = root else {
        anyhow::ensure!(*tokens == [0; 3], "stale writable scene mip tokens");
        return Ok(None);
    };
    anyhow::ensure!(*tokens == chain.writable_publication()?, "foreign writable scene mip publication");
    Ok(tokens[1..].iter().position(|&cell| cell == token)
        .map(|level| (Arc::clone(chain), level as u32)))
}

pub static SCENE_ATTACHMENTS: Mutex<[Option<PublishedSceneAttachment>; 17]> =
    Mutex::new([const { None }; 17]);

pub const SCENE_DIMENSION_BYTES: usize = 6 * 0x20;

pub static SCENE_DIMENSIONS: Mutex<Option<PublishedSceneDimensions>> = Mutex::new(None);

pub static SCENE_STORAGE: Mutex<Option<PublishedSceneStorage>> = Mutex::new(None);

pub static REGULAR_TARGETS: Mutex<[Option<RegularTarget>; 2]> = Mutex::new([None, None]);

pub struct PublishedSceneDimensions {
    pub generation: u64,
    pub bytes: [u8; SCENE_DIMENSION_BYTES],
    pub buffer: OwnedBuffer,
}

pub struct PublishedSceneStorage {
    pub generation: u64,
    pub count: u32,
    /// Shared with recordings that bind it (MV-08 668CBC76); retirement drops the
    /// registry reference, a recording keeps its lease until its completion.
    pub _buffer: Arc<OwnedBuffer>,
    pub binding: vk::DescriptorBufferInfo,
    pub publication: [usize; 2],
}

pub struct PublishedSceneAttachment {
    pub generation: u64,
    pub fields: [u8; 14],
    /// Shared with regular selections that leased it (`regular_target`);
    /// retirement drops the registry reference, a recording keeps its lease.
    pub target: Arc<SceneAttachment>,
    regular: OnceLock<RegularTarget>,
}

impl PublishedSceneAttachment {
    pub fn new(generation: u64, fields: [u8; 14], target: SceneAttachment) -> Self {
        Self { generation, fields, target: Arc::new(target), regular: OnceLock::new() }
    }

    /// Exclusive access for one-time initialization (the depth aliases at
    /// ELF 0x0423901A) before any recording has leased the image.
    pub fn target_mut(&mut self) -> anyhow::Result<&mut SceneAttachment> {
        anyhow::ensure!(self.regular.get().is_none(), "scene attachment already leased by a regular selection");
        Arc::get_mut(&mut self.target)
            .ok_or_else(|| anyhow::anyhow!("scene attachment is shared and cannot be reinitialized"))
    }

    /// The single regular-selection record for this published image (r33-z1: mode-1 tail
    /// depth `[0BF1A5C8]` / `[0BF1A428]`). One record per image keeps one access history.
    pub fn regular_target(&self) -> RegularTarget {
        self.regular.get_or_init(|| RegularTarget::from_scene(Arc::clone(&self.target))).clone()
    }
}

pub struct PublishedSceneTarget {
    pub output_generation: u64,
    pub inputs: ([u8; 14], u32, [u32; 4], u32),
    pub publication: [usize; 3],
    pub target: Arc<SceneTargetBatch>,
    // Never derived from a recycled address or the output generation.
    resource_publication: std::num::NonZeroU64,
}

static NEXT_SCENE_PUBLICATION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(1);

fn next_scene_publication() -> anyhow::Result<std::num::NonZeroU64> {
    use std::sync::atomic::Ordering;
    let value = NEXT_SCENE_PUBLICATION
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
        .map_err(|_| anyhow::anyhow!("scene publication identity exhausted"))?;
    std::num::NonZeroU64::new(value)
        .ok_or_else(|| anyhow::anyhow!("zero scene publication identity"))
}

impl PublishedSceneTarget {
    pub fn new(
        output_generation: u64,
        inputs: ([u8; 14], u32, [u32; 4], u32),
        publication: [usize; 3],
        target: Arc<SceneTargetBatch>,
    ) -> anyhow::Result<Self> {
        anyhow::ensure!(output_generation != 0, "zero scene output generation");
        Ok(Self { output_generation, inputs, publication, target,
            resource_publication: next_scene_publication()? })
    }

    pub fn resource_publication(&self) -> std::num::NonZeroU64 {
        self.resource_publication
    }
}

/// Allocation/selection identity, NOT a content-ready or completion receipt.
/// The consuming frame snapshot retains this exact value; it must not substitute
/// a later acquisition's selection, even when the allocation has not changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene13SourceIdentity {
    pub owner_index: usize,
    pub output_generation: std::num::NonZeroU64,
    pub resource_publication: std::num::NonZeroU64,
    pub source_selection_publication: std::num::NonZeroU64,
    pub primary_token: usize,
    pub storage_token: usize,
}

/// Copied facts of the actual owner13 view. Effective view usage is distinct
/// from backing usage (the primary is NOT storage-capable). Both roles share
/// `backing_identity`, image and range, hence one image-access history.
#[derive(Clone, Copy, Debug)]
pub struct Scene13SourceView {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    pub range: vk::ImageSubresourceRange,
    pub samples: vk::SampleCountFlags,
    pub effective_usage: vk::ImageUsageFlags,
    pub backing_usage: vk::ImageUsageFlags,
    pub backing_identity: std::num::NonZeroU64,
}

/// One coherent registry acquisition, including the SAME Arc as the two views.
/// Retain this (or `lease()`) before encoding and through real GPU completion.
/// Logical unpublication does not revoke already encoded work. No content is
/// initialized here: CS280's actual writer/tracker supplies content/dependencies.
#[derive(Clone)]
pub struct Scene13SourceLease {
    identity: Scene13SourceIdentity,
    primary: Scene13SourceView,
    storage: Scene13SourceView,
    target: Arc<SceneTargetBatch>,
}

impl Scene13SourceLease {
    pub fn identity(&self) -> Scene13SourceIdentity { self.identity }
    pub fn primary(&self) -> &Scene13SourceView { &self.primary }
    pub fn storage(&self) -> &Scene13SourceView { &self.storage }
    pub fn lease(&self) -> Arc<SceneTargetBatch> { Arc::clone(&self.target) }
}

fn check_scene13_identity(
    captured: Scene13SourceIdentity,
    expected: Scene13SourceIdentity,
    output_generation: u64,
    resource_publication: std::num::NonZeroU64,
    publication: [usize; 3],
) -> anyhow::Result<()> {
    anyhow::ensure!(captured == expected && expected.owner_index == 13,
        "scene13 source selection/owner mismatch");
    anyhow::ensure!(expected.output_generation.get() == output_generation
        && expected.resource_publication == resource_publication
        && publication == [expected.primary_token, expected.storage_token, 0],
        "scene13 source publication retired or replaced");
    Ok(())
}

fn check_scene13_views(primary: &Scene13SourceView, storage: &Scene13SourceView) -> anyhow::Result<()> {
    anyhow::ensure!(primary.image != vk::Image::null()
        && primary.view != vk::ImageView::null() && storage.view != vk::ImageView::null()
        && primary.view != storage.view && primary.image == storage.image
        && primary.backing_identity == storage.backing_identity,
        "scene13 primary/storage do not share the published backing");
    for (view, usage) in [(primary, vk::ImageUsageFlags::SAMPLED),
                          (storage, vk::ImageUsageFlags::STORAGE)] {
        let r = view.range;
        anyhow::ensure!(view.format == vk::Format::R32_SFLOAT
            && view.samples == vk::SampleCountFlags::TYPE_1
            && view.extent == primary.extent && view.extent.width != 0 && view.extent.height != 0
            && r.aspect_mask == vk::ImageAspectFlags::COLOR && r.base_mip_level == 0
            && r.level_count == 1 && r.base_array_layer == 0 && r.layer_count == 1
            && view.effective_usage == usage
            && view.backing_usage == (vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE),
            "scene13 source view shape/effective usage mismatch");
    }
    Ok(())
}

/// Acquire only the real owner13; no guest-cell re-resolution, duplicate image,
/// console index, constant upload, clear, content claim or GPU command is made.
/// Call within the normal startup/device lifetime; all leases must be released
/// after GPU completion and before device destruction (as for SceneTargetBatch).
pub fn acquire_scene13_source(output_generation: std::num::NonZeroU64) -> anyhow::Result<Scene13SourceLease> {
    use anyhow::Context;
    let owners = SCENE_TARGETS.lock().map_err(|_| anyhow::anyhow!("scene owners poisoned"))?;
    let owner = owners[13].as_ref().context("scene13 source unpublished")?;
    anyhow::ensure!(owner.output_generation == output_generation.get(), "scene13 output generation mismatch");
    let (fields, usage, clear, scalar) = owner.inputs;
    // SceneTarget::describe/create fixes effective view usage for this exact
    // recipe. AttachmentBinding omits usage; do not pretend backing usage is it.
    anyhow::ensure!(fields[4..14] == [1, 0, 1, 0x29, 0xff, 0, 1, 0, 0, 0x10]
        && usage == 0x88 && clear == [0; 4] && scalar == 0,
        "scene13 owner recipe mismatch");
    anyhow::ensure!(owner.target.targets().len() == 1, "scene13 batch shape mismatch");
    let target = &owner.target.targets()[0];
    let p = target.primary();
    let s = target.companion();
    anyhow::ensure!(owner.publication == [p.title, s.title, 0], "scene13 primary/storage publication mismatch");
    let facts = |b: sv_vkcore::vk_targets::AttachmentBinding<'_>, effective_usage| Scene13SourceView {
        image: *b.image, view: *b.view, format: b.format, extent: b.extent,
        range: b.range, samples: b.samples, effective_usage,
        backing_usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
        backing_identity: owner.resource_publication,
    };
    let primary = facts(p, vk::ImageUsageFlags::SAMPLED);
    let storage = facts(s, vk::ImageUsageFlags::STORAGE);
    anyhow::ensure!(primary.extent == scene_extent(&fields), "scene13 producer extent mismatch");
    check_scene13_views(&primary, &storage)?;
    let identity = Scene13SourceIdentity {
        owner_index: 13, output_generation,
        resource_publication: owner.resource_publication,
        source_selection_publication: next_scene_publication()?,
        primary_token: owner.publication[0], storage_token: owner.publication[1],
    };
    Ok(Scene13SourceLease { identity, primary, storage, target: Arc::clone(&owner.target) })
}

/// Pre-encoding admission against the consuming snapshot AND current logical
/// publication. A stale snapshot cannot reacquire an old publication after
/// retirement/address reuse. Existing recordings keep their Arc, not this check,
/// through completion. Caller must separately prove content and order writes.
pub fn validate_scene13_source(source: &Scene13SourceLease, expected: Scene13SourceIdentity) -> anyhow::Result<()> {
    use anyhow::Context;
    let owners = SCENE_TARGETS.lock().map_err(|_| anyhow::anyhow!("scene owners poisoned"))?;
    let owner = owners[13].as_ref().context("scene13 source unpublished")?;
    check_scene13_identity(source.identity, expected, owner.output_generation,
        owner.resource_publication, owner.publication)?;
    anyhow::ensure!(Arc::ptr_eq(&source.target, &owner.target), "scene13 owner lease mismatch");
    Ok(())
}

#[cfg(test)]
#[path = "startup_scene_source13_tests.rs"]
mod source13_tests;

/// Engine vtable addresses shared by the packed and RGBA16F scene objects.
/// ELF VAs from the stock constructors: backing `0A398C50` (texfamily backing,
/// 01BC7E10/01BCBCD0), aux colour view `0A398CF8` (BuildAuxiliaryColorTargetView
/// 01BC71C0), inline sampled view `0A398DE0` (01BCA490), same-backing texture
/// view `0A295F50` (ConstructTextureViewOfExistingBacking 01BC9780).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackedVtables {
    pub backing: usize,
    pub color_view: usize,
    pub sampled_view: usize,
    pub companion_view: usize,
}

impl PackedVtables {
    pub fn elf() -> [usize; 4] {
        [0x0a39_8c50, 0x0a39_8cf8, (sv_core::sym!("RetailTextureSampledAuxiliaryVtable") as _), 0x0a29_5f50]
    }

    /// `image` is the PE base; PE RVA = ELF VA + 0x10000.
    pub fn from_image(image: usize) -> Self {
        let [backing, color_view, sampled_view, companion_view] =
            Self::elf().map(|elf| image + 0x10000 + elf);
        Self { backing, color_view, sampled_view, companion_view }
    }
}

fn put<T: Copy>(bytes: &mut [u8], offset: usize, value: T) {
    let size = std::mem::size_of::<T>();
    assert!(offset + size <= bytes.len());
    // SAFETY: bounds checked above; plain-data store into a byte buffer.
    unsafe { bytes.as_mut_ptr().add(offset).cast::<T>().write_unaligned(value) };
}

/// Subresource bits of a render-target view request covering the whole of a
/// one-mip, one-layer image: texfamily `view_bits` (IDA 8517230) returns the
/// all-ones "whole resource" pair, which is also the constructor's initial value.
const WHOLE_LO: u32 = 0xffff_ffff;
const WHOLE_HI: u16 = 0xffff;

/// CPU shape of an engine texture-view record (+0x00 vptr, +0x08 backing,
/// +0x10 type word, +0x12 mip byte/flag, +0x13 format, +0x18/+0x1C subresource
/// bits, +0x20.. console descriptor/register body). The body stays null: it is
/// where the console slots live, and the native resource is keyed by this
/// record's address in [`PACKED_SCENE`] or [`SCENE_COLOR`].
#[repr(C, align(16))]
pub struct PackedSceneRecord {
    bytes: [u8; PackedSceneRecord::SIZE],
}

impl PackedSceneRecord {
    pub const SIZE: usize = 0x40;
    pub const BACKING: usize = 0x08;
    pub const TYPE_WORD: usize = 0x10;
    pub const MIP_FLAGS: usize = 0x12;
    pub const FORMAT: usize = 0x13;
    pub const RANGE_LO: usize = 0x18;
    pub const RANGE_HI: usize = 0x1c;
    pub const BODY: usize = 0x20;

    /// Aux colour view (`BuildAuxiliaryColorTargetView`): type word 1, mip byte
    /// `(2*mip & 0x1E) | 1` with mip 0, format byte from the request, whole-resource bits.
    fn colour_view(vtable: usize, backing: usize, format: u8) -> Box<Self> {
        let mut bytes = [0u8; Self::SIZE];
        put(&mut bytes, 0, vtable);
        put(&mut bytes, Self::BACKING, backing);
        put(&mut bytes, Self::TYPE_WORD, 1u16);
        put(&mut bytes, Self::MIP_FLAGS, 1u8);
        put(&mut bytes, Self::FORMAT, format);
        put(&mut bytes, Self::RANGE_LO, WHOLE_LO);
        put(&mut bytes, Self::RANGE_HI, WHOLE_HI);
        Box::new(Self { bytes })
    }

    /// Same-backing 2D view (`ConstructTextureViewOfExistingBacking`). Inference:
    /// type word and range follow the inline sampled view (2D, one layer); the
    /// fields are not read by any reader reached with a null registry id.
    fn same_backing_view(vtable: usize, backing: usize) -> Box<Self> {
        let mut bytes = [0u8; Self::SIZE];
        put(&mut bytes, 0, vtable);
        put(&mut bytes, Self::BACKING, backing);
        put(&mut bytes, Self::TYPE_WORD, 0x0241u16);
        put(&mut bytes, Self::MIP_FLAGS, WHOLE_LO);
        put(&mut bytes, 0x16, WHOLE_HI);
        Box::new(Self { bytes })
    }

    pub fn address(&self) -> usize {
        std::ptr::from_ref(self).addr()
    }

    pub fn bytes(&self) -> &[u8; Self::SIZE] {
        &self.bytes
    }
}

/// CPU backing object (stock 0x80 bytes: 0x60 backing + inline 0x20 sampled view,
/// created with usage flag 8) in the texfamily shape. Console metadata
/// (`+0x5A/+0x5C` fast-clear state, `+0x12` registry id, `+0x48` tiling pointer,
/// `+0x30` tag chain) stays zero, which is what skips the console arms of
/// PrepareSelectedRenderTargets (`+0x5A & 0x3FFFFF0`, `+0x5C >= 0x400`),
/// RecordResourceAccessBookkeeping (id 0) and the transient-chain walk.
#[repr(C, align(16))]
pub struct PackedSceneBacking {
    bytes: [u8; PackedSceneBacking::SIZE],
}

impl PackedSceneBacking {
    pub const SIZE: usize = 0x80;
    pub const ELEMENTS: usize = 0x08;
    pub const BYTES_PER_ELEMENT: usize = 0x0c;
    pub const FLAGS: usize = 0x0e;
    pub const KIND: usize = 0x10;
    pub const REGISTRY_ID: usize = 0x12;
    pub const SAMPLED_VIEW: usize = 0x28;
    pub const DESC_A: usize = 0x38; // w, h, layers, kind (desc[0..8])
    pub const DESC_B: usize = 0x3e; // kind, format, layout, sample mode, mips (desc[6..14])
    pub const REFCOUNT: usize = 0x46;
    pub const FAST_CLEAR_META: usize = 0x5a;
    pub const FAST_CLEAR_SIZE: usize = 0x5c;
    pub const INLINE_SAMPLED: usize = 0x60;

    fn new(vtables: &PackedVtables, fields: &[u8; 14], flags: u16, bytes_per_texel: u16) -> Box<Self> {
        let mut backing = Box::new(Self { bytes: [0; Self::SIZE] });
        let at = backing.address();
        let width = u32::from(u16::from_le_bytes([fields[0], fields[1]]));
        let height = u32::from(u16::from_le_bytes([fields[2], fields[3]]));
        let layers = u32::from(u16::from_le_bytes([fields[4], fields[5]])).max(1);
        let b = &mut backing.bytes;
        put(b, 0, vtables.backing);
        // Linear texel count (texfamily `linear_elements`, one mip); inferred substitute
        // for the console tiled size.
        put(b, Self::ELEMENTS, width * height * layers);
        put(b, Self::BYTES_PER_ELEMENT, bytes_per_texel);
        put(b, Self::FLAGS, flags);
        put(b, Self::KIND, 2432u16);
        put(b, Self::SAMPLED_VIEW, at + Self::INLINE_SAMPLED);
        b[Self::DESC_A..Self::DESC_A + 8].copy_from_slice(&fields[0..8]);
        b[Self::DESC_B..Self::DESC_B + 8].copy_from_slice(&fields[6..14]);
        // Base reference plus the primary and companion views that hold it.
        put(b, Self::REFCOUNT, 3u16);
        put(b, 80, u32::MAX);
        // Inline sampled view (texfamily aux record): 2D, one layer, whole resource.
        let v = Self::INLINE_SAMPLED;
        put(b, v, vtables.sampled_view);
        put(b, v + 8, at);
        put(b, v + 0x10, 0x0241u16);
        put(b, v + 0x12, WHOLE_LO);
        put(b, v + 0x16, WHOLE_HI);
        backing
    }

    pub fn address(&self) -> usize {
        std::ptr::from_ref(self).addr()
    }

    pub fn sampled_view_address(&self) -> usize {
        self.address() + Self::INLINE_SAMPLED
    }

    pub fn bytes(&self) -> &[u8; Self::SIZE] {
        &self.bytes
    }
}

/// Both producers construct the backing, mip-zero colour view and companion
/// with 01BC7E10, 01BC71C0 and 01BC9780. Box each object before linking it.
fn scene_records(
    vtables: &PackedVtables,
    fields: &[u8; 14],
    flags: u16,
    bytes_per_texel: u16,
) -> (Box<PackedSceneBacking>, Box<PackedSceneRecord>, Box<PackedSceneRecord>) {
    let backing = PackedSceneBacking::new(vtables, fields, flags, bytes_per_texel);
    let primary = PackedSceneRecord::colour_view(vtables.color_view, backing.address(), fields[7]);
    let companion = PackedSceneRecord::same_backing_view(vtables.companion_view, backing.address());
    (backing, primary, companion)
}

/// Which engine object of the packed scene an address names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackedPart {
    /// Colour attachment record published at `0BF1A400`.
    Primary,
    /// Inline sampled view at backing+0x28/+0x60 (what 931DF9 copies into the sampled slot).
    Sampled,
    /// Writable same-backing view published at `0BF1A408`.
    Companion,
}

/// Native owner behind ELF 0x0BF1A400 / 0x0BF1A408. `publication` is
/// `[primary record, writable companion record]`; the title's producer thunk
/// reads it as `[rax]` and `[rax+8]`.
pub struct PublishedPackedScene {
    pub output_generation: u64,
    pub inputs: ([u8; 14], u32, [u32; 4], u32),
    pub publication: [usize; 2],
    /// Shared with recordings that retained a binding; retire refuses while any is out.
    pub target: Arc<PackedSceneTarget>,
    pub backing: Box<PackedSceneBacking>,
    pub primary: Box<PackedSceneRecord>,
    pub companion: Box<PackedSceneRecord>,
}

impl PublishedPackedScene {
    const BYTES_PER_TEXEL: u16 = 2; // 0x56, A1R5G5B5

    pub fn new(
        output_generation: u64,
        inputs: ([u8; 14], u32, [u32; 4], u32),
        target: PackedSceneTarget,
        vtables: &PackedVtables,
    ) -> Box<Self> {
        let (backing, primary, companion) =
            scene_records(vtables, &inputs.0, inputs.1 as u16, Self::BYTES_PER_TEXEL);
        let publication = [primary.address(), companion.address()];
        Box::new(Self {
            output_generation,
            inputs,
            publication,
            target: Arc::new(target),
            backing,
            primary,
            companion,
        })
    }

    pub fn publication_address(&self) -> usize {
        std::ptr::from_ref(&self.publication).addr()
    }

    pub fn part_of(&self, address: usize) -> Option<PackedPart> {
        if address == self.primary.address() {
            Some(PackedPart::Primary)
        } else if address == self.backing.sampled_view_address() {
            Some(PackedPart::Sampled)
        } else if address == self.companion.address() {
            Some(PackedPart::Companion)
        } else {
            None
        }
    }

    pub fn identities(&self) -> [usize; 3] {
        [self.primary.address(), self.backing.sampled_view_address(), self.companion.address()]
    }

    /// Retire the title-visible objects. Stale table entries must trap by identity, never
    /// read freed or reused memory, so the small CPU objects are kept (leaked) and their
    /// addresses recorded in [`PACKED_RETIRED`]. Recordings that already retained a binding
    /// keep the Vulkan target alive through its `Arc` until they release it, so GPU use is
    /// never cut short; the target drops with its last lease.
    /// Call with [`PACKED_SCENE`] held (lock order: PACKED_SCENE, then PACKED_RETIRED).
    pub fn retire(self: Box<Self>) {
        let identities = self.identities();
        if let Ok(mut retired) = PACKED_RETIRED.lock() {
            retired.extend(identities);
        }
        let PublishedPackedScene { target, backing, primary, companion, .. } = *self;
        drop(target);
        Box::leak(backing);
        Box::leak(primary);
        Box::leak(companion);
    }
}

/// One lock, leaf-level: never held across an engine call or while taking any
/// other registry lock, and Vulkan objects are created before it is taken.
pub static PACKED_SCENE: Mutex<Option<Box<PublishedPackedScene>>> = Mutex::new(None);

/// Identities of retired packed scene objects (never reused: the CPU objects are leaked).
pub static PACKED_RETIRED: Mutex<Vec<usize>> = Mutex::new(Vec::new());

/// A packed scene object resolved by identity, with the lease a recording retains.
pub struct PackedLease {
    pub part: PackedPart,
    pub target: Arc<PackedSceneTarget>,
    /// Backing flags word (+0x0E); `& 0x60` = creation clear requested.
    pub flags: u16,
}

pub enum PackedLookup {
    /// Not a packed scene address.
    Unknown,
    Live(PackedLease),
    /// Identity of a retired packed scene: a stale reader.
    Retired,
}

/// Resolve a record address by identity only (no guest memory is read).
pub fn lookup_packed(address: usize) -> anyhow::Result<PackedLookup> {
    {
        let owner = PACKED_SCENE.lock().map_err(|_| anyhow::anyhow!("packed scene owner lock poisoned"))?;
        if let Some(owner) = owner.as_ref() {
            if let Some(part) = owner.part_of(address) {
                return Ok(PackedLookup::Live(PackedLease {
                    part,
                    target: owner.target.clone(),
                    flags: owner.inputs.1 as u16,
                }));
            }
        }
    }
    let retired = PACKED_RETIRED.lock().map_err(|_| anyhow::anyhow!("packed scene retired lock poisoned"))?;
    Ok(if retired.contains(&address) { PackedLookup::Retired } else { PackedLookup::Unknown })
}

pub struct PublishedSceneColor {
    pub output_generation: u64,
    // Both views share this allocation identity across a recording's leases.
    resource_publication: std::num::NonZeroU64,
    pub inputs: ([u8; 14], u32, [u32; 4]),
    /// Shared with recordings that retained a binding (range-81 colour); the image and views
    /// live until the last lease drops.
    targets: Arc<SceneColorTarget>,
    pub backing: Box<PackedSceneBacking>,
    pub primary: Box<PackedSceneRecord>,
    pub companion: Box<PackedSceneRecord>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct SceneColorPublication {
    pub attachment: usize,
    pub companion: usize,
}

impl PublishedSceneColor {
    const BYTES_PER_TEXEL: u16 = 8; // 0x0A, R16G16B16A16_SFLOAT

    pub fn new(
        output_generation: u64,
        inputs: ([u8; 14], u32, [u32; 4]),
        targets: SceneColorTarget,
        vtables: &PackedVtables,
    ) -> anyhow::Result<Box<Self>> {
        anyhow::ensure!(output_generation != 0, "zero scene color output generation");
        // SceneColorTarget::create already validated the exact format, mip
        // count and 0x1A8 usage of the description passed to this producer.
        let (backing, primary, companion) =
            scene_records(vtables, &inputs.0, inputs.1 as u16, Self::BYTES_PER_TEXEL);
        Ok(Box::new(Self { output_generation, inputs, targets: Arc::new(targets), backing, primary, companion,
            resource_publication: next_scene_publication()? }))
    }

    pub fn resource_publication(&self) -> std::num::NonZeroU64 {
        self.resource_publication
    }

    pub fn color(&self) -> AttachmentBinding<'_> {
        AttachmentBinding { title: self.primary.address(), ..self.targets.color() }
    }

    pub fn companion(&self) -> AttachmentBinding<'_> {
        AttachmentBinding { title: self.companion.address(), ..self.targets.companion() }
    }

    pub fn publication(&self) -> SceneColorPublication {
        SceneColorPublication {
            attachment: self.color().title,
            companion: self.companion().title,
        }
    }
    /// The lease a recording retains to keep the image and both views alive.
    pub fn lease(&self) -> Arc<SceneColorTarget> {
        self.targets.clone()
    }

    pub fn image_usage(&self) -> vk::ImageUsageFlags {
        self.targets.image_usage()
    }
}

/// The scene colour primary resolved by identity, with the lease a recording retains.
pub struct SceneColorLease {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    pub range: vk::ImageSubresourceRange,
    pub usage: vk::ImageUsageFlags,
    pub target: Arc<SceneColorTarget>,
}

/// Resolve the scene colour primary record address by identity only (no guest memory is read).
/// `None` for any other address, including the writable companion.
pub fn lookup_scene_color(address: usize) -> anyhow::Result<Option<SceneColorLease>> {
    let owner = SCENE_COLOR.lock().map_err(|_| anyhow::anyhow!("scene color owner lock poisoned"))?;
    Ok(owner.as_ref().and_then(|owner| {
        let publication = owner.publication();
        (address != 0 && address == publication.attachment).then(|| {
            let color = owner.color();
            SceneColorLease {
                image: *color.image,
                view: *color.view,
                format: color.format,
                extent: color.extent,
                range: color.range,
                usage: owner.image_usage(),
                target: owner.lease(),
            }
        })
    }))
}

pub fn scene_extent(fields: &[u8; 14]) -> vk::Extent2D {
    vk::Extent2D {
        width: u32::from(u16::from_le_bytes([fields[0], fields[1]])),
        height: u32::from(u16::from_le_bytes([fields[2], fields[3]])),
    }
}

#[cfg(test)]
mod packed_tests {
    //! Publishes the packed tinted-shadow target for producer site 0x04247561
    //! (PE RVA, ELF 0x04237561) and replays, over the published bytes only, the
    //! field reads of every stock reader of ELF 0x0BF1A400 (see
    //! `target/handoff-r19-a.md` for the reader table).
    use super::*;
    use crate::startup_scene_retire::retire_startup_scene_group;
    use anyhow::{Context, Result};
    use std::mem::{offset_of, size_of};
    use sv_vkcore::startup_targets::{StartupClear, TitleAttachmentDesc};

    static PRIMARY_CELL: std::sync::LazyLock<usize> =
    std::sync::LazyLock::new(|| (sv_core::sym!("RetailPackedSceneColorPrimary") as _));
    static COMPANION_CELL: std::sync::LazyLock<usize> =
    std::sync::LazyLock::new(|| (sv_core::sym!("RetailPackedSceneColorWritableCompanion") as _));

    unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
        unsafe { ((base + offset) as *const T).read_unaligned() }
    }

    fn description_fields() -> [u8; 14] {
        // ELF 04237500..0423755C: 2560x1440, one layer, kind 1, format 0x56, layout 0xFF, one mip.
        let mut fields = [0u8; 14];
        fields[0..2].copy_from_slice(&2560u16.to_le_bytes());
        fields[2..4].copy_from_slice(&1440u16.to_le_bytes());
        fields[4..6].copy_from_slice(&1u16.to_le_bytes());
        fields[6..10].copy_from_slice(&0x00ff_5601u32.to_le_bytes());
        fields[10] = 1;
        fields
    }

    const VTABLES: PackedVtables = PackedVtables {
        backing: 0x1000_0000,
        color_view: 0x1000_0100,
        sampled_view: 0x1000_0200,
        companion_view: 0x1000_0300,
    };

    #[test]
    fn scene_color_cpu_records_serve_common_frame_extent_reads() {
        let mut fields = description_fields();
        fields[7] = 0x0a;
        fields[13] = 0x10;
        let (backing, primary, companion) =
            scene_records(&VTABLES, &fields, 0x1a8, PublishedSceneColor::BYTES_PER_TEXEL);
        let view = primary.address();
        assert_ne!(view, companion.address());
        unsafe {
            // 01325CA2..01325CA9: view+8 supplies RCX for the width read.
            let shared = read::<usize>(view, 8);
            assert_eq!(shared, backing.address());
            assert_eq!(read::<usize>(companion.address(), 8), shared);
            let mip = (read::<u8>(view, 0x12) >> 1) & 0xf;
            assert_eq!(mip, 0);
            assert_eq!(read::<u16>(shared, 0x38) >> mip, 2560);
            assert_eq!(read::<u16>(shared, 0x3a) >> mip, 1440);
            assert_eq!(read::<u8>(view, 0x13), 0x0a);
            assert_eq!(read::<u16>(shared, PackedSceneBacking::BYTES_PER_ELEMENT), 8);
            assert_eq!(read::<u16>(shared, PackedSceneBacking::FLAGS), 0x1a8);
            assert_eq!(read::<[u8; 14]>(shared, PackedSceneBacking::DESC_A), fields);
            let sampled = read::<usize>(shared, PackedSceneBacking::SAMPLED_VIEW);
            assert_eq!(sampled, backing.sampled_view_address());
            assert_eq!(read::<usize>(sampled, 8), shared);
            assert_eq!(read::<usize>(sampled, 0x18), 0);
        }
        for record in [primary, companion] {
            assert!(record.bytes()[PackedSceneRecord::BODY..].iter().all(|&b| b == 0));
        }
    }

    /// Replays, over the CPU objects only, the field reads of every stock consumer of the
    /// published record and of the colour-target table cache (ELF VAs; r19-c handoff table).
    #[test]
    fn cpu_objects_serve_every_walked_reader() {
        assert_eq!(size_of::<PackedSceneRecord>(), PackedSceneRecord::SIZE);
        assert_eq!(size_of::<PackedSceneBacking>(), PackedSceneBacking::SIZE);
        let fields = description_fields();
        let (backing, primary, companion) =
            scene_records(&VTABLES, &fields, 0xa8, PublishedPackedScene::BYTES_PER_TEXEL);
        let (b, p, c) = (backing.address(), primary.address(), companion.address());
        unsafe {
            assert_eq!(read::<u16>(b, PackedSceneBacking::BYTES_PER_ELEMENT), 2);
            assert_eq!(read::<u16>(b, PackedSceneBacking::FLAGS), 0xa8);
            // 2F318EF / 2F31983 / sub_11EBD40 cache / 4237595 / 22EDEBB / 3855208: +0x13.
            assert_eq!(read::<u8>(p, 0x13), 0x56);
            // Every reader of record+8 reaches a real CPU backing, not null.
            assert_eq!(read::<usize>(p, 0x08), b);
            assert_eq!(read::<usize>(c, 0x08), b);
            // 1989580 (PrepareSelectedRenderTargets, per selected colour slot): `[rec+8]+0x5C
            // >= 0x400` and `+0x5A & 0x3FFFFF0` are the console fast-clear arms; both zero.
            assert!(read::<u32>(b, PackedSceneBacking::FAST_CLEAR_SIZE) < 0x400);
            assert_eq!(read::<u32>(b, PackedSceneBacking::FAST_CLEAR_META) & 0x03ff_fff0, 0);
            // RecordResourceAccessBookkeeping gates (1989580, 227890, 36B3F42, 36B6450):
            // `u16(backing+0x12) - 1 < word_E7BBC50` is false for id 0.
            assert_eq!(read::<u16>(b, PackedSceneBacking::REGISTRY_ID), 0);
            assert!(read::<u16>(b, PackedSceneBacking::REGISTRY_ID).wrapping_sub(1) == u16::MAX);
            // sub_11EBD40 slot-0 extent (11EBE7E..11EBEA3 / LABEL_23): u16 +0x38/+0x3A, mip from
            // (rec+0x12 >> 1) & 0xF, sample byte +0x41 (LABEL_27).
            assert_eq!(read::<u16>(b, 0x38), 2560);
            assert_eq!(read::<u16>(b, 0x3a), 1440);
            assert_eq!((read::<u8>(p, 0x12) >> 1) & 0xf, 0);
            assert_eq!(read::<u8>(b, 0x41), 0);
            // 1989580 format reads `[backing+0x3F]` (+63) and mips `+0x42`.
            assert_eq!(read::<u8>(b, 0x3f), 0x56);
            assert_eq!(read::<u8>(b, 0x42), 1);
            // 931DF9: the sampled-bind builder copies `[backing+0x28]`; it is the inline
            // sampled view, a live object that points back at the backing.
            let sampled = read::<usize>(b, PackedSceneBacking::SAMPLED_VIEW);
            assert_eq!(sampled, b + PackedSceneBacking::INLINE_SAMPLED);
            assert_eq!(read::<usize>(sampled, 0x08), b);
            // 129BB0 / 1989580 / 22EDB90 read the range bits `+0x18/+0x1C`: whole resource.
            assert_eq!(read::<u32>(p, 0x18), u32::MAX);
            assert_eq!(read::<u16>(p, 0x1c), u16::MAX);
            // The two standalone records have a body at +0x20. The inline
            // sampled view ends at +0x20, with its null console slot at +0x18.
            for object in [p, c] {
                assert_eq!(read::<u64>(object, 0x20), 0);
            }
            assert_eq!(read::<usize>(sampled, 0x18), 0);
            // Engine vtables are carried, never zero.
            assert_eq!(read::<usize>(b, 0), VTABLES.backing);
            assert_eq!(read::<usize>(p, 0), VTABLES.color_view);
            assert_eq!(read::<usize>(c, 0), VTABLES.companion_view);
            assert_eq!(read::<usize>(sampled, 0), VTABLES.sampled_view);
            // 227890: companion `[rec+8]` then `[backing+0x12]` dereference without a null test.
            assert_ne!(read::<usize>(c, 0x08), 0);
        }
        // 4237595..42375B7: format 0x56 is outside {0x14, 0x28, 0x37, 0x76}.
        let format = 0x56u64;
        assert!(!(format <= 0x37 && (0x80010000100000u64 >> format) & 1 == 1) && format != 0x76);
        // 644E7A5 / 644EC91: `cmp rbx,1; sbb esi,0` counts the record as a second attachment.
        assert_eq!(2 - u32::from(p < 1), 2);
    }

    #[test]
    fn packed_scene_publishes_and_serves_stock_readers_rtx() -> Result<()> {
        use ash::vk;
        use std::ffi::CStr;

        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
        let instance = unsafe {
            entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?
        };
        let devices = unsafe { instance.enumerate_physical_devices()? };
        let physical = *devices
            .iter()
            .find(|p| {
                let props = unsafe { instance.get_physical_device_properties(**p) };
                unsafe { CStr::from_ptr(props.device_name.as_ptr()) }
                    .to_string_lossy()
                    .contains("RTX 5080")
            })
            .or(devices.first())
            .context("no Vulkan device")?;
        let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            .iter()
            .position(|q| q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .context("no graphics queue")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let device = unsafe {
            instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                None,
            )?
        };

        // The producer's description (ELF 0x04237500..0x0423755C): 2560x1440,
        // one layer, kind 1, format 0x56, layout 0xFF, one mip, usage 0xA8, white.
        let mut fields = [0u8; 14];
        fields[0..2].copy_from_slice(&2560u16.to_le_bytes());
        fields[2..4].copy_from_slice(&1440u16.to_le_bytes());
        fields[4..6].copy_from_slice(&1u16.to_le_bytes());
        fields[6..10].copy_from_slice(&0x00ff_5601u32.to_le_bytes());
        fields[10] = 1;
        let description = TitleAttachmentDesc {
            extent: vk::Extent2D { width: 2560, height: 1440 },
            layers: 1,
            kind: fields[6],
            format: fields[7],
            layout_request: fields[8],
            sample_mode: fields[9],
            mip_levels: fields[10],
            options: 0,
            option_byte: 0,
            usage_flags: 0xa8,
            clear: StartupClear::Color([1.0; 4]),
        };
        assert!(PackedSceneTarget::accepts(&description));
        let target = unsafe { PackedSceneTarget::create(&instance, physical, &device, description)? };
        let binding = target.primary();
        assert_eq!(binding.format, vk::Format::A1R5G5B5_UNORM_PACK16);
        assert_eq!(binding.extent, description.extent);
        let inputs = (fields, 0xa8, [1.0f32; 4].map(f32::to_bits), 0);
        let published = PublishedPackedScene::new(1, inputs, target, &VTABLES);
        let publication_at = published.publication_address();
        assert_ne!(published.publication[0], 0);
        assert_ne!(published.publication[1], 0);
        assert_ne!(published.publication[0], published.publication[1]);
        *PACKED_SCENE.lock().unwrap() = Some(published);

        // The title thunk at 04247561: `mov r14,[rax]` (stored to 0BF1A400 at
        // 042375FB) and `mov rax,[rax+8]` (stored to 0BF1A408).
        let mut pe = vec![0u8; 0x0d71_0000];
        let image = pe.as_mut_ptr();
        let cell = |elf: usize| unsafe { image.add(elf + 0x10000).cast::<usize>() };
        let primary: usize = unsafe { read(publication_at, 0) };
        let companion: usize = unsafe { read(publication_at, 8) };
        unsafe {
            cell(*PRIMARY_CELL).write_unaligned(primary);
            cell(*COMPANION_CELL).write_unaligned(companion);
        }

        // Reader replays over the published cell contents. ELF VAs.
        let primary: usize = unsafe { cell(*PRIMARY_CELL).read_unaligned() };
        assert_ne!(primary, 0, "stock null branch must not be taken");
        unsafe {
            // 2F318E5/2F31979 (+2F318EF/2F31983): movzx ecx, byte [rcx+13h].
            assert_eq!(read::<u8>(primary, 0x13), 0x56);
            // sub_11EBD40 stores the same byte for each bound attachment (v17).
            assert_eq!(read::<u8>(primary, 19), 0x56);
            // 4237595..42375B7: format 0x56 is outside {0x14, 0x28, 0x37, 0x76}.
            let format = u64::from(read::<u8>(primary, 0x13));
            assert!(!(format <= 0x37 && (0x80010000100000u64 >> format) & 1 == 1) && format != 0x76);
            // 931DCD / 36B3F3B / 36B6449 / 36B648C: [rec+8] is the CPU backing.
            assert_ne!(read::<usize>(primary, 0x08), 0);
            // 644E7A5/644EC91: `cmp rbx,1; sbb esi,0` -> two attachments.
            assert_eq!(2 - u32::from(primary < 1), 2);
        }
        let companion: usize = unsafe { cell(*COMPANION_CELL).read_unaligned() };
        assert_ne!(companion, 0);

        // Identity lookups (the reader choke's only access): all three live objects resolve,
        // an unrelated address does not.
        let sampled = unsafe { read::<usize>(read::<usize>(primary, 0x08), 0x28) };
        let lease = match lookup_packed(primary)? {
            PackedLookup::Live(lease) => lease,
            _ => anyhow::bail!("primary identity not live"),
        };
        assert_eq!(lease.part, PackedPart::Primary);
        assert_eq!(lease.flags & 0x60, 0x20);
        assert!(matches!(lookup_packed(sampled)?, PackedLookup::Live(l) if l.part == PackedPart::Sampled));
        assert!(matches!(lookup_packed(companion)?, PackedLookup::Live(l) if l.part == PackedPart::Companion));
        assert!(matches!(lookup_packed(primary + 1)?, PackedLookup::Unknown));
        let usage = lease.target.image_usage();
        assert!(usage.contains(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::STORAGE));
        assert_eq!(lease.target.storage_format(), vk::Format::R16_UINT);

        // 64E6D05 retirement owner: a mixed publication is refused (UD2 route),
        // the matched pair retires once, a cold call replays stock.
        unsafe { cell(*COMPANION_CELL).write_unaligned(0) };
        assert_eq!(unsafe { retire_startup_scene_group(image, (sv_core::sym!("SceneRetireCutsAnchor13") as _)) }, 2);
        unsafe { cell(*COMPANION_CELL).write_unaligned(companion) };
        assert!(PACKED_SCENE.lock().unwrap().is_some());
        // A recording still holds the target: retirement proceeds, the lease keeps the
        // Vulkan objects alive until it is dropped.
        assert_eq!(unsafe { retire_startup_scene_group(image, (sv_core::sym!("SceneRetireCutsAnchor13") as _)) }, 1);
        assert_eq!(std::sync::Arc::strong_count(&lease.target), 1);
        assert!(PACKED_SCENE.lock().unwrap().is_none());
        // A stale table entry now resolves as retired, never as unknown/stock.
        assert!(matches!(lookup_packed(primary)?, PackedLookup::Retired));
        assert!(matches!(lookup_packed(sampled)?, PackedLookup::Retired));
        assert!(matches!(lookup_packed(companion)?, PackedLookup::Retired));
        drop(lease);
        unsafe {
            assert_eq!(cell(*PRIMARY_CELL).read_unaligned(), 0);
            assert_eq!(cell(*COMPANION_CELL).read_unaligned(), 0);
        }
        assert_eq!(unsafe { retire_startup_scene_group(image, (sv_core::sym!("SceneRetireCutsAnchor13") as _)) }, 0);
        unsafe {
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        Ok(())
    }
}
