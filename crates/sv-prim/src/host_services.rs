//! Arena-owned services the primitive owners call back into (r72 main merge).
//!
//! The r57-r71 producers (late texture views, grid roots, post-group placement,
//! native pass tables, row-181 vertices, the worker frame) stay in the arena;
//! sv-prim reaches them only through this one function-pointer table. The arena
//! installs it once at DLL load (`register_composition_services`, `.CRT$XCU`),
//! before any title hook can run. Without an installed table (standalone
//! fixtures) every hook answers "not mine", which is exactly the behaviour the
//! former `cfg(reader_chokes_fixture)` builds compiled in.
use crate::startup_prim_rawview::RootBacking;
use crate::startup_reader_chokes::{NativeBinding, Recording};
use crate::startup_reader_chokes::startup_reader_deferred::FrameIdentity;
use crate::startup_reader_draws::{BufferSlice, SlotKey};
use anyhow::{Context, Result};
use ash::vk;
use std::any::Any;
use std::sync::OnceLock;
use sv_frame::startup_frame_commands::FrameGeneration;

/// Post-group placement lease (`startup_postgroup_map::Lease`), by value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlacementLease {
    pub id: u64,
    pub generation: u64,
}

/// Row-181 vertex record 0 (`startup_row181_vertices::draw_stream_zero`). The
/// boxed lease keeps the native buffer alive for the draw that consumes it.
pub struct DrawStreamZero {
    pub vertex_count: u32,
    pub buffer: vk::Buffer,
    pub lease: Box<dyn Any>,
}

/// Reader of the frame's rotating roots (`StartupFrameRoots::read_slot`).
pub type RotatingRoots = Box<dyn Fn(u16, FrameGeneration) -> Result<Option<BufferSlice>>>;

/// `(bound image, identity, active frame, output slot, has primary)` of the
/// worker's first frame, read without a mutable worker borrow.
pub type DeferredOwner = (usize, FrameIdentity, FrameGeneration, u32, bool);

pub type DeferredWork<'w> = &'w mut dyn FnMut(&mut Recording<'_>) -> Result<()>;

pub struct PrimHostServices {
    // Late texture views (`startup_prim_textureview_late`).
    pub textureview_late_classify: unsafe fn(usize, usize, *mut [u8; 28], usize) -> Result<bool>,
    pub textureview_late_retire: fn(usize, usize) -> bool,
    pub textureview_late_retire_device: fn() -> bool,
    pub textureview_late_volume_binding: fn(usize, usize) -> Result<Option<NativeBinding>>,
    // Post-group placement registry (`startup_postgroup_map::PLACEMENT`).
    pub placement_claim_exclusive: fn(u64, u64, u64) -> Result<PlacementLease>,
    pub placement_release: fn(u64, PlacementLease) -> bool,
    // Shared grid-root owner (`startup_prim_grid_roots`).
    pub grid_root_retire_post_shell: fn(usize, usize),
    pub grid_root_prerender_store: fn(usize, usize, usize) -> u32,
    pub grid_root_admit: unsafe fn(usize, u32, *const u8) -> u32,
    /// Copy-region buffer roots: row-180 C08 triple, then the G5 grid roots.
    pub copy_buffer_root: fn(usize, usize) -> Option<RootBacking>,
    // Worker frame (`startup_worker_context` / `startup_output`).
    pub deferred_owner: fn() -> Option<DeferredOwner>,
    pub acquired_primary_slot: fn() -> Option<(FrameGeneration, u32, u32)>,
    pub deferred_recorder: for<'w> fn(usize, usize, DeferredWork<'w>) -> Result<bool>,
    pub rotating_roots_for_draw: fn(usize, usize) -> Option<RotatingRoots>,
    // Reader draw owners.
    pub take_txd_sample: unsafe fn(usize, usize, usize, SlotKey, usize) -> Result<Option<NativeBinding>>,
    pub draw_stream_zero: fn(usize, usize) -> Result<Option<DrawStreamZero>>,
    pub pass_is_native: fn(usize, usize) -> bool,
    pub native_pass_slots: fn(usize, usize) -> Result<Vec<SlotKey>>,
    pub is_terrain_pass: unsafe fn(usize, usize) -> bool,
    pub enter_native_emitter: fn(usize) -> Box<dyn Any>,
}

static SERVICES: OnceLock<PrimHostServices> = OnceLock::new();

/// Idempotent; the first registration wins.
pub fn register(services: PrimHostServices) {
    SERVICES.get_or_init(|| services);
}

pub(crate) fn get() -> Option<&'static PrimHostServices> {
    SERVICES.get()
}

pub(crate) unsafe fn textureview_late_classify(
    image: usize,
    backing: usize,
    request: *mut [u8; 28],
    old: usize,
) -> Result<bool> {
    match get() {
        Some(s) => unsafe { (s.textureview_late_classify)(image, backing, request, old) },
        None => Ok(false),
    }
}

pub(crate) fn textureview_late_retire(image: usize, view: usize) -> bool {
    get().is_some_and(|s| (s.textureview_late_retire)(image, view))
}

pub(crate) fn textureview_late_retire_device() -> bool {
    get().is_some_and(|s| (s.textureview_late_retire_device)())
}

pub(crate) fn textureview_late_volume_binding(image: usize, record: usize) -> Result<Option<NativeBinding>> {
    match get() {
        Some(s) => (s.textureview_late_volume_binding)(image, record),
        None => Ok(None),
    }
}

pub(crate) fn placement_claim_exclusive(address: u64, span: u64, owner: u64) -> Result<PlacementLease> {
    let s = get().context("no post-group placement owner registered")?;
    (s.placement_claim_exclusive)(address, span, owner)
}

pub(crate) fn placement_release(address: u64, lease: PlacementLease) -> bool {
    get().is_some_and(|s| (s.placement_release)(address, lease))
}

pub(crate) fn grid_root_retire_post_shell(image: usize, root: usize) {
    if let Some(s) = get() {
        (s.grid_root_retire_post_shell)(image, root);
    }
}

/// `None` = no grid-root owner (stock keeps the store).
pub(crate) fn grid_root_prerender_store(image: usize, frame: usize, record: usize) -> Option<u32> {
    get().map(|s| (s.grid_root_prerender_store)(image, frame, record))
}

pub(crate) unsafe fn grid_root_admit(image: usize, return_elf: u32, spill: *const u8) -> Option<u32> {
    get().map(|s| unsafe { (s.grid_root_admit)(image, return_elf, spill) })
}

pub(crate) fn copy_buffer_root(image: usize, object: usize) -> Option<RootBacking> {
    get().and_then(|s| (s.copy_buffer_root)(image, object))
}

pub(crate) fn deferred_owner() -> Option<DeferredOwner> {
    get().and_then(|s| (s.deferred_owner)())
}

pub(crate) fn acquired_primary_slot() -> Option<(FrameGeneration, u32, u32)> {
    get().and_then(|s| (s.acquired_primary_slot)())
}

pub(crate) fn deferred_recorder(image: usize, ctx: usize, work: DeferredWork<'_>) -> Result<bool> {
    match get() {
        Some(s) => (s.deferred_recorder)(image, ctx, work),
        None => Ok(false),
    }
}

pub(crate) fn rotating_roots_for_draw(image: usize, ctx: usize) -> Option<RotatingRoots> {
    get().and_then(|s| (s.rotating_roots_for_draw)(image, ctx))
}

pub(crate) unsafe fn take_txd_sample(
    image: usize,
    ctx: usize,
    pass: usize,
    key: SlotKey,
    record: usize,
) -> Result<Option<NativeBinding>> {
    match get() {
        Some(s) => unsafe { (s.take_txd_sample)(image, ctx, pass, key, record) },
        None => Ok(None),
    }
}

pub(crate) fn draw_stream_zero(image: usize, shell: usize) -> Result<Option<DrawStreamZero>> {
    match get() {
        Some(s) => (s.draw_stream_zero)(image, shell),
        None => Ok(None),
    }
}

pub(crate) fn pass_is_native(image: usize, pass: usize) -> bool {
    get().is_some_and(|s| (s.pass_is_native)(image, pass))
}

pub(crate) fn native_pass_slots(image: usize, pass: usize) -> Result<Vec<SlotKey>> {
    let s = get().context("no native pass-table owner registered")?;
    (s.native_pass_slots)(image, pass)
}

pub(crate) unsafe fn is_terrain_pass(image: usize, pass: usize) -> bool {
    get().is_some_and(|s| unsafe { (s.is_terrain_pass)(image, pass) })
}

pub(crate) fn enter_native_emitter(ctx: usize) -> Option<Box<dyn Any>> {
    get().map(|s| (s.enter_native_emitter)(ctx))
}
