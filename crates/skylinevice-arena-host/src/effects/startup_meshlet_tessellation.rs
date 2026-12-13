//! CPU registrations for the full-FXDB startup meshlet producers.

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_effect_semantics::SemanticId;
use crate::startup_meshlet_resources::skylinevice_startup_meshlet_resource_mask;
use crate::startup_guard_log::effect_bridge_result;
use crate::startup_output::startup_full_effect_mount::FullEffectCatalog;
use crate::startup_output::startup_full_effect_mount::full_effects;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

static FULL_READY: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("g_retailFullModeOneFxdbReady") + 0x10000);
static STARTUP_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MeshletTessellationStartupReturn"));
const TESSELLATION: Registration = Registration {
    name: "meshlet_tessellation",
    effect_key: 0x964d_eeb7,
    technique_key: 0x9237_d37a,
    semantic_key: (0, 0xd00e_950b),
    effect_rva: 0x0bdc_04a0,
    technique_rva: 0x0a92_679f,
    semantic_rva: 0x0bdc_04a8,
};
static CULLING: std::sync::LazyLock<Registration> = std::sync::LazyLock::new(|| Registration {
    name: "meshlet_culling",
    effect_key: 0xf7bf_a529,
    technique_key: 0x711b_6e86,
    semantic_key: (1, 0x6573_2cce),
    effect_rva: sv_core::sym!("AggregateComputePassObjectFamily") + 0x10000,
    technique_rva: 0x0a92_679e,
    semantic_rva: 0x0bdc_0492,
});
static SUFFIX_SEMANTICS: std::sync::LazyLock<[(u8, u32, usize); 3]> = std::sync::LazyLock::new(|| {
    [
        (3, 0xc153_fe56, sv_core::sym!("RetailAlternateContextConstantSemantic") + 0x10000),
        (0, 0x9a48_9633, sv_core::sym!("RetailOrdinaryContextConstantSemantic") + 0x10000),
        (0, 0x3906_2357, sv_core::sym!("RetailThirdPostRdpSemantic") + 0x10000),
    ]
});

struct Binding {
    image: usize,
    catalog: Arc<FullEffectCatalog>,
    _readiness: Arc<EffectReadiness>,
    selector: u8,
    semantic: Option<SemanticId>,
    _stages: Vec<StageId>,
}

struct Registration {
    name: &'static str,
    effect_key: u32,
    technique_key: u32,
    semantic_key: (u8, u32),
    effect_rva: usize,
    technique_rva: usize,
    semantic_rva: usize,
}

static TESSELLATION_BINDING: Mutex<Option<Binding>> = Mutex::new(None);
static CULLING_BINDING: Mutex<Option<Binding>> = Mutex::new(None);

struct ComputeProgram {
    ordinal: u32,
    hash: u64,
    workgroup: Option<[u32; 3]>,
}

impl ComputeProgram {
    fn check(&self, id: StageId, hash: u64, workgroup: Option<[u32; 3]>) -> Result<()> {
        ensure!(id.family == 5 && id.ordinal == self.ordinal,
            "expected CS{}, found {id:?}", self.ordinal);
        ensure!(hash == self.hash, "unexpected CS{} program {hash:#018x}", self.ordinal);
        if let Some(expected) = self.workgroup {
            ensure!(workgroup == Some(expected),
                "CS{} workgroup {workgroup:?} differs from {expected:?}", self.ordinal);
        }
        Ok(())
    }
}

const TESSELLATION_SETUP: ComputeProgram = ComputeProgram {
    ordinal: 673,
    hash: 0x4c28_5ce6_627f_4288,
    workgroup: Some([32, 1, 1]),
};

/// 00312D45 consumes the startup technique through the retained binding.
/// Only variation zero of that technique authorizes the native setup.
pub(crate) fn verify_tessellation_setup(image: usize) -> Result<()> {
    verified_program(image, &TESSELLATION_BINDING, TESSELLATION.name, 0, TESSELLATION_SETUP)
        .map(|_| ())
}

/// 00313792 is variation 1 of the registered setup technique. Prewarm
/// while the material block is being prepared, before bin 15 can flush.
pub(crate) fn tessellation_flush_route(image: usize) -> Result<(&'static str, Arc<EffectReadiness>, StageId)> {
    let expected = ComputeProgram {
        ordinal: 674,
        hash: 0xa9ab_d588_44e0_7f16,
        workgroup: Some([32, 1, 1]),
    };
    let (ready, id) = verified_program(image, &TESSELLATION_BINDING, TESSELLATION.name, 1, expected)?;
    crate::startup_compute_items::prewarm(image, TESSELLATION.name, &ready, id)?;
    Ok((TESSELLATION.name, ready, id))
}

/// The selected pass 11 program at PCs 0..28 writes one zero per active
/// dword. Only this mounted program can be replaced by the native fill.
pub(crate) fn verify_selection_clear(image: usize) -> Result<()> {
    verified_culling_program(image, 11, 663, 0x6293_c1df_a99c_200a).map(|_| ())
}

/// Pass 10 stores [0, 1, 1] with buffer_store_dwordx3 at PC 0x18.
pub(crate) fn verify_dispatch_setup(image: usize) -> Result<()> {
    verified_culling_program(image, 10, 662, 0x31a6_0d63_03b2_9a4d).map(|_| ())
}

/// Only the mounted pass 18 program authorizes the native queue clear.
pub(crate) fn verify_queue_clear(image: usize) -> Result<()> {
    verified_culling_program(image, 18, 670, 0x0733_88e2_b32d_24cd).map(|_| ())
}

pub(crate) fn lower_flush(
    image: usize,
    ordinal: u32,
    enabled: crate::vk_device::EnabledShaderFeatures,
) -> Result<sv_shader::Lowered> {
    let (variation, hash) = match ordinal {
        656 => (2, 0x0ae1_4dc0_592b_4a1b),
        664 => (12, 0x8cb4_7ba6_f3b3_0e62),
        665 => (13, 0xa8fd_9592_9bab_9d49),
        671 => (19, 0x3a0c_4b9a_027a_1fca),
        _ => anyhow::bail!("unsupported meshlet flush CS{ordinal}"),
    };
    let (ready, id) = verified_culling_program(image, variation, ordinal, hash)?;
    crate::startup_sv_pixel_binding::lower_pass_stage_with_features(
        &ready, &PassStages::Compute(id), id, enabled,
    )
}

fn verified_culling_program(
    image: usize,
    variation: usize,
    ordinal: u32,
    expected_hash: u64,
) -> Result<(Arc<EffectReadiness>, StageId)> {
    verified_program(
        image, &CULLING_BINDING, CULLING.name, variation,
        ComputeProgram { ordinal, hash: expected_hash, workgroup: None },
    )
}

fn verified_program(
    image: usize,
    owner: &Mutex<Option<Binding>>,
    name: &str,
    variation: usize,
    expected: ComputeProgram,
) -> Result<(Arc<EffectReadiness>, StageId)> {
    let (ready, selector, id) = {
        let slot = owner.lock().map_err(|_| anyhow::anyhow!("{name} lock poisoned"))?;
        let binding = slot.as_ref().filter(|b| b.image == image)
            .with_context(|| format!("missing {name} registration for image"))?;
        let id = *binding._stages.get(variation)
            .with_context(|| format!("{name} pass {variation} not registered"))?;
        (Arc::clone(&binding._readiness), binding.selector, id)
    };
    let effect = ready.effect(name).with_context(|| format!("missing {name} effect"))?;
    let index = effect.techniques.get(usize::from(selector))
        .with_context(|| format!("missing {name} technique {selector}"))?
        .passes.clone().nth(variation)
        .with_context(|| format!("missing {name} variation {variation}"))?;
    let pass = effect.passes.get(index)
        .with_context(|| format!("missing {name} pass {variation}"))?;
    ensure!(
        matches!(pass.stages, PassStages::Compute(selected) if selected == id),
        "{name} pass {variation} stage differs from registration"
    );
    let input = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, id)?;
    expected.check(id, sv_shader::fnv1a64(input.code), input.compute.map(|c| c.workgroup))
        .with_context(|| format!("{name} pass {variation}"))?;
    Ok((ready, id))
}

/// Reproduce the three independent semantic lookups at the outer startup
/// call, keeping their original store order and zero-on-miss behavior.
///
/// # Safety
/// Only the byte-checked bridge at ELF 0x0654E543 may call this entry.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_post_rdp_semantics(image: *mut u8) -> bool {
    effect_bridge_result("post-RDP startup semantics", || {
        ensure!(!image.is_null(), "missing post-RDP title image");
        let full = full_effects()?;
        ensure!(
            unsafe { image.add(*FULL_READY).read() } == 1,
            "stock full FXDB ready byte is cold"
        );
        for (class, hash, destination) in *SUFFIX_SEMANTICS {
            let id = full
                .semantics()
                .lookup(class, hash)
                .map_or(0, SemanticId::value);
            unsafe { image.add(destination).cast::<u16>().write_unaligned(id) };
        }
        Ok(true)
    })
    .unwrap_or(false)
}

/// 0 replays the original hash lookup, 1 selects the admitted native effect,
/// and 2 diagnoses an invalid startup or unsupported effect.
///
/// # Safety
/// The byte-checked hook at ELF 0x02993FB4 supplies the mapped title image
/// and the return address from the enclosing function's frame.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_meshlet_tessellation(
    image: *mut u8,
    caller: usize,
) -> u32 {
    effect_bridge_result("startup meshlet tessellation effect", || unsafe {
        publish_effect(image, caller, &TESSELLATION_BINDING, &TESSELLATION)
    })
    .unwrap_or(2)
}

/// 0 replays the original lookup, 1 rejoins before pair five, and 2 diagnoses
/// an invalid owner, resource order, or unsupported effect.
///
/// # Safety
/// Only the byte-checked bridge at ELF 0x0299420E may call this entry. It
/// supplies the mapped title image and original enclosing return address.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_meshlet_culling(
    image: *mut u8,
    caller: usize,
) -> u32 {
    effect_bridge_result("startup meshlet culling effect", || {
        if image.addr().checked_add(*STARTUP_RETURN) != Some(caller) {
            return Ok(0);
        }
        let native_prefix = {
            let tessellation = TESSELLATION_BINDING
                .lock()
                .ok()
                .context("meshlet effect owner lock poisoned")?;
            tessellation
                .as_ref()
                .is_some_and(|binding| binding.image == image.addr())
        };
        if !native_prefix {
            return Ok(0);
        }
        ensure!(
            skylinevice_startup_meshlet_resource_mask.load(Ordering::Acquire) == 0xf,
            "meshlet culling registration requires the first four native resource pairs"
        );
        unsafe { publish_effect(image, caller, &CULLING_BINDING, &CULLING) }
    })
    .unwrap_or(2)
}

unsafe fn publish_effect(
    image: *mut u8,
    caller: usize,
    owner: &Mutex<Option<Binding>>,
    registration: &Registration,
) -> Result<u32> {
    ensure!(!image.is_null(), "missing meshlet title image");
    if image.addr().checked_add(*STARTUP_RETURN) != Some(caller) {
        return Ok(0);
    }
    let full = full_effects()?;
    ensure!(
        unsafe { image.add(*FULL_READY).read() } == 1,
        "stock full FXDB ready byte is cold"
    );
    if !full.contains_effect(registration.name) {
        return Ok(0);
    }
    ensure!(
        unsafe {
            image
                .add(registration.effect_rva)
                .cast::<usize>()
                .read_unaligned()
        } == 0,
        "meshlet effect already has a stock owner"
    );
    let mut slot = owner
        .lock()
        .ok()
        .context("meshlet effect owner lock poisoned")?;
    if let Some(binding) = &*slot {
        ensure!(
            binding.image == image.addr() && Arc::ptr_eq(&binding.catalog, &full),
            "meshlet effect catalog changed during its lifetime"
        );
    } else {
        let name = registration.name;
        let readiness = full.prepare_effect(name)?;
        let effect = readiness
            .effect(name)
            .context("missing linked meshlet effect")?;
        let bytes = readiness.catalog().bytes();
        ensure!(
            name_hash(&bytes[effect.name.clone()]) == registration.effect_key,
            "meshlet effect does not match the stock hash"
        );
        let technique = effect
            .techniques
            .iter()
            .find(|row| name_hash(&bytes[row.name.clone()]) == registration.technique_key);
        let mut selector = u8::MAX;
        let mut stages = Vec::new();
        if let Some(row) = technique {
            selector = u8::try_from(row.ordinal)
                .context("meshlet technique ordinal exceeds stock byte")?;
            ensure!(
                selector != u8::MAX,
                "meshlet selector collides with stock miss"
            );
            for index in row.passes.clone() {
                let PassStages::Compute(id) = effect.passes[index].stages else {
                    anyhow::bail!("meshlet technique has a graphics pass");
                };
                stages.push(id);
            }
        }
        let (class, key) = registration.semantic_key;
        let semantic = full.semantics().lookup(class, key);
        eprintln!(
            "SkylineVice retained mounted {name} effect {}, selector {selector:02x}, semantic {:04x}, compute stages {:?}",
            effect.ordinal,
            semantic.map_or(0, SemanticId::value),
            stages,
        );
        *slot = Some(Binding {
            image: image.addr(),
            catalog: full,
            _readiness: readiness,
            selector,
            semantic,
            _stages: stages,
        });
    }
    let binding = slot.as_ref().context("meshlet effect publication failed")?;
    unsafe {
        image
            .add(registration.technique_rva)
            .write(binding.selector);
        image
            .add(registration.semantic_rva)
            .cast::<u16>()
            .write_unaligned(binding.semantic.map_or(0, SemanticId::value));
    }
    Ok(1)
}

/// Guard the next stock deferred GPU buffer constructor once the effect has a
/// native owner and the guest effect pointer remains cold.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_meshlet_tessellation_is_native() -> bool {
    TESSELLATION_BINDING
        .lock()
        .map_or(true, |slot| slot.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tessellation_setup_requires_the_selected_program_and_workgroup() -> Result<()> {
        let id = StageId { family: 5, ordinal: 673 };
        let hash = 0x4c28_5ce6_627f_4288;
        let group = Some([32, 1, 1]);
        let setup = TESSELLATION_SETUP;
        setup.check(id, hash, group)?;
        assert!(setup.check(StageId { family: 0, ..id }, hash, group).is_err());
        assert!(setup.check(StageId { ordinal: 674, ..id }, hash, group).is_err());
        assert!(setup.check(id, hash ^ 1, group).is_err());
        assert!(setup.check(id, hash, None).is_err());
        assert!(setup.check(id, hash, Some([16, 2, 1])).is_err());
        Ok(())
    }
}
