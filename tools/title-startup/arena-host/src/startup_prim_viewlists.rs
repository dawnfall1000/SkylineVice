//! Native row-252 view publications. The stock job still walks its own rows;
//! native recipes run after placement and before the original ready store.
//! No guest list nodes, console handles or descriptors are produced here.

use crate::renderer_memory::with_startup_device;
use crate::startup_transient_access::row252_placement::NativeTransientDesc;
use crate::startup_transient_access::row252_placement::PlacedHandle;
use crate::startup_transient_access::row252_placement::STATUS_ALLOCATION;
use crate::startup_transient_access::row252_placement::STATUS_NATIVE;
use crate::startup_transient_access::row252_placement::TransientKey;
use crate::startup_transient_access::row252_placement::enroll_native_transient;
use crate::startup_transient_access::row252_placement::find_placed_transient;
use crate::startup_transient_access::row252_placement::place_native_only_slots;
use crate::startup_transient_access::row252_placement::retire_transient_placements;
use crate::startup_prim_formats::engine_format_to_vk;
use ash::vk;
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct OwnerKey {
    pub image: usize,
    pub cell: u64,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ViewKey {
    pub owner: OwnerKey,
    pub slot: u64,
}

// Recipe order: placement-dependent native lookups first, then sampled,
// storage and final. The alias pool is not a separate stock job phase.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ViewLane {
    List00,
    DescriptorTable,
    List08,
    List10,
    List18,
    TextureAliasPool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewBinding {
    Image {
        view: vk::ImageView,
        layout: vk::ImageLayout,
    },
    StorageRange {
        buffer: vk::Buffer,
        offset: u64,
        size: u64,
    },
}

pub type ResourceLease = Arc<dyn Any + Send + Sync>;
pub type Rebuild = Arc<dyn Fn() -> Result<ResidentView, ViewError> + Send + Sync>;

pub struct ResidentView {
    pub binding: ViewBinding,
    pub lease: ResourceLease,
}

pub enum ViewInput {
    Ready(ResidentView),
    Deferred(Rebuild),
}

pub struct ViewRecord {
    pub lane: ViewLane,
    pub key: ViewKey,
    pub input: ViewInput,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewError {
    Invalid,
    Duplicate,
    StaleOwner,
    Missing,
    NotReady,
    Busy,
    RebuildFailed,
    Registry,
}

impl fmt::Display for ViewError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "native view publication: {self:?}")
    }
}

impl std::error::Error for ViewError {}

impl ViewBinding {
    fn validate(self) -> Result<(), ViewError> {
        match self {
            Self::Image { view, layout }
                if view != vk::ImageView::null()
                    && layout != vk::ImageLayout::UNDEFINED
                    && layout != vk::ImageLayout::PREINITIALIZED =>
            {
                Ok(())
            }
            Self::StorageRange {
                buffer,
                offset,
                size,
            } if buffer != vk::Buffer::null()
                && size != 0
                && size != vk::WHOLE_SIZE
                && offset.checked_add(size).is_some() =>
            {
                Ok(())
            }
            _ => Err(ViewError::Invalid),
        }
    }
}

type Id = (ViewLane, ViewKey);

struct Entry {
    order: u64,
    revision: u64,
    recipe: Option<Rebuild>,
    resident: Option<Arc<ResidentView>>,
}

#[derive(Clone, Copy)]
struct Owner {
    generation: u64,
    live: bool,
}

#[derive(Default, Eq, PartialEq)]
enum Phase {
    #[default]
    Idle,
    GuestPlacement,
    Building,
    Resetting,
}

#[derive(Default)]
struct Image {
    next_order: u64,
    placement_epoch: u64,
    phase: Phase,
    owners: BTreeMap<u64, Owner>,
    entries: BTreeMap<Id, Entry>,
}

static REGISTRY: Mutex<BTreeMap<usize, Image>> = Mutex::new(BTreeMap::new());

/// Device teardown: drop every publication and its lease (after the alias
/// producers that also hold them, before the roots they alias).
pub(crate) fn retire_device() -> bool {
    let mut registry = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    let live = registry.values().any(|image| !image.entries.is_empty());
    let drained = std::mem::take(&mut *registry);
    drop(registry);
    drop(drained);
    live
}

fn owner_valid(owner: OwnerKey) -> bool {
    owner.image != 0 && owner.cell != 0 && owner.generation != 0
}

pub fn publish(record: ViewRecord) -> Result<(), ViewError> {
    publish_batch(vec![record])
}

/// One producer may publish aliases and their lookup entries together. On
/// failure nothing changes. All records must come from the same title image.
/// The producer checks Vulkan format/features, usage, range and alignment;
/// the registry does not infer a device or engine format from a Vulkan handle.
pub fn publish_batch(records: Vec<ViewRecord>) -> Result<(), ViewError> {
    let Some(first) = records.first() else {
        return Ok(());
    };
    let image_id = first.key.owner.image;
    let mut ids = BTreeSet::new();
    let mut owners = BTreeMap::new();
    for record in &records {
        let owner = record.key.owner;
        if !owner_valid(owner) || owner.image != image_id {
            return Err(ViewError::Invalid);
        }
        if owners
            .insert(owner.cell, owner.generation)
            .is_some_and(|g| g != owner.generation)
        {
            return Err(ViewError::StaleOwner);
        }
        if !ids.insert((record.lane, record.key)) {
            return Err(ViewError::Duplicate);
        }
        if let ViewInput::Ready(view) = &record.input {
            view.binding.validate()?;
        }
    }

    let mut registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
    let image = registry.entry(image_id).or_default();
    if image.phase != Phase::Idle {
        return Err(ViewError::Busy);
    }
    for (cell, generation) in owners {
        if image.owners.get(&cell).is_some_and(|owner| {
            if owner.live {
                owner.generation != generation
            } else {
                owner.generation >= generation
            }
        }) {
            return Err(ViewError::StaleOwner);
        }
    }
    if ids.iter().any(|id| image.entries.contains_key(id)) {
        return Err(ViewError::Duplicate);
    }
    image
        .next_order
        .checked_add(records.len() as u64)
        .ok_or(ViewError::Registry)?;
    for record in records {
        let owner = record.key.owner;
        image.owners.insert(
            owner.cell,
            Owner {
                generation: owner.generation,
                live: true,
            },
        );
        let (recipe, resident) = match record.input {
            ViewInput::Ready(view) => (None, Some(Arc::new(view))),
            ViewInput::Deferred(recipe) => (Some(recipe), None),
        };
        image.entries.insert(
            (record.lane, record.key),
            Entry {
                order: image.next_order,
                revision: image.next_order,
                recipe,
                resident,
            },
        );
        image.next_order += 1;
    }
    Ok(())
}

/// Normalized fresh 2D color root for the 040D4180 producer. The caller
/// must validate stock flags, sample count and null reused-backing branch.
#[derive(Clone, Copy)]
pub(crate) struct FreshTexture2D {
    pub engine_format: u8,
    pub extent: vk::Extent2D,
    pub layers: u32,
    pub mip_levels: u32,
    pub first_pass: u32,
    pub last_pass: u32,
}

pub(crate) fn enroll_fresh_texture(
    image: usize,
    cell: usize,
    ordinal: u16,
    shape: FreshTexture2D,
) -> Result<(), ViewError> {
    let mapped = engine_format_to_vk(shape.engine_format, 0).ok_or(ViewError::Invalid)?;
    if mapped.aspect != vk::ImageAspectFlags::COLOR
        || image == 0
        || cell == 0
        || shape.extent.width == 0
        || shape.extent.height == 0
        || shape.layers == 0
        || shape.mip_levels == 0
        || shape.first_pass > shape.last_pass
    {
        return Err(ViewError::Invalid);
    }
    with_startup_device(|instance, physical, _| {
        let features =
            unsafe { instance.get_physical_device_format_properties(physical, mapped.format) };
        anyhow::ensure!(
            features
                .optimal_tiling_features
                .contains(mapped.required_features),
            "unsupported optimal-tiling format for fresh transient root"
        );
        Ok(())
    })
    .map_err(|_| ViewError::RebuildFailed)?;
    enroll_native_transient(
        image as *const u8,
        0,
        cell,
        ordinal,
        NativeTransientDesc::Image {
            format: mapped.format,
            extent: shape.extent,
            layers: shape.layers,
            mip_levels: shape.mip_levels,
        },
        shape.first_pass,
        shape.last_pass,
    )
    .map_err(|_| ViewError::Registry)
}

/// Canonical large raw/structured alias from an exact placed backing, usable
/// as a `Deferred` recipe or with `publish_placed` after a late registration.
pub(crate) fn placed_storage_range(
    image: usize,
    key: TransientKey,
    offset: u64,
    size: u64,
) -> Result<ResidentView, ViewError> {
    let root = find_placed_transient(image as *const u8, key)
        .map_err(|_| ViewError::Registry)?
        .ok_or(ViewError::NotReady)?;
    let PlacedHandle::Buffer {
        buffer,
        size: capacity,
    } = root.handle
    else {
        return Err(ViewError::Invalid);
    };
    if size == 0 || offset.checked_add(size).is_none_or(|end| end > capacity) {
        return Err(ViewError::Invalid);
    }
    with_startup_device(|instance, physical, _| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        anyhow::ensure!(
            size <= u64::from(limits.max_storage_buffer_range)
                && offset.is_multiple_of(limits.min_storage_buffer_offset_alignment),
            "invalid native storage-buffer descriptor range"
        );
        Ok(())
    })
    .map_err(|_| ViewError::RebuildFailed)?;
    Ok(ResidentView {
        binding: ViewBinding::StorageRange {
            buffer,
            offset,
            size,
        },
        lease: Arc::new(root),
    })
}

/// Stock enqueue can replace a pending node's logical recipe before the
/// first placement. Keep its original list order and replace atomically.
pub fn upsert_pending(record: ViewRecord) -> Result<(), ViewError> {
    let ViewRecord {
        lane,
        key,
        input: ViewInput::Deferred(recipe),
    } = record
    else {
        return Err(ViewError::Invalid);
    };
    if !owner_valid(key.owner) {
        return Err(ViewError::Invalid);
    }
    let old = {
        let mut registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
        let image = registry.entry(key.owner.image).or_default();
        if image.phase != Phase::Idle {
            return Err(ViewError::Busy);
        }
        check_owner(image, key.owner)?;
        let id = (lane, key);
        if image
            .entries
            .get(&id)
            .is_some_and(|entry| entry.resident.is_some())
        {
            return Err(ViewError::Duplicate);
        }
        let revision = image.next_order;
        image.next_order = revision.checked_add(1).ok_or(ViewError::Registry)?;
        if let Some(entry) = image.entries.get_mut(&id) {
            entry.revision = revision;
            entry.recipe.replace(recipe)
        } else {
            image.owners.insert(
                key.owner.cell,
                Owner {
                    generation: key.owner.generation,
                    live: true,
                },
            );
            image.entries.insert(
                id,
                Entry {
                    order: revision,
                    revision,
                    recipe: Some(recipe),
                    resident: None,
                },
            );
            None
        }
    };
    drop(old);
    Ok(())
}

/// Rebuild a late request immediately against an already published native
/// placement, preserving the recipe for the next legitimate reset/redrain.
/// The producer must qualify its exact engine owner before entering here.
pub fn publish_placed(record: ViewRecord) -> Result<(), ViewError> {
    let ViewRecord {
        lane,
        key,
        input: ViewInput::Deferred(recipe),
    } = record
    else {
        return Err(ViewError::Invalid);
    };
    if !owner_valid(key.owner) {
        return Err(ViewError::Invalid);
    }
    let id = (lane, key);
    let (epoch, version) = {
        let registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
        let image = registry.get(&key.owner.image).ok_or(ViewError::NotReady)?;
        if image.phase != Phase::Idle {
            return Err(ViewError::Busy);
        }
        check_owner(image, key.owner)?;
        (
            image.placement_epoch,
            image.entries.get(&id).map(|entry| entry.revision),
        )
    };
    let view = materialize(&recipe)?;
    let old = {
        let mut registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
        let image = registry
            .get_mut(&key.owner.image)
            .ok_or(ViewError::Registry)?;
        if image.phase != Phase::Idle
            || image.placement_epoch != epoch
            || image.entries.get(&id).map(|entry| entry.revision) != version
        {
            return Err(ViewError::Busy);
        }
        check_owner(image, key.owner)?;
        let revision = image.next_order;
        let order = image.entries.get(&id).map_or(revision, |entry| entry.order);
        image.next_order = revision.checked_add(1).ok_or(ViewError::Registry)?;
        image.owners.insert(
            key.owner.cell,
            Owner {
                generation: key.owner.generation,
                live: true,
            },
        );
        image.entries.insert(
            id,
            Entry {
                order,
                revision,
                recipe: Some(recipe),
                resident: Some(view),
            },
        )
    };
    drop(old);
    Ok(())
}

fn check_owner(image: &Image, key: OwnerKey) -> Result<(), ViewError> {
    if image.owners.get(&key.cell).is_some_and(|owner| {
        if owner.live {
            owner.generation != key.generation
        } else {
            owner.generation >= key.generation
        }
    }) {
        return Err(ViewError::StaleOwner);
    }
    Ok(())
}

fn materialize(recipe: &Rebuild) -> Result<Arc<ResidentView>, ViewError> {
    let view = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| recipe()))
        .map_err(|_| ViewError::RebuildFailed)??;
    view.binding
        .validate()
        .map_err(|_| ViewError::RebuildFailed)?;
    Ok(Arc::new(view))
}

/// Native consumers hold the returned lease in their frame/fence receipts.
/// A descriptor-table ID or guest alias index is never returned.
pub fn resolve(lane: ViewLane, key: ViewKey) -> Result<Arc<ResidentView>, ViewError> {
    let registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
    let image = registry.get(&key.owner.image).ok_or(ViewError::Missing)?;
    let entry = image.entries.get(&(lane, key)).ok_or(ViewError::Missing)?;
    entry.resident.clone().ok_or(ViewError::NotReady)
}

pub fn unpublish(lane: ViewLane, key: ViewKey) -> Result<(), ViewError> {
    let entry = {
        let mut registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
        let image = registry
            .get_mut(&key.owner.image)
            .ok_or(ViewError::Missing)?;
        if image.phase != Phase::Idle {
            return Err(ViewError::Busy);
        }
        image
            .entries
            .remove(&(lane, key))
            .ok_or(ViewError::Missing)?
    };
    drop(entry);
    Ok(())
}

/// Call before releasing the producer's root. Alias leases held by an
/// in-flight consumer survive retirement until that consumer drops them.
pub fn retire(owner: OwnerKey) -> Result<(), ViewError> {
    if !owner_valid(owner) {
        return Err(ViewError::Invalid);
    }
    let removed = {
        let mut registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
        let image = registry.get_mut(&owner.image).ok_or(ViewError::Missing)?;
        if image.phase != Phase::Idle {
            return Err(ViewError::Busy);
        }
        let current = image
            .owners
            .get_mut(&owner.cell)
            .ok_or(ViewError::Missing)?;
        if !current.live || current.generation != owner.generation {
            return Err(ViewError::StaleOwner);
        }
        current.live = false;
        let ids: Vec<_> = image
            .entries
            .keys()
            .copied()
            .filter(|(_, key)| key.owner == owner)
            .collect();
        ids.iter()
            .filter_map(|id| image.entries.remove(id))
            .collect::<Vec<_>>()
    };
    drop(removed);
    Ok(())
}

fn begin(image: usize) -> Result<(), ViewError> {
    if image == 0 {
        return Err(ViewError::Invalid);
    }
    let mut registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
    let image = registry.entry(image).or_default();
    if image.phase != Phase::Idle {
        return Err(ViewError::Busy);
    }
    image.placement_epoch = image
        .placement_epoch
        .checked_add(1)
        .ok_or(ViewError::Registry)?;
    image.phase = Phase::GuestPlacement;
    Ok(())
}

fn finish(image_id: usize) -> Result<(), ViewError> {
    let mut pending = {
        let mut registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
        let image = registry.get_mut(&image_id).ok_or(ViewError::Missing)?;
        if image.phase != Phase::GuestPlacement {
            return Err(ViewError::Busy);
        }
        image.phase = Phase::Building;
        image
            .entries
            .iter()
            .filter_map(|(&id, entry)| match (&entry.resident, &entry.recipe) {
                (None, Some(recipe)) => Some((id, entry.order, Arc::clone(recipe))),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    pending.sort_unstable_by_key(|(id, order, _)| (id.0, std::cmp::Reverse(*order)));
    // Never call a producer or drop its resources under the registry lock.
    let built = match place_native_only_slots(image_id) {
        STATUS_NATIVE => pending
            .iter()
            .map(|(id, _, recipe)| materialize(recipe).map(|view| (*id, view)))
            .collect::<Result<Vec<_>, _>>(),
        STATUS_ALLOCATION => Err(ViewError::RebuildFailed),
        _ => Err(ViewError::Registry),
    };

    let mut registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
    let image = registry.get_mut(&image_id).ok_or(ViewError::Registry)?;
    // Mutations are excluded from begin through finish; lookups are allowed.
    if image.phase != Phase::Building {
        return Err(ViewError::Registry);
    }
    image.phase = Phase::Idle;
    let built = built?;
    if !built.iter().all(|(id, _)| {
        image
            .entries
            .get(id)
            .is_some_and(|entry| entry.resident.is_none())
    }) {
        drop(registry);
        return Err(ViewError::Registry);
    }
    for (id, view) in built {
        image
            .entries
            .get_mut(&id)
            .expect("validated pending entry")
            .resident = Some(view);
    }
    Ok(())
}

/// Reset transient residence, not the logical declaration. Stock reset
/// can call the job again without calling the producers; recipes must survive.
fn invalidate(image_id: usize) -> Result<(), ViewError> {
    if image_id == 0 {
        return Err(ViewError::Invalid);
    }
    let removed = {
        let mut registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
        let image = registry.entry(image_id).or_default();
        if image.phase != Phase::Idle {
            return Err(ViewError::Busy);
        }
        image.placement_epoch = image
            .placement_epoch
            .checked_add(1)
            .ok_or(ViewError::Registry)?;
        image.phase = Phase::Resetting;
        image
            .entries
            .values_mut()
            .filter_map(|entry| {
                if entry.recipe.is_some() {
                    entry.resident.take()
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    };
    drop(removed);
    // Retire roots before re-opening late admission. The existing bridge at
    // FAC6 repeats this idempotently; keep its guest reset behavior unchanged.
    let retired =
        retire_transient_placements(image_id as *const u8).map_err(|_| ViewError::Registry);
    let mut registry = REGISTRY.lock().map_err(|_| ViewError::Registry)?;
    let image = registry.get_mut(&image_id).ok_or(ViewError::Registry)?;
    image.phase = Phase::Idle;
    retired.map(|_| ())
}

fn bridge(operation: &str, result: Result<(), ViewError>) -> u32 {
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("SkylineVice viewlists {operation}: {error}");
            if error == ViewError::RebuildFailed {
                3
            } else {
                2
            }
        }
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_begin_viewlists(image: usize) -> u32 {
    bridge("begin", begin(image))
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_finish_viewlists(image: usize) -> u32 {
    bridge("finish", finish(image))
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_invalidate_viewlists(image: usize) -> u32 {
    bridge("reset", invalidate(image))
}
