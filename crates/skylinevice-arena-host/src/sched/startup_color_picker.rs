//! Native owner of the engine's `ColorPicker` GPU colour table (ELF VAs; PE RVA =
//! VA + 0x10000). See `target/handoff-survey-stop-r19-1a.md`.
//!
//! Replaces, at the engine producer, the console halves of:
//! * `02F31FDF` - the pass-table guard of `SelectColorPickerComputeStages`
//!   (`02F31F10`). [`skylinevice_color_picker_admit`] verifies the mounted
//!   `CS_Reduction` / `CS_SetPickedColors` stage bytes (FNV-1a + workgroup + LDS)
//!   and, when they are the decoded programs, lets the stock reader copy the
//!   owned pass-table's native stage pointers into `0BED1A08/10`. Those cells are
//!   never dereferenced as console stage layout (see below); anything else keeps
//!   the focused trap.
//! * `013182FD..01318766` in `01317B80` - request map/copy, bind, stage
//!   compare (`[0BED1A08]+0xD0..F3`) and `920B80` dispatch of `CS_Reduction`.
//! * `0131761D..01317B27` in `013175E0` - the same for `CS_SetPickedColors`
//!   (stage `[0BED1A10]`).
//!
//! Stock CPU work is kept: the engine still fills the receiver's request arrays
//! (`+34BC` records, `+39AC` requests) and the gates (`u8 +39A8`, `u16 +49AC`)
//! run before the cut, so an empty queue never reaches native code and does
//! exactly what stock does (nothing). Native code reads the receiver arrays,
//! copies them to a fence-retained host-visible buffer, and records the two
//! compute programs against:
//! * colour / depth: the native attachments behind the view records in
//!   `0BED19F0 / 0BED19F8` (the G4 registry's sampleable views, not its attachment views);
//! * table: the C17 typed root `0BED1A20` (device-local, 8964 dwords) owned by
//!   the G4 typed-buffer owner (guest cells stay null).
//!
//! Every unresolved dependency is a focused STOP (trap) at the first
//! unimplemented operation: no fabricated output, no replay of the console
//! stage layout on a native stage pointer.
#![cfg_attr(not(test), allow(dead_code))]

use crate::startup_effect_db::name_hash;
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_reader_chokes::startup_reader_deferred::{DeferredRecorder, guest_thread_context};
use crate::startup_reader_chokes::{self as chokes, ImageRole, ImageUse, NativeBinding};
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
#[path = "startup_color_picker_fixed.rs"]
mod fixed;
#[path = "startup_color_picker_reduction.rs"]
mod reduction;
use skylinevice_color_picker::{
    MAX_REQUESTS, MAX_TILES, Program, RECORD_DWORDS, REDUCTION_STAGE, SET_PICKED_STAGE,
    TABLE_DWORDS, verify_stage,
};
use std::sync::{Arc, OnceLock};

const SHIFT: usize = 0x10000;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;

pub(crate) static COLOR_GUARD: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("Row180PasstablesColor")) as u32);
pub(crate) static REDUCTION_CUT: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("ColorPickerReductionAnchor1")) as u32);
pub(crate) static REDUCTION_JOIN: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("ColorPickerAnchorsAnchor9")) as u32);
pub(crate) static SET_PICKED_CUT: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("ColorPickerSetPickedAnchor3")) as u32);
pub(crate) static SET_PICKED_JOIN: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("ColorPickerAnchorsAnchor12")) as u32);
/// First instruction of the nonempty raster branch of `01317B80`.
pub(crate) static RASTER_GATE: std::sync::LazyLock<u32> =
    std::sync::LazyLock::new(|| (sv_core::sym!("ColorPicker_RasterBranchEntry")) as u32);

/// Effect cell written at `02F31F94` and read by `02F31FA6`.
const EFFECT_CELL: usize = 0x0BED_1A00;
const STAGE_REDUCTION: usize = 0x0BED_1A08;
const STAGE_FIXED: usize = 0x0BED_1A10;
const COLOR_VIEW: usize = 0x0BED_19F0;
const DEPTH_VIEW: usize = 0x0BED_19F8;
const TABLE_ROOT: usize = 0x0BED_1A20;
static TABLE_ALIAS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ColorPickerTableAlias"));
const TECHNIQUE_PICKER: u32 = 0x9e33_354b;
const NAME_HASH_COLOR_PICKER: u32 = 0x26b4_3b10;

// Receiver (`RDI` of 01317B80 / 013175E0) and guest context offsets.
const RECV_TILE_COUNT: usize = 0x39A8; // u8
const RECV_EXPLICIT_COUNT: usize = 0x34A8; // u8, explicit items (0x70 each at +34A0)
const RECV_SCENE_COUNT: usize = 0x34B8; // u8, scene candidates (0x60 each at +34B0)
const RECV_TILE_RECORDS: usize = 0x34BC; // count * 36 bytes
const RECV_REQUEST_COUNT: usize = 0x49AC; // u16
const RECV_REQUESTS: usize = 0x39AC; // count * 8 bytes
const CTX_WORK: usize = 0x12124; // u8, set by the stock dispatch path

static RECORDER: OnceLock<DeferredRecorder> = OnceLock::new();

pub(crate) fn retire_device() -> bool {
    fixed::retire_device() | reduction::retire_device()
}

pub(crate) fn register_recorder(rec: DeferredRecorder) -> Result<()> {
    RECORDER
        .set(rec)
        .map_err(|_| anyhow::anyhow!("duplicate ColorPicker recorder"))
}

unsafe fn get<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}
unsafe fn cell<T: Copy>(image: usize, va: usize) -> T {
    unsafe { get(image + SHIFT + va) }
}

/// Verified native stage identities of the owned ColorPicker pass table.
struct Verified {
    ready: Arc<EffectReadiness>,
    /// `StageReadiness` addresses (what the owned table publishes in `+C60`).
    stage_addresses: [usize; 2],
}

fn verify_effect(image: usize, effect: usize) -> Result<Verified> {
    let (ready, _, _) = crate::startup_output::startup_row180_passtables::selected_pass(image, effect, 0, 0)
        .context("ColorPicker effect is not an owned pass table")?;
    let bytes = ready.catalog().bytes();
    let entry = ready
        .effect("ColorPicker")
        .context("mounted catalog has no ColorPicker effect")?;
    ensure!(
        name_hash(&bytes[entry.name.clone()]) == NAME_HASH_COLOR_PICKER,
        "ColorPicker effect name hash changed"
    );
    let [technique] = entry.techniques.as_slice() else {
        bail!("ColorPicker has {} techniques", entry.techniques.len());
    };
    ensure!(
        name_hash(&bytes[technique.name.clone()]) == TECHNIQUE_PICKER && technique.passes == (0..2),
        "ColorPicker technique changed"
    );
    let mut stage_addresses = [0usize; 2];
    for (variation, (want, expect)) in [
        (REDUCTION_STAGE, Program::Reduction),
        (SET_PICKED_STAGE, Program::SetPickedColors),
    ]
    .into_iter()
    .enumerate()
    {
        let pass = entry
            .pass(0, variation)
            .context("ColorPicker pass variation missing")?;
        let PassStages::Compute(id) = pass.stages else {
            bail!("ColorPicker variation {variation} is not compute");
        };
        let stage = ready.stage(id).context("ColorPicker stage missing")?;
        let program = stage.program.as_ref().context("ColorPicker stage has no program")?;
        let meta = program
            .reflection
            .compute
            .as_ref()
            .context("ColorPicker stage has no compute metadata")?;
        ensure!(
            bytes[stage.name.clone()] == *want.as_bytes(),
            "ColorPicker stage {variation} renamed"
        );
        let got = verify_stage(want, &bytes[program.code.clone()], meta.workgroup, meta.lds_dwords)?;
        ensure!(got == expect, "ColorPicker stage {variation} is the wrong program");
        stage_addresses[variation] = std::ptr::from_ref(stage).addr();
    }
    Ok(Verified { ready, stage_addresses })
}

/// `02F31FDF`: nonzero keeps the focused trap. The thunk calls this only when
/// the effect register is an owned pass table; 0 lets the stock reader run on
/// it. Foreign (stock) effects never reach here.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_color_picker_admit(image: usize, effect: usize) -> u32 {
    if crate::startup_output::startup_row180_passtables::skylinevice_row180_passtables_is_effect(image, effect) == 0 {
        return 0;
    }
    match std::panic::catch_unwind(|| verify_effect(image, effect)) {
        Ok(Ok(_)) => 0,
        Ok(Err(error)) => {
            eprintln!("[arena] ColorPicker admit refused: {error:#}");
            1
        }
        Err(_) => {
            eprintln!("[arena] ColorPicker admit panicked");
            1
        }
    }
}

struct Resolved {
    color: Option<NativeBinding>,
    depth: Option<NativeBinding>,
    table: Arc<crate::sched::startup_row180_ph_g4::BufferRoot>,
}

unsafe fn resolve_table(image: usize) -> Result<Arc<crate::sched::startup_row180_ph_g4::BufferRoot>> {
    ensure!(
        unsafe { cell::<usize>(image, TABLE_ROOT) } == 0 && unsafe { cell::<usize>(image, (*TABLE_ALIAS)) } == 0,
        "ColorPicker table root is a stock console root; its native owner is not active"
    );
    let root = crate::sched::startup_row180_ph_g4::c17_table_root(image)?
        .context("C17 typed table root has no native owner (0BED1A20)")?;
    let size = root.size;
    ensure!(
        size == u64::from(TABLE_DWORDS) * 4,
        "C17 table root is {size} bytes, expected {}",
        u64::from(TABLE_DWORDS) * 4
    );
    Ok(root)
}

const REDUCTION_EXTENT: vk::Extent3D = vk::Extent3D {
    width: MAX_TILES * skylinevice_color_picker::TILE as u32,
    height: skylinevice_color_picker::TILE as u32,
    depth: 1,
};

fn validate_reduction_view(
    va: usize,
    role: ImageRole,
    format: vk::Format,
    extent: vk::Extent3D,
    usage: vk::ImageUsageFlags,
    range: vk::ImageSubresourceRange,
) -> Result<()> {
    // The verified pair (0386B3CB / 0386B3FF) is one sRGB mip and one D16 mip.
    // An otherwise compatible UNORM alias silently feeds encoded RGB to the mean.
    let (want, aspect) = match (va, role) {
        (COLOR_VIEW, ImageRole::Color) => (vk::Format::R8G8B8A8_SRGB, vk::ImageAspectFlags::COLOR),
        (DEPTH_VIEW, ImageRole::Depth) => (vk::Format::D16_UNORM, vk::ImageAspectFlags::DEPTH),
        _ => bail!("ColorPicker target {va:#x} has unexpected role {role:?}"),
    };
    ensure!(format == want, "ColorPicker target {va:#x} has format {format:?}, expected {want:?}");
    ensure!(extent == REDUCTION_EXTENT, "ColorPicker target {va:#x} has unexpected extent {extent:?}");
    ensure!(usage.contains(vk::ImageUsageFlags::SAMPLED), "ColorPicker target {va:#x} is not sampleable");
    ensure!(
        range.aspect_mask == aspect && range.base_mip_level == 0 && range.base_array_layer == 0
            && matches!(range.level_count, 1 | vk::REMAINING_MIP_LEVELS)
            && matches!(range.layer_count, 1 | vk::REMAINING_ARRAY_LAYERS),
        "ColorPicker target {va:#x} has unexpected subresources {range:?}"
    );
    Ok(())
}

unsafe fn resolve_targets(image: usize, reduction: bool) -> Result<Resolved> {
    let table = unsafe { resolve_table(image) }?;
    if !reduction {
        return Ok(Resolved { color: None, depth: None, table });
    }
    let attach = |va: usize| -> Result<NativeBinding> {
        let view = unsafe { cell::<usize>(image, va) };
        ensure!(view != 0, "ColorPicker view cell {va:#x} is null");
        // The callback sets engine pass 0x0c at 01317BD9 and has not advanced
        // it at 013182FD; G4 owns the pair within the key's [12,13] interval.
        let binding = unsafe {
            crate::sched::startup_row180_ph_g4::color_picker_target(image, view, 0x0c, true)
        }?.with_context(|| {
            format!("ColorPicker target view {view:#x} ({va:#x}) has no native G4 owner")
        })?;
        let NativeBinding::Image { role: got, format, extent, usage, range, .. } = &binding else {
            bail!("ColorPicker target {va:#x} resolved to a buffer");
        };
        validate_reduction_view(va, *got, *format, *extent, *usage, *range)?;
        Ok(binding)
    };
    Ok(Resolved {
        color: Some(attach(COLOR_VIEW)?),
        depth: Some(attach(DEPTH_VIEW)?),
        table,
    })
}

fn request_buffer(bytes: &[u8]) -> Result<OwnedBuffer> {
    crate::vk_device::with_startup_device(|instance, physical, device| {
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                bytes.len().max(16) as u64,
                vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )
        }?;
        let mapped = unsafe { buffer.map_coherent() }?;
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped, bytes.len()) };
        Ok(buffer)
    })
}

/// Mode 2: `01317D61`, the first instruction after the stock nonempty gate
/// `01317D4B..5B` (`u8 +34B8 | u8 +34A8`). Both counts and the tile count
/// `+39A8` are copied by `0036E3F0` from the update-side queues `+17A4`,
/// `+ED4` and `+1D54`, whose only producer is `01EB3210` (22 callers, none
/// on a verified menu root). The branch rasterizes entity drawables into the
/// 560x16 G4 pair through the dynamic `013191B0` vslots (`+48` query, `+30`
/// draw) and drains `01315AA0` before the reduction; there is no native
/// entity raster recorder yet, so this is a focused stop naming the queues.
/// Never replays the console clear/bind/draw half on a native or stock pair.
unsafe fn raster_gate(recv: usize) -> Result<u32> {
    let explicit = unsafe { get::<u8>(recv + RECV_EXPLICIT_COUNT) };
    let scene = unsafe { get::<u8>(recv + RECV_SCENE_COUNT) };
    let tiles = unsafe { get::<u8>(recv + RECV_TILE_COUNT) };
    let fixed = unsafe { get::<u16>(recv + RECV_REQUEST_COUNT) };
    if explicit == 0 && scene == 0 {
        // The stock gate already branched to 01318766; unreachable here.
        return Ok(STOCK);
    }
    if crate::startup_witness_trace::enabled() {
        crate::startup_witness_trace::emit("s5", (*RASTER_GATE), "color_picker_raster_nonempty",
            format_args!("recv={recv:#x} explicit={explicit} scene={scene} tiles={tiles} fixed={fixed}"));
    }
    bail!(
        "ColorPicker nonempty raster at 01317D61 (explicit={explicit} scene={scene} tiles={tiles} fixed={fixed}, \
         queued by 01EB3210): native entity raster recorder for 013191B0/01315AA0 is not implemented"
    )
}

unsafe fn route(image: usize, recv: usize, mode: u32) -> Result<u32> {
    if mode == 2 {
        return unsafe { raster_gate(recv) };
    }
    let reduction = mode == 0;
    ensure!(mode <= 1, "unknown ColorPicker mode {mode}");
    let (count, stage_cell) = if reduction {
        (u32::from(unsafe { get::<u8>(recv + RECV_TILE_COUNT) }), STAGE_REDUCTION)
    } else {
        (u32::from(unsafe { get::<u16>(recv + RECV_REQUEST_COUNT) }), STAGE_FIXED)
    };
    // The stock gate already rejected an empty queue; replay is exactly stock.
    if count == 0 {
        return Ok(STOCK);
    }
    ensure!(
        count <= if reduction { MAX_TILES } else { MAX_REQUESTS },
        "ColorPicker count {count} exceeds the engine limit"
    );
    let effect = unsafe { cell::<usize>(image, EFFECT_CELL) };
    let verified = verify_effect(image, effect)?;
    let want = verified.stage_addresses[usize::from(!reduction)];
    let have = unsafe { cell::<usize>(image, stage_cell) };
    // A console stage object here would be the stock layout: never replay it on
    // a native pointer and never run native work for a pointer we did not publish.
    ensure!(have == want, "stage cell {stage_cell:#x} = {have:#x}, native stage is {want:#x}");
    let resolved = unsafe { resolve_targets(image, reduction) }?;
    let (ctx, record): (usize, &DeferredRecorder) = {
        let ctx = unsafe { guest_thread_context(image) }.1;
        ensure!(ctx != 0, "no guest command context");
        (ctx, RECORDER.get().context("ColorPicker has no active recorder")?)
    };
    let upload: Vec<u8> = if reduction {
        let words = unsafe {
            std::slice::from_raw_parts((recv + RECV_TILE_RECORDS) as *const u8, count as usize * RECORD_DWORDS * 4)
        };
        words.to_vec()
    } else {
        unsafe { std::slice::from_raw_parts((recv + RECV_REQUESTS) as *const u8, count as usize * 8) }.to_vec()
    };
    let requests = request_buffer(&upload)?;
    // Build before entering the recording callback: pipeline creation borrows
    // the startup device, whose owner may also drive the recording.
    let mut fixed_dispatch = if reduction {
        None
    } else {
        Some((fixed::pipeline(&verified.ready)?, fixed::params(count)?))
    };
    // sv-shader lowering of the mounted CS_Reduction (5-168); same rule as
    // the fixed pipeline: build before the recording callback.
    let mut reduction_pipe = if reduction {
        Some(reduction::pipeline(&verified.ready)?)
    } else {
        None
    };
    let mut once = Some(requests);
    let (table, table_size) = (resolved.table.handle(), resolved.table.size);
    ensure!(
        record(image, ctx, &mut |rec| {
            (rec.retain)(resolved.table.clone())?;
            let requests = once.take().context("ColorPicker recorder repeated")?;
            let table_info = vk::DescriptorBufferInfo::default().buffer(table).range(table_size);
            if reduction {
                let pipe = reduction_pipe.take().context("ColorPicker reduction recorder repeated")?;
                let (Some(color), Some(depth)) = (&resolved.color, &resolved.depth) else {
                    bail!("ColorPicker reduction has no targets");
                };
                let (
                    NativeBinding::Image { image: ci, view: cv, .. },
                    NativeBinding::Image { image: di, view: dv, .. },
                ) = (color, depth) else {
                    bail!("ColorPicker target is not an image");
                };
                // Do not let use_image's lazy attachment initialization stand in
                // for the title's preceding clear/raster pass. Tracking is only
                // a necessary condition, not proof the raster draw was lowered.
                for target in [*ci, *di] {
                    ensure!(
                        chokes::tracked_upload_layout(image, target)?.is_some(),
                        "ColorPicker target {target:?} has no tracked attachment producer"
                    );
                }
                chokes::use_image(rec, image, color, ImageUse::ComputeSampled)?;
                chokes::use_image(rec, image, depth, ImageUse::ComputeSampled)?;
                let targets = reduction::Targets { depth: *dv, color: *cv };
                reduction::record(rec, &pipe, targets, requests, table_info, count)?;
            } else {
                let (pipe, params) = fixed_dispatch.take().context("ColorPicker fixed recorder repeated")?;
                fixed::record(rec, &pipe, requests, params, table_info, count)?;
            }
            Ok(())
        })?,
        "ColorPicker has no owning recording"
    );
    unsafe { ((ctx + CTX_WORK) as *mut u8).write(1) };
    Ok(NATIVE)
}

/// `mode` 0 = `CS_Reduction` block of `01317B80`, 1 = `CS_SetPickedColors`
/// block of `013175E0`, 2 = the nonempty raster branch of `01317B80`. `recv` is
/// the picker receiver. 0 replays stock, 1 resumes at the join, 2 traps.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_color_picker_pass(image: usize, recv: usize, mode: u32) -> u32 {
    match std::panic::catch_unwind(|| unsafe { route(image, recv, mode) }) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("[arena] ColorPicker pass {mode}: {error:#}");
            STOP
        }
        Err(_) => {
            eprintln!("[arena] ColorPicker pass {mode} panicked");
            STOP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduction_requires_the_retail_image_views() -> Result<()> {
        let color = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1);
        let depth = color.aspect_mask(vk::ImageAspectFlags::DEPTH);
        let extent = REDUCTION_EXTENT;
        let sampled = vk::ImageUsageFlags::SAMPLED;
        let srgb = vk::Format::R8G8B8A8_SRGB;
        let d16 = vk::Format::D16_UNORM;
        validate_reduction_view(COLOR_VIEW, ImageRole::Color, srgb, extent, sampled, color)?;
        validate_reduction_view(DEPTH_VIEW, ImageRole::Depth, d16, extent, sampled, depth)?;
        assert!(validate_reduction_view(COLOR_VIEW, ImageRole::Color, vk::Format::R8G8B8A8_UNORM, extent, sampled, color).is_err());
        assert!(validate_reduction_view(DEPTH_VIEW, ImageRole::Depth, d16, extent, sampled, color).is_err());
        assert!(validate_reduction_view(COLOR_VIEW, ImageRole::Color, srgb, vk::Extent3D { width: 544, ..extent }, sampled, color).is_err());
        assert!(validate_reduction_view(COLOR_VIEW, ImageRole::Color, srgb, extent, vk::ImageUsageFlags::COLOR_ATTACHMENT, color).is_err());
        assert!(validate_reduction_view(COLOR_VIEW, ImageRole::Color, srgb, extent, sampled, color.base_mip_level(1)).is_err());
        Ok(())
    }

    #[test]
    fn gates_and_empty_queue_replay_stock_without_touching_native_state() {
        // A receiver with both counts zero must replay stock (what stock does with an
        // empty queue) before any lookup, device or recorder is consulted.
        let mut recv = vec![0u8; 0x5000];
        let base = recv.as_mut_ptr() as usize;
        for mode in [0u32, 1] {
            let status = unsafe { skylinevice_color_picker_pass(0, base, mode) };
            assert_eq!(status, STOCK, "mode {mode}");
        }
        // The raster gate only follows a nonempty stock gate; an empty receiver
        // is stock there too.
        assert_eq!(unsafe { skylinevice_color_picker_pass(0, base, 2) }, STOCK);
        // A bad mode is a focused stop, not a replay.
        assert_eq!(unsafe { skylinevice_color_picker_pass(0, base, 7) }, STOP);
    }

    /// Verifies the committed FNV-1a/workgroup/LDS identities against the local dump, through the
    /// same readiness path the owner uses, and that the owned pass table publishes the very stage
    /// addresses `verify_effect` expects in `0BED1A08/10`.
    #[test]
    #[ignore = "requires the local retail shaders.rpf dump"]
    fn mounted_stages_verify() -> Result<()> {
        use crate::startup_effect_db::{MountedMember, decode_mode_one};
        use std::io::{Read, Seek, SeekFrom};
        let Some(path) = sv_core::dump::shaders_rpf_for_test() else { return Ok(()) };
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::Start(0x40000))?;
        let mut bytes = vec![0; 0x0e90_0dbf];
        file.read_exact(&mut bytes)?;
        let member = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
        let db = Arc::new(decode_mode_one(
            MountedMember { expected_path: member, opened_path: member, logical_len: bytes.len(), extended_stages: false },
            bytes,
        )?);
        let ready = Arc::new(EffectReadiness::build_for_effect(Arc::clone(&db), false, "ColorPicker")?);
        let entry = ready.effect("ColorPicker").context("effect")?;
        for (v, want) in [(0usize, REDUCTION_STAGE), (1, SET_PICKED_STAGE)] {
            let PassStages::Compute(id) = entry.pass(0, v).context("pass")?.stages else { bail!("not compute") };
            let stage = ready.stage(id).context("stage")?;
            let program = stage.program.as_ref().context("program")?;
            let meta = program.reflection.compute.as_ref().context("meta")?;
            let got = verify_stage(want, &ready.catalog().bytes()[program.code.clone()], meta.workgroup, meta.lds_dwords)?;
            assert_eq!(got, if v == 0 { Program::Reduction } else { Program::SetPickedColors });
        }
        // A one-byte change of the program must be refused.
        let PassStages::Compute(id) = entry.pass(0, 0).unwrap().stages else { unreachable!() };
        let program = ready.stage(id).unwrap().program.as_ref().unwrap();
        let mut code = ready.catalog().bytes()[program.code.clone()].to_vec();
        code[0x100] ^= 1;
        let meta = program.reflection.compute.as_ref().unwrap();
        assert!(verify_stage(REDUCTION_STAGE, &code, meta.workgroup, meta.lds_dwords).is_err());
        // r51-s5: the mounted CS_Reduction lowers through sv-shader with the
        // ISA-derived SRT contract (depth +0x10, colour +0x30, records +0x0,
        // table +0x50 with request stride), the same check the runtime applies.
        let PassStages::Compute(id) = entry.pass(0, 0).unwrap().stages else { unreachable!() };
        let input = sv_shader::fxdb::pass_stage_input(&ready, &entry.pass(0, 0).unwrap().stages, id)?;
        let lowered = sv_shader::lower(&input, &Default::default())?;
        reduction::check_abi(&lowered)?;
        assert_eq!(reduction::push_words(), [0, 0, 4]);
        Ok(())
    }

    #[test]
    fn nonempty_raster_is_a_focused_stop() {
        // No native entity raster recorder: either nonempty lane stops at 01317D61
        // before the console clear/bind/draw half.
        for at in [RECV_EXPLICIT_COUNT, RECV_SCENE_COUNT] {
            let mut recv = vec![0u8; 0x5000];
            recv[at] = 1;
            let base = recv.as_mut_ptr() as usize;
            assert_eq!(unsafe { skylinevice_color_picker_pass(0, base, 2) }, STOP);
        }
    }

    #[test]
    fn counts_above_the_engine_clamp_stop() {
        let mut recv = vec![0u8; 0x5000];
        recv[RECV_TILE_COUNT] = 36; // the engine clamps to 35 at 013182F5 before the cut
        let base = recv.as_mut_ptr() as usize;
        assert_eq!(unsafe { skylinevice_color_picker_pass(0, base, 0) }, STOP);
        recv[RECV_REQUEST_COUNT..RECV_REQUEST_COUNT + 2].copy_from_slice(&513u16.to_le_bytes());
        assert_eq!(unsafe { skylinevice_color_picker_pass(0, base, 1) }, STOP);
    }
}
