//! Native CPU FXDB tables and render-configuration identities. These are not
//! console stage/pair objects or callable retail render-configuration records.
//! Install the typed-reader guards before publishing any of these tables.
use crate::sched::effect_services::{self as startup_effect_params, ParameterLayout};
use crate::startup_effect_db::name_hash;
use crate::startup_effect_host::EffectHost;
use crate::startup_effect_readiness::{EffectReadiness, PassReadiness, PassStages, StageId};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, HashMap, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use crate::native_geometry::title_mem::{PE_BIAS, TitleMemory};
use crate::native_geometry::world_select::{
    AdmittedProfileKeys, MAX_PROFILES, OwnedEffect, PROFILE_COLUMNS, ProfileKeys,
};

#[path = "world_profile_publication.rs"]
pub(crate) mod world_profile_publication;

const COMPUTE: usize = 5;

#[derive(Clone, Copy, Eq, PartialEq, Hash, Debug)]
enum StageIdentity {
    Packaged(std::num::NonZeroU64),
    // Retail may derive a hash if no packaged identity is usable. Do not
    // collapse unrelated zero-key stage programs into the same native entry.
    Local { catalog: usize, stage: StageId },
}

#[derive(Clone, Copy, Eq, PartialEq, Hash, Debug)]
struct GraphicsStages([Option<StageIdentity>; COMPUTE]);

/// Native `+C78` graphics pass handle. Stock readers treat a non-null `+C78` entry as a
/// linked pass and test `[pass+8] != 0` before interning its render configuration
/// (`0642EEEE`, `02524DCD`). Rust struct layout is unspecified, so a bare readiness
/// record made that test depend on the compiler. This handle pins it: `+0` ordinal,
/// `+8` nonzero marker (never a guest pointer; the interner owner resolves the pass by
/// the handle's address and nothing dereferences `+8`).
#[repr(C)]
pub(crate) struct PassHandle {
    pub ordinal: usize,
    pub linked: usize,
}

struct Tables {
    object: Box<[u64; 0x1000 / 8]>,
    ready: Arc<EffectReadiness>,
    effect: usize,
    /// Frozen at this owner's first effect publication. Re-retention must not
    /// admit later profile registrations: stock 00329E30 does not backfill effects.
    world_profiles: Option<Arc<AdmittedProfileKeys>>,
    /// Admission failure is frozen too: unrelated effects still publish, while
    /// a world selector gets the original diagnostic, never a later snapshot.
    world_profile_error: Option<Arc<str>>,
    /// AL2: this owner's publication of the effect (nonzero, assigned by `insert_effect`; an
    /// effect is published once per image and never refreshed).
    publication: u64,
    /// AL2: mount generation of the catalogue `ready` was built from (`Registry::mount_of`).
    mount_generation: u64,
    stages: [Box<[usize]>; COMPUTE + 1],
    /// Typed `+C78` pass handles (see [`PassHandle`]); `pairs` holds their addresses.
    handles: Box<[PassHandle]>,
    words: Box<[u32]>,
    rows: Box<[[u8; 24]]>,
    /// The stock `+C70` image: pass rows followed by the per-pass list region.
    pass_block: Box<[u8]>,
    /// `effect+0`: CPU parameter layout (see `startup_effect_params`).
    params: Option<ParameterLayout>,
    pairs: Box<[usize]>,
    hashes: Box<[u32]>,
    graphics: Box<[Option<GraphicsStages>]>,
    /// Zeroed stock-sized stage shells when `+C60` compute entries are stubbed
    /// (see `Tables::stub_compute_stages`); empty otherwise.
    stubs: Box<[[u64; STAGE_STUB_QWORDS]]>,
}

/// Bytes `0..0x100` of a stock compute stage object: the retail stage compare in
/// the compute-stage setup reads `[stage+0xD0..0xE8]` (pointers) and the bytes
/// `+0xF0..0xF3`, and treats a null pointer as "differs".
const STAGE_STUB_QWORDS: usize = 0x100 / 8;

/// Variations a stock reader dereferences, by technique hash. Unlisted variations
/// (for example a compute pass whose `+C78` entry stock never reads) are not required
/// to be graphics passes.
pub(crate) type Slots<'a> = &'a [(u32, &'a [usize])];

impl Tables {
    /// The caller must own the original load-boundary profile publication and
    /// keep the counted prefix stable. This helper adds no title synchronization.
    fn admit_world_profiles(
        &mut self,
        memory: &dyn TitleMemory,
        image: usize,
        name: &str,
    ) -> Result<()> {
        ensure!(
            self.world_profiles.is_none(),
            "world profiles already admitted"
        );
        let keys = Arc::new(ProfileKeys::capture(
            memory,
            memory.global(0x0E3F_2080),
            memory.global(0x0E3F_2090),
        )?);
        self.attach_world_profiles(image, name, keys)
    }

    fn attach_world_profiles(
        &mut self,
        image: usize,
        name: &str,
        keys: Arc<ProfileKeys>,
    ) -> Result<()> {
        let effect =
            OwnedEffect::from_readiness(image, self.address(), name, Arc::clone(&self.ready))?;
        let admitted = Arc::new(AdmittedProfileKeys::admit_at_load(effect, keys)?);
        // 0851FCD6..0851FD8D. Stock readers such as 00312A90 index the
        // effect directly. A zero selector is a hit, including at columns
        // 16 and 17, so all misses must carry the frozen 0xff sentinel.
        let selectors = admitted.selector_bytes()?;
        let mut words = [[0u8; 8]; (0xC38 - 8) / 8];
        let (rows, presence) = words.as_flattened_mut().split_at_mut(MAX_PROFILES * PROFILE_COLUMNS);
        rows.copy_from_slice(selectors.as_flattened());
        for row in &selectors {
            for (present, &selector) in presence.iter_mut().zip(row) {
                *present |= u8::from(selector != 0xff);
            }
        }
        // All fallible work precedes the publication. Leave the parameter
        // pointer at +0 and the first stage list at +C38 untouched.
        for (dst, bytes) in self.object[1..0xC38 / 8].iter_mut().zip(words) {
            *dst = u64::from_le_bytes(bytes);
        }
        self.world_profiles = Some(admitted);
        Ok(())
    }

    fn new(ready: Arc<EffectReadiness>, name: &str, required: &[(u32, usize)]) -> Result<Self> {
        Self::build(ready, name, required, &[])
    }

    fn build(
        ready: Arc<EffectReadiness>,
        name: &str,
        required: &[(u32, usize)],
        slots: Slots<'_>,
    ) -> Result<Self> {
        let db = ready.catalog();
        let bytes = db.bytes();
        let src = db.effect(name).context("missing FXDB effect")?;
        let e = ready.effect(name).context("no validated FXDB effect")?;
        let mut stages = std::array::from_fn(|_| <Box<[usize]>>::default());
        for (f, dst) in stages.iter_mut().enumerate() {
            let mut array = vec![0]; // Ordinal zero is always the null selector.
            for &id in &e.local_stages[f] {
                let stage = ready.stage(id).context("missing effect-local stage")?;
                array.push(if stage.program.is_some() {
                    std::ptr::from_ref(stage).addr()
                } else {
                    0
                });
            }
            *dst = array.into_boxed_slice();
        }
        let words: Box<[_]> = e.techniques.iter().map(|t| t.word).collect();
        let hashes: Box<[_]> = e
            .techniques
            .iter()
            .map(|t| name_hash(&bytes[t.name.clone()]))
            .collect();
        for (i, t) in e.techniques.iter().enumerate() {
            let start = ((words[i] >> 15) & 0x1ff) as usize;
            let count = (words[i] >> 24) as usize;
            ensure!(
                t.ordinal == i
                    && t.passes == (start..start + count)
                    && t.passes.end <= e.passes.len(),
                "bad technique range"
            );
        }
        for &(hash, variations) in required {
            let selector = hashes
                .iter()
                .position(|&x| x == hash)
                .context("required technique absent")?;
            ensure!(
                selector < 255 && e.techniques[selector].passes.len() >= variations,
                "required pass range unavailable"
            );
        }
        let stage_key = |id: StageId| {
            let raw = db.stages[id.family as usize][id.ordinal as usize].key;
            std::num::NonZeroU64::new(raw).map_or(
                StageIdentity::Local {
                    catalog: std::ptr::from_ref(db).addr(),
                    stage: id,
                },
                StageIdentity::Packaged,
            )
        };
        let mut handles = Vec::with_capacity(e.passes.len());
        let mut rows = Vec::new();
        let mut graphics = Vec::new();
        for (i, pass) in e.passes.iter().enumerate() {
            ensure!(pass.ordinal == i, "sparse FXDB pass ordinals");
            let row: [u8; 24] = bytes[pass.record.clone()].try_into()?;
            let combo = match pass.stages {
                // An unlowered pass (stage without a native program, e.g. the
                // voxelization VS/GS pair) gets a null +C78 entry: stock readers test
                // the entry before interning, exactly as for a compute variation.
                PassStages::Compute(_) | PassStages::Unlowered(_) => None,
                PassStages::Graphics {
                    vertex, fragment, ..
                } => Some(GraphicsStages([
                    Some(stage_key(vertex)),
                    fragment.map(stage_key),
                    None,
                    None,
                    None,
                ])),
            };
            // Exactly as stock, compute resolves via row byte 5 and +C60, not
            // +C78. Graphics entries are typed pass handles (not AGC pairs).
            handles.push(PassHandle {
                ordinal: i,
                linked: 1,
            });
            graphics.push(combo);
            rows.push(row);
        }
        let handles = handles.into_boxed_slice();
        let pairs: Vec<usize> = handles
            .iter()
            .zip(&graphics)
            .map(|(handle, combo)| {
                if combo.is_some() {
                    std::ptr::from_ref(handle).addr()
                } else {
                    0
                }
            })
            .collect();
        let effect = e.ordinal;
        let layout = startup_effect_params::layout(bytes, src)?;
        let pass_block = startup_effect_params::pass_block(bytes, src, &layout);
        let mut tables = Self {
            object: Box::new([0; 0x1000 / 8]),
            ready: Arc::clone(&ready),
            effect,
            world_profiles: None,
            world_profile_error: None,
            publication: 0,
            mount_generation: 0,
            stages,
            handles,
            words,
            rows: rows.into_boxed_slice(),
            pass_block,
            params: None,
            pairs: pairs.into_boxed_slice(),
            hashes,
            graphics: graphics.into_boxed_slice(),
            stubs: Box::default(),
        };
        for (family, list) in tables.stages.iter().enumerate() {
            tables.object[(0xC38 + family * 8) / 8] = list.as_ptr().addr() as u64;
        }
        crate::sched::effect_name::store_name(&mut tables.object[..], name);
        tables.object[0xC68 / 8] = tables.words.as_ptr().addr() as u64;
        tables.object[0xC70 / 8] = tables.pass_block.as_ptr().addr() as u64;
        tables.object[0xC78 / 8] = tables.pairs.as_ptr().addr() as u64;
        tables.object[0xC80 / 8] = tables.hashes.as_ptr().addr() as u64;
        tables.object[0xC98 / 8] = bytes[src.parameters.clone()].as_ptr().addr() as u64;
        tables.object[0xCF8 / 8] = u64::from(u16::try_from(e.techniques.len())?)
            | (u64::from(u16::try_from(e.passes.len())?) << 16)
            | (u64::from(u8::try_from(tables.stages[0].len())?) << 32);
        tables.object[0xC88 / 8] = bytes[layout.primary.clone()].as_ptr().addr() as u64;
        tables.object[0xC90 / 8] = match &layout.shared {
            startup_effect_params::SharedTable::Reference => {
                bytes[db.shared_block.clone()].as_ptr().addr() as u64
            }
            startup_effect_params::SharedTable::Inline(range) => {
                bytes[range.clone()].as_ptr().addr() as u64
            }
            startup_effect_params::SharedTable::Empty => 0,
        };
        tables.object[0xCF8 / 8] |= u64::from(layout.side_flag) << 40;
        tables.params = startup_effect_params::publish(
            name,
            &bytes[layout.primary.clone()],
            &tables.pass_block,
            u16::try_from(e.passes.len())?,
            layout.side_flag,
            // Stock lays +C78 right behind the list region; the layout builder reads its
            // first dword when the last pass has no fifth list.
            tables.pairs.first().map_or(0, |&pair| pair as u32),
        );
        if let Some(params) = &tables.params {
            tables.object[0] = params.address() as u64;
        }
        tables.check(required)?;
        tables.check_slots(slots)?;
        tables.check_water_readers(name)?;
        Ok(tables)
    }

    fn address(&self) -> usize {
        self.object.as_ptr().addr()
    }

    /// Replace every non-null `+C60` compute entry by a distinct zeroed stage
    /// shell. The retail compute-stage setup (`0354A9E5..AAF1` and its siblings)
    /// dereferences `[stage+0xD0]` of both the context's current stage and the
    /// selected one; a Rust `Stage` has no such layout. A null `+0xD0` makes the
    /// stock compare take its "differs" arm (all stage groups dirty), the
    /// conservative answer for a native stage. Consumers resolve the compute
    /// pass through the row, never through this pointer.
    fn stub_compute_stages(&mut self) {
        let live = self.stages[COMPUTE].iter().filter(|&&p| p != 0).count();
        self.stubs = vec![[0u64; STAGE_STUB_QWORDS]; live].into_boxed_slice();
        let mut next = self.stubs.iter();
        for slot in self.stages[COMPUTE].iter_mut().filter(|p| **p != 0) {
            *slot = next
                .next()
                .expect("one shell per live stage")
                .as_ptr()
                .addr();
        }
    }

    fn find(&self, selector: usize, variation: usize) -> Option<&PassReadiness> {
        let e = self
            .ready
            .effects()
            .iter()
            .find(|e| e.ordinal == self.effect)?;
        e.pass(selector, variation)
    }

    /// Exactly the listed variations must exist and carry a graphics pass handle.
    fn check_slots(&self, slots: Slots<'_>) -> Result<()> {
        for &(hash, variations) in slots {
            let i = self
                .hashes
                .iter()
                .position(|&x| x == hash)
                .context("required technique absent")?;
            ensure!(i < 255, "required technique selector unavailable");
            let start = ((self.words[i] >> 15) & 0x1ff) as usize;
            let count = usize::from(self.words[i].to_le_bytes()[3]);
            for &v in variations {
                ensure!(
                    v < count,
                    "required variation {v} unavailable in {hash:08x}"
                );
                ensure!(
                    self.pairs.get(start + v).is_some_and(|&p| p != 0),
                    "configuration recipe requires a graphics pass: {hash:08x} variation {v} is not graphics"
                );
            }
        }
        Ok(())
    }

    /// Retail water producers index the selected technique's pass range without
    /// checking its selector for the 0xff miss sentinel or checking its extent.
    /// Validate the publication once, before either registry can cache it. This
    /// is CPU table compatibility, not admission to a draw or compute recorder.
    fn check_water_readers(&self, name: &str) -> Result<()> {
        let requirements: &[(u32, usize)] = match name {
            // 02530357: v44 and 0299A890/A8F7: v27/v39 read +C78. The ring
            // also reads v14 byte 5 through +C70/+C60, not the graphics table.
            "ShallowWaterSim" => &[(0xf26c_5b5a, 44)],
            // 0299A7A8/A7EA/A82D select orthographic v12–14. The 0650E7C2
            // tail uses the additional selectors published by 0299E220.
            // Stock permits null pairs here; keep those branches.
            "water_micro_geom_renderer" => &[
                (0x5062_19c8, 14),
                (0x9040_88bf, 6),
                (0x7963_8fa3, 1),
                (0x8e70_1513, 1),
                (0x3bb8_78aa, 1),
                (0xd843_a61f, 0),
            ],
            // 0650EEE3..0650F1E6 read v20 and v22–28.
            "water_shading" => &[(0x529d_5a88, 28)],
            // 0650F304..0650F4E0 consume v0/v1 of the two 03949E30 selectors.
            "water_underwater_mask_mesh_helper" => &[(0xd91b_5227, 1), (0x83d3_667f, 1)],
            // 041DA048 indexes the first pass of the 041D9E43 selection.
            "water_shading_surface_detail" => &[(0x8602_3e32, 0)],
            "water_micro_geom" => {
                // 041DA087..A093 dereferences this projection with no null check.
                ensure!(
                    self.params.is_some(),
                    "{name}: CPU parameter layout required by 041DA087"
                );
                return Ok(());
            }
            _ => return Ok(()),
        };
        for &(hash, last) in requirements {
            let selector = self
                .hashes
                .iter()
                .position(|&value| value == hash)
                .with_context(|| format!("{name}: missing water technique {hash:08x}"))?;
            ensure!(
                selector < 0xff && self.find(selector, last).is_some(),
                "{name}: water technique {hash:08x} cannot index variation {last}"
            );
            if name == "ShallowWaterSim" {
                self.check_slots(&[(hash, &[27, 39, 44])])
                    .context("ShallowWaterSim render-config publications")?;
                let pass = self
                    .find(selector, 14)
                    .context("water readback row missing")?;
                ensure!(
                    matches!(pass.stages, PassStages::Compute(_)),
                    "ShallowWaterSim: water readback variation 14 must select compute"
                );
            }
        }
        Ok(())
    }

    fn check(&self, required: &[(u32, usize)]) -> Result<()> {
        for &(hash, count) in required {
            let i = self
                .hashes
                .iter()
                .position(|&x| x == hash)
                .context("required technique absent")?;
            ensure!(
                i < 255 && (1..=usize::from(self.words[i].to_le_bytes()[3])).contains(&count),
                "required variations unavailable"
            );
            let start = ((self.words[i] >> 15) & 0x1ff) as usize;
            ensure!(
                self.pairs[start..start + count].iter().all(|&p| p != 0),
                "configuration recipe requires a graphics pass"
            );
        }
        Ok(())
    }
}

#[derive(Eq, PartialEq, Hash, Debug)]
struct ConfigKey {
    image: usize,
    stages: GraphicsStages,
    color: u16,
    depth: Option<u16>,
    raster: u8,
    state_21: u8,
    state_22: u8,
    attachments: [u8; 9],
}

impl ConfigKey {
    fn new(image: usize, stages: GraphicsStages, input: &[u8; 32]) -> Option<Self> {
        // 0252EB20 can incorporate vertex input identity/remaps when a PS is
        // present. That branch has not been lowered; do not intern by address.
        if input[8..16] != [0; 8] {
            return None;
        }
        Some(Self {
            image,
            stages,
            color: u16::from_le_bytes([input[16], input[17]]),
            depth: (input[31] != 0).then(|| u16::from_le_bytes([input[18], input[19]])),
            raster: input[20],
            state_21: input[21] & 0x7f,
            state_22: input[22],
            attachments: input[23..32].try_into().expect("fixed attachment extent"),
        })
    }
}

/// Allocation shape matches the stock record's data span. +0 is intentionally
/// not a guest vtable; +0x28 is a *native* structural-key fingerprint.
#[repr(C, align(16))]
struct NativeConfiguration {
    discriminator: u64,
    payload: [u8; 32],
    fingerprint: u64,
}

#[derive(Default)]
struct Registry {
    effects: BTreeMap<(usize, &'static str), Tables>,
    passes: HashMap<(usize, usize), GraphicsStages>,
    configurations: HashMap<ConfigKey, Box<NativeConfiguration>>,
    config_addresses: HashMap<(usize, usize), [u8; 32]>,
    /// AL2: last effect publication handed out (`Tables::publication`).
    publications: u64,
    /// AL2: mounted catalogues the published effects were built from, in first-publication
    /// order: (a readiness over that catalogue, mount generation). The readiness `Arc` keeps the
    /// catalogue alive, so its identity is never reused while this owner remembers it.
    mounts: Vec<(Arc<EffectReadiness>, u64)>,
}

impl Registry {
    /// Mount generation of the catalogue behind `ready` (assigned on its first publication).
    fn mount_of(&mut self, ready: &Arc<EffectReadiness>) -> u64 {
        let catalog = std::ptr::from_ref(ready.catalog());
        if let Some(&(_, generation)) = self.mounts.iter().find(|(r, _)| std::ptr::eq(r.catalog(), catalog)) {
            return generation;
        }
        let generation = self.mounts.len() as u64 + 1;
        self.mounts.push((Arc::clone(ready), generation));
        generation
    }

    fn publish(&mut self, ready: &Arc<EffectReadiness>) -> (u64, u64) {
        self.publications += 1;
        (self.publications, self.mount_of(ready))
    }

    fn insert_effect(&mut self, image: usize, name: &'static str, mut tables: Tables) -> usize {
        (tables.publication, tables.mount_generation) = self.publish(&tables.ready);
        let address = tables.address();
        for (&pass, &combo) in tables.pairs.iter().zip(&tables.graphics) {
            if let Some(combo) = combo {
                self.passes.insert((image, pass), combo);
            }
        }
        self.effects.insert((image, name), tables);
        address
    }

    fn intern(&mut self, image: usize, stages: GraphicsStages, input: [u8; 32]) -> usize {
        let Some(key) = ConfigKey::new(image, stages, &input) else {
            return 1;
        };
        let record = self.configurations.entry(key).or_insert_with_key(|key| {
            let mut h = DefaultHasher::new();
            key.hash(&mut h);
            let mut payload = input;
            payload[21] |= 0x80;
            Box::new(NativeConfiguration {
                discriminator: 0,
                payload,
                fingerprint: h.finish(),
            })
        });
        let address = std::ptr::from_ref(record.as_ref()).addr();
        self.config_addresses
            .entry((image, address))
            .or_insert(record.payload);
        address
    }
}

// Like recipe_effects' public bridges, these are title-lifetime CPU leases.
// Construction and interning happen before publication under one owner lock.
static OWNER: std::sync::LazyLock<Mutex<Registry>> =
    std::sync::LazyLock::new(|| Mutex::new(Registry::default()));

/// `retain_effect` where `slots` lists the variations the stock reader dereferences;
/// `required` keeps its all-graphics contract for `0..count`. The composition
/// supplies `host` (mounted readiness + row-180 registry); see
/// `startup_row180_effect_hooks::retain_effect_slots`.
pub(crate) fn retain_effect_slots_with(
    host: &dyn EffectHost,
    image: usize,
    name: &'static str,
    required: &[(u32, usize)],
    slots: Slots<'_>,
) -> Result<usize> {
    retain_inner(host, image, name, required, slots, false, None)
}

/// Explicit seam for a constructor-proved original effect-load producer.
/// Lazy native retain is not that proof. The caller keeps its original profile
/// publication stable through this call; an existing effect is never refreshed.
/// No live caller is installed until that original publication event is joined.
pub(crate) fn retain_effect_slots_at_load_with(
    host: &dyn EffectHost,
    image: usize,
    name: &'static str,
    required: &[(u32, usize)],
    slots: Slots<'_>,
    profile_source: &dyn TitleMemory,
) -> Result<usize> {
    retain_inner(
        host,
        image,
        name,
        required,
        slots,
        false,
        Some(profile_source),
    )
}

/// `retain_effect_slots_with` for an effect whose compute stages the title selects
/// through `+C60` and whose setup walks the stage object (terrain). The `+C60`
/// compute entries are zeroed shells, never Rust stage addresses.
pub(crate) fn retain_effect_stubbed_with(
    host: &dyn EffectHost,
    image: usize,
    name: &'static str,
) -> Result<usize> {
    retain_inner(host, image, name, &[], &[], true, None)
}

fn retain_inner(
    host: &dyn EffectHost,
    image: usize,
    name: &'static str,
    required: &[(u32, usize)],
    slots: Slots<'_>,
    stub_compute: bool,
    profile_source: Option<&dyn TitleMemory>,
) -> Result<usize> {
    ensure!(image != 0, "missing title image");
    {
        let registry = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("pass table owner poisoned"))?;
        if let Some(tables) = registry.effects.get(&(image, name)) {
            tables.check(required)?;
            tables.check_slots(slots)?;
            ensure!(
                !stub_compute
                    || !tables.stubs.is_empty()
                    || tables.stages[COMPUTE].iter().all(|&p| p == 0),
                "effect `{name}` was retained without stubbed compute stages"
            );
            return Ok(tables.address());
        }
    }
    let mut candidate = Tables::build(host.readiness(name)?, name, required, slots)?;
    if let Some(effect) = candidate.ready.effect(name) {
        let unlowered: Vec<_> = effect
            .passes
            .iter()
            .filter_map(|pass| match pass.stages {
                PassStages::Unlowered(reason) => Some((pass.ordinal, reason)),
                _ => None,
            })
            .collect();
        if let Some(&(first, reason)) = unlowered.first() {
            // Witness: these passes carry a null +C78 entry (no native stage program).
            eprintln!(
                "SkylineVice effect tables '{name}': {} of {} passes unlowered (first pass {first}: {reason})",
                unlowered.len(),
                effect.passes.len()
            );
        }
    }
    if stub_compute {
        candidate.stub_compute_stages();
    }
    let mut registry = OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("pass table owner poisoned"))?;
    if let Some(tables) = registry.effects.get(&(image, name)) {
        tables.check(required)?;
        tables.check_slots(slots)?;
        return Ok(tables.address());
    }
    let admission = (|| -> Result<()> {
        let Some(memory) = profile_source else {
            let keys = candidate.ready.effect(name).and_then(|entry| {
                world_profile_publication::admitted(image, candidate.ready.catalog(), entry.ordinal)
            }).context(
                "original title effect-load profile publication not supplied; native retain timing is not admission proof")?;
            return candidate.attach_world_profiles(image, name, keys);
        };
        ensure!(
            memory.global(0).checked_sub(PE_BIAS) == Some(image),
            "world profile admission: effect and profile registry belong to different images"
        );
        candidate.admit_world_profiles(memory, image, name)
    })();
    if let Err(error) = admission {
        let error: Arc<str> = format!("{error:#}").into();
        candidate.world_profile_error = Some(error.clone());
        if profile_source.is_some() {
            sv_core::startup_guard_log::observe_once(
                "native-world-profile-admission",
                candidate.effect as u64,
                || {
                    format!(
                        "SkylineVice effect {name}: world profile admission unavailable: {error}; existing effect publication continues"
                    )
                },
            );
        }
    }
    host.register_effect(
        image,
        candidate.address(),
        Arc::clone(&candidate.ready),
        name,
    )?;
    Ok(registry.insert_effect(image, name, candidate))
}

/// Native consumers resolve the selected pass separately from the interned
/// identity: distinct pass rows can share a stage combination/configuration.
pub(crate) fn selected_pass(
    image: usize,
    effect: usize,
    selector: usize,
    variation: usize,
) -> Option<(Arc<EffectReadiness>, usize, usize)> {
    let owner = OWNER.lock().ok()?;
    let tables = owner
        .effects
        .iter()
        .find(|((base, _), t)| *base == image && t.address() == effect)?
        .1;
    Some((
        Arc::clone(&tables.ready),
        tables.effect,
        tables.find(selector, variation)?.ordinal,
    ))
}

/// Copy the first key published by this owner for a known record without
/// dereferencing any guest pointer. The composition may consult the row-180
/// registry first (`startup_row180_effect_hooks::configuration_inputs`).
pub(crate) fn owned_configuration_inputs(image: usize, address: usize) -> Option<[u8; 32]> {
    OWNER
        .lock()
        .ok()?
        .config_addresses
        .get(&(image, address))
        .copied()
}

/// Called only at the two original SysV interner entries. The readable key
/// pointer is part of their stock contract. Unowned keys are never changed.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_passtables_intern(
    image: usize,
    key: *const u8,
) -> usize {
    if image == 0 || key.is_null() {
        return 0;
    }
    let mut owner = OWNER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let pass = unsafe { key.cast::<usize>().read_unaligned() };
    let Some(&stages) = owner.passes.get(&(image, pass)) else {
        return 0;
    };
    let raw = unsafe { key.cast::<[u8; 32]>().read_unaligned() };
    owner.intern(image, stages, raw)
}

/// Stage-combination identity of an owned `+C78` pass handle (nonzero), or
/// `None` when `pass` is not one. See `startup_config_bind` (ELF `0197A7F0`).
pub(crate) fn native_pass_key(image: usize, pass: usize) -> Option<u64> {
    let owner = OWNER.lock().ok()?;
    let stages = owner.passes.get(&(image, pass))?;
    let mut h = DefaultHasher::new();
    stages.hash(&mut h);
    Some(h.finish().max(1))
}

/// r55-n1: registry name, mounted readiness, effect ordinal and pass ordinal of an owned `+C78`
/// pass handle (the 16-byte [`PassHandle`] whose address the registry published). `None` when
/// `pass` is not a handle this owner published for `image`. No guest dereference: the handle is
/// matched by address against the owner's own `pairs` arrays.
pub(crate) fn native_pass_identity(
    image: usize,
    pass: usize,
) -> Option<(&'static str, Arc<EffectReadiness>, usize, usize)> {
    if image == 0 || pass == 0 {
        return None;
    }
    let owner = OWNER.lock().ok()?;
    owner.passes.get(&(image, pass))?;
    for ((base, name), tables) in &owner.effects {
        if *base != image {
            continue;
        }
        if let Some(ordinal) = tables.pairs.iter().position(|&p| p == pass) {
            return Some((name, Arc::clone(&tables.ready), tables.effect, ordinal));
        }
    }
    None
}

/// r54-p7: registry name, readiness and stage identity of a published `+C60` compute entry
/// (a Rust `StageReadiness` address, or its zeroed shell for stubbed effects). Title code
/// passes these to the renderer context interface (`+0x68` set stage `002266F0`); the
/// interface's `+0x90` / `+0x168` bodies read `[stage+0xF6]`, `[stage+0x108]` and the stock
/// resource tables, which a native entry does not have. The bool is true for a zeroed stage
/// shell (`retain_effect_stubbed_with`), false for a Rust `StageReadiness` address. No guest
/// dereference.
pub(crate) fn native_compute_stage(
    image: usize,
    stage: usize,
) -> Option<(&'static str, Arc<EffectReadiness>, StageId, bool)> {
    if image == 0 || stage == 0 {
        return None;
    }
    let owner = OWNER.lock().ok()?;
    for ((base, name), tables) in &owner.effects {
        if *base != image {
            continue;
        }
        let Some(k) = tables.stages[COMPUTE].iter().position(|&p| p == stage) else {
            continue;
        };
        if k == 0 {
            continue;
        }
        let effect = tables
            .ready
            .effects()
            .iter()
            .find(|e| e.ordinal == tables.effect)?;
        let id = *effect.local_stages[COMPUTE].get(k - 1)?;
        return Some((
            name,
            Arc::clone(&tables.ready),
            id,
            !tables.stubs.is_empty(),
        ));
    }
    None
}

/// t_44dcb2dd: the typed compute program the stock inlined technique select picks on an owned
/// effect object, resolved in that object's retained readiness (no guest dereference, no stage
/// bytes). Stock arithmetic (`08542770`, `0299CE70`): pass ordinal = `(C68[technique] >> 15 &
/// 0x1FF) + variation` = `technique.passes.start + variation` (the builder checks that every
/// `+C68` word encodes exactly that range). Returns (registered name, readiness, pass ordinal,
/// compute stage). Errors name an unowned effect, a technique or pass outside the effect, and a
/// pass that is graphics or unlowered.
pub(crate) fn owned_compute_program(
    image: usize,
    effect: usize,
    technique: usize,
    variation: usize,
) -> Result<(&'static str, Arc<EffectReadiness>, usize, StageId)> {
    let (name, ready, ordinal) = {
        let owner = OWNER
            .lock()
            .map_err(|_| anyhow::anyhow!("pass table owner poisoned"))?;
        let ((_, name), tables) = owner
            .effects
            .iter()
            .find(|((base, _), t)| *base == image && t.address() == effect)
            .with_context(|| format!("effect object {effect:#x} is not an owned native effect"))?;
        (*name, Arc::clone(&tables.ready), tables.effect)
    };
    let e = ready
        .effects()
        .iter()
        .find(|e| e.ordinal == ordinal)
        .with_context(|| format!("{name}: effect left its readiness"))?;
    let t = e
        .techniques
        .get(technique)
        .with_context(|| format!("{name}: technique {technique} outside its {} techniques", e.techniques.len()))?;
    let pass = t.passes.start + variation;
    if variation >= t.passes.len() {
        // Stock indexes the row without a bound; a row past the technique belongs to the next one.
        sv_core::startup_guard_log::observe_once(
            "compute program past its technique",
            (technique as u64) << 32 | variation as u64,
            || format!("{name}: technique {technique} variation {variation} reads pass {pass} past its range {:?} (stock arithmetic kept)", t.passes),
        );
    }
    let row = e
        .passes
        .get(pass)
        .with_context(|| format!("{name}: pass {pass} outside its {} passes", e.passes.len()))?;
    let stage = match row.stages {
        PassStages::Compute(id) => id,
        PassStages::Unlowered(reason) => anyhow::bail!("{name} pass {pass}: unlowered ({reason})"),
        PassStages::Graphics { .. } => anyhow::bail!("{name} pass {pass} is a graphics pass, not a compute program"),
    };
    Ok((name, ready, pass, stage))
}

/// Name an owned effect object was registered under (no guest dereference).
pub(crate) fn owned_effect_name(image: usize, effect: usize) -> Option<&'static str> {
    let owner = OWNER.lock().ok()?;
    owner
        .effects
        .iter()
        .find(|((base, _), t)| *base == image && t.address() == effect)
        .map(|((_, name), _)| *name)
}

/// Registered name and mounted readiness of an owned effect object (no guest
/// dereference). Callsite owners that replace a stock `08541150` walk resolve
/// techniques and stages from this, never from the guest `+C68/+C78` arrays.
pub(crate) fn owned_effect_readiness(
    image: usize,
    effect: usize,
) -> Option<(&'static str, Arc<EffectReadiness>)> {
    let owner = OWNER.lock().ok()?;
    owner
        .effects
        .iter()
        .find(|((base, _), t)| *base == image && t.address() == effect)
        .map(|((_, name), t)| (*name, Arc::clone(&t.ready)))
}

/// AL2: what this owner mounted for one effect: the retained readiness, its publication and
/// the identity of the mounted catalogue member, acquired in one owner-lock snapshot.
#[derive(Clone)]
pub(crate) struct EffectMount {
    pub image: usize,
    pub readiness: Arc<EffectReadiness>,
    /// The owner's publication of this effect (nonzero).
    pub publication: u64,
    /// Generation of the mounted catalogue (nonzero; one per distinct catalogue).
    pub mount_generation: u64,
    /// `EffectCatalog::logical_path` of the mounted FXDB member.
    pub member: String,
    /// The mount the member was read from (the member path's `platform:` device and FXDB
    /// directory, `platform:/shaders/v2/fxdb` for both the init and the full member).
    pub archive: String,
}

impl EffectMount {
    fn new(image: usize, readiness: Arc<EffectReadiness>, publication: u64, mount_generation: u64) -> Self {
        let member = readiness.catalog().logical_path.to_string();
        let archive = member.rsplit_once('/').map_or_else(|| member.clone(), |(dir, _)| dir.to_owned());
        Self { image, readiness, publication, mount_generation, member, archive }
    }

    pub(crate) fn snapshot_for(&self, image: usize) -> Option<Self> {
        (image == self.image).then(|| self.clone())
    }
}

/// Assign an independent receiver's retained effect the same publication and
/// catalogue identities as pass-table effects, without publishing pass tables.
/// The receiver lock precedes OWNER. No receiver callbacks under this lock.
pub(crate) fn publish_retained(image: usize, ready: Arc<EffectReadiness>) -> Result<EffectMount> {
    ensure!(image != 0, "missing title image");
    let (publication, generation) = OWNER.lock()
        .map_err(|_| anyhow::anyhow!("pass table owner poisoned"))?
        .publish(&ready);
    Ok(EffectMount::new(image, ready, publication, generation))
}

/// AL2: the registry readiness of effect `name` on `image` and its publication generation:
/// the same retained `Arc` that `native_pass_identity` / `native_compute_stage` serve. `None`
/// until the title retained the effect through this owner. (`native_post::live_env` takes the
/// same snapshot with the member identity through [`effect_mount`].)
#[allow(dead_code)]
pub(crate) fn effect_readiness(image: usize, name: &str) -> Option<(Arc<EffectReadiness>, u64)> {
    effect_mount(image, name).map(|mount| (mount.readiness, mount.publication))
}

/// AL2: [`effect_readiness`] with the mounted member identity (one owner-lock snapshot).
pub(crate) fn effect_mount(image: usize, name: &str) -> Option<EffectMount> {
    let owner = OWNER.lock().ok()?;
    let (_, tables) = owner.effects.iter().find(|((base, n), _)| *base == image && *n == name)?;
    Some(EffectMount::new(image, Arc::clone(&tables.ready), tables.publication, tables.mount_generation))
}

/// Acquire selector keys and effect publication together under the existing
/// owner lock. No draw-time registry refresh or second effect catalogue.
pub(crate) fn owned_world_profiles(
    image: usize,
    effect: usize,
) -> Result<Arc<AdmittedProfileKeys>> {
    let owner = OWNER
        .lock()
        .map_err(|_| anyhow::anyhow!("world profile owner poisoned"))?;
    let tables = owner
        .effects
        .iter()
        .find(|((base, _), t)| *base == image && t.address() == effect)
        .map(|(_, t)| t)
        .context("world selector: effect is not owner-published")?;
    if let Some(error) = &tables.world_profile_error {
        anyhow::bail!("world selector: profile snapshot unavailable at publication: {error}");
    }
    tables
        .world_profiles
        .clone()
        .context("world selector: no load-boundary profile snapshot")
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_passtables_is_effect(image: usize, effect: usize) -> u32 {
    u32::from(OWNER.lock().is_ok_and(|owner| {
        owner
            .effects
            .iter()
            .any(|((base, _), tables)| *base == image && tables.address() == effect)
    }))
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_passtables_is_config(image: usize, config: usize) -> u32 {
    u32::from(
        OWNER
            .lock()
            .is_ok_and(|owner| owner.config_addresses.contains_key(&(image, config))),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use std::io::{Read, Seek, SeekFrom};

    fn world_test_readiness() -> Result<Arc<EffectReadiness>> {
        // Authored decoder-only FXDB, not a title shader or a GPU witness.
        let mut bytes = b"SGD5".to_vec();
        bytes.extend([0; 16 + 6 * 4]);
        let word = |bytes: &mut Vec<u8>, value: u32| bytes.extend(value.to_le_bytes());
        word(&mut bytes, 1);
        bytes.extend(b"\x06world\0");
        bytes.extend([0; 4 + 6 * 4 + 0x50 + 4 * 4]);
        word(&mut bytes, 1); // technique count
        word(&mut bytes, 1 << 24); // one pass at ordinal zero
        word(&mut bytes, 1); // pass count
        bytes.extend([0; 24]);
        bytes.extend([0; 5 * 4]);
        word(&mut bytes, 9);
        bytes.extend(b"selected\0");
        let path = "platform:/shaders/v2/fxdb/sga_ps5_final.fxdb";
        let db = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);
        Ok(Arc::new(EffectReadiness::build(db, false)?))
    }

    #[test]
    fn independent_receiver_republishes_without_remounting() -> Result<()> {
        let ready = world_test_readiness()?;
        let image = 0x7777_0021;
        let first = publish_retained(image, ready.clone())?;
        assert!(first.snapshot_for(image + 1).is_none());
        let snapshot = first.snapshot_for(image).unwrap();
        assert!(Arc::ptr_eq(&snapshot.readiness, &ready));
        assert_eq!(snapshot.publication, first.publication);
        assert_eq!(snapshot.member, "platform:/shaders/v2/fxdb/sga_ps5_final.fxdb");
        assert_eq!(snapshot.archive, "platform:/shaders/v2/fxdb");
        let second = publish_retained(image, ready)?;
        assert!(second.publication > first.publication && first.publication != 0);
        assert_eq!(second.mount_generation, first.mount_generation);
        assert!(effect_mount(image, "world").is_none());
        Ok(())
    }

    #[test]
    fn world_profile_admission_is_frozen_at_owner_publication() -> Result<()> {
        use crate::native_geometry::title_mem::FakeMemory;
        use crate::native_geometry::world_select::{ProfileId, TechniqueProfiles};
        let ready = world_test_readiness()?;
        let mut tables = Tables::new(Arc::clone(&ready), "world", &[])?;
        let mut memory = FakeMemory::default();
        let count = memory.global(0x0E3F_2080);
        let rows = memory.global(0x0E3F_2090);
        let before = tables.object.clone();
        memory.put_u32(count, 2)?;
        memory.put_u32(rows + 4 * 8, name_hash(b"selected"))?;
        memory.put_u32(rows + 4 * 16, name_hash(b"selected"))?;
        memory.put_u32(rows + 80 + 4 * 17, name_hash(b"selected"))?;
        memory.put_u32(rows + 80 + 4 * 19, name_hash(b"selected"))?;
        let image = memory.global(0) - PE_BIAS;
        tables.admit_world_profiles(&memory, image, "world")?;
        let byte = |tables: &Tables, at: usize| tables.object[at / 8].to_le_bytes()[at % 8];
        assert_eq!(tables.object[0], before[0]);
        assert_eq!(&tables.object[0xC38 / 8..], &before[0xC38 / 8..]);
        for i in 0..3100 {
            let hit = matches!(i, 8 | 16 | 37 | 39);
            assert_eq!(byte(&tables, 8 + i), if hit { 0 } else { 0xff }, "selector {i}");
        }
        for col in 0..20 {
            let expected = u8::from(matches!(col, 8 | 16 | 17 | 19));
            assert_eq!(byte(&tables, 0xC24 + col), expected, "presence {col}");
        }
        let published = tables.object.clone();
        let admitted = tables
            .world_profiles
            .clone()
            .context("missing admitted snapshot")?;
        let effect = admitted.effect();
        ensure!(effect.image() == image && effect.address() == tables.address());
        ensure!(Arc::ptr_eq(effect.readiness(), &ready));
        ensure!(
            admitted
                .select(effect, TechniqueProfiles::current_only(ProfileId(0)), 8)?
                .context("no selected technique")?
                .selector()
                == 0
        );
        // Late append and even modification of the live source cannot refresh
        // this already loaded effect. Only its admitted prefix remains usable.
        memory.put_u32(count, 3)?;
        memory.put_u32(rows + 4 * 8, 0x1234_5678)?;
        memory.put_u32(rows + 160 + 4 * 8, name_hash(b"selected"))?;
        ensure!(
            admitted
                .select(effect, TechniqueProfiles::current_only(ProfileId(0)), 8)?
                .is_some()
        );
        ensure!(
            admitted
                .select(effect, TechniqueProfiles::current_only(ProfileId(2)), 8)?
                .is_none()
        );
        ensure!(
            tables
                .admit_world_profiles(&memory, image, "world")
                .is_err()
        );
        // Existing registry remains the catalogue; moving Tables does not move
        // its boxed effect object or detach the captured readiness identity.
        let address = tables.address();
        let mut registry = Registry::default();
        ensure!(registry.insert_effect(image, "world", tables) == address);
        assert_eq!(registry.effects[&(image, "world")].object, published);
        let stored = registry.effects[&(image, "world")]
            .world_profiles
            .as_ref()
            .unwrap();
        ensure!(Arc::ptr_eq(stored, &admitted));
        Ok(())
    }

    #[test]
    fn profile_capture_failure_does_not_block_existing_effect_publication_or_retry() -> Result<()> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Host {
            ready: Arc<EffectReadiness>,
            registrations: AtomicUsize,
        }
        impl EffectHost for Host {
            fn readiness(&self, _: &str) -> Result<Arc<EffectReadiness>> {
                Ok(self.ready.clone())
            }
            fn full_readiness(&self, _: &str) -> Result<Arc<EffectReadiness>> {
                Ok(self.ready.clone())
            }
            fn register_effect(
                &self,
                _: usize,
                _: usize,
                _: Arc<EffectReadiness>,
                _: &'static str,
            ) -> Result<()> {
                self.registrations.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }
        let host = Host {
            ready: world_test_readiness()?,
            registrations: AtomicUsize::new(0),
        };
        // Unique synthetic namespace cannot equal the attached title image.
        let namespace = Box::new(0u64);
        let image = std::ptr::from_ref(namespace.as_ref()).addr();
        let address = retain_effect_slots_with(&host, image, "world", &[], &[])?;
        ensure!(host.registrations.load(Ordering::SeqCst) == 1);
        let error = owned_world_profiles(image, address)
            .err()
            .context("missing frozen failure")?;
        ensure!(
            error
                .to_string()
                .contains("snapshot unavailable at publication")
        );
        ensure!(retain_effect_slots_with(&host, image, "world", &[], &[])? == address);
        ensure!(host.registrations.load(Ordering::SeqCst) == 1);
        // Test-only cleanup, using the same owner lock. Production title-lifetime
        // effects are never withdrawn by a selector or a failed admission.
        OWNER.lock().unwrap().effects.remove(&(image, "world"));
        Ok(())
    }

    #[test]
    fn binder_does_not_read_adjacent_native_handle_layout() -> Result<()> {
        use crate::startup_reader_draws::{DrawCall, PipelineRequest};
        use crate::startup_sv_pixel_binding::binder::plan_request;
        use ash::vk;

        let mut handles: [PassHandle; 6] =
            std::array::from_fn(|ordinal| PassHandle { ordinal, linked: 1 });
        assert_eq!(std::mem::size_of::<PassHandle>(), 0x10);
        // Make offset +0x50 of the first handle a valid stock layout in-bounds
        // of the fixture. A stock fallthrough would accept it as table 1 at dword 0.
        handles[5].ordinal = usize::from_le_bytes([0xFF, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0]);
        handles[5].linked = usize::from_le_bytes([0xFF, 0, 0xFF, 0, 0, 0, 0, 0]);
        let pass = std::ptr::from_ref(&handles).expose_provenance();
        let image = pass;
        let request = PipelineRequest {
            image,
            ctx: 0,
            pass,
            recipe: 0,
            primitive: 0,
            call: DrawCall::Auto {
                vertex_count: 3,
                first_vertex: 0,
                instances: 1,
            },
            index_type: None,
            color_formats: &[],
            depth_format: vk::Format::UNDEFINED,
            extent: vk::Extent2D {
                width: 1,
                height: 1,
            },
            slots: &[],
        };
        // SAFETY: the fixture provides the entire stock layout read by plan_request.
        unsafe { plan_request(&request, &[]) }?;
        // Model a recognized native identity with no mounted FXDB link. The
        // registry lookup must suppress the stock read even on this error path.
        OWNER
            .lock()
            .unwrap()
            .passes
            .insert((image, pass), GraphicsStages([None; COMPUTE]));
        let recognized = crate::startup_config_bind::pass_is_native(image, pass);
        // SAFETY: the identity and adjacent layout remain live for the call.
        let routed = unsafe { plan_request(&request, &[]) };
        OWNER.lock().unwrap().passes.remove(&(image, pass));
        assert!(recognized, "fixture did not register a native pass");
        match routed {
            Err(error) => assert!(error.to_string().contains("native pass"), "{error:#}"),
            Ok(_) => panic!("binder accepted layout bytes belonging to an adjacent native handle"),
        }
        Ok(())
    }

    #[test]
    fn passtables_mounted_sr_denoising_and_color_picker() -> Result<()> {
        let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
            return Ok(());
        };
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);
        let sr = "sr_denoising";
        let ready = Arc::new(EffectReadiness::build_for_effect(
            Arc::clone(&db),
            false,
            sr,
        )?);
        let tables = Tables::new(Arc::clone(&ready), sr, &[(0xc849_fe51, 8)])?;
        let e = db.effect(sr).unwrap();
        assert_eq!(
            tables.object[0xc98 / 8] as usize,
            db.bytes()[e.parameters.clone()].as_ptr().addr()
        );
        assert_eq!((tables.words[1] >> 15) & 0x1ff, 27);
        assert_eq!(tables.hashes[1], 0xc849_fe51);
        assert_eq!(
            tables.object[0xc60 / 8] as usize,
            tables.stages[5].as_ptr().addr()
        );
        assert_eq!(
            tables.object[0xc68 / 8] as usize,
            tables.words.as_ptr().addr()
        );
        assert_eq!(
            tables.object[0xc70 / 8] as usize,
            tables.pass_block.as_ptr().addr()
        );
        assert_eq!(
            tables.object[0xc78 / 8] as usize,
            tables.pairs.as_ptr().addr()
        );
        assert_eq!(tables.object[0xcf8 / 8] & 0xffffffff, 2 | (35 << 16));
        assert!(Tables::new(ready, sr, &[(0xc849_fe51, 9)]).is_err());
        let mut addresses = Vec::new();
        for i in 0..8 {
            let pass = tables.find(1, i).unwrap();
            assert_eq!(pass.ordinal, 27 + i);
            assert_eq!(
                tables.pairs[pass.ordinal],
                std::ptr::from_ref(&tables.handles[pass.ordinal]).addr()
            );
            assert_eq!(tables.handles[pass.ordinal].linked, 1);
            assert_eq!(tables.rows[pass.ordinal], db.bytes()[pass.record.clone()]);
            addresses.push(tables.pairs[pass.ordinal]);
        }
        let image = 0x140000000;
        let effect = OWNER.lock().unwrap().insert_effect(image, sr, tables);
        assert_eq!(selected_pass(image, effect, 1, 7).unwrap().2, 34);
        assert!(selected_pass(image, effect, 1, 8).is_none());
        assert_eq!(skylinevice_row180_passtables_is_effect(image, effect), 1);
        assert_eq!(
            skylinevice_row180_passtables_is_effect(image, effect + 8),
            0
        );
        for pass in addresses {
            let mut input = [0; 32];
            input[..8].copy_from_slice(&pass.to_le_bytes());
            input[22] = 4;
            input[31] = 0x37;
            let result = unsafe { skylinevice_row180_passtables_intern(image, input.as_ptr()) };
            assert!(result > 1);
            assert_eq!(result, unsafe {
                skylinevice_row180_passtables_intern(image, input.as_ptr())
            });
            assert_eq!(skylinevice_row180_passtables_is_config(image, result), 1);
            assert_eq!(owned_configuration_inputs(image, result).unwrap()[22], 4);
            assert_eq!(
                skylinevice_row180_passtables_is_config(image + 1, result),
                0
            );
            assert_eq!(
                unsafe { skylinevice_row180_passtables_intern(image + 1, input.as_ptr()) },
                0
            );
            input[8] = 1;
            assert_eq!(
                unsafe { skylinevice_row180_passtables_intern(image, input.as_ptr()) },
                1
            );
        }
        let name = "ColorPicker";
        let ready = Arc::new(EffectReadiness::build_for_effect(db, false, name)?);
        let tables = Tables::new(Arc::clone(&ready), name, &[])?;
        let selector = tables
            .hashes
            .iter()
            .position(|&h| h == 0x9e33_354b)
            .unwrap();
        for i in 0..2 {
            let pass = tables.find(selector, i).unwrap();
            let row = &tables.rows[pass.ordinal];
            let PassStages::Compute(id) = pass.stages else {
                panic!("expected a compute pass")
            };
            assert_eq!(tables.pairs[pass.ordinal], 0);
            assert_eq!(
                tables.stages[5][row[5] as usize],
                std::ptr::from_ref(ready.stage(id).unwrap()).addr()
            );
        }
        Ok(())
    }

    #[test]
    fn passtables_mounted_weathering_aux_slots_are_graphics_only_where_stock_reads() -> Result<()> {
        let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
            return Ok(());
        };
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);
        let name = "weathering";
        let ready = Arc::new(EffectReadiness::build_for_effect(db, false, name)?);
        // The old all-graphics 0..3 contract refuses: variation 0 of 4E39B2C1 is compute.
        let err = Tables::new(Arc::clone(&ready), name, &[(0x4e39_b2c1, 3)])
            .err()
            .expect("variation 0 is compute")
            .to_string();
        assert!(err.contains("requires a graphics pass"), "{err}");
        let bank: Vec<usize> = (0..128).collect();
        let slots: Slots<'_> = &[(0xdd28_cdc9, &bank), (0x4e39_b2c1, &[1, 2])];
        let tables = Tables::build(Arc::clone(&ready), name, &[], slots)?;
        let aux = tables
            .hashes
            .iter()
            .position(|&h| h == 0x4e39_b2c1)
            .unwrap();
        let first = ((tables.words[aux] >> 15) & 0x1ff) as usize;
        assert_eq!(
            tables.pairs[first], 0,
            "variation 0 stays a null +C78 entry"
        );
        assert!(tables.pairs[first + 1] != 0 && tables.pairs[first + 2] != 0);
        let kinds: Vec<bool> = (0..6).map(|v| tables.pairs[first + v] != 0).collect();
        assert_eq!(kinds, [false, true, true, false, false, false]);
        // Exactly the listed variations are checked.
        for bad in [&[0usize][..], &[3], &[6]] {
            assert!(
                Tables::build(Arc::clone(&ready), name, &[], &[(0x4e39_b2c1, bad)]).is_err(),
                "{bad:?}"
            );
        }
        assert!(
            Tables::build(
                ready,
                name,
                &[],
                &[(0x4e39_b2c1, &[1, 2]), (0xdead_beef, &[0])]
            )
            .is_err()
        );
        Ok(())
    }

    /// Replays the stock reader at ELF `02F31FAD..02F32025` (the ColorPicker
    /// declaration, `sub_2F31F10`) over the published object bytes only:
    /// technique count `+CF8`, hash array `+C80`, word table `+C68`, pass rows
    /// `+C70` (24 bytes, stage ordinal at byte 5) and compute stage list `+C60`.
    /// Returns the two values stock stores to `0BED1A08` and `0BED1A10`.
    fn stock_color_picker_reader(object: &[u64; 0x1000 / 8]) -> Option<(usize, usize)> {
        const SELECTOR: u32 = 0x9e33_354b;
        let count = (object[0xcf8 / 8] & 0xffff) as usize;
        if count == 0 {
            return None;
        }
        // SAFETY: every pointer was published by `Tables::build` from boxes
        // that the same `Tables` keeps alive for the duration of the test.
        unsafe {
            let hashes = object[0xc80 / 8] as *const u32;
            let technique = (0..count).find(|&i| hashes.add(i).read() == SELECTOR)?;
            if technique == 0xff {
                return None;
            }
            let words = object[0xc68 / 8] as *const u32;
            let rows = object[0xc70 / 8] as *const u8;
            let stages = object[0xc60 / 8] as *const usize;
            let first = ((words.add(technique).read() >> 15) & 0x1ff) as usize;
            let stage = |pass: usize| {
                stages
                    .add(usize::from(rows.add(pass * 24 + 5).read()))
                    .read()
            };
            Some((stage(first), stage(first + 1)))
        }
    }

    /// What the title-visible fields of a registry-served effect must satisfy for
    /// the stock readers at `+C60/+C68/+C70/+C80/+CF8` to run unmodified. This is
    /// the shape contract; whether the stage values may be dereferenced as console
    /// stage objects is a separate question (they may not: see the handoff).
    fn assert_stock_reader_shape(tables: &Tables, name: &str) {
        let object = &tables.object;
        assert_eq!(
            crate::sched::effect_name::read_name(tables.address()),
            name,
            "{name}: +D08 effect name"
        );
        assert_eq!(
            object[0xd08 / 8] as usize,
            crate::sched::effect_name::name_pointer(name),
            "{name}: +D08 shared string"
        );
        let count = (object[0xcf8 / 8] & 0xffff) as usize;
        let passes = ((object[0xcf8 / 8] >> 16) & 0xffff) as usize;
        assert_eq!(count, tables.hashes.len(), "{name}: +CF8 technique count");
        assert_eq!(passes, tables.rows.len(), "{name}: +CF8 pass count");
        assert_eq!(
            object[0xc80 / 8] as usize,
            tables.hashes.as_ptr().addr(),
            "{name}: +C80"
        );
        assert_eq!(
            object[0xc68 / 8] as usize,
            tables.words.as_ptr().addr(),
            "{name}: +C68"
        );
        assert_eq!(
            object[0xc70 / 8] as usize,
            tables.pass_block.as_ptr().addr(),
            "{name}: +C70"
        );
        assert_eq!(
            object[0xc60 / 8] as usize,
            tables.stages[5].as_ptr().addr(),
            "{name}: +C60"
        );
        assert_eq!(
            tables.stages[5][0], 0,
            "{name}: ordinal zero is the null selector"
        );
        let e = tables.ready.effect(name).expect("effect");
        for pass in &e.passes {
            // The row bytes the reader indexes with agree with the typed pass.
            let row = &tables.rows[pass.ordinal];
            if let PassStages::Compute(id) = pass.stages {
                let want = tables
                    .ready
                    .stage(id)
                    .filter(|stage| stage.program.is_some())
                    .map_or(0, |stage| std::ptr::from_ref(stage).addr());
                assert_eq!(
                    tables.stages[5][usize::from(row[5])],
                    want,
                    "{name}: pass {} compute stage",
                    pass.ordinal
                );
                assert_eq!(
                    tables.pairs[pass.ordinal], 0,
                    "{name}: compute pass has no pair"
                );
            } else {
                assert_ne!(
                    tables.pairs[pass.ordinal], 0,
                    "{name}: graphics pass handle"
                );
            }
        }
    }

    /// Every field the stock ColorPicker declaration reads is populated on the owned
    /// object, so the original reader would run to completion. Registry-served
    /// effects share this builder: check a spread of them, not one arm.
    #[test]
    fn passtables_owned_object_satisfies_stock_reader_for_served_effects() -> Result<()> {
        let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
            return Ok(());
        };
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);
        for name in [
            "ColorPicker",
            "sr_denoising",
            "weathering",
            "cascadeshadows_rendering",
        ] {
            let ready = Arc::new(EffectReadiness::build_for_effect(
                Arc::clone(&db),
                false,
                name,
            )?);
            let tables = Tables::new(Arc::clone(&ready), name, &[])?;
            assert_stock_reader_shape(&tables, name);
            if name != "ColorPicker" {
                continue;
            }
            let selected = tables
                .hashes
                .iter()
                .position(|&h| h == 0x9e33_354b)
                .unwrap();
            let (first, second) = stock_color_picker_reader(&tables.object)
                .expect("stock reader completes over the owned object");
            for (variation, got) in [first, second].into_iter().enumerate() {
                let pass = tables.find(selected, variation).unwrap();
                let PassStages::Compute(id) = pass.stages else {
                    panic!("ColorPicker selected passes are compute")
                };
                assert_ne!(got, 0, "variation {variation}: stage slot is never null");
                assert_eq!(got, std::ptr::from_ref(ready.stage(id).unwrap()).addr());
            }
            // The two selected passes are the first two of the technique, so the
            // reader's `start`/`start + 1` indexing matches `find(selected, 0/1)`.
            assert_eq!(first == second, false, "two distinct compute stages");
        }
        Ok(())
    }

    /// r228 (dump-gated, `SKYLINEVICE_UI_FIXTURE_FXDB`): the registry serves `im`
    /// from the init FXDB before the full mount. Its object has the same layout as a
    /// full-catalog effect (including the `+D08` name), built from the init readiness.
    #[test]
    fn passtables_init_fxdb_im_object() -> Result<()> {
        use crate::startup_effect_db::decode_mode_zero;
        let file = sv_core::dump::ui_fixture_fxdb_path();
        let Ok(bytes) = std::fs::read(file) else { return Ok(()) };
        let member = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let db = Arc::new(decode_mode_zero(
            MountedMember {
                expected_path: member,
                opened_path: member,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?);
        let ready = Arc::new(EffectReadiness::build_for_effect(
            Arc::clone(&db),
            false,
            "im",
        )?);
        let tables = Tables::new(Arc::clone(&ready), "im", &[])?;
        assert_stock_reader_shape(&tables, "im");
        let e = db.effect("im").unwrap();
        assert_eq!(
            tables.object[0xc98 / 8] as usize,
            db.bytes()[e.parameters.clone()].as_ptr().addr()
        );
        assert!(Arc::ptr_eq(&tables.ready, &ready));
        Ok(())
    }

    #[test]
    fn passtables_cache_key_and_record() {
        let mut registry = Registry::default();
        let p = |n| std::num::NonZeroU64::new(n).map(StageIdentity::Packaged);
        let stage = GraphicsStages([p(6), p(7), None, None, None]);
        let mut raw = [0u8; 32];
        raw[0] = 0x12;
        let first = registry.intern(1, stage, raw);
        assert_eq!(size_of::<NativeConfiguration>(), 0x30);
        assert_eq!(first & 15, 0);
        let record = registry.configurations.values().next().unwrap();
        assert_eq!(record.payload[0], 0x12);
        assert_eq!(record.payload[21], 0x80);
        raw[0] = 0x13; // Another pass row that references the same stage pair.
        raw[18] = 0x33; // Disabled depth format ignores the supplied depth ID.
        raw[21] = 0x80; // Already-seen marker not part of the key.
        assert_eq!(registry.intern(1, stage, raw), first);
        assert_ne!(registry.intern(2, stage, raw), first);
        for offset in [16, 17, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31] {
            raw[offset] ^= 0x1;
            assert_ne!(registry.intern(1, stage, raw), first, "key byte {offset}");
            raw[offset] ^= 0x1;
        }
        let mut enabled = raw;
        enabled[31] = 0x37;
        let with_depth = registry.intern(1, stage, enabled);
        enabled[18] ^= 0x1;
        assert_ne!(registry.intern(1, stage, enabled), with_depth);
        assert_ne!(
            registry.intern(1, GraphicsStages([p(6), p(8), None, None, None]), raw),
            first
        );
    }
}
