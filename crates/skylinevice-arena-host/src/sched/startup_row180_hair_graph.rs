//! CPU declarations at the row 180 hair resolve and compute graph lookups.

use crate::startup_guard_log::effect_bridge_result;
use crate::sched::effect_services::full_effects;
use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_effect_semantics::SemanticId;
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;
const HAIR: usize = 0;
const GRAPH: usize = 1;
const MISSING: u8 = u8::MAX;

#[path = "startup_row180_compute_graph.rs"]
pub(crate) mod startup_row180_compute_graph;

// ELF 0647D017–0647D1AF. The twelve default selector bytes at BF0335B
// include holes and are reset to FF before the explicit assignments.
static HAIR_SELECTORS: std::sync::LazyLock<[(usize, u32); 11]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("Row180HairGraphAddress0BF03358"), 0x33c26120),
    (sv_core::sym!("Row180HairGraphAddress0BF03359"), 0x3e0f7967),
    (sv_core::sym!("Row180HairGraphAddress0BF0335D"), 0x53633758),
    (sv_core::sym!("Row180HairGraphAddress0BF03361"), 0xe5c65bc4),
    (sv_core::sym!("Row180HairGraphAddress0BF0335A"), 0x4a6f2b29),
    (sv_core::sym!("Row180HairGraphAddress0BF0335E"), 0x43aca391),
    (sv_core::sym!("Row180HairGraphAddress0BF03362"), 0x8cdfb27a),
    (sv_core::sym!("Row180HairGraphAddress0BF0336A"), 0x952cf3d7),
    (sv_core::sym!("Row180HairGraphAddress0BF03350"), 0x9542a7af),
    (sv_core::sym!("Row180HairGraphAddress0BF03356"), 0x50f20f9e),
    (sv_core::sym!("Row180HairGraphAddress0BF03357"), 0x664aca76),
]);

// ELF 0647D1B2–0647D273. Earlier binding and declaration work stays stock.
static HAIR_BINDINGS: std::sync::LazyLock<[(usize, u32, u8); 9]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("Row180HairGraphAddress0BF03338"), 0xbf34c81d, 0),
    (sv_core::sym!("Row180HairGraphAddress0BF0333A"), 0x89c523ec, 0),
    (sv_core::sym!("Row180HairGraphAddress0BF0333C"), 0xf380de45, 0),
    (sv_core::sym!("Row180HairGraphAddress0BF03342"), 0xd9865c25, 0),
    (sv_core::sym!("Row180HairGraphAddress0BF03340"), 0xf1e7529c, 0),
    (sv_core::sym!("Row180HairGraphAddress0BF03320"), 0xc7de0416, 1),
    (sv_core::sym!("Row180HairGraphAddress0BF03368"), 0x8d3d1b33, 0),
    (sv_core::sym!("Row180HairGraphAddress0BF03354"), 0xa4431989, 1),
    (sv_core::sym!("Row180HairRecipesFirstLiveInsGlobal1"), 0xecec9394, 1),
]);

// ELF 03870219–038711B4. Some techniques deliberately fill two slots.
static GRAPH_SELECTORS: std::sync::LazyLock<[(usize, u32); 68]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("Row180HairGraphAddress0E4EA1E9"), 0xaf70b085),
    (sv_core::sym!("Row180HairGraphAddress0E4EA237"), 0x0cb7b655),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1EA"), 0x0cb7b655),
    (sv_core::sym!("Row180HairGraphAddress0E4EA238"), 0x927cdace),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1EB"), 0x927cdace),
    (sv_core::sym!("Row180HairGraphAddress0E4EA239"), 0xaf2443bd),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1EC"), 0xaf2443bd),
    (sv_core::sym!("Row180HairGraphAddress0E4EA23A"), 0x5151ca36),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1ED"), 0x5151ca36),
    (sv_core::sym!("Row180HairGraphAddress0E4EA23B"), 0x4a78ad99),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1EE"), 0x4a78ad99),
    (sv_core::sym!("Row180HairGraphAddress0E4EA23C"), 0xb2dd8a26),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1F0"), 0xb2dd8a26),
    (sv_core::sym!("Row180HairGraphAddress0E4EA23D"), 0x22665e88),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1F1"), 0x22665e88),
    (sv_core::sym!("Row180HairGraphAddress0E4EA23E"), 0x8ae06029),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1F2"), 0x8ae06029),
    (sv_core::sym!("Row180HairGraphAddress0E4EA23F"), 0x028a741f),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1F3"), 0x028a741f),
    (sv_core::sym!("Row180HairGraphAddress0E4EA240"), 0xd6e0511b),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1F4"), 0xd6e0511b),
    (sv_core::sym!("Row180HairGraphAddress0E4EA241"), 0x0953cf48),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1F5"), 0x0953cf48),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1F6"), 0xb07a7674),
    (sv_core::sym!("Row180HairGraphAddress0E4EA208"), 0xc0c34f77),
    (sv_core::sym!("Row180HairGraphAddress0E4EA209"), 0xab050699),
    (sv_core::sym!("Row180HairGraphAddress0E4EA20A"), 0x36ddef6e),
    (sv_core::sym!("Row180HairGraphAddress0E4EA20B"), 0xa9e6579c),
    (sv_core::sym!("Row180HairGraphAddress0E4EA20C"), 0x1ced82ea),
    (sv_core::sym!("Row180HairGraphAddress0E4EA210"), 0x7f6cfb24),
    (sv_core::sym!("Row180HairGraphAddress0E4EA211"), 0x391b5460),
    (sv_core::sym!("Row180HairGraphAddress0E4EA20D"), 0x0f634b54),
    (sv_core::sym!("Row180HairGraphAddress0E4EA20E"), 0x7d9fde5f),
    (sv_core::sym!("Row180HairGraphAddress0E4EA20F"), 0xa3a87430),
    (sv_core::sym!("Row180HairGraphAddress0E4EA245"), 0x88ee5e4a),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1F9"), 0x88ee5e4a),
    (sv_core::sym!("Row180HairGraphAddress0E4EA246"), 0x7c44e80e),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1FA"), 0x7c44e80e),
    (sv_core::sym!("Row180HairGraphAddress0E4EA247"), 0xaa534fa2),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1FB"), 0xaa534fa2),
    (sv_core::sym!("Row180HairGraphAddress0E4EA248"), 0xbd9125d7),
    (sv_core::sym!("Row180HairGraphAddress0E4EA1FC"), 0xbd9125d7),
    (sv_core::sym!("Row180HairGraphAddress0E4EA201"), 0x1f6a1832),
    (sv_core::sym!("Row180HairGraphAddress0E4EA202"), 0x1ce52dd9),
    (sv_core::sym!("Row180HairGraphAddress0E4EA203"), 0xd03a3e77),
    (sv_core::sym!("Row180HairGraphAddress0E4EA204"), 0x2c7fb2de),
    (sv_core::sym!("Row180HairGraphAddress0E4EA212"), 0xe7c56c72),
    (sv_core::sym!("Row180HairGraphAddress0E4EA213"), 0xe55dce7f),
    (sv_core::sym!("Row180HairGraphAddress0E4EA216"), 0x1253d22b),
    (sv_core::sym!("Row180HairGraphAddress0E4EA217"), 0xcef603c7),
    (sv_core::sym!("Row180HairGraphAddress0E4EA236"), 0xc6465815),
    (sv_core::sym!("Row180HairGraphAddress0E4EA21E"), 0xea95f63e),
    (sv_core::sym!("Row180HairGraphAddress0E4EA221"), 0xecde6c91),
    (sv_core::sym!("Row180HairGraphAddress0E4EA21D"), 0x21246b74),
    (sv_core::sym!("Row180HairGraphAddress0E4EA22B"), 0xaa0177c6),
    (sv_core::sym!("Row180HairGraphAddress0E4EA22C"), 0xebac6e26),
    (sv_core::sym!("Row180HairGraphAddress0E4EA224"), 0xa5650e15),
    (sv_core::sym!("Row180HairGraphAddress0E4EA225"), 0x657fef94),
    (sv_core::sym!("Row180HairGraphAddress0E4EA24F"), 0xacc38d5d),
    (sv_core::sym!("Row180HairGraphAddress0E4EA250"), 0xb9b9f3d7),
    (sv_core::sym!("Row180HairGraphAddress0E4EA251"), 0x989589ca),
    (sv_core::sym!("Row180HairGraphAddress0E4EA253"), 0x9859d118),
    (sv_core::sym!("Row180HairGraphAddress0E4EA255"), 0x77e5e49f),
    (sv_core::sym!("Row180HairGraphAddress0E4EA257"), 0x24f57503),
    (sv_core::sym!("Row180HairGraphAddress0E4EA259"), 0x409889bb),
    (sv_core::sym!("Row180HairGraphAddress0E4EA254"), 0xde2117f1),
    (sv_core::sym!("Row180HairGraphAddress0E4EA256"), 0xd5ae1541),
    (sv_core::sym!("Row180ComputeGraphRow180ComputeGraphGlobal29"), 0x58a3ff21),
]);

// ELF 03870B1D–0387111C augments the separate opcode table.
// Retain the mounted selectors in native form instead of publishing a fake
// guest hash table. The focused buffer cut prevents stock graph execution.
const GRAPH_OPCODES: &[(u8, u32)] = &[
    (0x2e, 0x3918096b),
    (0x2f, 0xde109216),
    (0x19, 0xc71e1cfd),
    (0x1a, 0x9c801e37),
    (0x1b, 0xa12149a6),
    (0x1c, 0x91aef6e3),
    (0x36, 0xf3a8916a),
    (0x39, 0xdb434d41),
    (0x35, 0x009ebc53),
    (0x43, 0x2503f730),
    (0x44, 0xededb677),
    (0x3c, 0x7da13393),
];

struct Prepared {
    image: usize,
    _effect: Arc<EffectReadiness>,
    selectors: Vec<(usize, u8)>,
    bindings: Vec<(usize, u16)>,
    opcodes: Vec<(u8, u8)>,
}

#[derive(Default)]
pub(super) struct Declarations(Mutex<[Option<Prepared>; 2]>);

impl Drop for Declarations {
    fn drop(&mut self) {
        let slots = self
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (index, slot) in slots.iter().enumerate() {
            if slot.is_some() {
                skylinevice_row180_hair_graph_native.fetch_and(!(1 << index), Ordering::Release);
            }
        }
    }
}

/// Bit 0 guards the first hair pass-table read. Bit 1 guards the first graph buffer.
#[unsafe(no_mangle)]
pub static skylinevice_row180_hair_graph_native: AtomicU8 = AtomicU8::new(0);

unsafe fn prepare(image: *mut u8, index: usize) -> Result<u32> {
    ensure!(!image.is_null(), "missing row 180 image");
    let (name, root, selectors, bindings) = match index {
        HAIR => ("hair_resolve", sv_core::sym!("Row180HairGraphAddress0BF03330"), (&*HAIR_SELECTORS as &[(usize, u32)]), (&*HAIR_BINDINGS as &[(usize, u32, u8)])),
        GRAPH => ("compute_graph_ops", sv_core::sym!("Row180HairGraphAddress0E4EA188"), (&*GRAPH_SELECTORS as &[(usize, u32)]), &[][..]),
        _ => unreachable!(),
    };
    let full = full_effects()?;
    let mut slots = full
        .row180_hair_graph
        .0
        .lock()
        .ok()
        .context("hair/graph declaration lock poisoned")?;
    let slot = &mut slots[index];
    if unsafe { image.add(PE_SHIFT + root).cast::<usize>().read_unaligned() } != 0
        || !full.contains_effect(name)
    {
        ensure!(slot.is_none(), "conflicting stock owner for {name}");
        return Ok(0);
    }
    if slot.is_none() {
        let effect = full.prepare_effect(name)?;
        ensure!(
            std::ptr::eq(effect.catalog(), full.effect_catalogs()[1]),
            "{name} did not come from the full FXDB"
        );
        let row = effect.effect(name).context("missing mounted effect")?;
        if index == GRAPH {
            ensure!(
                row.passes
                    .iter()
                    .all(|pass| matches!(pass.stages, PassStages::Compute(_))),
                "compute graph includes a noncompute pass"
            );
        }
        let bytes = effect.catalog().bytes();
        let select = |hash| -> Result<u8> {
            let Some(technique) = row
                .techniques
                .iter()
                .find(|t| name_hash(&bytes[t.name.clone()]) == hash)
            else {
                return Ok(MISSING);
            };
            ensure!(
                technique.ordinal < usize::from(MISSING),
                "{name} selector exceeds a byte"
            );
            Ok(technique.ordinal as u8)
        };
        let selectors = selectors
            .iter()
            .map(|&(field, hash)| Ok((field, select(hash)?)))
            .collect::<Result<Vec<_>>>()?;
        let bindings = bindings
            .iter()
            .map(|&(field, hash, class)| {
                (
                    field,
                    full.semantics()
                        .lookup(class, hash)
                        .map_or(0, SemanticId::value),
                )
            })
            .collect();
        let opcodes = if index == GRAPH {
            GRAPH_OPCODES
                .iter()
                .map(|&(opcode, hash)| Ok((opcode, select(hash)?)))
                .collect::<Result<Vec<_>>>()?
        } else {
            Vec::new()
        };
        *slot = Some(Prepared {
            image: image.addr(),
            _effect: effect,
            selectors,
            bindings,
            opcodes,
        });
    }
    let prepared = slot.as_ref().expect("prepared hair/graph declaration");
    ensure!(prepared.image == image.addr(), "{name} image changed");
    unsafe {
        if index == HAIR {
            image.add(PE_SHIFT + sv_core::sym!("Row180HairGraphAddress0BF0335B")).write_bytes(MISSING, 12);
        } else {
            image.add(PE_SHIFT + sv_core::sym!("Row180HairGraphAddress0E4EA1E8")).write_bytes(MISSING, 0x67);
            image.add(PE_SHIFT + sv_core::sym!("Row180HairGraphAddress0E4EA252")).write(MISSING);
        }
        for &(field, value) in &prepared.selectors {
            image.add(PE_SHIFT + field).write(value);
        }
        for &(field, value) in &prepared.bindings {
            image
                .add(PE_SHIFT + field)
                .cast::<u16>()
                .write_unaligned(value);
        }
    }
    skylinevice_row180_hair_graph_native.fetch_or(1 << index, Ordering::Release);
    eprintln!(
        "SkylineVice retained row 180 {name}: {} selectors, {} bindings, {} graph opcodes",
        prepared.selectors.len(),
        prepared.bindings.len(),
        prepared.opcodes.len(),
    );
    Ok(1)
}

/// ELF 0647CFF6. Status 1 publishes the CPU declaration. Resume at 0647D258
/// with R12D=0 and AX from BF03352. The first pass-table use stays guarded.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_hair_resolve(image: *mut u8) -> u32 {
    effect_bridge_result("row 180 hair resolve declaration", || unsafe {
        prepare(image, HAIR)
    })
    .unwrap_or(2)
}

/// ELF 03870214. Status 1 resumes at 038711AA with DL from E4EA258.
/// The first graph buffer allocation stays guarded.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_compute_graph_ops(image: *mut u8) -> u32 {
    effect_bridge_result("row 180 compute graph declaration", || unsafe {
        prepare(image, GRAPH)
    })
    .unwrap_or(2)
}
