//! Native same-backing texture views for retail ELF 01BC9780. 01BC9700
//! constructs a request and calls this same entry; it does not own resources.
//! No AGC descriptor or legacy 0E3D1F10 list node is allocated or written.
//! Admission is explicit: the producer must provide a native backing and the
//! calling path must use resolve() instead of the console descriptor field.
//! Unrouted calls on a backing created natively by the texfamily owner are
//! served by that owner's view record (token at +0x18); stock cannot describe
//! a backing without console data, so an unlowered request traps instead.

use crate::renderer_memory::with_startup_device;
use crate::startup_transient_access::row252_placement::PlacedHandle;
use crate::startup_transient_access::row252_placement::TransientKey;
use crate::startup_transient_access::row252_placement::find_placed_transient;
use crate::startup_prim_formats::{engine_format_to_vk, engine_view_type_to_vk};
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
struct Recipe {
    dimension: u8,
    first_mip: u32,
    mips: u32,
    first_layer: u32,
    layers: u32,
    engine_format: u8,
    packed_range: u32,
    packed_extent: u16,
}

fn normalize(req: &mut [u8; 28], shape: Shape, schedule: Schedule) -> Result<Recipe> {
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
    let dimension = match req[25] {
        0 if shape.layers == 1 && !shape.force_array => 4,
        0 => 6,
        4 => 4,
        6 => 6,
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

fn create(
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
    let view_type = engine_view_type_to_vk(recipe.dimension, 1, u32::from(backing.shape.layers))
        .context("unsupported native 2D view dimension")?;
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
    // The emitter's typed Backing contract establishes the same Vulkan device,
    // optimal tiling, 2D single-sampled image, verified shape and usage.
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

/// Bind to the exact row-252 owner key and slot; never use the legacy VA.
pub(crate) fn deferred_for_placement(
    image: usize,
    slot: u8,
    key: TransientKey,
    shape: Shape,
) -> RouteBacking {
    RouteBacking::Deferred(Arc::new(move || {
        let Some(placed) = find_placed_transient(image as *const u8, key)? else {
            return Ok(None);
        };
        let PlacedHandle::Image {
            image,
            format,
            usage,
            layers,
            mip_levels,
            ..
        } = placed.handle
        else {
            anyhow::bail!("List10 texture recipe matched a buffer backing");
        };
        ensure!(
            placed.slot == usize::from(slot)
                && layers == u32::from(shape.layers)
                && mip_levels == u32::from(shape.mips),
            "List10 placed root slot/shape mismatch"
        );
        Ok(Some(PlacedBacking {
            placement_generation: placed.generation,
            backing: Backing {
                image,
                format,
                usage,
                shape,
                lease: Arc::new(placed),
            },
        }))
    }))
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
                status == crate::startup_prim_texfamily::DONE && record > NATIVE_FRONTIER,
                "view of native texfamily backing {guest_backing:#x} not lowered"
            );
            return Ok(record);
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
