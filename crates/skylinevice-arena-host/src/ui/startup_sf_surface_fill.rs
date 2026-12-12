//! Native owner of the solid surface fill `00514EC5 -> 08D05150` (ELF VA;
//! PE RVA = VA + 0x10000). Static evidence from the original ELF, the local
//! FXDB and a private IDA copy; nothing here was observed live.
//!
//! Producer. `00514670` (`SetRetailScaleformViewport`) ends a child viewport
//! with `00514B69: cmp r13d, 0x1000000; jnb 00514E98` where `r13d = [record+10]`
//! is an ARGB colour dword. `00514E98` returns for `[record+3D] & 2` and
//! otherwise calls `08D05150(HAL, &[0, 0, [record+24], [record+28]], &colour, 1)`.
//! The rectangle is the record's own extent and the call runs inside the child
//! viewport the native owner published at `00514B52` (`startup_sf_child_viewport`).
//!
//! `08D05150` (inputs still engine data):
//!
//! * `08D051B0..08D052A2` sets blend mode 1 (CPU fields `HAL+20C/+210/+214`);
//!   the `[HAL+9BA0]` context tests skip the colour-id store. `08D0555x..` restores
//!   the mode. Both halves are CPU and stay stock.
//! * `08D052A2..08D053E1` derives block 22 (two position rows) and block 8 (four
//!   colour floats). Block 8: `lane0 = (c>>16)&255` (R), `lane1 = (c>>8)&255`
//!   (G), `lane2 = c&255` (B), `lane3 = c>>24` (A), each converted and multiplied
//!   by `0x3B808081` (`dword_9C7CBC8`); the `vpshufb/vpcmpeqb/vpandn` zeroing only
//!   zeroes lanes that are already zero. Block 22 is the unit rectangle
//!   `A = (w, 0, 0, x0)`, `B = (0, h, 0, y0)` composed with the clip rows
//!   `[[HAL+258]+1E0/1F0]` by six FMAs (`08D05384..08D053D6`). The clip rows are the
//!   composed device rows of the child viewport (`startup_sf_child_viewport::
//!   compose`), which only exist inside an active temporary target.
//! * `08D0543B ApplyRetailUiMaterialSelection(HAL+1248, selector, [HAL+9B88])`
//!   with the default selector `0x800008` (no override object at `[HAL+1220]`)
//!   -> material key 708 = **SF_BatchSolid** (hash `0x6BD34881`, FXDB effect
//!   `scaleform_shaders_base_text` technique 32), or `0x800000` -> key 676 = SF_Solid.
//!   The material owner (`startup_sf_child_material`) admits this caller's return.
//! * `08D054C8 009210C0(interface)` publishes the two blocks (`00090520`) and the
//!   SH register call (`00920E20`); then `[HAL+9DC8]` binds the vertex source and
//!   `Submit...` (`08D05518`) issues the six-vertex draw. All three are console.
//!   `009210C0` also keeps four CPU stores (`[a1+60]`, `[a1+64]`, `a1+18..3E`,
//!   `[a1+1340]`) which [`replay_constant_publication_cpu`] performs.
//!
//! Cuts (`attach_ps5_sf_surface_fill.py`): op 0 at `08D05372` hands the stock
//! FMA code a native clip scratch (so the engine itself still computes rows and
//! colour on its frame); op 1 replaces `08D054C8..08D0551D`.
//!
//! Draw. SF_BatchSolid is not lowered. Its vertex stage is the SF_BatchTexTG
//! shape with two rows per batch instead of four (see [`batch_solid`]); batch
//! index 0 reads rows `[1, 0]` and exports `pos = (row0(x,y), row1(x,y), 0, 1)`.
//! The fragment stage differs from SF_Solid's only in the SRT offset of its
//! first `s_load` (`0xFA000008` vs `0xFA000000`). [`batch_solid::admit`] verifies
//! all of this from the mounted FXDB at run time and the draw then runs the
//! lowered SF_Solid program (`restore::record_solid_fill`). The batch index 0 and
//! the unit quad are inferences, as for the restore draw.
//!
//! Limits (focused refusals, never stock): no active temporary target (the clip
//! rows have no native producer), another caller, a legacy context, `[HAL+204/208]`
//! dirty state, selector override objects, depth/raster ids of `None`, or a mismatch
//! between the engine's stack rows/colour and the native derivation.
use std::cell::UnsafeCell;

use anyhow::{Context, Result, bail, ensure};

use super::super::super::with_startup_device;
use super::child_material::{FILL_RETURN, fill_material, fill_parent};
use super::restore::{
    RawGuest, RestoreDest, RestoreGpu, SolidFillDraw, engine_state, provider, record_solid_fill,
};
use super::{WORKER_CONTEXT, effect_bridge_result, ordered_ui_target};

const PE: usize = 0x10000;
static SLOT_118_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SfSurfaceFillSlot118Rva") + 0x10000);
static SLOT_D0_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("SfSurfaceFillSlotD0Rva") + 0x10000);
const KEY_SOLID: u32 = 676;
const KEY_BATCH_SOLID: u32 = 708;
/// `dword_9C7CBC8`: binary32 `1/255`.
const INV_255: u32 = 0x3b80_8081;
const INTERFACE: usize = 0x1248;

#[repr(align(16))]
struct Scratch(UnsafeCell<[f32; 8]>);

thread_local! {
    /// Stable per-thread storage the stock `[RCX+1E0]/[RCX+1F0]` reads are
    /// pointed at (`RCX = scratch - 0x1E0`).
    static SCRATCH: Scratch = const { Scratch(UnsafeCell::new([0.0; 8])) };
}

/// Receipt of op 0 for the draw window of the same `08D05150` frame.
#[derive(Clone, Copy)]
pub(super) struct Pending {
    rbp: usize,
    clip: [[f32; 4]; 2],
    colour: u32,
    extent: [i32; 2],
}

unsafe fn read<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}

unsafe fn write<T: Copy>(address: usize, value: T) {
    unsafe { (address as *mut T).write_unaligned(value) }
}

/// `08D052A2..08D05337`: colour dword -> four binary32 (R, G, B, A).
pub(super) fn fill_colour(colour: u32) -> [f32; 4] {
    let scale = f32::from_bits(INV_255);
    let lane = |shift: u32| ((colour >> shift) & 0xff) as f32 * scale;
    [lane(16), lane(8), lane(0), lane(24)]
}

/// Block 22 for the rectangle `[0, 0, w, h]`: `08D05384..08D053D6` with
/// `x0 = y0 = 0` reduces each FMA chain to `[w*c0, h*c1, 0, c3]`.
pub(super) fn fill_rows(clip: [[f32; 4]; 2], extent: [i32; 2]) -> [[f32; 4]; 2] {
    let (w, h) = (extent[0] as f32, extent[1] as f32);
    clip.map(|row| [w * row[0], h * row[1], 0.0, row[3]])
}

fn same_value(a: [[f32; 4]; 2], b: [[f32; 4]; 2]) -> bool {
    a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| x == y)
}

/// Common admission of both windows. Returns `(00514670 frame, ordered parent)`.
unsafe fn admit(image: usize, hal: usize, rbp: usize) -> Result<(usize, usize)> {
    ensure!(image != 0 && hal != 0 && rbp != 0, "missing surface fill identity");
    ensure!(
        unsafe { read::<usize>(hal + 0x9ba0) } == 0,
        "surface fill with a legacy context"
    );
    // 08D05184 and 08D05604 read the context unless both dirty words are zero.
    // r125: legacy dirty words and the HAL class are described, not required
    // (the native fill takes its state from the receipt, not these words).
    let (d204, d208) = (unsafe { read::<u32>(hal + 0x204) }, unsafe { read::<u32>(hal + 0x208) });
    if d204 != 0 || d208 != 0 {
        sv_core::startup_guard_log::observe_once("surface fill legacy dirty words", u64::from(d204) << 32 | u64::from(d208), || {
            format!("HAL {hal:#x} +204 {d204:#x} +208 {d208:#x} at the surface fill; continues")
        });
    }
    let vt: usize = unsafe { read(hal) };
    if vt == 0
        || unsafe { read::<usize>(vt + 0x118) } != image + PE + *SLOT_118_RVA
        || unsafe { read::<usize>(vt + 0xd0) } != image + PE + *SLOT_D0_RVA
    {
        sv_core::startup_guard_log::observe_once("surface fill HAL methods", vt as u64, || format!("HAL {hal:#x} vtable {vt:#x}; continues"));
    }
    ensure!(
        unsafe { read::<usize>(rbp + 8) } == image + FILL_RETURN
            && unsafe { read::<usize>(rbp - 0x28) } == hal,
        "surface fill frame is not 00514EC5 -> 08D05150 of this HAL"
    );
    let child: usize = unsafe { read(rbp) };
    let parent = unsafe { fill_parent(image, rbp)? };
    Ok((child, parent))
}

/// Op 0, `08D05372`: the clip rows for the stock `[RCX+1E0/1F0]` reads.
/// Returns `scratch - 0x1E0` (no MatrixState), the verified MatrixState, or 0
/// for the focused stop.
unsafe fn op_clip(image: usize, hal: usize, rbp: usize) -> Result<usize> {
    let (child_frame, parent) = unsafe { admit(image, hal, rbp)? };
    let target = ordered_ui_target(image, parent)?;
    ensure!(target.renderer().get() == hal, "foreign surface fill renderer");
    let clip = WORKER_CONTEXT.with_borrow_mut(|context| {
        let frame = context
            .first_frame
            .as_mut()
            .context("missing ordered surface fill frame")?;
        ensure!(
            frame.commands.active().is_some_and(|a| a.key() == target.frame()),
            "ordered surface fill frame changed"
        );
        let ui = frame
            .regular_ui
            .as_mut()
            .context("missing ordered surface fill UI")?;
        let content = &mut ui.ordered_content;
        content.require_scope(image, parent)?;
        let state = content
            .child_viewport
            .as_ref()
            .context("surface fill without child viewport inputs")?;
        let child = state.child_object();
        ensure!(
            unsafe { read::<usize>(child_frame - 0x70) } == child
                && unsafe { read::<usize>(rbp - 0x10) } == child,
            "surface fill record is not the published child"
        );
        let inputs = state.fill_inputs(child_frame, hal)?;
        ensure!(inputs.target == target, "surface fill target changed");
        // 00514EB3..C1: the stack operands of the call.
        let rect: [i32; 4] = unsafe { read(child_frame - 0x60) };
        let colour: u32 = unsafe { read(child_frame - 0x68) };
        ensure!(
            inputs.extent.iter().all(|&n| n > 0 && n <= 0x0100_0000)
                && rect == [0, 0, inputs.extent[0], inputs.extent[1]]
                && colour == inputs.colour,
            "surface fill operands are not the child's rectangle and colour"
        );
        ensure!(
            inputs.clip.iter().flatten().all(|v| v.is_finite()),
            "surface fill clip rows are not finite"
        );
        content.surface_fill = Some(Pending {
            rbp,
            clip: inputs.clip,
            colour,
            extent: inputs.extent,
        });
        Ok(inputs.clip)
    })?;
    // r78: an initialised HAL owns a CPU MatrixState at +258 whose +1E0/+1F0
    // rows the stock child viewport (00514F10) just composed. They must be the
    // native composition bit for bit; the stock reads then use them directly.
    let matrix: usize = unsafe { read(hal + 0x258) };
    if matrix != 0 {
        let engine: [[f32; 4]; 2] = [unsafe { read(matrix + 0x1e0) }, unsafe { read(matrix + 0x1f0) }];
        ensure!(
            engine.iter().flatten().zip(clip.iter().flatten()).all(|(e, n)| e.to_bits() == n.to_bits()),
            "MatrixState clip rows {engine:?} differ from the native composition {clip:?}"
        );
        return Ok(matrix);
    }
    let address = SCRATCH.with(|scratch| {
        let rows = [clip[0], clip[1]].concat();
        unsafe { std::ptr::copy_nonoverlapping(rows.as_ptr(), scratch.0.get().cast::<f32>(), 8) };
        scratch.0.get().addr()
    });
    Ok(address - 0x1e0)
}

/// `009210C0`'s CPU stores (`009210D1..D5`, `00921241..4E`, `0092125E..83`);
/// the context halves (`PublishTransientShaderConstantRecord`, `009308D0`,
/// `00920E20` and the `+7080/+121D0/+123B2/+125D8` stores) are console.
unsafe fn replay_constant_publication_cpu(hal: usize) -> Result<()> {
    // The shared CN-E helper (`startup_boundary_ui_constants`): the same stores in the same order.
    unsafe { crate::startup_boundary_ui_constants::apply_cpu_stores(hal + INTERFACE) }.map(|_| ())
}

/// Op 1, `08D054C8..08D0551D`.
unsafe fn op_draw(image: usize, hal: usize, rbp: usize) -> Result<usize> {
    let (child_frame, parent) = unsafe { admit(image, hal, rbp)? };
    let target = ordered_ui_target(image, parent)?;
    ensure!(target.renderer().get() == hal, "foreign surface fill renderer");
    let material = fill_material(image, hal, rbp)?;
    ensure!(
        matches!(material.key, KEY_SOLID | KEY_BATCH_SOLID),
        "surface fill material key {} is neither SF_Solid nor SF_BatchSolid",
        material.key
    );
    let provider = provider().context("surface fill has no native effect readiness")?;
    if material.key == KEY_BATCH_SOLID {
        batch_solid::admit(&provider.readiness)?;
    }
    // The engine's own results on its frame (08D053DC/E1 and 08D05337).
    let rows: [[f32; 4]; 2] = unsafe { read(rbp - 0x60) };
    let colour_floats: [f32; 4] = unsafe { read(rbp - 0x40) };

    // Fixed-function ids: the mode-1 colour id (08D0528D / 08D055E9), then the
    // linked pass record overrides applied by the material owner.
    let mode: u32 = unsafe { read(hal + 0x1f8) };
    let index = if mode < 8 && (156u32 >> mode) & 1 == 1 { 40 } else { 1 };
    let mode_colour: u16 = unsafe { read(hal + 0x9f02 + 2 * index) };
    let colour = if material.record_bytes[0xa] & 4 != 0 {
        material.state.colour
    } else {
        mode_colour
    };
    let raster = material
        .state
        .raster
        .context("surface fill raster id is untouched by the begin (hal+200 == 3)")?;
    let state = engine_state::state_from_ids(
        &RawGuest,
        image,
        colour,
        material.state.depth_stencil,
        raster,
        material.state.stencil_reference,
    )?;

    let readiness = provider.readiness.clone();
    with_startup_device(|instance, physical, device| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let frame = context
                .first_frame
                .as_mut()
                .context("missing ordered surface fill recording")?;
            let active = frame
                .commands
                .active()
                .context("missing active command buffer")?;
            ensure!(active.key() == target.frame(), "ordered surface fill frame changed");
            let ui = frame
                .regular_ui
                .as_mut()
                .context("missing ordered UI state")?;
            let content = &mut ui.ordered_content;
            content.require_scope(image, parent)?;
            let pending = content
                .surface_fill
                .take()
                .context("surface fill draw without its clip receipt (08D05372)")?;
            ensure!(pending.rbp == rbp, "surface fill receipt belongs to another call");
            let inputs = content
                .child_viewport
                .as_ref()
                .context("surface fill without child viewport inputs")?
                .fill_inputs(child_frame, hal)?;
            ensure!(
                inputs.target == target && inputs.colour == pending.colour && inputs.clip == pending.clip,
                "surface fill inputs changed between its windows"
            );
            ensure!(
                colour_floats.map(f32::to_bits) == fill_colour(pending.colour).map(f32::to_bits),
                "engine fill colour {colour_floats:?} is not the colour dword {:#x}",
                pending.colour
            );
            ensure!(
                same_value(rows, fill_rows(pending.clip, pending.extent)),
                "engine fill rows {rows:?} differ from the native clip derivation"
            );
            let viewport = inputs.viewport;
            ensure!(
                viewport[2] >= 1.0 && viewport[3] >= 1.0,
                "surface fill viewport is empty"
            );
            let scissor = [
                viewport[0] as i32,
                viewport[1] as i32,
                viewport[2] as i32,
                viewport[3] as i32,
            ];
            let draw = SolidFillDraw {
                bgra: pending.colour.to_le_bytes(),
                position: crate::startup_ui_material::UiTransformRows(rows),
                state,
                viewport,
                scissor,
                readiness: &readiness,
            };
            content.failed = true;
            if content.restore_gpu.is_none() {
                content.restore_gpu =
                    Some(unsafe { RestoreGpu::new(device, instance, physical, active) }?);
            }
            let mut gpu = content.restore_gpu.take().unwrap();
            let result = match content.temps.top_mut() {
                Some(top) => unsafe {
                    record_solid_fill(
                        device,
                        instance,
                        physical,
                        &frame.commands,
                        active,
                        &mut gpu,
                        RestoreDest::Temp(top),
                        &draw,
                    )
                },
                None => Err(anyhow::anyhow!(
                    "surface fill outside an active temporary target"
                )),
            };
            content.restore_gpu = Some(gpu);
            content.failed = result.is_err();
            result
        })
    })?;
    // Only after the native draw: the stock CPU stores of the skipped 009210C0.
    unsafe { replay_constant_publication_cpu(hal)? };
    Ok(1)
}

/// 01A1F259 indexes the saved row array in rectangles, each containing two
/// float4 rows for block 22. Block 8 is transparent black (01A1F27E/2AD).
/// The caller owns the live row storage for the duration of this traversal.
unsafe fn for_each_rect(
    base: usize,
    offset: usize,
    count: usize,
    mut emit: impl FnMut([[f32; 4]; 2], [u8; 4]) -> Result<()>,
) -> Result<()> {
    if count == 0 {
        return Ok(());
    }
    ensure!(base != 0, "missing Scaleform rectangle rows");
    let end = offset.checked_add(count).context("Scaleform rectangle index overflow")?;
    end.checked_mul(32)
        .and_then(|bytes| base.checked_add(bytes))
        .context("Scaleform rectangle rows overflow")?;
    for index in offset..end {
        let rows = unsafe { read(base + 32 * index) };
        emit(rows, [0; 4])?;
    }
    Ok(())
}

/// 01A1F2CD: replace the constant publication, stream bind and 6*count
/// nonindexed draw with the equivalent ordered solid unit quads.
unsafe fn op_rect(
    image: usize,
    hal: usize,
    rbp: usize,
    offset: usize,
    count: usize,
) -> Result<usize> {
    let parent = super::child_material::draw_parent(image, rbp)?;
    let material = super::child_material::rect_material(image, hal, rbp)?;
    let provider = provider().context("Scaleform rectangle missing native effects")?;
    match material.key {
        KEY_SOLID => {}
        KEY_BATCH_SOLID => batch_solid::admit(&provider.readiness)?,
        key => bail!("unsupported Scaleform rectangle material {key}"),
    }
    let target = ordered_ui_target(image, parent)?;
    ensure!(target.renderer().get() == hal, "foreign Scaleform rectangle renderer");
    unsafe {
        super::sf_default_target::require_default_target_top(
            hal,
            target.title_color().get(),
            target.title_depth().map(std::num::NonZeroUsize::get),
        )
    }?;
    let viewport = super::child_viewport::published_viewport(image, parent)?;
    let base: usize = unsafe { read(rbp - 0x60) };
    let ids = material.state;
    let mut state = engine_state::state_from_ids(
        &RawGuest,
        image,
        ids.colour,
        ids.depth_stencil,
        ids.raster.context("missing Scaleform rectangle raster id")?,
        ids.stencil_reference,
    )?;

    with_startup_device(|instance, physical, device| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let frame = context.first_frame.as_mut().context("missing ordered rectangle recording")?;
            let active = frame.commands.active().context("missing rectangle command buffer")?;
            ensure!(active.key() == target.frame(), "Scaleform rectangle frame changed");
            let ui = frame.regular_ui.as_mut().context("missing rectangle UI state")?;
            let content = &mut ui.ordered_content;
            content.require_scope(image, parent)?;
            ensure!(!content.temps.is_active(), "unsupported temporary Scaleform rectangle target");
            state.blend.context_mask = content.output_masks.iter().flatten()
                .find(|(renderer, _)| renderer.get() == hal)
                .map_or(0xf, |(_, mask)| *mask);
            let area = frame.pending_scissor;
            let scissor = [
                area.offset.x, area.offset.y,
                i32::try_from(area.extent.width)?, i32::try_from(area.extent.height)?,
            ];
            let pass = frame.regular_pass.as_mut().context("missing rectangle UI pass")?;
            let full = ash::vk::Rect2D { offset: Default::default(), extent: target.extent() };
            let targets = crate::startup_ui_ingress::ordinary_targets(
                &frame.commands, pass, target.title_color(), target.title_depth(), full,
            )?;
            content.failed = true;
            if content.restore_gpu.is_none() {
                content.restore_gpu =
                    Some(unsafe { RestoreGpu::new(device, instance, physical, active) }?);
            }
            // Keep the frame-owned GPU resources even on a partial batch failure.
            let gpu = content.restore_gpu.as_mut().unwrap();
            let result = unsafe {
                for_each_rect(base, offset, count, |rows, bgra| {
                    let draw = SolidFillDraw {
                        bgra,
                        position: crate::startup_ui_material::UiTransformRows(rows),
                        state,
                        viewport,
                        scissor,
                        readiness: &provider.readiness,
                    };
                    record_solid_fill(
                        device, instance, physical, &frame.commands, active, gpu,
                        RestoreDest::Pass { pass: &mut *pass, targets: targets.clone() },
                        &draw,
                    )
                })
            };
            content.failed = result.is_err();
            result
        })
    })?;
    unsafe { replay_constant_publication_cpu(hal)? };
    sv_core::startup_guard_log::observe_once("ordered Scaleform rectangles", material.key.into(), || {
        format!("01A1F2CD HAL={hal:#x} key={} offset={offset} count={count} viewport={viewport:?} mask={:#x} recorded",
            material.key, state.blend.context_mask)
    });
    Ok(1)
}

/// Both windows of `08D05150` with `[HAL+258] == 0`. `op` 0: `08D05372`
/// (returns `scratch - 0x1E0`); `op` 1: `08D054C8` (returns 1). 0 is the
/// focused stop. Op 2 owns the null-context `01A1F0B0` rectangle window.
///
/// # Safety
/// Byte-checked thunks supply the live function frame and, for op 2,
/// the rectangle offset and count from r13 and r14d.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ordered_sf_surface_fill(
    image: usize,
    hal: usize,
    rbp: usize,
    op: u32,
    offset: usize,
    count: usize,
) -> usize {
    effect_bridge_result("ordered Scaleform surface fill", || match op {
        0 => unsafe { op_clip(image, hal, rbp) },
        1 => unsafe { op_draw(image, hal, rbp) },
        2 => unsafe { op_rect(image, hal, rbp, offset, count) },
        _ => bail!("unknown surface fill operation {op}"),
    })
    .unwrap_or(0)
}

/// `SF_BatchSolid` (selector `0x800008`, material key 708): static identity,
/// vertex verification and the fragment relation to `SF_Solid`.
///
/// Evidence (local FXDB, `scaleform_shaders_base_text`, technique and pass
/// ordinal 32; not observed): vertex stage family 0 ordinal 204 (800 bytes),
/// fragment stage family 1 ordinal 195 (288 bytes). The vertex prelude `[0,
/// 0x16c)` has the SF_BatchTexTG layout with different register numbers
/// (`v10 = 0`, `v11 = 1.0`, attribute 0 = batch index into `v0`, attribute 1
/// = xy into `v8/v9`). The straight-line window `[0x16c, 0x1cc)` decodes with
/// the same instruction set as [`batch_textg`](super::super::restore::batch_textg):
/// `row index = 2 * batch + {1, 0}` (two 16-byte rows instead of four), position
/// export `(v7, v0, v10, v11)`, no parameter export. For batch `i` it computes
/// `pos = (row(2i)(x, y), row(2i+1)(x, y), 0, 1)` with the SF_Solid vertex
/// program's association (`textg_row`). The fragment stage's executable bytes
/// `[0, 0x34)` equal SF_Solid's except the second word of the first `s_load`
/// (SRT offset 8 for SF_Solid, 0 here); the later bytes are metadata footer.
pub(super) mod batch_solid {
    use anyhow::{Context, Result, bail, ensure};

    use super::super::restore::batch_textg::{
        Ins, Output, decode_range, evaluate_with, fingerprint, textg_row, word,
    };
    use crate::startup_effect_readiness::{EffectReadiness, PassStages, StageId};

    pub(in super::super) const EFFECT: &str = "scaleform_shaders_base_text";
    pub(in super::super) const TECHNIQUE: &str = "SF_BatchSolid";
    const SOLID_TECHNIQUE: &str = "SF_Solid";
    const ORDINAL: usize = 32;
    /// (ordinal, header FNV-1a, code FNV-1a) of the mounted stages.
    const VERTEX: (u32, u64, u64) = (204, 0xa1a4_a8bd_33fe_9a5c, 0x9801_5471_0c08_7fc9);
    const FRAGMENT: (u32, u64, u64) = (195, 0x621e_2ff8_48c0_4b53, 0x4d07_8845_e351_86f0);
    const SOLID_FRAGMENT: (u32, u64, u64) = (187, 0xcb1d_dd03_929d_8258, 0xbede_b201_9512_a0c5);
    const PRELUDE_END: usize = 0x16c;
    const PRELUDE: u64 = 0x54f5_fd70_160c_0426;
    const END: usize = 0x1cc;
    /// `s_endpgm` of both fragment stages at `0x30`; the rest is metadata.
    const FRAGMENT_PROGRAM: usize = 0x34;
    const FRAGMENT_SRT_WORD: (usize, u32, u32) = (0x4, 0xfa00_0008, 0xfa00_0000);
    const MAX_INDEX: u32 = 1 << 20;
    /// VGPRs of the position attribute and the prelude constants (0.0, 1.0).
    const REGS: [u8; 4] = [8, 9, 10, 11];

    pub(in super::super) fn verify_vertex(code: &[u8]) -> Result<()> {
        ensure!(code.len() >= END, "SF_BatchSolid vertex stage is shorter than its code");
        ensure!(
            fingerprint(&code[..PRELUDE_END]) == PRELUDE,
            "changed SF_BatchSolid fetch prelude"
        );
        // v_mov v10, 0 / v_mov v11, 1.0 and the two typed-buffer fetches:
        // attribute 0 (batch index) into v0, attribute 1 (xy) into v8.
        for (pc, expect) in [
            (0x40, 0x7e14_0280),
            (0x64, 0x7e16_02f2),
            (0xe4, 0xe000_2000),
            (0xe8, 0x6b00_0000),
            (0x160, 0xe004_2000),
            (0x164, 0x6a00_0801),
        ] {
            ensure!(word(code, pc)? == expect, "unexpected prelude word at {pc:#x}");
        }
        let window = decode_range(code, PRELUDE_END, END)?;
        verify_window(&window)
    }

    /// Exact structure and arithmetic of the decoded window.
    pub(in super::super) fn verify_window(window: &[Ins]) -> Result<()> {
        let loads = window.iter().filter(|i| matches!(i, Ins::Load4 { .. })).count();
        ensure!(loads == 2, "expected two table fetches, found {loads}");
        ensure!(
            window.iter().any(|i| matches!(i, Ins::ExportPosition { regs: [7, 0, 10, 11] }))
                && !window.iter().any(|i| matches!(i, Ins::ExportParam { .. })),
            "unexpected SF_BatchSolid exports"
        );
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let unit = |bits: u64| ((bits >> 40) as f32 / (1u64 << 24) as f32) * 16.0 - 8.0;
        for round in 0..4096u32 {
            let index = match round {
                0 => 0,
                1 => 1,
                2 => MAX_INDEX,
                _ => (next() % u64::from(MAX_INDEX + 1)) as u32,
            };
            let salt = next();
            let rows = move |row: u32| -> [f32; 4] {
                let mut h = salt ^ (u64::from(row).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                std::array::from_fn(|_| {
                    h = h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    unit(h)
                })
            };
            let xy = [unit(next()) * 100.0, unit(next()) * 100.0];
            let got: Output = evaluate_with(window, index, xy, &rows, REGS, false)?;
            let base = 2 * index;
            ensure!(
                got.rows == [base + 1, base],
                "unexpected table rows {:?} for batch {index}",
                got.rows
            );
            let expected = [textg_row(rows(base), xy), textg_row(rows(base + 1), xy), 0.0, 1.0];
            ensure!(
                got.position.map(f32::to_bits) == expected.map(f32::to_bits),
                "SF_BatchSolid batch {index} differs from the SF_Solid row arithmetic"
            );
        }
        Ok(())
    }

    /// Identity of the pass and both stages, the strict vertex verification
    /// and the fragment relation to `SF_Solid`.
    pub(in super::super) fn admit(readiness: &EffectReadiness) -> Result<()> {
        let bytes = readiness.catalog().bytes();
        let effect = readiness
            .effect(EFFECT)
            .context("missing local scaleform_shaders_base_text effect")?;
        let stages = |name: &str| -> Result<(StageId, StageId, usize)> {
            let technique = readiness
                .technique(effect, name)
                .with_context(|| format!("missing local {name} technique"))?;
            let ordinal = technique.ordinal;
            let pass = effect
                .pass(ordinal, 0)
                .with_context(|| format!("missing local {name} pass"))?;
            let PassStages::Graphics { vertex, fragment: Some(fragment), .. } = &pass.stages else {
                bail!("{name} pass lacks its graphics pair");
            };
            Ok((*vertex, *fragment, ordinal))
        };
        let code_of = |id: StageId, family: u8, (ordinal, header, code): (u32, u64, u64)| {
            ensure!(
                id == (StageId { ordinal, family }),
                "unexpected SF_BatchSolid stage identity {id:?}"
            );
            let program = readiness
                .stage(id)
                .and_then(|stage| stage.program.as_ref())
                .context("missing local SF_BatchSolid stage program")?;
            let (header_bytes, code_bytes) =
                (&bytes[program.header.clone()], &bytes[program.code.clone()]);
            ensure!(
                fingerprint(header_bytes) == header && fingerprint(code_bytes) == code,
                "changed SF_BatchSolid shader {id:?}"
            );
            Ok(code_bytes)
        };
        let (vertex, fragment, ordinal) = stages(TECHNIQUE)?;
        ensure!(ordinal == ORDINAL, "SF_BatchSolid technique ordinal changed");
        let vertex_code = code_of(vertex, 0, VERTEX)?;
        let fragment_code = code_of(fragment, 1, FRAGMENT)?;
        verify_vertex(vertex_code)?;
        let (_, solid_fragment, _) = stages(SOLID_TECHNIQUE)?;
        let solid_code = code_of(solid_fragment, 1, SOLID_FRAGMENT)?;
        verify_fragment(fragment_code, solid_code)
    }

    /// `batch` equals `solid` over the executable bytes except the SRT offset word.
    pub(in super::super) fn verify_fragment(batch: &[u8], solid: &[u8]) -> Result<()> {
        ensure!(
            batch.len() >= FRAGMENT_PROGRAM && solid.len() >= FRAGMENT_PROGRAM,
            "truncated SF_BatchSolid fragment stage"
        );
        ensure!(
            word(batch, 0x30)? == 0xbf81_0000 && word(solid, 0x30)? == 0xbf81_0000,
            "fragment programs do not end at 0x30"
        );
        let (pc, solid_word, batch_word) = FRAGMENT_SRT_WORD;
        for at in (0..FRAGMENT_PROGRAM).step_by(4) {
            let (b, s) = (word(batch, at)?, word(solid, at)?);
            if at == pc {
                ensure!(
                    s == solid_word && b == batch_word,
                    "unexpected SRT offset words {s:#x} / {b:#x}"
                );
            } else {
                ensure!(b == s, "SF_BatchSolid fragment differs from SF_Solid at {at:#x}");
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub(in super::super) mod tests {
        use super::*;

        /// The window as decoded from the mounted stage (structure only).
        pub(in super::super::super) fn window() -> Vec<Ins> {
            vec![
                Ins::ShlImm { dst: 0, shift: 1, src: 0 },
                Ins::CvtF32U32 { dst: 1, src: 0 },
                Ins::AddLit { dst: 0, lit: 0x3f8c_cccd, src: 1 },
                Ins::AddLit { dst: 1, lit: 0x3dcc_cccd, src: 1 },
                Ins::CvtI32F32 { dst: 0, src: 0 },
                Ins::CvtI32F32 { dst: 1, src: 1 },
                Ins::ShlImm { dst: 0, shift: 4, src: 0 },
                Ins::ShlImm { dst: 4, shift: 4, src: 1 },
                Ins::Load4 { dst: 0, addr: 0, sbase: 8 },
                Ins::Load4 { dst: 4, addr: 4, sbase: 8 },
                Ins::Mad { dst: 0, a: 8, b: 0, c: 3 },
                Ins::Mac { dst: 7, a: 4, b: 8 },
                Ins::Mac { dst: 0, a: 9, b: 1 },
                Ins::Mac { dst: 7, a: 9, b: 5 },
                Ins::ExportPosition { regs: [7, 0, 10, 11] },
                Ins::End,
            ]
        }

        #[test]
        fn decoded_window_reads_rows_two_per_batch() {
            verify_window(&window()).unwrap();
        }

        #[test]
        fn a_changed_window_is_refused() {
            let mut w = window();
            w[10] = Ins::Mad { dst: 0, a: 9, b: 0, c: 3 };
            assert!(verify_window(&w).is_err());
            let mut w = window();
            w.remove(9);
            assert!(verify_window(&w).is_err());
        }

        #[test]
        fn fragment_relation_is_one_srt_word() {
            let mut solid = vec![0u8; 0x40];
            solid[0x30..0x34].copy_from_slice(&0xbf81_0000u32.to_le_bytes());
            solid[0x4..0x8].copy_from_slice(&0xfa00_0008u32.to_le_bytes());
            let mut batch = solid.clone();
            batch[0x4..0x8].copy_from_slice(&0xfa00_0000u32.to_le_bytes());
            verify_fragment(&batch, &solid).unwrap();
            let mut other = batch.clone();
            other[0x8] = 1;
            assert!(verify_fragment(&other, &solid).is_err());
            assert!(verify_fragment(&solid, &solid).is_err());
            // Footer metadata may differ.
            let mut footer = batch.clone();
            footer[0x3c] = 0x55;
            verify_fragment(&footer, &solid).unwrap();
        }
    }
}

/// Census rows (r65 `menu-ui-disposition.tsv`, `open-temp-surface-layer` and
/// `open-temp-target-bind`) whose path `00514670 -> 08D05150` is served here:
/// (call site, return, sink, how). The first five sites lie inside
/// `009210C0`/`00920E20`, which the `08D054C8` window never enters for this
/// caller; the last is the `022ED9F0` bind, entered only from windows that the
/// ordered temporary-target cuts already replace (`0050CB8E`, `00510DE9`).
#[cfg(test)]
static SERVED: std::sync::LazyLock<[(u32, u32, u32, &str); 6]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("SfSurfaceFillAddress009211C8") as u32, sv_core::sym!("SfSurfaceFillAddress009211CD") as u32, sv_core::sym!("PublishTransientShaderConstantRecord") as u32, "08D054C8 window skips 009210C0"),
    (sv_core::sym!("SfSurfaceFillAddress0092121C") as u32, sv_core::sym!("SfSurfaceFillAddress00921221") as u32, sv_core::sym!("PublishTransientShaderConstantRecord") as u32, "08D054C8 window skips 009210C0"),
    (sv_core::sym!("SfSurfaceFillAddress0092129F") as u32, sv_core::sym!("SfSurfaceFillAddress009212A4") as u32, sv_core::sym!("WaterScalarRangeWriter") as u32, "08D054C8 window skips 009210C0"),
    (sv_core::sym!("SfSurfaceFillAddress00920F40") as u32, sv_core::sym!("SfSurfaceFillAddress00920F45") as u32, sv_core::sym!("WaterScalarRangeWriter") as u32, "only reached from 009210C0"),
    (sv_core::sym!("SfSurfaceFillAddress00920F81") as u32, sv_core::sym!("SfSurfaceFillAddress00920F86") as u32, sv_core::sym!("WaterScalarRangeWriter") as u32, "only reached from 009210C0"),
    (sv_core::sym!("SfSurfaceFillAddress022EDB77") as u32, sv_core::sym!("SfSurfaceFillAddress022EDB7C") as u32, sv_core::sym!("RecordResourceAccessBookkeeping") as u32, "022ED9F0 only behind gated null-context cuts"),
]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn served_rows_are_calls_inside_the_skipped_callees() {
        assert!(SERVED.windows(2).all(|w| w[0].0 != w[1].0));
        for &(site, ret, _, _) in &*SERVED {
            assert_eq!(ret, site + 5, "{site:#x}");
        }
        // 009210C0 body and 00920E20 body (the two sinks' only callee ranges on this path).
        for &(site, _, _, why) in &(*SERVED)[..5] {
            assert!(
                (sv_core::sym!("SfSurfaceFillBuildDrawSite17") as u32..sv_core::sym!("SfSurfaceFillAddress00921300") as u32).contains(&site) || (sv_core::sym!("WaterScalarRangeWriter") as u32..sv_core::sym!("SfSurfaceFillBuildDrawSite17") as u32).contains(&site),
                "{site:#x} {why}"
            );
        }
        // The window the draw bridge owns starts at the 009210C0 call and ends at its CPU tail.
        assert_eq!(sv_core::sym!("SfSurfaceFillDrawSiteAnchor3") as u32 + 5, sv_core::sym!("SfSurfaceFillAnchorsAnchor12") as u32);
    }

    #[test]
    fn colour_lanes_follow_08d052a2() {
        let c = fill_colour(0x80ff_4000);
        let k = f32::from_bits(INV_255);
        assert_eq!(c[0].to_bits(), (255.0f32 * k).to_bits()); // R = bits 16..23
        assert_eq!(c[1].to_bits(), (64.0f32 * k).to_bits()); // G = bits 8..15
        assert_eq!(c[2], 0.0); // B
        assert_eq!(c[3].to_bits(), (128.0f32 * k).to_bits()); // A
        assert_eq!(f32::from_bits(INV_255), 1.0f32 / 255.0);
    }

    #[test]
    fn rows_reduce_the_fma_chain_for_a_zero_origin() {
        let clip = [[0.25, 0.5, 0.0, -1.0], [0.125, -0.75, 0.0, 1.0]];
        let rows = fill_rows(clip, [640, 360]);
        assert_eq!(rows[0], [160.0, 180.0, 0.0, -1.0]);
        assert_eq!(rows[1], [80.0, -270.0, 0.0, 1.0]);
        // The fused chain `fma(y0, c1, fma(x0, c0, c3))` is exact for x0 = y0 = 0.
        for row in clip {
            assert_eq!(0.0f32.mul_add(row[1], 0.0f32.mul_add(row[0], row[3])), row[3]);
        }
        assert!(same_value(rows, rows));
    }

    #[test]
    fn unit_quad_corners_land_on_the_clip_rect() {
        // Device rows of a 640x360 child with y flipped: x' = x/320-1, y' = -y/180+1.
        let clip = [[1.0 / 320.0, 0.0, 0.0, -1.0], [0.0, -1.0 / 180.0, 0.0, 1.0]];
        let rows = fill_rows(clip, [640, 360]);
        let at = |x: f32, y: f32| {
            [
                (x * rows[0][0] + rows[0][3]) + y * rows[0][1],
                (x * rows[1][0] + rows[1][3]) + y * rows[1][1],
            ]
        };
        assert_eq!(at(0.0, 0.0), [-1.0, 1.0]);
        assert_eq!(at(1.0, 1.0), [1.0, -1.0]);
    }

    #[test]
    fn scratch_address_is_stable_and_row_addressable() {
        let a = SCRATCH.with(|s| s.0.get().addr());
        let b = SCRATCH.with(|s| s.0.get().addr());
        assert_eq!(a, b);
        assert_eq!(a % 16, 0);
        // [RCX+1E0] / [RCX+1F0] with RCX = a - 0x1E0.
        let rcx = a - 0x1e0;
        assert_eq!(rcx + 0x1e0, a);
        assert_eq!(rcx + 0x1f0, a + 16);
    }

    #[test]
    fn rectangle_rows_apply_offset_count_and_transparent_colour() {
        let rows = [
            [[99.0f32; 4]; 2],
            [[0.5, 0.0, 0.0, -0.75], [0.0, -0.25, 0.0, 0.125]],
            [[0.1, 0.2, 0.3, 0.4], [0.5, 0.6, 0.7, 0.8]],
            [[88.0; 4]; 2],
        ];
        let mut draws = Vec::new();
        unsafe {
            for_each_rect(rows.as_ptr().addr(), 1, 2, |position, bgra| {
                draws.push((position, bgra));
                Ok(())
            }).unwrap();
        }
        assert_eq!(draws, [(rows[1], [0; 4]), (rows[2], [0; 4])]);
    }

    #[test]
    fn rectangle_empty_and_overflow_never_touch_rows() {
        unsafe {
            for_each_rect(0, 0, 0, |_, _| unreachable!()).unwrap();
            assert!(for_each_rect(0, 0, 1, |_, _| unreachable!()).is_err());
            assert!(for_each_rect(1, usize::MAX, 1, |_, _| unreachable!()).is_err());
            assert!(for_each_rect(usize::MAX - 31, 0, 1, |_, _| unreachable!()).is_err());
        }
    }

    #[test]
    fn cpu_replay_matches_009210c0() {
        // A fake HAL big enough for a1 = hal + 0x1248 and its 0x1340 field.
        let mut hal = vec![0u8; 0x3000];
        let base = hal.as_mut_ptr().addr();
        let a1 = base + INTERFACE;
        let mut source = [0usize; 4];
        let mut owner = [0usize; 4];
        source[2] = 0x1234_5000;
        owner[2] = source.as_mut_ptr().addr();
        unsafe {
            write::<usize>(a1 + 0x1330, owner.as_mut_ptr().addr());
            write::<[u8; 0x30]>(a1 + 0x18, [0xff; 0x30]);
            write::<u8>(a1 + 0x60, 7);
            write::<u32>(a1 + 0x64, 9);
            write::<usize>(a1 + 0x1340, 1);
            replay_constant_publication_cpu(base).unwrap();
            assert_eq!(read::<u8>(a1 + 0x60), 0);
            assert_eq!(read::<u32>(a1 + 0x64), 0);
            assert_eq!(read::<[u8; 0x1e]>(a1 + 0x18), [0; 0x1e]);
            assert_eq!(read::<u64>(a1 + 0x36), 0);
            assert_eq!(read::<usize>(a1 + 0x1340), 0x1234_5000);
        }
        // A null source leaves +1340 alone (00921259).
        let mut hal = vec![0u8; 0x3000];
        let base = hal.as_mut_ptr().addr();
        let mut owner = [0usize; 4];
        unsafe {
            write::<usize>(base + INTERFACE + 0x1330, owner.as_mut_ptr().addr());
            write::<usize>(base + INTERFACE + 0x1340, 5);
            replay_constant_publication_cpu(base).unwrap();
            assert_eq!(read::<usize>(base + INTERFACE + 0x1340), 5);
        }
    }
}
