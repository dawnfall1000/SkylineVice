//! General native owner for the stock effect-name registry miss
//! (`RequireRetailRegisteredShaderEffect`, ELF `03948FC0`, 197 direct callers).
//!
//! # Stock contract (ELF proof in `target/handoff-effect-registry.md`)
//!
//! * `RDI` = effect name (a leading `"` quotes it up to the next `"`), `ESI` =
//!   load flag. The key is `EBX` = [`name_hash`] (byte table = ASCII lower-case,
//!   `\` -> `/`, then Jenkins one-at-a-time plus the `*9, ^>>11, *32769` mix).
//! * Hit: the set at `E3F2000` (header u32 capacity, entries at `+8`, 8 bytes
//!   `{u32 key, u32 offset}`) returns `qword_E67DAC0 + offset` (0 when the offset
//!   is 0). The 32-bit *relative* offset means a host-heap object can not be
//!   stored there, and a non-empty `E3F2000` would also wake the stock
//!   `ForEachPublishedEffect (252A570)` warm-up walks that cross into console
//!   render-configuration interning. So this owner keeps a *private* registry
//!   keyed by the same hash and never writes `E3F2000`.
//! * Miss with `RetailFxdbCompletionReady (E3F2030) == 1`: assertion + `INT 41`
//!   at `039491FE`. Miss with ready == 0 loads through `0851E320` (console
//!   shader objects); that route is left stock.
//!
//! # What this owner does
//!
//! It is entered from the byte-checked thunk at the start of the ready == 1
//! miss branch (ELF `039491DA`), after every per-callsite arm, the entry arm
//! (`startup_row180_next`) and the stock hit probe have declined. For a name in
//! the mounted FXDB it returns the CPU effect object that
//! [`retain_effect`](super::startup_row180_passtables::retain_effect) builds
//! (`+C38..+C60` stage arrays, `+C68` technique words, `+C70` pass rows,
//! `+C78` pass handles, `+C80` technique hashes, `+C98` parameter table,
//! `+CF8` counts; every console slot null) and the thunk completes the stock
//! epilogue with it in `RAX`. Names outside the mounted FXDB return 0 and the
//! original assertion / `INT 41` runs.
use super::{
    effect_bridge_result, startup_full_effects::full_effects,
    startup_row180_passtables::retain_effect,
};
use crate::startup_effect_db::name_hash;
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::sync::Mutex;

const PE_SHIFT: usize = 0x10000;
/// ELF VA the thunk is installed at (first instruction after the ready check).
pub(crate) const MISS_BRANCH: u32 = 0x0394_91DA;
/// Longest effect name read from guest memory (stock names are short).
const MAX_NAME: usize = 256;

/// ASCII lower-case and `\` -> `/`: the byte table behind the stock hash.
fn fold(byte: u8) -> u8 {
    match byte {
        b'\\' => b'/',
        b => b.to_ascii_lowercase(),
    }
}

/// Stock name extent: a leading `"` quotes the name up to the next `"`.
pub(crate) fn name_extent(raw: &[u8]) -> &[u8] {
    let (start, stop) = match raw.first() {
        Some(b'"') => (1, b'"'),
        _ => (0, 0),
    };
    let body = &raw[start..];
    let end = body
        .iter()
        .position(|&b| b == stop || b == 0)
        .unwrap_or(body.len());
    &body[..end]
}

/// Mounted-FXDB side of the owner (mockable).
pub(crate) trait Source {
    /// Canonical effect name for a registry key, `Ok(None)` when the mounted
    /// catalogs definitively do not carry it, `Err` when they are unavailable.
    fn canonical(&self, hash: u32) -> Result<Option<String>>;
    /// Publish (or fetch) the CPU effect object for a canonical name.
    fn publish(&self, image: usize, name: &'static str) -> Result<usize>;
}

struct Mounted;

impl Source for Mounted {
    fn canonical(&self, hash: u32) -> Result<Option<String>> {
        let full = full_effects()?;
        for catalog in full.effect_catalogs() {
            if let Some((_, effect)) = catalog.effect_by_hash(hash) {
                let raw = &catalog.bytes()[effect.name.clone()];
                return Ok(Some(
                    std::str::from_utf8(raw)
                        .context("non-UTF-8 FXDB effect name")?
                        .to_owned(),
                ));
            }
        }
        Ok(None)
    }

    fn publish(&self, image: usize, name: &'static str) -> Result<usize> {
        retain_effect(image, name, &[])
    }
}

#[derive(Clone, Copy)]
enum Verdict {
    Owned(usize),
    Unknown,
}

#[derive(Default)]
struct State {
    image: usize,
    by_hash: HashMap<u32, Verdict>,
    names: HashMap<String, &'static str>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Core admission. `raw` are the guest bytes of the name (NUL-terminated, at
/// most `MAX_NAME`). Returns the CPU effect object or 0 (stock continues).
pub(crate) fn serve(
    source: &dyn Source,
    image: usize,
    raw: &[u8],
    flags: usize,
    hash: u32,
    ret: usize,
) -> Result<usize> {
    let name = name_extent(raw);
    if image == 0 || name.is_empty() || !name.is_ascii() || hash == 0 || name_hash(name) != hash {
        return Ok(0);
    }
    let mut guard = STATE.lock().ok().context("effect registry lock poisoned")?;
    let state = guard.get_or_insert_with(State::default);
    if state.image == 0 {
        state.image = image;
    }
    anyhow::ensure!(state.image == image, "effect registry image changed");
    let elf_return = ret.wrapping_sub(image + PE_SHIFT);
    match state.by_hash.get(&hash).copied() {
        Some(Verdict::Owned(object)) => return Ok(object),
        Some(Verdict::Unknown) => return Ok(0),
        None => {}
    }
    let Some(canonical) = source.canonical(hash)? else {
        state.by_hash.insert(hash, Verdict::Unknown);
        eprintln!(
            "SkylineVice effect registry: '{}' (key {hash:#010x}, caller ELF {elf_return:#x}) is not in the mounted FXDB; stock assertion stays",
            String::from_utf8_lossy(name)
        );
        return Ok(0);
    };
    // Same hash is not the same name: a collision must not alias two effects.
    if !canonical
        .bytes()
        .map(fold)
        .eq(name.iter().copied().map(fold))
    {
        state.by_hash.insert(hash, Verdict::Unknown);
        return Ok(0);
    }
    let interned: &'static str = match state.names.get(&canonical) {
        Some(&name) => name,
        None => {
            let leaked: &'static str = Box::leak(canonical.clone().into_boxed_str());
            state.names.insert(canonical.clone(), leaked);
            leaked
        }
    };
    // Construction failure keeps the original failure path and is retried.
    let object = match source.publish(image, interned) {
        Ok(object) if object != 0 => object,
        Ok(_) => return Ok(0),
        Err(error) => {
            eprintln!("SkylineVice effect registry: '{interned}' left to stock: {error:#}");
            return Ok(0);
        }
    };
    state.by_hash.insert(hash, Verdict::Owned(object));
    eprintln!(
        "SkylineVice effect registry: served '{interned}' (key {hash:#010x}, flags {:#x}, caller ELF {elf_return:#x}) -> {object:#x}",
        flags & 0xFF
    );
    Ok(object)
}

/// Serve a literal effect name for an engine caller that probes the registry inline (no
/// `RequireRetailRegisteredShaderEffect` call, so the miss thunk never sees it). Same
/// verdicts, objects and logging as the miss branch; 0 keeps the stock null.
pub(crate) fn serve_literal(image: usize, name: &str, caller_elf: usize) -> Result<usize> {
    let mut raw = name.as_bytes().to_vec();
    raw.push(0);
    serve(
        &Mounted,
        image,
        &raw,
        0,
        name_hash(name.as_bytes()),
        image + PE_SHIFT + caller_elf,
    )
}

/// # Safety
/// `name` is null or a readable guest string (the engine's own `RDI`).
unsafe fn read_name(name: *const u8) -> Vec<u8> {
    let mut raw = Vec::new();
    if name.is_null() {
        return raw;
    }
    for index in 0..MAX_NAME {
        let byte = unsafe { name.add(index).read() };
        raw.push(byte);
        if byte == 0 {
            return raw;
        }
    }
    raw.clear(); // Over-long: not an engine effect name; stock decides.
    raw
}

/// Miss-branch entry (SysV): `image` = PE base, `name` = guest `RDI`, `flags` =
/// guest `RSI`, `hash` = guest `EBX` (the stock key), `ret` = the guest return
/// word of `RequireRetailRegisteredShaderEffect` (`[RBP+8]`). Returns the CPU
/// effect object or 0 to run the original assertion.
///
/// # Safety
/// `name` must be null or a guest string.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_effect_registry_lookup(
    image: *mut u8,
    name: *const u8,
    flags: usize,
    hash: usize,
    ret: usize,
) -> usize {
    let raw = unsafe { read_name(name) };
    effect_bridge_result("effect registry miss", || {
        serve(&Mounted, image.addr(), &raw, flags, hash as u32, ret)
    })
    .unwrap_or(0)
}

/// Drop every retained verdict (tests).
#[allow(dead_code)]
pub(crate) fn clear() {
    if let Ok(mut guard) = STATE.lock() {
        *guard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use crate::startup_effect_readiness::EffectReadiness;
    use std::cell::RefCell;
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::Arc;

    /// Every literal effect name the 197 callers pass (from the ELF).
    const CALLER_NAMES: &[&str] = &[
        "AnimImgFilter",
        "BilateralGrid",
        "Bloom",
        "BlurFilters",
        "BlurredEdges",
        "ColorPicker",
        "ContourMode",
        "Coronas",
        "DistantObjects",
        "EntityCoarseVoxelization",
        "EntityMask",
        "FoamTrails",
        "FocusModeTrail",
        "FreezeFrame",
        "GpuParticleEmit",
        "GpuParticleSort",
        "GpuParticleUpdate",
        "HeatHaze",
        "InstanceCulling",
        "LocalExposure",
        "Mosaic",
        "OceanWaveSim",
        "PlaneTrails",
        "ScreenTrail",
        "TAA2",
        "TAA2U",
        "TelescopicSight",
        "TemporalAA",
        "TrailIntersect",
        "TurbulentDisplace",
        "WindNew",
        "alphaResolve",
        "ambient_map",
        "avgLuminanceCompute",
        "billboard_nobump",
        "bink_script_utils",
        "bvh_build_callbacks",
        "bvh_skinning",
        "bvh_skinning_smh",
        "cable",
        "cascadeshadows_classify",
        "cascadeshadows_processing",
        "cascadeshadows_rendering",
        "compute_graph_ops",
        "deadEyeTargets",
        "decoration",
        "decoration_blend",
        "deferred_cube",
        "deferred_lighting",
        "deferred_mirror",
        "deferred_studio_shot",
        "deferred_tiled",
        "deferred_to_gbuffer_fill",
        "deferred_volume",
        "depth_pyramid",
        "fireVolumes",
        "firevbuffer",
        "firevbuffer_emissive",
        "hair_resolve",
        "height_buffer_offset",
        "im",
        "indirect_light_probes",
        "instance_rotation_fixup",
        "lens_flares",
        "lod_lights",
        "meshlet_culling",
        "minimap",
        "minimap_hd_buildings",
        "minimap_interior",
        "ped_skin_processing",
        "ped_skinning_cs",
        "ped_standard_head_cs",
        "postfx",
        "postfx_aces",
        "postfx_footage",
        "postfx_lut",
        "postfx_splines",
        "prefilter_env_map",
        "ptx_prerender",
        "puddleDetectCS",
        "qr_code",
        "radar",
        "rope_standard",
        "rtdirectionalshadows",
        "scattering_transmittance_system",
        "shader_binning_utils",
        "shadowmask",
        "silhouettelayer",
        "sky_dome",
        "sky_scattering",
        "sky_system",
        "smh_accessory",
        "smh_modify",
        "sr_denoising",
        "standard_emissive_lightmap",
        "standard_emissive_lightmap_v2",
        "standard_rdp_base",
        "standard_vehicle_2lyr_compute",
        "standard_vehicle_glass_crack",
        "subsurfacescatter",
        "taa_utilities",
        "terrain_geometry",
        "terrain_indirection_texture",
        "terrain_virtual_texture",
        "tiled_lighting",
        "tiled_lighting_global_glints",
        "tiled_lighting_standard",
        "tiled_lighting_underwater",
        "tiled_lighting_wetness",
        "uiMap",
        "uimap",
        "vehicle_deform",
        "vfx_decal_standard_new",
        "vfx_lightningStrike",
        "vfx_proj_decal_hit_detection",
        "vfx_proj_decal_trail",
        "vfx_proj_decal_vbuffer",
        "vfx_trail",
        "vfx_triangleClip",
        "vfx_vegetation",
        "vfx_volumeNodensity",
        "visibility_buffer",
        "volume_atlas_utils",
        "water",
        "waterTex",
        "water_bucket",
        "water_clip_fx",
        "water_combined_reflections",
        "water_compressed_simulation_rendertarget",
        "water_hierarchical_transmittance_occluders",
        "water_interaction_foam",
        "water_micro_geom",
        "water_micro_geom_distance_texture",
        "water_micro_geom_renderer",
        "water_pool",
        "water_river_flow_tile_cache",
        "water_shading",
        "water_shading_surface_detail",
        "water_tessellation_surface_primitives",
        "water_underwater_mask",
        "water_underwater_mask_mesh_helper",
        "water_vehicle_related",
        "weathering",
        "weatherparticle",
    ];

    /// The registry is process-global; serialise the tests that touch it.
    static SERIAL: Mutex<()> = Mutex::new(());

    struct Mock {
        names: Vec<&'static str>,
        published: RefCell<Vec<&'static str>>,
        fail: bool,
        unavailable: bool,
    }

    impl Mock {
        fn new(names: &[&'static str]) -> Self {
            Self {
                names: names.to_vec(),
                published: RefCell::new(Vec::new()),
                fail: false,
                unavailable: false,
            }
        }
    }

    impl Source for Mock {
        fn canonical(&self, hash: u32) -> Result<Option<String>> {
            anyhow::ensure!(!self.unavailable, "no mounted FXDB");
            Ok(self
                .names
                .iter()
                .find(|n| name_hash(n.as_bytes()) == hash)
                .map(|n| (*n).to_owned()))
        }

        fn publish(&self, _image: usize, name: &'static str) -> Result<usize> {
            anyhow::ensure!(!self.fail, "tables refused");
            self.published.borrow_mut().push(name);
            Ok(0x7000_0000 + self.names.iter().position(|n| *n == name).unwrap() * 0x1000)
        }
    }

    const IMAGE: usize = 0x4000_0000;
    const RET: usize = IMAGE + PE_SHIFT + 0x0252_F38E;

    fn ask(mock: &Mock, name: &str, hash: u32) -> usize {
        let mut raw = name.as_bytes().to_vec();
        raw.push(0);
        serve(mock, IMAGE, &raw, 0, hash, RET).unwrap()
    }

    #[test]
    fn stock_hash_finalizer_matches_the_elf_asm() {
        // 03949071..03949099 per byte, 0394909B..039490B6 final mix.
        fn asm(name: &[u8]) -> u32 {
            let mut edx = 0u32;
            for &b in name {
                let t = fold(b) as u32;
                let r11 = (t.wrapping_add(edx)).wrapping_mul(1025);
                edx = (r11 >> 6) ^ r11;
            }
            let r9 = edx.wrapping_mul(9);
            let r8 = (r9 >> 11) ^ r9;
            r8.wrapping_add(r8 << 15)
        }
        for n in ["weathering", "uiMap", "uimap", "im", "SF_Solid", "a\\b"] {
            assert_eq!(asm(n.as_bytes()), name_hash(n.as_bytes()), "{n}");
        }
        assert_eq!(name_hash(b"uiMap"), name_hash(b"uimap"));
    }

    #[test]
    fn name_extent_follows_the_quoted_form() {
        assert_eq!(name_extent(b"weathering\0xx"), b"weathering");
        assert_eq!(name_extent(b"\"quoted\"tail\0"), b"quoted");
        assert_eq!(name_extent(b"\"open\0"), b"open");
        assert_eq!(name_extent(b"\0"), b"");
    }

    #[test]
    fn owned_unknown_and_refused_names() {
        let _s = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        clear();
        let mock = Mock::new(&["weathering", "uiMap", "im"]);
        let h = name_hash(b"weathering");
        let first = ask(&mock, "weathering", h);
        assert_eq!(first, 0x7000_0000);
        assert_eq!(ask(&mock, "weathering", h), first, "idempotent object");
        assert_eq!(mock.published.borrow().len(), 1, "published once");
        // Case folded key: the stock set is case-insensitive.
        let ui = ask(&mock, "uimap", name_hash(b"uimap"));
        assert_eq!(ui, 0x7000_1000);
        // Unknown name: stock INT 41 stays; hash consistency is mandatory.
        assert_eq!(
            ask(&mock, "nonexistent_fx", name_hash(b"nonexistent_fx")),
            0
        );
        assert_eq!(ask(&mock, "weathering", h ^ 1), 0, "wrong key");
        assert_eq!(ask(&mock, "weathering", 0), 0, "zero key");
        assert_eq!(ask(&mock, "", name_hash(b"")), 0, "empty name");
        assert_eq!(
            serve(&mock, 0, b"im\0", 0, name_hash(b"im"), RET).unwrap(),
            0
        );
        // Quoted form resolves to the inner name.
        assert_eq!(
            serve(&mock, IMAGE, b"\"im\"\0", 0, name_hash(b"im"), RET).unwrap(),
            0x7000_2000
        );
        // A different image never aliases objects.
        assert!(serve(&mock, IMAGE + 1, b"im\0", 0, name_hash(b"im"), RET).is_err());
        clear();
    }

    #[test]
    fn construction_failure_and_unmounted_fall_back_to_stock() {
        let _s = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        clear();
        let mut mock = Mock::new(&["weathering"]);
        let h = name_hash(b"weathering");
        mock.fail = true;
        assert_eq!(ask(&mock, "weathering", h), 0);
        mock.fail = false;
        assert_eq!(
            ask(&mock, "weathering", h),
            0x7000_0000,
            "failure was not cached"
        );
        clear();
        mock.unavailable = true;
        assert!(serve(&mock, IMAGE, b"weathering\0", 0, h, RET).is_err());
        mock.unavailable = false;
        assert_eq!(
            ask(&mock, "weathering", h),
            0x7000_0000,
            "unavailable was not cached"
        );
        clear();
    }

    #[test]
    fn bridge_rejects_bad_guest_inputs() {
        let _s = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        clear();
        unsafe {
            assert_eq!(
                skylinevice_effect_registry_lookup(IMAGE as *mut u8, std::ptr::null(), 0, 1, RET),
                0
            );
            let long = vec![b'a'; MAX_NAME + 8];
            assert!(read_name(long.as_ptr()).is_empty());
            // Not mounted in this process: the bridge answers 0 (stock).
            assert_eq!(
                skylinevice_effect_registry_lookup(
                    IMAGE as *mut u8,
                    b"weathering\0".as_ptr(),
                    0,
                    name_hash(b"weathering") as usize,
                    RET
                ),
                0
            );
        }
        clear();
    }

    /// Mounted shaders.rpf: which of the callers' literal names does the
    /// registry resolve, and does each resolved effect decode and satisfy the
    /// stock-table preconditions `retain_effect` enforces?
    #[test]
    fn registry_mounted_caller_names() -> Result<()> {
        let path = std::env::var("SKYLINEVICE_SHADERS_RPF")
            .unwrap_or_else(|_| "G:/GTAVIPS5/shaders.rpf".into());
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0E90_0DBF];
        file.read_exact(&mut bytes)?;
        let path = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let catalog = Arc::new(decode_mode_one(
            MountedMember {
                expected_path: path,
                opened_path: path,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes,
        )?);
        let mut hits = Vec::new();
        let mut misses = Vec::new();
        let mut refused = Vec::new();
        let mut seen = HashMap::new();
        for &name in CALLER_NAMES {
            let hash = name_hash(name.as_bytes());
            match catalog.effect_by_hash(hash) {
                Some((_, effect)) => {
                    let canonical = std::str::from_utf8(&catalog.bytes()[effect.name.clone()])?;
                    assert!(
                        canonical.bytes().map(fold).eq(name.bytes().map(fold)),
                        "{name} collides with {canonical}"
                    );
                    if let Some(prev) = seen.insert(hash, name) {
                        assert!(prev.eq_ignore_ascii_case(name), "{prev} / {name}");
                    }
                    let ready = match EffectReadiness::build_for_effect(
                        Arc::clone(&catalog),
                        false,
                        canonical,
                    ) {
                        Ok(ready) => ready,
                        Err(error) => {
                            // `retain_effect` fails the same way: stock assertion stays.
                            refused.push(format!("{canonical}: {error:#}"));
                            continue;
                        }
                    };
                    let row = ready.effect(canonical).context("readiness row")?;
                    for (i, t) in row.techniques.iter().enumerate() {
                        let start = ((t.word >> 15) & 0x1ff) as usize;
                        let count = (t.word >> 24) as usize;
                        assert!(
                            t.ordinal == i
                                && t.passes == (start..start + count)
                                && t.passes.end <= row.passes.len(),
                            "{canonical} technique {i}"
                        );
                    }
                    for (i, p) in row.passes.iter().enumerate() {
                        assert_eq!(p.ordinal, i, "{canonical} pass table is dense");
                    }
                    hits.push(name);
                }
                None => misses.push(name),
            }
        }
        eprintln!(
            "mounted full FXDB: {} of {} caller literals resolve",
            hits.len(),
            CALLER_NAMES.len()
        );
        eprintln!("not in the full FXDB (init FXDB or unknown): {misses:?}");
        eprintln!(
            "resolved but readiness refused ({}): {refused:#?}",
            refused.len()
        );
        assert!(hits.contains(&"weathering"));
        assert!(hits.len() > CALLER_NAMES.len() / 2);
        Ok(())
    }
}
