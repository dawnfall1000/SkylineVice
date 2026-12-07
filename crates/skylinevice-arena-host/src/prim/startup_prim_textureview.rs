//! Native same-backing texture views for retail ELF 01BC9780. 01BC9700
//! constructs a request and calls this same entry; it does not own resources.
//! No AGC descriptor or legacy 0E3D1F10 list node is allocated or written.
//! Admission is explicit: the producer must provide a native backing and the
//! calling path must use resolve() instead of the console descriptor field.
//! Unrouted calls on a backing created natively by the texfamily owner are
//! served by that owner's view record (token at +0x18); stock cannot describe
//! a backing without console data, so an unlowered request traps instead.

use crate::vk_device::with_startup_device;
use crate::vk_formats::{engine_format_to_vk, engine_view_type_to_vk};
use crate::startup_prim_viewlists as lists;
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
const VIEW_VTABLE_RVA: usize = 0x0a295f50 + PE_SHIFT;
const STOCK: usize = 0;
const STOCK_NULL_EPILOGUE: usize = 1;
const NATIVE_FRONTIER: usize = 2;
/// Entry result: run stock as a subroutine, then `skylinevice_prim_textureview_late`.
pub(crate) const LATE: usize = 3;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ViewKey {
    pub(crate) image: usize,
    pub(crate) cell: usize,
    pub(crate) generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Shape {
    pub(crate) engine_format: u8,
    pub(crate) mips: u8,
    pub(crate) layers: u16,
    pub(crate) force_array: bool,
}

#[derive(Clone)]
pub(crate) struct Backing {
    pub(crate) image: vk::Image,
    pub(crate) format: vk::Format,
    pub(crate) usage: vk::ImageUsageFlags,
    pub(crate) shape: Shape,
    /// Lease on the actual image/allocation, not a handle-only copy.
    pub(crate) lease: Arc<dyn Send + Sync>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Schedule {
    Immediate,
    /// The tag-2 slot in backing+0x30 chain; queued even if already placed.
    Deferred(u8),
}

/// The stock constructor always calls 01BCADB0 with EDX=1. A native
/// consumer still declares its actual role, rather than assuming a writable
/// console encoding establishes a shader store. Storage must be verified by
/// the pass owner and the root must have been created with that usage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Role {
    Sampled,
    Storage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Recipe {
    dimension: u8,
    first_mip: u32,
    mips: u32,
    first_layer: u32,
    layers: u32,
    engine_format: u8,
    packed_range: u32,
    packed_extent: u16,
}

pub(crate) fn normalize(req: &mut [u8; 28], shape: Shape, schedule: Schedule) -> Result<Recipe> {
    normalize_kind(req, shape, schedule, false)
}

/// w2-01: C06's keyed volumes use the same request as 2D aliases. Kind 3
/// infers type 10 (01BC9B26); `shape.layers` is the Vulkan layer count (one),
/// not the engine Z extent. Only full-Z inheritance is supported here.
pub(crate) fn normalize_kind(
    req: &mut [u8; 28],
    shape: Shape,
    schedule: Schedule,
    volume: bool,
) -> Result<Recipe> {
    let word = |at: usize| u32::from_le_bytes([req[at], req[at + 1], req[at + 2], req[at + 3]]);
    // 08516CB0: depth/stencil modes, alternate format routing and dimension
    // overrides beyond color 2D require their own consumer/backing contracts.
    ensure!(
        word(0) == 2 && req[24] == 0 && req[27] == 0,
        "unlowered view route/aspect"
    );
    ensure!(
        shape.mips != 0 && shape.mips <= 15 && (1..=0xfff).contains(&shape.layers),
        "invalid texture shape"
    );
    let dimension = match (volume, req[25]) {
        (true, 0) if shape.layers == 1 && !shape.force_array => 10,
        (false, 0) if shape.layers == 1 && !shape.force_array => 4,
        (false, 0 | 6) => 6,
        (false, 4) => 4,
        _ => anyhow::bail!("unlowered view dimension {}", req[25]),
    };
    let engine_format = if req[26] == 0 {
        shape.engine_format
    } else {
        req[26]
    };
    ensure!(
        engine_format == shape.engine_format,
        "format reinterpretation requires the backing's mutable-format contract"
    );
    let (total_mips, total_layers) = (u32::from(shape.mips), u32::from(shape.layers));
    let first_mip = word(4).min(total_mips - 1);
    let mips = word(8).min(total_mips - first_mip);
    let first_layer = word(12).min(total_layers - 1);
    let layers = word(16).min(total_layers - first_layer);
    // The title passes max(firstMip, +0x14) to the descriptor. Vulkan views
    // do not represent a separate absolute min-LOD without an extension.
    ensure!(
        mips != 0 && layers != 0 && word(20) <= first_mip && (dimension != 4 || layers == 1),
        "invalid or unlowered view range/min LOD"
    );
    for (at, value) in [(4, first_mip), (8, mips), (12, first_layer), (16, layers)] {
        req[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    req[26] = engine_format;
    // Stock only writes the inferred dimension in the non-tag-2 branch.
    if schedule == Schedule::Immediate {
        req[25] = dimension;
    }
    let whole = first_mip == 0 && first_layer == 0 && mips == total_mips && layers == total_layers;
    let (packed_range, packed_extent) = if whole {
        (u32::MAX, u16::MAX)
    } else {
        // 01BCABF0 packs the base layer through a 16-bit intermediate.
        (
            first_mip | u32::from((first_layer << 5) as u16) | (mips << 16) | (layers << 21),
            (u16::from(shape.mips) << 12) | shape.layers,
        )
    };
    Ok(Recipe {
        dimension,
        first_mip,
        mips,
        first_layer,
        layers,
        engine_format,
        packed_range,
        packed_extent,
    })
}

pub(crate) struct NativeView {
    pub(crate) view: vk::ImageView,
    pub(crate) image: vk::Image,
    pub(crate) range: vk::ImageSubresourceRange,
    pub(crate) format: vk::Format,
    device: Device,
    _backing: Backing,
}

impl Drop for NativeView {
    fn drop(&mut self) {
        // The backing and its device lease are still owned by self.
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

impl NativeView {
    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut crate::startup_frame_commands::FrameCommands,
        frame: crate::startup_frame_commands::FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

pub(crate) fn create(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    backing: Backing,
    recipe: Recipe,
    role: Role,
) -> Result<Arc<NativeView>> {
    let mapped =
        engine_format_to_vk(recipe.engine_format, 0).context("no verified mode-0 color format")?;
    let format = mapped.format;
    ensure!(
        mapped.aspect == vk::ImageAspectFlags::COLOR
            && backing.format == format
            && backing.image != vk::Image::null(),
        "native color backing format/handle mismatch"
    );
    let usage = match role {
        Role::Sampled => vk::ImageUsageFlags::SAMPLED,
        Role::Storage => vk::ImageUsageFlags::STORAGE,
    };
    ensure!(
        backing.usage.contains(usage),
        "view role absent in image creation usage"
    );
    let features = unsafe { instance.get_physical_device_format_properties(physical, format) };
    mapped.check_optimal_features(
        features.optimal_tiling_features,
        usage,
        vk::FormatFeatureFlags::empty(),
    )?;
    let (request_type, backing_kind) = match recipe.dimension {
        10 => (0, 3), // full-volume view inferred from a checked 3D placement
        other => (other, 1),
    };
    let view_type = engine_view_type_to_vk(request_type, backing_kind, u32::from(backing.shape.layers))
        .context("unsupported native view dimension")?;
    let range = vk::ImageSubresourceRange {
        aspect_mask: mapped.aspect,
        base_mip_level: recipe.first_mip,
        level_count: recipe.mips,
        base_array_layer: recipe.first_layer,
        layer_count: recipe.layers,
    };
    let mut usage_info = vk::ImageViewUsageCreateInfo::default().usage(usage);
    let info = vk::ImageViewCreateInfo::default()
        .image(backing.image)
        .format(format)
        .view_type(view_type)
        .components(mapped.swizzle)
        .subresource_range(range)
        .push_next(&mut usage_info);
    // The typed backing contract establishes the same device, optimal tiling,
    // single-sample color image, verified dimension, geometry and usage.
    let view = unsafe { device.create_image_view(&info, None) }.context("vkCreateImageView")?;
    Ok(Arc::new(NativeView {
        view,
        image: backing.image,
        range,
        format,
        device: device.clone(),
        _backing: backing,
    }))
}

/// Route registration is owned by a lowered engine caller, not by the hook.
/// The identity includes the untouched SysV return word (absolute PE VA).
#[derive(Clone)]
pub(crate) struct EntryRoute {
    pub(crate) key: ViewKey,
    pub(crate) return_word: usize,
    pub(crate) guest_backing: usize,
    pub(crate) shape: Shape,
    pub(crate) schedule: Schedule,
    pub(crate) role: Role,
    pub(crate) backing: RouteBacking,
}

#[derive(Clone)]
pub(crate) enum RouteBacking {
    Immediate(Backing),
    /// Query the producer's current placement. None means it has not yet
    /// placed or has been reset. Never resolve a stock console GPU address.
    Deferred(Arc<dyn Fn() -> Result<Option<PlacedBacking>> + Send + Sync>),
}

pub(crate) struct PlacedBacking {
    pub(crate) placement_generation: u64,
    pub(crate) backing: Backing,
}

// A real CPU record with stock-readable fields. +0x18 is NULL in the stock
// unmaterialized case and *never* a console descriptor on native paths.
// Admitted consumers use resolve(), even after materialization. Never pass
// this allocation to a stock vcall, descriptor dereference or free.
#[repr(C, align(16))]
struct CpuRecord([u8; 32]);
struct ViewRecord {
    cpu: Box<CpuRecord>,
    native: Option<Arc<NativeView>>,
    queued: Option<Arc<QueuedView>>,
}
#[derive(Default)]
struct State {
    routes: BTreeMap<(usize, usize, usize), EntryRoute>,
    views: BTreeMap<ViewKey, ViewRecord>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
// Readers never take this gate. In particular do not hold STATE through a
// Vulkan or viewlists call; a renderer callback can itself read the owner.
static MUTATION: Mutex<()> = Mutex::new(());

/// Device teardown: drop routes and records (alias views) before the viewlists
/// publications and the roots they alias. In-flight clones keep their objects.
pub(crate) fn retire_device() -> bool {
    let _mutation = MUTATION.lock().unwrap_or_else(|e| e.into_inner());
    let taken = STATE.lock().unwrap_or_else(|e| e.into_inner()).take();
    let live = taken.as_ref().is_some_and(|s| !s.views.is_empty() || !s.routes.is_empty());
    drop(taken);
    live
}

/// # Safety
/// The entire reader/teardown path of this caller is lowered. It may read
/// +8/+0x10/+0x12/+0x16, but MUST resolve the descriptor and retire through
/// this owner. The root's Vulkan device matches the startup device, its
/// registered shape describes a live color 2D image; tag-2 branch and slot
/// come from the engine owner. `key.cell` is dedicated to this alias, not
/// shared with another viewlists publisher. The raw constructor request is
/// live, writable and serialized with teardown. Root lookup must not re-enter
/// the texture-view mutation path.
pub(crate) unsafe fn register_route(route: EntryRoute) -> Result<()> {
    let _mutation = MUTATION
        .lock()
        .map_err(|_| anyhow::anyhow!("texture-view mutation lock poisoned"))?;
    ensure!(
        route.key.image != 0
            && route.key.cell != 0
            && route.key.generation != 0
            && route.return_word != 0
            && route.guest_backing != 0,
        "missing texture view provenance"
    );
    ensure!(
        match (&route.backing, route.schedule) {
            (RouteBacking::Immediate(root), Schedule::Immediate) => root.shape == route.shape,
            (RouteBacking::Deferred(_), Schedule::Deferred(_)) => true,
            _ => false,
        },
        "registered root shape or schedule mismatch"
    );
    let mut guard = STATE
        .lock()
        .map_err(|_| anyhow::anyhow!("texture-view owner poisoned"))?;
    let s = guard.get_or_insert_with(State::default);
    let tag = (route.key.image, route.return_word, route.guest_backing);
    ensure!(
        !s.routes.contains_key(&tag)
            && !s
                .routes
                .values()
                .any(|r| { (r.key.image, r.key.cell) == (route.key.image, route.key.cell) }),
        "ambiguous view route"
    );
    s.routes.insert(tag, route);
    Ok(())
}

impl ViewKey {
    fn list(self) -> lists::ViewKey {
        lists::ViewKey {
            owner: lists::OwnerKey {
                image: self.image,
                cell: self.cell as u64,
                generation: self.generation,
            },
            slot: 0,
        }
    }
}

struct QueuedView {
    route: EntryRoute,
    recipe: Recipe,
}

impl QueuedView {
    fn root(&self) -> Result<Option<PlacedBacking>> {
        let RouteBacking::Deferred(resolve_root) = &self.route.backing else {
            anyhow::bail!("missing deferred backing resolver");
        };
        let Some(root) = resolve_root()? else {
            return Ok(None);
        };
        ensure!(
            root.placement_generation != 0 && root.backing.shape == self.route.shape,
            "placement provenance/shape differs from queued view"
        );
        Ok(Some(root))
    }

    fn load(&self) -> Result<Option<Arc<NativeView>>> {
        let Some(root) = self.root()? else {
            return Ok(None);
        };
        with_startup_device(|instance, physical, device| {
            create(
                instance,
                physical,
                device,
                root.backing,
                self.recipe,
                self.route.role,
            )
        })
        .map(Some)
    }

    fn record(self: &Arc<Self>) -> lists::ViewRecord {
        let queued = Arc::clone(self);
        lists::ViewRecord {
            lane: lists::ViewLane::List10,
            key: self.route.key.list(),
            input: lists::ViewInput::Deferred(Arc::new(move || {
                let view = queued
                    .load()
                    .map_err(|_| lists::ViewError::RebuildFailed)?
                    .ok_or(lists::ViewError::NotReady)?;
                let layout = match queued.route.role {
                    Role::Sampled => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    Role::Storage => vk::ImageLayout::GENERAL,
                };
                Ok(lists::ResidentView {
                    binding: lists::ViewBinding::Image {
                        view: view.view,
                        layout,
                    },
                    lease: view,
                })
            })),
        }
    }
}

/// Resolve a real image view, not the CPU prefix's missing console field.
/// Deferred consumers use the shared List10 publication; a late alias
/// registered against an already placed root is immediately resident.
pub(crate) fn resolve(key: ViewKey) -> Result<Option<Arc<NativeView>>> {
    let queued = {
        let state = STATE
            .lock()
            .map_err(|_| anyhow::anyhow!("texture-view owner poisoned"))?;
        let Some(record) = state.as_ref().and_then(|s| s.views.get(&key)) else {
            return Ok(None);
        };
        if let Some(native) = &record.native {
            return Ok(Some(native.clone()));
        }
        record.queued.clone()
    };
    let Some(_) = queued else {
        return Ok(None);
    };
    match lists::resolve(lists::ViewLane::List10, key.list()) {
        Ok(view) => {
            Ok(Some(view.lease.clone().downcast::<NativeView>().map_err(
                |_| anyhow::anyhow!("List10 view lease type mismatch"),
            )?))
        }
        Err(lists::ViewError::NotReady) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

// Identify the full generation from an exact engine publication, without
// dereferencing the candidate CPU pointer. A native pointer in the wrong
// cell is never a stock operand (in particular, not a guest heap object).
fn publication_key(image: usize, cell: usize, record: usize) -> Result<Option<ViewKey>> {
    if record == 0 {
        return Ok(None);
    }
    let state = STATE.lock().map_err(|_| anyhow::anyhow!("texture-view owner poisoned"))?;
    let Some((&key, _)) = state.as_ref().and_then(|s| {
        s.views.iter().find(|(_, view)| std::ptr::from_ref(&*view.cpu) as usize == record)
    }) else {
        return Ok(None);
    };
    ensure!((key.image, key.cell) == (image, cell), "native texture publication in wrong cell");
    Ok(Some(key))
}

/// Outer None is a stock operand; Some(None) is a native pending publication.
/// The owned result carries the backing through use; a caller must retain it
/// with the actual recording, not cache its Vulkan handle alone.
pub(crate) fn acquire_publication(
    image: usize, cell: usize, record: usize,
) -> Result<Option<Option<Arc<NativeView>>>> {
    let _mutation = MUTATION.lock().map_err(|_| anyhow::anyhow!("texture-view mutation lock poisoned"))?;
    publication_key(image, cell, record)?.map(resolve).transpose()
}

/// The engine must serialize accesses to this publication with its teardown.
/// Only an exact native identity is cleared; stock runs unchanged otherwise.
pub(crate) fn retire_publication(image: usize, cell: usize, record: &mut usize) -> Result<bool> {
    let _mutation = MUTATION.lock().map_err(|_| anyhow::anyhow!("texture-view mutation lock poisoned"))?;
    let Some(key) = publication_key(image, cell, *record)? else { return Ok(false); };
    ensure!(retire_locked(key)?, "native texture publication disappeared during teardown");
    *record = 0;
    Ok(true)
}

/// Unpublish a route/record before retiring the backing. Clones held by a
/// command recording or submission keep both view and backing live.
pub(crate) fn retire(key: ViewKey) -> Result<bool> {
    let _mutation = MUTATION
        .lock()
        .map_err(|_| anyhow::anyhow!("texture-view mutation lock poisoned"))?;
    retire_locked(key)
}

fn retire_locked(key: ViewKey) -> Result<bool> {
    if STATE
        .lock()
        .map_err(|_| anyhow::anyhow!("texture-view owner poisoned"))?
        .as_ref()
        .and_then(|s| s.views.get(&key))
        .is_some_and(|r| r.queued.is_some())
    {
        lists::retire(key.list().owner)?;
    }
    let mut guard = STATE
        .lock()
        .map_err(|_| anyhow::anyhow!("texture-view owner poisoned"))?;
    let Some(s) = guard.as_mut() else {
        return Ok(false);
    };
    let retired_tag = s
        .routes
        .iter()
        .find(|(_, route)| route.key == key)
        .map(|(tag, _)| *tag);
    let retired_route = retired_tag.and_then(|tag| s.routes.remove(&tag));
    let record = s.views.remove(&key);
    drop(guard);
    drop(retired_route);
    Ok(record.is_some())
}

/// At an admitted entry, build a matching CPU record or queue its typed
/// recipe. Return 0=stock replay, 1=stock null-result epilogue, 2=focused
/// unsupported-native trap, otherwise the native-owned CPU record in RAX.
/// On native failure no newly built record survives; on unsupported input no
/// existing record or request is mutated. Serialize admitted mutation with
/// retirement and never call the producer or device with STATE held.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_textureview(
    image: usize,
    guest_backing: usize,
    request: *mut [u8; 28],
    old: usize,
    return_word: usize,
) -> usize {
    std::panic::catch_unwind(|| unsafe {
        entry(image, guest_backing, request, old, return_word).unwrap_or_else(|error| {
            eprintln!("SkylineVice texture-view entry: {error:#}");
            NATIVE_FRONTIER
        })
    })
    .unwrap_or(NATIVE_FRONTIER)
}

unsafe fn entry(
    image: usize,
    guest_backing: usize,
    request: *mut [u8; 28],
    old: usize,
    return_word: usize,
) -> Result<usize> {
    let tag = (image, return_word, guest_backing);
    // Normal stock callers need no mutation gate or pointer dereference.
    let matched = {
        let state = STATE.lock().map_err(|_| anyhow::anyhow!("texture-view owner poisoned"))?;
        let matched = state.as_ref().is_some_and(|s| s.routes.contains_key(&tag));
        if !matched && old != 0 {
            // Stock reuses/frees `old` on a new route. A host allocation may
            // never escape via a different guest backing or return address.
            ensure!(!state.as_ref().is_some_and(|s| s.views.iter().any(|(key, view)| {
                key.image == image && view.cpu.0.as_ptr().addr() == old
            })), "native texture-view prior on an unqualified route");
        }
        matched
    };
    if !matched {
        // A backing the texfamily owner created natively has no console data,
        // registry id or pool: the stock immediate arm cannot describe it.
        // Its view is that owner's record (same CPU fields, token at +0x18).
        if unsafe { crate::startup_prim_texfamily::is_native_immediate(image, guest_backing) } {
            ensure!(!request.is_null(), "texture-view request missing");
            let (status, record) = unsafe {
                crate::startup_prim_texfamily::texture_view_of_native(
                    image,
                    guest_backing,
                    request as usize,
                    old,
                )
            }?;
            ensure!(
                status == crate::startup_prim_texfamily::DONE,
                "view of native texfamily backing {guest_backing:#x} not lowered"
            );
            // w2-01: texfamily already handled any prior guest record on exhaustion.
            if record == 0 {
                return Ok(STOCK_NULL_EPILOGUE);
            }
            ensure!(record > NATIVE_FRONTIER, "invalid texfamily record {record:#x}");
            return Ok(record);
        }
        // A transient root natively placed by row 252: stock builds and queues the
        // guest record, the late arm publishes the native view beside it.
        if unsafe { crate::startup_prim_textureview_late::classify(image, guest_backing, request, old) }? {
            return Ok(LATE);
        }
        return Ok(STOCK);
    }
    let _mutation = MUTATION
        .lock()
        .map_err(|_| anyhow::anyhow!("texture-view mutation lock poisoned"))?;
    let (route, current) = {
        let guard = STATE
            .lock()
            .map_err(|_| anyhow::anyhow!("texture-view owner poisoned"))?;
        let state = guard.as_ref().context("missing admitted state")?;
        let route = state
            .routes
            .get(&tag)
            .cloned()
            .context("texture-view route retired during entry")?;
        let current = state
            .views
            .get(&route.key)
            .map_or(0, |r| r.cpu.0.as_ptr().addr());
        (route, current)
    };
    ensure!(
        !request.is_null() && old == current,
        "texture-view request or previous owner mismatch"
    );
    let vtable = image
        .checked_add(VIEW_VTABLE_RVA)
        .context("texture-view base wraps")?;
    // Only a provenance-qualified fully lowered caller can reach here.
    let mut bytes = unsafe { request.read_unaligned() };
    let recipe = normalize(&mut bytes, route.shape, route.schedule)?;
    let (native, queued) = match &route.backing {
        RouteBacking::Immediate(root) => {
            let created = with_startup_device(|instance, physical, device| {
                create(instance, physical, device, root.clone(), recipe, route.role)
            });
            match created {
                Ok(view) => (Some(view), None),
                Err(error) if error.downcast_ref::<vk::Result>().is_some() => {
                    let retired = STATE
                        .lock()
                        .map_err(|_| anyhow::anyhow!("texture-view owner poisoned"))?
                        .as_mut()
                        .and_then(|s| s.views.remove(&route.key));
                    drop(retired);
                    unsafe { request.write_unaligned(bytes) };
                    return Ok(STOCK_NULL_EPILOGUE);
                }
                Err(error) => return Err(error),
            }
        }
        RouteBacking::Deferred(_) => {
            let item = Arc::new(QueuedView {
                route: route.clone(),
                recipe,
            });
            if item.root()?.is_some() {
                // Late enqueue: materialize before returning and keep the
                // recipe in List10 for the next legitimate reset/redrain.
                lists::publish_placed(item.record())?;
            } else {
                // Keep the stock record and list position on EDX reuse.
                lists::upsert_pending(item.record())?;
            }
            (None, Some(item))
        }
    };
    let mut guard = STATE
        .lock()
        .map_err(|_| anyhow::anyhow!("texture-view owner poisoned"))?;
    let state = guard.as_mut().context("missing admitted state")?;
    let record = state.views.entry(route.key).or_insert_with(|| {
        let mut record = CpuRecord([0; 32]);
        record.0[..8].copy_from_slice(&vtable.to_le_bytes());
        record.0[0x11] = 3; // unchanged high byte of the stock 0x0314 seed
        ViewRecord {
            cpu: Box::new(record),
            native: None,
            queued: None,
        }
    });
    record.cpu.0[8..16].copy_from_slice(&guest_backing.to_le_bytes());
    record.cpu.0[0x10] = (recipe.dimension << 4) | 1;
    record.cpu.0[0x12..0x16].copy_from_slice(&recipe.packed_range.to_le_bytes());
    record.cpu.0[0x16..0x18].copy_from_slice(&recipe.packed_extent.to_le_bytes());
    let retired = std::mem::replace(&mut record.native, native);
    let old_queue = std::mem::replace(&mut record.queued, queued);
    let address = record.cpu.0.as_ptr().addr();
    drop(guard);
    drop((retired, old_queue));
    unsafe { request.write_unaligned(bytes) };
    Ok(address)
}

// ---- w2-19 ------------------------------------------------------------------------------
// Wave-2 package w2-19 (target/census/wave2/pkg-w2-19.tsv): boundary rows that an existing,
// caller-agnostic primitive owner already serves, pinned with the owner that serves them. No
// runtime change: every row below goes through the generic path of its primitive (no return
// admission was added). Rows that stay open (Mosaic draw 062B0FD0 interior, deferred-frame sRGB
// override at 0386AE66, the 084E4DA0 teardown tail and the live-context arm of RetailFadeDraw)
// are deliberately NOT listed here; see target/wk-r62-w2-19/handoff.md. ELF VAs throughout.
#[cfg(test)]
mod w2_19_served {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Owner {
        /// reader_draws DRAW-AUTO entry cut (0006E830): pointer-identity classification only.
        DrawAutoEntry,
        /// command_span rollover entry (011F7180): authenticated live TLS ctx, caller only logged.
        RolloverEntry,
        /// keyedextra INTERN entry (08514DC0): every caller recorded in the combination registry.
        InternRegistry,
        /// G2 C21 native D32S8 root at 0386A55C, then texfamily 01BCA490 (not denied) takes the
        /// stock tag-2 queue arm (0E3D1F08); row-252 F08 lowers mode 2 / 0x14 as the stencil plane.
        G2DepthSampledQueue,
        /// G5 C20 cut at 0386A676 inside the 0386A650 wrapper, admitted by outer return 0386ABEA.
        G5C20Wrapper,
        /// Deferred-frame bank (0386B19A) prebound root + textureview STOCK queue arm (0E3D1F10)
        /// lowered by row-252 to the prebound storage view.
        DeferredFrameQueue,
        /// prim_misc structured-factory cut 014C9BB4 (caller-agnostic, seeded source record).
        StructuredFactoryCut,
        /// textureview entry -> texfamily `texture_view_of_native` on a native immediate backing.
        TextureViewNative,
        /// Keyed 01BC6540 root (stock transient node) -> textureview STOCK queue arm (0E3D1F10)
        /// -> row-252 placement drain.
        TextureViewQueue,
        /// rawview_pool placement cut 01357E72 inside 01357CF0 (caller-agnostic).
        RawviewPlaceCut,
        /// texfamily retire cut at the 002F2630 shared backing destructor entry (all routes).
        BackingRetireEntry,
    }
    use Owner::*;

    /// (call site, return word, sink, owner). Sorted by site.
    const SERVED: &[(u32, u32, u32, Owner)] = &[
        (0x01A1_F407, 0x01A1_F40C, 0x0006_E830, DrawAutoEntry),
        (0x01A1_F47A, 0x01A1_F47F, 0x011F_7180, RolloverEntry),
        (0x0363_D85B, 0x0363_D860, 0x0851_4DC0, InternRegistry),
        (0x0363_D9A4, 0x0363_D9A9, 0x0851_4DC0, InternRegistry),
        (0x0386_A5A8, 0x0386_A5AD, 0x01BC_A490, G2DepthSampledQueue),
        (0x0386_ABE5, 0x0386_ABEA, 0x0386_A650, G5C20Wrapper),
        (0x0386_B0A6, 0x0386_B0AB, 0x01BC_9780, DeferredFrameQueue),
        (0x0395_0ACB, 0x0395_0AD0, 0x014C_9990, StructuredFactoryCut),
        (0x041E_A77D, 0x041E_A782, 0x01BC_9780, TextureViewNative),
        (0x041E_A84B, 0x041E_A850, 0x01BC_9780, TextureViewNative),
        (0x041E_A90C, 0x041E_A911, 0x01BC_9780, TextureViewNative),
        (0x041E_AA1A, 0x041E_AA1F, 0x01BC_9780, TextureViewNative),
        (0x041E_AB38, 0x041E_AB3D, 0x01BC_9780, TextureViewNative),
        (0x041E_AC09, 0x041E_AC0E, 0x01BC_9780, TextureViewQueue),
        (0x041E_ACA9, 0x041E_ACAE, 0x01BC_9780, TextureViewQueue),
        (0x041E_AD49, 0x041E_AD4E, 0x01BC_9780, TextureViewQueue),
        (0x041E_B121, 0x041E_B126, 0x01BC_9780, TextureViewNative),
        // 062B0FD0 (Mosaic draw): primitive owners are caller-agnostic, but the enclosing entry
        // is the row-179 Mosaic guard; with the native Mosaic owner active it traps first.
        (0x062B_126E, 0x062B_1273, 0x0006_E830, DrawAutoEntry),
        (0x062B_1532, 0x062B_1537, 0x011F_7180, RolloverEntry),
        (0x084E_3297, 0x084E_329C, 0x0135_7CF0, RawviewPlaceCut),
        (0x084E_515B, 0x084E_5160, 0x002F_2630, BackingRetireEntry),
        (0x084E_51CC, 0x084E_51D1, 0x002F_2630, BackingRetireEntry),
        (0x084E_5492, 0x084E_5497, 0x002F_2630, BackingRetireEntry),
        (0x08C1_0D8A, 0x08C1_0D8F, 0x011F_7180, RolloverEntry),
    ];

    const IMAGE: usize = 0x1_0000_0000;
    const PE: usize = 0x10000;

    #[test]
    fn w2_19_rows_are_unique_direct_calls() {
        assert_eq!(SERVED.len(), 24, "w2-19: 24 served of 32 package rows");
        assert!(SERVED.windows(2).all(|w| w[0].0 < w[1].0), "sorted and unique by site");
        for &(site, ret, sink, _) in SERVED {
            assert_eq!(ret, site + 5, "{site:08X}: direct E8 call");
            assert_ne!(sink, 0);
        }
    }

    #[test]
    fn w2_19_texfamily_rows_are_not_denied() {
        // 01BCA490 / 01BC9780-over-native rows reach the texfamily primitive only if their
        // return word is outside EXISTING_ARM_RETURNS (the per-callsite arm deny list).
        for &(site, ret, _, owner) in SERVED {
            if matches!(owner, G2DepthSampledQueue | TextureViewNative) {
                assert!(
                    crate::startup_prim_texfamily::return_admitted(IMAGE, IMAGE + PE + ret as usize),
                    "{site:08X}: return {ret:08X} is denied by an existing texfamily arm"
                );
            }
        }
    }

    #[test]
    fn w2_19_fixed_owner_cuts_are_installed_by_their_modules() {
        // G5 C20: the wrapper cut that serves 0386ABE5 through its outer return 0386ABEA.
        assert!(crate::startup_row180_ph_g5::cut_sites().contains(&0x0386_A676));
        // keyedextra intern entry is the sink itself and is not return-gated.
        assert_eq!(crate::startup_prim_keyedextra::INTERN_ENTRY, 0x0851_4DC0);
        assert!(SERVED
            .iter()
            .filter(|row| row.3 == InternRegistry)
            .all(|row| crate::startup_prim_keyedextra::SAMPLED_RETURNS.binary_search(&row.1).is_err()));
    }
}
