//! 0634FD60 supplies the decoded +40/+80 transform pair to 06345A20.
//! Keep the 002E0F30 pass walk separate from 00322D80 material selection.
#[path = "caster_spatial.rs"]
pub(super) mod caster_spatial;
#[path = "carried_pass.rs"]
mod carried_pass;
use super::*;
use crate::{
    native_geometry::{
        mesh_route, meshlet_capture, world_material::{FixedChanges, FixedState},
        world_select::{AdmittedProfileKeys, OwnedEffect},
    },
    native_mainview::{job, services},
    startup_output::startup_row180_passtables::owned_world_profiles,
    startup_reader_chokes::NativeBinding,
};
use anyhow::Context;

// 063463BA keeps the ordinary bounds callback for a flagged last cascade.
fn shadow_bounds(m: &dyn TitleMemory, job: u32) -> Result<bool> {
    if job != 26 {
        return Ok(true);
    }
    let parity = m.u32_at(m.global(0x0bed0a50))? as i32;
    let offset = isize::try_from(i64::from(parity ^ 1) * 0x3360)?;
    let address = m
        .global(0x0be85980 + 0x61b0)
        .checked_add_signed(offset)
        .context("shadow bank")?;
    Ok(m.u8_at(address)? & 0x80 == 0)
}

// 0031E8FB..0031E9AF. With no pass override, the shared table only
// participates if the outer material group declares this effect parameter.
fn needs_pose(m: &dyn TitleMemory, outer: usize) -> Result<bool> {
    let group = m.u64_at(outer + 0x10)? as usize;
    if group == 0 {
        return Ok(false);
    }
    let count = m.u16_at(group + 0x18)?;
    let array = m.u64_at(group + 0x10)? as usize;
    for i in 0..usize::from(count) {
        let instance = m.u64_at(array + i * 8)? as usize;
        let effect = m.u64_at(instance)? as usize;
        let params = m.u64_at(effect + 0xc98)? as usize;
        let n = m.u8_at(params + 0xb)?;
        if n == 0 {
            continue;
        }
        let entries = params + 8 + usize::from(m.u16_at(params + 0x16)?);
        for j in 0..usize::from(n) {
            let at = entries + j * 8;
            let key = m.u32_at(at)?;
            if key & !3 == 0xa18fb8b8 {
                if key & 3 == 0 && m.u32_at(at + 4)? != u32::MAX {
                    return Ok(true);
                }
                break;
            }
        }
    }
    Ok(false)
}

// 06344139..063441D5 saves the +E8 selector for the carried kind-3 path.
// For this method the selector is one even when the member list is empty.
fn kind3_scope(
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    p: DrawParams,
    bits: u64,
    pass: u64,
) -> Result<Option<[FixedChanges; 2]>> {
    ensure!(
        p.input == 1 && (23..=26).contains(&p.job) && pass == 0,
        cascade_draw::MissingDraw(format!(
            "carried kind 3 input={} job={} pass={pass:x}", p.input, p.job
        ))
    );
    let vtable = m.u64_at(obj)? as usize;
    ensure!(
        vtable != 0 && m.u64_at(vtable.checked_add(0xe8).context("carried selector")?)? as usize
            == m.global(0x0191_4620),
        cascade_draw::MissingDraw("carried kind 3 selector".into())
    );
    // 06344432..06344466 invokes 062F4FA0 only for object+125 bit 2.
    if bits & (1 << 18) == 0 {
        return Ok(None);
    }
    let lane = usize::from(m.u8_at(tls.checked_sub(0x144).context("carried TLS lane")?)?);
    let code = m.u32_at(m.global(0x0be8_5b68) + 4 * lane)?;
    if code & 16 == 0 {
        return Ok(None);
    }
    let row = |index: usize| -> Result<FixedChanges> {
        let at = m.global(0x0be8_5b08) + 6 * index;
        Ok(FixedChanges {
            color: Some(m.u16_at(at)?),
            depth: Some(m.u16_at(at + 2)?),
            raster: Some(m.u8_at(at + 4)?),
            stencil: None,
        })
    };
    let even = (code & 14) as usize;
    // Read both rows before mutating fixed state. 0634464D..063446F9
    // reapplies the even row and leaves the current stencil untouched.
    Ok(Some([row(even + 1)?, row(even)?]))
}

fn with_carried_state<T>(
    fixed: &mut FixedState,
    scope: Option<[FixedChanges; 2]>,
    draw: impl FnOnce(&mut FixedState) -> Result<T>,
) -> Result<T> {
    let Some([enter, restore]) = scope else {
        return draw(fixed);
    };
    depth_fixed::advance(fixed, &enter);
    let result = draw(fixed);
    depth_fixed::advance(fixed, &restore);
    result
}

// 06344070 -> 0031E420. The outer proxy tests its own mask, then
// the carried object supplies the drawable and both table bindings.
fn carried_draw(
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    outer: usize,
    lane: u32,
    p: DrawParams,
    bits: u64,
) -> Result<Option<(usize, depth_transform::carried_transform::Table)>> {
    ensure!(
        lane < 4 && p.lane == 0xffff,
        cascade_draw::MissingDraw("carried lane override".into())
    );
    let mask = m.u32_at(outer + 0x80 + lane as usize * 4)? & p.view_kind;
    if mask < 256 || mask & 255 == 0 {
        return Ok(None);
    }
    let owner = m.u64_at(obj + 0x140)? as usize;
    if owner == 0 {
        return Ok(None);
    }
    let drawable = m.u64_at(owner + 0x18)? as usize;
    let radius = if drawable == 0 {
        0.
    } else {
        m.f32_at(drawable + 0x2c)?
    };
    ensure!(
        radius > 0.,
        cascade_draw::MissingDraw(format!(
            "carried member traversal drawable={drawable:x} radius={radius} members={}",
            m.u16_at(owner + 0x34)?
        ))
    );
    let base = m.u64_at(obj + 0x190)? as usize;
    let mut count = m.u32_at(obj + 0x198)?;
    let shared = m.u64_at(m.global(0xe639e08))? == base as u64;
    let mode = m.u8_at(obj + 0x122)?;
    let method =
        (m.u64_at(m.u64_at(drawable)? as usize + 0x20)? as usize).wrapping_sub(m.global(0));
    let alternate = m.u32_at(tls - 0x1304)? != 0 && m.u8_at(obj + 0x1a0)? & 1 != 0;
    let hash = m.u16_at(obj + 0x11c)?;
    let hook = m.u64_at(tls - 0xab0)?;
    let special = m.u8_at(drawable + 0x9e)? & 1 != 0 && m.u64_at(m.global(0xe383ee8))? != 0;
    ensure!(
        base != 0
            && count != 0
            && m.u32_at(obj + 0x19c)? != u32::MAX
            && !alternate
            && !special
            && method == 0x3235f0
            && hash == u16::MAX
            && hook == 0
            && bits & ((1 << 36) | 0x200) == 0
            && mode != 5
            && matches!((p.input, p.kind), (1, 0 | 3) | (64, 0))
            && p.flags & 32 == 0
            && bits & 0x44000 != 0x44000,
        cascade_draw::MissingDraw(format!(
            "carried input={} kind={} bits={bits:x} base={base:x} count={count} drawable={drawable:x} method={method:x} hash={hash:x} alternate={alternate} special={special} mode={mode} shared={shared} hook={hook:x} flags={:x}",
            p.input, p.kind, p.flags
        ))
    );
    if m.u64_at(drawable + 0x50 + lane as usize * 8)? == 0 {
        return Ok(None);
    }
    if p.input == 1 && shared && !needs_pose(m, outer)? {
        // 0031EE2F uses the raw pair in 00322D80.
        count = 0;
    }
    Ok(Some((
        drawable,
        depth_transform::carried_transform::Table { base, count },
    )))
}

pub(crate) enum Outcome {
    Empty,
    Prepared,
    Recorded(usize),
    Partial { draws: usize, reason: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CaptureSpan {
    item: depth_item::Item,
    wrapper: usize,
    meshlets: u32,
    profile: u8,
    selector: u8,
    first: u32,
    blocks: u32,
}

impl CaptureSpan {
    fn read(
        m: &dyn TitleMemory,
        item: depth_item::Item,
        keys: &AdmittedProfileKeys,
        profile: u8,
        first: u32,
        blocks: u32,
    ) -> Result<Self> {
        let field = item.source_geometry.checked_add(0x40).context("meshlet wrapper field")?;
        let wrapper = m.u64_at(field)? as usize;
        ensure!(wrapper != 0, "missing meshlet wrapper");
        let count = m.u32_at(wrapper.checked_add(8).context("meshlet count field")?)? & 0x7fff;
        ensure!(count.div_ceil(32) == blocks, "meshlet count changed for {wrapper:x}");
        let table = keys.selector_bytes()?;
        let selector = table.get(usize::from(profile)).context("capture profile")?[16];
        ensure!(selector != 0xff, "missing column 16 selector");
        Ok(Self { item, wrapper, meshlets: count, profile, selector, first, blocks })
    }

    fn input(self) -> meshlet_capture::CaptureItem {
        meshlet_capture::CaptureItem {
            material: self.item.material,
            geometry: self.item.source_geometry,
            wrapper: self.wrapper,
            selector: usize::from(self.selector),
        }
    }
}

#[derive(Default)]
struct Captured {
    failed: bool,
    flushed: bool,
    hits: Vec<(CaptureSpan, OwnedEffect)>,
}

impl Captured {
    fn require_flushed(&self) -> Result<()> {
        ensure!(self.flushed && !self.failed, "no complete capture for this list");
        Ok(())
    }

    fn matching_effect<T>(hits: &[(CaptureSpan, T)], current: CaptureSpan) -> Result<&T> {
        let (_, original) = hits.iter().find(|(span, _)| *span == current)
            .with_context(|| format!("no exact Prepare hit for {current:x?}"))?;
        Ok(original)
    }

    fn verify(&self, current: CaptureSpan, effect: &OwnedEffect) -> Result<()> {
        self.require_flushed()?;
        let original = Self::matching_effect(&self.hits, current)?;
        ensure!(original.same_publication(effect), "capture effect publication changed");
        Ok(())
    }
}

// 000AF328/332 start a fresh capture for this list. The corresponding
// Execute cursor starts at zero (000B18CD/1904), independently of capture.
#[derive(Default)]
pub(crate) struct ListCapture {
    initialized: bool,
    captured: Captured,
    prepared: u32,
    execution: depth_materials::Cursor,
}

impl ListCapture {
    pub(crate) fn fail(&mut self) {
        self.captured.failed = true;
    }

    fn admit(&self, blocks: u32) -> Option<u32> {
        self.prepared.checked_add(blocks).filter(|&end| end <= 4096)
    }

    fn prepare(
        &mut self,
        m: &dyn TitleMemory,
        image: usize,
        profile: u8,
        hits: &[(depth_item::Item, u32)],
    ) -> Result<Outcome> {
        let before = (self.initialized, self.prepared);
        for &(item, blocks) in hits {
            let Some(end) = self.admit(blocks) else { continue };
            if self.captured.failed {
                return Err(cascade_draw::MissingDraw("incomplete caster capture".into()).into());
            }
            let geometry = item.source_geometry;
            let material = item.material;
            let (span, effect) = (|| -> Result<_> {
                let effect = m.u64_at(material)? as usize;
                let keys = owned_world_profiles(image, effect)?;
                let span = CaptureSpan::read(m, item, &keys, profile, self.prepared, blocks)?;
                Ok((span, keys.effect().clone()))
            })().map_err(|e| cascade_draw::MissingDraw(format!(
                "capture material={material:x} geometry={geometry:x} profile={profile} {e:#}"
            )))?;
            // 0031309F tests the block count after initialization.
            if !self.initialized {
                meshlet_capture::initialize(image)?;
                self.initialized = true;
            }
            meshlet_capture::record_item(image, span.input(), self.prepared, blocks)?;
            self.captured.hits.push((span, effect));
            self.prepared = end;
        }
        Ok(if (self.initialized, self.prepared) != before {
            Outcome::Prepared
        } else {
            Outcome::Empty
        })
    }

    pub(crate) fn barrier(&mut self, image: usize, slice: i32, offset: u32) -> Result<()> {
        if self.initialized && !self.captured.failed {
            // 000AF89D sees only the remainder. Full groups flushed in record_item.
            crate::startup_compute_items::CaptureFlush::list_tail(image, self.prepared)?;
            self.captured.flushed = true;
            eprintln!(
                "SkylineVice range54 slice={slice} list={offset:x} capture prepared={} flushed={} tail={}",
                self.prepared, self.prepared, self.prepared & 15
            );
        }
        Ok(())
    }
}

#[path = "caster_embedded_pair.rs"]
mod caster_embedded_pair;

// 0634253E..06342558 passes +1A8, not the ordinary +140 owner.
// The optional +1D0 block uses the same selection under 06555F40.
// 06343871 and 0634392B: the virtual pair decodes packed scale *before*
// the per-model pose. Bit 7 bypasses both methods with inline rows.
fn embedded_decoded(m: &dyn TitleMemory, obj: usize, flags: u16) -> Result<bool> {
    if flags & 0x80 != 0 {
        return Ok(false);
    }
    let table = m.u64_at(obj)? as usize;
    ensure!(table != 0, "missing embedded transform methods");
    for (slot, expected) in [(0xb8, 0x028a_9980), (0xc0, 0x0634_ff60)] {
        let method = m.u64_at(table.checked_add(slot).context("embedded method address overflow")?)? as usize;
        ensure!(method == m.global(expected), "unknown embedded transform +{slot:x} method={method:x}");
    }
    Ok(true)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EmbeddedRoute {
    Plain,
    SkinnedOverride,
}

// 00324604..17 and 00324909..6E select the table arm. Input 40h at
// 0032558B reaches 003255CC with R9=1 for the 002D7A50 call at 00325596.
fn embedded_route(input: u32, kind: u32, pass: u64, table: bool) -> Option<EmbeddedRoute> {
    match (input, kind, pass, table) {
        (1, 0 | 3, 0, _) => Some(EmbeddedRoute::Plain),
        (64, 0, 1.., true) => Some(EmbeddedRoute::SkinnedOverride),
        _ => None,
    }
}

struct Embedded {
    route: EmbeddedRoute,
    decoded: bool,
    offset: usize,
    drawable: usize,
    lane: u32,
    view: u32,
    table: depth_transform::carried_transform::Table,
    previous: usize,
}

fn embedded_tables(m: &dyn TitleMemory, block: usize) -> Result<(usize, u32, usize)> {
    // 06343835..59 selects the previous table. 025FE8A8..B6 publishes
    // both bases but only the current count to the model loop.
    let base = m.u64_at(block)? as usize;
    let count = m.u32_at(block + 8)?;
    ensure!(count == 0 || base != 0, "missing current embedded pose table");
    let prior = m.u64_at(block + 0x10)? as usize;
    let previous = if prior != 0 && m.u32_at(block + 0x18)? != 0
        && m.u32_at(block + 0x1c)? != u32::MAX {
        prior
    } else {
        base
    };
    Ok((base, count, previous))
}

fn embedded_draw(
    m: &dyn TitleMemory, tls: usize, obj: usize, p: DrawParams, bits: u64,
    pass: u64, force: bool, offset: usize,
) -> Result<Option<Embedded>> {
    use crate::native_geometry::world_proxy;
    let Some((owner, original)) = world_proxy::embedded_drawable(m, obj, tls)? else {
        return Ok(None);
    };
    if !caster_pass::embedded_lane(m, obj, original, p.flags, p.input)? {
        return Ok(None);
    }
    let flags = m.u16_at(obj + 0x374)?;
    // 06343BDF gates the only call to 00324390.
    if flags & 0x10 == 0 {
        anyhow::bail!("embedded +374={flags:x} needs state-only continuation");
    }
    let block = obj + offset;
    let Some(drawable) = world_proxy::embedded_model(m, owner, original, block)? else {
        return Ok(None);
    };
    let indexed = m.u8_at(block + 0x24)? != 0 && m.u16_at(owner + 0xd8)? != u16::MAX;
    let mode = m.u8_at(obj + 0x122)?;
    // 003258AB forces lane zero and clears the signed override. 0032589B
    // replaces the upper view bits independently of the lane selection.
    let lane = if force { 0 } else { (p.flags & 31).trailing_zeros() };
    let view = if force || p.flags & 32 != 0 { (p.view_kind & 255) | 256 } else { p.view_kind };
    ensure!(mode != 5 && (!indexed || force),
        "embedded needs LOD selection 03238940 mode={mode} indexed={indexed} force={force}");
    if lane >= 4 || m.u64_at(drawable + 0x50 + lane as usize * 8)? == 0 {
        return Ok(None);
    }
    let alternate = m.u32_at(tls - 0x1304)? != 0 && m.u8_at(obj + 0x1a0)? & 1 != 0;
    let hash = m.u16_at(obj + 0x11c)?;
    let table_path = world_proxy::embedded_uses_table(m, obj, block, pass)?;
    let method = (m.u64_at(m.u64_at(drawable)? as usize + 0x20)? as usize).wrapping_sub(m.global(0));
    let special = m.u8_at(drawable + 0x9e)? & 1 != 0 && m.global_ptr(0xe383ee8)? != 0;
    let decoded = embedded_decoded(m, obj, flags)?;
    let route = embedded_route(p.input, p.kind, pass, table_path);
    ensure!((decoded || !alternate) && hash == u16::MAX && (force || p.lane == u16::MAX)
        && bits & ((1 << 36) | 0x200) == 0 && bits & 0x44000 != 0x44000
        && route.is_some()
        && (!table_path || (method == 0x3235f0 && !special && m.u64_at(tls - 0xab0)? == 0)),
        "embedded draw owner={owner:x} drawable={drawable:x} flags={flags:x} bits={bits:x} input={} kind={} lane={lane}/{:x} view={view:x} pass={pass:x} alternate={alternate} hash={hash:x} table={table_path} method={method:x} special={special}",
        p.input, p.kind, p.lane);
    // 00324A38 passes the raw transform pair to 00322D80. Only the
    // 00325709 model loop consumes the block's 48-byte pose records.
    let route = route.context("missing embedded route")?;
    let (base, count, previous) = if table_path && route == EmbeddedRoute::Plain {
        embedded_tables(m, block)?
    } else {
        (0, 0, 0)
    };
    Ok(Some(Embedded {
        route, decoded, offset, drawable, lane, view, table: depth_transform::carried_transform::Table { base, count }, previous,
    }))
}

pub(crate) fn record(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    projection: Option<&job::DepthProjection>,
    raw: [f32; 6],
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    p: DrawParams,
    carried: bool,
    embedded_force: Option<bool>,
    stage: ListStage,
    capture: &mut ListCapture,
    fixed: &mut FixedState,
    target: &(u64, NativeBinding),
) -> Result<Outcome> {
    let bits = m.u64_at(obj + 0x123)?;
    // The proxy's +80h callback runs once before either embedded draw.
    // Keep its terrain page through both capture and material binding.
    let _terrain = crate::native_geometry::terrain_item::caster_page(m, obj, bits, p.job)?;
    let pass = m.u64_at(tls - 0xe8)?;
    let scope = if carried && p.kind == 3 {
        kind3_scope(m, tls, obj, p, bits, pass)?
    } else {
        None
    };
    let mut draw = |offset| {
        let embedded = if let Some(force) = embedded_force {
            let Some(selected) = embedded_draw(m, tls, obj, p, bits, pass, force, offset)
                .map_err(|e| cascade_draw::MissingDraw(format!("063433C0 +{offset:x} {e:#}")))?
            else { return Ok(Outcome::Empty) };
            Some(selected)
        } else {
            None
        };
        with_carried_state(fixed, scope, |fixed| {
            record_inner(ctx, projection, raw, m, tls, obj, p, carried, stage, capture, fixed, target, bits, pass, embedded)
        })
    };
    if embedded_force.is_some() && m.u8_at(obj + 0x374)? & 0x20 != 0 {
        // 0634255F/578. The original CPU writer sets row +30 and dirty
        // bit 1. mesh_frame_row copies the active 44h bytes during recording.
        // SAFETY: pinned 06555F40, SysV DIL argument, live worker TLS.
        // Both context dirty writes are independently null guarded.
        let toggle: extern "sysv64" fn(u8) = unsafe { std::mem::transmute(m.global(0x06555f40)) };
        caster_embedded_pair::record(draw, |value| toggle(value))
    } else {
        draw(0x1a8)
    }
}

fn record_inner(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    projection: Option<&job::DepthProjection>,
    raw: [f32; 6],
    m: &dyn TitleMemory,
    tls: usize,
    obj: usize,
    p: DrawParams,
    carried: bool,
    stage: ListStage,
    capture: &mut ListCapture,
    fixed: &mut FixedState,
    target: &(u64, NativeBinding),
    bits: u64,
    pass: u64,
    embedded: Option<Embedded>,
) -> Result<Outcome> {
    let image = services::job_env()?.image;
    let state = sv_frame::thread_render_state::current().context("missing model state")?;
    let current_profile = m.u8_at(state + 0x125d2)?;
    let mut p = p;
    let (drawable, lane) = if let Some(e) = &embedded {
        p.view_kind = e.view;
        (e.drawable, e.lane)
    } else {
        (m.u64_at(obj + 8)? as usize, (p.flags as u32 & 31).trailing_zeros())
    };
    ensure!(drawable != 0, "missing drawable");
    let selector = m.u32_at(tls - 0x12d0)?;
    let callback = m.u64_at(tls - 0x12c8)?;
    if p.input == 32 && caster_pass::skinned_lane(m, obj, drawable, lane)? {
        return Ok(Outcome::Empty);
    }
    let spatial = !carried && bits & 0x80000 != 0;
    let (selector, near) = if spatial {
        let Some(selected) = caster_spatial::select(m, tls, obj)? else {
            return Ok(Outcome::Empty);
        };
        (selected.selector, selected.near)
    } else {
        (selector, None)
    };
    let (drawable, table) = if let Some(e) = &embedded {
        (drawable, Some(e.table))
    } else if carried {
        let Some((inner, table)) = carried_draw(m, tls, obj, drawable, lane, p, bits)? else {
            return Ok(Outcome::Empty);
        };
        (inner, Some(table))
    } else {
        (drawable, None)
    };
    let models = depth_models::capture(m, drawable, lane, p.view_kind)?;
    // 0031E99D keeps the table path when an override is installed even
    // without the pose semantic. 0031FA89 passes R9=1 to 002D7A50.
    let carried_override = carried && p.input == 64;
    ensure!(
        !carried_override || pass != 0,
        cascade_draw::MissingDraw("carried input 64 without pass override".into())
    );
    // Both R9=1 callers select skinned models. The embedded draw still
    // owns its transform pair and keeps ordinary wind storage.
    let skinned_override = carried_override
        || embedded.as_ref().is_some_and(|e| e.route == EmbeddedRoute::SkinnedOverride);
    let override_pass = (p.input == 32 || skinned_override) && p.kind == 0 && pass != 0;
    let prepare = stage == ListStage::Prepare && !carried && p.input == 1;
    let profile = if override_pass { 0 } else { current_profile };
    let mut list = depth_techniques::List::cascade(image, profile);
    let shadow = callback != 0 && shadow_bounds(m, p.job)?;
    let mut materials = if shadow {
        depth_materials::Summary::shadow()
    } else {
        Default::default()
    };
    materials.set_spatial(near);
    let camera = m.u64_at(tls - 32)? as usize;
    ensure!(camera != 0, "missing active model camera");
    let mut spans = models.lod;
    if selector == 1 {
        spans.retain(|s| s.mode == 0)
    } else if selector == 4 && spatial {
        // 003230A0 and 00323254 retain the two ranges but use mode zero for both.
        for span in &mut spans {
            span.mode = 0;
        }
    }
    if skinned_override {
        let mut records = std::collections::HashMap::new();
        let mut columns = None;
        for span in &models.pass {
            let items = caster_pass::select_carried(
                m, obj, drawable, pass as usize, p.view_kind, selector, std::slice::from_ref(span),
            )?;
            if items.is_empty() {
                continue;
            }
            // 002DD29A: a flagged model runs the 002C7580 pre-call per item inside
            // capture_model and keeps its own geometry (002DF13E jmp 002DD2B5).
            // 002D8700 uses the original +40/+80 pair for these models.
            // The per-geometry callback is TLS -A50h, checked below.
            records.insert(span.model, 0);
            carried_pass::capture_model(m, image, Some(tls), current_profile, &mut columns, &mut list, &items)
                .map_err(|e| cascade_draw::MissingDraw(format!("skinned override model={:x} {e:#}", span.model)))?;
        }
        materials.carried = Some(records);
    } else if let Some(table) = table {
        let mut records = std::collections::HashMap::new();
        for span in &spans {
            if let std::collections::hash_map::Entry::Vacant(slot) = records.entry(span.model) {
                slot.insert(table.record(m, span.model)?);
            }
        }
        materials.carried = Some(records);
    }
    if override_pass && !skinned_override {
        let items = caster_pass::select(
            m,
            obj,
            drawable,
            pass as usize,
            p.view_kind,
            selector,
            &models.pass,
        )?;
        let mut last = None;
        let planes = depth_transform::model_planes(m, camera, obj)?;
        for item in items {
            if callback != 0 {
                let base = m.u64_at(item.model + 0x18)? as usize;
                if base != 0 {
                    let check = |i| {
                        let bounds = depth_materials::depth_bounds::corners(m, base, i)?;
                        if shadow {
                            caster_bounds::classify(m, obj, &planes, bounds)
                        } else {
                            Ok(depth_materials::depth_bounds::classify(&planes, bounds))
                        }
                    };
                    if last.is_none_or(|(model, _)| model != item.model) {
                        last = Some((item.model, check(0)?))
                    }
                    let class = last.context("model bounds")?.1;
                    if class == 0
                        || (class == 1
                            && m.u16_at(item.model + 0x36)? > 1
                            && check(usize::from(item.source_index) + 1)? == 0)
                    {
                        continue;
                    }
                }
            }
            // 011F1A40(0,0,1) forces profile zero, column eight, first variation.
            list.capture_kind(m, item, 8);
        }
    } else if !skinned_override {
        materials.capture_with(
            m,
            obj,
            drawable,
            p.view_kind,
            &spans,
            list.setup_profile(),
            |item| {
                if !prepare {
                    list.capture(m, item);
                }
            },
        );
    }
    let mut detail = format!(
        "input={} kind={} lane={lane} selector={selector} profile={profile} proxy_flags={bits:x} pass={pass:x} callback={callback:x} masks={:x}/{:x} spans={}/{} ",
        p.input,
        p.kind,
        models.exact_mask,
        models.fallback_mask,
        spans.len(),
        models.pass.len()
    );
    list.describe(&mut detail);
    if !materials.complete_caster() {
        materials.describe(&mut detail)
    }
    let list_ready = if override_pass {
        list.complete_cascade()
    } else {
        list.complete_caster()
    };
    let complete = materials.complete_caster() && list_ready;
    let mut packets = Vec::new();
    list.append_packets(&mut packets);
    let pending = if !carried && !override_pass && list_ready && !packets.is_empty() {
        materials.pending_execution_tail(&spans)
    } else {
        None
    };
    let overrides = [m.u32_at(tls - 4820)?, m.u32_at(tls - 4824)?];
    let hooks = [
        m.u64_at(tls - 2760)?,
        m.u64_at(tls - 2640)?,
        m.u64_at(tls - 2744)?,
        m.u64_at(tls - 2736)?,
    ];
    let controls = (
        m.u8_at(tls - 3399)?,
        m.u32_at(tls - 3444)?,
        m.u8_at(tls - 4286)?,
        m.u64_at(state + 0x121e0)?,
    );
    let ready = if prepare {
        materials.capture_hits().is_some()
    } else {
        complete || pending.is_some()
    };
    let supported = ready
        && (override_pass || (p.input == 1 && matches!(p.kind, 0 | 3) && pass == 0))
        && (23..=26).contains(&p.job)
        && (callback == 0 || callback == m.global(0x002e1f30) as u64)
        && overrides == [u32::MAX; 2]
        && hooks == [0; 4]
        && bits & 0x20000 == 0
        && (!carried || bits & 0x80000 == 0)
        && (matches!(selector, 1 | 3) || (spatial && selector == 4 && p.input == 1))
        && controls.0 == 0
        && controls.1 != 5
        && controls.2 != 1
        && controls.3 == 0
        && lane < 4
        && (!override_pass || packets.iter().all(|p| p.relative == 0));
    if !supported {
        if !prepare {
            for packet in &packets {
                depth_fixed::advance(fixed, &packet.plan.fixed);
            }
        }
        return Err(cascade_draw::MissingDraw(format!(
            "unsupported ordinary selection complete={complete} controls={controls:x?} overrides={overrides:x?} hooks={hooks:x?} {detail}"
        )).into());
    }
    if prepare {
        return capture.prepare(m, image, profile, materials.capture_hits().context("capture inputs")?);
    }
    let tail = pending.map(|count| {
        let mut plan = materials.execution_plan(
            m,
            &mut capture.execution,
            image,
            profile,
            |item, keys, first, blocks| {
                let span = CaptureSpan::read(m, item, keys, profile, first, blocks)?;
                capture.captured.verify(span, keys.effect())
            },
            |first, blocks| {
                services::with_job_recording(&mut |rec| {
                    let frame = rec.key.context("missing caster execution frame")?;
                    crate::startup_compute_items::tessellation_indirect(
                        image, frame, rec.command, first, blocks,
                    )
                    .map(drop)
                })
            },
        );
        depth_storage::shadow_storage::prepare(ctx, m, image, projection, camera, &mut plan);
        (count, plan)
    });
    if !packets.is_empty() {
        let batch = match (&materials.carried, &embedded) {
            (Some(records), Some(e)) => depth_transforms::Batch::capture_embedded(
                m, camera, obj, &packets, records, e.table.base, e.previous, e.decoded,
            ),
            (Some(records), None) => {
                depth_transforms::Batch::capture_carried(m, camera, obj, &packets, records)
            }
            (None, _) => depth_transforms::Batch::capture(m, Some(camera), &packets),
        };
        packets = depth_techniques::upload(packets, |bytes| job::upload_depth_records(ctx, bytes))?;
        let transforms = batch.upload(&mut packets, |bytes| {
            job::upload_depth_transforms(ctx, bytes)
        });
        detail.push_str(&transforms.describe());
        detail.push_str(&depth_programs::prepare(&mut packets).describe());
        detail.push_str(&depth_bindings::prepare(m, &mut packets).describe());
        for packet in &mut packets {
            match depth_storage::ordinary_storage::prepare(
                ctx,
                m,
                projection.context("missing projection")?,
                packet,
                None,
                carried,
            ) {
                Ok(storage) => packet.storage = Some(storage),
                Err(e) => detail.push_str(&format!(
                    " {} pass={} {e:#}",
                    packet.plan.name, packet.plan.pass_ordinal
                )),
            }
        }
    }
    if packets.is_empty() {
        if carried_override {
            observe_once("empty carried override", obj as u64, || format!("obj={obj:x} {detail}"));
        }
        return Ok(Outcome::Empty);
    }
    let prefix = record_prepared(ctx, image, raw, fixed, target, &mut packets, 1, &detail);
    if let Some((count, plan)) = tail {
        let draws = match prefix {
            Ok(n) => n,
            Err(error) if error.is::<cascade_draw::MissingDraw>() => 0,
            Err(error) => return Err(error),
        };
        let command = *ctx.segment().context("missing shadow tail segment")?;
        let (tail, complete) = shadow_tail::record(m, image, command, target, raw, fixed, &plan)?;
        let total = draws + tail;
        if draws != packets.len() || !complete || plan.hits.len() != count {
            return Ok(Outcome::Partial {
                draws: total,
                reason: format!(
                    "mode4 incomplete materials={count} mode0={draws}/{} indirect={tail} {plan}",
                    packets.len()
                ),
            });
        }
        observe_once("cascade VS5146 tail recorded", obj as u64, || {
            format!("proxy={obj:#x} job={} mode0={draws} indirect={tail} {plan}", p.job)
        });
        return Ok(Outcome::Recorded(total));
    }
    let draws = prefix?;
    if draws != packets.len() {
        return Ok(Outcome::Partial {
            draws,
            reason: format!("recorded {draws}/{} model draws {detail}", packets.len()),
        });
    }
    if let Some(e) = embedded {
        observe_once("embedded compound caster", e.offset as u64, || format!(
            "063433C0 +{:x} obj={obj:x} drawable={drawable:x} view={:x} lane={} poses={} decoded={} draws={draws} recorded",
            e.offset, e.view, e.lane, e.table.count, e.decoded
        ));
    } else if let Some(table) = table {
        eprintln!(
            "SkylineVice carried caster obj={obj:x} drawable={drawable:x} poses={} draws={draws} recorded input={}",
            if carried_override { 0 } else { table.count }, p.input
        );
    }
    Ok(Outcome::Recorded(draws))
}

pub(super) fn record_prepared(
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
    image: usize,
    raw: [f32; 6],
    fixed: &mut FixedState,
    target: &(u64, NativeBinding),
    packets: &mut [depth_techniques::Packet],
    instances: u32,
    detail: &str,
) -> Result<usize> {
    let targets = std::slice::from_ref(target);
    let (device, enabled) = depth_pipeline::renderer()?;
    let mut ready = 0;
    for index in 0..packets.len() {
        let packet = &mut packets[index];
        depth_fixed::advance(fixed, &packet.plan.fixed);
        let result = (|| -> Result<()> {
            let program = packet
                .program
                .as_ref()
                .with_context(|| format!("model program {detail}"))?;
            let storage = packet
                .storage
                .as_ref()
                .with_context(|| format!("model inputs {detail}"))?;
            // SAFETY: active image and current pass interner IDs.
            let interned = unsafe {
                crate::startup_reader_pipelines::interner_state_from_ids(
                    image,
                    fixed.color.context("color")?,
                    fixed.depth.context("depth")?,
                    fixed.raster.context("raster")?,
                    u64::MAX,
                    fixed.stencil.context("reference")?,
                    [1f32.to_bits(); 4],
                )?
            };
            packet.fixed = Some(*fixed);
            packet.pipeline = Some(mesh_route::cascade_pipeline(
                &device,
                enabled,
                program,
                &storage.plan,
                &storage.writes,
                interned,
                targets,
            )?);
            Ok(())
        })();
        match result {
            Ok(()) => {
                packets.swap(ready, index);
                ready += 1;
            }
            Err(e) if e.is::<ash::vk::Result>() => return Err(e),
            Err(e) => {
                let name = &packet.plan.name;
                let pass = packet.plan.pass_ordinal;
                let key = packet.plan.pass as u64;
                super::draw_break::skipped("cascade skipped model draw", key, || {
                    format!("{name} pass={pass} {e:#}")
                });
            }
        }
    }
    if ready == 0 {
        return Err(
            cascade_draw::MissingDraw(format!("all model passes unavailable {detail}")).into(),
        );
    }
    let command = *ctx.segment().context("missing model segment")?;
    cascade_draw::record_instances(
        image,
        command,
        &mut packets[..ready],
        targets,
        raw,
        instances,
    )
    .map(|p| p.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const CARRIED_BITS: u64 = 0x1523_1085_1850;
    const OBJ: usize = 0x10000;
    const TLS: usize = 0x30000;
    const CODE: u32 = 0x0be8_5b68 + 4 * 3;

    fn carried_fixture() -> Result<(FakeMemory, DrawParams)> {
        let mut m = FakeMemory::default();
        m.put_u64(OBJ, 0x20000)?;
        m.put_u64(0x200e8, m.g(0x0191_4620) as u64)?;
        m.put_u8(TLS - 0x144, 3)?;
        m.put_u32(m.g(CODE), 0x12 + 4 * 3)?;
        let at = m.g(0x0be8_5b08) + 6 * 14;
        m.write(at, &[1, 2, 3, 4, 5, 0xff, 6, 7, 8, 9, 10, 0xff])?;
        let p = DrawParams {
            job: 26, slice: 3, lod: 0, flags: 2, lane: u16::MAX, input: 1, kind: 3,
            view: 0, view_kind: 0x208, queue_view: 0, key_low: 0, key_high: 0,
            preserved: [0, 1, 1], batch_bit10: 0, batch_bit11: 0, batch_any_c: 0,
        };
        Ok((m, p))
    }

    #[test]
    fn embedded_override_requires_input_64_kind_zero_table_and_live_pass() {
        use EmbeddedRoute::{Plain, SkinnedOverride};
        let pass = 0x1017472800;
        assert_eq!(embedded_route(64, 0, pass, true), Some(SkinnedOverride));
        assert_eq!(embedded_route(64, 0, 0, true), None);
        assert_eq!(embedded_route(64, 3, pass, true), None);
        assert_eq!(embedded_route(64, 0, pass, false), None);
        for input in [1, 32, 96] {
            assert_eq!(embedded_route(input, 0, pass, true), None);
        }
        for kind in [0, 3] {
            for table in [true, false] {
                assert_eq!(embedded_route(1, kind, 0, table), Some(Plain));
            }
        }
    }

    #[test]
    fn city161_embedded_skinned_override_keeps_raw_pair_without_pose_table() -> Result<()> {
        let (mut m, mut p) = carried_fixture()?;
        p.job = 23;
        p.slice = 0;
        p.flags = 1;
        p.input = 64;
        p.kind = 0;
        p.view_kind = 0x201;
        let bits = 0x0600_0520_9001_0060;
        let pass = 0x1017472800;
        m.put_u64(OBJ + 0x123, bits)?;
        m.write(OBJ + 0x374, &0xd0d2u16.to_le_bytes())?;
        m.write(OBJ + 0x11c, &u16::MAX.to_le_bytes())?;
        m.put_u64(TLS - 0xe8, pass)?;
        // Live resource handle zero, embedded owner and drawable.
        m.put_u64(m.g(0x0e75_8078), 0x40000)?;
        m.put_u8(0x40000, 1)?;
        m.put_u64(m.g(0x0e75_8058), 0x41000)?;
        m.put_u64(0x41000, 0x42000)?;
        m.put_u32(0x42084, 9)?;
        m.put_u64(m.g(0x0e79_9668), 0x43000)?;
        m.put_u64(0x43000, 0x44000)?;
        m.put_u64(0x44018, 0x45000)?;
        m.put_f32(0x4502c, 1.)?;
        m.put_u64(0x45000, 0x46000)?;
        m.put_u64(0x46020, m.g(0x0032_35f0) as u64)?;
        // The first lane advertises a skinned model.
        m.put_u64(0x45050, 0x47000)?;
        m.put_u64(0x47000, 0x48000)?;
        m.put_u32(0x47008, 1)?;
        m.put_u64(0x48000, 0x49000)?;
        m.put_u8(0x49031, 1)?;
        m.put_u8(0x49035, 1)?;
        // The override bypasses 00325709 even with a nonempty pose count.
        m.put_u32(OBJ + 0x1a8 + 8, 3)?;
        let draw = embedded_draw(&m, TLS, OBJ, p, bits, m.u64_at(TLS - 0xe8)?, false, 0x1a8)?
            .context("missing embedded selection")?;
        assert_eq!(draw.route, EmbeddedRoute::SkinnedOverride);
        assert_eq!((draw.drawable, draw.lane, draw.view), (0x45000, 0, 0x201));
        assert!(!draw.decoded);
        assert_eq!((draw.table.base, draw.table.count, draw.previous), (0, 0, 0));
        assert!(embedded_draw(&m, TLS, OBJ, p, bits, 0, false, 0x1a8).is_err());
        m.put_u64(0x46020, 0)?;
        assert!(embedded_draw(&m, TLS, OBJ, p, bits, pass, false, 0x1a8).is_err());
        Ok(())
    }

    #[test]
    fn embedded_scale_decode_follows_both_virtual_slots() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(!embedded_decoded(&m, OBJ, 0x94d2)?);
        m.put_u64(OBJ, 0x20000)?;
        m.put_u64(0x200b8, m.g(0x028a_9980) as u64)?;
        m.put_u64(0x200c0, m.g(0x0634_ff60) as u64)?;
        assert!(embedded_decoded(&m, OBJ, 0x9452)?);
        m.put_u64(0x200c0, m.g(0x028a_9980) as u64)?;
        assert!(embedded_decoded(&m, OBJ, 0x9452).is_err());
        Ok(())
    }

    #[test]
    fn embedded_previous_pose_requires_all_three_fields() -> Result<()> {
        let mut m = FakeMemory::default();
        for offset in [0x1a8, 0x1d0] {
            let block = OBJ + offset;
            m.put_u64(block, 0x4000)?;
            m.put_u32(block + 8, 5)?;
            for (prev, count, id, expected) in [
                (0x8000, 5, 0, 0x8000), (0, 5, 0, 0x4000),
                (0x8000, 0, 0, 0x4000), (0x8000, 5, u32::MAX, 0x4000),
            ] {
                m.put_u64(block + 0x10, prev)?;
                m.put_u32(block + 0x18, count)?;
                m.put_u32(block + 0x1c, id)?;
                assert_eq!(embedded_tables(&m, block)?, (0x4000, 5, expected));
            }
        }
        Ok(())
    }

    #[test]
    fn carried_slice_three_restores_even_row_and_keeps_stencil_on_failure() -> Result<()> {
        let (m, p) = carried_fixture()?;
        for fail in [false, true] {
            let scope = kind3_scope(&m, TLS, OBJ, p, CARRIED_BITS, 0)?;
            let mut fixed = FixedState { stencil: Some(11), ..Default::default() };
            let result = with_carried_state(&mut fixed, scope, |s| {
                assert_eq!(*s, FixedState {
                    color: Some(0x0706), depth: Some(0x0908), raster: Some(10), stencil: Some(11),
                });
                s.stencil = Some(12);
                s.color = None;
                anyhow::ensure!(!fail, "draw failed");
                Ok(())
            });
            assert_eq!(result.is_err(), fail);
            assert_eq!(fixed, FixedState {
                color: Some(0x0201), depth: Some(0x0403), raster: Some(5), stencil: Some(12),
            });
        }
        Ok(())
    }

    #[test]
    fn carried_kind_three_requires_shadow_selector_without_override() -> Result<()> {
        let (mut m, p) = carried_fixture()?;
        for job in 23..=26 {
            assert!(kind3_scope(&m, TLS, OBJ, DrawParams { job, ..p }, CARRIED_BITS, 0)?.is_some());
        }
        for other in [DrawParams { job: 22, ..p }, DrawParams { job: 27, ..p }, DrawParams { input: 64, ..p }] {
            assert!(kind3_scope(&m, TLS, OBJ, other, CARRIED_BITS, 0).is_err());
        }
        assert!(kind3_scope(&m, TLS, OBJ, p, CARRIED_BITS, 1).is_err());
        assert!(kind3_scope(&m, 0, OBJ, p, CARRIED_BITS & !(1 << 18), 0)?.is_none());
        m.put_u32(m.g(CODE), 14)?;
        assert!(kind3_scope(&m, TLS, OBJ, p, CARRIED_BITS, 0)?.is_none());
        m.put_u64(0x200e8, m.g(0x0191_4621) as u64)?;
        assert!(kind3_scope(&m, TLS, OBJ, p, CARRIED_BITS, 0).is_err());
        Ok(())
    }

    #[test]
    fn execution_requires_a_flushed_nonfailed_list() {
        let mut list = ListCapture::default();
        list.initialized = true;
        assert!(list.captured.require_flushed().is_err());
        list.captured.flushed = true;
        assert!(list.captured.require_flushed().is_ok());
        list.fail();
        assert!(list.captured.require_flushed().is_err());
    }

    #[test]
    fn only_exact_capture_identity_and_bin_range_resolve() {
        let item = depth_item::Item {
            proxy: 1, drawable: 2, model: 3, material: 4, source_geometry: 5,
            source_index: 54, output_index: 54,
        };
        let span = CaptureSpan {
            item, wrapper: 6, meshlets: 40, profile: 10, selector: 17, first: 3, blocks: 2,
        };
        let hits = [(span, 684)];
        assert_eq!(*Captured::matching_effect(&hits, span).unwrap(), 684);
        for other in [
            CaptureSpan { item: depth_item::Item { source_index: 56, ..item }, ..span },
            CaptureSpan { item: depth_item::Item { material: 7, ..item }, ..span },
            CaptureSpan { wrapper: 7, ..span },
            CaptureSpan { meshlets: 41, ..span },
            CaptureSpan { profile: 9, ..span },
            CaptureSpan { selector: 18, ..span },
            CaptureSpan { first: 4, ..span },
            CaptureSpan { blocks: 1, ..span },
        ] {
            assert!(Captured::matching_effect(&hits, other).is_err());
        }
    }
    #[test]
    fn preparation_can_fill_the_last_bin_without_overflow() {
        let list = ListCapture { prepared: 4095, ..Default::default() };
        assert_eq!(list.admit(1), Some(4096));
        assert_eq!(list.admit(2), None);
        assert_eq!(list.admit(u32::MAX), None);
        assert_eq!(list.prepared, 4095);
    }
    #[test]
    fn shared_pose_requires_an_enabled_parameter_in_any_material() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(0x10010, 0x20000)?;
        m.put_u32(0x20018, 2)?;
        m.put_u64(0x20010, 0x30000)?;
        for i in [0, 8] {
            m.put_u64(0x30000 + i, 0x40000 + i as u64)?;
            m.put_u64(0x40000 + i, 0x50000 + i as u64)?;
            m.put_u64(0x50c98 + i, 0x60000 + (i * 32) as u64)?;
        }
        m.put_u8(0x6010b, 1)?;
        m.write(0x60116, &0x20u16.to_le_bytes())?;
        m.put_u32(0x60128, 0xa18fb8b9)?;
        assert!(!needs_pose(&m, 0x10000)?);
        m.put_u32(0x60128, 0xa18fb8b8)?;
        m.put_u32(0x6012c, u32::MAX)?;
        assert!(!needs_pose(&m, 0x10000)?);
        m.put_u32(0x6012c, 0)?;
        assert!(needs_pose(&m, 0x10000)?);
        Ok(())
    }

    #[test]
    fn only_last_slice_tests_opposite_bank() -> Result<()> {
        let mut m = FakeMemory::default();
        assert!(shadow_bounds(&m, 23)?);
        m.put_u32(m.g(0xbed0a50), 0)?;
        m.put_u8(m.g(0xbe85980 + 0x61b0 + 0x3360), 0x80)?;
        m.put_u8(m.g(0xbe85980 + 0x61b0), 0)?;
        assert!(!shadow_bounds(&m, 26)?);
        m.put_u32(m.g(0xbed0a50), 1)?;
        assert!(shadow_bounds(&m, 26)?);
        Ok(())
    }
}
