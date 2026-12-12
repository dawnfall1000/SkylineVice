//! CPU-owned particle FXDB publications for the mode-two startup path.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::FullEffectCatalog;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::{Effect, EffectCatalog, name_hash};
use crate::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const ELF_TO_PE: usize = 0x10000;
const LEGACY_EFFECTS: usize = 0x0e77_42c0;
const TECHNIQUE_ROWS: usize = 0x0e77_42e0;
const SEMANTIC_WORDS: usize = 0x0e77_cd20;
const COLLISION: usize = 0x09c6_0f40;
const COLLISION_BVH8: usize = 0x09c5_8adc;

// ELF 09EBD1C0, in the order used by the stock 30-row lookup.
const TECHNIQUES: [(usize, u32); 30] = [
    (0, 0x7953ec0d),
    (0, 0x087f845e),
    (0, 0xe14a2e3d),
    (0, 0x75c9f873),
    (0, 0x66a7a3ab),
    (0, 0x6eea7753),
    (0, 0xea47354a),
    (1, 0xa4f0fc78),
    (1, 0xf5be3875),
    (2, 0x40e801e5),
    (2, 0x9269391d),
    (2, 0x8e0678ea),
    (2, 0xee2f1ca6),
    (2, 0x4e77f9e6),
    (2, 0x3e3bdd51),
    (2, 0x48c364fc),
    (2, 0x0de87deb),
    (2, 0x3448cba0),
    (2, 0xb495dfde),
    (2, 0xe2184da1),
    (2, 0xb91426fb),
    (2, 0xf6f1d8d8),
    (2, 0xbafc4f4c),
    (2, 0xf270836a),
    (2, 0x5a329354),
    (2, 0x2832bda3),
    (2, 0xc9a87a78),
    (2, 0x65b5dd42),
    (3, 0xb68e2a1e),
    (3, 0x79eece5b),
];

// ELF 0299D280's present-owner branches. Missing mounted effects replay
// the original required lookup and the original absent-owner branches.
const SEMANTICS: &[(u8, u32, usize)] = &[
    (3, 0x825f87e1, 0x00),
    (0, 0x729c6be0, 0x02),
    (3, 0x6cd4da25, 0x04),
    (3, 0x3a49c013, 0x06),
    (0, 0x34aa5337, 0x0c),
    (0, 0x8b2d18c9, 0x10),
    (0, 0xf6067f3c, 0x08),
    (0, 0xccf7a241, 0x0a),
    (0, 0xac3f9779, 0x18),
    (0, 0x1e479af9, 0x1a),
    (0, 0x83d4d11b, 0x1c),
    (0, 0xfafdfa23, 0x1e),
    (0, 0xe11a4def, 0x20),
    (0, 0x80d3d0a2, 0x0e),
    (0, 0x46ab5234, 0x12),
    (0, 0x6d203bca, 0x14),
    (0, 0xc1cc6788, 0x16),
    (0, 0x5447c87f, 0x22),
    (0, 0x700958b9, 0x24),
    (0, 0x933be047, 0x26),
    (1, 0x0bb0f8a9, 0x2a),
    (1, 0x9ba50bd8, 0x2c),
    (1, 0xbf997577, 0x2e),
    (1, 0x3edf4c6a, 0x28),
    (1, 0x14d70099, 0x32),
    (1, 0x33735c5b, 0x34),
    (1, 0x76492f6a, 0x36),
    (1, 0xf4482553, 0x3a),
    (1, 0x4c182c95, 0x3c),
    (1, 0x451dc775, 0x3e),
    (1, 0xa3c7570e, 0x30),
    (1, 0x71e5a60b, 0x38),
    (1, 0x4d62f4d4, 0x40),
    (1, 0xad3fa8e5, 0x42),
    (1, 0xe3bc8a07, 0x44),
    (0, 0x729c6be0, 0x46),
    (3, 0x3a49c013, 0x4c),
    (0, 0xd60f6c6c, 0x58),
    (0, 0x577d02e4, 0x5a),
    (0, 0x1445e2c7, 0x5c),
    (0, 0xac3f9779, 0x56),
    (0, 0x83d4d11b, 0x5e),
    (0, 0xfafdfa23, 0x60),
    (0, 0x5447c87f, 0x4e),
    (0, 0x99f29f6b, 0x50),
    (0, 0xe1e1af4b, 0x52),
    (0, 0xccf7a241, 0x54),
    (1, 0xb1b42571, 0x48),
    (1, 0xa3c7570e, 0x4a),
    (1, 0x4e89f87c, 0x62),
    (1, 0xe4a40735, 0x64),
    (1, 0x4c182c95, 0x66),
    (1, 0xef75cba6, 0x68),
    (0, 0x819c6843, 0x6a),
    (0, 0x16e7cd5c, 0x6c),
    (0, 0xab972b7d, 0x6e),
    (0, 0x729c6be0, 0x70),
    (3, 0x3a49c013, 0x72),
    (0, 0x83d4d11b, 0x74),
    (0, 0xccf7a241, 0x76),
    (0, 0xac3f9779, 0x78),
    (0, 0x933be047, 0x7a),
    (1, 0x235e260a, 0x7c),
    (1, 0x451dc775, 0x7e),
    (0, 0xe1d5502e, 0x80),
    (0, 0xfafdfa23, 0x82),
    (0, 0xbf34c81d, 0x84),
    (0, 0x0d43cdcd, 0x86),
    (0, 0xd3b06c7d, 0x88),
    (0, 0x112405d2, 0x8a),
    (1, 0xb3800679, 0x8c),
    (0, 0xf6eca1a3, 0x8e),
];

struct ParticleEffects {
    image: usize,
    generation: Arc<FullEffectCatalog>,
    bvh8: bool,
    _effect_ordinals: [usize; 4],
    selectors: [u8; TECHNIQUES.len()],
    collision_selector: u8,
    attach_tree_selector: u8,
    reflection: Option<Range<usize>>,
}

static PARTICLE_EFFECTS: Mutex<Option<ParticleEffects>> = Mutex::new(None);

#[unsafe(no_mangle)]
pub static skylinevice_startup_particle_effects_native: AtomicU8 = AtomicU8::new(0);

fn lookup_technique(catalog: &EffectCatalog, effect: &Effect, hash: u32) -> Result<u8> {
    let bytes = catalog.bytes();
    let names = &bytes[effect.technique_names.clone()];
    for (ordinal, row) in bytes[effect.techniques.clone()].chunks_exact(4).enumerate() {
        let word = u32::from_le_bytes(row.try_into()?);
        let suffix = &names[(word & 0x7fff) as usize..];
        let name = suffix
            .split(|byte| *byte == 0)
            .next()
            .context("missing particle technique name")?;
        if name_hash(name) == hash {
            return Ok(u8::try_from(ordinal)?);
        }
    }
    Ok(0xff)
}

// Validate the real immutable record used by the original CPU member parser.
// Only this known class-3 record may be handed across the boundary.
fn reflection_record(catalog: &EffectCatalog, update: &Effect) -> Result<Option<Range<usize>>> {
    let Some(row) = update.semantic_declarations[0]
        .iter()
        .find(|row| row.class == 3 && (row.hash == 0x3a49c013 || row.alternate_hash == 0x3a49c013))
    else {
        return Ok(None);
    };
    let bytes = &catalog.bytes()[row.record.start..row.table_end];
    let word = |offset: usize| -> Result<usize> {
        Ok(u16::from_le_bytes(
            bytes
                .get(offset..offset + 2)
                .context("truncated reflection word")?
                .try_into()?,
        )
        .into())
    };
    let dword = |offset: usize| -> Result<usize> {
        Ok(u32::from_le_bytes(
            bytes
                .get(offset..offset + 4)
                .context("truncated reflection dword")?
                .try_into()?,
        ) as usize)
    };
    let children = word(6)?;
    let count = usize::from(bytes[4]);
    ensure!(
        bytes.get(children..children + count * 24).is_some(),
        "truncated particle member table"
    );
    for index in 0..count {
        let child = children + index * 24;
        if bytes[child + 1] == 0 {
            continue;
        }
        let tags = child + word(child + 12)?;
        for tag in (tags..).step_by(8).take(usize::from(bytes[child + 1])) {
            if dword(tag)? & !3 != 0xb83d_2f70 {
                continue;
            }
            let name = tag
                .checked_add(dword(tag + 4)?)
                .context("particle member name overflow")?;
            ensure!(
                bytes.get(name..).is_some_and(|tail| tail.contains(&0)),
                "invalid particle member name"
            );
            break;
        }
    }
    Ok(Some(row.record.start..row.table_end))
}

fn owner_for_image(
    image: *mut u8,
    owner: Option<&ParticleEffects>,
) -> Result<Option<&ParticleEffects>> {
    ensure!(!image.is_null(), "missing particle image");
    if let Some(owner) = owner {
        ensure!(owner.image == image.addr(), "particle image changed");
    }
    Ok(owner)
}

unsafe fn write_semantic(
    image: *mut u8,
    elf_slot: usize,
    generation: &FullEffectCatalog,
    class: u8,
    hash: u32,
) {
    let id = generation
        .semantics()
        .lookup(class, hash)
        .map_or(0, SemanticId::value);
    unsafe {
        image
            .add(elf_slot + ELF_TO_PE)
            .cast::<u16>()
            .write_unaligned(id)
    };
}

/// 0 replays the original required lookups. 1 rejoins at ELF 02F3DF64.
/// Only the checked cut supplies the title PE base and original R14 name.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_particle_effects(
    image: *mut u8,
    collision_name: *const u8,
) -> u32 {
    effect_bridge_result("startup particle FXDB declarations", || {
        ensure!(!image.is_null(), "missing particle image");
        let bvh8 = match collision_name.addr().checked_sub(image.addr() + ELF_TO_PE) {
            Some(COLLISION) => false,
            Some(COLLISION_BVH8) => true,
            _ => anyhow::bail!("unexpected stock particle collision name"),
        };
        let mut active = PARTICLE_EFFECTS.lock().ok().context("particle effect lock poisoned")?;
        for index in 0..4 {
            let slot = unsafe { image.add(LEGACY_EFFECTS + ELF_TO_PE + 8 * index).cast::<usize>().read_unaligned() };
            if slot != 0 {
                ensure!(active.is_none(), "legacy and native particle generations overlap");
                return Ok(0);
            }
        }
        let generation = full_effects()?;
        let names = ["GpuParticleUpdate",
            if bvh8 { "GpuParticleCollision_bvh8" } else { "GpuParticleCollision" },
            "GpuParticleEmit", "GpuParticleSort"];
        if names.iter().any(|name| !generation.contains_effect(name)) {
            ensure!(active.is_none(), "particle effect changed after publication");
            return Ok(0);
        }
        if let Some(previous) = &*active {
            ensure!(previous.image == image.addr() && previous.bvh8 == bvh8
                && Arc::ptr_eq(&previous.generation, &generation), "particle effect generation changed");
        } else {
            // CPU lookup uses the decoded catalog rather than a GPU readiness
            // gate. BVH8 contains an original shader skipped by loader policy.
            let catalog = generation.effect_catalogs()[1];
            let mut effects = Vec::with_capacity(names.len());
            for name in names {
                effects.push(catalog.effect_by_hash(name_hash(name.as_bytes())).context("particle effect not in mounted full catalog")?);
            }
            let mut selectors = [0xff; TECHNIQUES.len()];
            for ((owner, hash), selector) in TECHNIQUES.into_iter().zip(&mut selectors) {
                *selector = lookup_technique(catalog, effects[owner].1, hash)?;
            }
            let collision_selector = lookup_technique(catalog, effects[1].1, 0x608e_695e)?;
            let attach_tree_selector = lookup_technique(catalog, effects[0].1, 0x4d18_fca5)?;
            let reflection = reflection_record(catalog, effects[0].1)?;
            let effect_ordinals = std::array::from_fn(|index| effects[index].0);
            eprintln!("SkylineVice retained particle effects {effect_ordinals:?}, selectors {selectors:02x?}");
            *active = Some(ParticleEffects {
                image: image.addr(), generation, bvh8, _effect_ordinals: effect_ordinals,
                selectors, collision_selector, attach_tree_selector, reflection,
            });
        }
        let owner = active.as_ref().context("missing particle publication")?;
        for (index, selector) in owner.selectors.into_iter().enumerate() {
            unsafe { image.add(TECHNIQUE_ROWS + ELF_TO_PE + 16 * index + 8).write(selector) };
        }
        skylinevice_startup_particle_effects_native.store(1, Ordering::Release);
        Ok(1)
    }).unwrap_or(2)
}

/// Substitute the immutable mounted row for the initial legacy lookup at
/// 02C2458E. 1 replays stock, 2 guards, 0 is an actual declaration miss.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_startup_particle_reflection(image: *mut u8) -> usize {
    effect_bridge_result("startup particle reflection", || {
        let active = PARTICLE_EFFECTS
            .lock()
            .ok()
            .context("particle effect lock poisoned")?;
        let Some(owner) = owner_for_image(image, active.as_ref())? else {
            return Ok(1);
        };
        Ok(owner.reflection.as_ref().map_or(0, |row| {
            owner.generation.effect_catalogs()[1].bytes()[row.clone()]
                .as_ptr()
                .addr()
        }))
    })
    .unwrap_or(2)
}

/// 0 replays the semantic publisher. 1 resumes at ELF 02F3DF73.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_particle_semantics(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("startup particle semantic words", || {
        let active = PARTICLE_EFFECTS
            .lock()
            .ok()
            .context("particle effect lock poisoned")?;
        let Some(owner) = owner_for_image(image, active.as_ref())? else {
            return Ok(0);
        };
        for &(class, hash, offset) in SEMANTICS {
            unsafe {
                write_semantic(
                    image,
                    SEMANTIC_WORDS + offset,
                    &owner.generation,
                    class,
                    hash,
                )
            };
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// The cut at ELF 02F38A4E keeps the two preceding stock zero stores.
/// 0 replays stock, 2 guards, 0x100 | ordinal rejoins ELF 02F38A87 in AL.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_startup_particle_collision_selector(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("mode-two particle collision selector", || {
        let active = PARTICLE_EFFECTS
            .lock()
            .ok()
            .context("particle effect lock poisoned")?;
        let Some(owner) = owner_for_image(image, active.as_ref())? else {
            return Ok(0);
        };
        Ok(0x100 | u32::from(owner.collision_selector))
    })
    .unwrap_or(2)
}

/// Preserve both original preliminary calls at ELF 033E3262/3285.
/// 0 replays the legacy suffix, 1 resumes at the stock 033E32E2 epilogue.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_particle_attach_tree(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("mode-two particle attach-tree selector", || {
        let active = PARTICLE_EFFECTS
            .lock()
            .ok()
            .context("particle effect lock poisoned")?;
        let Some(owner) = owner_for_image(image, active.as_ref())? else {
            return Ok(0);
        };
        unsafe {
            image
                .add(0x0cde_5c98 + ELF_TO_PE)
                .write(owner.attach_tree_selector);
            write_semantic(image, 0x0cde_5ca0, &owner.generation, 0, 0x1948_e9aa);
        }
        Ok(1)
    })
    .unwrap_or(2)
}

/// Keep the emitter buffer allocation at ELF 0394FE8B. 0 replays the
/// original presence check and 1 enters the stock 0394FEAF epilogue.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_particle_emit_semantic(
    image: *mut u8,
) -> u32 {
    effect_bridge_result("startup particle emit semantic", || {
        let active = PARTICLE_EFFECTS
            .lock()
            .ok()
            .context("particle effect lock poisoned")?;
        let Some(owner) = owner_for_image(image, active.as_ref())? else {
            return Ok(0);
        };
        unsafe { write_semantic(image, 0x0e77_cde8, &owner.generation, 0, 0x7af8_1a3e) };
        Ok(1)
    })
    .unwrap_or(2)
}

const APPEND_CLEAR_ROW: usize = 22;
const APPEND_CLEAR_SEMANTICS: [(u32, usize); 2] = [(0xef75_cba6, 0x68), (0xe4a4_0735, 0x64)];

#[derive(Clone, Copy, Debug)]
enum AppendOutput {
    Scalar,
    Records,
}

impl AppendOutput {
    fn cells(self) -> (usize, usize) {
        match self {
            Self::Scalar => (sv_core::sym!("Row189ResourcesGlobal0E77CD10"), sv_core::sym!("Row189ResourcesGlobal0E77CD18")),
            Self::Records => (sv_core::sym!("Row189ResourcesGlobal0E77CCF0"), sv_core::sym!("Row189ResourcesGlobal0E77CCF8")),
        }
    }

    fn accepts(self, shape: sv_prim::startup_prim_rawview::ViewShape) -> bool {
        use sv_prim::startup_prim_rawview::ViewClass;
        shape.offset == 0 && match self {
            Self::Scalar => shape.range == 4 && shape.records == 1 && matches!(shape.class, ViewClass::Typed { stride: 4, .. }),
            Self::Records => shape.range == 4096 && shape.records == 512 && shape.class == ViewClass::Structured { stride: 8 },
        }
    }

    /// The caller supplies the mapped image containing the row 189 publications.
    unsafe fn acquire(self, image: *mut u8) -> Result<Arc<sv_prim::startup_prim_rawview::NativeRawView>> {
        let (root_cell, view_cell) = self.cells();
        let load = |va: usize| unsafe { image.add(ELF_TO_PE + va).cast::<usize>().read_unaligned() };
        let (root, record) = (load(root_cell), load(view_cell));
        ensure!(root != 0 && record != 0, "missing particle append {self:?} root or view");
        let view = sv_prim::startup_prim_rawview::acquire(image.addr(), record)?
            .with_context(|| format!("no live particle append {self:?} view {record:#x}"))?;
        // These grid allocations carry both STORAGE_BUFFER and STORAGE_TEXEL_BUFFER.
        // An arbitrary raw-view resolver alone cannot establish that usage contract.
        let backing = crate::startup_prim_grid_roots::resolve_root(image.addr(), root)
            .with_context(|| format!("missing particle append {self:?} grid root {root:#x}"))?;
        ensure!(
            view.image == image.addr() && view.root == root && view.view_record == record
                && view.buffer == backing.buffer && view.backing_generation == backing.generation
                && view.offset == backing.base && view.shader_offset == 0
                && view.range == backing.size && view.range == view.shape.range && self.accepts(view.shape),
            "particle append {self:?} root {root:#x} does not match view {record:#x} shape {:?} range {} generation {}",
            view.shape, view.range, view.backing_generation
        );
        Ok(view)
    }
}

/// Job 62, 06F6D282..06F6D3D8. Resolve the published GpuParticleEmit
/// technique and storage views before recording CS401 on the active primary.
///
/// # Safety
/// The installer supplies the mapped retail image with live row 189 cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_dispatch_particle_append_clear(image: *mut u8) -> u32 {
    effect_bridge_result("particle append clear", || {
        let (generation, ordinal, selector) = {
            let active = PARTICLE_EFFECTS.lock().ok().context("particle effect lock poisoned")?;
            let owner = owner_for_image(image, active.as_ref())?.context("missing particle effect publication")?;
            let (effect_index, _) = TECHNIQUES[APPEND_CLEAR_ROW];
            (Arc::clone(&owner.generation), owner._effect_ordinals[effect_index], owner.selectors[APPEND_CLEAR_ROW])
        };
        ensure!(Arc::ptr_eq(&generation, &full_effects()?), "particle append effect generation changed");
        let published = unsafe { image.add(ELF_TO_PE + TECHNIQUE_ROWS + 16 * APPEND_CLEAR_ROW + 8).read() };
        ensure!(selector != 0xff && selector == published, "particle append selector {published} differs from mounted {selector}");
        for (hash, offset) in APPEND_CLEAR_SEMANTICS {
            let semantic = generation.semantics().lookup(1, hash)
                .with_context(|| format!("missing particle append semantic {hash:#x}"))?.value();
            let word = unsafe { image.add(ELF_TO_PE + SEMANTIC_WORDS + offset).cast::<u16>().read_unaligned() };
            ensure!(word == semantic, "particle append semantic {hash:#x} expected {semantic:#x}, found {word:#x}");
        }
        let db = crate::sched::effect_services::effect_readiness("GpuParticleEmit")?;
        let emit = db.effect("GpuParticleEmit").context("missing GpuParticleEmit readiness")?;
        ensure!(emit.ordinal == ordinal, "particle append effect ordinal differs from retained publication");
        let pass = emit.pass(usize::from(selector), 0).context("missing particle append clear pass")?;
        let scalar = unsafe { AppendOutput::Scalar.acquire(image)? };
        let records = unsafe { AppendOutput::Records.acquire(image)? };
        // The dispatch owner verifies the mounted pass selects compute family 5, ordinal 401.
        let recorded = crate::startup_resource_access_bridge::try_record(image.addr(), |rec| {
            crate::particle_append_clear_vk::dispatch(image.addr(), rec, &db, pass, scalar.clone(), records.clone())
        })?;
        ensure!(recorded, "06F6D282 particle append clear has no active native recording");
        sv_core::startup_guard_log::observe_once("particle append clear", 0x06F6_D282, || {
            format!("job 62 GpuParticleEmit {ordinal} selector {selector} CS401 recorded 8x1x1 scalar {:#x} records {:#x}",
                scalar.view_record, records.view_record)
        });
        Ok(1)
    }).unwrap_or(2)
}

#[cfg(test)]
mod append_clear_tests {
    use super::*;
    use sv_prim::startup_prim_rawview::{ViewClass, ViewShape};

    #[test]
    fn particle_append_clear_matches_the_technique_and_semantic_publishers() {
        assert_eq!(TECHNIQUES[APPEND_CLEAR_ROW], (2, 0xbafc_4f4c));
        for (hash, offset) in APPEND_CLEAR_SEMANTICS {
            assert!(SEMANTICS.contains(&(1, hash, offset)));
        }
        assert_eq!(AppendOutput::Scalar.cells(), (0x0e77_cd10, 0x0e77_cd18));
        assert_eq!(AppendOutput::Records.cells(), (0x0e77_ccf0, 0x0e77_ccf8));
    }

    #[test]
    fn particle_append_clear_requires_full_typed_scalar_and_structured_records() {
        let scalar = ViewShape {
            offset: 0, range: 4, records: 1,
            class: ViewClass::Typed { engine_format: 0x2a, format: ash::vk::Format::R32_UINT, stride: 4 },
        };
        let records = ViewShape { offset: 0, range: 4096, records: 512, class: ViewClass::Structured { stride: 8 } };
        assert!(AppendOutput::Scalar.accepts(scalar));
        assert!(AppendOutput::Records.accepts(records));
        assert!(!AppendOutput::Scalar.accepts(records));
        assert!(!AppendOutput::Records.accepts(scalar));
        assert!(!AppendOutput::Scalar.accepts(ViewShape { class: ViewClass::Raw, ..scalar }));
        assert!(!AppendOutput::Records.accepts(ViewShape { offset: 8, ..records }));
        assert!(!AppendOutput::Records.accepts(ViewShape { range: 4088, records: 511, ..records }));
        assert!(!AppendOutput::Records.accepts(ViewShape { class: ViewClass::Structured { stride: 4 }, ..records }));
    }
}
