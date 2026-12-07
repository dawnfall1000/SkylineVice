//! Row 179 graphics recipe callbacks. Actual draws select these CPU keys later.

use crate::startup_bloom::{
    BloomTechnique, StartupBloom, skylinevice_startup_bloom_native, startup_bloom,
};
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_targets::startup_display_direct::display_root;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
static LUMINANCE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row179SweepRow179SweepGlobal23"));
static BLOOM: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row179SweepRow179SweepGlobal25"));
static TEMPORAL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row179SweepRow179SweepGlobal27"));

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RecipeFamily {
    Luminance,
    Bloom,
    Temporal,
}

enum Declaration {
    Mounted {
        readiness: Arc<EffectReadiness>,
        effect: &'static str,
        technique: usize,
    },
    Bloom(Arc<StartupBloom>),
}

impl Declaration {
    fn pass(&self, variation: usize) -> Result<(&EffectReadiness, &PassReadiness)> {
        match self {
            Self::Mounted {
                readiness,
                effect,
                technique,
            } => Ok((
                readiness,
                readiness
                    .effect(effect)
                    .and_then(|row| row.pass(*technique, variation))
                    .context("missing mounted graphics recipe pass")?,
            )),
            Self::Bloom(owner) => owner.pass(BloomTechnique::Graphics, variation),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RasterKey {
    pub color_state: u16,
    pub depth_stencil_state: u16,
    pub raster_state: u8,
    pub primitive_key: u8,
    pub color_formats: [u8; 8],
    pub format_pair_flags: u8,
}

impl RasterKey {
    fn apply_pass_state(&mut self, row: &[u8]) {
        let flags = row[0x0a];
        if flags & 1 != 0 {
            self.raster_state = row[6];
        }
        if flags & 2 != 0 {
            self.depth_stencil_state = u16::from(row[7]) + (u16::from(flags & 0x40) << 2);
        }
        if flags & 4 != 0 {
            self.color_state = u16::from(row[8]) + (u16::from(flags & 0x80) << 1);
        }
    }

    fn set_format_pair(&mut self, pair: u16) {
        self.color_formats = [0; 8];
        let [first, second] = pair.to_le_bytes();
        self.color_formats[..2].copy_from_slice(&[first, second]);
        self.format_pair_flags = (u8::from(first != second)) << 7;
    }
}

struct RecipeSlot {
    variation: usize,
    key: RasterKey,
    present: bool,
}

pub(crate) struct RecipeSet {
    declaration: Declaration,
    slots: BTreeMap<usize, RecipeSlot>,
}

impl RecipeSet {
    /// 'slot' is the ELF address of the original destination publication.
    /// A null stock candidate is represented by an empty slot.
    #[allow(dead_code)]
    pub(crate) fn at(
        &self,
        slot: usize,
    ) -> Result<Option<(&EffectReadiness, &PassReadiness, RasterKey)>> {
        let slot = self
            .slots
            .get(&slot)
            .context("unknown graphics recipe destination")?;
        if !slot.present {
            return Ok(None);
        }
        let (readiness, pass) = self.declaration.pass(slot.variation)?;
        Ok(Some((readiness, pass, slot.key)))
    }

    fn add(
        &mut self,
        slot: usize,
        variation: usize,
        key: &mut RasterKey,
        override_state: bool,
        stock_candidate: Option<bool>,
    ) -> Result<()> {
        let (readiness, pass) = self.declaration.pass(variation)?;
        if override_state {
            key.apply_pass_state(&readiness.catalog().bytes()[pass.record.clone()]);
        }
        let present = match pass.stages {
            PassStages::Graphics {
                vertex, fragment, ..
            } => {
                let vertex = readiness
                    .stage(vertex)
                    .and_then(|stage| stage.program.as_ref());
                let fragment = fragment
                    .and_then(|id| readiness.stage(id))
                    .and_then(|stage| stage.program.as_ref());
                vertex.is_some() && fragment.is_some()
            }
            PassStages::Compute(_) => anyhow::bail!("graphics recipe selected a compute pass"),
            PassStages::Unlowered(reason) => {
                anyhow::bail!("graphics recipe selected an unlowered pass: {reason}")
            }
        };
        ensure!(
            stock_candidate != Some(true) || present,
            "stock admits a pass missing its mounted graphics stages"
        );
        self.slots.insert(
            slot,
            RecipeSlot {
                variation,
                key: *key,
                present: stock_candidate.unwrap_or(present),
            },
        );
        Ok(())
    }
}

type RecipeOwners = BTreeMap<(usize, RecipeFamily), Arc<RecipeSet>>;
static OWNERS: Mutex<RecipeOwners> = Mutex::new(BTreeMap::new());

/// Bit 0 is luminance, bit 1 Bloom, bit 2 TemporalAA. Stock consumers stop
/// here if their corresponding CPU recipe has moved out of guest storage.
#[unsafe(no_mangle)]
pub static skylinevice_row179_image_recipe_mask: AtomicU8 = AtomicU8::new(0);

#[allow(dead_code)]
pub(crate) fn row179_image_recipes(
    image: usize,
    family: RecipeFamily,
) -> Result<Option<Arc<RecipeSet>>> {
    Ok(OWNERS
        .lock()
        .ok()
        .context("image recipes lock poisoned")?
        .get(&(image, family))
        .cloned())
}

unsafe fn global<T: Copy>(image: *const u8, elf: usize) -> T {
    unsafe { image.add(elf + PE_SHIFT).cast::<T>().read_unaligned() }
}

unsafe fn stock_format(image: *const u8, elf: usize) -> Result<u8> {
    let descriptor = unsafe { global::<*const u8>(image, elf) };
    ensure!(
        !descriptor.is_null(),
        "missing required title root {elf:08x}"
    );
    Ok(unsafe { descriptor.add(0x13).read() })
}

unsafe fn root_formats<const N: usize>(
    image: *const u8,
    slots: [usize; N],
    native_effect: bool,
) -> Result<Option<[u8; N]>> {
    let mut roots = [const { None }; N];
    for (root, slot) in roots.iter_mut().zip(slots) {
        *root = display_root(image, slot)?;
    }
    if !native_effect && roots.iter().all(Option::is_none) {
        return Ok(None);
    }
    let mut formats = [0; N];
    for ((format, root), slot) in formats.iter_mut().zip(roots).zip(slots) {
        *format = match root {
            Some(root) => root.engine_format(),
            None => unsafe { stock_format(image, slot)? },
        };
    }
    Ok(Some(formats))
}

struct StockTechnique {
    base: usize,
    objects: *const *const u8,
}

impl StockTechnique {
    // These are the title's two null tests immediately before the cache call.
    // The guest object is never used to materialize native shader state.
    unsafe fn present(&self, variation: usize) -> bool {
        let object = unsafe { self.objects.add(self.base + variation).read_unaligned() };
        !object.is_null()
            && unsafe { !object.add(8).cast::<*const u8>().read_unaligned().is_null() }
    }
}

unsafe fn mounted_stock_technique(
    image: *const u8,
    effect_slot: usize,
    name: &'static str,
    technique_hash: u32,
    effect_ordinal: usize,
    pass_count: usize,
) -> Result<(Declaration, StockTechnique)> {
    let effect = unsafe { global::<*const u8>(image, effect_slot) };
    let selector = usize::from(unsafe { global::<u8>(image, effect_slot + 8) });
    ensure!(
        !effect.is_null(),
        "{name} callback has no original effect publication"
    );
    let count = usize::from(unsafe { effect.add(0xcf8).cast::<u16>().read_unaligned() });
    ensure!(
        selector < count,
        "{name} callback has no admitted technique"
    );
    let hashes = unsafe { effect.add(0xc80).cast::<*const u32>().read_unaligned() };
    let techniques = unsafe { effect.add(0xc68).cast::<*const u32>().read_unaligned() };
    let objects = unsafe {
        effect
            .add(0xc78)
            .cast::<*const *const u8>()
            .read_unaligned()
    };
    ensure!(
        !hashes.is_null() && !techniques.is_null() && !objects.is_null(),
        "{name} callback references absent title pass tables"
    );
    ensure!(
        unsafe { hashes.add(selector).read_unaligned() } == technique_hash,
        "{name} callback selected an unexpected stock technique"
    );
    let word = unsafe { techniques.add(selector).read_unaligned() };
    let base = ((word >> 15) & 0x1ff) as usize;
    let generation = full_effects()?;
    let readiness = generation.prepare_effect(name)?;
    let mounted = readiness
        .effect(name)
        .context("missing mounted recipe effect")?;
    let technique = mounted
        .techniques
        .get(selector)
        .context("missing mounted recipe technique")?;
    ensure!(
        mounted.ordinal == effect_ordinal
            && technique.passes.len() == pass_count
            && technique.passes.start == base
            && name_hash(&readiness.catalog().bytes()[technique.name.clone()]) == technique_hash,
        "mounted recipe effect differs from the original technique"
    );
    Ok((
        Declaration::Mounted {
            readiness,
            effect: name,
            technique: selector,
        },
        StockTechnique { base, objects },
    ))
}

unsafe fn default_key(image: *const u8, color: usize, depth: usize, raster: usize) -> RasterKey {
    RasterKey {
        color_state: unsafe { global(image, color) },
        depth_stencil_state: unsafe { global(image, depth) },
        raster_state: unsafe { global(image, raster) },
        primitive_key: 4,
        color_formats: [0; 8],
        format_pair_flags: 0,
    }
}

fn check_receiver(image: *mut u8, receiver: *const u8, elf: usize) -> Result<()> {
    ensure!(
        !image.is_null() && receiver.addr().checked_sub(image.addr()) == Some(elf + PE_SHIFT),
        "unexpected row 179 recipe callback receiver"
    );
    Ok(())
}

unsafe fn publish(image: *mut u8, family: RecipeFamily, set: RecipeSet) -> Result<u32> {
    let mut owners = OWNERS.lock().ok().context("image recipes lock poisoned")?;
    skylinevice_row179_image_recipe_mask.fetch_or(1 << (family as u8), Ordering::Release);
    // Exact destination stores remain null in compatibility storage. Native
    // consumers take the owned recipe, and stock readers are guarded.
    for slot in set.slots.keys() {
        unsafe {
            image
                .add(slot + PE_SHIFT)
                .cast::<usize>()
                .write_unaligned(0)
        };
    }
    owners.insert((image.addr(), family), Arc::new(set));
    Ok(1)
}

/// At ELF 062B0250. The entry shim passes the live mapped image and original RDI.
///
/// # Safety
/// The byte-checked hook must run on the title's serialized callback path.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row179_luminance_recipes(
    image: *mut u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("row 179 avgLuminance graphics recipes", || {
        check_receiver(image, receiver, (*LUMINANCE))?;
        let Some([quarter, eighth, reduction, previous]) = (unsafe {
            root_formats(
                image,
                [sv_core::sym!("AvgLuminanceGlobal0BF0F1E8"), sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal16"), sv_core::sym!("AvgLuminanceGlobal0BF0F1E0"), sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal12")],
                false,
            )?
        }) else {
            return Ok(0);
        };
        let (declaration, stock) = unsafe {
            mounted_stock_technique(
                image,
                (*LUMINANCE) + 0x90,
                "avgLuminanceCompute",
                0xb715_84aa,
                4,
                27,
            )?
        };
        let mut set = RecipeSet {
            declaration,
            slots: BTreeMap::new(),
        };
        let mut key = unsafe { default_key(image, sv_core::sym!("StartupColorMaskAllStateId"), sv_core::sym!("WitnessR25WitnessGenG174"), sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1")) };
        for (variation, slot, formats) in [
            (19, 0x398, [quarter, 0]),
            (20, 0x3a0, [eighth, reduction]),
            (21, 0x3a8, [previous, 0]),
        ] {
            key.color_formats[..2].copy_from_slice(&formats);
            set.add(
                (*LUMINANCE) + slot,
                variation,
                &mut key,
                false,
                Some(unsafe { stock.present(variation) }),
            )?;
        }
        unsafe { publish(image, RecipeFamily::Luminance, set) }
    })
    .unwrap_or(2)
}

/// At ELF 02525080. Order is significant because subsequent variants inherit state.
///
/// # Safety
/// The byte-checked hook must run on the title's serialized callback path.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row179_bloom_recipes(
    image: *mut u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("row 179 Bloom graphics recipes", || {
        check_receiver(image, receiver, (*BLOOM))?;
        let native = skylinevice_startup_bloom_native.load(Ordering::Acquire) != 0;
        let Some([format]) = (unsafe { root_formats(image, [sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal14")], native)? }) else {
            return Ok(0);
        };
        let (declaration, stock) = if native {
            (Declaration::Bloom(startup_bloom(image.addr())?), None)
        } else {
            let (declaration, stock) = unsafe {
                mounted_stock_technique(image, (*BLOOM) + 0xb0, "Bloom", 0x4d0d_ded7, 8, 4)?
            };
            (declaration, Some(stock))
        };
        let mut set = RecipeSet {
            declaration,
            slots: BTreeMap::new(),
        };
        let mut key = unsafe { default_key(image, sv_core::sym!("Row179ImageRecipesGlobal0E7691C8"), sv_core::sym!("WitnessR25WitnessGenG174"), sv_core::sym!("AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1")) };
        key.color_formats[0] = format;
        for (variation, slot) in [(2, 0xd8), (0, 0xc8), (3, 0xe0), (1, 0xd0)] {
            if variation == 0 {
                key.color_state = unsafe { global(image, sv_core::sym!("StartupColorMaskAllStateId")) };
            }
            set.add(
                (*BLOOM) + slot,
                variation,
                &mut key,
                true,
                stock
                    .as_ref()
                    .map(|stock| unsafe { stock.present(variation) }),
            )?;
        }
        unsafe { publish(image, RecipeFamily::Bloom, set) }
    })
    .unwrap_or(2)
}

/// At ELF 062B7B60. Stock retains its lazy quality query and inactive routes.
///
/// # Safety
/// The byte-checked hook must run on the title's serialized callback path.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row179_temporal_recipes(
    image: *mut u8,
    receiver: *const u8,
) -> u32 {
    effect_bridge_result("row 179 TemporalAA graphics recipes", || {
        check_receiver(image, receiver, (*TEMPORAL))?;
        if unsafe {
            global::<u8>(image, sv_core::sym!("Row179ImageRecipesGlobal0E3BDD41")) != 0
                || global::<u8>(image, sv_core::sym!("Row179ImageRecipesGlobal0B3D2128")) == 0
                || global::<u32>(image, sv_core::sym!("Row179ImageRecipesGlobal0B3D2130")) > 1
        } {
            return Ok(0);
        }
        let Some([format]) = (unsafe { root_formats(image, [sv_core::sym!("Row179DisplayDirectRow179DisplayDirectGlobal10")], false)? }) else {
            return Ok(0);
        };
        let (declaration, stock) = unsafe {
            mounted_stock_technique(image, (*TEMPORAL), "TemporalAA", 0x5be3_3c89, 760, 13)?
        };
        let mut set = RecipeSet {
            declaration,
            slots: BTreeMap::new(),
        };
        let defaults = unsafe { default_key(image, sv_core::sym!("StartupColorMaskAllStateId"), sv_core::sym!("Row179ImageRecipesGlobal0A91CCD8"), sv_core::sym!("HeatHazeSkylinevicePublishStartupHeatHazeImageOperand1")) };
        for (variation, extra) in [false, true, true, true, true, false, true, false, true]
            .into_iter()
            .enumerate()
        {
            let mut key = defaults;
            key.color_formats = [
                0x0a,
                0x3d,
                format,
                if extra { 0x1c } else { 0 },
                if extra { 0x31 } else { 0 },
                0,
                0,
                0,
            ];
            set.add(
                (*TEMPORAL) + 0x2c8 + 8 * variation,
                variation,
                &mut key,
                true,
                Some(unsafe { stock.present(variation) }),
            )?;
        }
        for (variation, slot, first, second) in [(11, 0x310, 0x50, 0x60), (12, 0x318, 0x70, 0x78)] {
            let mut key = defaults;
            key.color_formats[0] = unsafe { stock_format(image, (*TEMPORAL) + first)? };
            key.color_formats[1] = unsafe { stock_format(image, (*TEMPORAL) + second)? };
            set.add(
                (*TEMPORAL) + slot,
                variation,
                &mut key,
                true,
                Some(unsafe { stock.present(variation) }),
            )?;
        }
        let mut key = defaults;
        let active_pair = unsafe { global::<u16>(image, sv_core::sym!("Row179ImageRecipesGlobal0B3D14D2")) };
        let alternate_pair = if unsafe { global::<u8>(image, sv_core::sym!("Row179ImageRecipesGlobal0B3D14D4")) } != 0 {
            0x1a18
        } else {
            0
        };
        for (pair, slot9, slot10) in [
            (active_pair, sv_core::sym!("Row179ImageRecipesGlobal0B3D18C8"), sv_core::sym!("Row179ImageRecipesGlobal0B3D18D8")),
            (alternate_pair, sv_core::sym!("Row179ImageRecipesGlobal0B3D18D0"), sv_core::sym!("Row179ImageRecipesGlobal0B3D18E0")),
        ] {
            key.set_format_pair(pair);
            for (variation, slot) in [(9, slot9), (10, slot10)] {
                set.add(
                    slot,
                    variation,
                    &mut key,
                    true,
                    Some(unsafe { stock.present(variation) }),
                )?;
            }
        }
        unsafe { publish(image, RecipeFamily::Temporal, set) }
    })
    .unwrap_or(2)
}

/// Call on the serialized parent teardown, before the stock display-bank cleanup.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_row179_image_recipes(image: *const u8) -> bool {
    effect_bridge_result("retire row 179 image recipes", || {
        let mut owners = OWNERS.lock().ok().context("image recipes lock poisoned")?;
        owners.retain(|(owner, _), _| *owner != image.addr());
        let mask = owners
            .keys()
            .fold(0u8, |mask, (_, family)| mask | (1 << (*family as u8)));
        skylinevice_row179_image_recipe_mask.store(mask, Ordering::Release);
        Ok(true)
    })
    .unwrap_or(false)
}
