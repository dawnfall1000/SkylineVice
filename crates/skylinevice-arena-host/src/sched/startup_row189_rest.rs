//! Row 189 sky/ambient buffer producers and the vehicle interior depth-bounds
//! state/warmup. Guest GPU publications remain null.
use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_map_states::{MapColorKey, MapDepthStencilKey};
use crate::startup_guard_log::effect_bridge_result;
use crate::vk_formats::{EngineVkFormat, engine_depth_attachment_to_vk, engine_format_to_vk};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

// Reader coverage, opt-in and the shared gate guard for the vehicle cuts.
#[path = "startup_row189_readers.rs"]
pub(crate) mod readers;

const SHIFT: usize = 0x10000;
static SKY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189RestGlobal1"));
static AMBIENT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189RestGlobal2"));
static SKY_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189RestGlobal3"));
static SKY_VIEW: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189RestGlobal0D51BD88"));
const STOCK: u64 = 0;
const NATIVE: u64 = 1;
const REJECT: u64 = 2;
const FAILED: u64 = 3;

#[derive(Clone)]
pub(crate) struct Row189Buffer {
    pub(crate) backing: Arc<OwnedBuffer>,
    pub(crate) alias_bytes: Option<u64>,
    pub(crate) generation: u64,
    bytes: u64,
}
impl Row189Buffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.backing.handle())
            .offset(0)
            .range(self.bytes)
    }
}
static BUFFERS: Mutex<BTreeMap<(usize, usize), Row189Buffer>> = Mutex::new(BTreeMap::new());
static GENERATION: AtomicU64 = AtomicU64::new(1);

pub(crate) fn acquire(image: usize, cell: usize) -> Option<Row189Buffer> {
    BUFFERS
        .lock()
        .ok()?
        .get(&(image, cell))
        .filter(|buffer| cell != (*SKY_ROOT) || buffer.alias_bytes.is_some())
        .cloned()
}

/// Invoked by the integrator's device teardown after the device is idle.
pub(crate) fn retire_device() -> bool {
    let buffers = std::mem::take(&mut *BUFFERS.lock().unwrap_or_else(|e| e.into_inner()));
    let vehicle = std::mem::take(&mut *VEHICLE.lock().unwrap_or_else(|e| e.into_inner()));
    !buffers.is_empty() || !vehicle.is_empty()
}

unsafe fn guest<T: Copy>(p: usize, offset: usize) -> T {
    unsafe { ((p + offset) as *const T).read_unaligned() }
}

fn allocate(bytes: &[u8], usage: vk::BufferUsageFlags) -> Result<Arc<OwnedBuffer>> {
    with_startup_device(|instance, physical, device| {
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        let limit = if usage == vk::BufferUsageFlags::UNIFORM_BUFFER {
            properties.limits.max_uniform_buffer_range
        } else {
            properties.limits.max_storage_buffer_range
        };
        ensure!(
            bytes.len() <= limit as usize,
            "row 189 buffer exceeds descriptor range"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                bytes.len() as u64,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )
        }?;
        unsafe { buffer.write_full(bytes)? };
        Ok(Arc::new(buffer))
    })
}

/// The byte-checked caller passes its `_SAVE` integer spill. Its original
/// call/stack arguments and the data descriptor still belong to the title.
/// The cold sky/ambient sources are actual aligned stack bytes, not a zero seed.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row189_rest_buffer(
    image: usize,
    site: u32,
    spill: usize,
    frame: usize,
) -> u64 {
    effect_bridge_result("row 189 buffer", || {
        ensure!(
            image != 0 && spill != 0 && frame != 0,
            "missing title mapping or frame"
        );
        // `_SAVE` integer spill: R11/R10/R9/R8/RDI/RSI/RDX/RCX/RAX,
        // then flags, the preserved red zone and the original return word.
        let r9: usize = unsafe { guest(spill, 0x10) };
        let r8: usize = unsafe { guest(spill, 0x18) };
        let rdi: usize = unsafe { guest(spill, 0x20) };
        let rsi: usize = unsafe { guest(spill, 0x28) };
        let rdx: usize = unsafe { guest(spill, 0x30) };
        let rcx: usize = unsafe { guest(spill, 0x38) };
        let stack: usize = spill + 0xd8;
        let cell = match site {
            _ if site == (sv_core::sym!("Row189RestProducersAnchor6") as u32) => (*SKY),
            _ if site == (sv_core::sym!("Row189RestProducersAnchor9") as u32) => (*AMBIENT),
            _ if site == (sv_core::sym!("Row189RestProducersAnchor12") as u32) || site == (sv_core::sym!("Row189RestProducersAnchor14") as u32) => (*SKY_ROOT),
            _ => anyhow::bail!("unknown row 189 buffer site {site:#x}"),
        };
        let object = image + SHIFT + cell;
        let mut registry = BUFFERS
            .lock()
            .ok()
            .context("row 189 buffer registry poisoned")?;
        if site == (sv_core::sym!("Row189RestProducersAnchor14") as u32) {
            let Some(root) = registry.get_mut(&(image, (*SKY_ROOT))) else {
                return Ok(STOCK);
            };
            ensure!(
                rdi == 0
                    && rdx == 0
                    && rsi == frame - 0x200
                    && unsafe { guest::<[u32; 3]>(rsi, 0) } == [0, u32::MAX, 0]
                    && unsafe { guest::<usize>(image + SHIFT + (*SKY_VIEW), 0) } == 0
                    && root.alias_bytes.is_none(),
                "unexpected sky full-range alias"
            );
            root.alias_bytes = Some(0x180);
            return Ok(NATIVE);
        }
        let is_root = cell == (*SKY_ROOT);
        let old = if is_root {
            unsafe { guest::<usize>(object, 0) != 0 }
        } else {
            unsafe { guest::<u32>(object, 8) != 0 }
        };
        if !is_root && registry.contains_key(&(image, cell)) {
            ensure!(
                old && unsafe { guest::<usize>(object, 0x18) } == 0,
                "native uniform shell changed unexpectedly"
            );
            return Ok(NATIVE); // same early initialized-object result as stock
        }
        if old {
            return Ok(STOCK);
        }
        ensure!(
            !registry.contains_key(&(image, cell)),
            "duplicate sky buffer root"
        );
        let (desc, source, len, usage) = if is_root {
            ensure!(
                rdi as u32 == 0x20
                    && rsi as u32 == 0xc
                    && rdx as u32 == 1
                    && r8 as u32 == 0x88
                    && r9 as u32 == 0
                    && rcx == frame - 0x1d8
                    && unsafe { guest::<[usize; 3]>(stack, 0) } == [0x2d, 0, 0]
                    && unsafe { guest::<usize>(image + SHIFT + (*SKY_VIEW), 0) } == 0,
                "unexpected sky buffer factory arguments"
            );
            (
                rcx,
                frame - 0x1a0,
                0x180,
                vk::BufferUsageFlags::STORAGE_BUFFER,
            )
        } else {
            let count = if cell == (*SKY) { 0xf } else { 0x12 };
            ensure!(
                rdi == object
                    && rsi as u32 == count
                    && rdx as u32 == 16
                    && rcx as u32 == 1
                    && r9 as u32 == 0x104
                    && unsafe { guest::<usize>(stack, 0) } == 0
                    && r8
                        == ((frame - if cell == (*SKY) { 0x18 } else { 0x10 }) & !0x1f) - 0x60 + 0x18
                    && unsafe { guest::<usize>(object, 0x18) } == 0
                    && unsafe { guest::<usize>(object, 0x28) } == 0,
                "unexpected sky/ambient uniform factory arguments"
            );
            (
                r8,
                stack + 16,
                count as usize * 16,
                vk::BufferUsageFlags::UNIFORM_BUFFER,
            )
        };
        ensure!(
            unsafe { guest::<[usize; 2]>(desc, 0) } == [source, len]
                && unsafe { guest::<[u8; 21]>(desc, 0x10) } == [0; 21],
            "unexpected buffer source recipe"
        );
        let mut bytes = vec![0u8; len];
        // Copy actual machine bytes (including indeterminate stock stack residue)
        // before any ownership change. Do not interpret them as typed fields.
        unsafe {
            core::arch::asm!("cld", "rep movsb", inout("rsi") source => _,
            inout("rdi") bytes.as_mut_ptr() => _, inout("rcx") len => _, options(nostack));
        }
        let backing = match allocate(&bytes, usage) {
            Ok(backing) => backing,
            Err(error) => {
                eprintln!("SkylineVice row 189 buffer {cell:#x}: {error:#}");
                return Ok(FAILED);
            }
        };
        let generation = GENERATION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .ok()
            .context("row 189 buffer generation exhausted")?;
        if !is_root {
            // Same engine scalar fields as 02C1F43B..497; never publish console data or view.
            unsafe {
                let put16 = |offset, value| ((object + offset) as *mut u16).write_unaligned(value);
                let put32 = |offset, value| ((object + offset) as *mut u32).write_unaligned(value);
                put16(0xc, (guest::<u16>(object, 0xc) & 0xf000) | 16);
                put16(0xe, 0x104);
                put16(0x10, (guest::<u16>(object, 0x10) & 0x8040) | 0x1601);
                put32(0x14, 0);
                put32(8, rsi as u32);
            }
        }
        registry.insert(
            (image, cell),
            Row189Buffer {
                backing,
                alias_bytes: None,
                generation,
                bytes: len as u64,
            },
        );
        Ok(NATIVE)
    })
    .unwrap_or(REJECT)
}

/// Reader guards and exact teardown edges are separately byte checked.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row189_rest_lifetime(
    image: usize,
    cell: usize,
    retire: u32,
) -> u32 {
    effect_bridge_result("row 189 buffer lifetime", || {
        ensure!(
            [*SKY, *AMBIENT, *SKY_ROOT].contains(&cell),
            "unexpected row 189 buffer cell"
        );
        let mut registry = BUFFERS
            .lock()
            .ok()
            .context("row 189 buffer registry poisoned")?;
        if retire == 1 {
            registry.remove(&(image, cell));
        } else {
            ensure!(
                !registry.contains_key(&(image, cell)),
                "unlowered row 189 buffer reader {cell:#x}"
            );
        }
        Ok(0)
    })
    .unwrap_or(2)
}

// ---------------------------------------------------------------------------
// Vehicle interior depth-bounds color state and warmup (03C5CE50 / 03C5CED0)
// ---------------------------------------------------------------------------

static VEHICLE_PASS_GLOBAL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189RestGlobal0AAE2448"));
static VEHICLE_STATE_GLOBAL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row189VehicleDepthStateStateGlobal"));
static VEHICLE_DEPTH_GLOBAL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WitnessR25WitnessGenG174"));
static VEHICLE_RASTER_GLOBAL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1"));
static FXDB_PUBLISHED: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1"));
const VEHICLE_STAGE_MASK: u32 = 0x000f_ffff;
/// Retail attachment bytes of the warmup record at 03C5CF67..03C5CF6E:
/// color slot 0 = engine format 0x22, depth/stencil = engine format 0x14.
const VEHICLE_ATTACHMENTS: [u8; 10] = [0x22, 0, 0, 0, 0, 0, 0, 0, 0x14, 0];
const DEFAULT_ROW: [u8; 8] = [0x00, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01, 0x0f];
/// ClearDisabledDepthStencilState (stock id at E7BB7C0), same bytes as the
/// mounted ScreenTrail owner, which names the same stock ids.
const CLEAR_DISABLED_DEPTH: [u8; 24] = [
    0, 0, 8, 0, 255, 255, 1, 1, 1, 8, 1, 1, 1, 8, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1,
];
/// StartupRasterPreset2 (stock id at E7691C6): filled, no cull, unclamped.
const RASTER_PRESET_2: [u8; 16] = [3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0];

fn vehicle_key() -> [u8; 68] {
    // 03C5CE73..03C5CE99: dword 0x100 then RT0 `01 02 02 05 02 02 05 03`
    // (blend on, ONE/ONE/MAX for color and alpha, write RG) and seven default rows.
    let mut key = [0u8; 68];
    key[..4].copy_from_slice(&[0, 1, 0, 0]);
    key[4..12].copy_from_slice(&[1, 2, 2, 5, 2, 2, 5, 3]);
    for row in key[12..].chunks_exact_mut(8) {
        row.copy_from_slice(&DEFAULT_ROW);
    }
    key
}

/// Native, typed form of the vehicle depth-bounds pass configuration that the
/// stock registration would have interned. Row resolution against effects stays
/// with the draw lowering: it needs the title's per-effect pass slot table.
#[allow(dead_code)] // Read by the lowered vehicle interior draw.
pub(crate) struct VehicleConfiguration {
    pub(crate) generation: u64,
    /// Engine pass id for `vehicleinteriordepthbounds_draw` (`329C50`).
    pub(crate) pass: u8,
    pub(crate) stage_mask: u32,
    /// Stock ids that the unported draw `03257D4C` publishes at context `+0x12228`.
    pub(crate) color_state_id: u16,
    pub(crate) depth_state_id: u16,
    pub(crate) raster_state_id: u8,
    pub(crate) color: MapColorKey,
    pub(crate) blend: vk::PipelineColorBlendAttachmentState,
    pub(crate) depth_stencil: MapDepthStencilKey,
    pub(crate) raster_key: [u8; 16],
    pub(crate) color_format: EngineVkFormat,
    pub(crate) depth_format: EngineVkFormat,
}

#[derive(Default)]
struct VehicleSlot {
    interned: Option<(u16, MapColorKey)>,
    configuration: Option<Arc<VehicleConfiguration>>,
}
static VEHICLE: Mutex<BTreeMap<usize, VehicleSlot>> = Mutex::new(BTreeMap::new());

#[allow(dead_code)] // Called by the lowered vehicle interior draw.
pub(crate) fn vehicle_configuration(image: usize) -> Option<Arc<VehicleConfiguration>> {
    VEHICLE.lock().ok()?.get(&image)?.configuration.clone()
}

/// Post-interner cut at 03C5CEA3 (`mov [0AAE244C], ax`): AX = stock id the
/// original `0135D470` returned for the 68-byte key still on the caller's stack
/// at `rbp-0x54`. The stock interner keeps running (its table words and ids are
/// engine data read by `03C5CEF9` and `03257D4C`); this retains the typed key.
/// 0 continue stock store, 2 trap on a different key.
///
/// # Safety
/// `frame` is the guest RBP of 03C5CE50 at the byte-checked cut.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row189_rest_vehicle_state(
    image: usize,
    id: u32,
    frame: usize,
) -> u32 {
    effect_bridge_result("row 189 vehicle color state", || {
        ensure!(image != 0 && frame != 0, "missing vehicle state frame");
        if !readers::vehicle_cuts_enabled(image) {
            return Ok(0); // Inert unless opted in with every reader covered: stock store replays.
        }
        let key: [u8; 68] = unsafe { guest(frame - 0x54, 0) };
        ensure!(key == vehicle_key(), "unexpected vehicle color key");
        ensure!(id != 0 && id <= u32::from(u16::MAX), "invalid vehicle color state id");
        let color = MapColorKey::from_engine_bytes(key);
        ensure!(
            (0..8).all(|slot| color.attachment(slot).is_some()),
            "vehicle color key has an unsupported field"
        );
        let mut registry = VEHICLE.lock().ok().context("vehicle registry poisoned")?;
        let slot = registry.entry(image).or_default();
        slot.interned = Some((id as u16, color));
        slot.configuration = None; // A new interning starts a new warmup generation.
        Ok(0)
    })
    .unwrap_or(2)
}

/// Warmup registration `03C5CFB2 -> 025238A0(pass, 0xFFFFF, &attach, &state, -1, -1, 0, 0)`.
/// Admits only the exact stock arguments built at 03C5CF0..03C5CFB0 (the state record
/// must carry the id just interned). Retains the typed configuration. The stock
/// call enumerates the published FXDB effects at `0E3F2000`; with none published
/// it takes the lock, matches nothing and returns, so the native regime skips it.
/// With published stock effects the original registration runs unchanged.
/// 0 stock, 1 native (skip), 2 contract reject.
///
/// # Safety
/// `spill`/`frame` are the byte-checked thunk's `_SAVE` spill and the guest RBP.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row189_rest_vehicle_warmup(
    image: usize,
    site: u32,
    spill: usize,
    frame: usize,
) -> u64 {
    effect_bridge_result("row 189 vehicle warmup", || {
        ensure!(
            image != 0 && spill != 0 && frame != 0 && site == (sv_core::sym!("Row189RestVehicleWarmupAnchor5") as u32),
            "missing vehicle warmup frame"
        );
        if !readers::vehicle_cuts_enabled(image) {
            return Ok(STOCK); // Inert unless opted in with every reader covered.
        }
        let r9: usize = unsafe { guest(spill, 0x10) };
        let r8: usize = unsafe { guest(spill, 0x18) };
        let rdi: usize = unsafe { guest(spill, 0x20) };
        let rsi: usize = unsafe { guest(spill, 0x28) };
        let rdx: usize = unsafe { guest(spill, 0x30) };
        let rcx: usize = unsafe { guest(spill, 0x38) };
        let stack = spill + 0xd8; // `_SAVE` +0xD0 is the original return word.
        let pass = unsafe { guest::<u32>(image + SHIFT + (*VEHICLE_PASS_GLOBAL), 0) };
        let state_id = unsafe { guest::<u16>(image + SHIFT + (*VEHICLE_STATE_GLOBAL), 0) };
        let depth_id = unsafe { guest::<u16>(image + SHIFT + (*VEHICLE_DEPTH_GLOBAL), 0) };
        let raster_id = unsafe { guest::<u8>(image + SHIFT + (*VEHICLE_RASTER_GLOBAL), 0) };
        ensure!(
            rdi == usize::from(pass as u8)
                && pass <= 0xff
                && rsi == VEHICLE_STAGE_MASK as usize
                && rdx == frame - 0x40
                && rcx == frame - 0x50
                && r8 as u32 == u32::MAX
                && r9 as u32 == u32::MAX
                && unsafe { guest::<[usize; 2]>(stack, 0) } == [0, 0],
            "unexpected vehicle warmup arguments"
        );
        // Each record is `{pointer, count = 1}`; the stock data are 10 and 6 bytes.
        let attach = unsafe { guest::<usize>(rdx, 0) };
        let states = unsafe { guest::<usize>(rcx, 0) };
        ensure!(
            unsafe { guest::<u32>(rdx, 8) } == 1
                && unsafe { guest::<u32>(rcx, 8) } == 1
                && attach != 0
                && states != 0
                && unsafe { guest::<[u8; 10]>(attach, 0) } == VEHICLE_ATTACHMENTS
                && unsafe { guest::<[u8; 6]>(states, 0) }
                    == [
                        state_id as u8,
                        (state_id >> 8) as u8,
                        depth_id as u8,
                        (depth_id >> 8) as u8,
                        raster_id,
                        0,
                    ],
            "unexpected vehicle warmup records"
        );
        let mut registry = VEHICLE.lock().ok().context("vehicle registry poisoned")?;
        let slot = registry.get_mut(&image).context("vehicle warmup without its interned color state")?;
        let (interned, color) = slot.interned.context("vehicle warmup without its interned color state")?;
        ensure!(interned == state_id, "vehicle warmup state id changed");
        let stock_effects = unsafe { guest::<u32>(image + SHIFT + (*FXDB_PUBLISHED), 0) } != 0;
        let color_format = engine_format_to_vk(VEHICLE_ATTACHMENTS[0], 0)
            .context("vehicle color format has no Vulkan mapping")?;
        let depth_format = engine_depth_attachment_to_vk(VEHICLE_ATTACHMENTS[8])
            .context("vehicle depth format has no Vulkan mapping")?;
        let blend = color.attachment(0).context("vehicle color slot 0")?;
        let checked = with_startup_device(|instance, physical, _| {
            let features = |format: vk::Format| unsafe {
                instance
                    .get_physical_device_format_properties(physical, format)
                    .optimal_tiling_features
            };
            color_format
                .check_optimal_features(
                    features(color_format.format),
                    vk::ImageUsageFlags::COLOR_ATTACHMENT,
                    vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND,
                )
                .map_err(anyhow::Error::from)
                .context("vehicle color attachment format")?;
            depth_format
                .check_optimal_features(
                    features(depth_format.format),
                    vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                    vk::FormatFeatureFlags::empty(),
                )
                .map_err(anyhow::Error::from)
                .context("vehicle depth attachment format")?;
            Ok(())
        });
        if let Err(error) = checked {
            // No device or an unsupported attachment format: retain nothing and keep
            // the stock registration, which is a no-op while no stock effect is published.
            eprintln!("SkylineVice row 189 vehicle warmup retained stock: {error:#}");
            return Ok(STOCK);
        }
        let generation = GENERATION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .ok()
            .context("row 189 vehicle generation exhausted")?;
        slot.configuration = Some(Arc::new(VehicleConfiguration {
            generation,
            pass: pass as u8,
            stage_mask: VEHICLE_STAGE_MASK,
            color_state_id: state_id,
            depth_state_id: depth_id,
            raster_state_id: raster_id,
            color,
            blend,
            depth_stencil: MapDepthStencilKey::from_engine_bytes(CLEAR_DISABLED_DEPTH),
            raster_key: RASTER_PRESET_2,
            color_format,
            depth_format,
        }));
        Ok(if stock_effects { STOCK } else { NATIVE })
    })
    .unwrap_or(REJECT)
}
