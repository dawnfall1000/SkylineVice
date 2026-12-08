//! CPU layout for recipe-loop FXDB declarations. A +C78 entry points to a
//! native PassReadiness, never to a retail pass/AGC object. The recipe call
//! guard MUST be installed with any declaration or load redirect.
use crate::startup_effect_host::EffectHost;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassReadiness};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
static DECLARATION: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180RecipeEffectsDeclaration"));
static NAME: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180RecipeEffectsAnchorsTable23"));
pub(crate) const EFFECT: &str = "sr_denoising";
pub(crate) const RECIPES: &[(u32, usize)] = &[(0xC849_FE51, 8)];

struct CpuEffect {
    object: Box<[u64; 0x1000 / 8]>,
    _words: Box<[u32]>,
    _passes: Box<[usize]>,
    _hashes: Box<[u32]>,
    _readiness: Arc<EffectReadiness>,
}

impl CpuEffect {
    fn new(readiness: Arc<EffectReadiness>, name: &str, required: &[(u32, usize)]) -> Result<Self> {
        let effect = readiness.effect(name).context("missing mounted effect")?;
        let count = u16::try_from(effect.techniques.len())?;
        let mut words = Vec::new();
        let mut hashes = Vec::new();
        for (ordinal, technique) in effect.techniques.iter().enumerate() {
            let start = ((technique.word >> 15) & 0x1ff) as usize;
            let pass_count = (technique.word >> 24) as usize;
            ensure!(
                technique.ordinal == ordinal
                    && technique.passes == (start..start + pass_count)
                    && technique.passes.end <= effect.passes.len(),
                "invalid recipe technique range"
            );
            words.push(technique.word);
            hashes.push(name_hash(
                &readiness.catalog().bytes()[technique.name.clone()],
            ));
        }
        for &(hash, variations) in required {
            let selector = hashes
                .iter()
                .position(|&candidate| candidate == hash)
                .context("required recipe technique missing")?;
            ensure!(
                selector < 255 && effect.techniques[selector].passes.len() >= variations,
                "recipe selector/range cannot support stock indexing"
            );
        }
        let passes = effect
            .passes
            .iter()
            .enumerate()
            .map(|(ordinal, pass)| {
                ensure!(pass.ordinal == ordinal, "non-dense recipe pass table");
                Ok(std::ptr::from_ref::<PassReadiness>(pass).addr())
            })
            .collect::<Result<Vec<_>>>()?
            .into_boxed_slice();
        let words = words.into_boxed_slice();
        let hashes = hashes.into_boxed_slice();
        let mut object = Box::new([0u64; 0x1000 / 8]);
        crate::sched::effect_name::store_name(&mut object[..], name);
        object[0xC68 / 8] = words.as_ptr().addr() as u64;
        object[0xC78 / 8] = passes.as_ptr().addr() as u64;
        object[0xC80 / 8] = hashes.as_ptr().addr() as u64;
        object[0xCF8 / 8] = u64::from(count);
        Ok(Self {
            object,
            _words: words,
            _passes: passes,
            _hashes: hashes,
            _readiness: readiness,
        })
    }

    fn pointer(&self) -> usize {
        self.object.as_ptr().addr()
    }
}

// Title-lifetime leases: the stock fallback declaration can retain the CPU
// address. Never remove an object while any patched reader can use its tables.
static EFFECTS: Mutex<BTreeMap<(usize, &'static str), CpuEffect>> = Mutex::new(BTreeMap::new());

pub(crate) fn retain(
    host: &dyn EffectHost,
    image: usize,
    name: &'static str,
    required: &[(u32, usize)],
) -> Result<usize> {
    let mut effects = EFFECTS
        .lock()
        .ok()
        .context("recipe effect registry poisoned")?;
    if let Some(obj) = effects.get(&(image, name)) {
        return Ok(obj.pointer());
    }
    let readiness = host.full_readiness(name)?;
    let obj = CpuEffect::new(readiness, name, required)?;
    let ptr = obj.pointer();
    host.register_effect(image, ptr, Arc::clone(&obj._readiness), name)?;
    effects.insert((image, name), obj);
    Ok(ptr)
}

fn sr_literal(image: usize) -> Option<usize> {
    image.checked_add(PE_SHIFT + *NAME)
}

/// Shared declaration admission: exact caller, flags and NUL-terminated literal.
/// Validate the literal address before dereferencing it, and check its complete
/// spelling including the terminating NUL. The exported ABI entry lives in
/// `startup_row180_effect_hooks`.
///
/// # Safety
/// `name` is dereferenced only after it equals the title's literal address.
pub(crate) unsafe fn admit_declare(
    image: usize,
    name: *const u8,
    flags: usize,
    ret: usize,
) -> bool {
    if image == 0
        || flags != 0
        || image.checked_add(PE_SHIFT + *DECLARATION) != Some(ret)
        || sr_literal(image) != Some(name.addr())
    {
        return false;
    }
    let want = b"sr_denoising\0";
    let got = unsafe { std::slice::from_raw_parts(name, want.len()) };
    got == want
}

/// Classify by registry identity without following the guest pointer. Native
/// PassReadiness pointers must not reach stock 0252EB20 / its AGC cache.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_recipe_effect_guard(image: usize, effect: usize) -> u32 {
    if effect == 0 {
        return 0;
    }
    let Ok(effects) = EFFECTS.lock() else {
        return 1;
    };
    u32::from(
        effects
            .get(&(image, EFFECT))
            .is_some_and(|obj| obj.pointer() == effect),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use std::io::{Read, Seek, SeekFrom};

    #[test]
    fn recipe_effect_mounted_sr_denoising() -> Result<()> {
        let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else { return Ok(()) };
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
        let ready = Arc::new(EffectReadiness::build_for_effect(catalog, false, EFFECT)?);
        let obj = CpuEffect::new(Arc::clone(&ready), EFFECT, RECIPES)?;
        let selector = obj
            ._hashes
            .iter()
            .position(|&hash| hash == RECIPES[0].0)
            .unwrap();
        let first = ((obj._words[selector] >> 15) & 0x1ff) as usize;
        let row = ready.effect(EFFECT).unwrap();
        for variation in 0..8 {
            assert_eq!(
                obj._passes[first + variation],
                std::ptr::from_ref(row.pass(selector, variation).unwrap()).addr()
            );
        }
        for (i, &word) in obj.object.iter().enumerate() {
            if ![0xC68, 0xC78, 0xC80, 0xCF8, 0xD08].contains(&(i * 8)) {
                assert_eq!(word, 0);
            }
        }
        assert_eq!(crate::sched::effect_name::read_name(obj.pointer()), EFFECT);
        assert_eq!(
            obj.object[0xD08 / 8] as usize,
            crate::sched::effect_name::name_pointer(EFFECT)
        );
        let mut literal = *b"sr_denoising\0";
        let name = literal.as_mut_ptr();
        let image = name.addr() - PE_SHIFT - *NAME;
        let addr = obj.pointer();
        EFFECTS.lock().unwrap().insert((image, EFFECT), obj);
        assert_eq!(skylinevice_row180_recipe_effect_guard(image, addr), 1);
        assert_eq!(skylinevice_row180_recipe_effect_guard(image + 1, addr), 0);
        assert_eq!(skylinevice_row180_recipe_effect_guard(image, addr + 8), 0);
        let ret = image + PE_SHIFT + *DECLARATION;
        let declare = |flags, ret| unsafe { admit_declare(image, name, flags, ret) };
        assert!(declare(0, ret));
        assert!(!declare(0x100, ret));
        assert!(!declare(0, ret + 1));
        assert!(!unsafe { admit_declare(image, name.wrapping_add(1), 0, ret) });
        unsafe { name.add(12).write(b'X') }; // Exact prefix with a wrong terminator.
        assert!(!declare(0, ret));
        assert!(CpuEffect::new(Arc::clone(&ready), EFFECT, &[(RECIPES[0].0, 256)]).is_err());
        assert!(CpuEffect::new(Arc::clone(&ready), EFFECT, &[(0, 1)]).is_err());
        eprintln!(
            "mounted {EFFECT}: selector {selector}, first pass {first}, {} techniques, {} passes",
            row.techniques.len(),
            row.passes.len()
        );
        EFFECTS.lock().unwrap().remove(&(image, EFFECT));
        Ok(())
    }
}
