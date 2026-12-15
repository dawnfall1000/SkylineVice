//! Job 65, 0009BB00..000A6E95. Resolve engine identities after the model
//! output remap. A successful join retains leases only, never a recorded draw.
use super::depth_item::Item;
use crate::native_geometry::{
    mesh_draw, model_items,
    title_mem::{TitleMemory, guest_tls, tls},
    vis_mode,
    world_material::MaterialPlan,
};
use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};
use anyhow::{Context, Result, bail, ensure};
use mesh_draw::MeshletHeader;
use std::{collections::BTreeMap, fmt::Write, sync::Arc};
use sv_prim::startup_prim_rawview::{self as raw, RootBacking};
use sv_prim::startup_rawview_pool::{PlacedViewSnapshot, placed_view_snapshot};
use sv_prim::startup_reader_chokes::NativeBinding;

pub(crate) struct MeshInputs {
    pub(crate) geometry: usize,
    pub(crate) vertex_root: usize,
    pub(crate) vertex_bytes: u64,
    pub(crate) vertex: RootBacking,
    pub(crate) wrapper: usize,
    /// Wrapper blocks, not a mesh shader workgroup count.
    pub(crate) blocks: u32,
    pub(crate) meshlet_root: usize,
    pub(crate) meshlet_view: usize,
    pub(crate) meshlet: NativeBinding,
    pub(crate) meshlet_generation: u64,
    pub(crate) meshlet_range: u64,
    pub(crate) header: MeshletHeader,
    pub(crate) vertex_stage: StageId,
    pub(crate) fragment_stage: Option<StageId>,
    pub(crate) lane: u8,
    pub(crate) visibility: u32,
}

#[derive(Debug, PartialEq)]
enum Route {
    PathA(usize),
    Geometry(usize),
}

/// The alternate-draw global 0E381C58: with model flag `+0x31 & 0x80` it gates the
/// `SetFrameContextModelIndex` 002C7580 pre-call (0009B250 000AA639, 002DD29A..AF).
pub(super) const ALTERNATE_DRAW: u32 = 0x0E38_1C58;

/// 0009B250 / 002DD29A..AF gate: `model+0x31 & 0x80 && [0E381C58] != 0`. When it holds stock
/// calls 002C7580(itemIndex) and continues to the normal geometry selection (000AA649
/// `jmp 0009BB22`, 002DF13E `jmp 002DD2B5`); the draw is not replaced.
pub(super) fn needs_model_precall(mem: &dyn TitleMemory, model: usize) -> Result<bool> {
    ensure!(model != 0, "missing depth model");
    let flags = model
        .checked_add(0x31)
        .with_context(|| format!("model flag address overflow at {model:#x}"))?;
    Ok(mem.u8_at(flags)? & 0x80 != 0 && mem.global_ptr(ALTERNATE_DRAW)? != 0)
}

/// Runs the gated 002C7580 pre-call for one draw, in draw order on the recording thread:
/// the frame-context u32 store `index` at +0x5C (`native_renderer_context`). Returns whether
/// the gate held. Without guest TLS the draw is refused by name (stock writes thread rows).
pub(super) fn model_precall(
    mem: &dyn TitleMemory,
    image: usize,
    model: usize,
    index: u32,
    tls: Option<usize>,
) -> Result<bool> {
    if !needs_model_precall(mem, model)? {
        return Ok(false);
    }
    let tls = tls.with_context(|| {
        format!("model {model:#x} index {index}: 002C7580 pre-call needs the recording thread's guest TLS")
    })?;
    let cells = crate::native_renderer_context::CameraCells::from_image(image);
    // SAFETY: `tls` is the guest TLS of the title thread running this walk; the cells are the
    // mapped title image's frame-context globals, written at the stock program point.
    unsafe { crate::native_renderer_context::set_frame_context_model_index(&cells, tls, index) };
    Ok(true)
}

fn route(mem: &dyn TitleMemory, model: usize, index: u32, tls: Option<usize>) -> Result<Route> {
    ensure!(model != 0, "missing depth model");
    // 0009BB22..34 indexes the emitted geometry, not the source geometry.
    let count = mem.u16_at(model + 0x36)?;
    ensure!(
        index < u32::from(count),
        "output {index} outside model count {count}"
    );
    let array = mem.u64_at(model + 8)? as usize;
    ensure!(array != 0, "missing geometry array");
    let geometry = mem.u64_at(array + 8 * index as usize)? as usize;
    ensure!(geometry != 0, "null output geometry {index}");
    if mem.u64_at(geometry + 0x38)? != 0 {
        let cell = tls
            .and_then(|t| t.checked_sub(0xa78))
            .context("missing Path A TLS")?;
        if mem.u64_at(cell)? != 0 && mem.u8_at(mem.global(0x0E38_3C98))? == 1 {
            return Ok(Route::PathA(geometry));
        }
    }
    Ok(Route::Geometry(geometry))
}

/// 0009BB00..76 selects the draw geometry after the material's source lookup. Selection only:
/// the gated 002C7580 store belongs to the recording point ([`model_precall`]), not to planning.
pub(super) fn shadow_geometry(
    mem: &dyn TitleMemory,
    item: Item,
    tls: Option<usize>,
) -> Result<usize> {
    match route(mem, item.model, item.output_index, tls)? {
        Route::Geometry(geometry) => Ok(geometry),
        Route::PathA(geometry) => bail!("shadow geometry {geometry:#x} requires Path A"),
    }
}

fn visibility(mem: &dyn TitleMemory, tls: Option<usize>) -> Result<(u8, u32)> {
    let cell = tls
        .and_then(|t| t.checked_sub(tls::LANE))
        .context("missing visibility TLS")?;
    let lane = mem.u8_at(cell)?;
    // Read the actual table, not the mode-0 policy used by the direct renderer.
    ensure!(
        usize::from(lane) < vis_mode::LANES,
        "visibility lane {lane} outside table"
    );
    Ok((
        lane,
        mem.u32_at(mem.global(vis_mode::VISIBILITY_MODE_TABLE) + 4 * usize::from(lane))?,
    ))
}

fn extent(mem: &dyn TitleMemory, root: usize) -> Result<u64> {
    ensure!(root != 0, "null vertex root");
    let count = mem.u32_at(root + 8)?;
    let stride = mem.u16_at(root + 0xc)? & 0xfff;
    let bytes = u64::from(count) * u64::from(stride);
    ensure!(
        bytes != 0,
        "empty vertex extent count={count} stride={stride}"
    );
    Ok(bytes)
}

fn vertex_input(
    mem: &dyn TitleMemory,
    image: usize,
    geometry: usize,
) -> Result<(usize, u64, RootBacking)> {
    let root = mem.u64_at(geometry + 8)? as usize;
    let bytes = extent(mem, root).with_context(|| format!("vertex root={root:#x}"))?;
    let backing = raw::resolve_root(image, root)?
        .with_context(|| format!("unowned vertex root={root:#x} bytes={bytes}"))?;
    ensure!(
        bytes <= backing.size && backing.base.checked_add(bytes).is_some(),
        "vertex root={root:#x} bytes={bytes} exceeds backing base={} size={}",
        backing.base,
        backing.size
    );
    Ok((root, bytes, backing))
}

fn checked_header(root: usize, owner: usize, bytes: &[u8], range: u64) -> Result<MeshletHeader> {
    ensure!(
        owner == root,
        "placed meshlet owner={owner:#x} expected={root:#x}"
    );
    let header = MeshletHeader::decode(bytes)?;
    ensure!(
        header.data_base() <= range,
        "meshlet header {header:?} record end={} exceeds range={range}",
        header.data_base()
    );
    Ok(header)
}

fn meshlet_input(
    mem: &dyn TitleMemory,
    image: usize,
    geometry: usize,
    wrapper: usize,
) -> Result<(usize, PlacedViewSnapshot, MeshletHeader)> {
    // 000A517F binds the +28h auxiliary view placed by 01357CF0. Its
    // CPU prefix and descriptor lease come from the same pool generation.
    let root = mem.u64_at(wrapper)? as usize;
    let view = mesh_draw::meshlet_buffer_object(mem, geometry)
        .with_context(|| format!("meshlet root={root:#x}"))?;
    let snapshot = placed_view_snapshot(image, view)
        .with_context(|| format!("meshlet root={root:#x} view={view:#x}"))?
        .with_context(|| format!("missing placed meshlet root={root:#x} view={view:#x}"))?;
    let header = checked_header(root, snapshot.root, &snapshot.bytes, snapshot.range)
        .with_context(|| {
            format!(
                "meshlet view={view:#x} generation={} range={}",
                snapshot.generation, snapshot.range
            )
        })?;
    Ok((view, snapshot, header))
}

#[derive(Default)]
pub(crate) struct MeshStats {
    routes: BTreeMap<&'static str, usize>,
    stages: BTreeMap<(u8, u32), usize>,
    modes: BTreeMap<u32, usize>,
    first: BTreeMap<&'static str, String>,
    errors: usize,
}

impl MeshStats {
    fn note(&mut self, route: &'static str, evidence: impl FnOnce() -> String) {
        *self.routes.entry(route).or_default() += 1;
        self.first.entry(route).or_insert_with(evidence);
    }

    pub(crate) fn acquire(
        &mut self,
        mem: &dyn TitleMemory,
        item: Item,
        plan: &MaterialPlan<Arc<EffectReadiness>>,
    ) -> Option<MeshInputs> {
        match self.join(mem, item, plan) {
            Ok(result) => result,
            Err(error) => {
                self.errors += 1;
                self.note("error", || {
                    format!(
                        "model={:#x} source={:#x} index={} {} pass={}: {error:#}",
                        item.model,
                        item.source_geometry,
                        item.output_index,
                        plan.name,
                        plan.pass_ordinal
                    )
                });
                None
            }
        }
    }

    fn join(
        &mut self,
        mem: &dyn TitleMemory,
        item: Item,
        plan: &MaterialPlan<Arc<EffectReadiness>>,
    ) -> Result<Option<MeshInputs>> {
        let tls = guest_tls();
        // 000AA639: the gated pre-call runs first, then 0009BB22 selects the model's geometry.
        match model_precall(mem, plan.image, item.model, item.output_index, tls) {
            Ok(false) => {}
            Ok(true) => self.note("model_precall", || {
                format!("model={:#x} index={}", item.model, item.output_index)
            }),
            Err(error) => {
                self.errors += 1;
                self.note("model_precall_refused", || format!("{error:#}"));
                return Ok(None);
            }
        }
        let geometry = match route(mem, item.model, item.output_index, tls)? {
            Route::PathA(geometry) => {
                self.note("path_a", || format!("geometry={geometry:#x}"));
                return Ok(None);
            }
            Route::Geometry(g) => g,
        };
        let ready = &plan.readiness;
        let effect = ready
            .effect(plan.name)
            .filter(|e| e.ordinal == plan.effect_ordinal)
            .context("missing depth effect")?;
        let pass = effect
            .passes
            .get(plan.pass_ordinal)
            .filter(|p| p.ordinal == plan.pass_ordinal)
            .context("missing depth pass")?;
        let PassStages::Graphics {
            vertex, fragment, ..
        } = &pass.stages
        else {
            bail!("non-graphics depth pass")
        };
        *self
            .stages
            .entry((vertex.family, vertex.ordinal))
            .or_default() += 1;
        let stage = ready.stage(*vertex).context("missing depth vertex stage")?;
        let metadata = ready
            .catalog()
            .bytes()
            .get(stage.metadata.clone())
            .context("vertex metadata span")?;
        let flags = *metadata.get(15).context("short vertex metadata")?;
        if flags & 3 != 3 {
            self.note("classic", || {
                format!("geometry={geometry:#x} vs={vertex:?} flags={flags:#x}")
            });
            return Ok(None);
        }
        let wrapper = mem.u64_at(geometry + 0x40)? as usize;
        if wrapper == 0 {
            self.note("no_wrapper", || {
                format!("geometry={geometry:#x} vs={vertex:?}")
            });
            return Ok(None);
        }
        let input = sv_shader::fxdb::pass_stage_input(ready, &pass.stages, *vertex)?;
        if !sv_shader::ngg::is_fast_launch(&input) {
            self.note("not_fast_launch", || {
                format!("geometry={geometry:#x} vs={vertex:?}")
            });
            return Ok(None);
        }
        let blocks = model_items::meshlet_groups(mem.u32_at(wrapper + 8)?);
        self.note("fast_launch",||format!("model={:#x} source={:#x} output={} geometry={geometry:#x} wrapper={wrapper:#x} blocks={blocks} vs={vertex:?}",
            item.model,item.source_geometry,item.output_index));
        // Probe independently. A missing vertex owner must not hide a missing meshlet view.
        let vb = vertex_input(mem, plan.image, geometry);
        let mesh = meshlet_input(mem, plan.image, geometry, wrapper);
        if let Err(error) = &vb {
            self.errors += 1;
            self.note("vertex_miss", || {
                format!("geometry={geometry:#x} {error:#}")
            });
        }
        if let Err(error) = &mesh {
            self.errors += 1;
            self.note("meshlet_miss", || format!("wrapper={wrapper:#x} {error:#}"));
        }
        let (lane, mode) = match visibility(mem, tls) {
            Ok(v) => v,
            Err(error) => {
                self.errors += 1;
                self.note("visibility_unavailable", || format!("{error:#}"));
                return Ok(None);
            }
        };
        *self.modes.entry(mode).or_default() += 1;
        if mode != 0 {
            self.note("visibility_nonzero", || {
                format!("lane={lane} mode={mode:#x} geometry={geometry:#x}")
            });
            return Ok(None);
        }
        let (Ok((vertex_root, vertex_bytes, vertex_backing)), Ok((meshlet_view, snapshot, header))) =
            (vb, mesh)
        else {
            return Ok(None);
        };
        let inputs = MeshInputs {
            geometry,
            vertex_root,
            vertex_bytes,
            vertex: vertex_backing,
            wrapper,
            blocks,
            meshlet_root: snapshot.root,
            meshlet_view,
            meshlet: snapshot.binding,
            meshlet_generation: snapshot.generation,
            meshlet_range: snapshot.range,
            header,
            vertex_stage: *vertex,
            fragment_stage: *fragment,
            lane,
            visibility: mode,
        };
        self.note("ready",||format!(
            "geometry={:#x} vs={:?} ps={:?} lane={} visibility={} vertex={:#x} base={} bytes={} gen={} wrapper={:#x} blocks={} meshlet={:#x} view={:#x} range={} generation={} header={:?}",
            inputs.geometry,inputs.vertex_stage,inputs.fragment_stage,inputs.lane,inputs.visibility,
            inputs.vertex_root,inputs.vertex.base,inputs.vertex_bytes,inputs.vertex.generation,
            inputs.wrapper,inputs.blocks,inputs.meshlet_root,inputs.meshlet_view,
            inputs.meshlet_range,inputs.meshlet_generation,inputs.header));
        Ok(Some(inputs))
    }

    pub(crate) fn describe(&self, line: &mut String) {
        let _ = write!(
            line,
            " depth_mesh routes={:?} vertex_stages={:?} visibility={:?} errors={} first={:?}",
            self.routes, self.stages, self.modes, self.errors, self.first
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn placed_meshlet_requires_the_wrapper_root() {
        assert!(checked_header(0x10000, 0x20000, &[0; 8], 12).is_err());
    }

    #[test]
    fn placed_meshlet_record_array_must_fit_the_view() -> Result<()> {
        let bytes = [2, 0, 0xfe, 0xff, 5, 0, 0, 0];
        let end = 12 + 2 * 16;
        let header = checked_header(1, 1, &bytes, end)?;
        assert_eq!((header.count, header.vertex_index_dwords), (2, 5));
        assert!(checked_header(1, 1, &bytes, end - 1).is_err());
        assert!(checked_header(1, 1, &bytes[..7], end).is_err());
        Ok(())
    }

    #[test]
    fn precall_gate_keeps_the_normal_geometry_and_path_a_is_separate() -> Result<()> {
        let mut mem = FakeMemory::default();
        let model = 0x10000;
        let tls = 0x50000;
        let item = Item {
            proxy: 0x70000,
            drawable: 0x80000,
            model,
            material: 0x90000,
            source_geometry: 0x31000,
            source_index: 0,
            output_index: 1,
        };
        mem.write(model + 0x36, &2u16.to_le_bytes())?;
        mem.put_u64(model + 8, 0x20000)?;
        mem.put_u64(0x20000, item.source_geometry as u64)?;
        mem.put_u64(0x20008, 0x30000)?;
        // Gate off, then on: the same emitted geometry either way (000AA649 jmp 0009BB22).
        assert!(!needs_model_precall(&mem, model)?);
        assert_eq!(route(&mem, model, 1, None)?, Route::Geometry(0x30000));
        mem.put_u8(model + 0x31, 0x80)?;
        assert!(!needs_model_precall(&mem, model)?, "flag without the global");
        mem.put_u64(mem.g(ALTERNATE_DRAW), 123)?;
        assert!(needs_model_precall(&mem, model)?);
        assert_eq!(route(&mem, model, 1, None)?, Route::Geometry(0x30000));
        assert_eq!(shadow_geometry(&mem, item, None)?, 0x30000);
        // A gated draw without guest TLS is refused by name, before any store.
        let error = model_precall(&mem, 0, model, 1, None).unwrap_err().to_string();
        assert!(error.contains("002C7580") && error.contains("guest TLS"), "{error}");
        mem.put_u8(model + 0x31, 0x7F)?;
        assert!(!needs_model_precall(&mem, model)?);
        assert!(!model_precall(&mem, 0, model, 1, None)?, "gate off: no store, no TLS needed");
        assert!(needs_model_precall(&mem, usize::MAX).is_err());
        assert!(shadow_geometry(&mem, Item { output_index: 2, ..item }, None).is_err());
        assert!(route(&mem, model, 2, None).is_err());
        mem.put_u64(0x30038, 0x40000)?;
        assert!(route(&mem, model, 1, None).is_err());
        mem.put_u64(tls - 0xa78, 0x60000)?;
        assert_eq!(route(&mem, model, 1, Some(tls))?, Route::Geometry(0x30000));
        mem.put_u8(mem.g(0x0E38_3C98), 1)?;
        assert_eq!(route(&mem, model, 1, Some(tls))?, Route::PathA(0x30000));
        assert!(shadow_geometry(&mem, item, Some(tls)).unwrap_err().to_string().contains("Path A"));
        Ok(())
    }

    #[test]
    fn stride_and_visibility_are_not_truncated_or_wrapped() -> Result<()> {
        let mut mem = FakeMemory::default();
        let root = 0x10000;
        mem.put_u32(root + 8, 0x40000000)?;
        mem.write(root + 0xc, &0xf010u16.to_le_bytes())?;
        assert_eq!(extent(&mem, root)?, 1u64 << 34);
        let t = 0x20000;
        assert!(visibility(&mem, None).is_err());
        mem.put_u8(t - tls::LANE, 3)?;
        mem.put_u32(mem.g(vis_mode::VISIBILITY_MODE_TABLE) + 12, 2)?;
        assert_eq!(visibility(&mem, Some(t))?, (3, 2));
        mem.put_u8(t - tls::LANE, 4)?;
        assert!(visibility(&mem, Some(t)).is_err());
        Ok(())
    }
}
