//! Job 65 Execute, selector 3 with all models and no overrides.
//! Candidate bounds use the local planes derived from the first proxy transform.
//! Mode 0 includes the 00312E22 setup miss returning zero. No draws are issued.

#[path = "depth_bounds.rs"]
pub(super) mod depth_bounds;
#[path = "depth_setup.rs"]
mod depth_setup;

use super::depth_item::Item;
use super::depth_models::Span;
use crate::native_geometry::title_mem::TitleMemory;
use crate::native_geometry::world_material::{MaterialPlan, Skip};
use crate::native_geometry::world_select::{
    AdmittedProfileKeys, ProfileId, SelectedTechnique, TechniqueProfiles, kind_0009b250,
};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use crate::startup_output::startup_row180_passtables::owned_world_profiles;
use anyhow::{Context, Result, ensure};
use std::fmt::Write;
use std::sync::Arc;

#[derive(Debug)]
struct Candidate {
    item: Item,
    material_index: u16,
    flags: u32,
    mask: u32,
}

#[derive(Default)]
struct Mode {
    near: Option<super::caster_ordinary::caster_spatial::Near>,
    survived: usize,
    first: Option<Candidate>,
    model_skips: usize,
    bounds: depth_bounds::Stats,
    material_skips: usize,
    flag_skips: usize,
    errors: usize,
    first_error: Option<String>,
}

// 00312E39..75 advances the execution cursor even when the new span is
// suppressed. This local copy never reserves bins or changes title TLS.
#[derive(Default)]
pub(super) struct Cursor {
    first: u32,
    previous: u32,
}

impl Cursor {
    fn advance(&mut self, blocks: u32) -> bool {
        self.first = self.first.wrapping_add(self.previous);
        let admitted = self.first.wrapping_add(blocks) < 0x1000;
        self.previous = if admitted { blocks } else { 0 };
        admitted
    }
}

struct StageCode {
    id: StageId,
    hash: u64,
}

struct MountedPass {
    ordinal: usize,
    vertex: StageCode,
    pixel: Option<StageCode>,
}

fn mounted_pass(technique: &SelectedTechnique, relative: u32) -> Result<MountedPass> {
    let effect = technique.effect();
    let ready = effect.readiness();
    let entry = ready.effects().iter().find(|e| e.ordinal == effect.effect_ordinal())
        .context("missing mounted tail effect")?;
    let pass = entry.pass(usize::from(technique.selector()), relative as usize)
        .context("missing mounted tail pass")?;
    let expected = technique.absolute_passes().nth(relative as usize).context("tail pass range")?;
    ensure!(pass.ordinal == expected, "mounted pass {} expected {expected}", pass.ordinal);
    let PassStages::Graphics { vertex, fragment, .. } = &pass.stages else {
        anyhow::bail!("tail pass {expected} is not graphics");
    };
    let code = |id: StageId, family: u8| -> Result<StageCode> {
        ensure!(id.family == family, "tail pass {expected} stage {id:?} expected family {family}");
        let input = sv_shader::fxdb::pass_stage_input(ready, &pass.stages, id)?;
        Ok(StageCode { id, hash: sv_shader::fnv1a64(input.code) })
    };
    Ok(MountedPass {
        ordinal: pass.ordinal,
        vertex: code(*vertex, 0)?,
        pixel: fragment.map(|id| code(id, 1)).transpose()?,
    })
}

pub(super) struct TailPass {
    pub(super) relative: u32,
    pub(super) material: Result<(MaterialPlan<Arc<EffectReadiness>>, Option<[u8; 80]>), Skip>,
    mounted: Result<MountedPass>,
    pub(super) bins: Option<Result<super::depth_bindings::ShadowBins>>,
}

pub(super) struct Execution {
    effect_ordinal: Option<usize>,
    pub(super) selection: Result<Option<SelectedTechnique>>,
    identity: Result<()>,
    // CS674 recording coverage alone cannot establish material identity.
    bank: Option<Result<()>>,
    pub(super) passes: Vec<TailPass>,
}

pub(super) struct TailHit {
    pub(super) item: Item,
    pub(super) first: u32,
    pub(super) blocks: u32,
    pub(super) execution: Option<Execution>,
}

pub(super) struct ExecutionPlan {
    profile: u8,
    pub(super) hits: Vec<TailHit>,
}

impl std::fmt::Display for ExecutionPlan {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "profile={} kind={} bins=[", self.profile, kind_0009b250(4))?;
        for hit in &self.hits {
            let item = hit.item;
            write!(
                out,
                " material={:x} index={} geometry={:x} first={} blocks={}",
                item.material, item.source_index, item.source_geometry, hit.first, hit.blocks
            )?;
            if let Some(exec) = &hit.execution {
                if let Some(ordinal) = exec.effect_ordinal {
                    write!(out, " effect={ordinal}")?;
                }
                match &exec.selection {
                    Ok(Some(t)) => write!(out, " selector={} passes={:?}", t.selector(), t.absolute_passes())?,
                    Ok(None) => out.write_str(" selector=miss")?,
                    Err(e) => write!(out, " selection_error={e:#}")?,
                }
                match &exec.identity {
                    Ok(()) => out.write_str(" capture=matched")?,
                    Err(e) => write!(out, " capture_error={e:#}")?,
                }
                match &exec.bank {
                    Some(Ok(())) => out.write_str(" CS674=recorded")?,
                    Some(Err(e)) => write!(out, " CS674_error={e:#}")?,
                    None => out.write_str(" CS674=empty")?,
                }
                for pass in &exec.passes {
                    write!(out, " relative={}", pass.relative)?;
                    match &pass.material {
                        Ok((plan, _)) => write!(out, " plan={} ops={}", plan.name, plan.ops.len())?,
                        Err(e) => write!(out, " material_error={} {}", e.reason.name(), e.detail)?,
                    }
                    match &pass.mounted {
                        Ok(stages) => {
                            let v = &stages.vertex;
                            write!(out, " pass={} VS={}-{}:{:016x}", stages.ordinal, v.id.family, v.id.ordinal, v.hash)?;
                            if let Some(p) = &stages.pixel {
                                write!(out, " PS={}-{}:{:016x}", p.id.family, p.id.ordinal, p.hash)?;
                            }
                        }
                        Err(e) => write!(out, " mounted_error={e:#}")?,
                    }
                    match &pass.bins {
                        Some(Ok(bins)) => write!(out, " {}", bins.describe())?,
                        Some(Err(e)) => write!(out, " bins_error={e:#}")?,
                        None => {}
                    }
                }
            } else {
                out.write_str(" suppressed=16")?;
            }
        }
        out.write_str(" ]")
    }
}

#[derive(Default)]
pub(super) struct Summary {
    prefix: Mode,
    tail: Mode,
    tail_setup: depth_setup::Setup,
    forwarded_mode4: usize,
    pub(super) carried: Option<std::collections::HashMap<usize, usize>>,
    shadow: bool,
    planes: Option<[[f32; 4]; 4]>,
    /// Alternate ranges with a populated TLS-A28h instance array: the planes
    /// of each model's composed current matrix (00316860 003170B8).
    model_planes: Option<std::collections::HashMap<usize, [[f32; 4]; 4]>>,
}

// 003129B7..003129C0 and 0031CD86..0031CD8E pass the returned mode on
// unless it is 16. Only the zero miss is proved to enter our kind-0 selector.
// The span stays mode 4 so its geometry ordinal never gets a prefix adjustment.
fn forward_mode4(
    decision: Option<depth_setup::Decision>,
    item: Item,
    forwarded: &mut usize,
    select: &mut impl FnMut(Item),
) {
    if matches!(decision, Some(depth_setup::Decision::Miss(0))) {
        *forwarded += 1;
        select(item);
    }
}

fn field(base: usize, offset: usize, size: usize) -> Result<usize> {
    ensure!(base != 0, "missing depth material base for +{offset:#x}");
    let address = base
        .checked_add(offset)
        .context("depth material field overflow")?;
    address
        .checked_add(size)
        .context("depth material range overflow")?;
    Ok(address)
}

fn pointer(mem: &dyn TitleMemory, base: usize, offset: usize) -> Result<usize> {
    let value = mem.u64_at(field(base, offset, 8)?)? as usize;
    ensure!(value != 0, "missing depth pointer at {base:#x}+{offset:#x}");
    Ok(value)
}

impl Summary {
    pub(super) fn set_spatial(&mut self, near: Option<super::caster_ordinary::caster_spatial::Near>) {
        self.tail.near = near;
    }

    #[cfg(test)]
    pub(super) fn capture(
        &mut self,
        mem: &dyn TitleMemory,
        proxy: usize,
        drawable: usize,
        view: u32,
        spans: &[Span],
    ) {
        self.capture_with(mem, proxy, drawable, view, spans, None, |_| {});
    }

    pub(super) fn shadow() -> Self {
        Self { shadow: true, ..Default::default() }
    }

    /// Classifier planes supplied by the caller instead of the proxy matrix.
    pub(super) fn set_planes(&mut self, planes: [[f32; 4]; 4]) {
        self.planes = Some(planes);
    }

    /// Per-model classifier planes; models absent from the map use `set_planes`.
    pub(super) fn set_model_planes(
        &mut self,
        planes: std::collections::HashMap<usize, [[f32; 4]; 4]>,
    ) {
        self.model_planes = Some(planes);
    }

    pub(super) fn capture_with(
        &mut self,
        mem: &dyn TitleMemory,
        proxy: usize,
        drawable: usize,
        view: u32,
        spans: &[Span],
        setup_profile: Option<(usize, u8)>,
        mut select: impl FnMut(Item),
    ) {
        let tls = crate::native_geometry::title_mem::guest_tls();
        let mut local = depth_bounds::ProxyPlanes::new(proxy);
        local.shadow = self.shadow;
        local.fixed = self.planes;
        for span in spans {
            if let Some(records) = &self.carried {
                let record = records[&span.model];
                if local.carried != Some(record) {
                    local = depth_bounds::ProxyPlanes::new(proxy);
                    local.shadow = self.shadow;
                    local.fixed = self.planes;
                    local.carried = Some(record);
                }
            }
            if let Some(planes) = &self.model_planes {
                local.fixed = planes.get(&span.model).copied().or(self.planes);
            }
            let mode = if span.mode == 4 {
                &mut self.tail
            } else {
                &mut self.prefix
            };
            let mut visit = |item: Item, force_zero: bool| match span.mode {
                0 => select(item),
                // 0031297E -> 00312A10 with mode zero returns zero at
                // 00312DEA on the spatial path with TLS -10D3h clear.
                4 if force_zero => {
                    self.forwarded_mode4 += 1;
                    select(item);
                }
                4 => {
                    if let Some((image, profile)) = setup_profile {
                        let decision = self.tail_setup.capture(mem, image, profile, item);
                        forward_mode4(decision, item, &mut self.forwarded_mode4, &mut select);
                    }
                }
                _ => {}
            };
            if let Err(error) = mode.scan(mem, proxy, drawable, view, span, tls, &mut local, &mut visit) {
                mode.errors += 1;
                mode.first_error
                    .get_or_insert_with(|| format!("model={:#x} {error:#}", span.model));
            }
        }
    }

    pub(super) fn complete_caster(&self) -> bool {
        self.prefix.errors == 0 && self.tail.errors == 0
            && self.tail.survived == self.forwarded_mode4
    }

    // The native list owns the Prepare flag and reservation count. With title
    // TLS untouched, execution hits identify the same column-16 candidates.
    pub(super) fn capture_hits(&self) -> Option<&[(Item, u32)]> {
        (self.prefix.errors == 0 && self.tail.errors == 0 && self.tail_setup.resolved_for_capture())
            .then_some(&self.tail_setup.execution)
    }

    // At 003129A4 the tail enters 00312A10 before selecting its draw mode.
    // Only earlier packets are independent of that missing execution. Each surviving
    // tail item contributes at most one decision, or was forwarded directly.
    pub(super) fn pending_execution_tail(&self, spans: &[Span]) -> Option<usize> {
        let split = spans.iter().position(|s| s.mode != 0)?;
        (split > 0
            && spans[split..].iter().all(|s| s.mode == 4)
            && self.prefix.survived > 0
            && self.prefix.errors == 0
            && self.tail.errors == 0
            && self.forwarded_mode4 == 0
            && self.tail.survived > 0
            && self.tail.survived == self.tail_setup.execution.len())
            .then_some(self.tail.survived)
    }

    pub(super) fn execution_plan(
        &self,
        mem: &dyn TitleMemory,
        cursor: &mut Cursor,
        image: usize,
        profile: u8,
        mut verify: impl FnMut(Item, &AdmittedProfileKeys, u32, u32) -> Result<()>,
        mut check_bank: impl FnMut(u32, u32) -> Result<()>,
    ) -> ExecutionPlan {
        let mut hits = Vec::with_capacity(self.tail_setup.execution.len());
        for &(item, blocks) in &self.tail_setup.execution {
            let execution = cursor.advance(blocks).then(|| {
                // 003129DB -> 0009B284 adds eight to mode four. No fallback.
                let keys = pointer(mem, item.material, 0)
                    .and_then(|effect| owned_world_profiles(image, effect));
                let effect_ordinal = keys.as_ref().ok().map(|k| k.effect().effect_ordinal());
                let identity = match &keys {
                    Ok(k) => verify(item, k, cursor.first, blocks),
                    Err(_) => Err(anyhow::anyhow!("no current effect publication")),
                };
                let selection = keys.and_then(|k| {
                    Ok(k.select(
                        k.effect(),
                        TechniqueProfiles::current_only(ProfileId(profile)),
                        kind_0009b250(4),
                    )?)
                });
                let bank = (blocks != 0).then(|| check_bank(cursor.first, blocks));
                let mut passes = Vec::new();
                if let (Ok(()), Some(Ok(())), Ok(Some(technique))) = (&identity, &bank, &selection) {
                    for relative in 0..u32::from(technique.pass_count()) {
                        let material = super::depth_techniques::validated_plan(
                            true, mem, item.material, technique, relative,
                        );
                        let bins = material.as_ref().ok().map(|(plan, _)| {
                            super::depth_bindings::shadow_bins(
                                plan, technique.selector(), relative, cursor.first, blocks,
                                super::depth_mesh::shadow_geometry(
                                    mem, item, crate::native_geometry::title_mem::guest_tls(),
                                ),
                                item.material,
                            )
                        });
                        passes.push(TailPass {
                            relative,
                            material,
                            mounted: mounted_pass(technique, relative),
                            bins,
                        });
                    }
                }
                Execution { effect_ordinal, selection, identity, bank, passes }
            });
            hits.push(TailHit { item, first: cursor.first, blocks, execution });
        }
        ExecutionPlan { profile, hits }
    }

    pub(super) fn describe(&self, line: &mut String) {
        line.push_str(
            " execute_material_candidates assuming selector=3/all-models no overrides or other callbacks, bounds from proxy-local planes",
        );
        for (label, mode) in [
            ("mode0->0009B250", &self.prefix),
            ("mode4->00312A10", &self.tail),
        ] {
            let _ = write!(
                line,
                " {label} survived={} skipped_model/material/flags={}/{}/{} errors={}",
                mode.survived, mode.model_skips, mode.material_skips, mode.flag_skips, mode.errors,
            );
            mode.bounds.describe(line);
            if let Some(first) = &mode.first {
                let _ = write!(
                    line,
                    " first(model={:#x} material={:#x} material_index={} geometry={:#x} index={} output={} flags={:#x} mask={:#x})",
                    first.item.model,
                    first.item.material,
                    first.material_index,
                    first.item.source_geometry,
                    first.item.source_index,
                    first.item.output_index,
                    first.flags,
                    first.mask,
                );
            }
            if let Some(error) = &mode.first_error {
                let _ = write!(line, " first_error={error}");
            }
        }
        self.tail_setup.describe(line);
        let _ = write!(line, " forwarded_mode4_to_0={}", self.forwarded_mode4);
    }
}

impl Mode {
    fn scan(
        &mut self,
        mem: &dyn TitleMemory,
        proxy: usize,
        drawable: usize,
        view: u32,
        span: &Span,
        tls: Option<usize>,
        local: &mut depth_bounds::ProxyPlanes,
        visit: &mut impl FnMut(Item, bool),
    ) -> Result<()> {
        let model = span.model;
        let model_mask = mem.u8_at(field(model, 0x34, 1)?)?;
        if u32::from(model_mask) & (view >> 8) == 0 {
            self.model_skips += usize::from(span.end - span.start);
            return Ok(());
        }
        let bounds = self.bounds.model(mem, tls, model, local)?;
        if matches!(bounds, depth_bounds::Selection::Reject) {
            return Ok(());
        }
        let total = mem.u16_at(field(model, 0x36, 2)?)?;
        ensure!(span.end <= total, "depth span exceeds model geometry count");
        let geometries = pointer(mem, model, 8)?;
        let mut mapping = None;
        for index in span.start..span.end {
            let i = usize::from(index);
            let geometry = pointer(mem, geometries, 8 * i)?;
            // 00312805 rejects multi-geometry entries before any material lookup.
            let flags = mem.u32_at(field(geometry, 0x30, 4)?)?;
            if total > 1 && flags & 0xc0 == 0x40 {
                self.flag_skips += 1;
                continue;
            }
            // 00312834 runs only for a partially classified multi-geometry model.
            if total > 1 && !bounds.accepts(mem, i, &mut self.bounds)? {
                continue;
            }
            let (indices, materials) = match mapping {
                Some(pair) => pair,
                None => {
                    let indices = pointer(mem, model, 0x20)?;
                    let group = pointer(mem, drawable, 0x10)?;
                    let materials = pointer(mem, group, 0x10)?;
                    mapping = Some((indices, materials));
                    (indices, materials)
                }
            };
            let material_index = mem.u16_at(field(indices, 2 * i, 2)?)?;
            let material = pointer(mem, materials, 8 * usize::from(material_index))?;
            let mask = mem.u32_at(field(material, 0x3c, 4)?)?;
            let common = view & mask;
            if common < 256 || common & 0xff == 0 {
                self.material_skips += 1;
                continue;
            }

            // 0031299B advances only the multi-geometry prefix. The mode 4
            // setup-miss path at 003129C0 retains the original index.
            let (force_zero, advance_flagged) = if let Some(near) = &self.near {
                near.geometry(mem, material_index, model, index, material)?
            } else {
                (false, span.mode != 4)
            };
            let advance = total > 1 && advance_flagged && flags & 0xc0 == 0x80;
            let item = Item {
                proxy,
                drawable,
                model,
                material,
                source_geometry: geometry,
                source_index: index,
                output_index: u32::from(index) + u32::from(advance),
            };
            self.survived += 1;
            visit(item, force_zero);
            self.first.get_or_insert(Candidate {
                item,
                material_index,
                flags,
                mask,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const DRAW: usize = 0x10000;
    const MODEL: usize = 0x20000;
    const GEO: usize = 0x30000;
    const MAT: usize = 0x40000;

    fn expected_item(source_index: u16, output_index: u32) -> Item {
        let offset = usize::from(source_index) * 256;
        Item {
            proxy: 0x90000,
            drawable: DRAW,
            model: MODEL,
            material: MAT + offset,
            source_geometry: GEO + offset,
            source_index,
            output_index,
        }
    }

    fn fixture(total: u16) -> Result<FakeMemory> {
        let mut m = FakeMemory::default();
        m.put_u64(DRAW + 0x10, 0x11000)?;
        m.put_u64(0x11010, 0x12000)?;
        m.put_u64(MODEL + 8, 0x21000)?;
        m.put_u64(MODEL + 0x20, 0x22000)?;
        m.put_u8(MODEL + 0x34, 2)?;
        m.write(MODEL + 0x36, &total.to_le_bytes())?;
        for i in 0..total {
            let slot = usize::from(i);
            let material_index = total - i;
            m.put_u64(0x21000 + 8 * slot, (GEO + 256 * slot) as u64)?;
            m.write(0x22000 + 2 * slot, &material_index.to_le_bytes())?;
            m.put_u64(
                0x12000 + 8 * usize::from(material_index),
                (MAT + 256 * slot) as u64,
            )?;
            m.put_u32(MAT + 256 * slot + 0x3c, 0x201)?;
        }
        Ok(m)
    }

    fn span(start: u16, end: u16, mode: u32) -> Span {
        Span {
            model: MODEL,
            start,
            end,
            mode,
        }
    }

    #[test]
    fn partial_model_bounds_filter_only_nonexcluded_multi_geometry() -> Result<()> {
        const TLS: usize = 0x60000;
        const PLANES: usize = 0x70000;
        const BOUNDS: usize = 0x80000;
        for total in [1, 3] {
            let mut m = fixture(total)?;
            m.put_u64(TLS - 4808, m.g(0x002e_1f30) as u64)?;
            m.put_u64(TLS - 32, PLANES as u64)?;
            const PROXY: usize = 0x90000;
            let mut local = depth_bounds::ProxyPlanes::new(PROXY);
            for axis in 0..3 {
                m.put_f32(PROXY + 0x40 + axis * 20, 1.)?;
            }
            m.put_f32(PLANES + 0x5c0, 1.0)?;
            m.put_u64(MODEL + 0x18, BOUNDS as u64)?;
            m.put_f32(BOUNDS, -1.0)?;
            m.put_f32(BOUNDS + 16, 1.0)?;
            m.put_u32(GEO + 0x30, 0x40)?;
            for i in [1, 2] {
                m.put_f32(BOUNDS + 32 * i, -3.0)?;
                m.put_f32(BOUNDS + 32 * i + 16, -2.0)?;
            }
            let mut mode = Mode::default();
            mode.scan(&m, PROXY, DRAW, 0x201, &span(0, total, 0), Some(TLS), &mut local, &mut |_, _| {})?;
            assert_eq!(mode.bounds.models, [0, 1, 0]);
            assert_eq!(mode.survived, 1);
            if total == 1 {
                assert_eq!(mode.bounds.indices, [0; 3]);
            } else {
                assert_eq!(mode.flag_skips, 1);
                assert_eq!(mode.bounds.indices, [1, 0, 1]);
                assert_eq!(mode.first.unwrap().item.source_index, 2);
            }
            // Fully inside disables every per-index test.
            m.put_f32(BOUNDS, 0.0)?;
            let mut inside = Mode::default();
            inside.scan(&m, PROXY, DRAW, 0x201, &span(0, total, 0), Some(TLS), &mut local, &mut |_, _| {})?;
            assert_eq!(inside.bounds.models, [0, 0, 1]);
            assert_eq!(inside.bounds.indices, [0; 3]);
            // Rejection precedes all geometry and material reads.
            m.put_f32(BOUNDS, -2.0)?;
            m.put_f32(BOUNDS + 16, -1.0)?;
            m.put_u64(MODEL + 8, 0)?;
            let mut outside = Mode::default();
            outside.scan(&m, PROXY, DRAW, 0x201, &span(0, total, 0), Some(TLS), &mut local, &mut |_, _| {})?;
            assert_eq!(outside.bounds.models, [1, 0, 0]);
            assert_eq!(outside.survived, 0);
        }
        Ok(())
    }

    #[test]
    fn only_zero_setup_miss_forwards_the_original_tail_material() -> Result<()> {
        use depth_setup::Decision::*;
        for total in [1, 2] {
            let mut m = fixture(total)?;
            let index = total - 1;
            let offset = usize::from(index) * 256;
            m.put_u32(GEO + offset + 0x30, 0x80)?;
            let mut mode = Mode::default();
            let mut forwarded = 0;
            let mut selected = Vec::new();
            mode.scan(
                &m,
                0x90000,
                DRAW,
                0x201,
                &span(index, total, 4),
                None,
                &mut depth_bounds::ProxyPlanes::new(0x90000),
                &mut |item, _| {
                    for decision in [
                        None,
                        Some(NoWrapper(4)),
                        Some(NoWrapper(16)),
                        Some(Miss(16)),
                        Some(Miss(32)),
                        Some(ExecutionRequired(0)),
                        Some(ReservationRequired(0)),
                        Some(Suppressed(1)),
                        Some(Miss(0)),
                    ] {
                        let expected = usize::from(matches!(decision, Some(Miss(0))));
                        forward_mode4(decision, item, &mut forwarded, &mut |m| selected.push(m));
                        assert_eq!(forwarded, expected);
                    }
                },
            )?;
            assert_eq!(forwarded, 1);
            assert_eq!(selected, [expected_item(index, u32::from(index))]);
            assert_eq!(mode.first.unwrap().item.output_index, u32::from(index));
        }
        Ok(())
    }

    #[test]
    fn execution_tail_preserves_only_an_independent_prefix() {
        use depth_setup::Decision;
        let mut summary = Summary::default();
        let spans = [span(0, 11, 0), span(11, 14, 4)];
        summary.prefix.survived = 11;
        summary.tail.survived = 3;
        for i in 11..14 {
            summary.tail_setup.observe(expected_item(i, i.into()), &Decision::ExecutionRequired(1));
        }
        assert_eq!(summary.pending_execution_tail(&spans), Some(3));
        assert!(!summary.complete_caster());
        assert_eq!(summary.pending_execution_tail(&[span(0, 1, 4), span(1, 2, 0)]), None);
        assert_eq!(summary.pending_execution_tail(&[span(0, 1, 0), span(1, 2, 4), span(2, 3, 0)]), None);
        summary.prefix.errors = 1;
        assert_eq!(summary.pending_execution_tail(&spans), None);
        summary.prefix.errors = 0;
        summary.tail.errors = 1;
        assert_eq!(summary.pending_execution_tail(&spans), None);
        summary.tail.errors = 0;
        summary.prefix.survived = 0;
        assert_eq!(summary.pending_execution_tail(&spans), None);
        summary.prefix.survived = 11;
        summary.tail.survived += 1;
        summary.tail_setup.observe(expected_item(14, 14), &Decision::ReservationRequired(1));
        assert_eq!(summary.pending_execution_tail(&spans), None);
    }

    #[test]
    fn execution_cursor_wraps_both_additions() {
        let mut cursor = Cursor { first: u32::MAX, previous: 2 };
        assert!(cursor.advance(4094));
        assert_eq!(cursor.first, 1);
        let mut cursor = Cursor { first: u32::MAX, previous: 0 };
        assert!(cursor.advance(2));
        assert_eq!(cursor.first, u32::MAX);
        assert!(cursor.advance(1));
        assert_eq!(cursor.first, 1);
    }

    #[test]
    fn execution_plan_checks_every_admitted_bank_despite_material_errors() {
        let mem = FakeMemory::default();
        let mut cursor = Cursor { first: 4089, previous: 2 };
        let mut summary = Summary::default();
        for (i, blocks) in [(7, 2), (8, 3), (9, 2), (10, 0)] {
            summary.tail_setup.observe(expected_item(i, i.into()), &depth_setup::Decision::ExecutionRequired(blocks));
        }
        let mut checked = Vec::new();
        let plan = summary.execution_plan(&mem, &mut cursor, 0, 10, |_, _, _, _| Ok(()), |first, blocks| {
            checked.push((first, blocks));
            ensure!(first != 4091, "missing receipt");
            Ok(())
        });
        assert_eq!(checked, [(4091, 2), (4093, 2)]);
        assert_eq!(plan.hits[1].first, 4093);
        assert!(plan.hits[1].execution.is_none()); // 4096 suppressed and previous count reset
        assert_eq!(plan.hits[2].first, 4093);
        assert_eq!(plan.hits[2].item.source_index, 9);
        let first = plan.hits[0].execution.as_ref().unwrap();
        assert!(first.selection.is_err() && first.bank.as_ref().unwrap().is_err());
        assert!(plan.hits[2].execution.as_ref().unwrap().bank.as_ref().unwrap().is_ok());
        assert_eq!(plan.hits[3].first, 4095);
        assert!(plan.hits[3].execution.as_ref().unwrap().bank.is_none());
        assert_eq!((cursor.first, cursor.previous), (4095, 0));
    }

    #[test]
    fn execution_cursor_is_shared_by_proxies_but_not_lists() {
        let mem = FakeMemory::default();
        let mut cursor = Cursor::default();
        let mut summary = Summary::default();
        summary.tail_setup.observe(expected_item(1, 1), &depth_setup::Decision::ExecutionRequired(3));
        let plan = |cursor: &mut Cursor| summary.execution_plan(
            &mem, cursor, 0, 10, |_, _, _, _| Ok(()), |_, _| Ok(())
        );
        assert_eq!(plan(&mut cursor).hits[0].first, 0);
        assert_eq!(plan(&mut cursor).hits[0].first, 3);
        assert_eq!(plan(&mut Cursor::default()).hits[0].first, 0);
    }

    #[test]
    fn missing_setup_profile_leaves_only_surviving_mode_zero_candidates() -> Result<()> {
        let mut m = fixture(4)?;
        m.put_u32(GEO + 0x30, 0x40)?;
        m.put_u32(MAT + 0x13c, 0x202)?;
        let mut summary = Summary::default();
        let mut selected = Vec::new();
        summary.capture_with(&m, 0x90000, DRAW, 0x201, &[span(0, 3, 0), span(3, 4, 4)], None, |m| selected.push(m));
        assert_eq!(selected, [expected_item(2, 2)]);
        assert_eq!((summary.prefix.survived, summary.tail.survived), (1, 1));
        Ok(())
    }

    #[test]
    fn multi_geometry_routes_split_flags_and_masks() -> Result<()> {
        let mut m = fixture(5)?;
        m.put_u32(GEO + 0x30, 0x40)?;
        m.put_u32(MAT + 0x13c, 0x202)?;
        m.put_u32(MAT + 0x23c, 0x101)?;
        m.put_u32(GEO + 0x330, 0x80)?;
        m.put_u32(GEO + 0x430, 0x80)?;
        let mut summary = Summary::default();
        let mut selected = Vec::new();
        summary.capture_with(
            &m, 0x90000, DRAW, 0x201, &[span(0, 4, 0), span(4, 5, 4)], None,
            |item| selected.push(item),
        );
        assert_eq!(selected, [expected_item(3, 4)]);
        let prefix = summary.prefix;
        assert_eq!(
            (prefix.survived, prefix.material_skips, prefix.flag_skips),
            (1, 2, 1)
        );
        let first = prefix.first.unwrap();
        assert_eq!(
            (first.item.source_geometry, first.item.material, first.material_index),
            (GEO + 0x300, MAT + 0x300, 2)
        );
        assert_eq!((first.item.source_index, first.item.output_index), (3, 4));
        let tail = summary.tail.first.unwrap();
        assert_eq!((tail.item.source_index, tail.item.output_index), (4, 4));
        Ok(())
    }

    #[test]
    fn excluded_geometry_needs_no_material_mapping() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(MODEL + 0x34, 2)?;
        m.write(MODEL + 0x36, &2u16.to_le_bytes())?;
        m.put_u64(MODEL + 8, 0x21000)?;
        m.put_u64(0x21000, GEO as u64)?;
        m.put_u32(GEO + 0x30, 0x40)?;
        let mut summary = Summary::default();
        summary.capture(&m, 0x90000, DRAW, 0x201, &[span(0, 1, 0)]);
        assert_eq!(summary.prefix.flag_skips, 1);
        assert_eq!(summary.prefix.errors, 0);
        assert_eq!(summary.prefix.survived, 0);
        Ok(())
    }

    #[test]
    fn single_geometry_ignores_skip_and_advance_flags() -> Result<()> {
        let mut m = fixture(1)?;
        for flags in [0x40, 0x80] {
            m.put_u32(GEO + 0x30, flags)?;
            let mut summary = Summary::default();
            summary.capture(&m, 0x90000, DRAW, 0x201, &[span(0, 1, 0)]);
            assert_eq!(summary.prefix.first.unwrap().item.output_index, 0);
        }
        Ok(())
    }

    #[test]
    fn model_mask_gates_pointer_reads_and_bad_links_are_diagnostic_only() -> Result<()> {
        let m = fixture(2)?;
        let mut summary = Summary::default();
        summary.capture(&m, 0x90000, usize::MAX, 0x101, &[span(0, 2, 0)]);
        assert_eq!((summary.prefix.model_skips, summary.prefix.errors), (2, 0));
        summary.capture(&m, 0x90000, usize::MAX, 0x201, &[span(0, 2, 0), span(0, 2, 4)]);
        assert_eq!((summary.prefix.errors, summary.tail.errors), (1, 1));
        Ok(())
    }
}
