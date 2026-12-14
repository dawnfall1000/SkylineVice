//! Range 70, after tiled lighting. Keep processing and async ownership independent.
use super::cascade_body as body;
use super::cascade_processing::Selection;
use super::cascade_record::{
    self as shadow, BindingPacket, DeviceInputs, ImageInput, InputUse, PreparedCompute,
    PreparedProcessing, ProcessingResult, ProcessingSite, ShadowProgram, WrittenDependency,
};
use super::interface::FrameIdentity;
use super::title::{self, Addr, TitleRead, scene_flags_va};
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_mainview::services,
    startup_deferred_tiled_vk::{Binding, Resource},
    startup_effect_readiness::PassStages,
    startup_native_pass_slots as slots, startup_prim_keyedtarget as keyed,
    startup_reader_chokes::NativeBinding,
    startup_reader_draws::Table,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::num::NonZeroU64;
use std::sync::{Arc, Mutex};
use sv_frame::FrameGeneration;
use sv_frame::frame_graph::JobCtx;
use sv_shader::{DescKind, ImageDim, ResourcePath};

/// DispatchCascadeShadowMinMax (CS131, 0644C660).
const MINMAX_VA: u64 = 0x0644_C660;
/// CascadeShadowComputeMinMaxSelector.
const MINMAX_SELECTOR: u32 = 0x0BE8_5B80;
/// The four storage semantics and their scene-row wrappers (0644C660).
const OUTPUT_SEMANTICS: [u32; 4] = [0x0BE8_5B8A, 0x0BE8_5B8C, 0x0BE8_5B8E, 0x0BE8_5B86];
/// Selects the B86 source row (+61D0 when nonzero, else +6220).
const B86_SOURCE: u32 = 0x0BE8_777C;
const PROCESSING_EFFECT: &str = "cascadeshadows_processing";
/// CascadeShadowAuxResourceRecordRoot: +8 count, +0x248 record (0643AC90).
const AUX_RESOURCE_ROOT: u32 = 0x0C16_7830;

fn groups(width: u32, mode: u32) -> [u32; 3] {
    [
        width >> 5,
        ((4 - u32::from(mode == 3)) * ((width >> 2) & !1)) >> 3,
        1,
    ]
}

/// Stock call order in 0644AFF0: min/max, then the early classifier
/// (owner+0x122 == 1, 0644B2F8..), the per-cascade processing loop, the
/// post-loop mip dispatch (CS136, gated on its own), and the tail classifier
/// (owner+0x122 == 0, or processing off).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Step {
    MinMax,
    Classifier,
    Processing,
    Mips,
}

fn steps(s: Selection) -> Vec<Step> {
    let mut out = Vec::new();
    if s.processing {
        out.push(Step::MinMax);
        if s.early {
            out.push(Step::Classifier);
        }
        out.push(Step::Processing);
        out.push(Step::Mips);
    }
    if s.late {
        out.push(Step::Classifier);
    }
    out
}

fn child(t: &dyn TitleRead, wrapper: u64) -> Result<u64> {
    ensure!(wrapper != 0, "missing cascade wrapper");
    let backing = t.u64(Addr::Ptr(
        wrapper.checked_add(8).context("cascade wrapper")?,
    ))?;
    ensure!(backing != 0, "cascade wrapper {wrapper:#x} has no backing");
    Ok(backing)
}

struct Depth {
    binding: NativeBinding,
    wrapper: u64,
    backing: u64,
    groups: [u32; 3],
}

fn depth(t: &dyn TitleRead, image: usize, base: u32) -> Result<Depth> {
    let wrapper = t.u64(Addr::Global(base + 0x61b8))?;
    let backing = child(t, wrapper)?;
    let record = t.u64(Addr::Ptr(
        backing.checked_add(0x28).context("depth record")?,
    ))?;
    let (binding, info) =
        keyed::sampled_depth_root(image, backing as usize, wrapper as usize, record as usize)?
            .with_context(|| {
                format!(
                    "cascade sampled wrapper={wrapper:#x} backing={backing:#x} record={record:#x}"
                )
            })?;
    let mip = (t.u8(Addr::Ptr(wrapper + 0x12))? >> 1) & 15;
    let size = t.u32(Addr::Ptr(backing + 0x38))?;
    let (width, height) = (size & 0xffff, size >> 16);
    ensure!(
        info.key == 0x0082_0036
            && mip == 0
            && info.extent.width == width
            && info.extent.height == height >> mip,
        "cascade depth key={:#x} width={width} height={height} mip={mip} extent={:?}",
        info.key,
        info.extent
    );
    Ok(Depth {
        binding,
        wrapper,
        backing,
        groups: groups(width, t.u32(Addr::Global(base + 0x6140))?),
    })
}

/// The cascade depth as a sampled CS131 input carrying the caster's receipt.
fn depth_input(d: &Depth, receipt: &WrittenDependency) -> Result<ImageInput> {
    let NativeBinding::Image {
        image,
        view,
        format,
        extent,
        usage,
        range,
        dimensions,
        lease,
        ..
    } = &d.binding
    else {
        bail!("cascade depth is not an image")
    };
    let input = ImageInput {
        engine_backing: d.backing,
        publication: receipt.publication(),
        image: *image,
        view: *view,
        format: *format,
        usage: *usage,
        range: *range,
        total_mips: dimensions.0,
        total_layers: dimensions.1,
        backing_extent: [extent.width, extent.height],
        lease: lease.clone(),
    };
    input.validate()?;
    Ok(input)
}

pub(super) fn image_resource(input: &ImageInput, kind: &DescKind) -> Result<(Resource, bool)> {
    let (storage, comp) = match *kind {
        DescKind::SampledImage {
            dim: ImageDim::D2,
            arrayed: false,
            ms: false,
            comp,
        } => (false, comp),
        DescKind::StorageImage {
            dim: ImageDim::D2,
            arrayed: false,
            comp,
        } => (true, comp),
        _ => bail!("unsupported cascade processing image {kind:?}"),
    };
    Ok((
        Resource::Image {
            info: vk::DescriptorImageInfo::default()
                .image_view(input.view)
                .image_layout(if storage {
                    vk::ImageLayout::GENERAL
                } else {
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                }),
            format: input.format,
            comp,
            dim: ImageDim::D2,
            arrayed: false,
            multisampled: false,
            storage,
            mip_count: input.range.level_count,
        },
        storage,
    ))
}

struct Output {
    semantic: u32,
    id: u16,
    input: ImageInput,
}

fn outputs(
    t: &dyn TitleRead,
    image: usize,
    base: u32,
    device: &ash::Device,
    resolved: &mut Vec<String>,
    missing: &mut Vec<String>,
) -> Result<Vec<Output>> {
    let last = t
        .u8(Addr::Global(B86_SOURCE))
        .map(|alt| if alt != 0 { 0x61d0 } else { 0x6220 });
    let mut out = Vec::new();
    for (semantic, offset) in
        OUTPUT_SEMANTICS
            .into_iter()
            .zip([Ok(0x6278), Ok(0x6280), Ok(0x6288), last])
    {
        let acquire = || -> Result<(u16, ImageInput)> {
            let offset = offset?;
            let wrapper = t.u64(Addr::Global(base + offset))?;
            let backing = child(t, wrapper)?;
            let mut slot = [0; 2];
            t.bytes(Addr::Global(semantic), &mut slot)?;
            let id = u16::from_le_bytes(slot);
            let output =
                super::cascade_storage::acquire(image, wrapper as usize, backing as usize, device)
                    .with_context(|| format!("row+{offset:x} id={id:#x}"))?;
            ensure!(id != 0, "inactive storage semantic");
            Ok((id, output))
        };
        match acquire() {
            Ok((id, o)) => {
                resolved.push(format!(
                    "{semantic:x} id={id:x} backing={:x} {:?} {:?} mip={}",
                    o.engine_backing, o.format, o.backing_extent, o.range.base_mip_level
                ));
                out.push(Output {
                    semantic,
                    id,
                    input: o,
                });
            }
            Err(e) => missing.push(format!("{semantic:x} {e:#}")),
        }
    }
    Ok(out)
}

/// Reflected descriptor path of the selected processing technique -> its
/// stock table slot and semantic hash (0644C660/0644AFF0 bind wrappers at
/// rdi+0x39c0 / rdi+0x40 by semantic id >> 2).
pub(super) fn linked_paths(
    db: &crate::startup_effect_readiness::EffectReadiness,
    image: usize,
    selector: u16,
) -> Result<std::collections::BTreeMap<String, (Table, u16, Option<u32>)>> {
    let effect = db
        .effect(PROCESSING_EFFECT)
        .context("cascade processing effect not mounted")?;
    let pass = effect
        .pass(usize::from(selector), 0)
        .with_context(|| format!("processing selector {selector} pass missing"))?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("processing selector {selector} pass is not compute")
    };
    let mut semantics = std::collections::BTreeMap::new();
    let link = slots::link_compute_stage(db, effect, PROCESSING_EFFECT, id, &mut |class, hash| {
        let id = slots::engine_semantic_id(image, class, hash);
        if id != 0 {
            semantics.insert((class, id >> 2), hash);
        }
        id
    })?;
    let mut paths = std::collections::BTreeMap::new();
    for k in link.keys() {
        let user = link.user[usize::from(k.stage)];
        let at = u32::from(k.dword) * 8;
        let path = if k.table == Table::F {
            ResourcePath {
                user_sgpr: user.into(),
                chain: vec![(at, false)],
                byte: 0,
                dynamic: false,
            }
        } else {
            ResourcePath::user(user.into(), at)
        };
        let hash = semantics
            .get(&(slots::semantic_class(k.table), k.slot))
            .copied();
        ensure!(
            paths.insert(path.key(), (k.table, k.slot, hash)).is_none(),
            "duplicate processing descriptor {path:?}"
        );
    }
    Ok(paths)
}

/// One BindingPacket from the lowered CS131 reflection: the single sampled
/// image is the cascade depth, each storage image is joined to its semantic
/// output through the stock slot link. Every unresolved slot is reported.
fn packet(
    lowered: &sv_shader::Lowered,
    links: &std::collections::BTreeMap<String, (Table, u16, Option<u32>)>,
    depth: &ImageInput,
    receipt: &Arc<WrittenDependency>,
    outputs: &[Output],
) -> Result<BindingPacket> {
    let mut bindings = Vec::new();
    let mut uses = Vec::new();
    let mut errors = Vec::new();
    let mut sampled = 0;
    for d in &lowered.descriptors {
        if matches!(
            d.kind,
            DescKind::Sampler {
                static_words: Some(_)
            }
        ) {
            continue;
        }
        let key = d.source.key();
        let link = links.get(&key);
        let result = (|| -> Result<(ImageInput, Option<Arc<WrittenDependency>>)> {
            match d.kind {
                DescKind::SampledImage { .. } => {
                    ensure!(!d.writable, "sampled depth cannot be written");
                    sampled += 1;
                    Ok((depth.clone(), Some(receipt.clone())))
                }
                DescKind::StorageImage { .. } => {
                    let (table, slot, _) = link.context("unlinked storage descriptor")?;
                    ensure!(
                        matches!(table, Table::C | Table::D),
                        "storage descriptor in table {table:?}"
                    );
                    let o = outputs
                        .iter()
                        .find(|o| u16::from(o.id >> 2) == *slot)
                        .with_context(|| {
                            let ids: Vec<_> = outputs.iter().map(|o| (o.semantic, o.id)).collect();
                            format!("no semantic output for slot {slot} among {ids:x?}")
                        })?;
                    // Producer admission is decided by PreparedCompute from the
                    // lowered SPIR-V: write-only needs none, read-write refuses.
                    Ok((o.input.clone(), None))
                }
                _ => bail!("unexpected CS131 descriptor {:?}", d.kind),
            }
        })();
        match result {
            Ok((input, dependency)) => {
                let (resource, storage) = match image_resource(&input, &d.kind) {
                    Ok(r) => r,
                    Err(e) => {
                        errors.push(format!("{key}: {e:#}"));
                        continue;
                    }
                };
                bindings.push(Binding {
                    resource,
                    lease: input.lease.clone(),
                    binding: d.binding,
                    source: d.source.clone(),
                });
                uses.push(InputUse::Image {
                    path: d.source.clone(),
                    image: input,
                    dependency,
                    storage,
                    write: d.writable,
                });
            }
            Err(e) => errors.push(format!("{key} {link:?}: {e:#}")),
        }
    }
    if sampled != 1 {
        errors.push(format!(
            "CS131 expects one sampled depth, reflected {sampled}"
        ));
    }
    let push = vec![0; lowered.push.dwords as usize];
    for f in &lowered.push.fields {
        if f.name != "user" {
            errors.push(format!("unsupported CS131 push field {f:?}"));
        }
    }
    ensure!(errors.is_empty(), "CS131 bindings {errors:?}");
    Ok(BindingPacket {
        bindings,
        push,
        uses,
    })
}

fn frame_identity(parity: u32, key: FrameGeneration) -> Result<FrameIdentity> {
    let m = ImageMemory::live()?;
    Ok(FrameIdentity {
        view: sv_frame::renderer_context::thread_context_id(),
        selected_scene_row: m.global(title::SCENE_STATE) as u64
            + u64::from(parity ^ 1) * title::SCENE_STATE_STRIDE,
        publication: u64::from(key.epoch()),
    })
}

fn active_frame() -> Result<FrameGeneration> {
    let mut key = None;
    services::with_job_recording(&mut |rec| {
        key = rec.key;
        Ok(())
    })?;
    key.context("MV-08 cascade frame owner")
}

/// CS131 through PreparedProcessing: the caster's depth receipt orders the
/// depth attachment writes before the sampled read on the same segment.
fn minmax(t: &dyn TitleRead, image: usize, base: u32, parity: u32) -> Result<u32> {
    let key = active_frame()?;
    let frame = frame_identity(parity, key)?;
    let source = depth(t, image, base);
    let device = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("cascade renderer")?
        .device
        .clone();
    let mut resolved = Vec::new();
    let mut missing = Vec::new();
    let outputs = outputs(t, image, base, &device, &mut resolved, &mut missing)?;
    let selector = t.u8(Addr::Global(MINMAX_SELECTOR))?;
    let mut receipt = None;
    match &source {
        Ok(d) => match &d.binding {
            NativeBinding::Image {
                image: handle,
                extent,
                ..
            } => {
                resolved.push(format!("depth {extent:?} groups={:?}", d.groups));
                match super::caster::atlas_receipt(
                    image,
                    key,
                    d.wrapper as usize,
                    d.backing as usize,
                    *handle,
                ) {
                    Ok(r) => receipt = Some(r),
                    Err(e) => missing.push(format!("depth receipt {e:#}")),
                }
            }
            other => missing.push(format!("depth binding {other:?}")),
        },
        Err(e) => missing.push(format!("depth {e:#}")),
    }
    super::log_once("cascade-minmax-inputs", || {
        format!("MV-08 minmax selector={selector} resolved={resolved:?} missing={missing:?}")
    });
    ensure!(missing.is_empty(), "cascade minmax inputs {missing:?}");
    let (d, receipt) = (source?, receipt.context("depth receipt")?);
    let depth = depth_input(&d, &receipt)?;
    let db = crate::startup_post_services::effect_readiness(PROCESSING_EFFECT)?;
    let links = linked_paths(&db, image, u16::from(selector))?;
    let (pass, family) = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("cascade renderer")?;
        let inputs = DeviceInputs {
            instance: &pool.owner.instance,
            physical: pool.physical,
            device: &pool.device,
            features: &pool.core_features,
            shader_features: pool.enabled_shader_features,
        };
        let pass = PreparedCompute::prepare(
            inputs,
            &db,
            NonZeroU64::new(Arc::as_ptr(&db) as u64).context("mounted publication")?,
            ShadowProgram::Processing(131),
            u16::from(selector),
            d.groups,
            &Default::default(),
            |lowered| packet(lowered, &links, &depth, &receipt, &outputs),
        )
        .with_context(|| format!("CS131 selector={selector} links={links:?}"))?;
        (pass, pool.family)
    };
    let site = ProcessingSite {
        source_va: NonZeroU64::new(MINMAX_VA).expect("nonzero site"),
        invocation: 0,
    };
    let mut pass = Some(pass);
    let mut result = None;
    services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(key), "MV-08 recording changed before CS131");
        let pass = pass.take().context("CS131 recorded twice")?;
        let prepared = PreparedProcessing::prepare(pass, frame, site, rec, family)?;
        // SAFETY: frame-owned range 70 primary outside rendering; the
        // selected source invocation is 0644C660's single dispatch.
        result = Some(unsafe { shadow::record_processing_outputs(prepared, rec, image, family) }?);
        Ok(())
    })?;
    let result = result.context("CS131 not recorded")?;
    super::log_once("cascade-minmax-recorded", || {
        format!(
            "MV-08 CS131 recorded groups={:?} outputs={:?} key={key:?}",
            d.groups,
            result
                .outputs
                .iter()
                .map(|o| (o.path.key(), o.image.format, o.image.publication))
                .collect::<Vec<_>>()
        )
    });
    let site_result = (site, result);
    publish(key, frame, |slot| slot.processing.push(site_result))?;
    Ok(1)
}

/// 0643AC90 with owner+0x108 == 1: unified-clear initialization (CS121
/// raster / CS122 ray). Its owner buffers come from ClassifierOwner, but the
/// selected stage also binds scene and aux-record resources whose native
/// producers are not joined yet. Refuse by name; never record a partial init.
fn classifier(t: &dyn TitleRead, owner: u64) -> Result<u32> {
    let active = t.u8(Addr::Ptr(owner + 0x108))?;
    let pass_byte = t.u8(Addr::Ptr(owner + 0x86))?;
    let order = t.u8(Addr::Ptr(owner + 0x122))?;
    let aux = t.u64(Addr::Global(AUX_RESOURCE_ROOT))?;
    let (count, record) = if aux != 0 {
        (
            t.u32(Addr::Ptr(aux + 8))? as i32,
            t.u64(Addr::Ptr(aux + 0x248))?,
        )
    } else {
        (0, 0)
    };
    let ray = count >= 5 && record != 0;
    let kernel = if ray { 122 } else { 121 };
    bail!(
        "0643AC90 CS{kernel} unified-clear init (owner+0x108={active} +0x86={pass_byte} +0x122={order} aux={aux:#x} count={count} record={record:#x}) has no native producers for its non-owner bindings (scene images USER0+0x340/0x420/0x440, storage USER0+0x660 and USER2+0x30/0x50, buffers USER0+0xa0/0x110/[0x6c8], USER2+0x0/[0x70]/[0x78]/[0x80])"
    )
}

/// Images this frame's recorded processing dispatches already wrote.
fn produced(key: FrameGeneration, frame: FrameIdentity) -> Result<Vec<body::Produced>> {
    let slot = FRAME
        .lock()
        .map_err(|_| anyhow::anyhow!("cascade frame slot poisoned"))?;
    Ok(slot
        .as_ref()
        .filter(|s| s.key == key && s.frame == frame)
        .map(|s| {
            s.processing
                .iter()
                .flat_map(|(site, r)| body::produced_by(*site, r))
                .collect()
        })
        .unwrap_or_default())
}

/// Per-cascade processing body of 0644AFF0: loop (0644BB71, CS132..134) or
/// the post-loop mip dispatch (0644C3C4, CS136), each reported on its own.
fn processing(
    ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    image: usize,
    base: u32,
    parity: u32,
    owner: u64,
    mips: bool,
    frame_row: &mut Option<Result<sv_prim::bind_tables::ring::RingSlice, String>>,
) -> Result<u32> {
    let key = active_frame()?;
    let frame = frame_identity(parity, key)?;
    let e = body::Env {
        t,
        image,
        base,
        key,
        frame,
    };
    let mut produced = produced(key, frame)?;
    let mut publish = |site: ProcessingSite, result: ProcessingResult| {
        publish(key, frame, |slot| slot.processing.push((site, result)))
    };
    if mips {
        body::mips(ctx, &e, owner, frame_row, &mut produced, &mut publish)
    } else {
        body::cascades(ctx, &e, frame_row, &mut produced, &mut publish)
    }
}

/// Frame-keyed native results of this pass. One per frame; replacing it
/// drops the previous frame's Arcs (its recording retains every lease).
/// MV-09/MV-16 consume these in a later round.
#[allow(dead_code)]
pub(super) struct FrameCascade {
    pub(super) key: FrameGeneration,
    pub(super) frame: FrameIdentity,
    /// Every recorded processing dispatch of the frame in stock order
    /// (CS131, the per-cascade loop, CS136), keyed by its source site.
    pub(super) processing: Vec<(ProcessingSite, ProcessingResult)>,
    pub(super) initialized: Option<shadow::ArgumentsInitialized>,
}

static FRAME: Mutex<Option<FrameCascade>> = Mutex::new(None);

fn publish(
    key: FrameGeneration,
    frame: FrameIdentity,
    update: impl FnOnce(&mut FrameCascade),
) -> Result<()> {
    let mut slot = FRAME
        .lock()
        .map_err(|_| anyhow::anyhow!("cascade frame slot poisoned"))?;
    if slot
        .as_ref()
        .is_none_or(|s| s.key != key || s.frame != frame)
    {
        *slot = Some(FrameCascade {
            key,
            frame,
            processing: Vec::new(),
            initialized: None,
        });
    }
    update(slot.as_mut().expect("slot set above"));
    Ok(())
}

pub(super) fn record(
    ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    image: usize,
    parity: u32,
    flags: u32,
    owner: u64,
    asynchronous: u8,
) -> Result<u32> {
    let selection = super::cascade_processing::select(t, parity, flags, owner, asynchronous)?;
    let base = scene_flags_va(parity) - 0x61b0;
    super::log_once("cascade-tiles", || {
        format!(
            "MV-08 cascade tiles {selection:?} owner={owner:#x} async={asynchronous} flags={flags:#x}"
        )
    });
    // Independent operations in stock order; failures are collected and
    // reported together after every ready operation has been recorded.
    let mut recorded = 0;
    let mut failures = Vec::new();
    let mut frame_row = None;
    for step in steps(selection) {
        let result = match step {
            Step::MinMax => minmax(t, image, base, parity),
            Step::Classifier => classifier(t, owner),
            Step::Processing => {
                processing(ctx, t, image, base, parity, owner, false, &mut frame_row)
            }
            Step::Mips => processing(ctx, t, image, base, parity, owner, true, &mut frame_row),
        };
        match result {
            Ok(n) => recorded += n,
            Err(e) => failures.push(format!("{step:?}: {e:#}")),
        }
    }
    ensure!(
        failures.is_empty(),
        "MV-08 cascade recorded={recorded} refused {failures:?}"
    );
    Ok(recorded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_three_uses_three_vertical_bands() {
        assert_eq!(groups(2048, 4), [64, 256, 1]);
        assert_eq!(groups(2048, 3), [64, 192, 1]);
        assert_eq!(groups(1031, 3), [32, 96, 1]);
    }

    #[test]
    fn stock_order_places_early_classifier_after_minmax() {
        let s = |processing, early, late| Selection {
            processing,
            early,
            late,
        };
        use Step::*;
        assert_eq!(
            steps(s(true, true, false)),
            [MinMax, Classifier, Processing, Mips]
        );
        assert_eq!(
            steps(s(true, false, true)),
            [MinMax, Processing, Mips, Classifier]
        );
        assert_eq!(steps(s(true, false, false)), [MinMax, Processing, Mips]);
        assert_eq!(steps(s(false, false, true)), [Classifier]);
        assert!(steps(s(false, false, false)).is_empty());
    }

    #[test]
    fn classifier_is_refused_by_name_with_its_selected_kernel() {
        use super::super::title::fake::FakeTitle;
        let mut t = FakeTitle::default();
        let owner = 0x10000;
        let aux = 0x20000;
        t.put_u8(Addr::Ptr(owner + 0x108), 1);
        t.put_u8(Addr::Ptr(owner + 0x86), 0);
        t.put_u8(Addr::Ptr(owner + 0x122), 1);
        let e = classifier(&t, owner).unwrap_err().to_string();
        assert!(e.contains("CS121"), "{e}");
        t.put_u64(Addr::Global(AUX_RESOURCE_ROOT), aux);
        t.put_u32(Addr::Ptr(aux + 8), 5);
        t.put_u64(Addr::Ptr(aux + 0x248), 1);
        let e = classifier(&t, owner).unwrap_err().to_string();
        assert!(e.contains("CS122"), "{e}");
    }
}
