//! Range 71 (MV-09), the async arm of `MainViewRenderPhase_ExecuteJob` 0369E590 at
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
//! Inputs from other owners arrive through seams this module owns ([`publish_classified`]
//! for the range-70 classifier, [`publish_cs280`] for the job-82 CS280 scene13 / A4A0
//! content receipts, [`publish_scene13`] for an integrated `Scene13Plan`).
//! [`cascade_constants`] supplies the 560-byte `37F2F968` block from [`super::shadow_payload::payloads`].
//! Missing inputs are reported together. No partial reveal is submitted.
use super::cascade_record::{
    self as shadow, ArgumentsProduced, BindingPacket, ClassifierOwner, DeviceInputs, ImageInput,
    InitializedImage, InputUse, MountedSample, PreparedCompute, PreparedReveal, QuadUpload,
    ShadowResult, WrittenDependency, WrittenResource, reveal_adapter::RevealSamplingInput,
};
use super::interface::FrameIdentity;
use super::shadow_arguments::{ARGUMENT_STRIDE, REVEAL_SLOTS, RevealSlot};
use super::title::{self, Addr, TitleRead};
use crate::{
    native_geometry::title_mem::{ImageMemory, TitleMemory},
    native_mainview::services,
    startup_deferred_tiled_vk::{Binding, Resource},
    startup_prim_keyedtarget as keyed,
    startup_reader_chokes::{NativeBinding, Recording},
    startup_reader_draws::Table,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, Handle};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU64;
use std::sync::{Arc, Mutex};
use sv_frame::FrameGeneration;
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::ring::RingSlice;
use sv_shader::{DescKind, ImageDim};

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
/// `RetailImOptionalContextImage`: 0092F9B0's cascade fallback (observed null).
const OPTIONAL_CONTEXT_IMAGE: u32 = 0x0E76_9EE8;
/// `PrimTexfamilyStandaloneCellA` (cascade colour 0 wrapper; gates both colours).
const CASCADE_COLOR_A: u32 = 0x0BE8_5BD0;
/// `byte_CDC7A0C`: forces the standalone cascade colours (0092F9B0:158).
const CASCADE_COLOR_FORCE: u32 = 0x0CDC_7A0C;
/// `RetailCascadeDepthWrapperBank+0x10` (the optional keyed sibling, 0092F9B0:167).
const CASCADE_DEPTH_WRAPPER: u32 = 0x0BE8_5BB8;
/// `g_retailSceneReconstructionDepthSampledAlias` (AAB0CCB1 raw record).
const STENCIL_ALIAS: u32 = 0x0D6F_ABF8;

/// Copy the 064398F0 reveal constants for 036BABDB. A zero slot at BE85DC4
/// means the engine did not publish the block, so the reveal cannot use it.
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
    {
        let slot = SCENE13
            .lock()
            .map_err(|_| anyhow::anyhow!("reveal scene13 slot poisoned"))?;
        match slot.as_ref() {
            Some((k, s)) if *k == key && s.frame() == frame => return Ok(s.clone()),
            _ => {}
        }
    }
    // The live CS280 owner (job 82, depth_processing.rs) published its receipt.
    let slot = CS280
        .lock()
        .map_err(|_| anyhow::anyhow!("CS280 receipt slot poisoned"))?;
    let receipts = slot.as_ref().context(
        "scene13 C042D08 (BC56297B) has no CS280 content receipt this frame \
         (no native CS280 recorded at 0315EA73)",
    )?;
    ensure!(
        receipts.key == key,
        "scene13 CS280 receipt belongs to frame {:?}, reveal {key:?}",
        receipts.key
    );
    let r = receipts
        .scene13
        .as_ref()
        .map_err(|e| anyhow::anyhow!("scene13 CS280 receipt: {e}"))?;
    RevealSamplingInput::from_source(
        frame,
        r.source.clone(),
        r.source.identity(),
        r.dependency.publication(),
        r.dependency.clone(),
    )
}

/// The reveal outputs (BF0/BE8 primary and the packed-scene companion) for their consumers
/// (`0092F9B0`, weathering `0633B210`, later `0C0369F4` readers).
static REVEALED: Mutex<Option<(FrameGeneration, FrameIdentity, ShadowResult)>> = Mutex::new(None);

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

/// 036BABDB rejoins 036ABC5F before rows 212 and 234. A range-70
/// clear cannot stand in for the result of the selected shadow pass.
fn tile_shadow(
    image: usize,
    key: FrameGeneration,
    frame: FrameIdentity,
    pass: u32,
) -> Result<(ImageInput, Arc<WrittenDependency>)> {
    let (primary, written) = with_result(key, frame, |r| (r.primary.clone(), r.written.clone()))?;
    let sampled = shadow_alias(image, pass, &primary)?;
    Ok((sampled, written))
}

fn shadow_alias(image: usize, pass: u32, primary: &ImageInput) -> Result<ImageInput> {
    let (backing, binding) = crate::native_mainview::tile_planes::shadow_sample(
        &ImageMemory::live()?, image, pass,
    )?;
    let sampled = native_image(&binding, backing as u64, primary.publication)?;
    shadow::validate_tile_alias(primary, &sampled)?;
    Ok(sampled)
}

/// CS2707 gathers USER0+CA0 then +900. 0654DC69/83 and 00931C94 link
/// 0CDE1598 (C0369D2) to scene13. 0299A9D2/E5 and 00931D6B..7D link
/// 754943FC (C0369F4) to the reveal's BE85BE8 sampled alias.
pub(crate) fn tile_aux_samples(image: usize, key: FrameGeneration, parity: u32) -> Result<[NativeBinding; 2]> {
    tile_samples(image, key, parity, true, 78)?.try_into().map_err(|_| anyhow::anyhow!("CS2707 requires both samples"))
}

/// Technique one consumes scene 13 without the reveal texture.
pub(crate) fn tile_samples(image: usize, key: FrameGeneration, parity: u32, needs_shadow: bool, pass: u32) -> Result<Vec<NativeBinding>> {
    let frame = frame_identity(parity, key)?;
    let scene = scene13(key, frame);
    let shadow = needs_shadow.then(|| tile_shadow(image, key, frame, pass));
    let family = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("CS2707 renderer")?
        .family;
    let mut samples = None;
    services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(key), "CS2707 recording changed frame");
        let sample = |owner: &'static str, image: &ImageInput, written: &Arc<WrittenDependency>| -> Result<NativeBinding> {
            image.validate()?;
            ensure!(image.usage.contains(vk::ImageUsageFlags::SAMPLED), "no sampled usage");
            written.require_image(rec, frame, image, family)?;
            Ok(NativeBinding::Image {
                owner,
                role: crate::startup_reader_chokes::ImageRole::Sampled,
                image: image.image,
                view: image.view,
                format: image.format,
                extent: vk::Extent3D {
                    width: image.backing_extent[0],
                    height: image.backing_extent[1],
                    depth: 1,
                },
                usage: image.usage,
                range: image.range,
                dimensions: (image.total_mips, image.total_layers),
                clear: None,
                lease: Arc::new((image.lease.clone(), written.clone())),
            })
        };
        let mut missing = Vec::new();
        let scene = scene.as_ref()
            .map_err(|e| anyhow::anyhow!("{e:#}"))
            .and_then(|s| sample("CS2707 scene13", s.sampled(), s.dependency()))
            .map_err(|e| missing.push(format!("0CDE1598 scene13: {e:#}")));
        let shadow = shadow.as_ref().map(|result| result.as_ref()
            .map_err(|e| anyhow::anyhow!("{e:#}"))
            .and_then(|(image, written)| sample("resolved shadow primary", image, written))
            .map_err(|e| missing.push(format!("754943FC BE85BE8: {e:#}")))).transpose();
        let (Ok(scene), Ok(shadow)) = (scene, shadow) else {
            bail!("CS2707 missing sampled inputs: {}", missing.join(", "));
        };
        samples = Some(std::iter::once(scene).chain(shadow).collect());
        Ok(())
    })?;
    samples.context("CS2707 has no active recording")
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

fn ordered_preparation<T: Send>(count: usize, prepare: impl Fn(usize) -> Result<T> + Sync) -> Result<Vec<T>> {
    let workers = std::thread::available_parallelism().map_or(1, usize::from).min(6).min(count);
    if workers < 2 {
        return (0..count).map(prepare).collect();
    }
    let mut results = (0..count).map(|_| None).collect::<Vec<_>>();
    std::thread::scope(|scope| -> Result<()> {
        let prepare = &prepare;
        let mut handles = Vec::new();
        for lane in 0..workers {
            handles.push(std::thread::Builder::new().name(format!("shadow-{lane}"))
                .stack_size(8 * 1024 * 1024)
                .spawn_scoped(scope, move || {
                    (lane..count).step_by(workers).map(|i| (i, prepare(i))).collect::<Vec<_>>()
                })?);
        }
        for handle in handles {
            for (i, result) in handle.join().map_err(|_| anyhow::anyhow!("shadow preparation worker panicked"))? {
                results[i] = Some(result);
            }
        }
        Ok(())
    })?;
    results.into_iter().map(|r| r.context("missing shadow preparation result")?).collect()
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

/// What feeds one semantic the reveal stages reflect (contract N sections 3 and 7,
/// contract Q section 2: all 34 semantics N did not map).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    /// ClassifierOwner field: list owner+0x28 (7BBDA276), counters sampled owner+0x48 (5D608F34).
    Owned(u32),
    /// D21DC24E: BE85BF0 storage, the CS121/122 clear's written image.
    Primary,
    /// 99822A87: `RetailPackedSceneColorWritableCompanion` storage.
    Companion,
    /// F807710A: A4A0 sampled primary or guest wrapper, with the live CS280 receipt.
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
    /// Engine wrapper cell bound as `*(*(*cell+8)+0x28)` (BindIndexedFrameTexture 0092A540,
    /// 0092A310, 00927560, 0164E8DE, 0164DB80:1537): a sampled read-only scene input of
    /// the native owner of that view record. `word` is the engine semantic id cell.
    Wrapper { cell: u32, word: u32 },
    /// 0092F9B0:157-188 cascade colour: `cell` (PrimTexfamilyStandaloneCellA/B) when
    /// `CellA != 0 && (byte CDC7A0C || bank flags & 0x40)`, else
    /// `RetailImOptionalContextImage`.
    CascadeColor { cell: u32, word: u32 },
    /// 0092F9B0:167-170 cascade depth: wrapper `RetailCascadeDepthWrapperBank+0x10`
    /// (0BE85BB8), else `RetailImOptionalContextImage`.
    CascadeDepth { word: u32 },
    /// AAB0CCB1: raw record `g_retailSceneReconstructionDepthSampledAlias` (D6FABF8).
    Stencil,
    /// 0CDE1598 `USER[2]+0x3e0`: the scene13 image again (00931B10:162), bound from the
    /// same lease and CS280 receipt as BC56297B.
    Scene13Direct,
    /// Static asset texture `*cell`, view record `+0x28`, through its native texture owner
    /// (mounted TXD or the record registry).
    Mounted { cell: u32, word: u32, array: bool },
    /// Table-A CPU frame row (0048742C, A96F368C) or the A146 rotating root (6E8725E4),
    /// the same owners CS280 and the mesh draws use (`compute_frame_buffer`).
    FrameBuffer { word: u32 },
    /// 668CBC76: native SCENE_STORAGE (`cascade_live::tail_slice`).
    Tail,
    /// Mode-two snapshots. Keep the ordinal 9 free list separate from the extra span.
    Geometry { word: u32 },
    /// 016523F0 selects a scene texture or opaque black by worker parity.
    Water { semantic: u32 },
    /// Class-3 CPU block ring-written from title memory (B78C557C, BE3CE20).
    CpuBlock { cell: u32, bytes: usize, word: u32 },
    /// The two sampled images selected by 00930E30.
    SceneBank { word: u32 },
    /// Selected F rows are copied before the worker can rotate them.
    RotatingConstants { word: u32 },
    /// 00933B9E binds the active slot table child's read-only view.
    SkinTable { word: u32 },
    Directional { offset: u64 },
    EyeFlags { word: u32 },
}

#[path = "reveal_directional.rs"]
mod reveal_directional;
#[path = "reveal_eye.rs"]
mod reveal_eye;
#[path = "reveal_skin.rs"]
mod reveal_skin;
#[path = "reveal_white.rs"]
mod reveal_white;

/// MV-09 and MV-14 both read B2D1C3BC through the worker-selected sampled alias.
pub(crate) fn sampled_skin_table(
    m: &dyn TitleMemory,
    image: usize,
    tls: usize,
    slot: u16,
) -> Result<crate::startup_reader_draws::BufferSlice> {
    let (root, record) = crate::native_mainview::reveal_skin_record(m, tls, slot)?;
    reveal_skin::acquire(m, image, root, record)
}

/// BC56297B `common+0x218` (scene13) is intercepted by `reveal_adapter`, never joined here.
pub const ROLES: [(u32, Role); 46] = [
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
    // Q 2.1 frame images.
    (0xFE00_AECB, Role::Wrapper { cell: 0x0D6F_ABC0, word: 0x0C03_69C2 }),
    (0x25CD_C3C1, Role::Wrapper { cell: 0x0D6F_ABC8, word: 0x0C03_69C4 }),
    (0x8FDE_7540, Role::Wrapper { cell: 0x0D6F_ABD0, word: 0x0C03_69C6 }),
    (0x819F_BAEC, Role::Wrapper { cell: 0x0D6F_ABD8, word: 0x0C03_69C8 }),
    (0x26AC_6217, Role::Wrapper { cell: 0x0D6F_ABE8, word: 0x0C03_69CA }),
    (0x4CE9_4B63, Role::Wrapper { cell: 0x0BF1_A428, word: 0x0C03_69D0 }),
    (0xAAB0_CCB1, Role::Stencil),
    (0xC596_7399, Role::Wrapper { cell: 0x0D6F_FDE0, word: 0x0C03_69CC }),
    (0x0CDE_1598, Role::Scene13Direct),
    (0xC6F8_AAEE, Role::Wrapper { cell: 0x0BE4_5AE0, word: 0x0C03_6AC4 }),
    (0x12A7_C75B, Role::Mounted { cell: 0x0C03_6BD0, word: 0x0C03_6ACC, array: true }),
    (0x64CD_CF0B, Role::Mounted { cell: 0x0C37_AB28, word: 0x0C37_AB0C, array: false }),
    // Q 2.2 buffers.
    (0x6E87_25E4, Role::FrameBuffer { word: 0x0C03_6A94 }),
    (0x0048_742C, Role::FrameBuffer { word: 0x0C03_6A96 }),
    (0xE9DA_8713, Role::Geometry { word: 0x0E63_9EB8 }),
    (0x598E_AD6B, Role::Geometry { word: 0x0BF8_F622 }),
    (0x7216_1051, Role::EyeFlags { word: 0x0B9A_AA82 }),
    (0xB2D1_C3BC, Role::SkinTable { word: 0x0C37_C5EA }),
    (0x124C_2194, Role::RotatingConstants { word: 0x0C37_AB04 }),
    (0xADED_FF3F, Role::RotatingConstants { word: 0x0BF6_9600 }),
    (0xB78C_557C, Role::CpuBlock { cell: 0x0BE3_CE20, bytes: CPU_BLOCK_B78C557C_BYTES, word: 0x0BE4_542E }),
    // Q 2.3 stage-specific bindings.
    (0x668C_BC76, Role::Tail),
    (0xA96F_368C, Role::FrameBuffer { word: 0x0C03_6A9C }),
    (0xE108_D4E3, Role::CascadeColor { cell: 0x0BE8_5BD0, word: 0x0BE8_5DE0 }),
    (0x7FF6_261C, Role::CascadeColor { cell: 0x0BE8_5BD8, word: 0x0BE8_5DE2 }),
    (0x36D8_D85F, Role::CascadeDepth { word: 0x0BE8_5DE4 }),
    (0x7826_2FB4, Role::SceneBank { word: 0x0C03_69E8 }),
    (0x8144_66D0, Role::SceneBank { word: 0x0C03_69EC }),
    (0x11C7_55B3, Role::Water { semantic: 0x11C7_55B3 }),
    (0x1C19_0CD1, Role::Water { semantic: 0x1C19_0CD1 }),
    (0x47EC_835D, Role::Water { semantic: 0x47EC_835D }),
    (0x9E85_79C5, Role::Water { semantic: 0x9E85_79C5 }),
    (0xBB02_FEF2, Role::Wrapper { cell: 0x0C04_2D10, word: 0x0C03_6AAE }),
    (0x0165_AF8A, Role::Directional { offset: 0x31e }),
    (0x42B2_34AF, Role::Directional { offset: 0x30e }),
];

/// BE3CE20 bytes ring-written for B78C557C: the reveal reads dwords +0xADC, +0xAE0 and
/// +0xB10 (contract Q 2.2); the stock record size is not recovered, so the binding covers
/// the read footprint rounded to 16 bytes.
const CPU_BLOCK_B78C557C_BYTES: usize = 0xB20;

pub fn role(hash: u32) -> Option<Role> {
    ROLES
        .iter()
        .find(|(h, _)| *h == hash)
        .map(|(_, r)| *r)
}

/// The engine semantic id cell a role's binder reads (u16, `slot = id >> 2`).
fn word_cell(role: Role) -> Option<u32> {
    match role {
        Role::Water { semantic } => crate::native_mainview::ptx_tint::water_scene_word(semantic),
        Role::Wrapper { word, .. }
        | Role::CascadeColor { word, .. }
        | Role::CascadeDepth { word }
        | Role::Mounted { word, .. }
        | Role::FrameBuffer { word }
        | Role::Geometry { word }
        | Role::CpuBlock { word, .. }
        | Role::EyeFlags { word }
        | Role::SkinTable { word }
        | Role::RotatingConstants { word }
        | Role::SceneBank { word } => Some(word),
        _ => None,
    }
}

// ------------------------------------------------------------------ CS280 receipts

/// `g_retailSceneFirstWritableFloatBacking` storage companion (CEB1404A, `USER[2]+0x130`).
const SCENE13_STORAGE_CELL: u32 = 0x0BF1_A430;
/// `g_retailSceneTailTextureA4A0` storage companion (82C35A4D, `USER[2]+0x70`).
const A4A0_STORAGE_CELL: u32 = 0x0BF1_A4A8;
/// 0315EA73 `RecordScheduledItemComputeDispatch` of CS280 in 0315CB80 (pass record
/// `B+5` stored to ctx+0x12198 at 0315E5DD; 0315FDA9 / 03160092 are B+12 / B+13,
/// CS287 / CS288).
pub(crate) const CS280_SITE: u32 = 0x0315_EA73;

/// One storage image the recorded CS280 dispatch wrote, by its engine source cell.
pub(crate) struct Cs280Write {
    pub cell: u32,
    pub hash: Option<u32>,
    pub image: vk::Image,
    pub range: vk::ImageSubresourceRange,
    pub view: vk::ImageView,
    pub lease: crate::startup_reader_chokes::Lease,
}

struct Scene13Receipt {
    source: sv_frame::startup_scene_registry::Scene13SourceLease,
    dependency: Arc<WrittenDependency>,
}

#[derive(Clone)]
struct A4a0Receipt {
    backing: u64,
    image: vk::Image,
    scene: Option<A4a0Scene>,
    dependency: Arc<WrittenDependency>,
}

#[derive(Clone)]
struct A4a0Scene {
    primary: SceneTargetHit,
    storage: SceneTargetHit,
}

fn same_a4a0_range(a: vk::ImageSubresourceRange, b: vk::ImageSubresourceRange) -> bool {
    a.aspect_mask == b.aspect_mask && a.base_mip_level == b.base_mip_level
        && a.level_count == b.level_count && a.base_array_layer == b.base_array_layer
        && a.layer_count == b.layer_count
}

// City96d: a native primary is an opaque title token. Its +8 word is
// unrelated to the backing selected by the companion at 0BF1A4A8.
fn a4a0_primary(
    t: &dyn TitleRead,
    wrapper: u64,
    publication: NonZeroU64,
    mut lookup: impl FnMut(u64, NonZeroU64) -> Result<Option<SceneTargetHit>>,
) -> Result<Option<A4a0Scene>> {
    let Some(primary) = lookup(wrapper, publication)? else { return Ok(None) };
    ensure!(!primary.companion && primary.input.engine_backing == wrapper,
        "[0BF1A4A0] {wrapper:#x} is not the scene primary");
    let token = t.u64(Addr::Global(A4A0_STORAGE_CELL))?;
    let storage = lookup(token, publication)?.context("[0BF1A4A8] storage companion unpublished")?;
    let (p, s) = (&primary.input, &storage.input);
    ensure!(
        storage.companion && s.engine_backing == token && token != wrapper
            && primary.index == storage.index
            && primary.generation == storage.generation
            && primary.resource_publication == storage.resource_publication
            && Arc::ptr_eq(&p.lease, &s.lease)
            && p.image == s.image && p.view != s.view && same_a4a0_range(p.range, s.range),
        "A4A0 primary {wrapper:#x} scene[{}] and companion {token:#x} scene[{}] disagree on owner or subresource",
        primary.index, storage.index
    );
    Ok(Some(A4a0Scene { primary, storage }))
}

fn check_a4a0_owner(saved: Option<&A4a0Scene>, current: Option<&A4a0Scene>) -> Result<()> {
    match (saved, current) {
        (None, None) => Ok(()),
        (Some(old), Some(new)) => {
            // Both pairs have already been checked internally. Compare both
            // view identities, excluding the reader's temporary content epoch.
            for (a, b) in [(&old.primary, &new.primary), (&old.storage, &new.storage)] {
                ensure!(
                    a.index == b.index && a.generation == b.generation
                        && a.resource_publication == b.resource_publication
                        && a.input.engine_backing == b.input.engine_backing
                        && a.input.image == b.input.image && a.input.view == b.input.view
                        && same_a4a0_range(a.input.range, b.input.range)
                        && Arc::ptr_eq(&a.input.lease, &b.input.lease),
                    "stale A4A0 scene[{}] generation {} publication {} at reveal",
                    a.index, a.generation, a.resource_publication
                );
            }
            Ok(())
        }
        _ => bail!("A4A0 changed between scene publication and guest wrapper"),
    }
}

struct Cs280Receipts {
    key: FrameGeneration,
    scene13: Result<Scene13Receipt, String>,
    a4a0: Result<A4a0Receipt, String>,
}

static CS280: Mutex<Option<Cs280Receipts>> = Mutex::new(None);

fn written<'a>(writes: &'a [Cs280Write], cell: u32) -> Result<&'a Cs280Write> {
    let mut found = writes.iter().filter(|w| w.cell == cell);
    let w = found
        .next()
        .with_context(|| format!("CS280 has no storage write of [{cell:08X}]"))?;
    ensure!(found.next().is_none(), "CS280 writes [{cell:08X}] twice");
    Ok(w)
}

fn scene13_receipt(rec: &Recording<'_>, family: u32, writes: &[Cs280Write]) -> Result<Scene13Receipt> {
    let w = written(writes, SCENE13_STORAGE_CELL)?;
    let generation = {
        let owners = sv_frame::startup_scene_registry::SCENE_TARGETS
            .lock()
            .map_err(|_| anyhow::anyhow!("scene owners poisoned"))?;
        owners[13]
            .as_ref()
            .context("scene13 source unpublished")?
            .output_generation
    };
    let source = sv_frame::startup_scene_registry::acquire_scene13_source(
        NonZeroU64::new(generation).context("zero scene13 output generation")?,
    )?;
    let (p, s) = (source.primary(), source.storage());
    ensure!(
        w.image == s.image && w.image == p.image,
        "CS280 [{SCENE13_STORAGE_CELL:08X}] image {:?} is not the scene13 owner image {:?}/{:?}",
        w.image,
        p.image,
        s.image
    );
    let publication = shadow::next_output_publication(p.backing_identity)?.value();
    // SAFETY: called right after CS280 recorded its storage write of this exact image on
    // `rec`'s command segment; the prepared bindings retain the producer leases.
    let dependency = Arc::new(unsafe {
        WrittenDependency::after_write(
            rec,
            publication,
            family,
            WrittenResource::Image {
                backing: p.backing_identity.get(),
                image: p.image.as_raw(),
            },
        )
    }?);
    Ok(Scene13Receipt { source, dependency })
}

fn a4a0_written(
    t: &dyn TitleRead,
    w: &Cs280Write,
    publication: NonZeroU64,
    lookup: impl FnMut(u64, NonZeroU64) -> Result<Option<SceneTargetHit>>,
) -> Result<(u64, Option<A4a0Scene>)> {
    let wrapper = t.u64(Addr::Global(A4A0_CELL))?;
    ensure!(wrapper != 0, "[0BF1A4A0] null");
    if let Some(scene) = a4a0_primary(t, wrapper, publication, lookup)? {
        let storage = &scene.storage.input;
        // depth_processing_outputs::acquire directly leases a SceneTargetBatch,
        // so a replacement allocation cannot pass by recycling its handles.
        ensure!(w.cell == A4A0_STORAGE_CELL && w.hash == Some(0x82C3_5A4D)
            && w.image == storage.image && w.view == storage.view
            && same_a4a0_range(w.range, storage.range) && Arc::ptr_eq(&w.lease, &storage.lease),
            "CS280 A4A0 write [{:08X}] hash {:x?} image {:?} view {:?} does not match 82C35A4D companion {:?}/{:?} or its lease",
            w.cell, w.hash, w.image, w.view, storage.image, storage.view);
        return Ok((scene.primary.input.engine_backing, Some(scene)));
    }
    let backing = t.u64(Addr::Ptr(wrapper + 8))?;
    ensure!(backing != 0, "[0BF1A4A0]+8 null");
    Ok((backing, None))
}

fn a4a0_receipt(
    rec: &Recording<'_>,
    t: &dyn TitleRead,
    family: u32,
    writes: &[Cs280Write],
) -> Result<A4a0Receipt> {
    let w = written(writes, A4A0_STORAGE_CELL)?;
    let publication = shadow::next_output_publication(NonZeroU64::MIN)?.value();
    let (backing, scene) = a4a0_written(t, w, publication, scene_target_view)?;
    // SAFETY: as scene13_receipt; the A4A0 companion [0BF1A4A8] is a view of the same
    // backing the sampled alias F807710A reads (ConstructTextureViewOfExistingBacking).
    let dependency = Arc::new(unsafe {
        WrittenDependency::after_write(
            rec,
            publication,
            family,
            WrittenResource::Image {
                backing,
                image: w.image.as_raw(),
            },
        )
    }?);
    Ok(A4a0Receipt {
        backing,
        image: w.image,
        scene,
        dependency,
    })
}

/// Job 82 CS280 (`depth_processing.rs`) calls this right after its dispatch recorded:
/// the content receipts of scene13 (BC56297B / 0CDE1598) and A4A0 (F807710A). CS280 is
/// the unique writer of both in 0315CB80 (no CS275 dispatch is recorded there).
pub(crate) fn publish_cs280(
    rec: &Recording<'_>,
    image: usize,
    family: u32,
    writes: &[Cs280Write],
) -> Result<()> {
    let key = rec.key.context("CS280 receipt needs the frame owner")?;
    let t = title::LiveTitle { image };
    let scene13 = scene13_receipt(rec, family, writes).map_err(|e| format!("scene13: {e:#}"));
    let a4a0 = a4a0_receipt(rec, &t, family, writes).map_err(|e| format!("A4A0: {e:#}"));
    let summary = format!(
        "CS280 ({CS280_SITE:08X}) receipts key={key:?} command={:?} writes={:?} scene13={} a4a0={}",
        rec.command,
        writes
            .iter()
            .map(|w| (format!("{:08X}", w.cell), w.hash.map(|h| format!("{h:08x}")), w.image))
            .collect::<Vec<_>>(),
        match &scene13 {
            Ok(r) => format!("publication {}", r.dependency.publication()),
            Err(e) => e.clone(),
        },
        match &a4a0 {
            Ok(r) => format!(
                "backing={:#x} image={:?} publication {}",
                r.backing,
                r.image,
                r.dependency.publication()
            ),
            Err(e) => e.clone(),
        },
    );
    super::log_once("mv16-cs280-receipts", || summary.clone());
    let failed: Vec<String> = [scene13.as_ref().err(), a4a0.as_ref().err()]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    *CS280
        .lock()
        .map_err(|_| anyhow::anyhow!("CS280 receipt slot poisoned"))? = Some(Cs280Receipts {
        key,
        scene13,
        a4a0,
    });
    ensure!(failed.is_empty(), "CS280 receipts not published: {failed:?}");
    Ok(())
}

// ------------------------------------------------------------------ sources

/// One resolved input, or the named reason it is not.
#[derive(Clone)]
pub(super) enum Source {
    Image {
        input: ImageInput,
        dependency: Option<Arc<WrittenDependency>>,
    },
    /// Sampled read-only scene input admitted by the image tracker's contents.
    Scene(ImageInput),
    /// Read-only bytes of another native owner.
    Buffer(crate::startup_reader_draws::BufferSlice),
    Eye(crate::startup_reader_draws::BufferSlice, vk::BufferView),
    /// Immutable mounted TXD sample.
    Mounted {
        sample: MountedSample,
        binding: NativeBinding,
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
    key.context("MV-09 reveal frame owner")
}

pub(super) fn native_image(b: &NativeBinding, backing: u64, publication: NonZeroU64) -> Result<ImageInput> {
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

/// `*(*(*cell+8)+0x28)`: the view record an engine wrapper cell selects (the shape every
/// frame binder of contract Q 2.1 uses), resolved through the record registry and then
/// the keyed target factory's inline sampled view of the same wrapper. A null wrapper is
/// refused by name: stock then binds a default slot that has no joined native owner here.
///
/// A wrapper that is a native scene-target publication (`SCENE_TARGETS[i].publication[0]`,
/// startup_output) but not owned by the first two routes resolves by that identity
/// ([`scene_target_view`]); its primary is the sampled view.
pub(super) fn wrapper_view(t: &dyn TitleRead, image: usize, cell: u32, publication: NonZeroU64) -> Result<ImageInput> {
    let resolved = wrapper_view_records(t, image, cell, publication);
    let Err(error) = resolved else { return resolved };
    let wrapper = t.u64(Addr::Global(cell)).unwrap_or(0);
    match scene_target_view(wrapper, publication) {
        Ok(Some(hit)) if !hit.companion => Ok(hit.input),
        Ok(Some(hit)) => Err(error.context(format!(
            "[{cell:08X}] = {wrapper:#x} is SCENE_TARGETS[{}] companion, not a sampled primary",
            hit.index
        ))),
        Ok(None) => Err(error),
        Err(e) => Err(error.context(format!("scene target identity: {e:#}"))),
    }
}

/// One native scene-target publication a title value names.
#[derive(Clone)]
pub(super) struct SceneTargetHit {
    pub index: usize,
    generation: u64,
    resource_publication: NonZeroU64,
    /// `publication[1]` (storage companion) rather than `publication[0]` (sampled primary).
    pub companion: bool,
    pub input: ImageInput,
}

/// Identity lookup of `value` in the native scene-target registry: `startup_output`
/// publishes `SCENE_TARGETS[i].publication = [primary.title, companion.title, sampled]` and
/// the engine cell holds one of those addresses (same join as `lookup_scene_color` and the
/// depth-processing storage owner). `Ok(None)`: `value` is not a native publication. The
/// primary is bound as its sampled view, the companion as its storage view.
pub(super) fn scene_target_view(value: u64, publication: NonZeroU64) -> Result<Option<SceneTargetHit>> {
    if value == 0 {
        return Ok(None);
    }
    let owners = sv_frame::startup_scene_registry::SCENE_TARGETS
        .lock()
        .map_err(|_| anyhow::anyhow!("scene owners poisoned"))?;
    let mut hits = owners.iter().enumerate().filter_map(|(i, o)| {
        let o = o.as_ref()?;
        let at = o.publication[..2].iter().position(|&p| p != 0 && p as u64 == value)?;
        Some((i, at == 1, o))
    });
    let Some((index, companion, owner)) = hits.next() else {
        return Ok(None);
    };
    ensure!(hits.next().is_none(), "scene target publication {value:#x} is ambiguous");
    let [target] = owner.target.targets() else {
        bail!("SCENE_TARGETS[{index}] publication {value:#x} is not one published target")
    };
    let view = if companion { target.companion() } else { target.primary() };
    ensure!(
        view.title as u64 == value,
        "SCENE_TARGETS[{index}] publication {value:#x} is stale (view title {:#x})",
        view.title
    );
    let lease: crate::startup_reader_chokes::Lease = owner.target.clone();
    let input = ImageInput {
        engine_backing: value,
        publication,
        image: *view.image,
        view: *view.view,
        format: view.format,
        usage: if companion {
            vk::ImageUsageFlags::STORAGE
        } else {
            vk::ImageUsageFlags::SAMPLED
        },
        range: view.range,
        total_mips: view.range.base_mip_level + view.range.level_count,
        total_layers: view.range.base_array_layer + view.range.layer_count,
        backing_extent: [view.extent.width, view.extent.height],
        lease,
    };
    input.validate()?;
    Ok(Some(SceneTargetHit {
        index, companion, input, generation: owner.output_generation,
        resource_publication: owner.resource_publication(),
    }))
}

fn wrapper_view_records(t: &dyn TitleRead, image: usize, cell: u32, publication: NonZeroU64) -> Result<ImageInput> {
    let wrapper = t.u64(Addr::Global(cell))?;
    sampled_wrapper_record(t, image, cell, wrapper, publication)
}

fn sampled_wrapper_record(t: &dyn TitleRead, image: usize, cell: u32, wrapper: u64, publication: NonZeroU64) -> Result<ImageInput> {
    ensure!(
        wrapper != 0,
        "[{cell:08X}] null wrapper: stock binds its default slot (no native default owner joined)"
    );
    let backing = t.u64(Addr::Ptr(wrapper + 8))?;
    ensure!(backing != 0, "[{cell:08X}] wrapper {wrapper:#x} has no backing");
    let record = t.u64(Addr::Ptr(backing + 0x28))?;
    ensure!(record != 0, "[{cell:08X}] backing {backing:#x} has no view record");
    let binding = match crate::startup_reader_chokes::resolve_binding(image, record as usize) {
        Ok(Some(b)) => b,
        registry => keyed::sampled_wrapper(image, backing as usize, wrapper as usize, record as usize)?
            .with_context(|| {
                format!(
                    "[{cell:08X}] wrapper={wrapper:#x} backing={backing:#x} record={record:#x}: no \
                     native owner (registry: {:?}, keyed sampled view: none)",
                    registry.map(|b| b.is_some()).map_err(|e| format!("{e:#}"))
                )
            })?,
    };
    native_image(&binding, backing, publication)
        .with_context(|| format!("[{cell:08X}] wrapper={wrapper:#x} record={record:#x}"))
}

/// A4A0 sampled, carrying the CS280 content receipt of this frame.
pub(super) fn tail_a4a0(
    t: &dyn TitleRead,
    image: usize,
    key: FrameGeneration,
    publication: NonZeroU64,
) -> Source {
    let resolved = (|| -> Result<Source> {
        let wrapper = t.u64(Addr::Global(A4A0_CELL))?;
        let scene = a4a0_primary(t, wrapper, publication, scene_target_view)?;
        let slot = CS280
            .lock()
            .map_err(|_| anyhow::anyhow!("CS280 receipt slot poisoned"))?;
        let receipts = slot
            .as_ref()
            .context("no CS280 (job 82, 0315EA73) recorded natively this frame")?;
        ensure!(
            receipts.key == key,
            "CS280 receipt belongs to frame {:?}, reveal {key:?}",
            receipts.key
        );
        let r = receipts.a4a0.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?.clone();
        drop(slot);
        // A retired primary must never be dereferenced as a guest wrapper.
        check_a4a0_owner(r.scene.as_ref(), scene.as_ref())?;
        let mut input = match scene {
            Some(scene) => scene.primary.input,
            None => sampled_wrapper_record(t, image, A4A0_CELL, wrapper, publication)?,
        };
        ensure!(
            r.backing == input.engine_backing && r.image == input.image,
            "CS280 wrote backing {:#x} image {:?}, the sampled A4A0 view is backing {:#x} image {:?}",
            r.backing,
            r.image,
            input.engine_backing,
            input.image
        );
        input.publication = r.dependency.publication();
        Ok(Source::Image {
            input,
            dependency: Some(r.dependency.clone()),
        })
    })();
    resolved.unwrap_or_else(|e| Source::Refused(format!("A4A0: {e:#}")))
}

/// 0092F9B0:157-170. Colour: CellA != 0 and (`byte CDC7A0C` or bank flags bit 0x40) selects
/// the standalone cells, else `RetailImOptionalContextImage`; depth: bank+0x10 wrapper or the
/// same optional image.
fn reveal_bank(
    m: &dyn TitleMemory, image: usize, hash: u32, slot: u16, publication: NonZeroU64,
) -> Result<ImageInput> {
    let (wrapper, backing, record) = super::classifier_shared::cs123_sample(m, hash, slot)?;
    let binding = if wrapper != 0 && hash == 0x8144_66D0 {
        super::cascade_storage::primary_mask(image, backing, record)?
    } else if wrapper != 0 && let Some((binding, info)) =
        keyed::sampled_depth_root(image, backing, wrapper, record)?
    {
        ensure!(info.key == 0x0082_0036, "unexpected cascade interval {:x}", info.key);
        binding
    } else {
        crate::native_geometry::depth_lists::fixed_sampled_as(
            m, image, backing, record, vk::ImageViewType::TYPE_2D,
        )?
    };
    native_image(&binding, backing as u64, publication)
}

fn cascade_bank(t: &dyn TitleRead, image: usize, parity: u32, role: Role, publication: NonZeroU64) -> Source {
    let resolved = (|| -> Result<ImageInput> {
        let optional = t.u64(Addr::Global(OPTIONAL_CONTEXT_IMAGE))?;
        match role {
            Role::CascadeColor { cell, .. } => {
                let a = t.u64(Addr::Global(CASCADE_COLOR_A))?;
                let forced = t.u8(Addr::Global(CASCADE_COLOR_FORCE))?;
                let flags = t.u32(Addr::Global(title::scene_flags_va(parity)))?;
                ensure!(
                    a != 0 && (forced != 0 || flags & 0x40 != 0),
                    "stock binds RetailImOptionalContextImage [0E769EE8]={optional:#x} \
                     (CellA={a:#x} CDC7A0C={forced} flags={flags:#x}); no native owner joined"
                );
                wrapper_view(t, image, cell, publication)
            }
            Role::CascadeDepth { .. } => {
                let w = t.u64(Addr::Global(CASCADE_DEPTH_WRAPPER))?;
                if w == 0 {
                    ensure!(optional != 0, "missing RetailImOptionalContextImage");
                    let record = t.u64(Addr::Ptr(optional.checked_add(0x28).context("white record")?))?;
                    let binding = crate::native_geometry::depth_lists::fixed_sampled_as(
                        &ImageMemory::live()?, image, optional as usize, record as usize,
                        vk::ImageViewType::TYPE_2D,
                    )?;
                    return native_image(&binding, optional, publication);
                }
                wrapper_view(t, image, CASCADE_DEPTH_WRAPPER, publication)
            }
            _ => bail!("{role:?} is not a cascade bank role"),
        }
    })();
    match resolved {
        Ok(input) => Source::Scene(input),
        Err(e) => Source::Refused(format!("{e:#}")),
    }
}

/// 00927560 binds the published stencil alias. CS137 PC 0xF0 loads
/// USER[2]+0x1C0 and tests bits 0..2, 3 and 6. The default sampled view
/// on the same D32S8 allocation is depth, so resolve the sibling directly.
fn stencil(t: &dyn TitleRead, image: usize, publication: NonZeroU64) -> Source {
    let source = (|| -> Result<ImageInput> {
        let record = t.u64(Addr::Global(STENCIL_ALIAS))? as usize;
        ensure!(record != 0, "null scene stencil record");
        let (backing, view, owner, range) =
            sv_prim::startup_prim_texfamily::resolve_stencil_sample(image, record)?
                .with_context(|| format!("no native scene stencil record {record:#x}"))?;
        let input = ImageInput {
            engine_backing: backing as u64,
            publication,
            image: owner.image,
            view,
            format: owner.format,
            usage: owner.usage,
            range,
            total_mips: owner.mips,
            total_layers: owner.layers,
            backing_extent: [owner.extent.width, owner.extent.height],
            lease: owner,
        };
        input.validate()?;
        super::log_once("mv16-aab0ccb1-view", || format!(
            "MV-09 AAB0CCB1 USER[2]+0x1c0 Uint record={record:#x} image={:?} aspect={:?}",
            input.image, input.range.aspect_mask
        ));
        Ok(input)
    })();
    match source {
        Ok(input) => Source::Scene(input),
        Err(e) => Source::Refused(format!("AAB0CCB1 stencil: {e:#}")),
    }
}

/// Static asset texture through its native owner: the record registry, else the mounted
/// TXD dictionary (`[record+0x18]` token), as other material textures resolve.
fn mounted(
    t: &dyn TitleRead,
    image: usize,
    frame: FrameIdentity,
    cell: u32,
    array: bool,
    publication: NonZeroU64,
) -> Result<Source> {
    let texture = t.u64(Addr::Global(cell))?;
    sampled_texture(t, image, frame, cell, texture, array, publication)
}

fn sampled_texture(
    t: &dyn TitleRead,
    image: usize,
    frame: FrameIdentity,
    cell: u32,
    texture: u64,
    array: bool,
    publication: NonZeroU64,
) -> Result<Source> {
    ensure!(texture != 0, "[{cell:08X}] texture null");
    let record = t.u64(Addr::Ptr(texture.checked_add(0x28).context("sampled texture overflow")?))?;
    ensure!(record != 0, "[{cell:08X}] texture {texture:#x} has no view record");
    let expected = if array {
        vk::ImageViewType::TYPE_2D_ARRAY
    } else {
        vk::ImageViewType::TYPE_2D
    };
    if let Some((binding, ty)) =
        crate::startup_reader_chokes::resolve_binding_with_view_type(image, record as usize)?
    {
        ensure!(
            ty.is_none_or(|ty| ty == expected),
            "[{cell:08X}] record {record:#x} is a {ty:?} view, reveal expects {expected:?}"
        );
        return native_image(&binding, texture, publication).map(Source::Scene);
    }
    let token = t.u64(Addr::Ptr(record.checked_add(0x18).context("sampled record overflow")?))?;
    let binding = crate::native_geometry::dictionary_image(
        Some(texture as usize),
        record as usize,
        token as usize,
        expected,
    )
    .with_context(|| format!("[{cell:08X}] texture={texture:#x} record={record:#x}"))?;
    // Reveal gathers its sources before entering pipeline preparation.
    let family = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("mounted sample renderer absent")?
        .family;
    mounted_source(frame, binding, family)
}

pub(super) fn mounted_source(
    frame: FrameIdentity,
    binding: NativeBinding,
    family: u32,
) -> Result<Source> {
    let NativeBinding::Image { extent, .. } = &binding else {
        bail!("mounted texture resolved to a buffer")
    };
    let access = super::record::Access::Image {
        publication: super::record::Publication {
            frame,
            generation: frame.publication,
        },
        binding: binding.clone(),
        dimensions: [extent.width, extent.height],
        stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
        access: vk::AccessFlags2::SHADER_SAMPLED_READ,
        layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        reads_old: true,
    };
    let sample = MountedSample::from_classifier_access(frame, &access, family)?;
    Ok(Source::Mounted { sample, binding })
}

/// Stock semantic word (u16) of every role with an engine id cell.
pub(super) fn semantic_words(t: &dyn TitleRead) -> BTreeMap<u32, Result<u16, String>> {
    ROLES
        .iter()
        .filter_map(|(hash, role)| {
            if let Role::Directional { offset } = *role {
                let read = || -> Result<u16> {
                    let aux = t.u64(Addr::Global(0x0C16_7830))?;
                    ensure!(aux != 0, "directional shadow owner missing");
                    let mut b = [0; 2];
                    t.bytes(Addr::Ptr(aux.checked_add(offset).context("directional word overflow")?), &mut b)?;
                    Ok(u16::from_le_bytes(b))
                };
                return Some((*hash, read().map_err(|e| format!("{e:#}"))));
            }
            let cell = word_cell(*role)?;
            let mut b = [0; 2];
            Some((
                *hash,
                t.bytes(Addr::Global(cell), &mut b)
                    .map(|_| u16::from_le_bytes(b))
                    .map_err(|e| format!("[{cell:08X}]: {e:#}")),
            ))
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sources(
    ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    image: usize,
    key: FrameGeneration,
    frame: FrameIdentity,
    parity: u32,
    base: u32,
    owner: u64,
    classified: Option<&Classified>,
    source13: Option<&Arc<RevealSamplingInput>>,
    words: &BTreeMap<u32, Result<u16, String>>,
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
    out.insert(0xF807_710A, tail_a4a0(t, image, key, publication));
    out.insert(
        0x0CDE_1598,
        match source13 {
            Some(s) => Source::Image {
                input: s.sampled().clone(),
                dependency: Some(s.dependency().clone()),
            },
            None => Source::Refused("scene13 C042D08 has no CS280 content receipt this frame".into()),
        },
    );
    let word = |hash: u32| -> Result<u16> {
        words
            .get(&hash)
            .with_context(|| format!("{hash:08x} has no semantic word"))?
            .clone()
            .map_err(|e| anyhow::anyhow!("{e}"))
    };
    let mut cpu_blocks: Vec<(u32, Result<Vec<u8>>)> = Vec::new();
    let mut extras = Vec::new();
    for (hash, role) in ROLES {
        let source = match role {
            Role::Wrapper { cell, .. } => match wrapper_view(t, image, cell, publication) {
                Ok(input) => Source::Scene(input),
                Err(e) => Source::Refused(format!("{e:#}")),
            },
            Role::CascadeColor { .. } | Role::CascadeDepth { .. } => {
                cascade_bank(t, image, parity, role, publication)
            }
            Role::Stencil => stencil(t, image, publication),
            Role::Water { semantic } => match word(hash) {
                Ok(0) => Source::Refused(format!("{hash:08x} water word is zero")),
                Ok(_) => crate::native_mainview::ptx_tint::water_scene_texture(&m, tls, semantic)
                    .and_then(|texture| sampled_texture(t, image, frame, semantic, texture as u64, false, publication))
                    .unwrap_or_else(|e| Source::Refused(format!("{hash:08x} water scene: {e:#}"))),
                Err(e) => Source::Refused(format!("{e:#}")),
            },
            Role::Mounted { cell, array, .. } => match word(hash) {
                Ok(0) => Source::Refused(format!("{hash:08x} word is 0: stock binds no texture")),
                Ok(_) => mounted(t, image, frame, cell, array, publication)
                    .unwrap_or_else(|e| Source::Refused(format!("{e:#}"))),
                Err(e) => Source::Refused(format!("{e:#}")),
            },
            Role::FrameBuffer { .. } => match word(hash) {
                Ok(0) => Source::Refused(format!("{hash:08x} word is 0: stock binds no frame row")),
                Ok(id) => {
                    let key = crate::startup_reader_draws::SlotKey {
                        stage: 0,
                        table: Table::A,
                        slot: id >> 2,
                        dword: 0,
                    };
                    match crate::native_geometry::compute_frame_buffer(&m, tls, image, key) {
                        Ok(Some(b)) => Source::Buffer(b),
                        Ok(None) => Source::Refused(format!("A{} has no native frame row", id >> 2)),
                        Err(e) => Source::Refused(format!("{e:#}")),
                    }
                }
                Err(e) => Source::Refused(format!("{e:#}")),
            },
            Role::Tail => match super::cascade_live::live_scene_storage()
                .and_then(|o| super::cascade_live::tail_slice(t, max_range, o))
            {
                Ok(b) => Source::Buffer(b),
                Err(e) => Source::Refused(format!("{e:#}")),
            },
            Role::Geometry { .. } => match word(hash) {
                Ok(id) if id != 0 => {
                    extras.push((hash, id >> 2));
                    continue;
                }
                Ok(_) => Source::Refused(format!("{hash:08x} word is 0: stock binds no span")),
                Err(e) => Source::Refused(format!("{e:#}")),
            },
            Role::CpuBlock { cell, bytes, .. } => {
                cpu_blocks.push((
                    hash,
                    match word(hash) {
                        Ok(0) => Err(anyhow::anyhow!("{hash:08x} word is 0: stock binds no block")),
                        Ok(_) => (|| {
                            let mut b = vec![0; bytes];
                            t.bytes(Addr::Global(cell), &mut b)?;
                            Ok(b)
                        })(),
                        Err(e) => Err(e),
                    },
                ));
                continue;
            }
            Role::SceneBank { .. } => word(hash)
                .and_then(|id| reveal_bank(&m, image, hash, id >> 2, publication))
                .map(Source::Scene)
                .unwrap_or_else(|e| Source::Refused(format!("{hash:08X} scene bank: {e:#}"))),
            Role::RotatingConstants { .. } => {
                let bytes = word(hash).and_then(|id| {
                    ensure!(id != 0, "missing rotating constant semantic {hash:08X}");
                    match hash {
                        0x124C_2194 => crate::native_mainview::reveal_hair(&m, tls, id >> 2, None),
                        0xADED_FF3F => crate::native_mainview::reveal_heightmap(&m, tls, id >> 2),
                        _ => bail!("unknown rotating constants {hash:08X}"),
                    }
                });
                cpu_blocks.push((hash, bytes));
                continue;
            }
            Role::SkinTable { .. } => word(hash)
                .and_then(|id| sampled_skin_table(&m, image, tls, id >> 2).map(Source::Buffer))
                .unwrap_or_else(|e| Source::Refused(format!("B2D1C3BC: {e:#}"))),
            Role::Directional { .. } => word(hash).and_then(|id| {
                let (wrapper, texture) = reveal_directional::select(&m, hash, id >> 2)?;
                let record = m.u64_at(texture.checked_add(0x28).context("directional record overflow")?)? as usize;
                let binding = if let Some(b) = crate::startup_reader_chokes::resolve_binding(image, record)? {
                    b
                } else if wrapper != 0 && let Some(b) = keyed::sampled_wrapper(image, texture, wrapper, record)? {
                    b
                } else {
                    crate::native_geometry::depth_lists::fixed_sampled_as(
                        &m, image, texture, record, vk::ImageViewType::TYPE_2D,
                    )?
                };
                native_image(&binding, texture as u64, publication)
            }).map(Source::Scene).unwrap_or_else(|e| Source::Refused(format!("{hash:08x}: {e:#}"))),
            Role::EyeFlags { .. } => word(hash)
                .and_then(|id| reveal_eye::acquire(&m, image, key, id >> 2))
                .map(|(b, view)| Source::Eye(b, view))
                .unwrap_or_else(|e| Source::Refused(format!("eye flags: {e:#}"))),
            _ => continue,
        };
        out.insert(hash, source);
    }
    if !extras.is_empty() {
        let mut resolved = Vec::new();
        services::with_job_recording(&mut |rec| {
            ensure!(rec.key == Some(key), "reveal geometry recording changed frame");
            for &(hash, slot) in &extras {
                use crate::sched::startup_instance_culling::{model_extra, reveal_geometry_row};
                let result = match hash {
                    0x598E_AD6B => reveal_geometry_row(image, rec, slot),
                    0xE9DA_8713 => model_extra(image, rec, slot),
                    _ => bail!("unknown reveal geometry semantic {hash:08x}"),
                };
                resolved.push((
                    hash,
                    match result {
                        Ok(Some(b)) => Source::Buffer(b),
                        Ok(None) => Source::Refused(format!("{hash:08x} slot {slot} has no matching geometry span")),
                        Err(e) => Source::Refused(format!("{e:#}")),
                    },
                ));
            }
            Ok(())
        })?;
        out.extend(resolved);
    }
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
    rows.extend(cpu_blocks);
    let quad_count = classified.map(|c| c.quads.count()).unwrap_or(0);
    let (_, ring) = crate::native_mainview::job::services(ctx).context("MV-09 reveal ring")?;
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
type StageLinks = BTreeMap<String, (Table, u16, Option<u32>)>;

/// The link tables include the entire technique's slots. Only the descriptors
/// actually consumed by this transformed variation are prerequisites. The
/// direct sampled path belongs to the scene 13 adapter, outside the table.
fn consumed_links(mut links: Vec<StageLinks>, paths: &[BTreeSet<String>]) -> Result<Vec<StageLinks>> {
    ensure!(links.len() == paths.len(), "reveal stage/reflection count mismatch");
    let sampled = shadow::reveal_adapter::sampled_path().key();
    let mut missing = Vec::new();
    for (i, (stage, selected)) in links.iter_mut().zip(paths).enumerate() {
        for path in selected {
            if path != &sampled && !stage.contains_key(path) {
                missing.push(format!("CS{} {path}", 137 + i));
            }
        }
        stage.retain(|path, _| path != &sampled && selected.contains(path));
    }
    ensure!(missing.is_empty(), "reveal reflected descriptors without links: {missing:?}");
    Ok(links)
}

/// A role with an engine id cell must name the linked slot (`word >> 2`), as cascade_live
/// cross-checks `Word::Global`.
fn unresolved(
    links: &[BTreeMap<String, (Table, u16, Option<u32>)>],
    sources: &BTreeMap<u32, Source>,
    words: &BTreeMap<u32, Result<u16, String>>,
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
                    Some(r) => match words.get(h) {
                        Some(Ok(0)) if r == Role::Planes => Some(format!(
                            "{h:08x}: owner+A4 is zero, previous plane slot required"
                        )),
                        Some(Err(e)) if r == Role::Planes => Some(format!("{h:08x}: owner+A4 unavailable: {e}")),
                        Some(Ok(w)) if *w != 0 && w >> 2 != *slot => Some(format!(
                            "{h:08x} {r:?}: engine word {w:#x} is not linked slot {slot}"
                        )),
                        _ => match r {
                            Role::Owned(_) | Role::Planes | Role::Scalar => None,
                            _ => match sources.get(h) {
                                Some(Source::Refused(why)) => Some(format!("{h:08x}: {why}")),
                                Some(_) => None,
                                None => Some(format!("{h:08x} not resolved")),
                            },
                        },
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

/// A sampled image descriptor of a mounted sample (2D or 2D array, never storage).
pub(super) fn mounted_resource(binding: &NativeBinding, kind: &DescKind) -> Result<Resource> {
    let NativeBinding::Image { view, format, range, .. } = binding else {
        bail!("mounted sample is a buffer")
    };
    let DescKind::SampledImage {
        dim: ImageDim::D2,
        arrayed,
        ms: false,
        comp,
    } = *kind
    else {
        bail!("mounted sample reflected as {kind:?}")
    };
    Ok(Resource::Image {
        info: vk::DescriptorImageInfo::default()
            .image_view(*view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
        format: *format,
        comp,
        dim: ImageDim::D2,
        arrayed,
        multisampled: false,
        storage: false,
        mip_count: range.level_count,
    })
}

#[allow(clippy::too_many_arguments)]
// The packet validates the typed eye view before dispatch_signature can
// specialize other bindings. Seed the linked read on the first lowering.
fn reveal_hints(links: &StageLinks) -> sv_shader::reflect::ReflectOptions {
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    let eye = sv_shader::ResourcePath::user(2, 0x50).key();
    if matches!(links.get(&eye), Some((Table::A, _, Some(0x7216_1051)))) {
        hints.comp_hints.insert(eye, sv_shader::Comp::Uint);
    }
    hints
}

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
                    Source::Scene(input) => {
                        let (resource, storage) = super::cascade_live::image_resource(input, &d.kind)?;
                        ensure!(
                            !storage && !d.writable,
                            "{hash:08x} {role:?} scene input reflected as {:?} writable={}",
                            d.kind,
                            d.writable
                        );
                        bindings.push(Binding {
                            resource,
                            lease: input.lease.clone(),
                            binding: d.binding,
                            source: d.source.clone(),
                        });
                        uses.push(InputUse::SceneImage {
                            path: d.source.clone(),
                            image: input.clone(),
                            hash,
                            storage: false,
                            write: false,
                        });
                    }
                    Source::Eye(buffer, view) => {
                        ensure!(hash == 0x7216_1051 && d.source == sv_shader::ResourcePath::user(2, 0x50)
                            && matches!(d.kind, DescKind::TexelBuffer { storage: false, comp: sv_shader::Comp::Uint }) && !d.writable,
                            "unexpected eye flag descriptor {d:?}");
                        bindings.push(Binding {
                            resource: Resource::Texel {
                                view: *view, format: vk::Format::R32_UINT, comp: sv_shader::Comp::Uint,
                                components: 1, storage: false,
                            },
                            lease: buffer.lease.clone(), binding: d.binding, source: d.source.clone(),
                        });
                        uses.push(InputUse::Eye { path: d.source.clone(), buffer: buffer.clone(), view: *view });
                    }
                    Source::Buffer(buffer) => {
                        ensure!(
                            d.kind == DescKind::StorageBuffer && !d.writable,
                            "{hash:08x} {role:?} bound as {:?} writable={}",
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
                    Source::Mounted { sample, binding } => {
                        ensure!(!d.writable, "{hash:08x} mounted texture reflected writable");
                        let NativeBinding::Image { lease, .. } = binding else {
                            bail!("{hash:08x} mounted texture is a buffer")
                        };
                        bindings.push(Binding {
                            resource: mounted_resource(binding, &d.kind)?,
                            lease: lease.clone(),
                            binding: d.binding,
                            source: d.source.clone(),
                        });
                        uses.push(InputUse::MountedSample {
                            path: d.source.clone(),
                            sample: sample.clone(),
                        });
                    }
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
pub(super) fn strides(t: &dyn TitleRead, image: usize, owner: u64) -> BTreeMap<u32, Result<u32, String>> {
    let mut out = BTreeMap::new();
    // 668CBC76: native SCENE_STORAGE words (cascade_live SCENE_STORAGE_STRIDE);
    // E9DA8713: the mode-two geometry extra span stride (geometry_views `extra`).
    // Acquired views verify BF6DFA0 as R32_UINT and the selected
    // C37C600 skin row as 2047 records of 32 bytes (02992389).
    out.insert(0x7216_1051, Ok(4));
    out.insert(0xB2D1_C3BC, Ok(32));
    out.insert(0x668C_BC76, Ok(4));
    out.insert(0xE9DA_8713, Ok(48));
    out.insert(0x598E_AD6B, Ok(32));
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
            "MV-09 00227890 ({DECLARE_SITE:08X}): owner+0x28 list (133), BE85BF0 (133), packed \
             companion (133), BE85BA8+0x10 (131), TemporalReconstructionInputReference08 (129), \
             owner+0x18 (134): native owners record their barriers; {declared}"
        )
    });
}

/// MV-09 `AsyncReveal` arm: 0643D350 natively. Returns the number of recorded dispatches.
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
    let (max_range, shader_features) = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("reveal renderer")?;
        (u64::from(
            unsafe { pool.owner.instance.get_physical_device_properties(pool.physical) }
                .limits
                .max_storage_buffer_range,
        ), pool.enabled_shader_features)
    };
    // Collect every prerequisite before refusing (AGENTS: report missing slots together).
    let mut missing = Vec::new();
    let classified = take_classified(key, frame).map_err(|e| missing.push(format!("classifier: {e:#}"))).ok();
    let source13 = scene13(key, frame).map_err(|e| missing.push(format!("{e:#}"))).ok();
    let mut words = semantic_words(t);
    // 0643D41A..0643D44B. A zero semantic word skips the entire upload,
    // whereas a nonzero word and zero byte count actively clear that slot.
    let mut plane_word = [0; 2];
    words.insert(0x277A_0A74, t.bytes(Addr::Ptr(owner + 0xA4), &mut plane_word)
        .map(|()| u16::from_le_bytes(plane_word)).map_err(|e| format!("{e:#}")));
    let (mut sources, scalars) = sources(
        ctx,
        t,
        image,
        key,
        frame,
        parity,
        base,
        owner,
        classified.as_ref(),
        source13.as_ref(),
        &words,
        max_range,
    )?;
    let db = crate::startup_post_services::effect_readiness(RENDERING_EFFECT)?;
    let links = (0..REVEAL_SLOTS as usize)
        .map(|i| super::cascade_live::linked_stage_paths(&db, image, RENDERING_EFFECT, u16::from(selector), i))
        .collect::<Result<Vec<_>>>()?;
    let reflected = shadow::reveal_paths::selected(&db, u16::from(selector), shader_features)?;
    let links = consumed_links(links, &reflected)?;
    missing.extend(unresolved(&links, &sources, &words));
    let quad_count = classified.as_ref().map(|c| c.quads.count());
    let owner_async = t.u8(Addr::Ptr(owner + title::CLASSIFIER_ASYNC)).map_err(|e| format!("{e:#}"));
    let owner_ray = t.u8(Addr::Ptr(owner + 0x124)).map_err(|e| format!("{e:#}"));
    let word_log: Vec<String> = words
        .iter()
        .map(|(h, w)| match w {
            Ok(w) => format!("{h:08x}={w:#x}"),
            Err(e) => format!("{h:08x}:{e}"),
        })
        .collect();
    super::log_once("mv16-reveal-inputs", || {
        format!(
            "MV-09 0643D350 selector={selector} owner={owner:#x} owner+0x108={owner_async:?} \
             owner[0x124]={owner_ray:?} quads={quad_count:?} key={key:?} words={word_log:?} missing={missing:?}"
        )
    });
    ensure!(
        missing.is_empty(),
        "MV-09 DispatchShadowRevealTiles ({REVEAL_SITE:08X}) refused, not recorded: {missing:?}"
    );
    let (c, source13) = (
        classified.context("classifier checked above")?,
        source13.context("scene13 checked above")?,
    );
    // 0092F9B0 selects White2d only when the auxiliary depth wrapper is absent.
    // Keep the classifier's ordinary colour view. The reveal also uses Dref.
    reveal_white::prepare(t, image, key, &links, &mut sources)?;
    let plan = dispatch_plan(c.quads.count())?;
    let strides = strides(t, image, owner);
    let publication = NonZeroU64::new(frame.publication).context("zero frame publication")?;
    let primary = c.primary.image.clone();
    let companion = match sources.get(&0x9982_2A87) {
        Some(Source::Image { input, .. }) => input.clone(),
        _ => bail!("packed companion checked above"),
    };
    let sampled_primary = shadow_alias(image, 71, &primary)
        .context("BE85BE8 sampled alias of the BF0 backing")?;
    let (prepared, family) = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("reveal renderer")?;
        let mounted = NonZeroU64::new(Arc::as_ptr(&db) as u64).context("mounted publication")?;
        ensure!(plan.len() == scalars.len(), "reveal scalar count does not match the dispatch plan");
        // Resolve title state, TLS, leases and scalar uploads on the render
        // thread. Only immutable preparation can overlap. Recording stays
        // on this command segment in 0643D350 order.
        let instance = &pool.owner.instance;
        let physical = pool.physical;
        let device = &pool.device;
        let features = &pool.core_features;
        let shader_features = pool.enabled_shader_features;
        let start = std::time::Instant::now();
        let passes = ordered_preparation(plan.len(), |i| {
            let d = &plan[i];
            let stage = &links[d.slot.index() as usize];
            PreparedCompute::prepare_reveal(
                DeviceInputs { instance, physical, device, features, shader_features },
                &db,
                mounted,
                d.slot,
                u16::from(selector),
                frame,
                source13.clone(),
                &reveal_hints(stage),
                |lowered| packet(d.ordinal, lowered, stage, &sources, &scalars[i], &c.owner, &c.quads, &strides),
            )
            .with_context(|| format!("CS{} selector={selector}", d.ordinal))
        })?;
        super::log_once("reveal-preparation", || format!("MV-09 prepared {} reveal passes in {:?}", passes.len(), start.elapsed()));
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
        ensure!(rec.key == Some(key), "MV-09 recording changed before the reveal");
        let reveal = prepared.take().context("reveal recorded twice")?;
        let produced = produced.take().context("classifier receipt consumed twice")?;
        // SAFETY: frame-owned range 71 compute segment outside rendering on the renderer
        // family; every input was resolved above and the arguments receipt is this frame's.
        result = Some(unsafe { reveal.record(rec, image, produced, family) }?);
        Ok(())
    })?;
    let result = result.context("reveal not recorded")?;
    let commands = result.commands.get();
    super::log_once("mv16-reveal-recorded", || {
        format!(
            "MV-09 CS137..154 recorded {commands} indirect dispatches (args owner+0x10 at 32*i, quads={}) \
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
    use super::title::fake::FakeTitle;

    #[test]
    fn reveal_eye_hint_requires_the_linked_read_and_both_strides() {
        let eye = sv_shader::ResourcePath::user(2, 0x50).key();
        let mut links = StageLinks::new();
        links.insert(eye.clone(), (Table::A, 490, Some(0x7216_1051)));
        assert_eq!(reveal_hints(&links).comp_hints.get(&eye), Some(&sv_shader::Comp::Uint));
        links.insert(eye.clone(), (Table::A, 490, Some(0xB2D1_C3BC)));
        assert!(reveal_hints(&links).comp_hints.is_empty());
        links.insert(eye, (Table::B, 490, Some(0x7216_1051)));
        assert!(reveal_hints(&links).comp_hints.is_empty());
        let values = strides(&FakeTitle::default(), 0, 0);
        assert_eq!(values[&0x7216_1051], Ok(4));
        assert_eq!(values[&0xB2D1_C3BC], Ok(32));
    }

    fn a4a0_fixture() -> (FakeTitle, A4a0Scene, Cs280Write) {
        let mut t = FakeTitle::default();
        t.put_u64(Addr::Global(A4A0_CELL), 0x1000);
        t.put_u64(Addr::Global(A4A0_STORAGE_CELL), 0x2000);
        // No mapping for 0x1008. Reading through the native token must fail.
        let primary = SceneTargetHit {
            index: 20,
            generation: 4,
            resource_publication: NonZeroU64::new(8).unwrap(),
            companion: false,
            input: ImageInput {
                engine_backing: 0x1000,
                publication: NonZeroU64::MIN,
                image: vk::Image::from_raw(1),
                view: vk::ImageView::from_raw(2),
                format: vk::Format::R32_SFLOAT,
                usage: vk::ImageUsageFlags::SAMPLED,
                range: vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
                total_mips: 1,
                total_layers: 1,
                backing_extent: [64, 64],
                lease: Arc::new(()),
            },
        };
        let mut storage = primary.clone();
        storage.companion = true;
        storage.input.engine_backing = 0x2000;
        storage.input.view = vk::ImageView::from_raw(3);
        storage.input.usage = vk::ImageUsageFlags::STORAGE;
        let w = Cs280Write {
            cell: A4A0_STORAGE_CELL,
            hash: Some(0x82C3_5A4D),
            image: storage.input.image,
            view: storage.input.view,
            range: storage.input.range,
            lease: storage.input.lease.clone(),
        };
        (t, A4a0Scene { primary, storage }, w)
    }

    fn a4a0_join(t: &FakeTitle, scene: &A4a0Scene, w: &Cs280Write) -> Result<(u64, Option<A4a0Scene>)> {
        a4a0_written(t, w, NonZeroU64::MIN, |token, _| Ok(match token {
            0x1000 => Some(scene.primary.clone()),
            0x2000 => Some(scene.storage.clone()),
            _ => None,
        }))
    }

    #[test]
    fn a4a0_native_write_requires_the_actual_companion_and_lease() {
        let (t, scene, mut w) = a4a0_fixture();
        let (backing, saved) = a4a0_join(&t, &scene, &w).unwrap();
        assert_eq!(backing, scene.primary.input.engine_backing);
        assert!(saved.is_some());
        let changes: [fn(&mut A4a0Scene); 8] = [
            |s: &mut A4a0Scene| s.primary.companion = true,
            |s: &mut A4a0Scene| s.storage.companion = false,
            |s: &mut A4a0Scene| s.storage.index += 1,
            |s: &mut A4a0Scene| s.storage.generation += 1,
            |s: &mut A4a0Scene| s.storage.resource_publication = NonZeroU64::MIN,
            |s: &mut A4a0Scene| s.primary.input.lease = Arc::new(()),
            |s: &mut A4a0Scene| s.primary.input.range.base_array_layer += 1,
            |s: &mut A4a0Scene| s.primary.input.image = vk::Image::from_raw(10),
        ];
        for change in changes {
            let mut other = scene.clone();
            change(&mut other);
            assert!(a4a0_join(&t, &other, &w).is_err());
        }
        w.hash = None;
        assert!(a4a0_join(&t, &scene, &w).is_err());
        w.hash = Some(0x82C3_5A4D);
        w.view = scene.primary.input.view;
        assert!(a4a0_join(&t, &scene, &w).is_err());
        w.view = scene.storage.input.view;
        w.range.base_mip_level += 1;
        assert!(a4a0_join(&t, &scene, &w).is_err());
        w.range = scene.storage.input.range;
        w.lease = Arc::new(());
        assert!(a4a0_join(&t, &scene, &w).is_err());
    }

    #[test]
    fn a4a0_reveal_refuses_republished_targets_even_with_reused_handles() {
        let (t, scene, w) = a4a0_fixture();
        let (_, saved) = a4a0_join(&t, &scene, &w).unwrap();
        let check = |current: Option<&A4a0Scene>| check_a4a0_owner(saved.as_ref(), current);
        let mut current = scene.clone();
        current.primary.input.publication = NonZeroU64::new(99).unwrap();
        assert!(check(Some(&current)).is_ok());
        assert!(check(None).is_err());
        for hit in [&mut current.primary, &mut current.storage] {
            hit.generation += 1;
        }
        assert!(check(Some(&current)).is_err());
        let mut current = scene.clone();
        current.primary.resource_publication = NonZeroU64::MIN;
        current.storage.resource_publication = NonZeroU64::MIN;
        assert!(check(Some(&current)).is_err());
        let mut current = scene.clone();
        current.primary.input.lease = Arc::new(());
        current.storage.input.lease = current.primary.input.lease.clone();
        assert!(check(Some(&current)).is_err());
    }

    #[test]
    fn a4a0_only_unregistered_wrappers_use_guest_backing() {
        let (mut t, scene, w) = a4a0_fixture();
        t.put_u64(Addr::Ptr(0x1008), 0x3000);
        let fallback = |t: &FakeTitle| a4a0_written(t, &w, NonZeroU64::MIN, |_, _| Ok(None));
        let (backing, saved) = fallback(&t).unwrap();
        assert_eq!(backing, 0x3000);
        assert!(check_a4a0_owner(saved.as_ref(), None).is_ok());
        assert!(check_a4a0_owner(saved.as_ref(), Some(&scene)).is_err());
        t.put_u64(Addr::Global(A4A0_STORAGE_CELL), 0);
        assert!(a4a0_join(&t, &scene, &w).is_err());
        t.put_u64(Addr::Ptr(0x1008), 0);
        assert!(fallback(&t).is_err());
    }

    #[test]
    fn parallel_preparation_returns_title_order_and_first_failure() -> Result<()> {
        let passes = ordered_preparation(18, |i| Ok(137 + i))?;
        assert_eq!(passes, (137..155).collect::<Vec<_>>());
        let err = ordered_preparation(18, |i| {
            ensure!(i != 5 && i != 6, "failure {i}");
            Ok(i)
        }).unwrap_err();
        assert_eq!(err.to_string(), "failure 5");
        Ok(())
    }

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

    /// Contract Q section 2: every one of the 34 semantics outside contract N's roles.
    #[test]
    fn roles_cover_all_34_contract_q_semantics() {
        const Q: [u32; 34] = [
            0xFE00_AECB, 0x25CD_C3C1, 0x8FDE_7540, 0x819F_BAEC, 0x26AC_6217, 0x4CE9_4B63,
            0xAAB0_CCB1, 0xC596_7399, 0x0CDE_1598, 0xC6F8_AAEE, 0x12A7_C75B, 0x64CD_CF0B,
            0x6E87_25E4, 0x0048_742C, 0xE9DA_8713, 0x598E_AD6B, 0x7216_1051, 0xB2D1_C3BC,
            0x124C_2194, 0xB78C_557C, 0x668C_BC76, 0xA96F_368C, 0xE108_D4E3, 0x7FF6_261C,
            0x36D8_D85F, 0x7826_2FB4, 0x8144_66D0, 0x11C7_55B3, 0x1C19_0CD1, 0x47EC_835D,
            0x9E85_79C5, 0xBB02_FEF2, 0x0165_AF8A, 0x42B2_34AF,
        ];
        let mut seen = std::collections::BTreeSet::new();
        for (h, _) in ROLES {
            assert!(seen.insert(h), "{h:08x} listed twice");
        }
        for h in Q {
            assert!(role(h).is_some(), "{h:08x} has no role");
        }
        assert_eq!(ROLES.len(), 12 + Q.len());
        // G-buffers 0..3 and Motion1 through the BindIndexedFrameTexture wrapper cells.
        assert_eq!(role(0xFE00_AECB), Some(Role::Wrapper { cell: 0x0D6F_ABC0, word: 0x0C03_69C2 }));
        assert_eq!(role(0x26AC_6217), Some(Role::Wrapper { cell: 0x0D6F_ABE8, word: 0x0C03_69CA }));
        assert_eq!(role(0x4CE9_4B63), Some(Role::Wrapper { cell: 0x0BF1_A428, word: 0x0C03_69D0 }));
        assert_eq!(role(0x0CDE_1598), Some(Role::Scene13Direct));
        assert_eq!(role(0x598E_AD6B), Some(Role::Geometry { word: 0x0BF8_F622 }));
        for (hash, cell) in [
            (0xB2D1_C3BC, 0x0C37_C5EA), (0x124C_2194, 0x0C37_AB04),
            (0xADED_FF3F, 0x0BF6_9600), (0x7826_2FB4, 0x0C03_69E8),
            (0x8144_66D0, 0x0C03_69EC),
        ] {
            assert_eq!(role(hash).and_then(word_cell), Some(cell));
        }
        assert_eq!(CS280_SITE, 0x0315_EA73);
    }

    #[test]
    fn reveal_prerequisites_are_variation_local_and_cannot_drop_unlinked_reads() {
        let all = BTreeMap::from([
            ("used".to_owned(), (Table::A, 4, Some(0x277A_0A74))),
            ("sibling".to_owned(), (Table::B, 8, None)),
        ]);
        let scene = shadow::reveal_adapter::sampled_path().key();
        let paths = [BTreeSet::from(["used".to_owned(), scene]), BTreeSet::from(["sibling".to_owned()])];
        let stages = consumed_links(vec![all.clone(), all.clone()], &paths).unwrap();
        assert_eq!(stages[0].len(), 1);
        assert!(stages[0].contains_key("used"));
        assert_eq!(stages[1].len(), 1);
        assert!(stages[1].contains_key("sibling"));
        assert!(consumed_links(vec![all.clone()], &paths).is_err());
        assert!(consumed_links(vec![all, BTreeMap::new()], &paths).is_err());
    }

    #[test]
    fn cleared_planes_still_require_the_selected_semantic_word() {
        let planes = 0x277A_0A74;
        let links = [BTreeMap::from([("plane".to_owned(), (Table::A, 5, Some(planes)))])];
        for word in [Ok(0), Ok(24), Err("no read".to_owned())] {
            let words = BTreeMap::from([(planes, word)]);
            assert_eq!(unresolved(&links, &BTreeMap::new(), &words).len(), 1);
            assert!(unresolved(&[BTreeMap::new()], &BTreeMap::new(), &words).is_empty());
        }
        let words = BTreeMap::from([(planes, Ok(20))]);
        assert!(unresolved(&links, &BTreeMap::new(), &words).is_empty());
    }

    #[test]
    fn unresolved_checks_engine_word_against_the_linked_slot() {
        let mut stage = BTreeMap::new();
        stage.insert("g".to_owned(), (Table::B, 5, Some(0xFE00_AECB)));
        let mut sources = BTreeMap::new();
        sources.insert(0xFE00_AECB, Source::Refused("unused".into()));
        let mut words = BTreeMap::new();
        words.insert(0xFE00_AECB, Ok((6u16 << 2) | 1));
        let out = unresolved(&[stage.clone()], &sources, &words);
        assert_eq!(out.len(), 1, "{out:?}");
        assert!(out[0].contains("is not linked slot 5"), "{out:?}");
        words.insert(0xFE00_AECB, Ok((5u16 << 2) | 1));
        let out = unresolved(&[stage], &sources, &words);
        assert!(out[0].ends_with("fe00aecb: unused"), "{out:?}");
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
        let out = unresolved(&[stage.clone(), stage], &sources, &BTreeMap::new());
        assert_eq!(out.len(), 6, "{out:?}");
        assert!(out[0].starts_with("CS137 b: f807710a: no receipt"), "{out:?}");
        assert!(out.iter().any(|m| m.starts_with("CS138 c: 12345678 has no native binder")));
        assert!(!out.iter().any(|m| m.contains("bc56297b")));
    }
}
