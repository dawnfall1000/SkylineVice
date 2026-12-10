//! S4 2.1 pipeline keys and the lazy, data-selected pipeline cache.
//!
//! G15's material space (459 effects, 17252 graphics passes) is selected by data,
//! so pipelines are never enumerated up front: a key is derived from the
//! technique/pass/variation the title selected, the interned vertex declaration
//! (`0252B590`, identity = object address) and the S2 fixed-state ids, and built
//! on demand off the draw path. A miss logs once and the op is skipped (S5 D1).

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;

use anyhow::{Result, ensure};
use ash::vk;

use super::title_mem::TitleMemory;

/// Legacy effect object fields of the technique/pass idiom
/// `*(effect+3184) + 24*((*(effect+3176))[t] >> 15 & 0x1FF)`, program `(effect+3168)[rec[5]]`.
pub(crate) const EFFECT_PROGRAMS: usize = 3168;
pub(crate) const EFFECT_TECHNIQUE_WORDS: usize = 3176;
pub(crate) const EFFECT_PASS_RECORDS: usize = 3184;
pub(crate) const PASS_RECORD_BYTES: usize = 24;
pub(crate) const PASS_RECORD_PROGRAM_INDEX: usize = 5;

/// One resolved FXDB pass of a legacy effect object.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct PassVariantId {
    /// Effect object identity (title address; stable for the process).
    pub effect: usize,
    pub technique: u8,
    /// `(word >> 15) & 0x1FF`.
    pub row: u16,
    /// Pass within the technique (job 74 uses `+48` = pass 2).
    pub pass: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PassRow {
    pub id: PassVariantId,
    /// Address of the 24-byte pass record (`ctx+74136 <- record` in the stock code).
    pub record: usize,
    /// Program object `(effect+3168)[record[5]]` (`ctx+16 <- program`).
    pub program: usize,
}

/// The technique/pass idiom, ported 1:1 from `012059F0` / `063CFF00` / `011F5720`.
pub(crate) fn pass_row(mem: &dyn TitleMemory, effect: usize, technique: u8, pass: u8) -> Result<PassRow> {
    ensure!(effect != 0, "pass row of a null effect");
    let words = mem.u64_at(effect + EFFECT_TECHNIQUE_WORDS)? as usize;
    let word = mem.u32_at(words + 4 * technique as usize)?;
    let row = ((word >> 15) & 0x1FF) as u16;
    let records = mem.u64_at(effect + EFFECT_PASS_RECORDS)? as usize;
    let record = records + PASS_RECORD_BYTES * (row as usize + pass as usize);
    let index = mem.u8_at(record + PASS_RECORD_PROGRAM_INDEX)?;
    let programs = mem.u64_at(effect + EFFECT_PROGRAMS)? as usize;
    let program = mem.u64_at(programs + 8 * index as usize)? as usize;
    Ok(PassRow { id: PassVariantId { effect, technique, row, pass }, record, program })
}

/// Program dispatch flag (`[[program+40]+16]`, bit 0 = has a compute/hardware shader) (S4 Q5).
pub(crate) fn program_dispatch_flag(mem: &dyn TitleMemory, program: usize) -> Result<u32> {
    ensure!(program != 0, "null program");
    let header = mem.u64_at(program + 40)? as usize;
    ensure!(header != 0, "program {program:#x} has no header at +40");
    mem.u32_at(header + 16)
}

/// S2 STATE interner ids (not Vulkan enums).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub(crate) struct FixedStateIds {
    /// `ctx+0x1221C`.
    pub raster: u16,
    /// `ctx+0x1221E`.
    pub depth_stencil: u16,
    pub blend: u16,
    /// `ctx+0x12228`.
    pub color_mask: u16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub(crate) struct AttachSig {
    pub color: [Option<vk::Format>; 8],
    pub depth: Option<vk::Format>,
    pub stencil: bool,
    pub samples: vk::SampleCountFlags,
    pub view_mask: u32,
}

/// The geometry stage a graphics pipeline is built with.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub(crate) enum GeometryStage {
    /// Vertex (or NGG passthrough as vertex) stage fed by the input assembler.
    #[default]
    Vertex,
    /// Fast-launch NGG stage (`VGT_SHADER_STAGES_EN 0x82030`) lowered to a `MeshEXT` stage
    /// (`sv_shader::ngg::lower_mesh_stage`): no vertex input, no input assembly, triangle-list output.
    Mesh,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct GfxPipelineKey {
    pub program: PassVariantId,
    pub variation: u8,
    /// Vertex or mesh geometry stage: the same pass can never be both, but the key keeps them apart.
    pub geometry: GeometryStage,
    /// Interned vertex declaration identity (`0252B590`); 0 = no vertex input.
    pub vertex_decl: usize,
    pub topology: vk::PrimitiveTopology,
    pub fixed: FixedStateIds,
    pub attach: AttachSig,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct ComputePipelineKey {
    pub program: PassVariantId,
    pub variation: u8,
}

/// Device dynamic-state capabilities that move key bits into dynamic state.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DynamicCaps {
    /// `VK_EXT_extended_dynamic_state{,2,3}` raster/depth/stencil/blend/colour-mask.
    pub extended_dynamic_state3: bool,
    /// `VK_EXT_vertex_input_dynamic_state`.
    pub vertex_input_dynamic: bool,
}

impl GfxPipelineKey {
    /// The key the pipeline is actually built under: state that is dynamic on this device
    /// is removed (it is set per draw from `fixed`/`vertex_decl` instead).
    pub(crate) fn reduce(mut self, caps: DynamicCaps) -> Self {
        if caps.extended_dynamic_state3 {
            self.fixed = FixedStateIds::default();
        }
        if caps.vertex_input_dynamic || self.geometry == GeometryStage::Mesh {
            self.vertex_decl = 0;
        }
        if self.geometry == GeometryStage::Mesh {
            // A mesh pipeline has no input assembly; the stage emits triangle lists (OutputTrianglesEXT).
            self.topology = vk::PrimitiveTopology::TRIANGLE_LIST;
        }
        self
    }

    /// The key of a meshlet draw (`DrawRetailDirectIndexAuto` mode 4): the pass's mesh stage.
    pub(crate) fn mesh(program: PassVariantId, variation: u8, fixed: FixedStateIds, attach: AttachSig) -> Self {
        GfxPipelineKey {
            program,
            variation,
            geometry: GeometryStage::Mesh,
            vertex_decl: 0,
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            fixed,
            attach,
        }
    }
}

#[derive(Debug)]
enum Slot<V> {
    Pending,
    Ready(V),
    Failed(String),
}

/// What a lookup returned.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Lookup<'a, V> {
    Ready(&'a V),
    /// Not built yet: requested now or earlier; the op is skipped this time.
    Pending { first_request: bool },
    /// The build failed; the op is skipped and the reason was logged once.
    Failed(&'a str),
}

/// Lazy pipeline cache: lookups never build; `build_pending` runs off the draw path.
pub(crate) struct LazyCache<K, V> {
    slots: HashMap<K, Slot<V>>,
    queue: VecDeque<K>,
    logged: HashSet<K>,
}

impl<K: Clone + Eq + Hash, V> Default for LazyCache<K, V> {
    fn default() -> Self {
        Self { slots: HashMap::new(), queue: VecDeque::new(), logged: HashSet::new() }
    }
}

impl<K: Clone + Eq + Hash + std::fmt::Debug, V> LazyCache<K, V> {
    pub(crate) fn lookup(&mut self, key: &K) -> Lookup<'_, V> {
        if !self.slots.contains_key(key) {
            self.slots.insert(key.clone(), Slot::Pending);
            self.queue.push_back(key.clone());
            return Lookup::Pending { first_request: true };
        }
        match self.slots.get(key).expect("present") {
            Slot::Pending => Lookup::Pending { first_request: false },
            Slot::Ready(v) => Lookup::Ready(v),
            Slot::Failed(why) => Lookup::Failed(why),
        }
    }

    /// Builds every queued key; returns the log lines (one per failure, once per key).
    pub(crate) fn build_pending(&mut self, mut build: impl FnMut(&K) -> Result<V>) -> Vec<String> {
        let mut log = Vec::new();
        while let Some(key) = self.queue.pop_front() {
            let slot = match build(&key) {
                Ok(v) => Slot::Ready(v),
                Err(error) => {
                    if self.logged.insert(key.clone()) {
                        log.push(format!("pipeline {key:?} not built: {error:#}"));
                    }
                    Slot::Failed(format!("{error:#}"))
                }
            };
            self.slots.insert(key, slot);
        }
        log
    }

    pub(crate) fn pending(&self) -> usize {
        self.queue.len()
    }

    pub(crate) fn len(&self) -> usize {
        self.slots.len()
    }

    /// Takes every ready value (device retirement).
    pub(crate) fn drain_ready(&mut self) -> Vec<V> {
        let mut out = Vec::new();
        for (_, slot) in self.slots.drain() {
            if let Slot::Ready(v) = slot {
                out.push(v);
            }
        }
        self.queue.clear();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::title_mem::FakeMemory;
    use super::*;

    /// Synthetic legacy effect: technique words, pass records, program table.
    fn effect(mem: &mut FakeMemory, technique: u8, word: u32, program_index: u8, program: u64) -> usize {
        let effect = 0x2000_0000;
        let words = 0x2100_0000usize;
        let records = 0x2200_0000usize;
        let programs = 0x2300_0000usize;
        mem.put_u64(effect + EFFECT_TECHNIQUE_WORDS, words as u64).unwrap();
        mem.put_u64(effect + EFFECT_PASS_RECORDS, records as u64).unwrap();
        mem.put_u64(effect + EFFECT_PROGRAMS, programs as u64).unwrap();
        mem.put_u32(words + 4 * technique as usize, word).unwrap();
        let row = ((word >> 15) & 0x1FF) as usize;
        for pass in 0..3 {
            mem.put_u8(records + 24 * (row + pass) + 5, program_index + pass as u8).unwrap();
            mem.put_u64(programs + 8 * (program_index as usize + pass), program + pass as u64 * 0x100).unwrap();
        }
        effect
    }

    #[test]
    fn pass_row_follows_the_technique_idiom() {
        let mut mem = FakeMemory::default();
        // row = (0x0123_8000 >> 15) & 0x1FF = 0x47
        let e = effect(&mut mem, 5, 0x0123_8000, 9, 0x3000_0000);
        let r0 = pass_row(&mem, e, 5, 0).unwrap();
        assert_eq!(r0.id.row, 0x47);
        assert_eq!(r0.record, 0x2200_0000 + 24 * 0x47);
        assert_eq!(r0.program, 0x3000_0000);
        let r2 = pass_row(&mem, e, 5, 2).unwrap();
        assert_eq!(r2.record, r0.record + 48, "job 74's `+48` is pass 2");
        assert_eq!(r2.program, 0x3000_0200);
        assert!(pass_row(&mem, 0, 0, 0).is_err());
    }

    #[test]
    fn program_flag_reads_header_word() {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x5000 + 40, 0x6000).unwrap();
        mem.put_u32(0x6000 + 16, 1).unwrap();
        assert_eq!(program_dispatch_flag(&mem, 0x5000).unwrap(), 1);
        assert!(program_dispatch_flag(&mem, 0x7000).is_err(), "no header");
    }

    fn key() -> GfxPipelineKey {
        GfxPipelineKey {
            program: PassVariantId { effect: 0x2000_0000, technique: 1, row: 7, pass: 0 },
            variation: 0,
            geometry: GeometryStage::Vertex,
            vertex_decl: 0xDEC1,
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            fixed: FixedStateIds { raster: 3, depth_stencil: 9, blend: 2, color_mask: 0xF },
            attach: AttachSig { color: [Some(vk::Format::R8G8B8A8_UNORM), None, None, None, None, None, None, None], depth: Some(vk::Format::D32_SFLOAT), stencil: false, samples: vk::SampleCountFlags::TYPE_1, view_mask: 0 },
        }
    }

    #[test]
    fn key_derivation_and_dynamic_reduction() {
        let k = key();
        assert_eq!(k.reduce(DynamicCaps::default()), k, "no dynamic state: every bit is a key bit");
        let r = k.reduce(DynamicCaps { extended_dynamic_state3: true, vertex_input_dynamic: true });
        assert_eq!(r.fixed, FixedStateIds::default());
        assert_eq!(r.vertex_decl, 0);
        assert_eq!((r.program, r.topology, r.attach), (k.program, k.topology, k.attach));
        let mut other = k;
        other.fixed.raster = 4;
        assert_ne!(other, k);
        assert_eq!(other.reduce(DynamicCaps { extended_dynamic_state3: true, vertex_input_dynamic: false }), k.reduce(DynamicCaps { extended_dynamic_state3: true, vertex_input_dynamic: false }));
    }

    #[test]
    fn mesh_key_is_distinct_and_has_no_vertex_input() {
        let k = key();
        let m = GfxPipelineKey::mesh(k.program, k.variation, k.fixed, k.attach);
        assert_eq!(m.geometry, GeometryStage::Mesh);
        assert_eq!((m.vertex_decl, m.topology), (0, vk::PrimitiveTopology::TRIANGLE_LIST));
        assert_ne!(m, GfxPipelineKey { vertex_decl: 0, ..k }, "the mesh stage is a key bit");
        // A mesh key with a stray declaration or topology reduces to the same built pipeline.
        let stray = GfxPipelineKey { vertex_decl: 0xDEC1, topology: vk::PrimitiveTopology::POINT_LIST, ..m };
        assert_eq!(stray.reduce(DynamicCaps::default()), m.reduce(DynamicCaps::default()));
        let dynamic = DynamicCaps { extended_dynamic_state3: true, vertex_input_dynamic: false };
        assert_eq!(m.reduce(dynamic).fixed, FixedStateIds::default());
        assert_eq!(k.reduce(DynamicCaps::default()).vertex_decl, 0xDEC1, "vertex keys keep their declaration");
    }

    #[test]
    fn lazy_cache_never_builds_on_lookup() {
        let mut cache = LazyCache::<GfxPipelineKey, u32>::default();
        let k = key();
        assert_eq!(cache.lookup(&k), Lookup::Pending { first_request: true });
        assert_eq!(cache.lookup(&k), Lookup::Pending { first_request: false });
        assert_eq!(cache.pending(), 1);
        let log = cache.build_pending(|_| Ok(7));
        assert!(log.is_empty());
        assert_eq!(cache.lookup(&k), Lookup::Ready(&7));
        let mut bad = k;
        bad.variation = 1;
        let _ = cache.lookup(&bad);
        let log = cache.build_pending(|_| anyhow::bail!("stage not lowered"));
        assert_eq!(log.len(), 1);
        assert!(matches!(cache.lookup(&bad), Lookup::Failed(why) if why.contains("not lowered")));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.drain_ready(), vec![7]);
    }
}
