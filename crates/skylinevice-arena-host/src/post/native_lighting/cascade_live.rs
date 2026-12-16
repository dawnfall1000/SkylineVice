//! Range 70, after tiled lighting. Keep processing and async ownership independent.
use super::cascade_body as body;
use super::cascade_processing::Selection;
use super::cascade_record::{
    self as shadow, BindingPacket, DeviceInputs, ImageInput, InputUse, PreparedCompute,
    PreparedProcessing, ProcessingResult, ProcessingSite, ShadowProgram, WrittenDependency,
};
use super::interface::FrameIdentity;
use super::shadow_arguments::ClassifierKernel;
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
    linked_stage_paths(db, image, PROCESSING_EFFECT, selector, 0)
}

/// `linked_paths` for any compute pass `(selector, variation)` of `effect`.
pub(crate) fn linked_stage_paths(
    db: &crate::startup_effect_readiness::EffectReadiness,
    image: usize,
    effect_name: &'static str,
    selector: u16,
    variation: usize,
) -> Result<std::collections::BTreeMap<String, (Table, u16, Option<u32>)>> {
    let effect = db
        .effect(effect_name)
        .with_context(|| format!("{effect_name} effect not mounted"))?;
    let pass = effect
        .pass(usize::from(selector), variation)
        .with_context(|| format!("{effect_name} selector {selector}/{variation} pass missing"))?;
    let PassStages::Compute(id) = pass.stages else {
        bail!("{effect_name} selector {selector}/{variation} pass is not compute")
    };
    let mut semantics = std::collections::BTreeMap::new();
    let link = slots::link_compute_stage(db, effect, effect_name, id, &mut |class, hash| {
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

pub(super) fn frame_identity(parity: u32, key: FrameGeneration) -> Result<FrameIdentity> {
    let m = ImageMemory::live()?;
    Ok(FrameIdentity {
        view: sv_frame::renderer_context::thread_context_id(),
        selected_scene_row: m.global(title::SCENE_STATE) as u64
            + u64::from(parity ^ 1) * title::SCENE_STATE_STRIDE,
        publication: u64::from(key.epoch()),
    })
}

pub(super) fn active_frame() -> Result<FrameGeneration> {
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

// ---------------------------------------------------------------------------
// 0643AC90 with owner+0x108 == 1: unified-clear initialization (CS121 raster
// / CS122 ray), contract B4 section 4.2. Every reflected descriptor is joined
// to its stock semantic by hash; inputs are resolved from the same cells the
// stock CPU binders read, and all failures are reported together.

const CLASSIFY_EFFECT: &str = "cascadeshadows_classify";
/// g_e6b6fec: aux slot parity (0643AC90 `v23`).
const AUX_SLOT_PARITY: u32 = 0x0E6B_6FEC;
/// TemporalReconstructionInputReference08 (00927560 / 0092FF96).
const FRAME_DEPTH_SOURCE: u32 = 0x0BF1_A428;
/// MainViewWaterModeByte / MainViewWaterEnableFlags (0092F80C, 0092FFE7).
const WATER_MODE: u32 = 0x0BF5_F4DC;
const WATER_ENABLE: u32 = 0x0BF5_F4DE;
/// 0092F826 `vucomiss 1.0, [BF5F4F0]`.
const WATER_THRESHOLD: u32 = 0x0BF5_F4F0;
/// 0092F8C1 water surface child, 0092FFE0 water D32 scene target.
const WATER_CHILD: u32 = 0x0BF6_9210;
const WATER_DEPTH: u32 = 0x0BF6_3DB8;
/// RetailDefaultBlackOpaque2dSlot / RetailDefaultBlackOpaqueUint2dSlot.
const DEFAULT_BLACK_2D: u32 = 0x0E76_9EF0;
const DEFAULT_BLACK_UINT_2D: u32 = 0x0E3D_1C40;
/// g_retailSceneTailBuffer (CreateRetailSceneTailBuffer 04238A8A).
const SCENE_TAIL_BUFFER: u32 = 0x0BF1_A460;
/// CascadeShadowCompositeColorCompanionView (0092F9B0 owner+0x78 arm).
const COMPOSITE_COMPANION: u32 = 0x0BE8_5BF0;
/// 0092FD94: the 0092F9B0 owner arm runs only when this qword is nonzero.
const BINDER_ARM: u32 = 0x0BED_0A60;
/// The CPU count-stride buffer at aux+0x370 (15 x 16 bytes, 02F2DB00:875).
const AUX_ROW: u64 = 0x370;
const AUX_ROW_BYTES: usize = 0xF0;

/// What feeds one semantic of the selected clear.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Role {
    /// ClassifierOwner field (owner+0x18/0x28/0x40/0x58).
    Owned(u32),
    /// 482BFEAF: the ported 0298FF80 owner+0xB8 block.
    Constants,
    /// 3BA9CBF7: aux+0x370 CPU bytes.
    AuxRow,
    /// A6D779F9 lane frame row.
    FrameRow,
    /// 07487391 camera projection P.
    Camera,
    /// 314B8C17 A286 projection row.
    Projection,
    /// 6E8725E4 A146 first rotating root.
    Root,
    /// 668CBC76 scene tail buffer (native SCENE_STORAGE owner, u32 words).
    Tail,
    /// 4CE94B63 reconstruction depth.
    Depth,
    /// 0F0A6594 water surface texture.
    Water,
    /// C3B7B49C water depth or default black.
    WaterDepth,
    /// D21DC24E BE85BF0 primary resolve view.
    Composite,
    /// Aux record storage view.
    Aux,
}

/// Where stock reads the semantic id it binds (cross-checked against the link).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Word {
    Owner(u64),
    Global(u32),
    Aux(u64),
    /// Not bound by 0643AC90/0092F9B0 through a word we can read here.
    Linked,
}

const ROLES: [(u32, Role, Word); 20] = [
    (0x482B_FEAF, Role::Constants, Word::Owner(0xA2)),
    (0xD539_CE53, Role::Owned(0x18), Word::Owner(0x6E)),
    (0xDBF6_3774, Role::Owned(0x40), Word::Owner(0x70)),
    (0xC60D_A90E, Role::Owned(0x58), Word::Owner(0x72)),
    (0x7BBD_A276, Role::Owned(0x28), Word::Owner(0x6A)),
    (0xD21D_C24E, Role::Composite, Word::Owner(0x78)),
    (0x58CD_9863, Role::Aux, Word::Owner(0x7C)),
    (0x0022_633C, Role::Aux, Word::Owner(0x68)),
    (0xB6B5_539D, Role::Aux, Word::Owner(0x7E)),
    (0x8B20_5622, Role::Aux, Word::Owner(0x80)),
    (0xF1B1_F44E, Role::Aux, Word::Owner(0x82)),
    (0xC3B7_B49C, Role::WaterDepth, Word::Owner(0x92)),
    (0x4CE9_4B63, Role::Depth, Word::Global(0x0C03_69D0)),
    (0x0F0A_6594, Role::Water, Word::Global(0x0BF6_8FE2)),
    (0x668C_BC76, Role::Tail, Word::Global(0x0C03_69DA)),
    (0x3BA9_CBF7, Role::AuxRow, Word::Aux(0x33C)),
    (0x314B_8C17, Role::Projection, Word::Linked),
    (0x6E87_25E4, Role::Root, Word::Linked),
    (0xA6D7_79F9, Role::FrameRow, Word::Linked),
    (0x0748_7391, Role::Camera, Word::Linked),
];

fn role(hash: u32) -> Option<(Role, Word)> {
    ROLES
        .iter()
        .find(|(h, ..)| *h == hash)
        .map(|(_, r, w)| (*r, *w))
}

const AUX_GATE_FALSE: &str = "aux gate false: stock keeps previous slot values";

/// 0643AC90 selection: kernel (`+1` = CS122 at 0643AFxx) and aux gate (1.b).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ClassifierSelect {
    kernel: ClassifierKernel,
    aux: u64,
    count: i32,
    record: u64,
    /// `aux+0x248 != 0 && aux+8 != 0`: only then 0643AC90 binds aux views.
    gate: bool,
    selector: u8,
}

fn select_classifier(t: &dyn TitleRead, owner: u64) -> Result<ClassifierSelect> {
    let aux = t.u64(Addr::Global(AUX_RESOURCE_ROOT))?;
    let (count, record) = if aux != 0 {
        (
            t.u32(Addr::Ptr(aux + 8))? as i32,
            t.u64(Addr::Ptr(aux + 0x248))?,
        )
    } else {
        (0, 0)
    };
    Ok(ClassifierSelect {
        kernel: if count >= 5 && record != 0 {
            ClassifierKernel::UnifiedClearRay
        } else {
            ClassifierKernel::UnifiedClearRaster
        },
        aux,
        count,
        record,
        gate: aux != 0 && record != 0 && count != 0,
        selector: t.u8(Addr::Ptr(owner + 0x86))?,
    })
}

/// 0643AC90:163-222: the aux view records bound for each aux semantic, or the
/// named reason none is (gate false: stock binds nothing and keeps old slots).
fn aux_records(t: &dyn TitleRead, s: &ClassifierSelect, empty_aux: &mut bool) -> Result<Vec<(u32, Result<u64, String>)>> {
    const HASHES: [u32; 5] = [0x58CD_9863, 0x0022_633C, 0xB6B5_539D, 0x8B20_5622, 0xF1B1_F44E];
    *empty_aux = false;
    if !s.gate {
        return Ok(HASHES
            .into_iter()
            .map(|h| (h, Err(AUX_GATE_FALSE.to_owned())))
            .collect());
    }
    let aux = s.aux;
    let g = i64::from(t.u32(Addr::Global(AUX_SLOT_PARITY))? as i32);
    let slot = |base: u64| (aux as i64).wrapping_add(base as i64 + 8 * g) as u64;
    // 0643AC90:166-172: aux+0x2a8 only for the selected ray/half-res state.
    let wide = t.u8(Addr::Ptr(aux + 0xF))? == 1
        && t.u8(Addr::Ptr(aux + 0x10))? & 1 != 0
        && (t.u8(Addr::Ptr(aux + 0x11))? != 1 || {
            let state = t.u64(Addr::Global(super::shadow_quads::AUX_STATE_ROOT))?;
            t.u32(Addr::Ptr(state + 0x184))? == 1
        });
    let first = if wide && s.count >= 5 && s.record != 0 {
        aux + 0x2A8
    } else {
        slot(0x258)
    };
    let sources = [
        (HASHES[0], first),
        (HASHES[1], aux + 0x2E0),
        (HASHES[2], aux + 0x270),
        (HASHES[3], aux + 0x290),
        (HASHES[4], slot(0x2B8)),
    ];
    sources
        .into_iter()
        .map(|(h, at)| {
            let record = t.u64(Addr::Ptr(at))?;
            if h == HASHES[2] {
                *empty_aux = record == 0;
            }
            Ok((
                h,
                if record == 0 {
                    Err(format!("aux+{:#x} record null", at.wrapping_sub(aux)))
                } else {
                    Ok(record)
                },
            ))
        })
        .collect()
}

/// The engine object whose `+0x28` record a water binder publishes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WaterPick {
    /// The default black 2D / uint 2D slot (legitimate engine default).
    Default(u32),
    /// `[BF69210]+8` water surface child or `[BF63DB8]+8` water depth target.
    Target(u32),
}

/// 0092F7E0 (arg 0, as both 0092F9B0 calls pass it) for 0F0A6594 and
/// 0092F9B0:398-416 for C3B7B49C.
fn water_picks(t: &dyn TitleRead) -> Result<[(u32, WaterPick); 2]> {
    let mode = t.u8(Addr::Global(WATER_MODE))?;
    let enable = t.u8(Addr::Global(WATER_ENABLE))?;
    // 0092F80C..0092F835: ordered `1.0 > [BF5F4F0]` (jbe skips).
    let surface_on = mode != 0 && enable & 1 != 0 && 1.0 > t.f32(Addr::Global(WATER_THRESHOLD))?;
    let surface = if !surface_on {
        WaterPick::Default(DEFAULT_BLACK_UINT_2D)
    } else if t.u64(Addr::Global(WATER_CHILD))? != 0 {
        WaterPick::Target(WATER_CHILD)
    } else {
        WaterPick::Default(DEFAULT_BLACK_2D)
    };
    // 0092FFF9: `test [BF5F4DC], [BF5F4DE]` (whole bytes).
    let depth = if mode & enable != 0 {
        WaterPick::Target(WATER_DEPTH)
    } else {
        WaterPick::Default(DEFAULT_BLACK_2D)
    };
    Ok([(0x0F0A_6594, surface), (0xC3B7_B49C, depth)])
}

/// `*(*sel + 0x28)` for a pick: (engine object, view record).
fn water_record(t: &dyn TitleRead, pick: WaterPick) -> Result<(u64, u64)> {
    let object = match pick {
        WaterPick::Default(cell) => t.u64(Addr::Global(cell))?,
        WaterPick::Target(cell) => {
            let target = t.u64(Addr::Global(cell))?;
            t.u64(Addr::Ptr(target + 8))?
        }
    };
    ensure!(object != 0, "{pick:x?} object null");
    let record = t.u64(Addr::Ptr(object + 0x28))?;
    ensure!(record != 0, "{pick:x?} object {object:#x} has no +0x28 record");
    Ok((object, record))
}

/// Element stride of the scene tail buffer: `CreateRetailSceneTailBuffer` is
/// replaced by `skylinevice_create_startup_scene_storage`, whose recipe check
/// admits only `stride == 4` (u32 words). `[0BF1A460]` holds a Rust address
/// (`&SCENE_STORAGE._buffer`), never title memory, so it is never read through.
const SCENE_STORAGE_STRIDE: u32 = 4;

/// The native scene storage fields the tail binding needs (a view of
/// `sv_frame::startup_scene_registry::PublishedSceneStorage`).
pub(super) struct SceneStorageView {
    publication: [usize; 2],
    count: u32,
    binding: vk::DescriptorBufferInfo,
    lease: sv_prim::startup_reader_chokes::Lease,
}

/// The scene tail buffer (668CBC76) is the native SCENE_STORAGE owner: bound
/// whole (`count` u32 words) when `[0BF1A460]` is its `_buffer` publication;
/// a missing owner or a foreign publication is refused by name.
pub(super) fn tail_slice(
    t: &dyn TitleRead,
    max_range: u64,
    storage: Option<SceneStorageView>,
) -> Result<crate::startup_reader_draws::BufferSlice> {
    let cell = t.u64(Addr::Global(SCENE_TAIL_BUFFER))?;
    ensure!(cell != 0, "[0BF1A460] scene tail buffer not created");
    let owner = storage.with_context(|| {
        format!("[0BF1A460] = {cell:#x} but native scene storage (SCENE_STORAGE) is not published")
    })?;
    ensure!(
        owner.publication[0] as u64 == cell,
        "[0BF1A460] = {cell:#x} is not the native scene storage publication {:#x}",
        owner.publication[0]
    );
    let size = u64::from(owner.count) * u64::from(SCENE_STORAGE_STRIDE);
    let b = owner.binding;
    ensure!(
        b.buffer != vk::Buffer::null() && b.offset == 0 && size != 0 && b.range == size,
        "scene storage binding {:?}+{:#x}/{:#x} does not cover {} words",
        b.buffer,
        b.offset,
        b.range,
        owner.count
    );
    ensure!(
        size <= max_range,
        "scene storage is {size:#x} bytes, above maxStorageBufferRange {max_range:#x}"
    );
    Ok(crate::startup_reader_draws::BufferSlice {
        buffer: b.buffer,
        offset: 0,
        range: size,
        lease: owner.lease,
    })
}

/// Lock SCENE_STORAGE and lease its buffer for this recording (the registry
/// `Arc`, as `PublishedSceneAttachment::target`): retirement drops only the
/// registry reference.
pub(super) fn live_scene_storage() -> Result<Option<SceneStorageView>> {
    let owner = sv_frame::startup_scene_registry::SCENE_STORAGE
        .lock()
        .ok()
        .context("scene storage lock poisoned")?;
    Ok(owner.as_ref().map(|o| SceneStorageView {
        publication: o.publication,
        count: o.count,
        binding: o.binding,
        lease: o._buffer.clone(),
    }))
}

/// A CPU row sized from title data must fit one storage range; checked before
/// any allocation.
fn checked_row_bytes(name: &str, bytes: u64, max_range: u64) -> Result<usize> {
    ensure!(
        bytes != 0 && bytes <= max_range,
        "CPU row {name} of {bytes:#x} bytes is outside maxStorageBufferRange {max_range:#x}"
    );
    Ok(usize::try_from(bytes)?)
}

/// Element stride of the native raw buffer view a ClassifierOwner field holds:
/// 02996430 stores CreateOrReplaceRetailRawBufferView (0135DB40) results at
/// owner+0x18/+0x28/+0x40/+0x58. Those views are native
/// (`sv_prim::startup_prim_rawview`, guest `view+0x18` stays null), so the
/// stride is the native shape's (raw 1, structured root stride, typed format
/// width), mirroring 0135E150's stride selection. `shape` is
/// `startup_prim_rawview::acquire(..).shape` in production.
fn owner_stride(
    t: &dyn TitleRead,
    owner: u64,
    field: u32,
    shape: &dyn Fn(u64) -> Result<Option<sv_prim::startup_prim_rawview::ViewShape>>,
) -> Result<u32> {
    let view = t.u64(Addr::Ptr(owner + u64::from(field)))?;
    ensure!(view != 0, "owner+{field:#x} raw view null");
    let shape = shape(view)?
        .with_context(|| format!("owner+{field:#x} raw view {view:#x} is not a native raw view"))?;
    let stride = shape.class.element_stride();
    ensure!(
        stride != 0,
        "owner+{field:#x} native raw view {view:#x} {:?} has element stride 0",
        shape.class
    );
    Ok(stride)
}

/// Byte stride of every buffer semantic the classifier binds with a
/// `buffer_stride_N` push field: the four owned buffers (their native raw
/// view shapes) and the 668CBC76 tail buffer (the scene storage word, 4).
fn buffer_strides(
    t: &dyn TitleRead,
    owner: u64,
    shape: &dyn Fn(u64) -> Result<Option<sv_prim::startup_prim_rawview::ViewShape>>,
) -> std::collections::BTreeMap<u32, Result<u32, String>> {
    let mut out = std::collections::BTreeMap::new();
    for (hash, role, _) in ROLES {
        let stride = match role {
            Role::Owned(field) => owner_stride(t, owner, field, shape),
            Role::Tail => Ok(SCENE_STORAGE_STRIDE),
            _ => continue,
        };
        out.insert(hash, stride.map_err(|e| format!("{e:#}")));
    }
    out
}

/// [`buffer_strides`] with the live native raw-view shapes (row 99, `cascade_classify_live`).
pub(super) fn buffer_strides_of(
    t: &dyn TitleRead,
    image: usize,
    owner: u64,
) -> std::collections::BTreeMap<u32, Result<u32, String>> {
    let native_shape = |view: u64| -> Result<Option<sv_prim::startup_prim_rawview::ViewShape>> {
        Ok(sv_prim::startup_prim_rawview::acquire(image, view as usize)?.map(|v| v.shape))
    };
    buffer_strides(t, owner, &native_shape)
}

/// Fill each `buffer_stride_<local>` push dword with the byte stride of the
/// buffer bound at that local descriptor. PreparedCompute binds the lowered
/// bindings unchanged (no planner remap), so the local index is `d.binding`
/// (the identity case of `startup_compute_items::stride_binding`). `bound`
/// maps binding -> joined semantic hash. Returns every failure by name.
pub(super) fn fill_strides(
    push: &mut [u32],
    layout: &sv_shader::PushLayout,
    bound: &std::collections::BTreeMap<u32, u32>,
    strides: &std::collections::BTreeMap<u32, Result<u32, String>>,
) -> Vec<String> {
    fill_strides_with_empty(push, layout, bound, strides, |_| false)
}

pub(super) fn fill_strides_with_empty(
    push: &mut [u32],
    layout: &sv_shader::PushLayout,
    bound: &std::collections::BTreeMap<u32, u32>,
    strides: &std::collections::BTreeMap<u32, Result<u32, String>>,
    empty: impl Fn(u32) -> bool,
) -> Vec<String> {
    let mut errors = Vec::new();
    for f in &layout.fields {
        if f.name == "user" {
            continue;
        }
        let result = (|| -> Result<u32> {
            let local: u32 = f
                .name
                .strip_prefix("buffer_stride_")
                .and_then(|v| v.parse().ok())
                .context("unsupported push field")?;
            ensure!(
                f.dwords == 1 && (f.at as usize) < push.len(),
                "stride field outside the push block"
            );
            let hash = bound
                .get(&local)
                .with_context(|| format!("local descriptor {local} has no joined semantic"))?;
            // The console packs a zero descriptor for an empty class-zero
            // buffer. Preserve its stride only for a validated null SSBO.
            if empty(local) {
                return Ok(0);
            }
            let stride = strides
                .get(hash)
                .with_context(|| format!("{hash:08x} has no buffer stride source"))?
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{hash:08x} stride: {e}"))?;
            ensure!(*stride != 0, "{hash:08x} buffer stride is 0");
            Ok(*stride)
        })();
        match result {
            Ok(stride) => push[f.at as usize] = stride,
            Err(e) => errors.push(format!("{f:?}: {e:#}")),
        }
    }
    errors
}

/// One resolution route of a view record: `Ok(None)` = not owned there.
type Route<'a, T> = (&'static str, Box<dyn FnOnce() -> Result<Option<T>> + 'a>);

/// First route that owns the record; a route's error only means "not
/// resolved there" (its message is kept). All messages when every route fails.
fn first_route<T>(routes: Vec<Route<'_, T>>) -> Result<T> {
    let mut why = Vec::new();
    for (name, route) in routes {
        match route() {
            Ok(Some(v)) => return Ok(v),
            Ok(None) => why.push(format!("{name}: no native owner")),
            Err(e) => why.push(format!("{name}: {e:#}")),
        }
    }
    bail!("no route resolved {why:?}")
}

/// Native image of one view record: the record registry
/// (`resolve_binding`, which errs for a lazily resolved record), then for
/// the water depth the keyed wrapper's sampled view, then for storage the
/// row-252 placement of the wrapper (`backing = [record+8]`).
fn view_input(
    t: &dyn TitleRead,
    image: usize,
    record: u64,
    storage: bool,
    water_wrapper: Option<u64>,
    device: &ash::Device,
    publication: NonZeroU64,
) -> Result<(ImageInput, &'static str)> {
    let mut routes: Vec<Route<'_, (ImageInput, &'static str)>> = vec![(
        "registry",
        Box::new(move || -> Result<Option<(ImageInput, &'static str)>> {
            let Some(binding) = crate::startup_reader_chokes::resolve_binding(image, record as usize)?
            else {
                return Ok(None);
            };
            let backing = t.u64(Addr::Ptr(record + 8)).unwrap_or(record);
            let owner = match &binding {
                NativeBinding::Image { owner, .. } => *owner,
                NativeBinding::Buffer { owner, .. } => *owner,
            };
            Ok(Some((
                native_input(&binding, if backing != 0 { backing } else { record }, publication)?,
                owner,
            )))
        }),
    )];
    if let Some(wrapper) = water_wrapper {
        routes.push((
            "keyed water depth",
            Box::new(move || water_depth_sampled(t, image, wrapper, record, publication).map(Some)),
        ));
    }
    if storage {
        routes.push((
            "row252",
            Box::new(move || -> Result<Option<(ImageInput, &'static str)>> {
                let backing = t.u64(Addr::Ptr(record + 8))?;
                super::cascade_storage::acquire(image, record as usize, backing as usize, device)
                    .map(|input| Some((input, "row252")))
            }),
        ));
    }
    first_route(routes).with_context(|| format!("record {record:#x} storage={storage}"))
}

/// C3B7B49C with water on: the D32 scene target `[0BF63DB8]` as the native
/// water owner resolves it (`root = [wrapper+8]`, water_raster.rs), bound
/// through the keyed target's SAMPLED view of the same image (the
/// attachment view is DEPTH_ATTACHMENT-only and must not be sampled).
fn water_depth_sampled(
    t: &dyn TitleRead,
    image: usize,
    wrapper: u64,
    record: u64,
    publication: NonZeroU64,
) -> Result<(ImageInput, &'static str)> {
    ensure!(wrapper != 0, "[0BF63DB8] water depth wrapper null");
    let root = t.u64(Addr::Ptr(wrapper + 8))?;
    let (attachment, info) =
        keyed::water_scene_depth_attachment(image, root as usize, wrapper as usize)?.with_context(
            || format!("no keyed D32 scene depth wrapper={wrapper:#x} root={root:#x}"),
        )?;
    let sampled = keyed::sampled_wrapper(image, root as usize, wrapper as usize, record as usize)?
        .with_context(|| {
            format!(
                "keyed scene depth wrapper={wrapper:#x} root={root:#x} key={:#x}: record {record:#x} is not its inline sampled record (root+0x60={:#x})",
                info.key,
                root + 0x60
            )
        })?;
    match (&attachment, &sampled) {
        (
            NativeBinding::Image { image: a, .. },
            NativeBinding::Image {
                image: s,
                usage,
                ..
            },
        ) => ensure!(
            a == s && usage.contains(vk::ImageUsageFlags::SAMPLED),
            "keyed scene depth sampled view {s:?} is not the attachment image {a:?}"
        ),
        _ => bail!("keyed scene depth resolved to a buffer"),
    }
    Ok((native_input(&sampled, root, publication)?, "keyedtarget-sampled"))
}

fn native_input(b: &NativeBinding, backing: u64, publication: NonZeroU64) -> Result<ImageInput> {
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
    } = b
    else {
        bail!("native binding is a buffer: {b:?}")
    };
    let input = ImageInput {
        engine_backing: backing,
        publication,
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

/// One resolved input of the clear.
enum Source {
    Image(ImageInput),
    Ring(sv_prim::bind_tables::ring::RingSlice),
    Root(crate::startup_reader_draws::BufferSlice),
    Refused(String),
}

/// Reflected descriptors of CS121/CS122 joined by hash to their sources.
/// `outputs` receives every written storage image. All failures together.
fn init_packet(
    kernel: ClassifierKernel,
    lowered: &sv_shader::Lowered,
    links: &std::collections::BTreeMap<String, (Table, u16, Option<u32>)>,
    words: &std::collections::BTreeMap<u32, Result<u16, String>>,
    sources: &std::collections::BTreeMap<u32, Source>,
    strides: &std::collections::BTreeMap<u32, Result<u32, String>>,
    owner: &shadow::ClassifierOwner,
    outputs: &mut Vec<shadow::InitializationOutput>,
) -> Result<BindingPacket> {
    let write_only = shadow::write_only_storage_paths(lowered);
    // Local descriptor (binding) -> joined semantic, for buffer_stride_N.
    let mut bound = std::collections::BTreeMap::new();
    let mut bindings = Vec::new();
    let mut uses = Vec::new();
    let mut errors = Vec::new();
    let mut joined = Vec::new();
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
        let link = links.get(&key).copied();
        let result = (|| -> Result<()> {
            let (_, slot, hash) = link.context("unlinked descriptor")?;
            let hash = hash.context("descriptor semantic has no engine id")?;
            let (role, _) = role(hash).with_context(|| format!("unexpected semantic {hash:08x}"))?;
            bound.insert(d.binding, hash);
            if let Some(word) = words.get(&hash) {
                let word = word.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
                ensure!(
                    *word != 0,
                    "{hash:08x} stock word is zero: stock keeps the previous slot value"
                );
                ensure!(
                    word >> 2 == slot,
                    "{hash:08x} stock word {word:#x} is not linked slot {slot}"
                );
            }
            joined.push(format!("{key}={hash:08x}:{role:?}"));
            if let Role::Owned(field) = role {
                let buffer = owner.field(field)?;
                bindings.push(buffer.binding(d.source.clone(), d.binding, &d.kind)?);
                uses.push(buffer.input(d.source.clone(), d.writable, None));
                return Ok(());
            }
            match sources.get(&hash).with_context(|| format!("{hash:08x} {role:?} not resolved"))? {
                Source::Refused(why) => bail!("{hash:08x} {role:?}: {why}"),
                Source::Ring(slice) => {
                    ensure!(
                        d.kind == DescKind::StorageBuffer && !d.writable,
                        "{hash:08x} CPU row bound as {:?} writable={}",
                        d.kind,
                        d.writable
                    );
                    bindings.push(Binding {
                        resource: Resource::Buffer(
                            vk::DescriptorBufferInfo::default()
                                .buffer(slice.buffer)
                                .offset(slice.offset)
                                .range(slice.range),
                        ),
                        lease: slice.lease.clone(),
                        binding: d.binding,
                        source: d.source.clone(),
                    });
                    uses.push(InputUse::Ring {
                        path: d.source.clone(),
                        slice: slice.clone(),
                    });
                }
                Source::Root(buffer) => {
                    ensure!(
                        d.kind == DescKind::StorageBuffer && !d.writable,
                        "{hash:08x} root bound as {:?} writable={}",
                        d.kind,
                        d.writable
                    );
                    bindings.push(Binding {
                        resource: Resource::Buffer(
                            vk::DescriptorBufferInfo::default()
                                .buffer(buffer.buffer)
                                .offset(buffer.offset)
                                .range(buffer.range),
                        ),
                        lease: buffer.lease.clone(),
                        binding: d.binding,
                        source: d.source.clone(),
                    });
                    uses.push(InputUse::SceneBuffer {
                        path: d.source.clone(),
                        buffer: buffer.clone(),
                        hash,
                    });
                }
                Source::Image(input) => {
                    let (resource, storage) = image_resource(input, &d.kind)?;
                    ensure!(
                        storage || !d.writable,
                        "{hash:08x} sampled image reflected writable"
                    );
                    ensure!(
                        storage == matches!(role, Role::Aux | Role::Composite),
                        "{hash:08x} {role:?} reflected as {:?}",
                        d.kind
                    );
                    let usage = if storage && d.writable && write_only.contains(&d.source) {
                        InputUse::Image {
                            path: d.source.clone(),
                            image: input.clone(),
                            dependency: None,
                            storage: true,
                            write: true,
                        }
                    } else {
                        InputUse::SceneImage {
                            path: d.source.clone(),
                            image: input.clone(),
                            hash,
                            storage,
                            write: d.writable,
                        }
                    };
                    if storage && d.writable {
                        outputs.push(shadow::InitializationOutput {
                            hash,
                            path: d.source.clone(),
                            image: input.clone(),
                        });
                    }
                    bindings.push(Binding {
                        resource,
                        lease: input.lease.clone(),
                        binding: d.binding,
                        source: d.source.clone(),
                    });
                    uses.push(usage);
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            errors.push(format!("{key} {link:?}: {e:#}"));
        }
    }
    let mut push = vec![0; lowered.push.dwords as usize];
    errors.extend(fill_strides(&mut push, &lowered.push, &bound, strides));
    let ordinal = kernel.stage();
    super::log_once(&format!("cascade-classifier-cs{ordinal}-joins"), || {
        format!(
            "MV-08 CS{ordinal} joins {joined:?} write-only={:?}",
            write_only.iter().map(|p| p.key()).collect::<Vec<_>>()
        )
    });
    ensure!(errors.is_empty(), "CS{ordinal} bindings {errors:?}");
    Ok(BindingPacket {
        bindings,
        push,
        uses,
    })
}

/// Stock semantic words (`Word`) of every joined role, read once.
fn semantic_words(
    t: &dyn TitleRead,
    owner: u64,
    aux: u64,
) -> std::collections::BTreeMap<u32, Result<u16, String>> {
    let word = |addr| -> Result<u16> {
        let mut b = [0; 2];
        t.bytes(addr, &mut b)?;
        Ok(u16::from_le_bytes(b))
    };
    ROLES
        .iter()
        .filter_map(|(hash, _, w)| {
            let addr = match *w {
                Word::Owner(off) => Addr::Ptr(owner + off),
                Word::Global(va) => Addr::Global(va),
                Word::Aux(off) if aux != 0 => Addr::Ptr(aux + off),
                Word::Aux(_) => return Some((*hash, Err("aux root null".to_owned()))),
                Word::Linked => return None,
            };
            Some((*hash, word(addr).map_err(|e| format!("{e:#}"))))
        })
        .collect()
}

/// The class-3 pointer at 0092F9B0 remains live after clear. CS123
/// snapshots the same 15 rows again after the classifier CPU steps.
pub(super) fn aux_constants(t: &dyn TitleRead, aux: u64, max_range: u64) -> Result<Vec<u8>> {
    ensure!(aux != 0, "aux root null");
    let mut b = vec![0; checked_row_bytes("aux+0x370", AUX_ROW_BYTES as u64, max_range)?];
    let row = aux.checked_add(AUX_ROW).context("classifier aux row overflow")?;
    row.checked_add(AUX_ROW_BYTES as u64).context("classifier aux end overflow")?;
    t.bytes(Addr::Ptr(row), &mut b)?;
    Ok(b)
}

/// The CPU rows of the clear in one ring pass: 482BFEAF, 3BA9CBF7, 668CBC76,
/// 07487391, 314B8C17. A6D779F9 comes from the shared frame row.
#[allow(clippy::too_many_arguments)]
fn cpu_sources(
    ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    image: usize,
    key: FrameGeneration,
    owner: u64,
    s: &ClassifierSelect,
    tls: u64,
    max_range: u64,
    sources: &mut std::collections::BTreeMap<u32, Source>,
    resolved: &mut Vec<String>,
) -> Result<()> {
    use crate::native_geometry::depth_lists;
    use crate::native_mainview::camera as view;
    let m = ImageMemory::live()?;
    let mut rows: Vec<(u32, Result<Vec<u8>>)> = Vec::new();
    // 482BFEAF: owner+0xB8 after the ported 0298FF80 stores.
    rows.push((
        0x482B_FEAF,
        super::shadow_quads::read_classifier_constants(t, owner, tls).map(|i| {
            let block = super::shadow_quads::classifier_constants(&i);
            resolved.push(format!(
                "482BFEAF flags={:#x} tiles={:?} quads={} ray={}",
                i.flags(),
                i.extent.map(|v| v.wrapping_add(15) >> 4),
                i.quad_count,
                i.ray
            ));
            block.to_vec()
        }),
    ));
    // 3BA9CBF7: aux+0x370 as the CPU last wrote it (decision 1).
    rows.push((
        0x3BA9_CBF7,
        (|| -> Result<Vec<u8>> {
            let b = aux_constants(t, s.aux, max_range)?;
            let head: [u8; 16] = b[..16].try_into().expect("fixed head");
            sv_core::startup_guard_log::observe_once("cascade-aux-row-370", s.aux, || {
                format!("MV-08 CS121/122 3BA9CBF7 aux+0x370={:#x} first16={head:02x?}", s.aux + AUX_ROW)
            });
            Ok(b)
        })(),
    ));
    // 668CBC76 is a native grid root, bound in `classifier` (no CPU row).
    // 07487391: camera P of the active game camera (TLS -0x20).
    rows.push((
        0x0748_7391,
        (|| -> Result<Vec<u8>> {
            let active = m.u64_at(tls as usize - 0x20)? as usize;
            ensure!(active != 0, "missing active camera");
            let mut bytes = [0; view::SNAPSHOT_BYTES];
            m.read(active, &mut bytes)?;
            let camera = view::CameraSnapshot::from_bytes(&bytes)?;
            Ok(view::transform_and_projection(&camera).1.to_vec())
        })(),
    ));
    rows.push((
        0x314B_8C17,
        depth_lists::projection_row(&m, tls as usize).map(|r| r.to_vec()),
    ));
    let (_, ring) = crate::native_mainview::job::services(ctx).context("MV-08 classifier ring")?;
    ring.enter_frame(key);
    for (hash, bytes) in rows {
        let source = match bytes {
            Ok(b) => match checked_row_bytes(&format!("{hash:08x}"), b.len() as u64, max_range) {
                Ok(_) => Source::Ring(ring.ring.write(&b, b.len() as u64)?),
                Err(e) => Source::Refused(format!("{e:#}")),
            },
            Err(e) => Source::Refused(format!("{e:#}")),
        };
        sources.insert(hash, source);
    }
    ring.flush()?;
    Ok(())
}

/// 0643AC90 with owner+0x108 == 1, recorded natively (brief B6).
fn classifier(
    ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    image: usize,
    base: u32,
    parity: u32,
    owner: u64,
    frame_row: &mut Option<Result<sv_prim::bind_tables::ring::RingSlice, String>>,
    empty_word: &mut Option<u16>,
) -> Result<u32> {
    let s = select_classifier(t, owner)?;
    let key = active_frame()?;
    let frame = frame_identity(parity, key)?;
    let env = services::job_env()?;
    let tls = env.tls as u64;
    let publication = NonZeroU64::new(frame.publication).context("zero frame publication")?;
    let device = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("cascade renderer")?
        .device
        .clone();
    let max_range = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("cascade renderer")?;
        u64::from(
            unsafe { pool.owner.instance.get_physical_device_properties(pool.physical) }
                .limits
                .max_storage_buffer_range,
        )
    };
    let mut sources = std::collections::BTreeMap::new();
    let mut resolved = Vec::new();
    // Read-only scene images (3.1, 3.2), in the stock binder order.
    let depth = (|| -> Result<(u64, u64)> {
        let reference = t.u64(Addr::Global(FRAME_DEPTH_SOURCE))?;
        ensure!(reference != 0, "[0BF1A428] null: stock binds a null descriptor");
        let object = t.u64(Addr::Ptr(reference + 8))?;
        ensure!(object != 0, "[0BF1A428]+8 null: stock binds a null descriptor");
        Ok((object, t.u64(Addr::Ptr(object + 0x28))?))
    })();
    // (hash, (object, record), storage, keyed water depth wrapper)
    let mut images: Vec<(u32, Result<(u64, u64), String>, bool, Option<u64>)> =
        vec![(0x4CE9_4B63, depth.map_err(|e| format!("{e:#}")), false, None)];
    for (hash, pick) in water_picks(t)? {
        let r = water_record(t, pick).map_err(|e| format!("{pick:x?}: {e:#}"));
        resolved.push(format!("{hash:08x} pick={pick:x?}"));
        let wrapper = (pick == WaterPick::Target(WATER_DEPTH))
            .then(|| t.u64(Addr::Global(WATER_DEPTH)).ok())
            .flatten();
        images.push((hash, r, false, wrapper));
    }
    // 3.3: BE85BF0 storage companion.
    let companion = t.u64(Addr::Global(COMPOSITE_COMPANION));
    images.push((
        0xD21D_C24E,
        match companion {
            Ok(0) => Err("[0BE85BF0] null".to_owned()),
            Ok(r) => Ok((r, r)),
            Err(e) => Err(format!("{e:#}")),
        },
        true,
        None,
    ));
    // 3.6: aux views after the gate and the 1.d selection.
    let mut empty_aux = false;
    for (hash, record) in aux_records(t, &s, &mut empty_aux)? {
        images.push((hash, record.map(|r| (r, r)), true, None));
    }
    for (hash, record, storage, water) in images {
        let source = match record {
            Err(why) => Source::Refused(why),
            Ok((object, record)) => match view_input(t, image, record, storage, water, &device, publication) {
                Ok((input, owner_name)) => {
                    resolved.push(format!(
                        "{hash:08x} object={object:#x} record={record:#x} {owner_name} {:?} {:?} mips={}+{}",
                        input.format, input.backing_extent, input.range.base_mip_level, input.range.level_count
                    ));
                    Source::Image(input)
                }
                Err(e) => Source::Refused(format!("object={object:#x} record={record:#x}: {e:#}")),
            },
        };
        sources.insert(hash, source);
    }
    // 3.5 A146 root.
    sources.insert(
        0x6E87_25E4,
        match crate::native_geometry::depth_lists::acquire_first_root(&ImageMemory::live()?) {
            Ok(b) => Source::Root(b),
            Err(e) => Source::Refused(format!("A146 {e:#}")),
        },
    );
    // 3.4, 3.5 tail, 3.7, 3.8 CPU rows; A6D779F9 shared with processing.
    cpu_sources(ctx, t, image, key, owner, &s, tls, max_range, &mut sources, &mut resolved)?;
    sources.insert(
        0x668C_BC76,
        match live_scene_storage().and_then(|owner| tail_slice(t, max_range, owner)) {
            Ok(b) => {
                super::log_once("cascade-tail-buffer", || {
                    format!("MV-08 668CBC76 native scene storage {:?} range={:#x}", b.buffer, b.range)
                });
                Source::Root(b)
            }
            Err(e) => Source::Refused(format!("{e:#}")),
        },
    );
    let e = body::Env {
        t,
        image,
        base,
        key,
        frame,
    };
    sources.insert(
        0xA6D7_79F9,
        match body::frame_row(ctx, &e, frame_row)? {
            Ok(slice) => Source::Ring(slice),
            Err(why) => Source::Refused(why),
        },
    );
    let words = semantic_words(t, owner, s.aux);
    let native_shape = |view: u64| -> Result<Option<sv_prim::startup_prim_rawview::ViewShape>> {
        Ok(sv_prim::startup_prim_rawview::acquire(image, view as usize)?.map(|v| v.shape))
    };
    let strides = buffer_strides(t, owner, &native_shape);
    resolved.push(format!("strides {strides:x?}"));
    let arm = t.u64(Addr::Global(BINDER_ARM)).unwrap_or(0);
    let missing: Vec<String> = sources
        .iter()
        .filter_map(|(h, src)| match src {
            Source::Refused(why) => Some(format!("{h:08x}: {why}")),
            _ => None,
        })
        .collect();
    super::log_once("cascade-classifier-inputs", || {
        format!(
            "MV-08 0643AC90 {:?} selector={} gate={} aux={:#x} count={} record={:#x} [BED0A60]={arm:#x} resolved={resolved:?} refused={missing:?}",
            s.kernel, s.selector, s.gate, s.aux, s.count, s.record
        )
    });
    // Join and admit: refusals of semantics the stage does not reflect are
    // reported in the log only; reflected ones refuse the dispatch.
    let extent = [
        t.u32(Addr::Global(0x0D6F_ABB0))?,
        t.u32(Addr::Global(0x0D6F_ABB4))?,
    ];
    let db = crate::startup_post_services::effect_readiness(CLASSIFY_EFFECT)?;
    let variation = usize::from(s.kernel == ClassifierKernel::UnifiedClearRay);
    let links = linked_stage_paths(&db, image, CLASSIFY_EFFECT, u16::from(s.selector), variation)?;
    let mut outputs = Vec::new();
    let (prepared, family) = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("cascade renderer")?;
        let memory = unsafe {
            pool.owner
                .instance
                .get_physical_device_memory_properties(pool.physical)
        };
        let content = shadow::next_output_publication(publication)?.value();
        // SAFETY: the renderer pool's device and memory properties; the
        // recording retains the owner through completion.
        let classifier =
            unsafe { shadow::ClassifierOwner::allocate(&pool.device, &memory, extent, content, pool.family) }?;
        let groups = shadow::classifier_groups(classifier.layout, s.kernel);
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
            ShadowProgram::Classifier(s.kernel),
            u16::from(s.selector),
            groups,
            &Default::default(),
            |lowered| init_packet(s.kernel, lowered, &links, &words, &sources, &strides, &classifier, &mut outputs),
        )
        .with_context(|| format!("CS{} selector={} groups={groups:?}", s.kernel.stage(), s.selector))?;
        (
            shadow::PreparedInitialization::prepare(frame, classifier, pass, outputs)?,
            pool.family,
        )
    };
    let mut prepared = Some(prepared);
    let mut result = None;
    services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(key), "MV-08 recording changed before the classifier clear");
        let init = prepared.take().context("classifier clear recorded twice")?;
        // SAFETY: frame-owned range 70 primary outside rendering on the
        // renderer family; every external input is resolved above.
        result = Some(unsafe { init.record(rec, image, family) }?);
        Ok(())
    })?;
    let initialized = result.context("classifier clear not recorded")?;
    super::log_once("cascade-classifier-recorded", || {
        format!(
            "MV-08 CS{} recorded extent={extent:?} written={:?} key={key:?}",
            s.kernel.stage(),
            initialized
                .written()
                .iter()
                .map(|w| (format!("{:08x}", w.hash), w.path.key(), w.image.format, w.image.publication))
                .collect::<Vec<_>>()
        )
    });
    publish(key, frame, |slot| slot.initialized = Some(initialized))?;
    // 0643AE27..48 publishes even a null +270 when the semantic is enabled.
    // Keep the exact clear-time word with this job, never infer null from a failed lookup.
    if empty_aux {
        *empty_word = words.get(&0xB6B5_539D).and_then(|w| w.as_ref().ok()).copied().filter(|w| *w != 0);
    }
    Ok(1)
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

/// Read this frame's CS121/CS122 clear receipt (row 99 needs its owner and primary first).
pub(super) fn with_initialized<R>(
    key: FrameGeneration,
    frame: FrameIdentity,
    f: impl FnOnce(&shadow::ArgumentsInitialized) -> Result<R>,
) -> Result<R> {
    let slot = FRAME
        .lock()
        .map_err(|_| anyhow::anyhow!("cascade frame slot poisoned"))?;
    let init = slot
        .as_ref()
        .filter(|s| s.key == key && s.frame == frame)
        .and_then(|s| s.initialized.as_ref())
        .context("no CS121/CS122 clear recorded this frame")?;
    f(init)
}

/// Hand this frame's clear receipt to `PreparedClassification::record`, which consumes it.
pub(super) fn take_initialized(
    key: FrameGeneration,
    frame: FrameIdentity,
) -> Result<shadow::ArgumentsInitialized> {
    let mut slot = FRAME
        .lock()
        .map_err(|_| anyhow::anyhow!("cascade frame slot poisoned"))?;
    slot.as_mut()
        .filter(|s| s.key == key && s.frame == frame)
        .and_then(|s| s.initialized.take())
        .context("no CS121/CS122 clear recorded this frame")
}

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
    let mut empty_word = None;
    for step in steps(selection) {
        let result = match step {
            Step::MinMax => minmax(t, image, base, parity),
            Step::Classifier => classifier(ctx, t, image, base, parity, owner, &mut frame_row, &mut empty_word),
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
    // Rows 88 (036A51C6), 89 (036A51D5) and 99 (036A7BC9) follow 0644AFF0 on the stock
    // branch `[0BE846A8] != 0 && owner+0x108 == 1` (036A5190..036A51A3, 036A7BA2): their CPU
    // state is captured here. The MainView job runs row 99 after the material dispatches.
    match super::classifier_lights::selected_owner(t) {
        Ok(Some(selected)) if selected == owner => {
            match super::cascade_classify_live::capture(ctx, t, image, parity, base, owner, empty_word) {
                Ok(()) => {}
                Err(e) => failures.push(format!("rows 88/89: {e:#}")),
            }
        }
        Ok(_) => {}
        Err(e) => failures.push(format!("rows 88/89/99 owner selection: {e:#}")),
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

    use super::super::title::fake::FakeTitle;

    const OWNER: u64 = 0x10000;
    const AUX: u64 = 0x20000;

    fn aux_title(count: u32, record: u64) -> FakeTitle {
        let mut t = FakeTitle::default();
        t.put_u8(Addr::Ptr(OWNER + 0x86), 3);
        t.put_u64(Addr::Global(AUX_RESOURCE_ROOT), AUX);
        t.put_u32(Addr::Ptr(AUX + 8), count);
        t.put_u64(Addr::Ptr(AUX + 0x248), record);
        t
    }

    #[test]
    fn cs121_or_cs122_by_aux_count_and_record() -> Result<()> {
        let mut t = FakeTitle::default();
        t.put_u8(Addr::Ptr(OWNER + 0x86), 3);
        let s = select_classifier(&t, OWNER)?;
        assert_eq!(s.kernel, ClassifierKernel::UnifiedClearRaster);
        assert!(!s.gate);
        assert_eq!(s.selector, 3);
        let s = select_classifier(&aux_title(5, 0x9000), OWNER)?;
        assert_eq!(s.kernel, ClassifierKernel::UnifiedClearRay);
        assert!(s.gate);
        // count < 5 keeps CS121 but the aux views are still bound (gate is != 0).
        let s = select_classifier(&aux_title(4, 0x9000), OWNER)?;
        assert_eq!(s.kernel, ClassifierKernel::UnifiedClearRaster);
        assert!(s.gate);
        for (count, record) in [(5, 0), (0, 0x9000)] {
            let s = select_classifier(&aux_title(count, record), OWNER)?;
            assert_eq!(s.kernel, ClassifierKernel::UnifiedClearRaster);
            assert!(!s.gate, "count={count} record={record:#x}");
        }
        Ok(())
    }

    #[test]
    fn aux_gate_false_refuses_every_aux_view_by_name() -> Result<()> {
        let t = aux_title(0, 0x9000);
        let s = select_classifier(&t, OWNER)?;
        let mut empty = true;
        let records = aux_records(&t, &s, &mut empty)?;
        assert!(!empty);
        let hashes: Vec<u32> = records.iter().map(|(h, _)| *h).collect();
        assert_eq!(
            hashes,
            [0x58CD_9863, 0x0022_633C, 0xB6B5_539D, 0x8B20_5622, 0xF1B1_F44E]
        );
        for (h, r) in &records {
            assert_eq!(r.as_ref().unwrap_err(), AUX_GATE_FALSE, "{h:08x}");
            assert_eq!(role(*h).map(|r| r.0), Some(Role::Aux));
        }
        Ok(())
    }

    #[test]
    fn aux_views_follow_the_0643ac90_slot_selection() -> Result<()> {
        let mut t = aux_title(5, 0x9000);
        t.put_u32(Addr::Global(AUX_SLOT_PARITY), 1);
        for (off, record) in [
            (0x260, 0xA260),
            (0x2A8, 0xA2A8),
            (0x2E0, 0xA2E0),
            (0x270, 0xA270),
            (0x290, 0),
            (0x2C0, 0xA2C0),
        ] {
            t.put_u64(Addr::Ptr(AUX + off), record);
        }
        let narrow = |t: &FakeTitle| -> Result<Vec<(u32, Result<u64, String>)>> {
            aux_records(t, &select_classifier(t, OWNER)?, &mut false)
        };
        for (flag, half) in [(0, 1), (1, 0)] {
            t.put_u8(Addr::Ptr(AUX + 0xF), flag);
            t.put_u8(Addr::Ptr(AUX + 0x10), half);
            t.put_u8(Addr::Ptr(AUX + 0x11), 0);
            let r = narrow(&t)?;
            assert_eq!(r[0], (0x58CD_9863, Ok(0xA260)), "flag={flag} half={half}");
        }
        t.put_u8(Addr::Ptr(AUX + 0xF), 1);
        t.put_u8(Addr::Ptr(AUX + 0x10), 1);
        let r = narrow(&t)?;
        assert_eq!(r[0], (0x58CD_9863, Ok(0xA2A8)));
        assert_eq!(r[1], (0x0022_633C, Ok(0xA2E0)));
        assert_eq!(r[2], (0xB6B5_539D, Ok(0xA270)));
        assert_eq!(r[3], (0x8B20_5622, Err("aux+0x290 record null".to_owned())));
        assert_eq!(r[4], (0xF1B1_F44E, Ok(0xA2C0)));
        let mut empty = true;
        let s = select_classifier(&t, OWNER)?;
        aux_records(&t, &s, &mut empty)?;
        assert!(!empty);
        t.put_u64(Addr::Ptr(AUX + 0x270), 0);
        aux_records(&t, &s, &mut empty)?;
        assert!(empty);
        // +0x11 == 1 needs the aux state +0x184 == 1.
        let state = 0x30000;
        t.put_u8(Addr::Ptr(AUX + 0x11), 1);
        t.put_u64(Addr::Global(super::super::shadow_quads::AUX_STATE_ROOT), state);
        t.put_u32(Addr::Ptr(state + 0x184), 2);
        assert_eq!(narrow(&t)?[0].1, Ok(0xA260));
        t.put_u32(Addr::Ptr(state + 0x184), 1);
        assert_eq!(narrow(&t)?[0].1, Ok(0xA2A8));
        // CS121 (count < 5) never takes +0x2a8.
        t.put_u32(Addr::Ptr(AUX + 8), 4);
        assert_eq!(narrow(&t)?[0].1, Ok(0xA260));
        Ok(())
    }

    #[test]
    fn water_inputs_use_the_stock_cells_and_defaults() -> Result<()> {
        let mut t = FakeTitle::default();
        let picks = water_picks(&t)?;
        assert_eq!(picks[0], (0x0F0A_6594, WaterPick::Default(DEFAULT_BLACK_UINT_2D)));
        assert_eq!(picks[1], (0xC3B7_B49C, WaterPick::Default(DEFAULT_BLACK_2D)));
        // Default slot: [cell] object, record at +0x28.
        t.put_u64(Addr::Global(DEFAULT_BLACK_2D), 0x40000);
        t.put_u64(Addr::Ptr(0x40000 + 0x28), 0x41000);
        assert_eq!(water_record(&t, picks[1].1)?, (0x40000, 0x41000));
        t.put_u8(Addr::Global(WATER_MODE), 1);
        t.put_u8(Addr::Global(WATER_ENABLE), 1);
        t.put_f32(Addr::Global(WATER_THRESHOLD), 0.5);
        let picks = water_picks(&t)?;
        assert_eq!(picks[0].1, WaterPick::Default(DEFAULT_BLACK_2D));
        assert_eq!(picks[1].1, WaterPick::Target(WATER_DEPTH));
        t.put_u64(Addr::Global(WATER_CHILD), 0x50000);
        t.put_u64(Addr::Ptr(0x50000 + 8), 0x51000);
        t.put_u64(Addr::Ptr(0x51000 + 0x28), 0x52000);
        let picks = water_picks(&t)?;
        assert_eq!(picks[0].1, WaterPick::Target(WATER_CHILD));
        assert_eq!(water_record(&t, picks[0].1)?, (0x51000, 0x52000));
        // 1.0 > threshold is ordered: equal or NaN keeps the uint default.
        for threshold in [1.0, f32::NAN] {
            t.put_f32(Addr::Global(WATER_THRESHOLD), threshold);
            assert_eq!(
                water_picks(&t)?[0].1,
                WaterPick::Default(DEFAULT_BLACK_UINT_2D)
            );
        }
        // Depth tests whole bytes: mode 2 & enable 1 == 0.
        t.put_f32(Addr::Global(WATER_THRESHOLD), 0.0);
        t.put_u8(Addr::Global(WATER_MODE), 2);
        let picks = water_picks(&t)?;
        assert_eq!(picks[0].1, WaterPick::Target(WATER_CHILD));
        assert_eq!(picks[1].1, WaterPick::Default(DEFAULT_BLACK_2D));
        // A null target object is a named refusal, not a default.
        t.put_u64(Addr::Ptr(0x50000 + 8), 0);
        assert!(water_record(&t, WaterPick::Target(WATER_CHILD)).is_err());
        Ok(())
    }

    #[test]
    fn tail_buffer_binds_the_native_scene_storage_with_stride_4() -> Result<()> {
        use ash::vk::Handle;
        let mut t = FakeTitle::default();
        let cell = 0x7ff9_7b1b_47e8u64;
        let storage = |publication: usize, count: u32| SceneStorageView {
            publication: [publication, publication + 0x40],
            count,
            binding: vk::DescriptorBufferInfo::default()
                .buffer(vk::Buffer::from_raw(7))
                .range(u64::from(count) * 4),
            lease: Arc::new(()),
        };
        // Not created yet.
        assert!(tail_slice(&t, 1 << 27, Some(storage(cell as usize, 28_800))).is_err());
        t.put_u64(Addr::Global(SCENE_TAIL_BUFFER), cell);
        // The cell is a Rust address: nothing is read through it.
        let slice = tail_slice(&t, 1 << 27, Some(storage(cell as usize, 28_800)))?;
        assert_eq!((slice.buffer.as_raw(), slice.offset, slice.range), (7, 0, 115_200));
        assert_eq!(buffer_strides(&t, OWNER, &|_| Ok(None))[&0x668C_BC76], Ok(4));
        // Foreign publication, missing owner and oversized range: named refusals.
        let e = tail_slice(&t, 1 << 27, Some(storage(0x1234, 28_800))).err().unwrap();
        assert!(format!("{e:#}").contains("not the native scene storage publication"), "{e:#}");
        let e = tail_slice(&t, 1 << 27, None).err().unwrap();
        assert!(format!("{e:#}").contains("SCENE_STORAGE"), "{e:#}");
        let e = tail_slice(&t, 1 << 10, Some(storage(cell as usize, 28_800))).err().unwrap();
        assert!(format!("{e:#}").contains("maxStorageBufferRange"), "{e:#}");
        // A binding that does not cover the word count is refused.
        let mut short = storage(cell as usize, 28_800);
        short.binding.range = 4;
        assert!(tail_slice(&t, 1 << 27, Some(short)).is_err());
        Ok(())
    }

    #[test]
    fn oversized_cpu_row_is_refused_before_allocation() {
        assert_eq!(checked_row_bytes("x", 0xF0, 1 << 27).unwrap(), 0xF0);
        let e = checked_row_bytes("668cbc76", 2_753_655_090_602, 1 << 27).unwrap_err();
        assert!(format!("{e:#}").contains("668cbc76"), "{e:#}");
        assert!(checked_row_bytes("x", 0, 1 << 27).is_err());
    }

    #[test]
    fn registry_error_falls_through_to_later_routes() -> Result<()> {
        let calls = std::cell::Cell::new(0);
        let routes: Vec<Route<'_, &'static str>> = vec![
            (
                "registry",
                Box::new(|| -> Result<Option<&'static str>> {
                    bail!("view record has null +18 and no native owner")
                }),
            ),
            (
                "row252",
                Box::new(|| -> Result<Option<&'static str>> {
                    calls.set(calls.get() + 1);
                    Ok(Some("row252"))
                }),
            ),
        ];
        assert_eq!(first_route(routes)?, "row252");
        assert_eq!(calls.get(), 1);
        // Ok(None) also falls through; every message is kept when all fail.
        let routes: Vec<Route<'_, ()>> = vec![
            ("registry", Box::new(|| -> Result<Option<()>> { bail!("deferred record") })),
            ("keyed water depth", Box::new(|| -> Result<Option<()>> { Ok(None) })),
            ("row252", Box::new(|| -> Result<Option<()>> { bail!("no placement") })),
        ];
        let e = format!("{:#}", first_route(routes).unwrap_err());
        for part in [
            "registry: deferred record",
            "keyed water depth: no native owner",
            "row252: no placement",
        ] {
            assert!(e.contains(part), "{e}");
        }
        // The first owning route wins; later routes do not run.
        let routes: Vec<Route<'_, u8>> = vec![
            ("registry", Box::new(|| -> Result<Option<u8>> { Ok(Some(1)) })),
            ("row252", Box::new(|| -> Result<Option<u8>> { panic!("ran after a resolved route") })),
        ];
        assert_eq!(first_route(routes)?, 1);
        Ok(())
    }

    #[test]
    fn owned_strides_come_from_the_native_raw_view_shape() -> Result<()> {
        use sv_prim::startup_prim_rawview::{ViewClass, ViewShape};
        let mut t = FakeTitle::default();
        let views = [(0x18u64, 0x70000u64), (0x28, 0x71000), (0x40, 0x72000), (0x58, 0x73000)];
        for (field, view) in views {
            t.put_u64(Addr::Ptr(OWNER + field), view);
        }
        let shape = |class| ViewShape { offset: 0, range: 0x100, records: 0x40, class };
        let native = |view: u64| -> Result<Option<ViewShape>> {
            Ok(match view {
                0x70000 => Some(shape(ViewClass::Raw)),
                0x71000 => Some(shape(ViewClass::Typed {
                    engine_format: 0x22,
                    format: vk::Format::R32_UINT,
                    stride: 4,
                })),
                0x72000 => Some(shape(ViewClass::Structured { stride: 8 })),
                0x73000 => Some(shape(ViewClass::Structured { stride: 100 })),
                _ => None,
            })
        };
        let s = buffer_strides(&t, OWNER, &native);
        assert_eq!(s[&0xD539_CE53], Ok(1));
        assert_eq!(s[&0x7BBD_A276], Ok(4));
        assert_eq!(s[&0xDBF6_3774], Ok(8));
        assert_eq!(s[&0xC60D_A90E], Ok(100));
        // Not native, or a zero element stride: named refusals.
        let e = owner_stride(&t, OWNER, 0x40, &|_| Ok(None)).unwrap_err();
        assert!(format!("{e:#}").contains("owner+0x40 raw view 0x72000 is not a native raw view"), "{e:#}");
        let zero = |_: u64| Ok(Some(shape(ViewClass::Structured { stride: 0 })));
        let e = owner_stride(&t, OWNER, 0x58, &zero).unwrap_err();
        assert!(format!("{e:#}").contains("element stride 0"), "{e:#}");
        t.put_u64(Addr::Ptr(OWNER + 0x28), 0);
        assert!(owner_stride(&t, OWNER, 0x28, &native).is_err());
        Ok(())
    }

    #[test]
    fn stride_push_values_follow_each_local_descriptor() {
        use sv_shader::{PushField, PushLayout};
        let field = |name: &str, at| PushField {
            name: name.into(),
            at,
            dwords: 1,
        };
        // CS121: locals 2, 3 (owned), 14 (tail), 15 (owned texel).
        let layout = PushLayout {
            dwords: 6,
            fields: vec![
                PushField {
                    name: "user".into(),
                    at: 0,
                    dwords: 2,
                },
                field("buffer_stride_2", 2),
                field("buffer_stride_3", 3),
                field("buffer_stride_14", 4),
                field("buffer_stride_15", 5),
            ],
        };
        let bound = [
            (2, 0xDBF6_3774),
            (3, 0xC60D_A90E),
            (14, 0x668C_BC76),
            (15, 0x7BBD_A276),
        ]
        .into_iter()
        .collect();
        let mut strides: std::collections::BTreeMap<u32, Result<u32, String>> = [
            (0xDBF6_3774, Ok(8)),
            (0xC60D_A90E, Ok(100)),
            (0x668C_BC76, Ok(4)),
            (0x7BBD_A276, Ok(4)),
        ]
        .into_iter()
        .collect();
        let mut push = vec![0; 6];
        assert!(fill_strides(&mut push, &layout, &bound, &strides).is_empty());
        assert_eq!(push, [0, 0, 8, 100, 4, 4]);
        // Zero, failed and unknown strides are reported by name; others still fill.
        strides.insert(0xC60D_A90E, Ok(0));
        strides.insert(0x668C_BC76, Err("tail V# null".into()));
        let mut layout = layout;
        layout.fields.push(field("buffer_stride_9", 1));
        let mut push = vec![0; 6];
        let errors = fill_strides(&mut push, &layout, &bound, &strides);
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(errors[0].contains("c60da90e buffer stride is 0"), "{errors:?}");
        assert!(errors[1].contains("tail V# null"), "{errors:?}");
        assert!(errors[2].contains("local descriptor 9"), "{errors:?}");
        assert_eq!(push, [0, 0, 8, 0, 0, 4]);
    }

    #[test]
    fn every_contract_semantic_joins_one_role_per_stage() {
        // B4 section 2, (stage, reflected path, hash).
        let cs121 = [
            ("USER[2][0x80]", 0x482B_FEAF),
            ("USER[0]+0x630", 0xD539_CE53),
            ("USER[2]+0x10", 0xDBF6_3774),
            ("USER[2]+0x20", 0xC60D_A90E),
            ("USER[0]+0x660", 0xD21D_C24E),
            ("USER[0]+0x340", 0x4CE9_4B63),
            ("USER[0][0x6c8]", 0x3BA9_CBF7),
            ("USER[2]+0x30", 0x58CD_9863),
            ("USER[2]+0x0", 0x314B_8C17),
            ("USER[0]+0xa0", 0x6E87_25E4),
            ("USER[0]+0x440", 0xC3B7_B49C),
            ("USER[0]+0x420", 0x0F0A_6594),
            ("USER[2][0x70]", 0xA6D7_79F9),
            ("USER[2][0x78]", 0x0748_7391),
            ("USER[0]+0x110", 0x668C_BC76),
            ("USER[0]+0x620", 0x7BBD_A276),
            ("USER[2]+0x50", 0x0022_633C),
        ];
        let cs122 = [
            ("USER[2]+0x70", 0x58CD_9863),
            ("USER[2]+0x90", 0xF1B1_F44E),
            ("USER[2]+0x50", 0xB6B5_539D),
            ("USER[2]+0x30", 0x8B20_5622),
            ("USER[2]+0xb0", 0x0022_633C),
        ];
        for (path, hash) in cs121.iter().chain(&cs122) {
            assert!(role(*hash).is_some(), "{path} {hash:08x}");
        }
        // The same offsets carry different semantics per stage: by hash.
        let at = |set: &[(&str, u32)], p: &str| set.iter().find(|(q, _)| *q == p).map(|x| x.1);
        assert_ne!(at(&cs121, "USER[2]+0x50"), at(&cs122, "USER[2]+0x50"));
        assert_ne!(at(&cs121, "USER[2]+0x30"), at(&cs122, "USER[2]+0x30"));
        for (i, (a, ..)) in ROLES.iter().enumerate() {
            assert!(ROLES[i + 1..].iter().all(|(b, ..)| a != b), "{a:08x}");
        }
        let owned: Vec<_> = ROLES
            .iter()
            .filter_map(|(h, r, _)| matches!(r, Role::Owned(_)).then_some(*h))
            .collect();
        assert_eq!(owned, [0xD539_CE53, 0xDBF6_3774, 0xC60D_A90E, 0x7BBD_A276]);
    }

    #[test]
    fn semantic_words_read_owner_global_and_aux_cells() {
        let mut t = FakeTitle::default();
        let mut put = |addr, w: u16| t.put(addr, &w.to_le_bytes());
        put(Addr::Ptr(OWNER + 0xA2), 0x14);
        for (_, _, w) in ROLES {
            if let Word::Owner(off) = w {
                if off != 0xA2 {
                    put(Addr::Ptr(OWNER + off), 0x20);
                }
            }
        }
        put(Addr::Global(0x0C03_69D0), 0x30);
        let words = semantic_words(&t, OWNER, 0);
        assert_eq!(words[&0x482B_FEAF], Ok(0x14));
        assert_eq!(words[&0x4CE9_4B63], Ok(0x30));
        assert_eq!(words[&0x668C_BC76], Ok(0));
        assert!(words[&0x3BA9_CBF7].is_err());
        assert!(!words.contains_key(&0x0748_7391));
    }
}
