//! Resource selection before console heap extraction and exact upload ranges.
//! No descriptor heap indices, guessed resource types, GPU allocation or registry.
use super::interface::{
    FrameIdentity, LeasedBytes, LightResources, PreparedLightBatch, SelectedPass, StageIdentity,
};
pub use super::light_numeric::numeric_api::{Resource2Override, Resource2Slot};
use super::light_numeric::numeric_api::{Resource2Selection, select_resource2_slot};
use super::light_numeric::{LightBytes, NumericEnvironment};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResourceDomain {
    SampledView,
    AccelerationPointer16,
    /// A separately proven sampled T32 publication, never an AS-to-image cast.
    SampledT32,
}
/// A source-selected native resource, resolved atomically with its actual owner,
/// view range/generation and retained lease by the existing resource provider.
#[derive(Clone)]
pub struct ResourceLease<R> {
    pub engine_object: u64,
    pub publication: u64,
    pub domain: ResourceDomain,
    /// Required for resource2; sampled texture0/1 use None.
    pub resource2: Option<Resource2Provenance>,
    pub native: R,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Resource2Provenance {
    pub scene_identity: u64,
    pub scene_publication: u64,
    pub slot: Resource2Slot,
}
/// A coherent immutable scene publication. Slots are base/profile100/profile80,
/// then one per override row, retaining actual backing/build-completion owners.
/// Source absence and selected-but-unavailable are deliberately distinct.
pub struct Resource2Snapshot<R> {
    pub frame: FrameIdentity,
    pub scene_identity: u64,
    pub scene_publication: u64,
    pub enabled_bits: u8,
    pub scene_present: bool,
    pub base_published: bool,
    pub scheduler_buffer_indices: [i32; 2],
    pub override_rows: Vec<Resource2Override>,
    pub slots: Vec<Option<ResourceLease<R>>>,
}

pub struct ObjectView<R> {
    pub resource: ResourceLease<R>,
    /// Object u16 +38/+3a, not image dimensions guessed from native fallback.
    pub source_dimensions: [u16; 2],
    pub source_mode_byte: u8,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResourceError {
    SelectedResourceUnavailable { object: u64 },
    WrongResourceDomain,
    InvalidRoot,
    PublicationMismatch,
    RangeOutOfBounds,
    ArithmeticOverflow,
    IncompleteConsumerPreflight,
    InvalidResource2Buffer(i32),
    Resource2SlotUnavailable(Resource2Slot),
}

/// Implemented by the integration owner against existing native registries.
/// `lookup_resident` is original CPU tree/residency lookup 00697B90. Its bool is
/// NOT a texture handle. `resource2_snapshot` supplies one coherent native scene
/// publication; selection below implements the complete original ordering.
pub trait SourceResources<R> {
    fn lookup_resident(&mut self, key: u32, tree: u64) -> Result<bool, ResourceError>;
    fn resolve_view(&mut self, object: u64) -> Result<ObjectView<R>, ResourceError>;
    /// Capture gates, override rows and retained native slots atomically from
    /// one scene generation. Selection is implemented here, not delegated.
    fn resource2_snapshot(&mut self) -> Result<Resource2Snapshot<R>, ResourceError>;
}

/// Native resource2 selector before all console address/heap extraction.
pub fn select_resource2<R: Clone>(
    light: &LightBytes,
    scene: &Resource2Snapshot<R>,
    frame: FrameIdentity,
    environment: &NumericEnvironment,
) -> Result<Option<ResourceLease<R>>, ResourceError> {
    if scene.frame != frame {
        return Err(ResourceError::PublicationMismatch);
    }
    let selection = Resource2Selection {
        enabled_bits_be77800: scene.enabled_bits,
        scene_present: scene.scene_present,
        base_published: scene.base_published,
        profile_c167119: environment.profile_c167119,
        profile_c16711a: environment.profile_c16711a,
        cpu_thread_flags: environment.cpu_thread_flags,
        scheduler_buffer_indices: scene.scheduler_buffer_indices,
        override_rows: &scene.override_rows,
    };
    let slot = select_resource2_slot(light.u32(0x7c), light.u64(0x340), &selection).map_err(
        |super::light_numeric::numeric_api::SelectionError::InvalidBufferIndex(n)| {
            ResourceError::InvalidResource2Buffer(n)
        },
    )?;
    let Some(slot) = slot else {
        return Ok(None);
    };
    let index = match slot {
        Resource2Slot::Base => 0,
        Resource2Slot::Profile100 => 1,
        Resource2Slot::Profile80 => 2,
        Resource2Slot::LightOverride(n) => (n as usize)
            .checked_add(3)
            .ok_or(ResourceError::ArithmeticOverflow)?,
    };
    let selected = scene
        .slots
        .get(index)
        .and_then(Option::as_ref)
        .cloned()
        .ok_or(ResourceError::Resource2SlotUnavailable(slot))?;
    if scene.scene_identity == 0
        || scene.scene_publication == 0
        || selected.publication == 0
        || selected.engine_object == 0
        || selected.resource2
            != Some(Resource2Provenance {
                scene_identity: scene.scene_identity,
                scene_publication: scene.scene_publication,
                slot,
            })
    {
        return Err(ResourceError::PublicationMismatch);
    }
    if !matches!(
        selected.domain,
        ResourceDomain::AccelerationPointer16 | ResourceDomain::SampledT32
    ) {
        return Err(ResourceError::WrongResourceDomain);
    }
    Ok(Some(selected))
}

pub struct SelectedResources<R> {
    pub resources: LightResources<ResourceLease<R>>,
    pub dimensions: [u32; 2],
    pub resource_mode_byte: u8,
}
fn sampled<R>(view: ObjectView<R>, object: u64) -> Result<ObjectView<R>, ResourceError> {
    if view.resource.engine_object != object {
        return Err(ResourceError::SelectedResourceUnavailable { object });
    }
    if view.resource.domain != ResourceDomain::SampledView || view.resource.resource2.is_some() {
        return Err(ResourceError::WrongResourceDomain);
    }
    Ok(view)
}
/// Exact source presence gates (062F702A..7173). Even when flag20 is clear,
/// packer-local resource2 still has its independent original selection.
pub fn select_resources<R: Clone>(
    light: &LightBytes,
    owner: &mut impl SourceResources<R>,
    scene: &Resource2Snapshot<R>,
    frame: FrameIdentity,
    environment: &NumericEnvironment,
) -> Result<SelectedResources<R>, ResourceError> {
    let mut texture0 = None;
    let mut texture1 = None;
    let mut dimensions = [1, 1];
    let mut resource_mode_byte = 1;
    if light.u32(0x7c) & 0x20 != 0 {
        let object0 = light.u64(0x2a8);
        if object0 != 0 && (light.u64(0x298) != 0 || light.u32(0x2b8) != 0) {
            texture0 = Some(sampled(owner.resolve_view(object0)?, object0)?.resource);
        }
        let tree = light.u64(0x2a0);
        let object1 = light.u64(0x2b0);
        // The CPU lookup executes with a nonzero tree even if object1 is null.
        if tree != 0 {
            let resident = owner.lookup_resident(light.u32(0x2c0), tree)?;
            if object1 != 0 && resident {
                let view = sampled(owner.resolve_view(object1)?, object1)?;
                dimensions = view.source_dimensions.map(u32::from);
                resource_mode_byte = view.source_mode_byte;
                texture1 = Some(view.resource);
            }
        }
    }
    let resource2 = select_resource2(light, scene, frame, environment)?;
    Ok(SelectedResources {
        resources: LightResources {
            texture0,
            texture1,
            resource2,
        },
        dimensions,
        resource_mode_byte,
    })
}

/// Meaningful root roles, never addresses used as native handles.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UploadRole {
    LightRecordsD6ff2f0,
    BinsD6ff2e8,
    FlagsB9aab20,
    FlagsB9aab28,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingScope {
    RecorderPrivate,
    SharedRoot,
}
pub struct UploadTarget<R> {
    pub scope: BindingScope,
    pub role: UploadRole,
    /// Existing ring owner leases the selected child and all aliased views
    /// atomically. This is allocation capacity, not the current write prefix.
    pub bytes: LeasedBytes<R>,
    pub frame: FrameIdentity,
    pub allocation_identity: u64,
    pub child_alias_allocation_identity: u64,
    pub child_alias_publication: u64,
}
/// A checked private binding is not permission to overwrite the shared root.
pub enum UploadAdmission<'a> {
    PrivateChecked(&'a SharedN1Admission),
    SharedRoot(&'a SharedN1Admission),
}
/// Only integration's complete bound-reader preflight may mint this token.
/// Absence of readers in a partial census must not be used as proof.
pub struct SharedN1Admission {
    frame: FrameIdentity,
    shared: bool,
    consumers: Vec<ConsumerIdentity>,
}
#[derive(PartialEq, Eq)]
struct ConsumerIdentity {
    effect: String,
    mounted_publication: u64,
    selector: u16,
    variation: u16,
    stages: Vec<StageIdentity>,
}
fn consumer_identities(manifest: &[SelectedPass]) -> Vec<ConsumerIdentity> {
    manifest
        .iter()
        .map(|p| ConsumerIdentity {
            effect: p.effect.clone(),
            mounted_publication: p.mounted_publication,
            selector: p.selector,
            variation: p.variation,
            stages: p.stages.clone(),
        })
        .collect()
}
impl SharedN1Admission {
    /// # Safety
    /// All recorder-private bound consumers and bindings pass N1 validation.
    /// This does not authorize publishing any shared-root allocation.
    pub unsafe fn from_private_preflight(frame: FrameIdentity, manifest: &[SelectedPass]) -> Self {
        Self {
            frame,
            shared: false,
            consumers: consumer_identities(manifest),
        }
    }
    /// # Safety
    /// All ACTUALLY bound consumers of the shared 738C9838 publication in this
    /// frame have passed the GPU owner's N1 field-load/resource-remap check.
    /// This includes escaped/temporal readers, not only the selected census.
    pub unsafe fn from_complete_preflight(frame: FrameIdentity, manifest: &[SelectedPass]) -> Self {
        Self {
            frame,
            shared: true,
            consumers: consumer_identities(manifest),
        }
    }
}

pub struct UploadWrite<'a, R> {
    pub target: &'a UploadTarget<R>,
    pub range: Range<u64>,
    pub contents: Vec<u8>,
}
/// Borrows all allocation leases while constructing a recording; GPU recorder
/// must retain these owners through its completion, not just through CPU flip.
pub struct UploadPlan<'a, R, S, H> {
    pub writes: [UploadWrite<'a, R>; 4],
    pub batch: &'a PreparedLightBatch<S, H>,
}

fn target_range<R>(
    target: &UploadTarget<R>,
    expected: UploadRole,
    frame: FrameIdentity,
    length: u64,
) -> Result<Range<u64>, ResourceError> {
    if target.role != expected
        || target.bytes.engine_root == 0
        || target.allocation_identity == 0
        || target.allocation_identity != target.child_alias_allocation_identity
    {
        return Err(ResourceError::InvalidRoot);
    }
    if target.frame != frame || target.bytes.publication != target.child_alias_publication {
        return Err(ResourceError::PublicationMismatch);
    }
    let range = &target.bytes.range;
    // These are exact zero-offset transfers. Never silently relocate them.
    if range.start != 0 || range.end < length {
        return Err(ResourceError::RangeOutOfBounds);
    }
    Ok(0..length)
}

pub fn prepare_uploads<'a, R, S, H>(
    batch: &'a PreparedLightBatch<S, H>,
    targets: &'a [UploadTarget<R>; 4],
    admission: UploadAdmission<'_>,
) -> Result<UploadPlan<'a, R, S, H>, ResourceError> {
    let (proof, shared) = match admission {
        UploadAdmission::PrivateChecked(proof) => (proof, false),
        UploadAdmission::SharedRoot(proof) => (proof, true),
    };
    if proof.frame != batch.frame
        || proof.consumers != consumer_identities(&batch.consumer_manifest)
        || (shared && !proof.shared)
        || targets[0].scope
            != if shared {
                BindingScope::SharedRoot
            } else {
                BindingScope::RecorderPrivate
            }
    {
        return Err(ResourceError::IncompleteConsumerPreflight);
    }
    let n = batch.numeric.len();
    if n > 384 || n != batch.resources.len() || n != batch.title_light_ids.len() {
        return Err(ResourceError::RangeOutOfBounds);
    }
    let length = (n as u64)
        .checked_mul(512)
        .ok_or(ResourceError::ArithmeticOverflow)?;
    let ranges = [
        target_range(
            &targets[0],
            UploadRole::LightRecordsD6ff2f0,
            batch.frame,
            length,
        )?,
        target_range(&targets[1], UploadRole::BinsD6ff2e8, batch.frame, 0x1002)?,
        target_range(&targets[2], UploadRole::FlagsB9aab20, batch.frame, 0x30)?,
        target_range(&targets[3], UploadRole::FlagsB9aab28, batch.frame, 0x30)?,
    ];
    // Records allocate 384x512 even for a shorter populated prefix.
    if targets[0].bytes.range.end < 384 * 512 {
        return Err(ResourceError::RangeOutOfBounds);
    }
    let mut numeric = Vec::with_capacity(length as usize);
    for r in &batch.numeric {
        for word in r
            .words_00_2f
            .iter()
            .copied()
            .chain([r.scalar_30_u8])
            .chain(r.words_34_4b)
            .chain([r.scalar_4c_u8])
            .chain(r.words_50_5f)
            .chain([r.scalar_60_u8])
            .chain(r.words_64_1ff)
        {
            numeric.extend_from_slice(&word.to_le_bytes());
        }
    }
    let flags = |words: &[u32; 12]| {
        words
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect::<Vec<_>>()
    };
    let contents = [
        numeric,
        batch.depth_bins_and_footer.to_vec(),
        flags(&batch.flags_a),
        flags(&batch.flags_b),
    ];
    let mut ranges = ranges.into_iter();
    let mut contents = contents.into_iter();
    Ok(UploadPlan {
        batch,
        writes: std::array::from_fn(|i| UploadWrite {
            target: &targets[i],
            range: ranges.next().expect("four ranges"),
            contents: contents.next().expect("four payloads"),
        }),
    })
}

#[cfg(test)]
#[path = "light_resources_tests.rs"]
mod tests;
