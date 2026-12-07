//! CPU declarations reached by the late row 180 retail initializer.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::vk_device::with_startup_device;
use crate::startup_deferred_cpu_recipes::PipelineState;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE: usize = 0x10000;
static STOCK_CAPACITY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") + 0x10000);
static STOCK_ROWS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") + 0x10000);
const STOCK_SEMANTIC: u32 = 0x10000;
const DIAGNOSTIC: u32 = 0x10001;
const STUDIO: usize = 0;
const PED: usize = 3;
const PED_SHELL: usize = PE + 0x0b17_0730;

struct Lookup {
    name: &'static str,
    root: usize,
    selectors: Vec<(u32, usize)>,
}

// Keep the declaration slots distinct even where the mounted catalog is shared.
const LOOKUP_COUNT: usize = 4;
static LOOKUPS: std::sync::LazyLock<[Lookup; LOOKUP_COUNT]> =
    std::sync::LazyLock::new(|| [
    Lookup {
        name: "deferred_studio_shot",
        root: 0x0bf1_fba8,
        selectors: vec![
            (0x4257_e3d4, 0x0a91_e9dd),
            (0x8e44_bf95, 0x0a91_e9dc),
            (0x0c9d_354d, (sv_core::sym!("Row180LateEffectsRow180LateEffectsGlobal93") as _)),
        ],
    },
    Lookup {
        name: "im",
        root: (sv_core::sym!("g_imEffect") as _),
        selectors: vec![
            (0x117d_54a6, (sv_core::sym!("Row180LateEffectsRow180LateEffectsGlobal8") as _)),
            (0x8cbe_a8c4, (sv_core::sym!("Row180LateEffectsRow180LateEffectsGlobal11") as _)),
            (0x61b6_effc, (sv_core::sym!("Row180LateEffectsRow180LateEffectsGlobal14") as _)),
        ],
    },
    Lookup {
        name: "puddleDetectCS",
        root: 0x0be8_4910,
        selectors: vec![(0x2aa0_7b2c, (sv_core::sym!("Row180LateEffectsRow180LateEffectsGlobal94") as _))],
    },
    Lookup {
        name: "ped_standard_head_cs",
        root: 0x0b17_06e8,
        selectors: vec![
            (0x62bd_9868, 0x0b17_06f0),
            (0xb6d7_0bbf, 0x0b17_06f1),
            (0xe814_c65c, (sv_core::sym!("Row180LateEffectsRow180LateEffectsGlobal95") as _)),
            (0xa318_ddc2, (sv_core::sym!("Row180LateEffectsRow180LateEffectsGlobal23") as _)),
        ],
    },
]);

struct Published {
    image: usize,
    readiness: Arc<EffectReadiness>,
    studio: Option<Arc<StudioRecipes>>,
    ped: Option<PedStorage>,
}

#[derive(Default)]
pub(super) struct Declarations(Mutex<[Option<Published>; LOOKUP_COUNT]>);

impl Drop for Declarations {
    fn drop(&mut self) {
        let slots = self
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (index, slot) in slots.iter().enumerate() {
            if slot.is_some() {
                skylinevice_row180_late_effect_native.fetch_and(!(1 << index), Ordering::Release);
            }
        }
    }
}

#[unsafe(no_mangle)]
pub static skylinevice_row180_late_effect_native: AtomicU8 = AtomicU8::new(0);

/// Lane 1 (`im`) is declared natively. The stock root `0BF1A5A8` stays null in that case,
/// but the stock lookup would have found the effect, so readers that use the root only as a
/// presence flag (the keyed target usage word at `03868823`/`03DEB353`, the C26 planner's
/// scene flag) must treat it as present.
pub(crate) fn im_declared_native() -> bool {
    skylinevice_row180_late_effect_native.load(Ordering::Acquire) & (1 << 1) != 0
}

unsafe fn read<T: Copy>(image: *const u8, rva: usize) -> T {
    unsafe { image.add(rva).cast::<T>().read_unaligned() }
}

unsafe fn stock_contains(image: *const u8, key: u32) -> Result<bool> {
    let capacity = unsafe { read::<u32>(image, (*STOCK_CAPACITY)) };
    if capacity == 0 {
        return Ok(false);
    }
    let rows = unsafe { read::<*const u8>(image, (*STOCK_ROWS)) };
    ensure!(
        capacity.is_power_of_two() && !rows.is_null(),
        "invalid stock FXDB index"
    );
    let hash = (key ^ (key >> 16)).wrapping_mul(0x85eb_ca6b);
    let hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut index = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        match unsafe { read::<u32>(rows, index as usize * 8) } {
            0 => return Ok(false),
            candidate if candidate == key => return Ok(true),
            _ => index = (index + 1) & (capacity - 1),
        }
    }
    bail!("stock FXDB index has no terminating bucket");
}

/// 0 replays the original required lookup, 1 selects the native metadata
/// continuation, and 2 diagnoses invalid or conflicting title state.
///
/// # Safety
/// The byte-checked installer supplies the pinned PE base on its title thread.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_late_effect(
    image: *mut u8,
    lane: u32,
) -> u32 {
    effect_bridge_result("row 180 late effect declaration", || {
        ensure!(!image.is_null(), "missing title image");
        let lane = usize::try_from(lane)?;
        let desc = LOOKUPS.get(lane).context("invalid late effect lane")?;
        let stock = unsafe {
            read::<usize>(image, PE + desc.root) != 0
                || stock_contains(image, name_hash(desc.name.as_bytes()))?
        };
        let mask = 1 << lane;
        if stock {
            ensure!(
                skylinevice_row180_late_effect_native.load(Ordering::Acquire) & mask == 0,
                "conflicting stock owner for {}",
                desc.name
            );
            return Ok(0);
        }

        let Ok(full) = full_effects() else {
            return Ok(0);
        };
        if !full.contains_effect(desc.name) {
            return Ok(0);
        }
        let readiness = full.prepare_effect(desc.name)?;
        let effect = readiness
            .effect(desc.name)
            .context("late effect identity changed")?;
        if desc.name == "im" {
            crate::sched::archive_services::verify_early_im(&readiness, effect.ordinal)?;
        }
        let catalog = readiness.catalog();
        let selectors = desc
            .selectors
            .iter()
            .map(|(key, address)| -> Result<_> {
                let selector = effect
                    .techniques
                    .iter()
                    .find(|t| name_hash(&catalog.bytes()[t.name.clone()]) == *key)
                    .map_or(Ok(u8::MAX), |t| {
                        let selector = u8::try_from(t.ordinal)?;
                        ensure!(selector != u8::MAX, "technique ordinal overlaps stock miss");
                        Ok(selector)
                    })?;
                Ok((*address, selector))
            })
            .collect::<Result<Vec<_>>>()?;

        let mut slots = full
            .row180_late_effects
            .0
            .lock()
            .ok()
            .context("late effect lock poisoned")?;
        if let Some(active) = &slots[lane] {
            ensure!(active.image == image.addr(), "late effect changed image");
        }
        for (address, selector) in selectors {
            unsafe { image.add(PE + address).write(selector) };
        }
        if slots[lane].is_none() {
            slots[lane] = Some(Published {
                image: image.addr(),
                readiness,
                studio: None,
                ped: None,
            });
        }
        skylinevice_row180_late_effect_native.fetch_or(mask, Ordering::Release);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Preserve the original scalar stores. Only a native declaration can supply
/// a mounted semantic ID. Unknown keys continue through the original lookup.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_late_semantic(
    image: usize,
    hash: u32,
    class: u32,
    lane: u32,
) -> u32 {
    effect_bridge_result("row 180 late semantic lookup", || {
        let lane = usize::try_from(lane)?;
        ensure!(lane < LOOKUPS.len(), "invalid late semantic lane");
        if skylinevice_row180_late_effect_native.load(Ordering::Acquire) & (1 << lane) == 0 {
            return Ok(STOCK_SEMANTIC);
        }
        let full = full_effects()?;
        let slots = full
            .row180_late_effects
            .0
            .lock()
            .ok()
            .context("late effect lock poisoned")?;
        let active = slots[lane]
            .as_ref()
            .context("late declaration no longer published")?;
        ensure!(active.image == image, "late semantic owner changed");
        let class = u8::try_from(class)?;
        ensure!(
            matches!(class, 0 | 1 | 3),
            "unverified late effect semantic class"
        );
        Ok(full
            .semantics()
            .lookup(class, hash)
            .map_or(STOCK_SEMANTIC, |id| u32::from(id.value())))
    })
    .unwrap_or(DIAGNOSTIC)
}

#[derive(Clone, Copy)]
struct StudioRecipe {
    pass: usize,
    state: PipelineState,
}

struct StudioRecipes {
    readiness: Arc<EffectReadiness>,
    recipes: [Option<StudioRecipe>; 35],
}

impl StudioRecipes {
    fn index(slot: usize) -> Option<usize> {
        match slot {
            0x0bf1_fc10 => Some(0),
            0x0bf1_fc18 => Some(1),
            0x0bf1_fc20..=0x0bf1_fd20 if slot.is_multiple_of(8) => {
                Some(2 + (slot - 0x0bf1_fc20) / 8)
            }
            _ => None,
        }
    }

    fn add(
        &mut self,
        slot: usize,
        selector: u8,
        variation: usize,
        mut state: PipelineState,
        optional: bool,
    ) -> Result<()> {
        let index = Self::index(slot).context("invalid studio recipe slot")?;
        let pass = self
            .readiness
            .effect(LOOKUPS[STUDIO].name)
            .and_then(|effect| effect.pass(usize::from(selector), variation))
            .context("missing studio recipe pass selection")?;
        let PassStages::Graphics {
            vertex, fragment, ..
        } = &pass.stages
        else {
            bail!("studio recipe selected a compute pass");
        };
        let ready = |id| {
            self.readiness
                .stage(id)
                .is_some_and(|stage| stage.program.is_some())
        };
        if !ready(*vertex) || !fragment.is_some_and(ready) {
            ensure!(optional, "missing required studio graphics linkage");
            return Ok(());
        }
        let raw = &self.readiness.catalog().bytes()[pass.record.clone()];
        let flags = raw[0x0a];
        if flags & 1 != 0 {
            state.rasterizer = raw[6];
        }
        if flags & 2 != 0 {
            state.depth_stencil = u16::from(raw[7]) + (u16::from(flags & 0x40) << 2);
        }
        if flags & 4 != 0 {
            state.blend = u16::from(raw[8]) + (u16::from(flags & 0x80) << 1);
        }
        self.recipes[index] = Some(StudioRecipe {
            pass: pass.ordinal,
            state,
        });
        Ok(())
    }
}

/// Queried only by an eventual selected native bind, using the original recipe cell.
#[allow(dead_code)]
pub(crate) fn studio_recipe(
    image: usize,
    slot: usize,
) -> Result<Option<(Arc<EffectReadiness>, usize, PipelineState)>> {
    let full = full_effects()?;
    let slots = full
        .row180_late_effects
        .0
        .lock()
        .ok()
        .context("late effect lock poisoned")?;
    let Some(active) = &slots[STUDIO] else {
        return Ok(None);
    };
    ensure!(active.image == image, "studio recipe owner changed");
    let Some(studio) = active.studio.as_ref() else {
        return Ok(None);
    };
    let index = StudioRecipes::index(slot).context("invalid studio recipe cell")?;
    Ok(studio.recipes[index]
        .map(|recipe| (Arc::clone(&studio.readiness), recipe.pass, recipe.state)))
}

/// Retain CPU recipe keys at 064D6ED5. The original lock decrement and
/// temporary-allocator unwind at 064D734C remain in the title.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_studio_recipes(image: *const u8) -> u32 {
    effect_bridge_result("row 180 studio recipes", || {
        if skylinevice_row180_late_effect_native.load(Ordering::Acquire) & 1 == 0 {
            return Ok(0);
        }
        ensure!(!image.is_null(), "missing studio title image");
        let full = full_effects()?;
        let mut slots = full
            .row180_late_effects
            .0
            .lock()
            .ok()
            .context("late effect lock poisoned")?;
        let active = slots[STUDIO]
            .as_mut()
            .context("studio effect not published")?;
        ensure!(active.image == image.addr(), "studio recipe owner changed");
        let format = |cell| -> Result<u8> {
            let header = unsafe { read::<*const u8>(image, PE + cell) };
            ensure!(
                !header.is_null(),
                "missing studio target header at {cell:#x}"
            );
            Ok(unsafe { header.add(0x13).read() })
        };
        let depth_format = format(0x0bf1_fb48)?;
        let color_a = format(0x0bf1_fb78)?;
        let color_b = format(0x0bf1_fb80)?;
        let word = |field| unsafe { read::<u16>(image, PE + field) };
        let byte = |field| unsafe { read::<u8>(image, PE + field) };
        let pre = byte(0x0a91_e9dc);
        let classified = byte(0x0a91_e9dd);
        let post = byte((sv_core::sym!("Row180LateEffectsRow180LateEffectsGlobal93") as _));
        let color = word((sv_core::sym!("StartupColorMaskAllStateId") as _));
        let depth = word((sv_core::sym!("ClearDepthTestStateId") as _));
        let raster = byte((sv_core::sym!("MotionBlurSkylinevicePrepareStartupMotionBlurRecipesImageOperand1") as _));
        let key = |depth_stencil, rasterizer, first, second, depth_format| PipelineState {
            layout: 0,
            blend: color,
            depth_stencil,
            rasterizer,
            formats: [0, 4, first, second, 0, 0, 0, 0, 0, 0, depth_format],
        };
        let mut bank = StudioRecipes {
            readiness: Arc::clone(&active.readiness),
            recipes: [None; 35],
        };
        bank.add(
            0x0bf1_fc10,
            pre,
            0,
            key(depth, raster, 0, 0, depth_format),
            false,
        )?;
        bank.add(
            0x0bf1_fc18,
            pre,
            1,
            key(word((sv_core::sym!("WitnessR25WitnessGenG174") as _)), raster, color_a, 0, 0),
            true,
        )?;
        let lit = key(
            word(0x0bf6_df94),
            byte((sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1") as _)),
            color_a,
            color_b,
            depth_format,
        );
        for variation in 0..30 {
            bank.add(
                0x0bf1_fc20 + 8 * variation,
                classified,
                variation,
                lit,
                false,
            )?;
        }
        bank.add(
            0x0bf1_fd10,
            post,
            0,
            key(depth, raster, color_a, 0, 0),
            false,
        )?;
        bank.add(
            0x0bf1_fd18,
            post,
            1,
            key(depth, raster, color_a, 0, 0),
            false,
        )?;
        bank.add(0x0bf1_fd20, post, 2, key(depth, raster, 0x1c, 0, 0), false)?;
        active.studio = Some(Arc::new(bank));
        Ok(1)
    })
    .unwrap_or(2)
}

struct PedStorage {
    shell: usize,
    buffer: Option<Arc<OwnedBuffer>>,
}

/// The real shell identity and its optional backing remain valid until teardown.
#[allow(dead_code)]
pub(crate) fn ped_head_storage(image: usize) -> Result<Option<Arc<OwnedBuffer>>> {
    let full = full_effects()?;
    let slots = full
        .row180_late_effects
        .0
        .lock()
        .ok()
        .context("late effect lock poisoned")?;
    let Some(active) = &slots[PED] else {
        return Ok(None);
    };
    ensure!(active.image == image, "ped head storage owner changed");
    Ok(active
        .ped
        .as_ref()
        .and_then(|storage| storage.buffer.as_ref())
        .cloned())
}

/// Return 0 for literal stock replay, 1 for a native owner, 3 for the stock
/// nullable constructor outcome, or 2 for a diagnostic.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_allocate_row180_ped_head(
    image: *const u8,
    shell: *const u8,
    source: *const u8,
    count: u32,
    stride: u32,
    flags: u32,
) -> u32 {
    effect_bridge_result("row 180 ped head default storage", || {
        if skylinevice_row180_late_effect_native.load(Ordering::Acquire) & (1 << PED) == 0 {
            return Ok(0);
        }
        ensure!(
            !image.is_null() && !shell.is_null() && !source.is_null(),
            "missing ped storage input"
        );
        ensure!(
            shell == unsafe { read::<*const u8>(image, PED_SHELL) }
                && unsafe { read::<*const u8>(shell, 0) } == unsafe { image.add(PE + (sv_core::sym!("CameraConstantResourceRecordVtable") as usize)) },
            "unexpected ped buffer shell identity"
        );
        if unsafe { read::<u32>(shell, 8) } != 0 {
            return Ok(0); // Original initialized-object early return.
        }
        ensure!(
            count == 1 && stride == 16 && flags == 4,
            "unsupported ped storage shape"
        );
        ensure!(
            unsafe { read::<[u64; 7]>(shell, 8) } == [0; 7]
                && unsafe { read::<u64>(source, 8) } == 16
                && unsafe { read::<u64>(source, 0x10) } == 0,
            "unexpected ped shell or preallocated source"
        );
        let bytes = unsafe { read::<*const u8>(source, 0) };
        ensure!(!bytes.is_null(), "missing ped head initialization bytes");
        let bytes = unsafe { read::<[u8; 16]>(bytes, 0) };
        let full = full_effects()?;
        let mut slots = full
            .row180_late_effects
            .0
            .lock()
            .ok()
            .context("late effect lock poisoned")?;
        let active = slots[PED]
            .as_mut()
            .context("ped head effect not published")?;
        ensure!(
            active.image == image.addr(),
            "ped head storage image changed"
        );
        if let Some(owner) = &active.ped {
            ensure!(
                owner.shell == shell.addr(),
                "ped shell replaced before retirement"
            );
            return Ok(if owner.buffer.is_some() { 1 } else { 3 });
        }
        let result = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    16,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            }?;
            unsafe { buffer.write_full(&bytes) }?;
            Ok(buffer)
        });
        let buffer = match result {
            Ok(buffer) => Some(Arc::new(buffer)),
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
                // Stock class 4 with ECX=0 selects this allocator. Its byte
                // +18 chooses nullable failure versus the explicit diagnostic.
                let allocator = unsafe { read::<*const u8>(image, PE + (sv_core::sym!("Row180GpuScratchCommandStorageAllocator") as usize)) };
                ensure!(
                    !allocator.is_null() && unsafe { read::<u8>(allocator, 0x18) } != 1,
                    "ped head allocator refuses recoverable failure"
                );
                None
            }
            Err(error) => return Err(error),
        };
        let status = if buffer.is_some() { 1 } else { 3 };
        active.ped = Some(PedStorage {
            shell: shell.addr(),
            buffer,
        });
        Ok(status)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_row180_ped_head(image: usize, shell: usize) -> u32 {
    effect_bridge_result("retire row 180 ped head default storage", || {
        if skylinevice_row180_late_effect_native.load(Ordering::Acquire) & (1 << PED) == 0 {
            return Ok(0);
        }
        let full = full_effects()?;
        let mut slots = full
            .row180_late_effects
            .0
            .lock()
            .ok()
            .context("late effect lock poisoned")?;
        let active = slots[PED]
            .as_mut()
            .context("ped head effect not published")?;
        ensure!(active.image == image, "ped head teardown image changed");
        if let Some(owner) = active.ped.as_ref() {
            ensure!(owner.shell == shell, "ped head teardown shell changed");
            active.ped.take();
        }
        Ok(1)
    })
    .unwrap_or(2)
}
