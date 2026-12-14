//! 01352640 follows the recorded job 65 depth lists. Job 66 remains
//! diagnostic only. Job 82 (0315CB70 thunk, body 0315CB80 phase C) builds the
//! pyramid with the default technique (`BuildSceneDepthPyramid(0)`) under the
//! `u16[phase+0x5E00] & 0x28 == 0x28` gate; see `run_job82`.
#[path = "depth_pyramid_images.rs"]
mod depth_pyramid_images;
use depth_pyramid_images::FirstBlock;

use super::{DECLARATIONS, DEPTH_PYRAMID, PassStages, full_effects};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::startup_effect_readiness::{EffectReadiness, StageId};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};
use sv_core::startup_guard_log::observe_once;
use sv_frame::{FrameGeneration, frame_graph::JobCtx};
use sv_prim::startup_prim_texfamily::OwnedSampledView;
use sv_prim::startup_reader_chokes::NativeBinding;
use sv_prim::startup_reader_draws::{DescriptorResource, DescriptorWrite};

const JOB65: u32 = 0x02E3_3460;
const JOB66: u32 = 0x0134_EF90;
/// Scheduler thunk 0315CB70 (type 82); the queued function VA the frame graph sees.
const JOB82: u32 = 0x0315_CB70;

// 02E35B87..02E35BB2 and 02E364AC select job 65 lists from the low word.
fn list_flags(mem: &dyn TitleMemory, job: u32, phase: usize) -> Result<Option<u32>> {
    if job != JOB65 {
        return Ok(None);
    }
    let flags = mem.u16_at(phase + 0x5e00)?;
    Ok((flags & 7 != 0).then_some(u32::from(flags)))
}

// 0315CB80 l.2191 (site 03160113): `(~(u8)[phase+0x5E00] & 0x28) == 0`.
fn job82_gate(mem: &dyn TitleMemory, phase: usize) -> Result<bool> {
    Ok(mem.u16_at(phase + 0x5e00)? & 0x28 == 0x28)
}

// 02E369DF reads the dword after list traversal. Only job 65 has the extra global test.
fn candidate(mem: &dyn TitleMemory, job: u32, flags: u32) -> Result<bool> {
    Ok(flags & 0x18 == 0x18
        && match job {
            JOB65 => {
                flags & 7 != 0
                    || (mem.u8_at(mem.global(0x0BF6_DF00))? == 0
                        && mem.u16_at(mem.global(0x0BF6_DF10))? == 0x1ff)
            }
            JOB66 => true,
            _ => false,
        })
}

#[derive(Clone, Copy, Debug)]
struct Backing {
    key: usize,
    extent: [u32; 2],
    mips: u8,
}

fn backing(mem: &dyn TitleMemory, global: u32) -> Result<Backing> {
    let shell = mem.global_ptr(global)?;
    ensure!(shell != 0, "missing shell at {global:#x}");
    let key = mem.u64_at(shell + 8)? as usize;
    ensure!(key != 0, "missing backing at {shell:#x}");
    let extent = [
        mem.u16_at(key + 0x38)? as u32,
        mem.u16_at(key + 0x3a)? as u32,
    ];
    ensure!(!extent.contains(&0), "empty extent {extent:?} at {key:#x}");
    Ok(Backing {
        key,
        extent,
        mips: mem.u8_at(key + 0x42)?,
    })
}

#[derive(Debug, PartialEq)]
struct Block {
    input_mip: Option<u8>,
    first: u8,
    outputs: u8,
    selector: usize,
    variation: usize,
    groups: [u32; 3],
}

fn blocks(job: u32, src: [u32; 2], dst: [u32; 2], mips: u8) -> impl Iterator<Item = Block> {
    let axis = |i: usize| {
        (src[i] as f32 * (dst[i] as f32).recip())
            .ceil()
            .clamp(2., 4.) as usize
    };
    let first_variation = 3 * axis(0) + axis(1) - 4;
    (0..mips).step_by(4).map(move |first| {
        let outputs = (mips - first).min(4);
        let [x, y] = dst.map(|v| v.checked_shr(first.into()).unwrap_or(0).max(1).div_ceil(8));
        Block {
            input_mip: first.checked_sub(1),
            first,
            outputs,
            selector: usize::from(first == 0 && job == JOB65),
            variation: if first == 0 {
                first_variation
            } else {
                usize::from(outputs - 1)
            },
            groups: [x, y, 1],
        }
    })
}

// The first job 65 dispatch writes four levels. The two view arrays
// at 0B3EFCB0 and 0B3EFD30 each have sixteen entries.
fn check_levels([w, h]: [u32; 2], mips: u8) -> Result<()> {
    let legal = u32::BITS - w.max(h).leading_zeros();
    ensure!(
        w != 0 && h != 0 && (4..=16).contains(&mips) && u32::from(mips) <= legal,
        "invalid depth pyramid {w}x{h} with {mips} levels"
    );
    Ok(())
}

// 01352640 indexes the first pass by clamped per-axis reduction, then
// selects the default technique by the number of outputs remaining.
fn check_stage(block: &Block, id: StageId, hash: u64) -> Result<()> {
    const FIRST: [u64; 9] = [
        0x19d4_b6ef_1721_3179,
        0x3c6a_5ebb_a2fb_642f,
        0xc396_8496_2f02_dc8f,
        0x9795_77da_b76a_00b7,
        0xa847_952d_eb64_c052,
        0x18a4_7edd_aa62_31b8,
        0x92dc_4e22_69c6_70cf,
        0x329a_e5d4_7c9f_305e,
        0x0164_6237_76a5_57f5,
    ];
    const LATER: [u64; 4] = [
        0xcd68_e115_95d5_6242,
        0xbff0_1cc3_196c_514f,
        0x85fc_8862_1faf_a9d4,
        0x2c93_7074_9db1_98c5,
    ];
    let (ordinal, expected) = match (block.first, block.selector, block.outputs, block.variation) {
        (0, 1, 4, n @ 4..=12) => (325 + (n - 4) as u32, FIRST[n - 4]),
        (first, 0, outputs, n @ 0..=3) if first != 0 && usize::from(outputs) == n + 1 => {
            (308 + n as u32, LATER[n])
        }
        _ => bail!("invalid job65 pyramid block {block:?}"),
    };
    ensure!(
        (id.family, id.ordinal, hash) == (5, ordinal, expected),
        "expected CS{ordinal} {expected:016x}, received {id:?} {hash:016x}"
    );
    Ok(())
}

struct Plan {
    source: Backing,
    target: Backing,
    ready: Arc<EffectReadiness>,
    stages: Vec<(Block, StageId)>,
    details: String,
}

fn plan(mem: &dyn TitleMemory, image: usize, job: u32) -> Result<Plan> {
    use std::fmt::Write;
    let source = backing(mem, 0x0BF1_A428)?;
    let target = backing(mem, 0x0B3E_FC98)?;
    let (src, dst, mips) = (source.extent, target.extent, target.mips);
    let mut details = format!(
        "source={:#x} {src:?} target={:#x} {dst:?} mips={mips} CAD86F76={:?}",
        source.key,
        target.key,
        [dst[0], dst[1], src[0], src[1]]
    );
    ensure!(mips != 0, "{details} empty pyramid");
    if job == JOB65 {
        check_levels(dst, mips).with_context(|| details.clone())?;
    }
    let (ready, selectors) = {
        let full = full_effects()?;
        let slots = full
            .row180_effects
            .0
            .lock()
            .ok()
            .context("row 180 lock poisoned")?;
        let owner = slots[DEPTH_PYRAMID]
            .as_ref()
            .filter(|v| v.image == image)
            .with_context(|| format!("{details} missing depth_pyramid owner for {image:#x}"))?;
        (owner.effect.clone(), owner.selectors)
    };
    let effect = ready
        .effect(DECLARATIONS[DEPTH_PYRAMID].name)
        .context("missing mounted depth_pyramid")?;
    let mut stages = Vec::new();
    for block in blocks(job, src, dst, mips) {
        let technique = usize::from(selectors[block.selector]);
        write!(details, " {block:?} technique={technique}")?;
        let pass = effect
            .pass(technique, block.variation)
            .with_context(|| format!("{details} missing pass"))?;
        let PassStages::Compute(id) = &pass.stages else {
            bail!("{details} expected compute")
        };
        let input = sv_shader::fxdb::pass_stage_input(&ready, &pass.stages, *id)
            .with_context(|| details.clone())?;
        let hash = sv_shader::fnv1a64(input.code);
        write!(details, " CS{} hash={hash:016x}", id.ordinal)?;
        ensure!(id.family == 5, "{details} unexpected family {}", id.family);
        if job == JOB65 {
            check_stage(&block, *id, hash).with_context(|| details.clone())?;
        } else if (src, dst, mips) == ([1280, 720], [512, 256], 9) {
            let expected = match block.first {
                0 => (316, 0xb603_f2eb_5b52_1b5b),
                4 => (311, 0x2c93_7074_9db1_98c5),
                _ => (308, 0xcd68_e115_95d5_6242),
            };
            ensure!(
                (id.ordinal, hash) == expected,
                "{details} expected CS{} {:016x}",
                expected.0,
                expected.1
            );
        }
        stages.push((block, *id));
    }
    Ok(Plan {
        source,
        target,
        ready,
        stages,
        details,
    })
}

/// CS316 (default technique, jobs 66 and 82) binds scene depth at 0 and the
/// outputs at 1..4 only. Every other first stage is the job 65 CS325..CS337
/// layout, which needs the rotating input and the CA14DCC1 words.
fn needs_rotating(first_ordinal: u32) -> bool {
    first_ordinal != 316
}

fn first_layout(first_ordinal: u32, rotating: Option<usize>) -> Result<FirstBlock> {
    if !needs_rotating(first_ordinal) {
        return Ok(FirstBlock::Cs316);
    }
    Ok(FirstBlock::Cs329 {
        rotating: rotating.context("009331C0 rotating depth inputs missing")?,
    })
}

fn push(src: [u32; 2], dst: [u32; 2], first: u8) -> Vec<u32> {
    // Relocated descriptor pointers occupy four dwords and carry no GPU address.
    let mut words = vec![0; 4];
    words.extend(dst.map(|n| ((n >> first).max(1) as f32).recip().to_bits()));
    if first == 0 {
        words.extend(src.map(|n| (n as f32).recip().to_bits()));
    }
    words
}

fn constant<const N: usize>(
    ctx: &mut JobCtx<'_>,
    frame: FrameGeneration,
    binding: u32,
    bytes: [u8; N],
) -> Result<DescriptorWrite> {
    let slices = crate::native_mainview::job::upload_depth_material_rows(ctx, frame, &[bytes])?;
    ensure!(
        slices.len() == 1 && slices[0].range == N as u64,
        "first pyramid pass binding {binding} expected one {N}-byte upload"
    );
    Ok(DescriptorWrite {
        set: 0,
        binding,
        ty: vk::DescriptorType::STORAGE_BUFFER,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Buffer(slices[0].buffer_slice()),
    })
}

// A recording receipt carries identities only. Descriptor leases and barriers
// stay with the native command recorder. Replacing the slot on entry also
// prevents a late completion of an older job from reviving a stale receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PyramidImage {
    backing: usize,
    handle: vk::Image,
    dimensions: (u32, u32),
}

impl PyramidImage {
    fn from_write(writes: &[DescriptorWrite], binding: u32, backing: usize) -> Result<Self> {
        let write = writes
            .iter()
            .find(|w| w.set == 0 && w.binding == binding)
            .with_context(|| format!("first pyramid pass missing binding {binding}"))?;
        let DescriptorResource::Image {
            binding: NativeBinding::Image {
                image, dimensions, ..
            },
            ..
        } = &write.resource
        else {
            bail!("first pyramid pass binding {binding} is not an image");
        };
        Ok(Self {
            backing,
            handle: *image,
            dimensions: *dimensions,
        })
    }

    fn require(self, actual: Self, range: vk::ImageSubresourceRange) -> Result<()> {
        ensure!(
            actual == self,
            "CS619 expected {self:?}, received {actual:?}"
        );
        ensure!(
            range.aspect_mask == vk::ImageAspectFlags::COLOR
                && range.base_mip_level == 0
                && range.base_array_layer == 0
                && (range.level_count, range.layer_count) == self.dimensions,
            "CS619 expected whole {self:?}, received {range:?}"
        );
        Ok(())
    }
}

#[derive(Debug)]
struct Receipt {
    frame: FrameGeneration,
    work: usize,
    pair: [PyramidImage; 2],
}

type Slot = Arc<OnceLock<Receipt>>;
static RECEIPTS: Mutex<BTreeMap<usize, Slot>> = Mutex::new(BTreeMap::new());

fn begin(slots: &mut BTreeMap<usize, Slot>, image: usize) -> Slot {
    let slot = Slot::default();
    slots.insert(image, slot.clone());
    slot
}

fn frame_receipt(
    slots: &BTreeMap<usize, Slot>,
    image: usize,
    frame: FrameGeneration,
) -> Result<&Receipt> {
    let receipt = slots
        .get(&image)
        .and_then(|s| s.get())
        .with_context(|| format!("no recorded job65 pyramid image={image:#x} frame={frame:?}"))?;
    ensure!(
        receipt.frame == frame,
        "job65 pyramid mismatch image={image:#x} frame={frame:?} recorded={receipt:?}"
    );
    Ok(receipt)
}

fn lookup(
    slots: &BTreeMap<usize, Slot>,
    image: usize,
    frame: FrameGeneration,
    work: usize,
) -> Result<[PyramidImage; 2]> {
    let receipt = frame_receipt(slots, image, frame)?;
    ensure!(
        work != 0 && receipt.work == work,
        "job65 pyramid mismatch image={image:#x} frame={frame:?} work={work:#x} recorded={receipt:?}"
    );
    Ok(receipt.pair)
}

/// The aggregate model pass reads only the destination, through
/// DepthPyramidWholeView. It has no rotating source or prop work key.
pub(crate) fn require_model_pyramid(
    image: usize,
    frame: FrameGeneration,
    view: &OwnedSampledView,
) -> Result<()> {
    let slots = RECEIPTS.lock().unwrap_or_else(|e| e.into_inner());
    let receipt = slots
        .get(&image)
        .and_then(|s| s.get())
        .context("CS656 missing job65 depth receipt")?;
    ensure!(
        receipt.frame == frame,
        "CS656 stale pyramid {:?} for {frame:?}",
        receipt.frame
    );
    receipt.pair[1].require(
        PyramidImage {
            backing: view.backing_key(),
            handle: view.image().image,
            dimensions: (view.image().mips, view.image().layers),
        },
        view.range(),
    )
}

/// CS619 consumes the rotating input followed by the complete job 65
/// pyramid. This proves recording order, not GPU completion.
pub(crate) fn require_job65_pyramid(
    image: usize,
    frame: FrameGeneration,
    work: usize,
    views: &[OwnedSampledView],
) -> Result<()> {
    let slots = RECEIPTS.lock().unwrap_or_else(|e| e.into_inner());
    let pair = lookup(&slots, image, frame, work)?;
    require_pair(pair, views)
}

/// Phase 22 has a separate work key but samples the same two image generations.
/// The caller checks its worker view independently of this ordered pair.
pub(crate) fn require_shared_pyramid(
    image: usize,
    frame: FrameGeneration,
    views: &[OwnedSampledView],
) -> Result<()> {
    let slots = RECEIPTS.lock().unwrap_or_else(|e| e.into_inner());
    let pair = frame_receipt(&slots, image, frame)?.pair;
    require_pair(pair, views)
}

fn require_pair(pair: [PyramidImage; 2], views: &[OwnedSampledView]) -> Result<()> {
    ensure!(
        views.len() == pair.len(),
        "CS619 expected rotating and target views, got {}",
        views.len()
    );
    for (expected, view) in pair.into_iter().zip(views) {
        expected.require(
            PyramidImage {
                backing: view.backing_key(),
                handle: view.image().image,
                dimensions: (view.image().mips, view.image().layers),
            },
            view.range(),
        )?;
    }
    Ok(())
}

fn record(
    mem: &dyn TitleMemory,
    image: usize,
    ctx: &mut JobCtx<'_>,
    frame: FrameGeneration,
    phase: usize,
    slot: &OnceLock<Receipt>,
    job: u32,
) -> Result<String> {
    let plan = plan(mem, image, job)?;
    let (src, dst) = (plan.source.extent, plan.target.extent);
    let first_ordinal = plan
        .stages
        .iter()
        .find_map(|(block, id)| (block.first == 0).then_some(id.ordinal))
        .context("missing initial depth pyramid block")?;
    let inputs = if needs_rotating(first_ordinal) {
        Some(
            crate::sched::startup_instance_culling::capture_depth_inputs()
                .context("009331C0 rotating depth inputs")?,
        )
    } else {
        None
    };
    let layout = first_layout(first_ordinal, inputs.map(|(entry, _)| entry))?;
    let dimensions = [dst[0], dst[1], src[0], src[1]];
    let mut passes = Vec::with_capacity(plan.stages.len());
    for (block, id) in plan.stages {
        let mut writes = Vec::new();
        if let (0, Some((_, words))) = (block.first, inputs) {
            let ca: [u8; 20] = words.map(u32::to_le_bytes).as_flattened().try_into()?;
            let cad: [u8; 16] = dimensions.map(u32::to_le_bytes).as_flattened().try_into()?;
            writes.push(constant(ctx, frame, 0, ca).context("depth pyramid CA14DCC1")?);
            writes.push(constant(ctx, frame, 1, cad).context("depth pyramid CAD86F76")?);
        }
        writes.extend(
            depth_pyramid_images::images(
                mem,
                image,
                layout,
                plan.source,
                plan.target,
                block.first,
                block.outputs,
            )
            .with_context(|| format!("CS{} images for {block:?} {layout:?}", id.ordinal))?,
        );
        passes.push((id, writes, push(src, dst, block.first), block.groups));
    }
    // Take the identities from the same validated descriptor writes that
    // are moved into the command recorder. A missing work key only prevents
    // consumer admission and does not change the depth producer. The CS316
    // layout has no rotating image and publishes no receipt.
    let pending = (|| -> Result<Receipt> {
        let FirstBlock::Cs329 { rotating } = layout else {
            bail!("CS316 first block has no rotating input");
        };
        let work = mem.u64_at(phase.checked_add(0x760).context("phase work overflow")?)? as usize;
        ensure!(work != 0, "missing job65 work");
        let writes = &passes
            .first()
            .context("missing initial depth pyramid block")?
            .1;
        Ok(Receipt {
            frame,
            work,
            pair: [
                PyramidImage::from_write(writes, 2, rotating)?,
                PyramidImage::from_write(writes, 4, plan.target.key)?,
            ],
        })
    })();
    let details = match inputs {
        Some((rotating, words)) => format!(
            "rotating={rotating:#x} CA14DCC1={words:x?} {}",
            plan.details
        ),
        None => format!("layout=CS316 {}", plan.details),
    };
    crate::startup_compute_items::record_depth_pyramid(image, frame, &plan.ready, passes)
        .with_context(|| details.clone())?;
    match pending {
        Ok(receipt) => {
            let work = receipt.work;
            let _ = slot.set(receipt);
            Ok(format!("{details} work={work:#x}"))
        }
        Err(error) => Ok(format!("{details} receipt unavailable: {error:#}")),
    }
}

/// Job 82 phase C. Runs before the wet/water epoch update (phase G). The
/// receipt is not published: consumers keep keying on the job 65 receipt, and
/// replacing it here would expire the job 65 work key. Returns whether the
/// gate selected the build.
pub(crate) fn run_job82(
    image: usize,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
) -> Result<bool> {
    ensure!(ctx.job.fn_va == JOB82, "not job 82");
    let phase = ctx.job.argument as usize;
    ensure!(phase != 0, "missing phase");
    let mem = ImageMemory::live()?;
    if !job82_gate(&mem, phase)? {
        return Ok(false);
    }
    let frame = crate::startup_output::active_frame_generation()?;
    let slot = OnceLock::new();
    let details = record(&mem, image, ctx, frame, phase, &slot, JOB82)?;
    observe_once("depth_pyramid job82", 0, || {
        format!("phase={phase:#x} frame={frame:?} {details} recorded on primary, submission pending")
    });
    Ok(true)
}

pub(crate) fn prepare_pending_depth(
    image: usize,
    job: u32,
    phase: usize,
    ctx: &mut sv_frame::frame_graph::JobCtx<'_>,
) {
    let slot = (job == JOB65).then(|| {
        crate::sched::startup_instance_culling::meshlet_queue::reset(image, phase);
        begin(
            &mut RECEIPTS.lock().unwrap_or_else(|e| e.into_inner()),
            image,
        )
    });
    let gate = (|| -> Result<_> {
        let mut mem = ImageMemory::live()?;
        ensure!(phase != 0, "missing phase");
        let receipt = list_flags(&mem, job, phase)?.and_then(|list| {
            crate::native_geometry::depth_lists::observe(&mut mem, image, phase, list, ctx)
        });
        let flags = mem.u32_at(phase + 0x5e00)?;
        let active = candidate(&mem, job, flags)?;
        Ok((mem, flags, active, receipt))
    })();
    match (gate, slot) {
        (Ok((mem, flags, true, Some(frame))), Some(slot)) => {
            // Diagnostics may be suppressed, recording must still run each frame.
            let result = record(&mem, image, ctx, frame, phase, &slot, JOB65);
            observe_once("depth_pyramid job65", result.is_ok() as u64, || {
                let context =
                    format!("job={job:08x} phase={phase:#x} flags={flags:#x} frame={frame:?}");
                match result {
                    Ok(details) => {
                        format!("{context} {details} recorded on primary, submission pending")
                    }
                    Err(error) => format!("{context} recording unavailable: {error:#}"),
                }
            });
        }
        (Ok((mem, flags, true, _)), _) => {
            observe_once("depth_pyramid candidate", job.into(), || {
                let rotating = if job == JOB65 {
                    match crate::sched::startup_instance_culling::capture_depth_inputs() {
                        Ok((entry, words)) => format!(
                            " missing complete depth receipt rotating={entry:#x} CA14DCC1={words:x?}"
                        ),
                        Err(error) => {
                            format!(
                                " missing complete depth receipt rotating unavailable: {error:#}"
                            )
                        }
                    }
                } else {
                    String::new()
                };
                let details = plan(&mem, image, job)
                    .map(|p| p.details)
                    .unwrap_or_else(|error| format!("unavailable: {error:#}"));
                format!(
                    "job={job:08x} phase={phase:#x} flags={flags:#x}{rotating} {details} dispatch pending"
                )
            })
        }
        (Ok(_), _) => (),
        (Err(error), _) => observe_once("depth_pyramid gate", job.into(), || {
            format!("job={job:08x} phase={phase:#x} unavailable: {error:#}")
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn first_layout_follows_the_selected_stage() {
        // Job 82's default technique selects CS316: no rotating capture.
        assert!(!needs_rotating(316));
        assert_eq!(first_layout(316, None).unwrap(), FirstBlock::Cs316);
        assert_eq!(first_layout(316, Some(5)).unwrap(), FirstBlock::Cs316);
        for ordinal in 325..=337 {
            assert!(needs_rotating(ordinal));
            assert_eq!(
                first_layout(ordinal, Some(5)).unwrap(),
                FirstBlock::Cs329 { rotating: 5 }
            );
            assert!(first_layout(ordinal, None).is_err());
        }
    }

    #[test]
    fn pyramid_receipt_expires_on_entry_and_rejects_late_publication() {
        let frame = FrameGeneration::synthetic(1, 2);
        let mut slots = BTreeMap::new();
        let image = PyramidImage {
            backing: 3,
            handle: vk::Image::null(),
            dimensions: (9, 1),
        };
        let receipt = || Receipt {
            frame,
            work: 4,
            pair: [image; 2],
        };
        let old = begin(&mut slots, 1);
        let next = begin(&mut slots, 1);
        old.set(receipt()).unwrap();
        assert!(lookup(&slots, 1, frame, 4).is_err());
        next.set(receipt()).unwrap();
        assert_eq!(lookup(&slots, 1, frame, 4).unwrap(), [image; 2]);
        assert!(lookup(&slots, 2, frame, 4).is_err());
        assert!(lookup(&slots, 1, frame, 5).is_err());
        assert!(lookup(&slots, 1, FrameGeneration::synthetic(2, 2), 4).is_err());
        assert!(lookup(&slots, 1, FrameGeneration::synthetic(1, 3), 4).is_err());
        begin(&mut slots, 2);
        assert!(lookup(&slots, 1, frame, 4).is_ok());
        begin(&mut slots, 1);
        assert!(lookup(&slots, 1, frame, 4).is_err());
    }

    #[test]
    fn shared_pyramid_requires_current_image_and_frame_without_reusing_work() {
        let frame = FrameGeneration::synthetic(1, 2);
        let mut slots = BTreeMap::new();
        let source = PyramidImage {
            backing: 3,
            handle: vk::Image::null(),
            dimensions: (1, 1),
        };
        let target = PyramidImage {
            backing: 5,
            dimensions: (9, 1),
            ..source
        };
        let pair = [source, target];
        begin(&mut slots, 1)
            .set(Receipt {
                frame,
                work: 4,
                pair,
            })
            .unwrap();
        assert_eq!(frame_receipt(&slots, 1, frame).unwrap().pair, pair);
        assert!(require_pair(pair, &[]).is_err());
        assert!(lookup(&slots, 1, frame, 6).is_err());
        assert!(lookup(&slots, 1, frame, 0).is_err());
        assert!(frame_receipt(&slots, 2, frame).is_err());
        assert!(frame_receipt(&slots, 1, FrameGeneration::synthetic(1, 3)).is_err());
        begin(&mut slots, 1);
        assert!(frame_receipt(&slots, 1, frame).is_err());
    }

    #[test]
    fn pyramid_consumer_requires_matching_backing_handle_and_whole_view() {
        use ash::vk::Handle;
        let target = PyramidImage {
            backing: 3,
            handle: vk::Image::from_raw(7),
            dimensions: (9, 1),
        };
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(9)
            .layer_count(1);
        assert!(target.require(target, range).is_ok());
        assert!(
            target
                .require(
                    PyramidImage {
                        backing: 4,
                        ..target
                    },
                    range
                )
                .is_err()
        );
        assert!(
            target
                .require(
                    PyramidImage {
                        handle: vk::Image::from_raw(8),
                        ..target
                    },
                    range
                )
                .is_err()
        );
        assert!(target.require(target, range.level_count(1)).is_err());
        assert!(target.require(target, range.base_mip_level(1)).is_err());
        assert!(target.require(target, range.base_array_layer(1)).is_err());
    }

    #[test]
    fn list_selection_is_independent_of_pyramid_bits_and_globals() -> Result<()> {
        let mut mem = FakeMemory::default();
        let phase = 0x10000;
        for bit in [1, 2, 4] {
            for pyramid in [0, 8, 0x10, 0x18] {
                let flags = 0xdead_0000 | bit | pyramid;
                mem.put_u32(phase + 0x5e00, flags)?;
                assert_eq!(list_flags(&mem, JOB65, phase)?, Some(bit | pyramid));
                assert_eq!(list_flags(&mem, JOB66, phase)?, None);
                assert_eq!(candidate(&mem, JOB65, flags)?, pyramid == 0x18);
                assert_eq!(candidate(&mem, JOB66, flags)?, pyramid == 0x18);
            }
        }
        mem.write(mem.g(0x0BF6_DF10), &0x1ffu16.to_le_bytes())?;
        mem.put_u32(phase + 0x5e00, 0xffff_0018)?;
        assert_eq!(list_flags(&mem, JOB65, phase)?, None);
        assert!(candidate(&mem, JOB65, mem.u32_at(phase + 0x5e00)?)?);
        Ok(())
    }

    #[test]
    fn job82_gate_needs_bits_3_and_5() -> Result<()> {
        let mut mem = FakeMemory::default();
        let phase = 0x10000;
        for (flags, want) in [
            (0x0000u32, false),
            (0x0008, false),
            (0x0020, false),
            (0x0028, true),
            (0x00ff, true),
            (0x0018, false),
            (0xffd7, false),
            (0xdead_0028, true),
        ] {
            mem.put_u32(phase + 0x5e00, flags)?;
            assert_eq!(job82_gate(&mem, phase)?, want, "{flags:#x}");
        }
        // Job 82 never uses the job 65 list selection or the job 65 global test.
        mem.put_u32(phase + 0x5e00, 0x28)?;
        assert_eq!(list_flags(&mem, JOB82, phase)?, None);
        assert!(!candidate(&mem, JOB82, 0x28)?);
        Ok(())
    }

    #[test]
    fn job82_uses_default_first_technique() {
        let first = blocks(JOB82, [1280, 720], [512, 256], 9).next().unwrap();
        assert_eq!(first.selector, 0);
        assert_eq!(first.variation, 8);
    }

    #[test]
    fn phase_and_job_gates() -> Result<()> {
        let mut mem = FakeMemory::default();
        for flags in [0, 0x0f, 0x17] {
            for job in [JOB65, JOB66] {
                assert!(!candidate(&mem, job, flags)?);
            }
        }
        assert!(candidate(&mem, JOB66, 0x18)?);
        assert!(!candidate(&mem, JOB65, 0x18)?);
        mem.write(mem.g(0x0BF6_DF10), &0x1ffu16.to_le_bytes())?;
        assert!(candidate(&mem, JOB65, 0x18)?);
        mem.put_u8(mem.g(0x0BF6_DF00), 1)?;
        assert!(!candidate(&mem, JOB65, 0x18)?);
        for bit in [1, 2, 4] {
            assert!(candidate(&mem, JOB65, 0x18 | bit)?);
        }
        Ok(())
    }

    #[test]
    fn depth_pushes_use_output_mip_extent_and_first_source_only() {
        let encode = |values: &[f32]| {
            let mut words = vec![0; 4];
            words.extend(values.iter().map(|n| n.recip().to_bits()));
            words
        };
        let at = |first| push([1280, 720], [512, 256], first);
        assert_eq!(at(0), encode(&[512., 256., 1280., 720.]));
        assert_eq!(at(4), encode(&[32., 16.]));
        assert_eq!(at(8), encode(&[2., 1.]));
        let high = |first| push([2560, 1440], [1024, 512], first);
        assert_eq!(high(0), encode(&[1024., 512., 2560., 1440.]));
        assert_eq!(high(4), encode(&[64., 32.]));
        assert_eq!(high(8), encode(&[4., 2.]));
    }

    #[test]
    fn pyramid_dimensions_must_fit_the_images_and_view_arrays() {
        assert!(check_levels([512, 256], 9).is_ok());
        assert!(check_levels([1024, 512], 10).is_ok());
        assert!(check_levels([8, 1], 4).is_ok());
        assert!(check_levels([8, 0], 4).is_err());
        assert!(check_levels([8, 4], 3).is_err());
        assert!(check_levels([1023, 512], 11).is_err());
        assert!(check_levels([65536, 1], 17).is_err());
    }

    #[test]
    fn pyramid_1440p_dispatches_two_tail_levels() -> Result<()> {
        let chain: Vec<_> = blocks(JOB65, [2560, 1440], [1024, 512], 10).collect();
        assert_eq!(chain.len(), 3);
        let cases = [
            (None, 0, 4, 1, 8, [128, 64, 1], 329, 0xa847_952d_eb64_c052),
            (Some(3), 4, 4, 0, 3, [8, 4, 1], 311, 0x2c93_7074_9db1_98c5),
            (Some(7), 8, 2, 0, 1, [1, 1, 1], 309, 0xbff0_1cc3_196c_514f),
        ];
        for (block, (input_mip, first, outputs, selector, variation, groups, ordinal, hash)) in
            chain.iter().zip(cases)
        {
            assert_eq!(
                block,
                &Block {
                    input_mip,
                    first,
                    outputs,
                    selector,
                    variation,
                    groups
                }
            );
            let id = StageId { family: 5, ordinal };
            check_stage(block, id, hash)?;
            assert!(check_stage(block, id, hash ^ 1).is_err());
            assert!(
                check_stage(
                    block,
                    StageId {
                        ordinal: ordinal + 1,
                        ..id
                    },
                    hash
                )
                .is_err()
            );
            assert!(check_stage(block, StageId { family: 4, ..id }, hash).is_err());
        }
        Ok(())
    }

    #[test]
    fn pyramid_tail_variation_matches_output_count() -> Result<()> {
        for (n, hash) in [
            0xcd68_e115_95d5_6242,
            0xbff0_1cc3_196c_514f,
            0x85fc_8862_1faf_a9d4,
            0x2c93_7074_9db1_98c5,
        ]
        .into_iter()
        .enumerate()
        {
            let mut last = blocks(JOB65, [3840, 2160], [2048, 1024], 9 + n as u8)
                .last()
                .unwrap();
            assert_eq!(
                (last.input_mip, last.outputs, last.variation),
                (Some(7), 1 + n as u8, n)
            );
            let id = StageId {
                family: 5,
                ordinal: 308 + n as u32,
            };
            check_stage(&last, id, hash)?;
            last.outputs += 1;
            assert!(check_stage(&last, id, hash).is_err());
        }
        Ok(())
    }

    #[test]
    fn observed_geometry_and_tail() {
        for (job, selector) in [(JOB65, 1), (JOB66, 0)] {
            let result: Vec<_> = blocks(job, [1280, 720], [512, 256], 9).collect();
            assert_eq!(
                result,
                [
                    Block {
                        input_mip: None,
                        first: 0,
                        outputs: 4,
                        selector,
                        variation: 8,
                        groups: [64, 32, 1]
                    },
                    Block {
                        input_mip: Some(3),
                        first: 4,
                        outputs: 4,
                        selector: 0,
                        variation: 3,
                        groups: [4, 2, 1]
                    },
                    Block {
                        input_mip: Some(7),
                        first: 8,
                        outputs: 1,
                        selector: 0,
                        variation: 0,
                        groups: [1, 1, 1]
                    },
                ]
            );
        }
    }

    #[test]
    fn independent_axis_clamps_and_partial_tail() {
        let result: Vec<_> = blocks(JOB65, [999, 5], [129, 9], 6).collect();
        assert_eq!(result[0].variation, 10);
        assert_eq!(result[0].groups, [17, 2, 1]);
        assert_eq!(result[1].variation, 1);
        assert_eq!(result[1].outputs, 2);
        assert_eq!(result[1].groups, [1, 1, 1]);
    }
}
