//! Row 181 water resources and terrain-geometry declaration. No guest GPU handles.
use crate::vk_device::with_startup_device;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages};
use crate::vk_buffers::OwnedBuffer;
use crate::sched::effect_services::full_effects;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const SHIFT: usize = 0x10000;
const WATER_SHELL: usize = 0x0bf6_9680;
const WATER_SIZE: usize = 27 * 16;
const WATER_CALLER: usize = 0x0650_d415;

const TERRAIN_EFFECT: &str = "terrain_virtual_texture";
const TERRAIN_LITERAL: usize = 0x09c6_ab8c;
static TERRAIN_EFFECT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RestTerrainEffectCell"));
static TERRAIN_SELECTORS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RestTerrainScanGlobal109"));
static TERRAIN_RECIPE_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RestTerrainRecipeCell"));
static TERRAIN_VERTEX_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailImRectangleVertexRecipeOwner"));
const TERRAIN_TECHNIQUES: [u32; 2] = [0x8602_3e32, 0xf435_a83b];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TerrainWarmup {
    pub pass: usize,
    pub selector: u8,
    pub vertex_declaration_cell: usize,
    pub color_state_id: u16,
    pub depth_state_id: u16,
    pub raster_state_id: u8,
    pub topology: u8,
    pub attachment_formats: [u8; 8],
}

struct TerrainEffect {
    readiness: Arc<EffectReadiness>,
    selectors: [u8; 2],
    empty: bool,
    warmup: Option<TerrainWarmup>,
}
static TERRAIN_EFFECTS: Mutex<BTreeMap<usize, TerrainEffect>> = Mutex::new(BTreeMap::new());

unsafe fn guest<T: Copy>(image: usize, elf: usize) -> T {
    unsafe { ((image + SHIFT + elf) as *const T).read_unaligned() }
}

/// A stock owner exists when the effect cell is set or the recipe cell holds
/// something other than a native configuration record. The native warmup hands
/// the stock publication at `0643DBBB` a native record (interned by the shared
/// `0252DC90` owners), so that cell is ours once it holds one.
unsafe fn stock_terrain_cells(image: usize) -> bool {
    unsafe {
        guest::<usize>(image, (*TERRAIN_EFFECT_CELL)) != 0
            || (guest::<usize>(image, (*TERRAIN_RECIPE_CELL)) != 0
                && !native_recipe_record(image))
    }
}

unsafe fn native_recipe_record(image: usize) -> bool {
    let record = unsafe { guest::<usize>(image, (*TERRAIN_RECIPE_CELL)) };
    record != 0
        && crate::startup_output::startup_row180_effect_hooks::configuration_inputs(image, record)
            .is_some()
}

// 039490C1..0394917A uses open addressing on this exact key. A stock
// hit must use the original lookup, including its null-payload assertion.
unsafe fn stock_has_terrain_effect(image: usize) -> Result<bool> {
    let capacity = unsafe { guest::<u32>(image, (sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand1") as _)) };
    if capacity == 0 {
        return Ok(false);
    }
    let buckets = unsafe { guest::<*const u64>(image, (sv_core::sym!("PedEffectMetadataStockHasEffectImageOperand2") as _)) };
    ensure!(
        capacity.is_power_of_two() && !buckets.is_null(),
        "invalid stock FXDB index"
    );
    let key = name_hash(TERRAIN_EFFECT.as_bytes());
    let hash = (key ^ (key >> 16)).wrapping_mul(0x85eb_ca6b);
    let hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    let mut slot = (hash ^ (hash >> 16)) & (capacity - 1);
    for _ in 0..capacity {
        match unsafe { buckets.add(slot as usize).cast::<u32>().read_unaligned() } {
            candidate if candidate == key => return Ok(true),
            0 => return Ok(false),
            _ => slot = (slot + 1) & (capacity - 1),
        }
    }
    anyhow::bail!("stock FXDB index has no terminating terrain bucket")
}

// The three consumers of this ABI operate at the lookup, scans and warmup.
// A miss before ownership may replay stock. Once owned, a mismatch stops at
// the closest title operation; null is never a successful guest object.
/// # Safety
/// Exact 0643D8CB callsite, with the retail image and original RDI/ESI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_rest_terrain_lookup(
    image: usize,
    _unused: usize,
    literal: usize,
    flags: u32,
) -> u32 {
    report(|| {
        ensure!(
            image != 0 && literal == image + SHIFT + TERRAIN_LITERAL && flags == 0,
            "terrain effect lookup inputs changed"
        );
        let stock = unsafe {
            stock_terrain_cells(image) || stock_has_terrain_effect(image)?
        };
        let full = if stock { None } else { full_effects().ok() };
        let mut owners = TERRAIN_EFFECTS
            .lock()
            .ok()
            .context("terrain effect lock poisoned")?;
        let existing = owners.get(&image);
        let Some(full) = full.filter(|full| full.contains_effect(TERRAIN_EFFECT)) else {
            ensure!(
                existing.is_none(),
                "native terrain owner overlaps stock or lost its catalog"
            );
            return Ok(0);
        };
        let readiness = full.prepare_effect(TERRAIN_EFFECT)?;
        if let Some(old) = existing {
            ensure!(
                std::ptr::eq(old.readiness.catalog(), readiness.catalog()),
                "terrain catalog generation changed"
            );
            return Ok(1);
        }
        owners.insert(image, TerrainEffect::from_readiness(readiness)?);
        Ok(1)
    })
}

impl TerrainEffect {
    fn from_readiness(readiness: Arc<EffectReadiness>) -> Result<Self> {
        let effect = readiness
            .effect(TERRAIN_EFFECT)
            .context("missing terrain declaration")?;
        let catalog = readiness.catalog().bytes();
        let mut selectors = [u8::MAX; 2];
        for (destination, hash) in selectors.iter_mut().zip(TERRAIN_TECHNIQUES) {
            if let Some(row) = effect
                .techniques
                .iter()
                .find(|row| name_hash(&catalog[row.name.clone()]) == hash)
            {
                // The original scan always uses its low byte, even on overflow.
                *destination = row.ordinal as u8;
            }
        }
        let empty = effect.techniques.is_empty();
        Ok(Self {
            readiness,
            selectors,
            empty,
            warmup: None,
        })
    }
}

/// 0 stock, 2 error, 0x10000 | (selector1 << 8) | selector0 scans,
/// 0x20000 zero-technique marker. The loader's configuration is borrowed
/// just like the mounted effect; neither stock field is freed on terrain teardown.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_rest_terrain_selectors(image: usize) -> u32 {
    report(|| {
        let owners = TERRAIN_EFFECTS
            .lock()
            .ok()
            .context("terrain effect lock poisoned")?;
        Ok(owners.get(&image).map_or(0, |owner| {
            if owner.empty {
                0x20000
            } else {
                0x10000 | u32::from(u16::from_le_bytes(owner.selectors))
            }
        }))
    })
}

/// Stock-shaped native terrain effect object (`+C60` zeroed compute shells,
/// `+C68` technique words, `+C70` pass rows, `+C78` typed pass handles, `+CF8`
/// counts) for the reads of cell `0C36C290` that the native owner leaves null:
/// `0354A58A/A982/AC29/BCC8/BD02`, `06445F7E` and the warmup's `0643DB84`.
/// Returns 0 = no native terrain owner (stock replay), 1 = owner present but
/// the object cannot be described (focused stop), else the object address.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_rest_terrain_object(image: usize) -> usize {
    let owned = TERRAIN_EFFECTS
        .lock()
        .map(|owners| owners.contains_key(&image))
        .unwrap_or(false);
    if !owned {
        return 0;
    }
    match crate::startup_output::startup_row180_effect_hooks::retain_effect_stubbed(
        image,
        TERRAIN_EFFECT,
    ) {
        Ok(object) if object > 1 => object,
        Ok(_) => 1,
        Err(error) => {
            eprintln!("[arena] row 181 rest: native terrain effect object refused: {error:#}");
            1
        }
    }
}

/// Reader of the recipe cell `0C36C2B0` (`0354BD12`). 0 = stock replay (no native
/// owner, or the cell holds the native record the stock publication stored);
/// 2 = native owner but the cell holds no native configuration record, which
/// stock would read as null and fault.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_rest_terrain_record(image: usize) -> u32 {
    report(|| {
        let owned = TERRAIN_EFFECTS
            .lock()
            .ok()
            .context("terrain effect lock poisoned")?
            .contains_key(&image);
        if !owned {
            return Ok(0);
        }
        ensure!(
            unsafe { native_recipe_record(image) },
            "terrain recipe cell holds no native configuration record (warmup interner refused or not run)"
        );
        Ok(0)
    })
}

fn terrain_recipe(pass: &PassReadiness, selector: u8, desc: [u8; 32]) -> Result<TerrainWarmup> {
    // 0252EB20 takes the default depth-id cell for +1F == 0. Stock
    // also supplies it in +12. +16 is written after the cut; the other
    // scalar inputs below have already been initialized by the title.
    let attachment_formats = [0x1c, 0x1c, 0x1c, 0, 0, 0, 0, 0];
    ensure!(
        desc[0x15] == 0 && desc[0x17..0x1f] == attachment_formats && desc[0x1f] == 0,
        "terrain warmup scalar recipe changed"
    );
    ensure!(
        matches!(pass.stages, PassStages::Graphics { .. }),
        "terrain warmup pass is not graphics"
    );
    Ok(TerrainWarmup {
        pass: pass.ordinal,
        selector,
        vertex_declaration_cell: (*TERRAIN_VERTEX_CELL),
        color_state_id: u16::from_le_bytes([desc[0x10], desc[0x11]]),
        depth_state_id: u16::from_le_bytes([desc[0x12], desc[0x13]]),
        raster_state_id: desc[0x14],
        topology: 0x11,
        attachment_formats,
    })
}

/// # Safety
/// Exact 0643DB84 cut with readable stock stack descriptor in RDI.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_rest_terrain_warmup(
    image: usize,
    desc: usize,
) -> u32 {
    report(|| {
        let mut owners = TERRAIN_EFFECTS
            .lock()
            .ok()
            .context("terrain effect lock poisoned")?;
        let Some(owner) = owners.get_mut(&image) else {
            return Ok(0);
        };
        ensure!(
            unsafe { !stock_terrain_cells(image) },
            "terrain warmup overlaps stock owner"
        );
        let selector = unsafe { guest::<u8>(image, (*TERRAIN_SELECTORS)) };
        ensure!(
            selector == owner.selectors[0],
            "terrain warmup selector changed"
        );
        // DB92 is unconditional, unlike many optional-slot recipes. A missed
        // hash still indexes 255. Refuse an absent row rather than remapping it.
        let effect = owner
            .readiness
            .effect(TERRAIN_EFFECT)
            .context("missing terrain warmup effect")?;
        let row = effect
            .techniques
            .get(usize::from(selector))
            .context("terrain warmup has no indexed technique")?;
        // BEXTR(15,9) indexes the flat pass-pointer table, not a variation-
        // gated iterator. This also preserves a zero-count row with a valid index.
        let pass = effect
            .passes
            .get(((row.word >> 15) & 0x1ff) as usize)
            .context("terrain warmup has no indexed pass")?;
        // Only these bytes are initialized at DB84. Do not copy the omitted
        // first two pointers or the as-yet-unwritten topology byte.
        let mut scalar = [0u8; 32];
        for i in (0x10..=0x15).chain(0x17..=0x1f) {
            scalar[i] = unsafe { ((desc + i) as *const u8).read() };
        }
        owner.warmup = Some(terrain_recipe(pass, selector, scalar)?);
        Ok(1)
    })
}

/// Keeps the catalog alive with the recipe so a later consumer can resolve
/// the pass by ordinal and translate its original stage and side records.
pub(crate) fn terrain_warmup(
    image: usize,
) -> Result<Option<(Arc<EffectReadiness>, TerrainWarmup)>> {
    let owners = TERRAIN_EFFECTS
        .lock()
        .ok()
        .context("terrain effect lock poisoned")?;
    Ok(owners
        .get(&image)
        .and_then(|owner| Some((owner.readiness.clone(), owner.warmup.clone()?))))
}

struct Declaration {
    name: &'static str,
    literal: usize,
    cell: usize,
    technique: u32,
}
const DECLARATIONS: [Declaration; 4] = [
    Declaration {
        name: "water",
        literal: 0x09c5_fd31,
        cell: 0x0bf6_db28,
        technique: 0xe7c5_6e9c,
    },
    Declaration {
        name: "water_clip_fx",
        literal: 0x09c5_0d04,
        cell: 0x0bf6_9298,
        technique: 0x49d6_d1ff,
    },
    Declaration {
        name: "waterTex",
        literal: 0x09c4_ff71,
        cell: 0x0bf6_d510,
        technique: 0x1f09_8f45,
    },
    Declaration {
        name: "terrain_geometry",
        literal: 0x09c6_36a3,
        cell: 0x0bdc_a9f0,
        technique: 0x4593_e16c,
    },
];

type WaterPrograms = crate::native_mainview::water_programs::Programs;
struct EffectOwner {
    water: Option<Arc<std::sync::OnceLock<Arc<WaterPrograms>>>>,
    readiness: Arc<EffectReadiness>,
    selector: u8,
}
static EFFECTS: Mutex<BTreeMap<(usize, usize), EffectOwner>> = Mutex::new(BTreeMap::new());
// Arc identity is the allocation generation. Recorders must hold their lease
// until their completion fence; retirement only removes the publication.
static WATER: Mutex<BTreeMap<usize, Arc<OwnedBuffer>>> = Mutex::new(BTreeMap::new());

static GRID_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RestGridCell"));
const GRID_BYTES: usize = 0x800;
const GRID_PARENT: usize = 0x0643_db32;
const GRID_CALLER: usize = 0x0643_d87d;

struct Grid {
    shell: usize,
    roots: [Arc<OwnedBuffer>; 3],
    /// Persistent coherent host mapping of each root (the `+18h` CPU pointer of its engine record).
    hosts: [usize; 3],
    /// Engine root records published into `[shell+8*i]` (r51-s1, `startup_row181_grid_roots.rs`).
    records: Option<[usize; 3]>,
    aliases: Option<[GridRange; 3]>,
}

/// The grid binding keeps the backing alive after title retirement.
#[derive(Clone)]
pub(crate) struct GridRange {
    buffer: Arc<OwnedBuffer>,
}
impl GridRange {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer.handle())
            .range(GRID_BYTES as u64)
    }
}

static GRIDS: Mutex<BTreeMap<usize, Grid>> = Mutex::new(BTreeMap::new());

/// Ring snapshot for the `0354B085` readback gate. `busy` counts clones beyond the owner's own
/// (`roots` + published `aliases`): a recording retains a `GridRange` until its frame retires.
pub(crate) fn grid_ring(image: usize) -> Result<Option<crate::startup_row181_grid_roots::GridRing>> {
    let state = GRIDS
        .lock()
        .map_err(|_| anyhow::anyhow!("grid lock poisoned"))?;
    Ok(state.get(&image).map(|owner| {
        let baseline = 1 + usize::from(owner.aliases.is_some());
        crate::startup_row181_grid_roots::GridRing {
            shell: owner.shell,
            hosts: owner.hosts,
            records: owner.records,
            busy: owner.roots.each_ref().map(|root| Arc::strong_count(root) > baseline),
        }
    }))
}

pub(crate) fn terrain_grid_ranges(image: usize, shell: usize) -> Result<Option<[GridRange; 3]>> {
    let state = GRIDS
        .lock()
        .map_err(|_| anyhow::anyhow!("grid lock poisoned"))?;
    let Some(owner) = state.get(&image) else {
        return Ok(None);
    };
    // Once native owns the roots, the CPU shell has console-null slots.
    // Neither a changed shell nor an unpublished alias bank may replay stock.
    ensure!(owner.shell == shell, "terrain grid live shell changed");
    ensure!(
        owner.aliases.is_some(),
        "terrain grid aliases not published"
    );
    Ok(owner.aliases.clone())
}

/// At 025D33DE (after stock cleanup/TLS init) or 025D34E9 (valid TLS alias arm).
/// 0 replays stock, 1 preserves stock CPU rotation and skips console resources,
/// 2 stops before invalid native use. 3 is an uncommitted allocation failure.
/// # Safety
/// Caller supplies stock RBP, shell and the checked mapped image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_rest_grid(
    image: usize,
    shell: usize,
    bp: usize,
    alias: u32,
) -> u32 {
    report(|| {
        let word = |p: usize| unsafe { (p as *const usize).read_unaligned() };
        let dword = |p: usize| unsafe { (p as *const u32).read_unaligned() };
        if word(bp + 8) != image + SHIFT + GRID_PARENT {
            return Ok(0);
        }
        let outer = word(bp);
        ensure!(
            word(outer + 8) == image + SHIFT + GRID_CALLER,
            "unexpected terrain grid ancestry"
        );
        ensure!(
            shell != 0 && word(image + SHIFT + (*GRID_CELL)) == shell,
            "terrain grid owner mismatch"
        );
        let mut state = GRIDS
            .lock()
            .map_err(|_| anyhow::anyhow!("grid lock poisoned"))?;
        let cold = [0, 8, 0x10, 0x58, 0x60, 0x68]
            .into_iter()
            .all(|off| word(shell + off) == 0);
        if alias != 0 {
            let Some(grid) = state.get_mut(&image) else {
                return Ok(0);
            };
            ensure!(
                grid.shell == shell && cold && grid.aliases.is_none(),
                "unexpected terrain grid alias generation"
            );
            grid.aliases = Some(grid.roots.each_ref().map(|root| GridRange {
                buffer: root.clone(),
            }));
            // r51-s1: engine-shaped root records over the native mappings, so the per-frame stock
            // readback lock `0354B085 -> 0133CA50 -> 0133D230` and teardown `053B9DD0` run unchanged.
            grid.records = Some(unsafe {
                crate::startup_row181_grid_roots::publish_roots(image, shell, grid.hosts)?
            });
            return Ok(1);
        }
        ensure!(
            !state.contains_key(&image),
            "terrain grid already published"
        );
        if !cold {
            return Ok(0);
        }
        let desc = word(bp - 0x48);
        ensure!(
            desc == outer - 0xa0
                && dword(bp - 0x40) == 4
                && dword(bp + 0x10) == 2
                && dword(bp + 0x18) == 0x2d
                && word(bp + 0x20) == 0
                && word(bp + 0x28) == 0,
            "terrain grid arguments changed"
        );
        let source = image + SHIFT + (sv_core::sym!("g_terrainFeedbackGridCpu") as usize);
        ensure!(
            word(desc) == source
                && word(desc + 8) == GRID_BYTES
                && unsafe { ((desc + 16) as *const [u8; 21]).read_unaligned() } == [0; 21],
            "terrain grid seed descriptor changed"
        );
        // The title clears this actual seed global immediately before construction.
        let seed = unsafe { std::slice::from_raw_parts(source as *const u8, GRID_BYTES) };
        // Each slot is GPU-written (0354AE19) and CPU-read back (0354B0BE): host-visible, persistently
        // mapped and coherent so the engine record's `+18h` pointer stays valid for the shell's lifetime.
        let roots = with_startup_device(|instance, physical, device| {
            let slot = || -> Result<(Arc<OwnedBuffer>, usize)> {
                let mut buffer = initialized_buffer(
                    instance,
                    physical,
                    device,
                    seed,
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                )?;
                let host = unsafe { buffer.map_coherent()? } as usize;
                Ok((Arc::new(buffer), host))
            };
            let (a, b, c) = (slot()?, slot()?, slot()?);
            Ok(([a.0, b.0, c.0], [a.1, b.1, c.1]))
        });
        let (roots, hosts) = match roots {
            Ok(roots) => roots,
            Err(err) => {
                eprintln!("[arena] row 181 terrain grid allocation: {err:#}");
                return Ok(3);
            }
        };
        state.insert(
            image,
            Grid {
                shell,
                roots,
                hosts,
                records: None,
                aliases: None,
            },
        );
        Ok(1)
    })
}

/// 0 stock/no native owner, 1 active grid, 2 mismatched live shell.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_rest_grid_state(
    image: usize,
    shell: usize,
    retire: u32,
) -> u32 {
    report(|| {
        let mut state = GRIDS
            .lock()
            .map_err(|_| anyhow::anyhow!("grid lock poisoned"))?;
        let Some(owner) = state.get_mut(&image) else {
            return Ok(0);
        };
        ensure!(owner.shell == shell, "terrain grid live shell changed");
        if retire != 0 {
            owner.aliases.take();
            state.remove(&image);
            return Ok(0);
        }
        Ok(1)
    })
}

fn report(run: impl FnOnce() -> Result<u32>) -> u32 {
    match run() {
        Ok(result) => result,
        Err(error) => {
            eprintln!("[arena] row 181 rest: {error:#}");
            2
        }
    }
}

/// Returns 0 (stock), 1 (native) or 2 (conflicting/invalid native operation).
/// # Safety
/// Only callable by the checked effect callsite; image globals must be mapped.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_rest_effect(
    image: usize,
    id: usize,
    literal: usize,
    flags: u32,
) -> u32 {
    report(|| {
        let d = DECLARATIONS.get(id).context("unknown effect cut")?;
        ensure!(
            image != 0 && literal == image + SHIFT + d.literal && flags == 0,
            "effect inputs changed"
        );
        let mut state = EFFECTS
            .lock()
            .map_err(|_| anyhow::anyhow!("effect lock poisoned"))?;
        let key = (image, id);
        let stock = unsafe { ((image + SHIFT + d.cell) as *const usize).read_unaligned() };
        if stock != 0 {
            ensure!(
                !state.contains_key(&key),
                "stock effect overlaps native publication"
            );
            return Ok(0);
        }
        if id == 0
            && unsafe { ((image + SHIFT + 0x0b3d_3b38) as *const usize).read_unaligned() } != 0
        {
            ensure!(
                !state.contains_key(&key),
                "stock water alias overlaps native publication"
            );
            return Ok(0);
        }
        let full = full_effects()?;
        if !full.contains_effect(d.name) {
            ensure!(!state.contains_key(&key), "mounted effect disappeared");
            return Ok(0); // Keep the original required-lookup failure path.
        }
        let readiness = full.prepare_effect(d.name)?;
        if let Some(old) = state.get(&key) {
            ensure!(
                std::ptr::eq(old.readiness.catalog(), readiness.catalog()),
                "mounted effect changed"
            );
            return Ok(1);
        }
        let effect = readiness
            .effect(d.name)
            .context("missing prepared declaration")?;
        let catalog = readiness.catalog().bytes();
        let selector = match effect
            .techniques
            .iter()
            .find(|t| name_hash(&catalog[t.name.clone()]) == d.technique)
        {
            Some(technique) => {
                let value = u8::try_from(technique.ordinal)?;
                ensure!(
                    value != u8::MAX,
                    "effect selector collides with stock sentinel"
                );
                value
            }
            None => u8::MAX,
        };
        let water = (d.name == "waterTex" && selector != u8::MAX)
            .then(|| Arc::new(std::sync::OnceLock::new()));
        state.insert(key, EffectOwner { readiness: readiness.clone(), selector, water: water.clone() });
        drop(state);
        // No renderer locks under EFFECTS. If the declaration retires while
        // compiling, discard the batch instead of publishing to a new owner.
        if let Some(slot) = water {
            match WaterPrograms::build(
                &readiness, full.prepare_effect("WaterSimMgr"), full.prepare_effect("OceanWaveSim"),
                full.prepare_effect("ShallowWaterSim"),
            ) {
                Ok(programs) => {
                    let _ = slot.set(Arc::new(programs));
                }
                Err(e) => eprintln!("SkylineVice water prewarm unavailable: {e:#}"),
            }
        }
        Ok(1)
    })
}

pub(crate) fn water_programs(image: usize) -> Result<Arc<WaterPrograms>> {
    let id = DECLARATIONS.iter().position(|d| d.name == "waterTex").context("missing waterTex declaration")?;
    let state = EFFECTS.lock().map_err(|_| anyhow::anyhow!("effect lock poisoned"))?;
    state.get(&(image,id)).and_then(|owner| owner.water.as_ref()?.get().cloned()).context("water pipelines not prepared")
}

pub(crate) fn retire_water_programs() -> bool {
    let mut state = EFFECTS.lock().unwrap_or_else(|e| e.into_inner());
    state.values_mut().filter_map(|owner| owner.water.take()).count() != 0
}

/// Clone the mounted declaration lease for an eventual native pass consumer.
pub(crate) fn effect_readiness(image: usize, name: &str) -> Result<Option<Arc<EffectReadiness>>> {
    let Some(id) = DECLARATIONS
        .iter()
        .position(|declaration| declaration.name == name)
    else {
        return Ok(None);
    };
    let state = EFFECTS
        .lock()
        .map_err(|_| anyhow::anyhow!("effect lock poisoned"))?;
    Ok(state.get(&(image, id)).map(|owner| owner.readiness.clone()))
}

/// 0 = stock; 0x100 | selector = active native effect; 2 = registry error.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_rest_effect_state(image: usize, id: usize) -> u32 {
    report(|| {
        let state = EFFECTS
            .lock()
            .map_err(|_| anyhow::anyhow!("effect lock poisoned"))?;
        Ok(state
            .get(&(image, id))
            .map_or(0, |e| 0x100 | u32::from(e.selector)))
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_rest_retire_effects(image: usize, terrain: usize) -> u32 {
    report(|| {
        let mut state = EFFECTS
            .lock()
            .map_err(|_| anyhow::anyhow!("effect lock poisoned"))?;
        state.retain(|&(owner_image, id), _| owner_image != image || (id == 3) != (terrain != 0));
        Ok(0)
    })
}

pub(crate) fn water_upload(image: usize) -> Result<Option<Arc<OwnedBuffer>>> {
    Ok(WATER
        .lock()
        .map_err(|_| anyhow::anyhow!("water lock poisoned"))?
        .get(&image)
        .cloned())
}

/// Detach the resource before destroying the renderer and after draining all frame leases.
pub(crate) fn drain_water() -> Result<()> {
    WATER
        .lock()
        .map_err(|_| anyhow::anyhow!("water lock poisoned"))?
        .clear();
    Ok(())
}

fn initialized_buffer(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    bytes: &[u8],
    usage: vk::BufferUsageFlags,
) -> Result<OwnedBuffer> {
    let (props, memory) = unsafe {
        (
            instance.get_physical_device_properties(physical),
            instance.get_physical_device_memory_properties(physical),
        )
    };
    ensure!(
        bytes.len() <= props.limits.max_storage_buffer_range as usize,
        "water storage range exceeds device limit"
    );
    // Small single-seed buffer; OwnedBuffer flushes non-coherent mapped writes.
    let mut buffer = unsafe {
        OwnedBuffer::allocate(
            device,
            &memory,
            bytes.len() as u64,
            usage,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?
    };
    unsafe {
        buffer.write_full(bytes)?;
    }
    Ok(buffer)
}

/// 0 = replay stock; 1 = AL true; 2 = invalid ancestry/publication; 3 = native
/// allocation error, run stock's allocator/failure handling with the same arguments.
/// # Safety
/// `spill` is the checked `_SAVE` integer frame; `bp` is the stock caller RBP.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_rest_upload(
    image: usize,
    bp: usize,
    spill: usize,
) -> u32 {
    report(|| {
        let word = |p: usize| unsafe { (p as *const usize).read_unaligned() };
        let dword = |p: usize| unsafe { (p as *const u32).read_unaligned() };
        if word(bp + 8) != image + SHIFT + WATER_CALLER {
            return Ok(0);
        }
        let shell = image + SHIFT + WATER_SHELL;
        let rsp = spill + 0xd0;
        let desc = rsp + 0x18;
        let src = rsp + 0x40;
        ensure!(
            word(spill + 32) == shell
                && word(spill + 40) == 27
                && word(spill + 48) == 16
                && word(spill + 56) == 1
                && word(spill + 24) == desc
                && word(spill + 16) == 0x104
                && dword(rsp) == 0,
            "water upload register inputs changed"
        );
        ensure!(
            word(desc) == src
                && word(desc + 8) == WATER_SIZE
                && unsafe { ((desc + 16) as *const [u8; 21]).read_unaligned() } == [0; 21],
            "water upload descriptor changed"
        );
        let mut state = WATER
            .lock()
            .map_err(|_| anyhow::anyhow!("water lock poisoned"))?;
        if state.contains_key(&image) {
            ensure!(
                dword(shell + 8) == 27 && word(shell + 0x18) == 0 && word(shell + 0x28) == 0,
                "water upload gained stock backing"
            );
            return Ok(1); // Original early-out on nonzero count.
        }
        if dword(shell + 8) != 0 || word(shell + 0x18) != 0 || word(shell + 0x28) != 0 {
            return Ok(0);
        }
        // The title reads this stack span verbatim. It does not initialize its
        // contents in 02C20920; do not substitute a deterministic pattern.
        let bytes = unsafe { std::slice::from_raw_parts(src as *const u8, WATER_SIZE) };
        let buffer = match with_startup_device(|instance, physical, device| {
            initialized_buffer(
                instance,
                physical,
                device,
                bytes,
                vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::VERTEX_BUFFER,
            )
        }) {
            Ok(buffer) => buffer,
            Err(error) => {
                eprintln!("[arena] row 181 water buffer allocation: {error:#}");
                return Ok(3);
            }
        };
        // Preserve the live engine count/stride, mode and flags; bit 2 in +10
        // is the stock allocation-ownership bit and must remain clear.
        unsafe {
            ((shell + 8) as *mut u32).write_unaligned(27);
            ((shell + 0xc) as *mut u16).write_unaligned(16);
            ((shell + 0xe) as *mut u16).write_unaligned(0x104);
            let mode = (shell + 0x10) as *mut u16;
            mode.write_unaligned((mode.read_unaligned() & 0x8040) | 0x1601);
            ((shell + 0x14) as *mut u32).write_unaligned(0);
        }
        state.insert(image, Arc::new(buffer));
        Ok(1)
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_rest_water_retire(image: usize) -> u32 {
    report(|| {
        WATER
            .lock()
            .map_err(|_| anyhow::anyhow!("water lock poisoned"))?
            .remove(&image);
        Ok(0)
    })
}

// ---------------------------------------------------------------------------
// Row 181 package 05 completion: terrain page bank (atlas, three BC roots,
// paged image, page-table root alias). Retail ELF VAs; PE RVA = VA + 0x10000.
//
// Ownership map (see target/handoff-row181-terrain3.md):
//  * atlas 0C36BA28 / alias vector BA30..BA38: stock 08D4E480 runs (keyed arm,
//    CPU backing only); this module publishes the native image after it
//    returns (0643DCDB) and retires the alias before the root (0643E7A3).
//  * BC roots BA08/BA10/BA18 and the paged image C2D0: console arms of
//    01BCBCD0 / 01BC7E10. The generic texfamily owner already creates the CPU
//    shell + native image at those entries; this module only resolves its
//    registry (`terrain_bc_root`, `terrain_paged_image`). Block-compressed
//    0x47 admission itself is the texfamily patch in the handoff.
//  * page table BA58/BA60: keyed buffer owner + raw-view owner; this module is
//    the `RootResolver` that lets the raw-view entry claim the keyed root.
// ---------------------------------------------------------------------------
use crate::startup_output::startup_transient_transition::TransientViews;
use crate::startup_output::startup_transient_transition::publish_transient_texture;
use crate::startup_output::startup_transient_transition::retire_transient_texture;
use crate::startup_prim_keyedtarget as keyed;
use crate::startup_prim_rawview::RootBacking;
use crate::startup_prim_texfamily as tex;

static ATLAS_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RestAtlasCell"));
const ATLAS_ALIAS_LEN: usize = 0x0c36_ba34;
const ATLAS_ALIAS_PTR: usize = 0x0c36_ba38;
const BC_CELLS: [usize; 3] = [0x0c36_ba08, 0x0c36_ba10, 0x0c36_ba18];
static PAGE_ROOT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RestPageRootCell"));
static PAGED_OWNER_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RestPagedOwnerCell"));
static PAGED_SIDE_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RestPagedSideCell"));
static PAGED_MIPS_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row181RestPagedMipsCell"));
/// first = 0x22, last = 0x23 for the atlas, the three targets and the page table.
const TERRAIN_KEY: u32 = 0x0023_0022;
/// 16-bit lane multiplier loaded by `vpbroadcastw` at 0643E0D8 from 09D1B732.
#[allow(dead_code)]
pub(crate) const BC_EXTENT_MULTIPLIER: u16 = 0x0108;
const ATLAS_SIDE: u32 = 330;
const ATLAS_FORMAT: u8 = 0x11;
const BC_ENGINE_FORMAT: u8 = 0x47;
const PAGED_ENGINE_FORMAT: u8 = 0x39;
const PAGE_TABLE_FORMAT: u8 = 0x3e;
/// Description bytes 08D4E4DA..08D4E506 store for the exact row path.
const ATLAS_DESC: [u8; 14] = [0x4a, 0x01, 0x4a, 0x01, 0x01, 0x00, 0x01, 0x11, 0xff, 0x00, 0x01, 0x00, 0x00, 0x00];

/// BC block geometry. Elements of the title's BC backings are blocks: the
/// 09E8DC40 entry of 0x47 is 4, so bytes/element (`2 * entry`, 01BCB..) is the
/// 8-byte BC1 block (16 for BC2/3/5/6H/7).
#[allow(dead_code)]
pub(crate) fn bc_blocks(width: u32, height: u32) -> (u32, u32) {
    (width.div_ceil(4).max(1), height.div_ceil(4).max(1))
}

/// Blocks of the whole mip chain, with the title's per-mip clamp to one texel.
#[allow(dead_code)]
pub(crate) fn bc_chain_blocks(width: u32, height: u32, mips: u32, layers: u32) -> Option<u64> {
    let mut total = 0u64;
    for mip in 0..mips {
        let (bx, by) = bc_blocks((width >> mip).max(1), (height >> mip).max(1));
        total = total.checked_add(u64::from(bx) * u64::from(by))?;
    }
    total.checked_mul(u64::from(layers.max(1)))
}

/// Corrected 0643E0D8 lane math: a 16-bit multiply of the preset word by 0x0108.
#[allow(dead_code)]
pub(crate) fn bc_root_side(preset: u16) -> u16 {
    preset.wrapping_mul(BC_EXTENT_MULTIPLIER)
}

/// Buffer-to-image copy that preserves BC block semantics: rows are whole
/// blocks (`bufferRowLength`/`bufferImageHeight` are multiples of four texels)
/// and the extent is the real mip extent, which Vulkan accepts when it ends on
/// the image edge (Copy Commands: compressed copies).
#[allow(dead_code)]
pub(crate) fn bc_buffer_image_copy(buffer_offset: u64, mip: u32, width: u32, height: u32) -> vk::BufferImageCopy {
    let (mw, mh) = ((width >> mip).max(1), (height >> mip).max(1));
    let (bx, by) = bc_blocks(mw, mh);
    vk::BufferImageCopy::default()
        .buffer_offset(buffer_offset)
        .buffer_row_length(bx * 4)
        .buffer_image_height(by * 4)
        .image_subresource(
            vk::ImageSubresourceLayers::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .mip_level(mip)
                .layer_count(1),
        )
        .image_extent(vk::Extent3D { width: mw, height: mh, depth: 1 })
}

/// One sampled BC root: lease on the texfamily-owned native image.
#[derive(Clone)]
#[allow(dead_code)]
pub(crate) struct BcRoot {
    pub(crate) image: vk::Image,
    pub(crate) format: vk::Format,
    pub(crate) extent: vk::Extent3D,
    pub(crate) blocks: u64,
    pub(crate) generation: u64,
    _lease: Arc<tex::NativeImage>,
}

/// Resolve root `which` (0..3 = BA08/BA10/BA18). `None` before the title
/// publishes it or when texfamily did not take the console arm (stock shell).
#[allow(dead_code)]
pub(crate) fn terrain_bc_root(image: usize, which: usize) -> Result<Option<BcRoot>> {
    let cell = *BC_CELLS.get(which).context("terrain BC root index")?;
    let backing = unsafe { guest::<usize>(image, cell) };
    if backing == 0 {
        return Ok(None);
    }
    let Some(native) = tex::resolve_backing(image, backing) else {
        return Ok(None);
    };
    let d = native.desc;
    ensure!(
        d.fmt == BC_ENGINE_FORMAT && d.kind == 1 && d.cnt == 1 && d.mips == 1 && d.samples == 0,
        "terrain BC root {which} shape changed"
    );
    let mapped = crate::vk_formats::engine_format_to_vk(d.fmt, 0).context("BC format table")?;
    ensure!(
        native.image.format == mapped.format
            && mapped.block_extent.width == 4
            && native.image.extent.width == u32::from(d.w)
            && native.image.extent.height == u32::from(d.h)
            && u32::from(d.w) % 4 == 0
            && u32::from(d.h) % 4 == 0
            && native.image.usage.contains(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST),
        "terrain BC root {which} native image does not carry its BC contract"
    );
    Ok(Some(BcRoot {
        image: native.image.image,
        format: native.image.format,
        extent: native.image.extent,
        blocks: bc_chain_blocks(u32::from(d.w), u32::from(d.h), 1, 1).context("BC block count")?,
        generation: native.generation,
        _lease: native.image.clone(),
    }))
}

/// Paged image 0C36C2D0: square R16_UINT, `mips` levels, one view per mip.
#[derive(Clone)]
#[allow(dead_code)]
pub(crate) struct PagedImage {
    pub(crate) image: vk::Image,
    pub(crate) side: u32,
    pub(crate) mips: u32,
    pub(crate) mip_views: Vec<vk::ImageView>,
    _lease: Arc<tex::NativeImage>,
}

/// The clear dispatch needs only the live native backing. Its storage views
/// are created and retained by the dispatch, not taken from the guest vector.
pub(crate) struct PagedBacking {
    pub(crate) image: vk::Image,
    pub(crate) side: u32,
    pub(crate) mips: u32,
    lease: Arc<tex::NativeImage>,
}

fn paged_backing(image: usize) -> Result<Option<(usize, PagedBacking)>> {
    let owner = unsafe { guest::<usize>(image, (*PAGED_OWNER_CELL)) };
    if owner == 0 {
        return Ok(None);
    }
    let backing = unsafe { ((owner + 8) as *const usize).read_unaligned() };
    let Some(native) = tex::resolve_backing(image, backing) else {
        return Ok(None);
    };
    let (side, mips) = unsafe {
        (guest::<u32>(image, (*PAGED_SIDE_CELL)), guest::<u32>(image, (*PAGED_MIPS_CELL)))
    };
    let d = native.desc;
    ensure!(
        d.fmt == PAGED_ENGINE_FORMAT
            && d.kind == 1
            && d.cnt == 1
            && u32::from(d.w) == side
            && u32::from(d.h) == side
            && u32::from(d.mips) == mips
            && mips != 0
            && native.image.mips == mips
            && native.image.format == vk::Format::R16_UINT
            && native.image.usage.contains(vk::ImageUsageFlags::STORAGE),
        "terrain paged image shape or storage usage does not match its bookkeeping cells"
    );
    Ok(Some((owner, PagedBacking {
        image: native.image.image,
        side,
        mips,
        lease: native.image.clone(),
    })))
}

pub(crate) fn terrain_paged_backing(image: usize) -> Result<Option<PagedBacking>> {
    Ok(paged_backing(image)?.map(|(_, backing)| backing))
}

pub(crate) fn terrain_paged_image(image: usize) -> Result<Option<PagedImage>> {
    let Some((owner, backing)) = paged_backing(image)? else {
        return Ok(None);
    };
    // 03DEB6D2..B739: [owner+48] holds one record per mip (index = mip * stride).
    let vector = unsafe { ((owner + 0x48) as *const usize).read_unaligned() };
    let mut mip_views = Vec::new();
    if vector != 0 {
        let kind = unsafe { ((owner + 0x76) as *const u8).read() };
        let count = unsafe { ((owner + 0x74) as *const u16).read_unaligned() };
        let stride = if kind == 3 { 1 } else { count / if kind == 2 { 6 } else { 1 } };
        ensure!(stride != 0, "terrain paged image has a zero mip-view stride");
        for mip in 0..backing.mips as usize {
            let record = unsafe { ((vector + 8 * mip * usize::from(stride)) as *const usize).read_unaligned() };
            let (_, view, root, range) = tex::resolve_view(image, record).context("paged mip view is not native")?;
            ensure!(
                Arc::ptr_eq(&root, &backing.lease)
                    && range.base_mip_level == mip as u32 && range.level_count == 1
                    && range.base_array_layer == 0 && range.layer_count == 1,
                "paged mip view {mip} belongs to a different root or range"
            );
            mip_views.push(view);
        }
    }
    Ok(Some(PagedImage {
        image: backing.image,
        side: backing.side,
        mips: backing.mips,
        mip_views,
        _lease: backing.lease,
    }))
}

// -- atlas ------------------------------------------------------------------

struct AtlasAlias {
    record: usize,
    view: vk::ImageView,
    _root: Arc<dyn Send + Sync>,
}
struct Atlas {
    backing: usize,
    image: vk::Image,
    views: TransientViews,
    root: Arc<dyn Send + Sync>,
    alias: Option<AtlasAlias>,
}
static ATLAS: Mutex<BTreeMap<usize, Atlas>> = Mutex::new(BTreeMap::new());

/// Alias lease: same VkImage, mip-0 storage view, valid until retired.
#[derive(Clone)]
#[allow(dead_code)]
pub(crate) struct AtlasLease {
    pub(crate) backing: usize,
    pub(crate) image: vk::Image,
    pub(crate) views: TransientViews,
    pub(crate) alias_view: Option<vk::ImageView>,
    pub(crate) alias_record: Option<usize>,
    _root: Arc<dyn Send + Sync>,
}
#[allow(dead_code)]
pub(crate) fn terrain_atlas(image: usize) -> Result<Option<AtlasLease>> {
    let state = ATLAS.lock().map_err(|_| anyhow::anyhow!("atlas lock poisoned"))?;
    Ok(state.get(&image).map(|a| AtlasLease {
        backing: a.backing,
        image: a.image,
        views: a.views,
        alias_view: a.alias.as_ref().map(|alias| alias.view),
        alias_record: a.alias.as_ref().map(|alias| alias.record),
        _root: a.root.clone(),
    }))
}

unsafe fn planner_node(backing: usize) -> Result<()> {
    ensure!(backing != 0 && backing % 8 == 0, "unaligned atlas backing");
    let get = |at: usize| unsafe { ((backing + at) as *const usize).read_unaligned() };
    let link = get(0x30);
    ensure!(
        unsafe { ((backing + 0x12) as *const u16).read_unaligned() } != 0
            && link != 0
            && unsafe { (link as *const usize).read_unaligned() } & 7 == 2,
        "atlas backing has no tag-2 planner node"
    );
    let node = link - 0x18;
    let at = |off: usize| unsafe { ((node + off) as *const u32).read_unaligned() };
    ensure!(
        unsafe { ((node + 0x10) as *const usize).read_unaligned() } == backing
            && at(0x20) == TERRAIN_KEY & 0xffff
            && at(0x24) == TERRAIN_KEY >> 16,
        "atlas planner node does not carry interval 22..=23"
    );
    Ok(())
}


/// Device-local 330x330 R32G32_UINT atlas, one mip. Features are queried through
/// the shared title format table; a missing feature is an error, never a
/// substitute format.
struct AtlasImage {
    device: ash::Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    views: Vec<vk::ImageView>,
}
impl Drop for AtlasImage {
    fn drop(&mut self) {
        unsafe {
            for view in self.views.drain(..) {
                self.device.destroy_image_view(view, None);
            }
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

unsafe fn create_atlas_image(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    device: &ash::Device,
    engine_usage: u16,
) -> Result<(AtlasImage, TransientViews)> {
    let mapped = crate::vk_formats::engine_format_to_vk(ATLAS_FORMAT, 0).context("atlas format")?;
    let mut usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE
        | vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC;
    let color = engine_usage & 0x20 != 0;
    if color {
        usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
    }
    let features = unsafe { instance.get_physical_device_format_properties(physical, mapped.format) }
        .optimal_tiling_features;
    mapped.check_optimal_features(features, usage, vk::FormatFeatureFlags::empty())?;
    let limits = unsafe {
        instance.get_physical_device_image_format_properties(
            physical,
            mapped.format,
            vk::ImageType::TYPE_2D,
            vk::ImageTiling::OPTIMAL,
            usage,
            vk::ImageCreateFlags::empty(),
        )
    }
    .context("atlas image format limits")?;
    ensure!(limits.max_extent.width >= ATLAS_SIDE && limits.max_extent.height >= ATLAS_SIDE, "atlas exceeds image limits");
    let image = unsafe {
        device.create_image(
            &vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(mapped.format)
                .extent(vk::Extent3D { width: ATLAS_SIDE, height: ATLAS_SIDE, depth: 1 })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(usage)
                .sharing_mode(vk::SharingMode::EXCLUSIVE)
                .initial_layout(vk::ImageLayout::UNDEFINED),
            None,
        )
    }
    .context("create atlas image")?;
    let mut owned = AtlasImage { device: device.clone(), image, memory: vk::DeviceMemory::null(), views: Vec::new() };
    let requirements = unsafe { device.get_image_memory_requirements(image) };
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    let index = (0..memory.memory_type_count)
        .find(|&i| {
            requirements.memory_type_bits & (1 << i) != 0
                && memory.memory_types[i as usize].property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
        })
        .context("no device-local memory type for the atlas")?;
    let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
    owned.memory = unsafe {
        device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(requirements.size)
                .memory_type_index(index)
                .push_next(&mut dedicated),
            None,
        )
    }
    .context("allocate atlas memory")?;
    unsafe { device.bind_image_memory(image, owned.memory, 0) }.context("bind atlas memory")?;
    let view = |owned: &mut AtlasImage| -> Result<vk::ImageView> {
        let created = unsafe {
            device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(mapped.format)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .level_count(1)
                            .layer_count(1),
                    ),
                None,
            )
        }
        .context("create atlas view")?;
        owned.views.push(created);
        Ok(created)
    };
    let sampled = view(&mut owned)?;
    let storage = view(&mut owned)?;
    let attachment = if color { Some(view(&mut owned)?) } else { None };
    Ok((owned, TransientViews { sampled: Some(sampled), storage: Some(storage), attachment }))
}

fn publish_atlas(image: usize) -> Result<u32> {
    let backing = unsafe { guest::<usize>(image, (*ATLAS_CELL)) };
    if backing == 0 {
        return Ok(0);
    }
    let mut state = ATLAS.lock().map_err(|_| anyhow::anyhow!("atlas lock poisoned"))?;
    if let Some(old) = state.get(&image) {
        if old.backing == backing {
            return Ok(1);
        }
        // Teardown/recreate (06445310): alias first, then the stale root.
        crate::startup_reader_chokes::forget_vk_image(image, old.image)?;
        let mut old = state.remove(&image).context("atlas generation")?;
        old.alias.take();
        retire_transient_texture(image as *const u8, old.backing)?;
    }
    unsafe { planner_node(backing) }?;
    let fields = unsafe { ((backing) as *const [u8; 0x48]).read_unaligned() };
    let usage = u16::from_le_bytes([fields[0x0e], fields[0x0f]]);
    ensure!(
        u16::from_le_bytes([fields[0x10], fields[0x11]]) == 0x0981 && fields[0x38..0x46] == ATLAS_DESC,
        "atlas backing is not the 330x330 R32G32_UINT transient"
    );
    ensure!(
        matches!(usage, 0x188 | 0x1a8),
        "atlas usage {usage:#x} differs from the 08D4E523 recipe"
    );
    let recipe = keyed::TextureRecipe::from_backing(ATLAS_DESC, fields, usage)?;
    ensure!(
        (recipe.width, recipe.height, recipe.mips, recipe.engine_format) == (ATLAS_SIDE, ATLAS_SIDE, 1, ATLAS_FORMAT),
        "atlas recipe changed"
    );
    // One alias entry (08D4E71B, type 2, mip 0) of this same backing.
    let (len, vector) = unsafe { (guest::<u32>(image, ATLAS_ALIAS_LEN), guest::<usize>(image, ATLAS_ALIAS_PTR)) };
    ensure!(len == 1 && vector != 0, "atlas alias vector is not the single stock entry");
    let record = unsafe { (vector as *const usize).read_unaligned() };
    ensure!(
        record != 0 && unsafe { ((record + 8) as *const usize).read_unaligned() } == backing,
        "atlas alias record does not alias the atlas backing"
    );
    let created = with_startup_device(|instance, physical, device| unsafe {
        create_atlas_image(instance, physical, device, usage)
    });
    let (texture, views) = match created {
        Ok(created) => created,
        Err(error) => {
            eprintln!("[arena] row 181 terrain atlas allocation: {error:#}");
            return Ok(0); // stock record stays; the planner coverage report names it.
        }
    };
    let handle = texture.image;
    let lease: Arc<dyn Send + Sync> = Arc::new(texture);
    unsafe {
        publish_transient_texture(
            image as *const u8,
            backing,
            0x22,
            0x23,
            handle,
            views,
            lease.clone(),
        )
    }?;
    let alias_view = views.storage.context("atlas storage view")?;
    state.insert(
        image,
        Atlas {
            backing,
            image: handle,
            views,
            root: lease.clone(),
            alias: Some(AtlasAlias { record, view: alias_view, _root: lease }),
        },
    );
    Ok(1)
}

/// Post-stock hook at 0643DCDB (the return of `08D4E480`). 0 = nothing
/// published (stock record stays), 1 = native atlas + alias published, 2 = stop.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_rest_atlas(image: usize) -> u32 {
    report(|| publish_atlas(image))
}

/// Pre-teardown hook at 0643E7A3 (`08D4E790`): retire alias before root.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_rest_atlas_retire(image: usize) -> u32 {
    report(|| {
        crate::startup_row181_terrain_consumers::retire_shell(image);
        let mut state = ATLAS.lock().map_err(|_| anyhow::anyhow!("atlas lock poisoned"))?;
        if let Some(atlas) = state.get(&image) {
            crate::startup_reader_chokes::forget_vk_image(image, atlas.image)?;
        }
        if let Some(mut atlas) = state.remove(&image) {
            atlas.alias.take(); // aliases die first,
            retire_transient_texture(image as *const u8, atlas.backing)?; // then the root.
        }
        Ok(0)
    })
}

// -- page table ---------------------------------------------------------------

/// Raw-view `RootResolver` for the keyed 393,216-byte page-table root (BA58).
/// Claims only that exact root, only for its keyed generation, and only when the
/// buffer geometry equals the paged image's `side * side * mips` bookkeeping.
#[allow(dead_code)]
pub(crate) fn terrain_page_root(image: usize, root: usize) -> Option<RootBacking> {
    if root == 0 || unsafe { guest::<usize>(image, (*PAGE_ROOT_CELL)) } != root {
        return None;
    }
    let (side, mips) = unsafe { (guest::<u32>(image, (*PAGED_SIDE_CELL)), guest::<u32>(image, (*PAGED_MIPS_CELL))) };
    let bytes = u64::from(side.checked_mul(side)?.checked_mul(mips)?);
    let buffer = keyed::acquire_transient_buffer(image, root, 0x22).ok()?;
    if bytes == 0 || buffer.size != bytes || buffer.engine_format != PAGE_TABLE_FORMAT || buffer.stride != 1 {
        return None;
    }
    let lease = buffer.lease();
    Some(RootBacking {
        buffer: buffer.buffer,
        base: 0,
        size: buffer.size,
        generation: Arc::as_ptr(&lease).cast::<u8>() as usize as u64,
        lease,
    })
}

/// Storage-buffer range for a lowered consumer (bind builder / refresh).
#[allow(dead_code)]
pub(crate) fn terrain_page_table(image: usize) -> Result<Option<(vk::DescriptorBufferInfo, Arc<dyn Send + Sync>)>> {
    let root = unsafe { guest::<usize>(image, (*PAGE_ROOT_CELL)) };
    Ok(terrain_page_root(image, root).map(|backing| {
        (
            vk::DescriptorBufferInfo::default().buffer(backing.buffer).offset(0).range(backing.size),
            backing.lease,
        )
    }))
}

/// Idempotent integration point for `register_prim_root_resolvers` in lib.rs.
#[allow(dead_code)]
pub(crate) fn register_terrain_root_resolver() -> Result<()> {
    crate::startup_prim_rawview::register_root_resolver(terrain_page_root)
}

/// Device teardown: aliases first, then roots (frame leases persist).
#[allow(dead_code)]
pub(crate) fn retire_terrain_pages() -> bool {
    let mut state = ATLAS.lock().unwrap_or_else(|e| e.into_inner());
    let live = !state.is_empty();
    for (image, atlas) in std::mem::take(&mut *state) {
        crate::startup_row181_terrain_consumers::retire_shell(image);
        let _ = crate::startup_reader_chokes::forget_vk_image(image, atlas.image);
        let Atlas { backing, alias, .. } = atlas;
        drop(alias);
        let _ = retire_transient_texture(image as *const u8, backing);
    }
    live
}
