//! Engine startup for the mounted postfx_splines declaration and spline LUTs.

#[path = "startup_postfx_spline_bake.rs"]
mod bake;

#[cfg(test)]
#[path = "startup_postfx_splines_fixture.rs"]
mod fixture;

use crate::startup_post_services::full_effects;
use anyhow::{ensure, Context, Result};
use ash::{vk, Device};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use sv_core::startup_guard_log::effect_bridge_result;
use sv_effects::startup_effect_db::name_hash;
use sv_effects::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use sv_effects::startup_effect_semantics::{EffectSemantics, SemanticId};
use sv_vkcore::startup_default_textures::DefaultTexture;
use sv_vkcore::vk_device::with_startup_device;

const EFFECT: &str = "postfx_splines";
const TECHNIQUES: [u32; 3] = [0x2930_4e07, 0x3131_e5e4, 0x6655_b272];
const SEMANTICS: [(u8, u32); 3] = [(3, 0xe6fa_3957), (0, 0x1eab_b23d), (1, 0x5609_167f)];
const WIDTH: u32 = 4096;
const EXTENT: vk::Extent3D = vk::Extent3D {
    width: WIDTH,
    height: 1,
    depth: 1,
};
const RANGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};
static OWNER_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PostfxSplinesOwnerRva") + 0x10000);
static GUEST_EFFECT_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("PostfxSplinesGuestEffectRva") + 0x10000
    });
static GUEST_PHASE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| {
        sv_core::sym!("PostfxSplinesGuestPhaseRva") + 0x10000
    });

struct Declaration {
    readiness: Arc<EffectReadiness>,
    techniques: [Option<(usize, [StageId; 2])>; 3],
    semantics: [Option<SemanticId>; 3],
    phase: u32,
}

impl Declaration {
    fn prepare(readiness: Arc<EffectReadiness>, registry: &EffectSemantics) -> Result<Self> {
        let effect = readiness
            .effect(EFFECT)
            .context("missing mounted spline declaration")?;
        let bytes = readiness.catalog().bytes();
        let mut techniques = [None; 3];
        let mut semantics = [None; 3];
        let mut phase = 2;
        // All six registrations are required. On the first miss stock keeps
        // the earlier entries, takes phase 3, and stops inserting.
        for (binding, key) in techniques.iter_mut().zip(TECHNIQUES) {
            let Some(technique) = effect.techniques.iter().find(|technique| {
                name_hash(&bytes[technique.name.clone()]) == key && technique.ordinal < 0xff
            }) else {
                phase = 3;
                break;
            };
            ensure!(
                technique.passes.len() == 2,
                "unexpected spline shaper count"
            );
            let stages = |variation| -> Result<_> {
                let pass = effect
                    .pass(technique.ordinal, variation)
                    .context("missing spline pass")?;
                let PassStages::Compute(stage) = pass.stages else {
                    anyhow::bail!("spline technique {key:08x} is not compute");
                };
                Ok(stage)
            };
            *binding = Some((technique.ordinal, [stages(0)?, stages(1)?]));
        }
        if phase == 2 {
            for (binding, (class, key)) in semantics.iter_mut().zip(SEMANTICS) {
                *binding = registry.lookup(class, key);
                if binding.is_none() {
                    phase = 3;
                    break;
                }
            }
        }
        Ok(Self {
            readiness,
            techniques,
            semantics,
            phase,
        })
    }
}

struct WritableView {
    device: Device,
    view: vk::ImageView,
}

impl Drop for WritableView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

pub(crate) struct SplineLut {
    storage: Option<WritableView>,
    texture: DefaultTexture,
}

impl SplineLut {
    pub(crate) fn image(&self) -> vk::Image {
        self.texture.image()
    }

    pub(crate) fn sampled_view(&self) -> vk::ImageView {
        self.texture.sampled_view()
    }

    pub(crate) fn writable_view(&self) -> Option<vk::ImageView> {
        self.storage.as_ref().map(|view| view.view)
    }

    pub(crate) fn range(&self) -> vk::ImageSubresourceRange {
        RANGE
    }
}

fn allocation_refused(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

type DeviceKey = (vk::Instance, vk::PhysicalDevice, vk::Device);

#[derive(Default)]
struct LutDeviceProperties {
    cached: Option<(DeviceKey, vk::PhysicalDeviceMemoryProperties)>,
}

impl LutDeviceProperties {
    fn memory(
        &mut self,
        key: DeviceKey,
        query: impl FnOnce() -> Result<vk::PhysicalDeviceMemoryProperties>,
    ) -> Result<vk::PhysicalDeviceMemoryProperties> {
        if let Some((cached_key, memory)) = &self.cached
            && *cached_key == key
        {
            return Ok(*memory);
        }
        // Static format and memory-type properties, not the current heap budget.
        let memory = query()?;
        self.cached = Some((key, memory));
        Ok(memory)
    }
}

fn create_lut(properties: &mut LutDeviceProperties) -> Result<Option<Arc<SplineLut>>> {
    with_startup_device(|instance, physical, device| {
        create_lut_on(
            instance,
            physical,
            device,
            properties,
            vk::ImageUsageFlags::empty(),
        )
    })
}

fn create_lut_on(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    properties: &mut LutDeviceProperties,
    extra_usage: vk::ImageUsageFlags,
) -> Result<Option<Arc<SplineLut>>> {
    // ELF 03F70956 supplies engine shape 0, format 5 -> 0x29, 0x1000
    // texels, one mip, flags 0x88, and no existing image or source bytes.
    let image_info = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_1D)
        .format(vk::Format::R32_SFLOAT)
        .extent(EXTENT)
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE | extra_usage)
        .sharing_mode(vk::SharingMode::EXCLUSIVE)
        .initial_layout(vk::ImageLayout::UNDEFINED);
    let key = (instance.handle(), physical, device.handle());
    let memory = properties.memory(key, || {
        let limits = unsafe {
            instance.get_physical_device_image_format_properties(
                physical,
                image_info.format,
                image_info.image_type,
                image_info.tiling,
                image_info.usage,
                image_info.flags,
            )
        }
        .context("unsupported spline LUT format")?;
        ensure!(
            limits.max_extent.width >= WIDTH,
            "spline LUT exceeds device width"
        );
        Ok(unsafe { instance.get_physical_device_memory_properties(physical) })
    })?;
    let view_info = vk::ImageViewCreateInfo::default()
        .view_type(vk::ImageViewType::TYPE_1D)
        .format(image_info.format)
        .subresource_range(RANGE);
    let texture =
        match unsafe { DefaultTexture::create_sampled(device, &memory, &image_info, view_info) } {
            Err(error) if allocation_refused(&error) => {
                eprintln!("SkylineVice spline LUT allocation refused: {error:#}");
                return Ok(None);
            }
            other => other?,
        };
    let storage = match unsafe { device.create_image_view(&view_info.image(texture.image()), None) }
        .context("create spline writable view")
    {
        Ok(view) => Some(WritableView {
            device: device.clone(),
            view,
        }),
        Err(error) if allocation_refused(&error) => {
            eprintln!("SkylineVice spline writable view refused: {error:#}");
            None
        }
        Err(error) => return Err(error),
    };
    Ok(Some(Arc::new(SplineLut { storage, texture })))
}

struct Owner {
    image: usize,
    root: usize,
    declaration: Option<Declaration>,
    lut_device: LutDeviceProperties,
    luts: BTreeMap<usize, Option<Arc<SplineLut>>>,
}

static OWNER: Mutex<Option<Owner>> = Mutex::new(None);

fn owner_for(slot: &mut Option<Owner>, image: usize, root: usize) -> Result<&mut Owner> {
    ensure!(image != 0 && root != 0, "missing spline owner");
    if slot.as_ref().is_some_and(|owner| owner.image != image || owner.root != root) {
        // A new spline root without the retirement edge: recorded work keeps its LUT leases.
        sv_core::startup_guard_log::observe_once("spline owner root", root as u64, || {
            format!("spline owner root changed to {root:#x} before retirement; native owner replaced")
        });
        *slot = None;
    }
    let owner = slot.get_or_insert_with(|| Owner {
        image,
        root,
        declaration: None,
        lut_device: LutDeviceProperties::default(),
        luts: BTreeMap::new(),
    });
    Ok(owner)
}

/// At 032F5A58, 0 calls stock and 1 continues at 032F5A64 with stock
/// registration globals null. Diagnostic status 2 stops at the checked cut.
///
/// # Safety
/// The attacher supplies the mapped retail image and its current spline owner.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_postfx_splines(
    image: *const u8,
    root: usize,
) -> u32 {
    effect_bridge_result("startup postfx_splines declaration", || {
        let full = full_effects()?;
        if !full.contains_effect(EFFECT) {
            return Ok(0);
        }
        ensure!(!image.is_null() && root != 0, "missing spline title owner");
        let (published, guest_effect, guest_phase) = unsafe {
            (
                image.add(*OWNER_RVA).cast::<usize>().read_unaligned(),
                image.add(*GUEST_EFFECT_RVA).cast::<usize>().read_unaligned(),
                image.add(*GUEST_PHASE_RVA).cast::<u32>().read_unaligned(),
            )
        };
        if guest_effect != 0 {
            // A stock registration already owns the effect: the stock call keeps it.
            sv_core::startup_guard_log::observe_once("spline stock registration", 0, || {
                format!("postfx_splines guest effect {guest_effect:#x} already registered; stock call runs")
            });
            return Ok(0);
        }
        if published != root || guest_phase != 0 {
            sv_core::startup_guard_log::observe_once("spline registration state", u64::from(guest_phase), || {
                format!("postfx_splines owner global {published:#x}, root {root:#x}, guest phase {guest_phase}; native declaration continues")
            });
        }
        let mut slot = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("spline owner lock poisoned"))?;
        let owner = owner_for(&mut slot, image.addr(), root)?;
        if let Some(declaration) = owner.declaration.as_mut() {
            declaration.phase = 3;
        } else {
            owner.declaration = Some(Declaration::prepare(
                full.prepare_effect(EFFECT)?,
                full.semantics(),
            )?);
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// At 03F70956, scoped to spline creation callers. Status 1 rejoins 03F7095B
/// with the same CPU recipe fields and nullable native image/view outcomes.
///
/// # Safety
/// The checked bridge supplies the mapped image, fresh writable 0x60 texture
/// shell, and readable 20-byte normalization and 37-byte shaper recipes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_spline_lut(
    image: *const u8,
    root: usize,
    shell: *mut u8,
    normalization: *const u8,
    shaper: *const u8,
) -> u32 {
    effect_bridge_result("startup spline LUT", || {
        ensure!(
            !image.is_null() && !shell.is_null() && !normalization.is_null() && !shaper.is_null(),
            "missing spline LUT recipe operands"
        );
        if unsafe { image.add(*OWNER_RVA).cast::<usize>().read_unaligned() } != root {
            return Ok(0);
        }
        let mut slot = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("spline owner lock poisoned"))?;
        let owner = owner_for(&mut slot, image.addr(), root)?;
        if owner.luts.contains_key(&shell.addr()) {
            // Recorded work keeps its lease; the re-created shell gets a new LUT.
            sv_core::startup_guard_log::observe_once("spline LUT shell republished", 0, || {
                format!("spline LUT shell {shell:p} created again before retirement; native LUT replaced")
            });
        }
        let stock = unsafe { [shell.cast::<usize>().read_unaligned(), shell.add(8).cast::<usize>().read_unaligned()] };
        if stock != [0, 0] {
            sv_core::startup_guard_log::observe_once("spline LUT shell stock objects", stock[0] as u64, || {
                format!("spline LUT shell {shell:p} already holds {stock:#x?}; native LUT published")
            });
        }
        let lut = create_lut(&mut owner.lut_device)?;
        // Preserve the CPU stores from 03F70AF2..03F70B3D. The real image
        // and writable alias stay in the native owner.
        unsafe {
            std::ptr::copy_nonoverlapping(normalization, shell.add(0x18), 20);
            std::ptr::copy_nonoverlapping(shaper, shell.add(0x2c), 37);
            shell.add(0x54).cast::<u32>().write_unaligned(8);
            shell.add(0x58).cast::<u32>().write_unaligned(5);
            shell.add(0x5c).cast::<u32>().write_unaligned(0);
        }
        owner.luts.insert(shell.addr(), lut);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Retain the returned lease in recorded work through GPU completion.
pub(crate) fn acquire_spline_lut(
    image: usize,
    root: usize,
    shell: usize,
) -> Option<Arc<SplineLut>> {
    let slot = OWNER.lock().ok()?;
    let owner = slot
        .as_ref()
        .filter(|owner| owner.image == image && owner.root == root)?;
    owner.luts.get(&shell)?.clone()
}

/// At 0287118D after stock has selected a nonnull recipe with 2–4 segments.
/// A native writable LUT and a ready declaration require the real recorder.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_spline_requires_native_bake(
    image: usize,
    root: usize,
    shell: usize,
) -> u32 {
    effect_bridge_result("select startup spline bake", || {
        let slot = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("spline owner lock poisoned"))?;
        let Some(owner) = slot
            .as_ref()
            .filter(|owner| owner.image == image && owner.root == root)
        else {
            return Ok(0);
        };
        let writable = owner
            .luts
            .get(&shell)
            .and_then(Option::as_ref)
            .is_some_and(|texture| texture.storage.is_some());
        let ready = owner
            .declaration
            .as_ref()
            .is_some_and(|declaration| declaration.phase == 2);
        Ok(u32::from(writable && ready))
    })
    .unwrap_or(2)
}

/// Detach the native owner at 062B3D52, before the stock declaration and
/// recipe shells are freed. Stock teardown still owns every guest allocation.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_startup_postfx_splines(
    image: usize,
    root: usize,
) -> bool {
    effect_bridge_result("retire startup spline resources", || {
        let mut slot = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("spline owner lock poisoned"))?;
        if slot
            .as_ref()
            .is_some_and(|owner| owner.image == image && owner.root == root)
        {
            let retired = slot.take();
            drop(slot);
            if let Some(owner) = &retired {
                for lut in owner.luts.values().flatten() {
                    crate::startup_reader_chokes::forget_vk_image(image, lut.image())?;
                }
            }
            drop(retired);
        }
        Ok(true)
    })
    .unwrap_or(false)
}
