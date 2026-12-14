//! Range 82 (MV-16), the async arm of `MainViewRenderPhase_ExecuteJob` 0369E590 at
//! 036ABB35..036BAFAD (contract N sections 1-4, brief P3):
//!
//! * 036ABB35 `00227890` declares accesses only (no GPU work): its objects are the native
//!   classifier owner, BE85BF0, the packed-scene companion and two scene inputs; native owners
//!   record their own barriers, the title-object row is emitted through `decl::REVEAL`.
//! * 036ABBAD `test byte [bank+0x61B0], 1` / 036ABBFC `owner+0x108 == 1` /
//!   036BA9AB `test byte [bank+0x61B0], 4` select the arm (`select::shadow_resolve`).
//! * 036BABDB `DispatchShadowRevealTiles` 0643D350: 18 indirect dispatches CS137..CS154 reading
//!   the classifier's own 800-byte argument buffer (`ClassifierOwner::field(0x10)`) at `32*i`,
//!   per-variant scalar `i + 32*quadCount` (00AF7035), bindings joined by semantic hash.
//!
//! Inputs from other owners arrive through two seams this module owns ([`publish_classified`]
//! for the range-70 classifier, [`publish_scene13`] for the CS280 scene13 content) and one
//! integration point for P1's 560-byte block ([`SHADOW_PAYLOAD_INTEGRATION_POINT`]). Every
//! missing input is collected and reported together; no partial reveal is submitted.
use super::cascade_record::{
    self as shadow, ArgumentsProduced, BindingPacket, ClassifierOwner, DeviceInputs, ImageInput,
    InitializedImage, InputUse, PreparedCompute, PreparedReveal, QuadUpload, ShadowResult,
    WrittenDependency, reveal_adapter::RevealSamplingInput,
};
use super::interface::FrameIdentity;
use super::shadow_arguments::{ARGUMENT_STRIDE, REVEAL_SLOTS, RevealSlot};
use super::title::{self, Addr, TitleRead};
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_mainview::services,
    startup_deferred_tiled_vk::{Binding, Resource},
    startup_reader_chokes::NativeBinding,
    startup_reader_draws::Table,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::sync::{Arc, Mutex};
use sv_frame::FrameGeneration;
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::ring::RingSlice;
use sv_shader::DescKind;

/// `cascadeshadows_rendering` (owner+0x08); technique selector byte owner+0x85.
const RENDERING_EFFECT: &str = "cascadeshadows_rendering";
const RENDERING_SELECTOR: u64 = 0x85;
/// 036BABDB `call DispatchShadowRevealTiles`.
pub(super) const REVEAL_SITE: u32 = 0x036B_ABDB;
/// 036ABB35 `call 00227890` (access declarations only).
pub(super) const DECLARE_SITE: u32 = 0x036A_BB35;
/// `g_retailSceneTailTextureA4A0` (F807710A, owner word +0x98).
const A4A0_CELL: u32 = 0x0BF1_A4A0;
/// `RetailPackedSceneColorWritableCompanion` (99822A87, owner word +0x7A).
const PACKED_COMPANION_CELL: u32 = 0x0BF1_A408;
/// `CascadeShadowCompositeColorView` (BE8, sampled alias of the BF0 backing).
const COMPOSITE_COLOR_VIEW: u32 = 0x0BE8_5BE8;

/// P1 integration point: `shadow_payload.rs` (brief P1) is not on this branch. To integrate,
/// implement [`cascade_constants`] as
/// `super::shadow_payload::payloads(title, image, owner, aux)?` and return its 560-byte
/// `37F2F968` block (as of the last `064398F0` before 036BABDB).
pub const SHADOW_PAYLOAD_INTEGRATION_POINT: &str =
    "37F2F968 560-byte block: P1 `shadow_payload::payloads(title, image, owner, aux)` not \
     integrated on this branch (cascade_reveal_live.rs SHADOW_PAYLOAD_INTEGRATION_POINT)";

fn cascade_constants(t: &dyn TitleRead, image: usize, owner: u64, aux: u64) -> Result<Vec<u8>> {
    let p = super::shadow_payload::payloads(t, image, owner, aux)?;
    ensure!(p.reveal_slot != 0, "word_BE85DC4 is 0: stock does not publish 37F2F968");
    Ok(p.reveal_constants.to_vec())
}

/// Bytes of the 064398F0 record (`PublishTransientShaderConstantRecord(.., 560)`).
pub const CASCADE_CONSTANT_BYTES: usize = 0x230;

// ------------------------------------------------------------------ seams

/// The range-70 classifier of this frame (CS121/122 clear + CS123..CS130), as P2 records it
/// in `cascade_live.rs`. `primary` is the D21DC24E (BE85BF0) image the clear wrote, taken from
/// `ArgumentsInitialized::written()` before the receipt is consumed by
/// `PreparedClassification::record`; it is the shared `ImageInput` of the clear and the reveal.
pub(super) struct Classified {
    pub key: FrameGeneration,
    pub frame: FrameIdentity,
    pub owner: Arc<ClassifierOwner>,
    pub quads: Arc<QuadUpload>,
    pub produced: ArgumentsProduced,
    pub primary: InitializedImage,
}

static CLASSIFIED: Mutex<Option<Classified>> = Mutex::new(None);

/// P2 calls this once per frame after `PreparedClassification::record` (row 99). Replacing
/// an older frame drops its Arcs; the recording retains every lease it used.
#[allow(dead_code)]
pub(super) fn publish_classified(c: Classified) -> Result<()> {
    ensure!(
        c.primary.hash == 0xD21D_C24E,
        "classifier publication primary is {:08x}, not D21DC24E (BE85BF0)",
        c.primary.hash
    );
    *CLASSIFIED
        .lock()
        .map_err(|_| anyhow::anyhow!("reveal classifier slot poisoned"))? = Some(c);
    Ok(())
}

fn take_classified(key: FrameGeneration, frame: FrameIdentity) -> Result<Classified> {
    let mut slot = CLASSIFIED
        .lock()
        .map_err(|_| anyhow::anyhow!("reveal classifier slot poisoned"))?;
    match slot.take() {
        Some(c) if c.key == key && c.frame == frame => Ok(c),
        Some(c) => bail!(
            "range-70 classifier belongs to another frame ({:?}/{:?}, reveal {key:?}/{frame:?})",
            c.key,
            c.frame
        ),
        None => bail!(
            "no range-70 CS123..CS130 classification published this frame \
             (cascade_live must call cascade_reveal_live::publish_classified after row 99)"
        ),
    }
}

/// The scene13 (`C042D08`, BC56297B `common+0x218`) sampled primary with its CS280 content
/// receipt, published by the CS280 owner (`integration::Scene13Plan`) for this frame.
static SCENE13: Mutex<Option<(FrameGeneration, Arc<RevealSamplingInput>)>> = Mutex::new(None);

#[allow(dead_code)]
pub(super) fn publish_scene13(key: FrameGeneration, source: Arc<RevealSamplingInput>) -> Result<()> {
    *SCENE13
        .lock()
        .map_err(|_| anyhow::anyhow!("reveal scene13 slot poisoned"))? = Some((key, source));
    Ok(())
}

fn scene13(key: FrameGeneration, frame: FrameIdentity) -> Result<Arc<RevealSamplingInput>> {
    let slot = SCENE13
        .lock()
        .map_err(|_| anyhow::anyhow!("reveal scene13 slot poisoned"))?;
    match slot.as_ref() {
        Some((k, s)) if *k == key && s.frame() == frame => Ok(s.clone()),
        Some((k, _)) => bail!("scene13 C042D08 source belongs to frame {k:?}, reveal {key:?}"),
        None => bail!(
            "scene13 C042D08 (BC56297B) has no CS280 content receipt this frame \
             (no live Scene13Plan; cascade_reveal_live::publish_scene13 not called)"
        ),
    }
}

/// The reveal outputs (BF0/BE8 primary and the packed-scene companion) for their consumers
/// (`0092F9B0`, weathering `0633B210`, later `0C0369F4` readers).
static REVEALED: Mutex<Option<(FrameGeneration, FrameIdentity, ShadowResult)>> = Mutex::new(None);

#[allow(dead_code)]
pub(super) fn with_result<R>(
    key: FrameGeneration,
    frame: FrameIdentity,
    f: impl FnOnce(&ShadowResult) -> R,
) -> Result<R> {
    let slot = REVEALED
        .lock()
        .map_err(|_| anyhow::anyhow!("reveal result slot poisoned"))?;
    let (k, fr, result) = slot.as_ref().context("no shadow reveal recorded")?;
    ensure!(*k == key && *fr == frame, "shadow reveal result belongs to another frame");
    Ok(f(result))
}

// ------------------------------------------------------------------ pure plan

/// One of the 18 `DcbDispatchIndirectWithStateFlush(ctx, owner+0x10, 32*i)` calls.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RevealDispatch {
    pub slot: RevealSlot,
    /// CS137 + i.
    pub ordinal: u32,
    /// Byte offset into the 800-byte argument buffer (`32*i`); 12 bytes are read.
    pub offset: u64,
    /// The 00AF7035 constant `i + 32*quadCount` (0643D350:101-107).
    pub scalar: u32,
}

/// Stock order of 0643D350's loop; no per-frame gating inside (always 18).
pub fn dispatch_plan(quad_count: u32) -> Result<Vec<RevealDispatch>> {
    (0..REVEAL_SLOTS)
        .map(|i| {
            let slot = RevealSlot::new(i)?;
            Ok(RevealDispatch {
                slot,
                ordinal: 137 + i,
                offset: u64::from(i) * ARGUMENT_STRIDE,
                scalar: slot.variation_constant(quad_count)?,
            })
        })
        .collect()
}

/// What feeds one semantic the reveal stages reflect (contract N sections 3 and 7).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    /// ClassifierOwner field: list owner+0x28 (7BBDA276), counters sampled owner+0x48 (5D608F34).
    Owned(u32),
    /// D21DC24E: BE85BF0 storage, the CS121/122 clear's written image.
    Primary,
    /// 99822A87: `RetailPackedSceneColorWritableCompanion` storage.
    Companion,
    /// F807710A: A4A0 sampled, `*(*(*0BF1A4A0+8)+0x28)`.
    TailA4A0,
    /// 277A0A74: CPU planes (BE7EF20), the same `QuadUpload` CS123 classified.
    Planes,
    /// 00AF7035: per-variant 4-byte scalar.
    Scalar,
    /// 37F2F968: 560-byte 064398F0 block.
    CascadeConstants,
    /// A6D779F9: lane frame row.
    FrameRow,
    /// 07487391: camera projection P.
    Camera,
    /// 314B8C17: A286 projection row.
    Projection,
}

/// BC56297B `common+0x218` (scene13) is intercepted by `reveal_adapter`, never joined here.
pub const ROLES: [(u32, Role); 11] = [
    (0x7BBD_A276, Role::Owned(0x28)),
    (0x5D60_8F34, Role::Owned(0x48)),
    (0xD21D_C24E, Role::Primary),
    (0x9982_2A87, Role::Companion),
    (0xF807_710A, Role::TailA4A0),
    (0x277A_0A74, Role::Planes),
    (0x00AF_7035, Role::Scalar),
    (0x37F2_F968, Role::CascadeConstants),
    (0xA6D7_79F9, Role::FrameRow),
    (0x0748_7391, Role::Camera),
    (0x314B_8C17, Role::Projection),
];

pub fn role(hash: u32) -> Option<Role> {
    ROLES
        .iter()
        .find(|(h, _)| *h == hash)
        .map(|(_, r)| *r)
}

// ------------------------------------------------------------------ sources

/// One resolved input, or the named reason it is not.
#[derive(Clone)]
enum Source {
    Image {
        input: ImageInput,
        dependency: Option<Arc<WrittenDependency>>,
    },
    Ring(RingSlice),
    Refused(String),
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
    key.context("MV-16 reveal frame owner")
}

fn native_image(b: &NativeBinding, backing: u64, publication: NonZeroU64) -> Result<ImageInput> {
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

/// A view record a title cell holds, resolved through the native record registry.
fn cell_view(t: &dyn TitleRead, image: usize, cell: u32, publication: NonZeroU64) -> Result<ImageInput> {
    let record = t.u64(Addr::Global(cell))?;
    ensure!(record != 0, "[{cell:08X}] null");
    let binding = crate::startup_reader_chokes::resolve_binding(image, record as usize)?
        .with_context(|| format!("[{cell:08X}] = {record:#x} has no native owner"))?;
    let backing = t.u64(Addr::Ptr(record + 8)).unwrap_or(record);
    native_image(&binding, if backing != 0 { backing } else { record }, publication)
}

/// A4A0 (`*(*(*cell+8)+0x28)`): resolved natively, but the reveal admits a sampled image only
/// with a content receipt (`cascade_record` limits `SceneImage` admission to CS121/122), and no
/// A4A0 writer publishes one. Refused by name with the resolved facts.
fn tail_a4a0(t: &dyn TitleRead, image: usize, publication: NonZeroU64) -> Source {
    let resolved = (|| -> Result<String> {
        let wrapper = t.u64(Addr::Global(A4A0_CELL))?;
        ensure!(wrapper != 0, "[0BF1A4A0] null");
        let object = t.u64(Addr::Ptr(wrapper + 8))?;
        ensure!(object != 0, "[0BF1A4A0]+8 null");
        let record = t.u64(Addr::Ptr(object + 0x28))?;
        let binding = crate::startup_reader_chokes::resolve_binding(image, record as usize)?
            .with_context(|| format!("A4A0 record {record:#x} has no native owner"))?;
        let input = native_image(&binding, object, publication)?;
        Ok(format!(
            "record={record:#x} {:?} {:?}",
            input.format, input.backing_extent
        ))
    })();
    Source::Refused(match resolved {
        Ok(facts) => format!(
            "A4A0 {facts}: no content receipt published for the reveal (sampled read needs a \
             WrittenDependency; SceneImage admission is CS121/122-only)"
        ),
        Err(e) => format!("A4A0: {e:#}"),
    })
}

#[allow(clippy::too_many_arguments)]
fn sources(
    ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    image: usize,
    key: FrameGeneration,
    frame: FrameIdentity,
    base: u32,
    owner: u64,
    classified: Option<&Classified>,
    max_range: u64,
) -> Result<(BTreeMap<u32, Source>, Vec<RingSlice>)> {
    use crate::native_geometry::depth_lists;
    use crate::native_mainview::camera as view;
    let publication = NonZeroU64::new(frame.publication).context("zero frame publication")?;
    let env = services::job_env()?;
    let tls = env.tls as usize;
    let m = ImageMemory::live()?;
    let mut out = BTreeMap::new();
    out.insert(
        0xD21D_C24E,
        match classified {
            Some(c) => Source::Image {
                input: c.primary.image.clone(),
                dependency: Some(c.primary.written.clone()),
            },
            None => Source::Refused("BE85BF0 primary: no range-70 clear/classifier publication".into()),
        },
    );
    out.insert(
        0x9982_2A87,
        match cell_view(t, image, PACKED_COMPANION_CELL, publication) {
            // Written by the reveal; the lowered SPIR-V decides whether a producer is needed
            // (write-only / channel-preserving admission in PreparedCompute).
            Ok(input) => Source::Image { input, dependency: None },
            Err(e) => Source::Refused(format!("packed companion: {e:#}")),
        },
    );
    out.insert(0xF807_710A, tail_a4a0(t, image, publication));
    let aux = t.u64(Addr::Global(0x0C16_7830))?;
    let mut rows: Vec<(u32, Result<Vec<u8>>)> = vec![(
        0x37F2_F968,
        cascade_constants(t, image, owner, aux).and_then(|b| {
            ensure!(b.len() == CASCADE_CONSTANT_BYTES, "37F2F968 block is {} bytes", b.len());
            Ok(b)
        }),
    )];
    rows.push((
        0x0748_7391,
        (|| -> Result<Vec<u8>> {
            let active = m.u64_at(tls - 0x20)? as usize;
            ensure!(active != 0, "missing active camera");
            let mut bytes = [0; view::SNAPSHOT_BYTES];
            m.read(active, &mut bytes)?;
            let camera = view::CameraSnapshot::from_bytes(&bytes)?;
            Ok(view::transform_and_projection(&camera).1.to_vec())
        })(),
    ));
    rows.push((0x314B_8C17, depth_lists::projection_row(&m, tls).map(|r| r.to_vec())));
    let quad_count = classified.map(|c| c.quads.count()).unwrap_or(0);
    let (_, ring) = crate::native_mainview::job::services(ctx).context("MV-16 reveal ring")?;
    ring.enter_frame(key);
    for (hash, bytes) in rows {
        let source = match bytes {
            Ok(b) if !b.is_empty() && b.len() as u64 <= max_range => {
                Source::Ring(ring.ring.write(&b, b.len() as u64)?)
            }
            Ok(b) => Source::Refused(format!("{hash:08x} row of {} bytes outside the storage range", b.len())),
            Err(e) => Source::Refused(format!("{e:#}")),
        };
        out.insert(hash, source);
    }
    let scalars = shadow::reveal_scalars(&mut ring.ring, quad_count)?;
    ring.flush()?;
    let e = super::cascade_body::Env {
        t,
        image,
        base,
        key,
        frame,
    };
    let mut cache = None;
    out.insert(
        0xA6D7_79F9,
        match super::cascade_body::frame_row(ctx, &e, &mut cache)? {
            Ok(slice) => Source::Ring(slice),
            Err(why) => Source::Refused(why),
        },
    );
    Ok((out, scalars))
}

/// Every reflected semantic of the 18 selected stages that has no source, by stage. Read
/// from the stock slot links (no lowering), so a missing scene13 source does not hide them.
fn unresolved(
    links: &[BTreeMap<String, (Table, u16, Option<u32>)>],
    sources: &BTreeMap<u32, Source>,
) -> Vec<String> {
    let sampled = shadow::reveal_adapter::sampled_path().key();
    let mut out = Vec::new();
    for (i, stage) in links.iter().enumerate() {
        for (path, (table, slot, hash)) in stage {
            if *path == sampled {
                continue;
            }
            let why = match hash {
                None => Some(format!("{table:?}[{slot}] has no engine semantic id")),
                Some(h) => match role(*h) {
                    None => Some(format!("{h:08x} has no native binder")),
                    Some(Role::Owned(_) | Role::Planes | Role::Scalar) => None,
                    Some(_) => match sources.get(h) {
                        Some(Source::Refused(why)) => Some(format!("{h:08x}: {why}")),
                        Some(_) => None,
                        None => Some(format!("{h:08x} not resolved")),
                    },
                },
            };
            if let Some(why) = why {
                out.push(format!("CS{} {path}: {why}", 137 + i));
            }
        }
    }
    out
}

// ------------------------------------------------------------------ packet

#[allow(clippy::too_many_arguments)]
fn packet(
    ordinal: u32,
    lowered: &sv_shader::Lowered,
    links: &BTreeMap<String, (Table, u16, Option<u32>)>,
    sources: &BTreeMap<u32, Source>,
    scalar: &RingSlice,
    owner: &Arc<ClassifierOwner>,
    quads: &Arc<QuadUpload>,
    strides: &BTreeMap<u32, Result<u32, String>>,
) -> Result<BindingPacket> {
    let sampled = shadow::reveal_adapter::sampled_path();
    let mut bound = BTreeMap::new();
    let mut bindings = Vec::new();
    let mut uses = Vec::new();
    let mut errors = Vec::new();
    for d in &lowered.descriptors {
        if matches!(d.kind, DescKind::Sampler { static_words: Some(_) }) || d.source == sampled {
            continue;
        }
        let key = d.source.key();
        let link = links.get(&key).copied();
        let result = (|| -> Result<()> {
            let (_, _, hash) = link.context("unlinked descriptor")?;
            let hash = hash.context("descriptor semantic has no engine id")?;
            let role = role(hash).with_context(|| format!("{hash:08x} has no native binder"))?;
            bound.insert(d.binding, hash);
            match role {
                Role::Owned(field) => {
                    let buffer = owner.field(field)?;
                    bindings.push(buffer.binding(d.source.clone(), d.binding, &d.kind)?);
                    uses.push(buffer.input(d.source.clone(), d.writable, None));
                }
                Role::Planes => {
                    ensure!(!d.writable, "{hash:08x} planes reflected writable");
                    bindings.push(quads.binding(d.source.clone(), d.binding, &d.kind)?);
                    uses.push(InputUse::Planes {
                        path: d.source.clone(),
                        upload: quads.clone(),
                    });
                }
                Role::Scalar => ring_binding(d, scalar, hash, &mut bindings, &mut uses)?,
                _ => match sources.get(&hash).with_context(|| format!("{hash:08x} not resolved"))? {
                    Source::Refused(why) => bail!("{hash:08x} {role:?}: {why}"),
                    Source::Ring(slice) => ring_binding(d, slice, hash, &mut bindings, &mut uses)?,
                    Source::Image { input, dependency } => {
                        let (resource, storage) = super::cascade_live::image_resource(input, &d.kind)?;
                        ensure!(
                            storage == matches!(role, Role::Primary | Role::Companion),
                            "{hash:08x} {role:?} reflected as {:?}",
                            d.kind
                        );
                        ensure!(storage || !d.writable, "{hash:08x} sampled image reflected writable");
                        bindings.push(Binding {
                            resource,
                            lease: input.lease.clone(),
                            binding: d.binding,
                            source: d.source.clone(),
                        });
                        uses.push(InputUse::Image {
                            path: d.source.clone(),
                            image: input.clone(),
                            dependency: dependency.clone(),
                            storage,
                            write: d.writable,
                        });
                    }
                },
            }
            Ok(())
        })();
        if let Err(e) = result {
            errors.push(format!("{key} {link:?}: {e:#}"));
        }
    }
    let mut push = vec![0; lowered.push.dwords as usize];
    for f in &lowered.push.fields {
        if f.name == "user" {
            continue;
        }
        let stride = (|| -> Result<u32> {
            let local: u32 = f
                .name
                .strip_prefix("buffer_stride_")
                .and_then(|v| v.parse().ok())
                .context("unsupported push field")?;
            ensure!(f.dwords == 1 && (f.at as usize) < push.len(), "stride field outside the push block");
            let hash = bound.get(&local).with_context(|| format!("local {local} has no joined semantic"))?;
            let stride = strides
                .get(hash)
                .with_context(|| format!("{hash:08x} has no buffer stride source"))?
                .as_ref()
                .map_err(|e| anyhow::anyhow!("{hash:08x} stride: {e}"))?;
            ensure!(*stride != 0, "{hash:08x} buffer stride is 0");
            Ok(*stride)
        })();
        match stride {
            Ok(s) => push[f.at as usize] = s,
            Err(e) => errors.push(format!("{f:?}: {e:#}")),
        }
    }
    ensure!(errors.is_empty(), "CS{ordinal} bindings {errors:?}");
    Ok(BindingPacket {
        bindings,
        push,
        uses,
    })
}

fn ring_binding(
    d: &sv_shader::Descriptor,
    slice: &RingSlice,
    hash: u32,
    bindings: &mut Vec<Binding>,
    uses: &mut Vec<InputUse>,
) -> Result<()> {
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
    Ok(())
}

/// Byte strides of the owned buffers (native raw view shapes of owner+0x28 / +0x48, as
/// `cascade_live` reads them) and the 4-byte scalar row.
fn strides(t: &dyn TitleRead, image: usize, owner: u64) -> BTreeMap<u32, Result<u32, String>> {
    let mut out = BTreeMap::new();
    for (hash, role) in ROLES {
        let Role::Owned(field @ (0x28 | 0x48)) = role else { continue };
        let stride = (|| -> Result<u32> {
            let view = t.u64(Addr::Ptr(owner + u64::from(field)))?;
            ensure!(view != 0, "owner+{field:#x} raw view null");
            let shape = sv_prim::startup_prim_rawview::acquire(image, view as usize)?
                .with_context(|| format!("owner+{field:#x} raw view {view:#x} is not native"))?
                .shape;
            Ok(shape.class.element_stride())
        })();
        out.insert(hash, stride.map_err(|e| format!("{e:#}")));
    }
    out
}

// ------------------------------------------------------------------ record

/// The 00227890 accesses (036ABB35). Native owners record their own barriers; the title-object
/// row (A4A0) is declared through S1. Logged once with what was declared.
fn declare(ctx: &mut JobCtx<'_>, t: &dyn TitleRead, image: usize) {
    let declared = match super::decl::emit(ctx, t, image, &super::decl::REVEAL, super::decl::Step::RevealInputs) {
        Ok(n) => format!("{n} title-owned declarations"),
        Err(e) => format!("declarations not emitted: {e:#}"),
    };
    super::log_once("mv16-00227890", || {
        format!(
            "MV-16 00227890 ({DECLARE_SITE:08X}): owner+0x28 list (133), BE85BF0 (133), packed \
             companion (133), BE85BA8+0x10 (131), TemporalReconstructionInputReference08 (129), \
             owner+0x18 (134): native owners record their barriers; {declared}"
        )
    });
}

/// MV-16 `AsyncReveal` arm: 0643D350 natively. Returns the number of recorded dispatches.
pub(super) fn record(
    ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    image: usize,
    parity: u32,
    owner: u64,
) -> Result<u32> {
    declare(ctx, t, image);
    let key = active_frame()?;
    let frame = frame_identity(parity, key)?;
    let base = title::scene_flags_va(parity) - title::SCENE_FLAGS as u32;
    let selector = t.u8(Addr::Ptr(owner + RENDERING_SELECTOR))?;
    let max_range = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("reveal renderer")?;
        u64::from(
            unsafe { pool.owner.instance.get_physical_device_properties(pool.physical) }
                .limits
                .max_storage_buffer_range,
        )
    };
    // Collect every prerequisite before refusing (AGENTS: report missing slots together).
    let mut missing = Vec::new();
    let classified = take_classified(key, frame).map_err(|e| missing.push(format!("classifier: {e:#}"))).ok();
    let source13 = scene13(key, frame).map_err(|e| missing.push(format!("{e:#}"))).ok();
    let (sources, scalars) = sources(ctx, t, image, key, frame, base, owner, classified.as_ref(), max_range)?;
    let db = crate::startup_post_services::effect_readiness(RENDERING_EFFECT)?;
    let links = (0..REVEAL_SLOTS as usize)
        .map(|i| super::cascade_live::linked_stage_paths(&db, image, RENDERING_EFFECT, u16::from(selector), i))
        .collect::<Result<Vec<_>>>()?;
    missing.extend(unresolved(&links, &sources));
    let quad_count = classified.as_ref().map(|c| c.quads.count());
    super::log_once("mv16-reveal-inputs", || {
        format!(
            "MV-16 0643D350 selector={selector} owner={owner:#x} quads={quad_count:?} key={key:?} missing={missing:?}"
        )
    });
    ensure!(
        missing.is_empty(),
        "MV-16 DispatchShadowRevealTiles ({REVEAL_SITE:08X}) refused, not recorded: {missing:?}"
    );
    let (c, source13) = (
        classified.context("classifier checked above")?,
        source13.context("scene13 checked above")?,
    );
    let plan = dispatch_plan(c.quads.count())?;
    let strides = strides(t, image, owner);
    let publication = NonZeroU64::new(frame.publication).context("zero frame publication")?;
    let primary = c.primary.image.clone();
    let companion = match sources.get(&0x9982_2A87) {
        Some(Source::Image { input, .. }) => input.clone(),
        _ => bail!("packed companion checked above"),
    };
    let mut sampled_primary = cell_view(t, image, COMPOSITE_COLOR_VIEW, publication)
        .context("BE85BE8 sampled alias of the BF0 backing")?;
    sampled_primary.publication = primary.publication;
    let (prepared, family) = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("reveal renderer")?;
        let mounted = NonZeroU64::new(Arc::as_ptr(&db) as u64).context("mounted publication")?;
        let mut passes = Vec::with_capacity(plan.len());
        for (d, scalar) in plan.iter().zip(&scalars) {
            let inputs = DeviceInputs {
                instance: &pool.owner.instance,
                physical: pool.physical,
                device: &pool.device,
                features: &pool.core_features,
                shader_features: pool.enabled_shader_features,
            };
            let stage = &links[d.slot.index() as usize];
            passes.push(
                PreparedCompute::prepare_reveal(
                    inputs,
                    &db,
                    mounted,
                    d.slot,
                    u16::from(selector),
                    frame,
                    source13.clone(),
                    &Default::default(),
                    |lowered| packet(d.ordinal, lowered, stage, &sources, scalar, &c.owner, &c.quads, &strides),
                )
                .with_context(|| format!("CS{} selector={selector}", d.ordinal))?,
            );
        }
        let outputs = [
            shadow::next_output_publication(primary.publication)?,
            shadow::next_output_publication(companion.publication)?,
        ];
        (
            PreparedReveal::prepare(
                frame,
                c.owner.clone(),
                passes,
                c.quads.count(),
                Some(c.quads.clone()),
                primary,
                sampled_primary,
                outputs,
                companion,
            )?,
            pool.family,
        )
    };
    let mut prepared = Some(prepared);
    let mut produced = Some(c.produced);
    let mut result = None;
    services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(key), "MV-16 recording changed before the reveal");
        let reveal = prepared.take().context("reveal recorded twice")?;
        let produced = produced.take().context("classifier receipt consumed twice")?;
        // SAFETY: frame-owned range 82 compute segment outside rendering on the renderer
        // family; every input was resolved above and the arguments receipt is this frame's.
        result = Some(unsafe { reveal.record(rec, image, produced, family) }?);
        Ok(())
    })?;
    let result = result.context("reveal not recorded")?;
    let commands = result.commands.get();
    super::log_once("mv16-reveal-recorded", || {
        format!(
            "MV-16 CS137..154 recorded {commands} indirect dispatches (args owner+0x10 at 32*i, quads={}) \
             BF0 publication={} companion={:?} key={key:?}",
            plan.first().map(|d| d.scalar >> 5).unwrap_or(0),
            result.primary.publication,
            result.companion.as_ref().map(|c| c.publication)
        )
    });
    *REVEALED
        .lock()
        .map_err(|_| anyhow::anyhow!("reveal result slot poisoned"))? = Some((key, frame, result));
    Ok(commands)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_plan_is_stock_18_indirect_slots() {
        let plan = dispatch_plan(7).unwrap();
        assert_eq!(plan.len(), 18);
        for (i, d) in plan.iter().enumerate() {
            assert_eq!(d.slot.index(), i as u32);
            assert_eq!(d.ordinal, 137 + i as u32);
            assert_eq!(d.offset, 32 * i as u64);
            assert_eq!(d.scalar, i as u32 + 32 * 7);
        }
        // Last indirect read ends at 0x22C inside the 800-byte buffer.
        let last = plan.last().unwrap();
        assert_eq!(last.offset + 12, 0x22C);
        assert!(last.offset + 12 <= super::super::shadow_arguments::ARGUMENT_BYTES);
        assert_eq!(dispatch_plan(350).unwrap()[17].scalar, 17 + 32 * 350);
        assert!(dispatch_plan(351).is_err());
    }

    #[test]
    fn roles_cover_contract_n_reveal_semantics() {
        assert_eq!(role(0x7BBD_A276), Some(Role::Owned(0x28)));
        assert_eq!(role(0x5D60_8F34), Some(Role::Owned(0x48)));
        assert_eq!(role(0xD21D_C24E), Some(Role::Primary));
        assert_eq!(role(0x9982_2A87), Some(Role::Companion));
        assert_eq!(role(0xF807_710A), Some(Role::TailA4A0));
        assert_eq!(role(0x277A_0A74), Some(Role::Planes));
        assert_eq!(role(0x00AF_7035), Some(Role::Scalar));
        assert_eq!(role(0x37F2_F968), Some(Role::CascadeConstants));
        // scene13 is the adapter's intercepted path, never a joined role.
        assert_eq!(role(0xBC56_297B), None);
        assert_eq!(role(0xF937_ECB3), None);
    }

    #[test]
    fn unresolved_names_every_missing_semantic_by_stage() {
        let mut stage = BTreeMap::new();
        stage.insert("a".to_owned(), (Table::C, 1, Some(0x7BBD_A276)));
        stage.insert("b".to_owned(), (Table::D, 2, Some(0xF807_710A)));
        stage.insert("c".to_owned(), (Table::D, 3, Some(0x1234_5678)));
        stage.insert("d".to_owned(), (Table::D, 4, None));
        stage.insert(shadow::reveal_adapter::sampled_path().key(), (Table::D, 5, Some(0xBC56_297B)));
        let mut sources = BTreeMap::new();
        sources.insert(0xF807_710A, Source::Refused("no receipt".into()));
        let out = unresolved(&[stage.clone(), stage], &sources);
        assert_eq!(out.len(), 6, "{out:?}");
        assert!(out[0].starts_with("CS137 b: f807710a: no receipt"), "{out:?}");
        assert!(out.iter().any(|m| m.starts_with("CS138 c: 12345678 has no native binder")));
        assert!(!out.iter().any(|m| m.contains("bc56297b")));
    }
}
