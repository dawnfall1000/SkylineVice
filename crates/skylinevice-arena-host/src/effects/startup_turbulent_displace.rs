//! Engine inputs for the TurbulentDisplace startup call from row 179.

use crate::vk_device::with_startup_device;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::vk_buffers::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

const EFFECT: &str = "TurbulentDisplace";
fn stock_effect() -> usize {
    sv_core::sym!("TurbulentDisplaceStockEffect") + 0x10000
}
fn stock_selectors() -> usize {
    sv_core::sym!("TurbulentDisplaceStockSelectors") + 0x10000
}
fn stock_semantics() -> usize {
    sv_core::sym!("TurbulentDisplaceStockSemantics") + 0x10000
}
fn stock_buffer() -> usize {
    sv_core::sym!("TurbulentDisplaceStockBuffer") + 0x10000
}
fn stock_hash_capacity() -> usize {
    sv_core::sym!("TurbulentDisplaceStockHashCapacity") + 0x10000
}
fn stock_hash_rows() -> usize {
    sv_core::sym!("TurbulentDisplaceStockHashRows") + 0x10000
}
const BUFFER_COUNT: u32 = 0x300;
const BUFFER_STRIDE: u32 = 4;
const BUFFER_SIZE: usize = (BUFFER_COUNT * BUFFER_STRIDE) as usize;

// 03945DD6..039461B3. The final selector supplies the three noise recipes.
const SELECTORS: [u32; 28] = [
    0x4f485502, 0xcf17aa95, 0x3dd2b17f, 0x9110bac4, 0x822a00e5, 0xf6fd4802, 0x10035e33, 0x85e826de,
    0x207a08bb, 0x86ebedae, 0x3ce04d4f, 0x25e5d71e, 0x383bea5e, 0xcfac6ffb, 0xf6348948, 0xadb1512c,
    0xa5c5c674, 0xaf7be288, 0xe7d905b0, 0x1101a695, 0x8c07fc68, 0x4e302ebb, 0xb1d0fd24, 0xe49649f1,
    0x19ce1201, 0xe953fd29, 0xb4157932, 0xaddb8567,
];
const SEMANTICS: [(u8, u32); 4] = [
    (0, 0xca9160ac),
    (0, 0x0e3738bb),
    (0, 0xa19d39f7),
    (3, 0x22534f59),
];

#[derive(Clone, Copy)]
pub(crate) struct Recipe {
    pub(crate) selector: u8,
    pub(crate) vertex: StageId,
    pub(crate) fragment: StageId,
    pub(crate) color_write_state: u16,
    pub(crate) depth_state: u16,
    pub(crate) raster_state: u8,
    pub(crate) primitive: u8,
    pub(crate) format_pair: [u8; 2],
    pub(crate) format: u8,
    pub(crate) flags: u8,
}

pub(crate) struct TurbulentDisplaceInputs {
    pub(crate) readiness: Arc<EffectReadiness>,
    pub(crate) lookup_buffer: Option<OwnedBuffer>,
    pub(crate) semantic_ids: [u16; SEMANTICS.len()],
    pub(crate) recipes: Vec<Recipe>,
}

struct Binding {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    readiness: Arc<EffectReadiness>,
    selectors: [u8; SELECTORS.len()],
    semantic_ids: [u16; SEMANTICS.len()],
    lookup_buffer: Option<OwnedBuffer>,
    resource_seen: bool,
    inputs: Option<Arc<TurbulentDisplaceInputs>>,
}

static BINDING: Mutex<Option<Binding>> = Mutex::new(None);

unsafe fn read<T: Copy>(image: *const u8, offset: usize) -> T {
    unsafe { image.add(offset).cast::<T>().read_unaligned() }
}

/// The required stock lookup probes an eight-byte linear hash table before
/// its missing-effect diagnostic. Preserve any stock hash hit including its
/// original payload and its lookup/TLS side effects.
unsafe fn stock_has_effect(image: *const u8) -> Result<bool> {
    let capacity = unsafe { read::<u32>(image, stock_hash_capacity()) };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { read::<*const u8>(image, stock_hash_rows()) };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let key = name_hash(EFFECT.as_bytes());
    let mut bucket = key;
    bucket = (bucket ^ (bucket >> 16)).wrapping_mul(0x85eb_ca6b);
    bucket = (bucket ^ (bucket >> 13)).wrapping_mul(0xc2b2_ae35);
    bucket = (bucket ^ (bucket >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        let candidate = unsafe { read::<u32>(rows, bucket as usize * 8) };
        if candidate == key {
            return Ok(true);
        }
        if candidate == 0 {
            return Ok(false);
        }
        bucket = bucket.wrapping_add(1) & (capacity - 1);
    }
    Ok(false)
}

/// 03945D96 only. A native hit retains the mounted declaration and publishes
/// the same selectors and classed semantic IDs; the caller leaves the legacy
/// effect root cold and rejoins after the stock temporary scope decrement.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_turbulent_displace(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("startup TurbulentDisplace declaration", || {
        ensure!(!image.is_null(), "missing TurbulentDisplace image");
        if unsafe { read::<usize>(image, stock_effect()) != 0 || stock_has_effect(image)? } {
            return Ok(0);
        }
        let Ok(catalog) = full_effects() else {
            return Ok(0);
        };
        if !catalog.contains_effect(EFFECT) {
            return Ok(0);
        }
        let mut slot = BINDING.lock().ok().context("TurbulentDisplace lock poisoned")?;
        if let Some(binding) = slot.as_ref() {
            ensure!(binding.image == image.addr() && Arc::ptr_eq(&binding.catalog, &catalog),
                "TurbulentDisplace owner changed without retirement");
            return Ok(1);
        }
        let readiness = catalog.prepare_effect(EFFECT)?;
        let effect = readiness.effect(EFFECT).context("missing mounted TurbulentDisplace")?;
        ensure!(std::ptr::eq(readiness.catalog(), catalog.effect_catalogs()[1]) && effect.ordinal == 826,
            "unexpected mounted TurbulentDisplace owner");
        let bytes = readiness.catalog().bytes();
        let selectors = SELECTORS.map(|hash| {
            effect.techniques.iter().find(|row| name_hash(&bytes[row.name.clone()]) == hash)
                .map_or(u8::MAX, |row| row.ordinal as u8)
        });
        let semantics = SEMANTICS.map(|(class, hash)| catalog.semantics().lookup(class, hash).map_or(0, |id| id.value()));
        for (index, selector) in selectors.iter().copied().enumerate() {
            unsafe { image.add(stock_selectors() + index).write(selector) };
        }
        for (index, semantic) in semantics.iter().copied().enumerate() {
            unsafe { image.add(stock_semantics() + index * 2).cast::<u16>().write_unaligned(semantic) };
        }
        eprintln!("SkylineVice retained TurbulentDisplace declaration {}: selectors {selectors:02x?}, semantics {semantics:04x?}", effect.ordinal);
        *slot = Some(Binding {
            image: image.addr(), catalog, readiness, selectors,
            semantic_ids: semantics, lookup_buffer: None, resource_seen: false, inputs: None,
        });
        Ok(1)
    }).unwrap_or(2)
}

/// 03945CEB only. The caller passes the live, checked 0x25-byte initializer,
/// count and stride, then stores a null legacy pointer on the native route.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_turbulent_buffer(
    image: *const u8,
    initializer: *const u8,
    count: u32,
    stride: u32,
) -> u32 {
    effect_bridge_result("startup TurbulentDisplace lookup buffer", || {
        let mut slot = BINDING
            .lock()
            .ok()
            .context("TurbulentDisplace lock poisoned")?;
        let Some(binding) = slot.as_mut() else {
            return Ok(0);
        };
        if unsafe { read::<usize>(image, stock_effect()) != 0 } {
            return Ok(0);
        }
        ensure!(
            binding.image == image.addr()
                && !initializer.is_null()
                && (count, stride) == (BUFFER_COUNT, BUFFER_STRIDE)
                && unsafe { read::<usize>(image, stock_buffer()) } == 0,
            "unexpected TurbulentDisplace lookup buffer input"
        );
        let source = unsafe { read::<*const u8>(initializer, 0) };
        ensure!(
            !source.is_null()
                && unsafe { read::<u64>(initializer, 8) } == BUFFER_SIZE as u64
                && unsafe { std::slice::from_raw_parts(initializer.add(0x10), 0x15) }
                    .iter()
                    .all(|&b| b == 0)
                && unsafe { std::slice::from_raw_parts(source, BUFFER_SIZE) }
                    == unsafe { std::slice::from_raw_parts(image.add(sv_core::sym!("TurbulentDisplaceLookupInitializerOperand09DC9160") + 0x10000), BUFFER_SIZE) },
            "unexpected TurbulentDisplace lookup buffer initializer"
        );
        ensure!(
            !binding.resource_seen,
            "TurbulentDisplace buffer already initialized"
        );
        let bytes = unsafe { std::slice::from_raw_parts(source, BUFFER_SIZE) };
        let created = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    BUFFER_SIZE as u64,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            }?;
            unsafe { buffer.write_full(bytes) }?;
            Ok(buffer)
        });
        binding.lookup_buffer = match created {
            Ok(buffer) => Some(buffer),
            Err(error)
                if matches!(
                    error.downcast_ref::<vk::Result>().copied(),
                    Some(
                        vk::Result::ERROR_OUT_OF_HOST_MEMORY
                            | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                            | vk::Result::ERROR_TOO_MANY_OBJECTS
                    )
                ) =>
            {
                eprintln!("SkylineVice TurbulentDisplace lookup buffer refused: {error:#}");
                None
            }
            Err(error) => return Err(error),
        };
        binding.resource_seen = true;
        Ok(1)
    })
    .unwrap_or(2)
}

/// 03945CFB only. Retain the actual 27 fullscreen and three noise CPU
/// recipes. Render pass and Vulkan pipeline admission belongs to the draw.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_turbulent_recipes(
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup TurbulentDisplace recipes", || {
        let mut slot = BINDING
            .lock()
            .ok()
            .context("TurbulentDisplace lock poisoned")?;
        let Some(binding) = slot.as_mut() else {
            return Ok(0);
        };
        if unsafe { read::<usize>(image, stock_effect()) != 0 } {
            return Ok(0);
        }
        ensure!(
            binding.image == image.addr() && binding.resource_seen,
            "TurbulentDisplace recipes precede buffer"
        );
        if binding.inputs.is_some() {
            return Ok(1);
        }
        let color = unsafe { read::<u16>(image, sv_core::sym!("TurbulentDisplaceColorMaskOperand0E7593F0") + 0x10000) };
        let depth = unsafe { read::<u16>(image, sv_core::sym!("TurbulentDisplaceDepthStencilOperand0E7AB7C0") + 0x10000) };
        let raster = unsafe { read::<u8>(image, sv_core::sym!("TurbulentDisplaceRasterPresetOperand0E7591C6") + 0x10000) };
        let lane = unsafe { read::<u8>(image, sv_core::sym!("TurbulentDisplaceOutputLaneOperand0E7ABBB4") + 0x10000) } as usize;
        ensure!(lane < 2, "unexpected TurbulentDisplace target format lane");
        let effect = binding
            .readiness
            .effect(EFFECT)
            .context("missing TurbulentDisplace readiness")?;
        let mut recipes = Vec::with_capacity(30);
        for (index, (format_pair, flags)) in (0..27)
            .map(|i| (i, ([0x18, 0x1a], 0x80)))
            .chain([[0x57, 0x57], [0x18, 0x18], [0x1a, 0x1a]].map(|pair| (27, (pair, 0))))
        {
            let selector = binding.selectors[index];
            let pass = effect.pass(usize::from(selector), 0).with_context(|| {
                format!(
                    "missing TurbulentDisplace technique {:08x}",
                    SELECTORS[index]
                )
            })?;
            let PassStages::Graphics {
                vertex,
                fragment: Some(fragment),
                ..
            } = pass.stages
            else {
                anyhow::bail!("TurbulentDisplace selector {selector} is not a graphics pair");
            };
            recipes.push(Recipe {
                selector,
                vertex,
                fragment,
                color_write_state: color,
                depth_state: depth,
                raster_state: raster,
                primitive: 4,
                format_pair,
                format: format_pair[lane],
                flags,
            });
        }
        eprintln!(
            "SkylineVice prepared {} TurbulentDisplace CPU recipes, lookup buffer present={}",
            recipes.len(),
            binding.lookup_buffer.is_some()
        );
        binding.inputs = Some(Arc::new(TurbulentDisplaceInputs {
            readiness: Arc::clone(&binding.readiness),
            lookup_buffer: binding.lookup_buffer.take(),
            semantic_ids: binding.semantic_ids,
            recipes,
        }));
        Ok(1)
    })
    .unwrap_or(2)
}

/// The draw consumer keeps this lease until the last GPU use has completed.
pub(crate) fn turbulent_displace_inputs(image: usize) -> Option<Arc<TurbulentDisplaceInputs>> {
    let slot = BINDING.lock().ok()?;
    let binding = slot.as_ref().filter(|binding| binding.image == image)?;
    binding.inputs.clone()
}

/// A selected stock program read uses this to admit the native consumer.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_turbulent_requires_native_draw(image: usize) -> u32 {
    BINDING.lock().map_or(2, |slot| {
        u32::from(slot.as_ref().is_some_and(|binding| binding.image == image))
    })
}

/// 064B31B6 only. Keep the original root load and nullable release afterwards.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_turbulent_displace(image: usize) -> u32 {
    effect_bridge_result("retire TurbulentDisplace inputs", || {
        let mut slot = BINDING
            .lock()
            .ok()
            .context("TurbulentDisplace lock poisoned")?;
        if let Some(binding) = slot.as_ref() {
            ensure!(
                binding.image == image,
                "TurbulentDisplace retirement owner changed"
            );
        }
        *slot = None;
        Ok(1)
    })
    .unwrap_or(2)
}
