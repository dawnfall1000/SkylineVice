//! r78: native owner of the console half of the Scaleform prepared-batch draw
//! `01A1FFA0` (`DrawRetailUiPreparedPrimitiveBatches`, Scaleform
//! `ShaderHAL::DrawProcessedPrimitive`, HAL vslot +198) with the null console
//! context `[HAL+9BA0]`. ELF VAs; PE RVA = VA + 0x10000. Static map in
//! `census/r78-sfhal-map.tsv`; installer `attach_ps5_sf_hal_draw.py`.
//!
//! The engine keeps every CPU decision: the material (`01A2043B`, native
//! receipt `startup_sf_child_material`), the uniform packing into
//! `HAL+12B0` and its dirty-range scan, the blend-mode selection, the mesh
//! cache (conversion, placement, LRU, retirement). This owner replaces only
//! the six console windows (ops 0..6, see the installer) and records one
//! Vulkan indexed draw per engine batch into the ordered UI target:
//!
//! * **Programs.** The linked pass the material selected is joined with the
//!   mounted FXDB by the same `bound_pass_is` identity the reader pipelines use,
//!   and lowered by `sv-shader` through the shared binder (`SvRoute`). At this
//!   menu the pairs are `scaleform_shaders_base2` VS 102 / `scaleform_shaders_base`
//!   PS 119 (`VBatchVertexEAlpha` / `FVertexEAlpha`) and VS 106 / PS 127
//!   (`VBatchVertexCxformEAlpha` / `FVertexCxformEAlpha`): stock capture shader
//!   hashes f2f6af20bb917844/44dbed3fe69fc2b4 and 86f7ddcb5cce2701/dd676f6833d36e5b.
//! * **Constants.** `00090520 PublishTransientShaderConstantRecord` copies the
//!   dirty vec4 range of the stage's uniform array into a transient span and
//!   publishes it as pass table F slot `[[HAL+2580]+0A]>>2` (VS) / `+0C>>2`
//!   (PS) (`ctx+5540[slot]`, record `ctx+73C0+64*slot`). The VS reads its batch
//!   rows from that span by device address (`s_load_dwordx2 s[8:9],[s10]`, then
//!   `flat_load_dwordx4` at `rows + 16*int(z*510+k)` / `z*1020` with z the
//!   UNORM8 batch index): sv-shader reflects it as the StorageBuffer
//!   `USER[2][0]+0`. Natively the exact same bytes are kept per HAL and slot (a
//!   slot without a new dirty range keeps its last span, as the context does)
//!   and uploaded as that storage buffer.
//! * **Geometry.** Vertex/index bytes are the engine's mesh-cache pages,
//!   mirrored by `startup_ui_cache_mirror` and made current at the draw;
//!   stream offset `[entry+70]`, stride `[[batch+30]]`, first index
//!   `[entry+80]>>1`, count `[entry+5C]`, UINT16. The vertex declaration record
//!   `[[[HAL+2578]+10]+10]` resolves the reflected fetches through the shared
//!   `authored_vertex_inputs` / `vk_formats` contract.
//! * **Fixed function.** The Begun state of the native child begin (depth /
//!   stencil, raster, primitive) with the pass record override and the colour
//!   id the engine selected at `01A210E6` (`word [HAL+9F02+2*idx]`), resolved
//!   through the engine interner tables (`0E389002`, `0E385E9A`, `0E384CFC`).
//!   Viewport: the native child viewport publication (bit-checked against the
//!   stock `00514F10` result at `00515217`). Scissor: the frame's pending
//!   scissor (the regular frame's own owner of `ctx+12200`).
use std::collections::HashMap;
use std::sync::Arc;

use std::num::NonZeroUsize;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

use super::child_begin::{self, BeginState};
use super::child_material::{SfChildMaterial, ordered_draw_material};
use super::{WORKER_CONTEXT, effect_bridge_result, ordered_ui_target, record_attachment_scope};
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_reader_chokes::{Lease, Recording};
use crate::startup_reader_draws::{
    self as draws, BufferSlice, DescriptorResource, DescriptorWrite, DrawCall, NativeDraw, SlotTarget, Table,
};
use crate::startup_sv_pixel_binding::binder::{self, FixedGraphics, SvRoute};
use crate::startup_ui_ingress::ordinary_targets;
use crate::startup_ui_menu_graphics as menu;

const PE: usize = 0x10000;
const OP_CONST: u32 = 0;
const OP_DECL: u32 = 1;
const OP_TEX: u32 = 2;
const OP_COLOUR: u32 = 3;
const OP_STREAMS: u32 = 4;
const OP_SUBMIT: u32 = 5;
const OP_INSTANCED: u32 = 6;
const OP_MESH_FILL: u32 = 7;

#[path = "startup_sf_mesh_fill.rs"]
mod mesh_fill;
// GPR spill written by the thunk's _SAVE (r11 slot carries R13 for op 0).
const F_R11: usize = 0;
const F_R8: usize = 3;
const F_RDI: usize = 4;
const F_RSI: usize = 5;
const F_RDX: usize = 6;
const F_RCX: usize = 7;
const F_RAX: usize = 8;
// HAL fields (01A1FFA0 / 01A20D6F..).
const HAL_CONTEXT: usize = 0x9ba0;
const HAL_SLOTS: usize = 0x2580;
const HAL_TEX_COUNT: usize = 0x9b60;
const ENTRY_INDEX_COUNT: usize = 0x5c;
const ENTRY_VERTEX_PAGE: usize = 0x60;
const ENTRY_INDEX_PAGE: usize = 0x68;
const ENTRY_VERTEX_OFFSET: usize = 0x70;
const ENTRY_INDEX_OFFSET: usize = 0x80;
const PAGE_RECORD: usize = 0x60;
const BATCH_ENTRY: usize = 0x20;
const BATCH_TYPE: usize = 0x28;
const BATCH_FORMAT: usize = 0x30;
/// Pass record flag byte: bit 2 overrides the colour id (`01A242C3..01A243BD`).
const RECORD_FLAGS: usize = 0xa;

unsafe fn rd<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

/// Pipeline key of one lowered pass under one fixed-function state.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct DrawKey {
    colour: u16,
    depth: u16,
    raster: u8,
    primitive: u8,
    stride: u32,
    attributes: Vec<(u32, i32, u32)>,
    color_format: i32,
    depth_format: i32,
    context_mask: u8,
}

#[derive(Default)]
struct HalShadow {
    /// Pass table F span per (stage 0 = VS / 1 = PS, slot): the bytes the last
    /// `00090520` publication would have copied.
    constants: HashMap<(u8, u16), Arc<Vec<u8>>>,
    /// The last published vertex declaration record (`ctx+121D0`).
    declaration: usize,
    /// Texture words count at the last draw (`HAL+9B60`), for the refusal text.
    texture_words: u32,
}

#[derive(Clone, Copy)]
struct Streams {
    draw_rbp: usize,
    batch: usize,
    entry: usize,
    vertex_record: usize,
    index_record: usize,
    vertex_offset: u64,
    stride: u32,
}

type RouteKey = (&'static str, usize, usize);

#[derive(Default)]
struct State {
    /// r124: (pass, wrappers) whose first textured draw was logged.
    textured_seen: std::collections::HashSet<(usize, Vec<usize>)>,
    shadows: HashMap<usize, HalShadow>,
    streams: Option<Streams>,
    routes: HashMap<RouteKey, SvRoute<DrawKey>>,
    draws: u64,
}

thread_local! {
    static STATE: std::cell::RefCell<State> = std::cell::RefCell::new(State::default());
}

/// `01A1FFA0` frame -> ordered parent frame, through the material owner's
/// admitted chains (ordinary ring draw or complex-mesh emit).
fn parent_of(image: usize, hal: usize, draw_rbp: usize) -> Result<(SfChildMaterial, usize)> {
    let material = ordered_draw_material(image, hal, draw_rbp)?;
    let parent = super::child_material::draw_parent(image, draw_rbp)?;
    Ok((material, parent))
}

/// Op 0, `01A20D6F`: the two stock publications of `01A20D9C..01A20E23`.
/// `eax..r8d` / `r12d..r13d` are vec4 location ranges, `ecx` / `ebx` the first
/// float of each range in the uniform array `[rbp-0xD0]`.
unsafe fn op_constants(hal: usize, regs: *const usize, rbp: usize, rbx: usize, r12: usize) -> Result<()> {
    unsafe {
        let base: usize = rd(rbp - 0xd0);
        let slots: usize = rd(hal + HAL_SLOTS);
        ensure!(base != 0 && slots != 0, "Scaleform constant publication without its uniform array or slot table");
        let vs_end = *regs.add(F_RAX) as u32 as i32;
        let vs_start = *regs.add(F_R8) as u32 as i32;
        let vs_first = *regs.add(F_RCX) as u32 as i32;
        let ps_end = r12 as u32 as i32;
        let ps_start = *regs.add(F_R11) as u32 as i32;
        let ps_first = rbx as u32 as i32;
        let mut publish = |stage: u8, word: u16, end: i32, start: i32, first: i32| -> Result<()> {
            // 01A20D8F / 01A20DE7: no slot, nothing published.
            if word == 0 {
                return Ok(());
            }
            // 01A20D9A / 01A20DF3: an empty dirty range (end <= start, e.g. the
            // stock-probed PS reset pair end -1 / start 0x7FFFFFFF) publishes
            // nothing and the slot keeps its span.
            if end <= start {
                return Ok(());
            }
            let bytes = ((end - start) as u32) << 4;
            ensure!(bytes <= 0x1_0000 && first >= 0, "Scaleform constant range {start}..{end} at {first} is not a span");
            let src = base + 4 * first as usize;
            let data = std::slice::from_raw_parts(src as *const u8, bytes as usize).to_vec();
            STATE.with_borrow_mut(|state| {
                state.shadows.entry(hal).or_default().constants.insert((stage, word >> 2), Arc::new(data));
            });
            Ok(())
        };
        publish(0, rd::<u16>(slots + 0xa), vs_end, vs_start, vs_first)?;
        publish(1, rd::<u16>(slots + 0xc), ps_end, ps_start, ps_first)
    }
}

/// Op 4, `01A211E2`: the stream-0 / index bind of the current batch.
unsafe fn op_streams(hal: usize, regs: *const usize, rbp: usize, rbx: usize) -> Result<()> {
    unsafe {
        let entry = *regs.add(F_R8);
        ensure!(entry != 0 && rbx != 0 && rd::<usize>(rbx + BATCH_ENTRY) == entry, "Scaleform batch does not own its cache entry");
        let vertex_record = *regs.add(F_RAX);
        let index_record = *regs.add(F_RSI);
        ensure!(
            vertex_record == rd::<usize>(rd::<usize>(entry + ENTRY_VERTEX_PAGE) + PAGE_RECORD)
                && index_record == rd::<usize>(rd::<usize>(entry + ENTRY_INDEX_PAGE) + PAGE_RECORD),
            "Scaleform stream records are not the cache entry's pages"
        );
        ensure!(index_record != 0, "Scaleform batch without an index record (01A211D6) is not served");
        let vertex_offset = *regs.add(F_RDX) as u64;
        ensure!(vertex_offset == rd::<u64>(entry + ENTRY_VERTEX_OFFSET), "Scaleform stream offset changed");
        let stride = *regs.add(F_RDI) as u32;
        ensure!(stride == rd::<u32>(rd::<usize>(rbx + BATCH_FORMAT)), "Scaleform stride is not the batch format size");
        let _ = hal;
        STATE.with_borrow_mut(|state| {
            state.streams = Some(Streams {
                draw_rbp: rbp,
                batch: rbx,
                entry,
                vertex_record,
                index_record,
                vertex_offset,
                stride,
            })
        });
        Ok(())
    }
}

/// r88: user-data layout and slot keys of the material's linked pass. The
/// Scaleform effect is served by the native effect registry (log: "served
/// 'scaleform_shaders_base2'"), whose `+C78` entries are 16-byte native pass
/// handles, not stock linked pass objects: `pass+0x50..+0x5B` and the stage
/// tables are not there (reading them gave the r88b "scalar user-data range 0+0";
/// the stock linker 08515353..0851536A never writes 0/0, it writes 0xFF for an
/// empty range). Native handles use the FXDB linker owner's result for the same
/// pass, exactly as the shared reader binder does (`request_user_data`); stock
/// linked passes keep the guest bytes.
fn pass_link(image: usize, pass: usize) -> Result<(binder::PassUserData, Vec<draws::SlotKey>)> {
    if crate::startup_config_bind::pass_is_native(image, pass) {
        let link = crate::startup_native_pass_slots::native_pass_link(image, pass)?
            .with_context(|| format!("Scaleform native pass handle {pass:#x} has no mounted FXDB link"))?;
        return Ok((binder::PassUserData::from_link_bytes(link.user)?, link.keys()));
    }
    // SAFETY: a non-native pass at ctx+121D8 is a stock linked pass object.
    Ok((unsafe { binder::PassUserData::read(pass)? }, unsafe { draws::pass_slots(pass)? }))
}

/// The mounted FXDB pass of the material's linked pass object.
/// FXDB identity of the material's bound pass: (readiness, effect name, technique, variation).
///
/// r89: the effect comes from the pass object's owner, never from a technique
/// ordinal search. Every Scaleform effect numbers its techniques from 0, so the
/// first `scaleform*` effect with `material.technique` is usually the wrong one:
/// r89a bound `scaleform_shaders_base2` t24 SF_BatchVertexEAlpha (VS 0-102 /
/// PS 1-119, the stock first draw) and lowered `scaleform_shaders_base` t24
/// SF_TexTGCxformAcEAlpha (PS 1-111) against the real pass's link.
pub(super) fn locate(image: usize, material: &SfChildMaterial) -> Result<(Arc<EffectReadiness>, &'static str, usize, usize)> {
    let (name, ready, effect_ordinal, pass_ordinal) =
        crate::startup_output::startup_row180_passtables::native_pass_identity(image, material.pass).with_context(|| {
            format!(
                "Scaleform pass {:#x} (effect {:#x}, key {:#x}, row {}, technique {}, pass {}) is not a native FXDB pass handle",
                material.pass, material.effect, material.key, material.row, material.technique, material.pass_index
            )
        })?;
    let (technique, variation) =
        resolve_pass(&ready, name, effect_ordinal, pass_ordinal, usize::from(material.technique), usize::from(material.pass_index))?;
    Ok((ready, name, technique, variation))
}

/// Technique/variation of pass `pass_ordinal` of effect `effect_ordinal` in `ready`.
/// The technique must be the material's and its pass range must start at the
/// material's pass index (the technique word the stock selector read).
pub(super) fn resolve_pass(
    ready: &EffectReadiness,
    name: &str,
    effect_ordinal: usize,
    pass_ordinal: usize,
    technique: usize,
    pass_index: usize,
) -> Result<(usize, usize)> {
    let entry = ready
        .effects()
        .iter()
        .find(|e| e.ordinal == effect_ordinal)
        .with_context(|| format!("{name}: effect ordinal {effect_ordinal} left the mounted readiness"))?;
    let actual = std::str::from_utf8(&ready.catalog().bytes()[entry.name.clone()]).unwrap_or("");
    ensure!(actual == name, "pass registry names {name} for effect ordinal {effect_ordinal}, readiness has {actual}");
    let t = entry
        .techniques
        .iter()
        .find(|t| t.ordinal == technique)
        .with_context(|| format!("{name} has no technique {technique}"))?;
    ensure!(
        t.passes.start == pass_index && t.passes.contains(&pass_ordinal),
        "{name} technique {technique} covers passes {:?}; the material selected pass {pass_index} and bound pass {pass_ordinal}",
        t.passes
    );
    let variation = pass_ordinal - t.passes.start;
    entry.pass(technique, variation).with_context(|| format!("{name} technique {technique} without its pass {variation}"))?;
    Ok((technique, variation))
}

/// The 01A1FFA0 caller of this draw frame, by its ELF return word.
pub(super) fn route_name(image: usize, draw_rbp: usize) -> String {
    // SAFETY: `draw_rbp` is the live 01A1FFA0 frame of the current op.
    let ret = unsafe { rd::<usize>(draw_rbp + 8) }.wrapping_sub(image + PE);
    match ret {
        0x0051_28E2 => "viewport batch flush 005128E2".to_owned(),
        0x0051_3FC8 => "ordered ring 00513FC8".to_owned(),
        0x01A1_FE96 => {
            // SAFETY: the emit frame of a live complex-mesh draw.
            let emit_ret = unsafe { rd::<usize>(rd::<usize>(draw_rbp) + 8) }.wrapping_sub(image + PE);
            match emit_ret {
                0x0051_4081 => "complex mesh 01A1FE96 via ring item emit 00514081".to_owned(),
                0x0051_29B6 => "complex mesh 01A1FE96 via batch flush emit 005129B6".to_owned(),
                other => format!("complex mesh 01A1FE96 via unknown emit caller {other:#010x}"),
            }
        }
        other => format!("unknown caller {other:#010x}"),
    }
}

/// Program ids of a graphics pass, for refusal messages (`VS f-o / PS f-o`).
pub(super) fn program_ids(stages: &PassStages) -> String {
    match stages {
        PassStages::Graphics { vertex, fragment, .. } => format!(
            "VS {}-{} / PS {}",
            vertex.family,
            vertex.ordinal,
            fragment.map_or_else(|| "none".to_owned(), |f| format!("{}-{}", f.family, f.ordinal))
        ),
        PassStages::Unlowered(reason) => format!("unlowered ({reason})"),
        _ => "non-graphics pass".to_owned(),
    }
}

fn enabled_features() -> Result<crate::vk_device::EnabledShaderFeatures> {
    let guard = crate::vk_device::lock_renderer_pool()?;
    let pool = guard.as_ref().context("no renderer device for the Scaleform lowering")?;
    Ok(pool.enabled_shader_features)
}

/// Op 5, `01A21269`: the native indexed draw of the current batch.
unsafe fn op_submit(image: usize, hal: usize, regs: *const usize, rbp: usize, rbx: usize) -> Result<()> {
    unsafe {
        let count = *regs.add(F_RSI) as u32;
        let first_index = *regs.add(F_RDX) as u32;
        let streams = STATE.with_borrow_mut(|s| s.streams.take()).context("Scaleform submit without its stream bind (01A211E2)")?;
        ensure!(streams.draw_rbp == rbp && streams.batch == rbx, "Scaleform submit is not the bound batch");
        let entry = streams.entry;
        ensure!(
            count != 0 && count == rd::<u32>(entry + ENTRY_INDEX_COUNT)
                && u64::from(first_index) == rd::<u64>(entry + ENTRY_INDEX_OFFSET) >> 1,
            "Scaleform submit range is not the cache entry's"
        );
        ensure!(rd::<u32>(rbx + BATCH_TYPE) != 2, "instanced Scaleform batch reached the indexed submit");
        let (material, parent) = parent_of(image, hal, rbp)?;
        submit_indexed(image, hal, streams, count, first_index, material, parent, false)
    }
}

unsafe fn submit_indexed(
    image: usize, hal: usize, streams: Streams, count: u32, first_index: u32,
    material: SfChildMaterial, parent: usize, mesh: bool,
) -> Result<()> {
    unsafe {
        let Streams { entry, draw_rbp: rbp, batch: rbx, .. } = streams;
        let colour_override = material.record_bytes[RECORD_FLAGS] & 4 != 0;
        let begun: BeginState = child_begin::with_begun(image, hal, parent, |state, _| Ok(*state))?;
        let colour = if colour_override { material.state.colour } else { begun.colour };
        let primitive = begun.primitive.context("Scaleform draw before the begin selected a primitive (0050E4AB)")?;
        ensure!(primitive == 4, "Scaleform primitive code {primitive} is not the triangle list");
        let raster = material.state.raster.or(begun.raster).context("Scaleform draw without a raster id")?;
        let depth_id = material.state.depth_stencil;
        let stencil_reference = material.state.stencil_reference;
        let (declaration, constants) = STATE.with_borrow(|s| {
            let shadow = s.shadows.get(&hal);
            (shadow.map_or(0, |h| h.declaration), shadow.map(|h| h.constants.clone()).unwrap_or_default())
        });
        ensure!(declaration != 0, "Scaleform draw without a vertex declaration (01A20E69)");

        let (readiness, effect, technique, variation) = locate(image, &material)?;
        let pass_stages: &PassStages = &readiness
            .effect(effect)
            .and_then(|entry| entry.pass(technique, variation))
            .context("located Scaleform pass vanished")?
            .stages;
        let route = if mesh { "indexed mesh fill 08D063CC".to_owned() } else { route_name(image, rbp) };
        // Every refusal past this point names the material, the FXDB pass and its programs.
        let identity = format!(
            "{effect} technique {technique}.{variation} (key {:#x}, row {}, pass {}, {}), route {}",
            material.key,
            material.row,
            material.pass_index,
            program_ids(pass_stages),
            route
        );
        let route_key: RouteKey = (effect, technique, variation);
        let enabled = enabled_features()?;
        let (user, slots) = pass_link(image, material.pass).with_context(|| identity.clone())?;
        // r124 / r295 / r321: the null-context textured arm. Each table-B slot of the
        // pass resolves from this thread's persistent mirror of the console slot table
        // (every guard B / C report of 01A22D20, last wins, kept across submits); a slot
        // stock cleared or never published binds the shared zero image. The bind window
        // since the previous submit only drives logging. Other non-F slots keep their refusal.
        let technique_name = format!("{effect} technique {technique}.{variation}");
        let binds = crate::startup_sf_publish::null_texture::take();
        let texture = if slots.iter().any(|k| k.table == Table::B) {
            let arms = crate::startup_sf_publish::null_texture::arm(image, &binds, &slots, &technique_name)
                .with_context(|| format!("{identity}: textured pass slots {slots:?}"))?;
            let wrappers: Vec<usize> = arms.arms.iter().map(|a| a.wrapper).collect();
            let first = STATE.with_borrow_mut(|s| s.textured_seen.insert((material.pass, wrappers)));
            Some(TexturedArm { arms: arms.arms, zero: arms.zero, first, identity: identity.clone() })
        } else {
            crate::startup_sf_publish::null_texture::log_dropped(
                "untextured null-context submit",
                &binds,
                binds.binds.iter().map(|b| format!("{b:x?}")),
            );
            None
        };
        let target = ordered_ui_target(image, parent)?;
        ensure!(target.renderer().get() == hal, "Scaleform draw on a foreign ordered renderer");
        let title_color = target.title_color().get();
        // r78: the HAL draws into the top of its surface stack; only the BeginDisplay
        // default target over the selected records is served by the ordered UI pass.
        unsafe {
            super::sf_default_target::require_default_target_top(
                hal,
                target.title_color().get(),
                target.title_depth().map(NonZeroUsize::get),
            )
        }?;

        // Native state outside the guest scope: targets and the recording.
        let (color_format, extent, context_mask, scissor, depth_format, attachment_images) = WORKER_CONTEXT.with_borrow(|context| -> Result<_> {
            let frame = context.first_frame.as_ref().context("missing ordered UI recording")?;
            let ui = frame.regular_ui.as_ref().context("missing ordered UI state")?;
            ensure!(!ui.ordered_content.temps.is_active(), "Scaleform draw into a temporary target is not served yet");
            let pass = frame.regular_pass.as_ref().context("missing selected UI pass")?;
            let color = pass.color.as_ref().context("missing UI colour")?.0.binding();
            // r86: the scope attaches the selected depth (and its stencil plane for a
            // combined format): the pipeline must name the same formats.
            let depth_format = pass.depth.as_ref().map_or(vk::Format::UNDEFINED, |(t, _)| t.binding().format);
            let mask = ui
                .ordered_content
                .output_masks
                .iter()
                .flatten()
                .find(|(renderer, _)| renderer.get() == hal)
                .map_or(0xf, |(_, mask)| *mask);
            let attachments = [Some(*color.image), pass.depth.as_ref().map(|(t, _)| *t.binding().image)];
            Ok((color.format, color.extent, mask, frame.pending_scissor, depth_format, attachments))
        })?;
        // r300: a sampled keyed target that is also an attachment of the pass this draw
        // renders into is a real feedback loop: refuse it by name.
        if let Some(textured) = texture.as_ref() {
            let attachments: Vec<vk::Image> = attachment_images.into_iter().flatten().collect();
            for arm in &textured.arms {
                if let crate::startup_reader_chokes::NativeBinding::Image { owner, image: sampled, .. } = &arm.binding {
                    if *owner == crate::startup_sf_publish::keyed_plane::KEYED_SAMPLE_OWNER {
                        crate::startup_sf_publish::keyed_plane::ensure_not_attachment(
                            *sampled, &attachments, &format!("{identity}: record {:#x} slot {:?}", arm.record, arm.key),
                        )?;
                    }
                }
            }
        }
        let viewport_words = super::child_viewport::published_viewport(image, parent)?;
        let (viewport, _) = menu::menu_rectangles(viewport_words, [0, 0, extent.width as i32, extent.height as i32], extent)?;

        let at = |va: usize| image + PE + va;
        ensure!(
            (colour as usize) < menu::POOL_IDS && (depth_id as usize) < menu::POOL_IDS && (raster as usize) < menu::POOL_IDS,
            "Scaleform state id outside the interner pools {:?}",
            (colour, depth_id, raster)
        );
        let color_key: [u8; 0x44] = rd(at(menu::COLOR_TABLE) + colour as usize * menu::COLOR_RECORD);
        let decl = menu::vertex_decl::read_declaration(image, declaration)?;
        let (vertex_lease, vertex_buffer, index_lease, index_buffer) =
            crate::startup_ui_cache_mirror::draw_entry(image, entry)?;
        let batch = Batch {
            ids: (colour, depth_id, raster, primitive),
            colour_slot: color_key[4..12].try_into().unwrap(),
            depth_key: rd(at(menu::DEPTH_TABLE) + depth_id as usize * menu::DEPTH_RECORD),
            raster_key: rd(at(menu::RASTER_TABLE) + raster as usize * menu::RASTER_RECORD),
            context_mask,
            stencil_reference,
            declaration: decl,
            stride: streams.stride,
            color_format,
            depth_format,
            viewport,
            scissor,
            vertex: BufferSlice { buffer: vertex_buffer, offset: streams.vertex_offset, range: vk::WHOLE_SIZE, lease: vertex_lease },
            index: BufferSlice { buffer: index_buffer, offset: 0, range: vk::WHOLE_SIZE, lease: index_lease },
            count,
            first_index,
        };
        let device = device_handle()?;
        // r321 (G3/G4): the words stock copies to the pass value base, and the sampler bank
        // resolved only for plans that index it.
        let mut bank = || crate::startup_sf_publish::null_texture::hal_sampler_bank(image, hal);
        let mut zero = |kind: &sv_shader::DescKind| crate::startup_sf_publish::null_texture::zero_binding(image, kind);
        let mut inputs = DrawInputs {
            image,
            words: crate::startup_sf_publish::null_texture::hal_user_words(hal),
            bank: &mut bank,
            zero: &mut zero,
        };
        let (draw, blend) = STATE.with_borrow_mut(|state| -> Result<_> {
            if !state.routes.contains_key(&route_key) {
                let route = SvRoute::from_pass(&readiness, effect, technique, variation, pass_stages, enabled)
                    .with_context(|| format!("{effect} technique {technique} variation {variation}: sv-shader lowering"))?;
                state.routes.insert(route_key, route);
            }
            let route = state.routes.get_mut(&route_key).unwrap();
            native_draw(route, &device, &readiness, pass_stages, &user, &slots, &batch, &constants, texture.as_ref(), &mut inputs, &mut |bytes| {
                draws::upload(image, bytes, vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::UNIFORM_BUFFER)
            })
        })
        .with_context(|| identity.clone())?;
        record(image, parent, &draw)?;
        let stride = batch.stride;
        let n = STATE.with_borrow_mut(|s| {
            s.draws += 1;
            s.draws
        });
        if n <= 64 || n % 1024 == 0 {
            sv_core::startup_guard_log::log_now(&format!(
                "SkylineVice sf-hal draw #{n}: {identity} count {count} first {first_index} stride {} colour id {colour} blend {:?}/{:?} batch {rbx:#x} entry {entry:#x}",
                stride, blend.src_color_blend_factor, blend.dst_color_blend_factor
            ));
        }
        if sv_core::svtrace::on() {
            sv_core::svtrace::emit("native.draw", |e| {
                e.site(if mesh { 0x08d0_63cc } else { sv_core::sym!("SubmitRetailUiIndexedBatch") as u64 })
                    .owner("ui.sf_hal_draw")
                    .u("count", u64::from(count))
                    .u("first_index", u64::from(first_index))
                    .u("instances", 1)
                    .u("stride", u64::from(stride))
                    .x("colour_id", u64::from(colour))
                    .u("technique", technique as u64)
                    .u("variation", variation as u64)
                    .s("effect", effect)
                    .s("route", &route);
                // r91: the draw is recorded into the regular pass colour whose
                // title identity is the default target's colour record (the
                // record the blit targets and the composite samples).
                e.target(title_color as u64, color_format.as_raw(), extent.width, extent.height)
                    .f("vp_x", f64::from(viewport.x)).f("vp_y", f64::from(viewport.y))
                    .f("vp_w", f64::from(viewport.width)).f("vp_h", f64::from(viewport.height))
                    .i("sc_x", i64::from(scissor.offset.x)).i("sc_y", i64::from(scissor.offset.y))
                    .u("sc_w", u64::from(scissor.extent.width)).u("sc_h", u64::from(scissor.extent.height));
            });
        }
        Ok(())
    }
}

/// Engine-derived state of one prepared batch, read from the title by
/// `op_submit` (or from a stock capture by the replay fixture).
pub(super) struct Batch {
    /// (colour, depth/stencil, raster, primitive) interner ids: the pipeline key.
    pub ids: (u16, u16, u8, u8),
    /// Colour interner record bytes 4..12 (`0E389002` table).
    pub colour_slot: [u8; 8],
    pub depth_key: [u8; 24],
    pub raster_key: [u8; 16],
    pub context_mask: u8,
    pub stencil_reference: u32,
    pub declaration: menu::vertex_decl::Declaration,
    pub stride: u32,
    pub color_format: vk::Format,
    /// Selected depth attachment format of the scope (`UNDEFINED` without one).
    pub depth_format: vk::Format,
    pub viewport: vk::Viewport,
    pub scissor: vk::Rect2D,
    pub vertex: BufferSlice,
    pub index: BufferSlice,
    pub count: u32,
    pub first_index: u32,
}

/// r302 / r321: the sampler shape of a plan, read from the plan itself.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum TexturedKind {
    /// The plan reflects the global sampler bank: the user dwords carrying a bank
    /// sampler id (`[HAL+9B50]` words) index it.
    Sampler,
    /// No sampler binding: images are read by texel fetch; scalar dwords are plain values.
    SamplerLess,
}

/// Case (c) stays a refusal only for a plan that reflects a sampler (the global bank,
/// or a SAMPLER / COMBINED_IMAGE_SAMPLER that is not a static sampler) but has no user
/// value dword to index it.
pub(super) fn textured_kind(plan: &binder::BindPlan) -> Result<TexturedKind> {
    use binder::Source;
    let bank = plan.bindings.iter().any(|b| matches!(b.source, Source::GlobalSamplers | Source::GlobalSamplerCount));
    let sampler = bank
        || plan.bindings.iter().any(|b| {
            matches!(b.ty, vk::DescriptorType::SAMPLER | vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                && !matches!(b.source, Source::StaticSampler(_))
        });
    if sampler && plan.value_dwords.is_empty() {
        let bindings = plan.bindings.iter().map(|b| format!("({} {:?} {:?} {:?})", b.binding, b.ty, b.slot, b.source)).collect::<Vec<_>>().join(" ");
        bail!("Scaleform plan reflects a sampler binding but has no user value dword to index it; bindings {bindings}");
    }
    Ok(if bank { TexturedKind::Sampler } else { TexturedKind::SamplerLess })
}

/// r321 (G3): the value of every planned scalar user dword, as stock publishes it.
#[derive(Debug, Default, PartialEq)]
pub(super) struct UserValues {
    pub values: HashMap<(vk::ShaderStageFlags, u16), u32>,
    /// Dwords whose value is a bank sampler id: (stage, dword, id, spec).
    pub samplers: Vec<(vk::ShaderStageFlags, u16, u32, crate::startup_state_registry::SamplerSpec)>,
    /// Planned dwords outside `[base, base + [HAL+9B60])`: stock publishes nothing there
    /// this draw (the context keeps an older value); native pushes zero, logged once.
    pub unpublished: Vec<(vk::ShaderStageFlags, u16)>,
    pub bank: Option<crate::startup_sf_publish::null_texture::SamplerBank>,
}

/// Stock copies `[HAL+9B60]` words from `[HAL+9B50]` into consecutive user dwords from
/// the pass value base `byte [pass+0x56]` for every stage (01A1FFA0.c:1562-1637, the
/// SetShRegisterRange at :1669 / :1688): dword `d` takes `words[d - base]`. Only a
/// `Sampler` plan resolves the bank (`bank` is not called otherwise, G4); there every
/// published word the bank holds is a sampler index (01A1FFA0.c:779, :1443 and
/// 08CF5660.c:28 store only bank ids), the rest are plain values.
pub(super) fn user_values(
    plan: &binder::BindPlan,
    user: &binder::PassUserData,
    words: &[u32],
    kind: &TexturedKind,
    bank: &mut dyn FnMut() -> Result<crate::startup_sf_publish::null_texture::SamplerBank>,
) -> Result<UserValues> {
    let base = user.value_range.map(|(b, _)| u16::from(b));
    let mut out = UserValues::default();
    let mut published = vec![];
    for &(stage, d) in &plan.value_dwords {
        match base.and_then(|b| d.checked_sub(b)).and_then(|i| words.get(usize::from(i))) {
            Some(&w) => {
                out.values.insert((stage, d), w);
                published.push((stage, d, w));
            }
            None => {
                out.values.insert((stage, d), 0);
                out.unpublished.push((stage, d));
            }
        }
    }
    if *kind == TexturedKind::Sampler {
        let bank = bank().context("Scaleform plan indexes the global sampler bank")?;
        for &(stage, d, w) in &published {
            if let Some((_, spec)) = bank.spec_of(w) {
                out.samplers.push((stage, d, w, spec));
            }
        }
        ensure!(
            !out.samplers.is_empty(),
            "Scaleform plan indexes the global sampler bank, but none of its user dwords {:?} carries a bank sampler id \
             (value base {base:?}, HAL words {words:#x?}, manager {:#x} bank {:?})",
            plan.value_dwords, bank.manager, bank.ids
        );
        out.bank = Some(bank);
    }
    Ok(out)
}

/// r321: what `native_draw` takes from the live HAL (fixtures supply their own).
pub(super) struct DrawInputs<'a> {
    pub image: usize,
    /// `[HAL+9B60]` words from `[HAL+9B50]` (`null_texture::hal_user_words`).
    pub words: Vec<u32>,
    /// The HAL renderer's sampler bank; called only for plans that index it.
    pub bank: &'a mut dyn FnMut() -> Result<crate::startup_sf_publish::null_texture::SamplerBank>,
    /// The shared zero image for a reflected sampled image.
    pub zero: &'a mut dyn FnMut(&sv_shader::DescKind) -> Result<crate::startup_reader_chokes::NativeBinding>,
}

/// r124 / r295 / r321: the textured arm of one null-context draw: per table-B slot of
/// the pass, the native plane stock's slot table holds or the zero image.
pub(super) struct TexturedArm {
    pub arms: Vec<crate::startup_sf_publish::null_texture::NullTextureArm>,
    /// Slots stock cleared or never published: they bind the shared zero image.
    pub zero: Vec<(draws::SlotKey, crate::startup_sf_publish::null_texture::ZeroSlot)>,
    /// Log the first draw of this (pass, wrapper).
    pub first: bool,
    pub identity: String,
}

impl TexturedArm {
    fn arm_for(&self, slot: &draws::SlotKey) -> Option<&crate::startup_sf_publish::null_texture::NullTextureArm> {
        self.arms.iter().find(|a| a.key == *slot)
    }

    fn zero_for(&self, slot: &draws::SlotKey) -> bool {
        self.zero.iter().any(|(k, _)| k == slot)
    }
}

/// The native half of `01A21276`: pipeline from the lowered pass under the
/// engine fixed state, the pass-table F constant spans as their reflected
/// buffers, the mesh-cache streams, one UINT16 indexed draw. No title memory.
#[allow(clippy::too_many_arguments)]
pub(super) fn native_draw(
    route: &mut SvRoute<DrawKey>,
    device: &ash::Device,
    readiness: &EffectReadiness,
    pass_stages: &PassStages,
    user: &binder::PassUserData,
    slots: &[draws::SlotKey],
    batch: &Batch,
    constants: &HashMap<(u8, u16), Arc<Vec<u8>>>,
    texture: Option<&TexturedArm>,
    inputs: &mut DrawInputs<'_>,
    upload: &mut dyn FnMut(&[u8]) -> Result<BufferSlice>,
) -> Result<(NativeDraw, vk::PipelineColorBlendAttachmentState)> {
    let (colour, depth_id, raster, primitive) = batch.ids;
    let blend = menu::blend_state(batch.colour_slot, batch.context_mask)?;
    ensure!(
        ![blend.src_color_blend_factor, blend.dst_color_blend_factor, blend.src_alpha_blend_factor, blend.dst_alpha_blend_factor]
            .iter()
            .any(|f| matches!(*f, vk::BlendFactor::CONSTANT_COLOR | vk::BlendFactor::ONE_MINUS_CONSTANT_COLOR)),
        "Scaleform blend uses blend constants (ctx+121C0 has no native producer)"
    );
    let depth = menu::depth_stencil_state(batch.depth_key, batch.depth_format, batch.stencil_reference)?;
    let stencil_format = if super::restore::depth_aspects(batch.depth_format)
        .contains(vk::ImageAspectFlags::STENCIL) { batch.depth_format } else { vk::Format::UNDEFINED };
    let cull = menu::raster_cull(batch.raster_key)?;
    let programs: Vec<_> = route.stages.iter().map(binder::LoweredStage::program).collect();
    let mut plan = binder::plan(user, slots, &programs).context("Scaleform binder plan")?;
    let bindings_of = |plan: &binder::BindPlan| {
        plan.bindings.iter().map(|b| format!("({} {:?} {:?} {:?})", b.binding, b.ty, b.slot, b.source)).collect::<Vec<_>>().join(" ")
    };
    // r321 (G3/G4): scalar user dwords take the words stock publishes from [HAL+9B50];
    // the dwords carrying a bank sampler id index the global bank. An untextured plan
    // without value dwords keeps its previous path.
    let kind = match texture {
        None if plan.value_dwords.is_empty() => TexturedKind::SamplerLess,
        _ => textured_kind(&plan).with_context(|| format!("Scaleform plan bindings {}", bindings_of(&plan)))?,
    };
    let user_values = user_values(&plan, user, &inputs.words, &kind, &mut *inputs.bank)?;
    for &(stage, d) in &user_values.unpublished {
        sv_core::startup_guard_log::observe_once("Scaleform user dword outside the published HAL words", u64::from(d) | (u64::from(stage.as_raw()) << 16), || {
            format!(
                "SkylineVice sf-hal: {stage:?} user dword {d} of {} is outside the value base {:?} + {} HAL words; pushed 0 (stock leaves an older context value); continues",
                route.identity(), user.value_range, inputs.words.len()
            )
        });
    }
    match (texture, &kind) {
        (_, TexturedKind::Sampler) => {
            plan.set_title_image(inputs.image)?;
            plan.set_bank_samplers(user_values.samplers.clone())
                .with_context(|| format!("Scaleform plan bindings {}", bindings_of(&plan)))?;
        }
        (Some(_), TexturedKind::SamplerLess) => {
            plan.set_title_image(inputs.image)?;
            plan.set_sampler_less_textured().with_context(|| format!("textured Scaleform plan bindings {}", bindings_of(&plan)))?;
        }
        (None, TexturedKind::SamplerLess) => {}
    }
    ensure!(plan.owner_claims.is_empty(), "sv-shader binder: unserved {:?}", plan.owner_claims);
    // Every slot-served binding of the plan (sampled planes and zero slots check against it).
    let planned_b: HashMap<draws::SlotKey, binder::PlannedBinding> =
        plan.bindings.iter().filter_map(|b| b.slot.filter(|k| k.table == Table::B).map(|k| (k, b.clone()))).collect();
    let plan_bindings = bindings_of(&plan);
    // SlotKey.stage is the engine pass-table index, not the shader stage: the
    // reading shader comes from the planned binding (VS span = [[HAL+2580]+0A],
    // PS span = +0C, op 0).
    let readers: HashMap<draws::SlotKey, vk::ShaderStageFlags> =
        plan.bindings.iter().filter_map(|b| b.slot.map(|k| (k, b.stages))).collect();
    let vs = route.stages.iter().find(|s| s.flags == vk::ShaderStageFlags::VERTEX).context("no lowered VS")?;
    let attributes: Vec<_> = crate::startup_reader_pipelines::authored_vertex_inputs(
        readiness,
        pass_stages,
        &vs.lowered,
        batch.declaration.flags,
        &batch.declaration.words,
        &[batch.stride],
    )?
    .into_iter()
    .map(|a| vk::VertexInputAttributeDescription { location: a.location, binding: a.binding, format: a.format, offset: a.offset })
    .collect();
    ensure!(attributes.iter().all(|a| a.binding == 0), "Scaleform vertex input on a second stream");
    let bindings = [vk::VertexInputBindingDescription { binding: 0, stride: batch.stride, input_rate: vk::VertexInputRate::VERTEX }];
    let blends = [blend];
    let formats = [batch.color_format];
    let fixed = FixedGraphics {
        vertex_bindings: &bindings,
        vertex_attributes: &attributes,
        topology: vk::PrimitiveTopology::TRIANGLE_LIST,
        raster: FixedGraphics::fill(cull, vk::FrontFace::COUNTER_CLOCKWISE),
        blend: &blends,
        blend_constants: [0.; 4],
        depth: &depth,
        color_formats: &formats,
        depth_format: batch.depth_format,
        stencil_format,
        samples: vk::SampleCountFlags::TYPE_1,
        overestimate: false,
    };
    let key = DrawKey {
        colour,
        depth: depth_id,
        raster,
        primitive,
        stride: batch.stride,
        attributes: attributes.iter().map(|a| (a.location, a.format.as_raw(), a.offset)).collect(),
        color_format: batch.color_format.as_raw(),
        depth_format: batch.depth_format.as_raw(),
        context_mask: batch.context_mask,
    };
    let identity = route.identity().clone();
    let pushed = user_values.values.clone();
    let values = move |stage: vk::ShaderStageFlags, d: u16| pushed.get(&(stage, d)).copied();
    let pipeline = route.finish_pipeline(device, &identity, &key, &fixed, batch.viewport, batch.scissor, vec![], plan, values)?;
    // Engine pass-table F slots: the native copies of the published spans.
    let mut descriptors = pipeline.extra_descriptors.clone();
    let mut zero_leases: Vec<Lease> = vec![];
    for (slot, target) in &pipeline.slots {
        match target {
            SlotTarget::Unused => {}
            // r124: the null-context textured arm's sampled plane, for exactly the slot
            // its recorded slot word names. A separate SAMPLED_IMAGE write (the lowered PS
            // reads the image and the global sampler bank separately; the bank is the
            // per-draw sampler write): VUID-VkWriteDescriptorSet-descriptorType-00337 (the
            // view has SAMPLED usage, checked by check_native) and -04149 (SHADER_READ_ONLY
            // layout, applied by ImageUse::Sampled in prepare_reads).
            SlotTarget::Descriptor { set, binding, ty, sampler, .. }
                if slot.table == Table::B && texture.and_then(|t| t.arm_for(slot)).is_some() =>
            {
                let arm = texture.and_then(|t| t.arm_for(slot)).unwrap();
                ensure!(*ty == vk::DescriptorType::SAMPLED_IMAGE, "Scaleform sampled slot {slot:?} is planned as {ty:?}");
                let planned = planned_b.get(slot).with_context(|| format!("Scaleform sampled slot {slot:?} has no planned binding"))?;
                binder::check_native(planned, &arm.binding)?;
                descriptors.push(DescriptorWrite {
                    set: *set,
                    binding: *binding,
                    ty: *ty,
                    sampler: *sampler,
                    resource: DescriptorResource::Image { binding: arm.binding.clone(), layout_use: crate::startup_reader_chokes::ImageUse::Sampled },
                });
            }
            // r321 (G2): a slot stock cleared or never published: the shared zero image, so
            // the statically used descriptor is valid (VUID-vkCmdDrawIndexed-None-08114) and
            // the shader reads zeros as from stock's null T#.
            SlotTarget::Descriptor { set, binding, ty, sampler, .. }
                if slot.table == Table::B && texture.is_some_and(|t| t.zero_for(slot)) =>
            {
                ensure!(*ty == vk::DescriptorType::SAMPLED_IMAGE, "Scaleform zero slot {slot:?} is planned as {ty:?}");
                let planned = planned_b.get(slot).with_context(|| format!("Scaleform zero slot {slot:?} has no planned binding"))?;
                let zero = (inputs.zero)(&planned.kind).with_context(|| format!("Scaleform zero slot {slot:?}"))?;
                binder::check_native(planned, &zero)?;
                if let crate::startup_reader_chokes::NativeBinding::Image { lease, .. } = &zero {
                    zero_leases.push(lease.clone());
                }
                descriptors.push(DescriptorWrite {
                    set: *set,
                    binding: *binding,
                    ty: *ty,
                    sampler: *sampler,
                    resource: DescriptorResource::Image { binding: zero, layout_use: crate::startup_reader_chokes::ImageUse::Sampled },
                });
            }
            SlotTarget::Descriptor { set, binding, ty, sampler, .. } => {
                // R33: only A/C/D table slots (and a B slot no table answer covers) refuse.
                ensure!(slot.table == Table::F, "Scaleform pass reads {slot:?}, which has no native owner");
                let stage = match readers.get(slot).copied() {
                    Some(vk::ShaderStageFlags::VERTEX) => 0u8,
                    Some(vk::ShaderStageFlags::FRAGMENT) => 1u8,
                    other => bail!("Scaleform constant slot {slot:?} read by {other:?}, not one shader stage"),
                };
                let bytes = constants
                    .get(&(stage, slot.slot))
                    .with_context(|| format!("Scaleform pass reads constant slot {slot:?} that was never published"))?;
                let span = upload(bytes)?;
                descriptors.push(DescriptorWrite { set: *set, binding: *binding, ty: *ty, sampler: *sampler, resource: DescriptorResource::Buffer(span) });
            }
            other => bail!("Scaleform pass slot {slot:?} needs {other:?}"),
        }
    }
    let draw = NativeDraw {
        pipeline: pipeline.pipeline,
        layout: pipeline.layout,
        set_layouts: pipeline.set_layouts.clone(),
        immutable_samplers: pipeline.immutable_samplers,
        descriptors,
        vertex: vec![(0, batch.vertex.clone())],
        index: Some((batch.index.clone(), vk::IndexType::UINT16)),
        call: DrawCall::Indexed { index_count: batch.count, first_index: batch.first_index, vertex_offset: 0, instances: 1 },
        viewport: batch.viewport,
        scissor: batch.scissor,
        push: pipeline.push.clone(),
        leases: texture
            .into_iter()
            .flat_map(|t| t.arms.iter().map(|a| a.lease.clone()))
            .chain(zero_leases)
            .chain([pipeline.lease.clone() as Lease])
            .collect(),
    };
    if let Some(t) = texture.filter(|t| t.first) {
        for arm in &t.arms {
            if let crate::startup_reader_chokes::NativeBinding::Image { image, view, format, extent, .. } = &arm.binding {
                let sampler_text = match &user_values.bank {
                    Some(bank) => format!("bank sampler dwords {:?} (manager {:#x} bank {:?})",
                        user_values.samplers.iter().map(|(st, d, id, _)| (*st, *d, *id)).collect::<Vec<_>>(), bank.manager, bank.ids),
                    None => "no sampler (texel fetch)".to_owned(),
                };
                sv_core::startup_guard_log::log_now(&format!(
                    "SkylineVice sf-hal first textured draw: {} plane of {} record {:#x} (wrapper {:#x}, word {:#x}, slot {:?}) native image {image:?} view {view:?} {format:?} {}x{}; {sampler_text}; zero slots {:?}; user words {:#x?}; plan bindings {plan_bindings}",
                    t.identity, t.arms.len(), arm.record, arm.wrapper, arm.word, arm.key, extent.width, extent.height,
                    t.zero, inputs.words
                ));
            }
        }
    }
    Ok((draw, blend))
}

fn device_handle() -> Result<Arc<ash::Device>> {
    crate::vk_device::with_startup_device(|_, _, device| Ok(Arc::new(device.clone())))
}

/// Record `draw` in the ordered UI target of `parent` (LOAD/STORE scope of the
/// selected regular pass; leases retained until the recording's fence).
fn record(image: usize, parent: usize, draw: &NativeDraw) -> Result<()> {
    let target = ordered_ui_target(image, parent)?;
    let device = device_handle()?;
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let frame = context.first_frame.as_mut().context("missing ordered UI recording")?;
        let active = frame.commands.active().context("missing active command buffer")?;
        let key = active.key();
        ensure!(key == target.frame(), "Scaleform draw outside its ordered recording");
        let mut leases: Vec<Lease> = Vec::new();
        let result = {
            let mut retain = |lease: Lease| -> Result<()> {
                leases.push(lease);
                Ok(())
            };
            let mut rec = Recording {
                device: &device,
                command: active.command_buffer(),
                frame: key.generation(),
                key: Some(key),
                dynamic_rendering: true,
                retain: &mut retain,
            };
            unsafe { draws::prepare_reads(&mut rec, image, draw) }?;
            let pass = frame.regular_pass.as_mut().context("missing selected UI pass")?;
            let full = vk::Rect2D { offset: vk::Offset2D::default(), extent: target.extent() };
            let targets = ordinary_targets(&frame.commands, pass, target.title_color(), target.title_depth(), full)?;
            unsafe {
                record_attachment_scope(&device, &frame.commands, active, pass, &targets, || draws::record_in_scope(&mut rec, draw))
            }
        };
        for lease in leases {
            frame.commands.retain(key, lease)?;
        }
        result
    })
}

/// # Safety
/// Called only by the byte-checked `01A1FFA0` cuts with a null `[HAL+9BA0]`:
/// `regs` is the thunk's GPR spill, `rbp` the `01A1FFA0` frame, `rbx`/`r12`
/// the live callee-saved registers (batch / HAL).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_sf_hal_draw(
    image: usize,
    op: u32,
    regs: *const usize,
    rbp: usize,
    rbx: usize,
    r12: usize,
) -> u32 {
    effect_bridge_result("Scaleform prepared-batch draw", || unsafe {
        ensure!(image != 0 && !regs.is_null() && rbp != 0, "missing Scaleform draw frame");
        if op == OP_MESH_FILL {
            mesh_fill::record_fill(image, rbp, *regs.add(F_RDI))?;
            return Ok(1);
        }
        let hal: usize = rd(rbp - 0xb0);
        ensure!(hal != 0 && rd::<usize>(hal + HAL_CONTEXT) == 0, "Scaleform draw with a console context");
        // r125: HAL class described, not required.
        if rd::<usize>(hal) != image + PE + sv_core::sym!("RetailFrameCleanupVtableA") {
            let vt = rd::<usize>(hal);
            sv_core::startup_guard_log::observe_once("Scaleform draw HAL class", vt as u64, || format!("HAL {hal:#x} vptr {vt:#x}; continues"));
        }
        match op {
            OP_CONST => {
                // 01A20D76: the constant owner is [HAL+2560]; only the HAL itself is mapped.
                ensure!(rd::<usize>(hal + 0x2560) == hal, "Scaleform constant owner [HAL+2560] is not the HAL");
                op_constants(hal, regs, rbp, rbx, r12)?;
            }
            OP_DECL => {
                let record = *regs.add(F_RAX);
                ensure!(record != 0, "null Scaleform vertex declaration");
                STATE.with_borrow_mut(|s| s.shadows.entry(hal).or_default().declaration = record);
            }
            OP_TEX => {
                // The words at HAL+9B50 are console image descriptors; a textured
                // pass is refused at the draw by the binder (no native image slot).
                let count: u32 = rd(*regs.add(F_RCX) + HAL_TEX_COUNT);
                STATE.with_borrow_mut(|s| s.shadows.entry(hal).or_default().texture_words = count);
            }
            OP_COLOUR => {
                ensure!(r12 == hal, "Scaleform colour selection on another HAL");
                let colour = *regs.add(F_RCX) as u16;
                let (_, parent) = parent_of(image, hal, rbp)?;
                child_begin::with_begun(image, hal, parent, |state, material| {
                    state.colour = colour;
                    if let Some(m) = material.as_mut() {
                        m.state.colour = colour;
                    }
                    Ok(())
                })?;
            }
            OP_STREAMS => {
                ensure!(r12 == hal, "Scaleform stream bind on another HAL");
                op_streams(hal, regs, rbp, rbx)?;
            }
            OP_SUBMIT => {
                ensure!(r12 == hal, "Scaleform submit on another HAL");
                op_submit(image, hal, regs, rbp, rbx)?;
            }
            OP_INSTANCED => bail!(
                "instanced Scaleform batch (type 2, 01A22245 SubmitRetailScaleformInstancedIndexedBatch) is not served"
            ),
            _ => bail!("unknown Scaleform draw operation {op}"),
        }
        Ok(1)
    })
    .unwrap_or_else(|| {
        sv_core::startup_guard_log::log_now(&format!(
            "SkylineVice sf-hal draw: op {op} at the 01A1FFA0 null-context cut refused (focused stop)"
        ));
        2
    })
}

#[cfg(test)]
#[path = "startup_sf_hal_draw_tests.rs"]
mod tests;
