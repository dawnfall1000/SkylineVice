//! Range 70 rows 88 / 89 / 99 of `MainViewRenderPhase_ExecuteJob` (036A51C6 `0643AA30`,
//! 036A51D5 `0643B3A0`, 036A7BC9 `0643BEE0`), captured from `cascade_live::record` after the
//! CS121/CS122 clear (briefs P2b section 2, P2c; contracts N sections 4-5, R).
//!
//! * Row 88: the stock `0643AA30` CPU call (`classifier_lights::prepare_row88`).
//! * Row 89: the `0298FF80` / `064398F0` payloads (`shadow_payload::payloads`), then the
//!   `0643B3A0` light arrays and its `owner+0x100 = v169` store
//!   (`classifier_lights::capture_row89`), captured at their stock positions.
//! * Row 99: CS123 (`0643B3A0`'s dispatch) and CS124..CS130 (`0643BEE0`) recorded back to back
//!   through one `PreparedClassification::record` (one `ArgumentsProduced` generation), then
//!   published to the MV-16 reveal (`cascade_reveal_live::publish_classified`).
//!
//! The six scene views contract N left unmapped (`164D0223 D9865C25 84DC94B9 CCDE6F6C
//! 7FE58838 E34DD70E`) follow brief P2c's table ([`picks`]); conditions are the stock ones
//! (0643B3A0:305/359-369, 0643BEE0:244/322-335). Every failure is collected and reported
//! together; no partial classification is recorded or published.
use super::cascade_record::{
    self as shadow, ArgumentsInitialized, BindingPacket, ClassificationSelection, ClassifierOwner,
    DeviceInputs, ImageInput, InitializedImage, InputUse, MountedSample, PreparedClassification,
    PreparedCompute, QuadUpload, RingTexelView, ShadowProgram, WrittenDependency,
};
use super::cascade_reveal_live::{self as reveal, Source as RevealSource};
use super::classifier_lights::{self as lights, ClassifierLights, Row88};
use super::interface::FrameIdentity;
use super::shadow_arguments::ClassifierKernel;
use super::shadow_payload::ShadowPayloads;
use super::title::{self, Addr, TitleRead};
use crate::{
    native_mainview::services,
    startup_deferred_tiled_vk::{Binding, Resource},
    startup_native_pass_slots as slots,
    startup_reader_chokes::NativeBinding,
    startup_reader_draws::Table,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, Handle};
use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::sync::Arc;
use sv_frame::FrameGeneration;
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::{BindTables, Bound, FrameRing, RingSlice, Route, SlotClass, publish_transient};
use sv_prim::startup_default_cells::DefaultKind;
use sv_shader::{Comp, DescKind, ResourcePath};

const CLASSIFY_EFFECT: &str = "cascadeshadows_classify";
/// `0643B3A0` / `0643BEE0` technique byte (`movzx [rdi+0x84]`, pass record `B + k`).
const TECHNIQUE_SELECTOR: u64 = 0x84;
/// `owner[270]`: with `g_retailSceneTailTextureA4C0 != 0` gates CCDE6F6C / 7FE58838.
const OWNER_A4C0_ENABLE: u64 = 270;
pub(super) const ROW88_SITE: u32 = 0x036A_51C6;
pub(super) const ROW89_SITE: u32 = 0x036A_51D5;
pub(super) const ROW99_SITE: u32 = 0x036A_7BC9;

/// `ymmword_BF00008.m256_f32[4]`: the wrapper qword `0643B3A0:361` reads (`+8` object,
/// `+0x28` view record).
const BF00008_WRAPPER: u32 = 0x0BF0_0018;
/// `byte_BF032F6`, `xmmword_E676600` (low qword) and `qword_C2FD0A0` (0643B3A0:359-365).
const BF032F6_FLAG: u32 = 0x0BF0_32F6;
const E676600_MASK: u32 = 0x0E67_6600;
const C2FD0A0_MASK: u32 = 0x0C2F_D0A0;
/// `xmmword_BF0E628` (low qword: wrapper, 0643BEE0:322).
const BF0E628_WRAPPER: u32 = 0x0BF0_E628;

fn second_tile_cell() -> u32 {
    sv_core::sym!("g_retailSceneSecondTileTarget") as u32
}
fn a4c0_cell() -> u32 {
    sv_core::sym!("g_retailSceneTailTextureA4C0") as u32
}
fn a4d0_companion_cell() -> u32 {
    sv_core::sym!("g_retailSceneTailTextureA4D0Companion") as u32
}
fn motion0_cell() -> u32 {
    sv_core::sym!("TemporalReconstructionInputReference28") as u32
}

pub(super) const H_CONSTANTS: u32 = 0x482B_FEAF;
pub(super) const H_CASCADE_BLOCK: u32 = 0x37F2_F968;
pub(super) const H_PLANES: u32 = 0x277A_0A74;
pub(super) const H_TAIL_A4A0: u32 = 0xF807_710A;
pub(super) const H_SECOND_TILE: u32 = 0x164D_0223;
pub(super) const H_BF00008: u32 = 0xD986_5C25;
pub(super) const H_MOTION0: u32 = 0x84DC_94B9;
pub(super) const H_A4C0: u32 = 0xCCDE_6F6C;
pub(super) const H_A4D0_COMPANION: u32 = 0x7FE5_8838;
pub(super) const H_BF0E628: u32 = 0xE34D_D70E;
pub(super) const H_STORE_F937: u32 = 0xF937_ECB3;
const H_LIGHT_ROW: u32 = 0x8B4F_7D5F;
const H_AUX_CONSTANTS: u32 = 0x3BA9_CBF7;
// 0252BFFB builds class-zero words from the array at 09E1B0D0.
const FULL_MASK: u32 = 0xC98A_8B9B;
const CLUSTER_DEPTH: u32 = 0x512C_3DD2;
const OWNER_DEPTH: u32 = 0x1A24_A439;
const OWNER_DEPTH_GATE: u32 = 0x0BED_0A60;

fn inherited_sample(
    hash: u32,
    ordinal: u32,
    table: Table,
    path: &ResourcePath,
    kind: &DescKind,
) -> Result<()> {
    let (root, offset, expected) = match (ordinal, hash) {
        (124, FULL_MASK) => (4, 0x90, Comp::Uint),
        (124, CLUSTER_DEPTH) => (4, 0xd0, Comp::Float),
        (123, OWNER_DEPTH) => (0, 0x3a0, Comp::Float),
        (124, OWNER_DEPTH) => (2, 0x3a0, Comp::Float),
        _ => bail!("unknown CS{ordinal} inherited classifier image {hash:08X}"),
    };
    ensure!(table == Table::B && *path == ResourcePath::user(root, offset)
        && matches!(kind, DescKind::SampledImage { dim: sv_shader::ImageDim::D2, arrayed: false,
            ms: false, comp } if *comp == expected),
        "CS{ordinal} {hash:08X} unexpected inherited sample {table:?} {path:?} {kind:?}");
    Ok(())
}

fn aux_binding(t: &dyn TitleRead, max_range: u64) -> Result<(u16, Vec<u8>)> {
    let aux = t.u64(Addr::Global(title::AUX_ROOT_CELL))?;
    let bytes = super::cascade_live::aux_constants(t, aux, max_range)?;
    let mut id = [0; 2];
    t.bytes(Addr::Ptr(aux + 0x33c), &mut id)?;
    Ok((u16::from_le_bytes(id), bytes))
}

pub(super) const H_DIRECTIONAL: u32 = 0x1165_4DA0;
pub(super) const H_LIGHT_RECORDS: u32 = 0x738C_9838;
/// No engine semantic: the cs124_n1 remap binding (only for its `buffer_stride_N`).
const REMAP_KEY: u32 = 0;

/// Owner semantic words (u16 at owner+offset) of contract N section 3 that 0643B3A0 /
/// 0643BEE0 read; stock binds a slot only when its word is nonzero.
const H_EMPTY_AUX: u32 = 0xB6B5_539D;
const OWNER_WORDS: [(u32, u64); 20] = [
    (H_EMPTY_AUX, 0x7E),
    (0x7BBD_A276, 0x6A),
    (0xD539_CE53, 0x6E),
    (0xDBF6_3774, 0x70),
    (0xC60D_A90E, 0x72),
    (H_DIRECTIONAL, 0x74),
    (OWNER_DEPTH, 0x8A), // 02996703 lookup, 0299671A store
    (H_SECOND_TILE, 0x8C),
    (H_BF00008, 0x94),
    (H_MOTION0, 0x96),
    (H_TAIL_A4A0, 0x98),
    (H_A4C0, 0x9A),
    (H_A4D0_COMPANION, 0x9C),
    (H_CASCADE_BLOCK, 0x9E),
    (H_CONSTANTS, 0xA2),
    (H_PLANES, 0xA4),
    (H_BF0E628, 0xA8),
    (0x5D60_8F34, 0xAA),
    (lights::BOUNDS_ID, lights::OWNER_BOUNDS_WORD),
    (lights::MASK_ID, lights::OWNER_MASK_WORD),
];

/// 0092FD94 / 00930423 gate both publications. 0092FF32 / 009305BA
/// read owner+8A, then 0092FF3F / 009305C7 select the same BF1A470
/// primary as CS2712. Reuse its frame-checked lease only on that path.
fn owner_depth(t: &dyn TitleRead, owner: u64, sources: &BTreeMap<u32, Src>) -> Result<Src> {
    ensure!(t.u64(Addr::Global(OWNER_DEPTH_GATE))? != 0, "1A24A439 disabled by BED0A60");
    let selected = t.u64(Addr::Global(title::CLASSIFIER_OWNER_CELL))?;
    ensure!(selected != 0 && selected == owner, "1A24A439 owner {selected:#x} differs from {owner:#x}");
    sources.get(&CLUSTER_DEPTH).cloned().context("missing CS2712 scene 19 primary")
}

/// ClassifierOwner fields bound by semantic (contract N section 3 owner words).
const OWNED: [(u32, u32); 5] = [
    (0x7BBD_A276, 0x28),
    (0xD539_CE53, 0x18),
    (0xDBF6_3774, 0x40),
    (0xC60D_A90E, 0x58),
    (0x5D60_8F34, 0x48),
];

fn owned(hash: u32) -> Option<u32> {
    OWNED.iter().find(|(h, _)| *h == hash).map(|(_, f)| *f)
}

// ------------------------------------------------------------------ stock rows

/// What rows 88 and 89 captured, in stock order, for row 99.
pub(super) struct Captured<A, B, C> {
    pub row88: Result<A>,
    pub payloads: Result<B>,
    pub lights: Result<C>,
}

/// Stock order of 036A51C6 / 036A51D5 / 036A7BC9: row 88, then row 89's `0298FF80` /
/// `064398F0` payloads before its light arrays and `owner+0x100` store, then row 99. A CPU
/// row failure is carried to row 99 (which reports it with every other missing input); the
/// next row still runs, as stock does.
pub(super) fn run_rows<A, B, C>(
    row88: impl FnOnce() -> Result<A>,
    payloads: impl FnOnce() -> Result<B>,
    lights: impl FnOnce() -> Result<C>,
) -> Captured<A, B, C> {
    let row88 = row88();
    let payloads = payloads();
    let lights = lights();
    Captured {
        row88,
        payloads,
        lights,
    }
}

/// 064398F0 publishes the graphics F record before 0643A434. CS2705 inherits it
/// even if classification cannot run. Keep CS123 on that same immutable slice.
fn publish_reveal(
    tables: &mut BindTables,
    ring: &mut FrameRing,
    id: u16,
    bytes: &[u8; super::shadow_payload::REVEAL_CONSTANT_BYTES],
) -> Result<RingSlice> {
    ensure!(id != 0, "word_BE85DC4 is 0: stock does not publish 37F2F968 (CS123 keeps the previous record)");
    let token = publish_transient(tables, Route::GraphicsOnly, ring, id, bytes)?
        .context("37F2F968 publication returned no token")?;
    let Some(Bound::Transient(bound)) = tables.gfx.get(SlotClass::C3, usize::from(id >> 2)) else {
        bail!("37F2F968 slot {id:#x} is not a graphics transient");
    };
    let slice = bound.slice.ring().context("37F2F968 is not ring-backed")?;
    ensure!(slice.generation == token.generation(), "37F2F968 generation changed");
    Ok(slice.clone())
}

/// Owned by one job's bind tables until the material dispatches return.
pub(crate) struct PendingClassification {
    image: usize,
    key: FrameGeneration,
    parity: u32,
    base: u32,
    owner: u64,
    empty_word: Option<u16>,
    rows: Captured<Row88, (ShadowPayloads, Result<RingSlice>), ClassifierLights>,
}

/// Rows 88/89 publish the shared F block before CS2705 needs it.
pub(super) fn capture(
    ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    image: usize,
    parity: u32,
    base: u32,
    owner: u64,
    empty_word: Option<u16>,
) -> Result<()> {
    let key = super::cascade_live::active_frame()?;
    let captured = run_rows(
        || lights::prepare_row88(image, owner),
        || {
            let aux = t.u64(Addr::Global(title::AUX_ROOT_CELL))?;
            let p = super::shadow_payload::payloads(t, image, owner, aux)?;
            let block = (|| -> Result<RingSlice> {
                let key = super::cascade_live::active_frame()?;
                let (binds, ring) = crate::native_mainview::job::services(ctx).context("MV-08 reveal ring")?;
                ring.enter_frame(key);
                let slice = publish_reveal(&mut binds.tables, &mut ring.ring, p.reveal_slot, &p.reveal_constants)?;
                ring.flush()?;
                Ok(slice)
            })();
            Ok((p, block))
        },
        || lights::capture_row89(image, owner),
    );
    let (binds, _) = crate::native_mainview::job::services(ctx).context("MV-08 classifier capture")?;
    binds.classification = Some(Box::new(PendingClassification {
        image, key, parity, base, owner, empty_word, rows: captured,
    }));
    Ok(())
}

pub(crate) fn finish_classification(
    ctx: &mut JobCtx<'_>,
    image: usize,
    mask: Option<(usize, NativeBinding)>,
) -> Result<()> {
    let (binds, _) = crate::native_mainview::job::services(ctx).context("MV-08 classifier tail")?;
    let Some(capture) = binds.classification.take() else { return Ok(()) };
    let pending = *capture;
    ensure!(pending.image == image && pending.key == super::cascade_live::active_frame()?,
        "MV-08 classifier frame changed between rows 89 and 99");
    let title = title::LiveTitle { image };
    // Preserve independent ready work if preparation is incomplete. Once
    // recording begins, command and synchronization failures must propagate.
    match row99(ctx, &title, image, pending.parity, pending.base, pending.owner, pending.empty_word, pending.rows, mask) {
        Ok(record) => record().map(|_| ()),
        Err(e) => {
            super::log_once("mv08-classifier-omitted", || format!("MV-08 row 99 omitted: {e:#}"));
            Ok(())
        }
    }
}

// ------------------------------------------------------------------ the six views

/// How stock selects one of the six scene views (brief P2c table).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ViewPick {
    /// `*(*(*cell + 8) + 0x28)`; `scene` = the native `SCENE_TARGETS` owner whose primary
    /// the cell publishes (identity join), `None` = record registry / keyed wrapper only.
    Wrapper { cell: u32, scene: Option<usize> },
    /// The engine default slot (`*(*cell + 0x28)`), a native default cell.
    Default(DefaultKind),
    /// `[cell]` itself is the storage view object: `SCENE_TARGETS[scene]` companion.
    Storage { cell: u32, scene: usize },
    /// Stock binds nothing this frame (the slot keeps its previous value).
    Unbound(&'static str),
}

const A4C0_GATE_FALSE: &str = "owner[270] && g_retailSceneTailTextureA4C0 is false: stock does not \
     bind this slot (keeps the previous slot value)";

/// 0643B3A0:305 / 0643BEE0:244 `v97 = owner[270] & (A4C0 != 0)`.
pub(super) fn a4c0_enabled(t: &dyn TitleRead, owner: u64) -> Result<bool> {
    Ok(t.u8(Addr::Ptr(owner + OWNER_A4C0_ENABLE))? & 1 != 0 && t.u64(Addr::Global(a4c0_cell()))? != 0)
}

/// 0643B3A0:359-369 (both copies): `(lo64(E676600) & [C2FD0A0]) != 0`, then
/// `byte BF032F6 & 1` and `lo64(E676600) != 0`, else the transparent-black default.
pub(super) fn d9865c25_pick(t: &dyn TitleRead) -> Result<ViewPick> {
    let mask = t.u64(Addr::Global(E676600_MASK))?;
    let image = mask & t.u64(Addr::Global(C2FD0A0_MASK))? != 0
        && t.u8(Addr::Global(BF032F6_FLAG))? & 1 != 0
        && mask != 0;
    Ok(if image {
        ViewPick::Wrapper {
            cell: BF00008_WRAPPER,
            scene: None,
        }
    } else {
        ViewPick::Default(DefaultKind::TransparentBlack2d)
    })
}

/// 0643BEE0:322-335: `[BF0E628] && [[BF0E628]+8]`, else the black-opaque default.
pub(super) fn e34dd70e_pick(t: &dyn TitleRead) -> Result<ViewPick> {
    let wrapper = t.u64(Addr::Global(BF0E628_WRAPPER))?;
    Ok(if wrapper != 0 && t.u64(Addr::Ptr(wrapper + 8))? != 0 {
        ViewPick::Wrapper {
            cell: BF0E628_WRAPPER,
            scene: None,
        }
    } else {
        ViewPick::Default(DefaultKind::BlackOpaque2d)
    })
}

/// The six semantics of brief P2c in table order.
pub(super) fn picks(t: &dyn TitleRead, owner: u64) -> Result<[(u32, ViewPick); 6]> {
    let gate = a4c0_enabled(t, owner)?;
    Ok([
        (
            H_SECOND_TILE,
            ViewPick::Wrapper {
                cell: second_tile_cell(),
                scene: Some(20),
            },
        ),
        (H_BF00008, d9865c25_pick(t)?),
        (
            H_MOTION0,
            ViewPick::Wrapper {
                cell: motion0_cell(),
                scene: None,
            },
        ),
        (
            H_A4C0,
            if gate {
                ViewPick::Wrapper {
                    cell: a4c0_cell(),
                    scene: Some(24),
                }
            } else {
                ViewPick::Unbound(A4C0_GATE_FALSE)
            },
        ),
        (
            H_A4D0_COMPANION,
            if gate {
                ViewPick::Storage {
                    cell: a4d0_companion_cell(),
                    scene: 25,
                }
            } else {
                ViewPick::Unbound(A4C0_GATE_FALSE)
            },
        ),
        (H_BF0E628, e34dd70e_pick(t)?),
    ])
}

/// One resolved classifier input, or the named reason it is not.
#[derive(Clone)]
enum Src {
    EmptySlot(Table, u16),
    EmptyClassifierAux,
    /// Read-only sampled scene input (image tracker admission).
    Scene(ImageInput),
    /// Image with a producer receipt (A4A0), or a written storage view (7FE58838, F937ECB3)
    /// whose admission the lowered SPIR-V decides (write-only needs no producer).
    Image {
        input: ImageInput,
        dependency: Option<Arc<WrittenDependency>>,
    },
    Buffer(crate::startup_reader_draws::BufferSlice),
    Feedback(crate::startup_reader_draws::BufferSlice, vk::BufferView, super::cascade_record::FeedbackTarget),
    Mounted {
        sample: MountedSample,
        binding: NativeBinding,
    },
    Ring(RingSlice),
    /// A CS123 light array: raw ring bytes and, if the device supports the format as a
    /// uniform texel buffer, its typed view.
    Lights {
        slice: RingSlice,
        texel: Result<Arc<RingTexelView>, String>,
        comp: Comp,
        components: u8,
    },
    Refused(String),
}

impl From<RevealSource> for Src {
    fn from(s: RevealSource) -> Self {
        match s {
            RevealSource::Image { input, dependency } => Src::Image { input, dependency },
            RevealSource::Scene(input) => Src::Scene(input),
            RevealSource::Eye(..) => Src::Refused("eye flags belong to reveal only".into()),
            RevealSource::Buffer(b) => Src::Buffer(b),
            RevealSource::Mounted { sample, binding } => Src::Mounted { sample, binding },
            RevealSource::Ring(r) => Src::Ring(r),
            RevealSource::Refused(why) => Src::Refused(why),
        }
    }
}

/// Resolve one pick. Scene-target cells join by identity first (the cell holds the native
/// publication); otherwise the shared reveal resolver (record registry, keyed wrapper, then
/// scene-target identity).
fn resolve_pick(t: &dyn TitleRead, image: usize, pick: ViewPick, publication: NonZeroU64) -> Src {
    let resolved = (|| -> Result<Src> {
        Ok(match pick {
            ViewPick::Unbound(why) => Src::Refused(why.to_owned()),
            ViewPick::Wrapper { cell, scene } => {
                if let Some(index) = scene {
                    let value = t.u64(Addr::Global(cell))?;
                    ensure!(value != 0, "[{cell:08X}] null");
                    match reveal::scene_target_view(value, publication)? {
                        Some(hit) if hit.index == index && !hit.companion => return Ok(Src::Scene(hit.input)),
                        Some(hit) => bail!(
                            "[{cell:08X}] = {value:#x} is SCENE_TARGETS[{}] {}, expected SCENE_TARGETS[{index}] primary",
                            hit.index,
                            if hit.companion { "companion" } else { "primary" }
                        ),
                        None => {}
                    }
                }
                Src::Scene(
                    reveal::wrapper_view(t, image, cell, publication)
                        .with_context(|| format!("[{cell:08X}] has no native image"))?,
                )
            }
            ViewPick::Default(kind) => {
                let d = sv_prim::startup_default_cells::resolve_default(image, kind)
                    .with_context(|| format!("{kind:?} default cell has no native image"))?;
                let lease: crate::startup_reader_chokes::Lease = d.image.clone();
                let input = ImageInput {
                    engine_backing: d.backing as u64,
                    publication,
                    image: d.image.image,
                    view: d.view,
                    format: d.format,
                    usage: d.image.usage,
                    range: d.range,
                    total_mips: d.image.mips,
                    total_layers: d.image.layers,
                    backing_extent: [d.image.extent.width, d.image.extent.height],
                    lease,
                };
                input.validate()?;
                Src::Scene(input)
            }
            ViewPick::Storage { cell, scene } => {
                let value = t.u64(Addr::Global(cell))?;
                ensure!(value != 0, "[{cell:08X}] storage view null");
                let hit = reveal::scene_target_view(value, publication)?
                    .with_context(|| format!("[{cell:08X}] = {value:#x} is not a native scene-target publication"))?;
                ensure!(
                    hit.index == scene && hit.companion,
                    "[{cell:08X}] = {value:#x} is SCENE_TARGETS[{}] companion={}, expected SCENE_TARGETS[{scene}] companion",
                    hit.index,
                    hit.companion
                );
                Src::Image {
                    input: hit.input,
                    dependency: None,
                }
            }
        })
    })();
    resolved.unwrap_or_else(|e| Src::Refused(format!("{pick:x?}: {e:#}")))
}

const HISTORY_A: u32 = 0x8C26_28F3;
const HISTORY_B: u32 = 0x6F7D_C6B0;
const HISTORY_TEXTURE: u32 = 0x1138_CD9D;

fn empty_path(stage: u32, hash: u32, table: Table, path: &ResourcePath) -> bool {
    let expected = match (stage, hash, table) {
        (123, H_A4C0, Table::B) => (2, 0x70),
        (123, H_STORE_F937, Table::D) => (2, 0xf0),
        (124, H_A4C0, Table::B) => (4, 0xb0),
        (124, HISTORY_A, Table::A) => (4, 0x20),
        (124, HISTORY_B, Table::A) => (4, 0x30),
        (124, HISTORY_TEXTURE, Table::B) => (4, 0x130),
        (124, H_A4D0_COMPANION, Table::D) => (4, 0x220),
        _ => return false,
    };
    *path == ResourcePath::user(expected.0, expected.1)
}

// A resolver can also return Null for a real wrapper. Only an empty table
// cell with no pending bytes matches the paired AnyKyTy dispatch captures.
fn classifier_slot(ctx: &mut JobCtx<'_>, image: usize, table: Table, id: u16)
    -> Result<sv_prim::bind_tables::Resolution>
{
    use sv_prim::bind_tables::{Bound, Resolution};
    ensure!(id != 0, "missing classifier semantic id");
    let key = crate::startup_reader_draws::SlotKey { stage: 0, table, slot: id >> 2, dword: 0 };
    let (binds, _) = crate::native_mainview::job::services(ctx).context("MV-08 bind tables")?;
    let entry = binds.tables.gfx.entry(key).context("classifier slot outside bind table")?;
    let state = sv_prim::bind_tables::resolve(
        &crate::native_geometry::world_raster::NativeSlots { image }, key, Some(&entry),
    );
    if matches!(state, Resolution::Null) {
        ensure!(matches!(entry.bound, Bound::Null) && entry.pending == 0,
            "{key:?} has a record or pending update");
    }
    Ok(state)
}

/// F937ECB3 is a write-only image_store. Preserve any actual native target.
fn f937_store(ctx: &mut JobCtx<'_>, image: usize, publication: NonZeroU64) -> Src {
    let id = slots::engine_semantic_id(image, slots::semantic_class(Table::D), H_STORE_F937);
    let state = classifier_slot(ctx, image, Table::D, id);
    super::log_once("cascade-cs123-f937ecb3", || {
        format!("MV-08 CS123 F937ECB3 id={id:#x} D[{}] binder {state:?}", id >> 2)
    });
    match state {
        Ok(sv_prim::bind_tables::Resolution::Native(b @ NativeBinding::Image { .. })) => {
            let NativeBinding::Image { image: handle, .. } = &b else { unreachable!() };
            // No engine record is carried by the bind table: the image handle is the
            // resource identity of this write-only storage view.
            match reveal::native_image(&b, handle.as_raw(), publication) {
                Ok(input) => Src::Image {
                    input,
                    dependency: None,
                },
                Err(e) => Src::Refused(format!("F937ECB3 binder: {e:#}")),
            }
        }
        Ok(sv_prim::bind_tables::Resolution::Null) => Src::EmptySlot(Table::D, id),
        Ok(other) => Src::Refused(format!("F937ECB3 has no binder this frame ({other:?})")),
        Err(e) => Src::Refused(format!("F937ECB3 has no binder: {e:#}")),
    }
}

// ------------------------------------------------------------------ packets

type Links = BTreeMap<String, (Table, u16, Option<u32>)>;

/// Joins reflected descriptors to their sources by engine semantic hash (as
/// `cascade_live::init_packet`), collecting every failure.
struct Packer<'a> {
    image: usize,
    frame: FrameIdentity,
    ordinal: u32,
    links: &'a Links,
    words: &'a BTreeMap<u32, Result<u16, String>>,
    sources: &'a BTreeMap<u32, Src>,
    owner: &'a Arc<ClassifierOwner>,
    quads: &'a Arc<QuadUpload>,
    write_only: Vec<ResourcePath>,
    bound: BTreeMap<u32, u32>,
    bindings: Vec<Binding>,
    uses: Vec<InputUse>,
    errors: Vec<String>,
    joined: Vec<String>,
}

impl<'a> Packer<'a> {
    fn descriptor(&mut self, d: &sv_shader::Descriptor) {
        if matches!(d.kind, DescKind::Sampler { static_words: Some(_) }) {
            return;
        }
        let key = d.source.key();
        let link = self.links.get(&key).copied();
        if let Err(e) = self.join(d, link) {
            self.errors.push(format!("{key} {link:?}: {e:#}"));
        }
    }

    fn join(&mut self, d: &sv_shader::Descriptor, link: Option<(Table, u16, Option<u32>)>) -> Result<()> {
        let (table, slot, hash) = link.context("unlinked descriptor")?;
        let hash = hash.context("descriptor semantic has no engine id")?;
        self.bound.insert(d.binding, hash);
        if let Some(word) = self.words.get(&hash) {
            let word = word.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
            ensure!(*word != 0, "{hash:08x} stock word is zero: stock keeps the previous slot value");
            ensure!(word >> 2 == slot, "{hash:08x} stock word {word:#x} is not linked slot {slot}");
        }
        self.joined.push(format!("{}={hash:08x}", d.source.key()));
        if let Some(Src::EmptySlot(class, id)) = self.sources.get(&hash) {
            ensure!(*class == table && *id != 0 && *id >> 2 == slot
                && empty_path(self.ordinal, hash, table, &d.source), "unverified empty slot {hash:08x}");
            return self.bind(d, hash, &Src::EmptySlot(table, *id));
        }
        if matches!(hash, FULL_MASK | CLUSTER_DEPTH | OWNER_DEPTH) {
            inherited_sample(hash, self.ordinal, table, &d.source, &d.kind)?;
        }
        if hash == H_EMPTY_AUX {
            ensure!(self.ordinal == 123 && table == Table::D && slot == 122
                && d.source == ResourcePath::user(2, 0x110) && !d.writable
                && matches!(d.kind, DescKind::SampledImage { dim: sv_shader::ImageDim::D2,
                    arrayed: false, ms: false, comp: Comp::Float }), "unexpected D122 reflection");
        }
        if hash == H_AUX_CONSTANTS {
            ensure!(self.ordinal == 123 && table == Table::F && d.source.user_sgpr == 0
                && d.source.chain.as_slice() == [(0x6c8, false)] && d.source.byte == 0 && !d.source.dynamic,
                "unexpected CS123 aux row path {:?}", d.source);
        }
        if hash == H_LIGHT_ROW {
            ensure!(self.ordinal == 124 && table == Table::A && d.source == ResourcePath::user(2, 0xd0),
                "unexpected CS124 light row path {:?}", d.source);
        }
        if hash == H_DIRECTIONAL {
            ensure!(self.ordinal == 130 && table == Table::C && d.source == ResourcePath::user(2, 0x10)
                && d.writable && matches!(d.kind, DescKind::TexelBuffer { storage: true, comp: Comp::Float }),
                "CS130 feedback expected writable float texel view at USER[2]+10h, got {:?} writable={}", d.kind, d.writable);
        }
        if let Some(dim) = super::classifier_shared::classify(self.ordinal, table, hash, &d.source)? {
            ensure!(!d.writable, "{hash:08x} shared read reflected writable");
            let mem = crate::native_geometry::title_mem::ImageMemory::live()?;
            let super::classifier_shared::Shared::Texture(dim) = dim else {
                let binding = crate::native_geometry::mesh_route::resolve_classifier_grid(&mem, self.image, slot)?
                    .with_context(|| format!("no shared particle grid A{slot}"))?;
                let NativeBinding::Buffer { buffer, offset, range, lease, .. } = binding else {
                    bail!("particle grid is an image")
                };
                return self.bind(d, hash, &Src::Buffer(crate::startup_reader_draws::BufferSlice {
                    buffer, offset, range, lease,
                }));
            };
            let DescKind::SampledImage { dim: actual, arrayed: false, ms: false, comp } = d.kind else {
                bail!("shared sample reflected as {:?}", d.kind)
            };
            ensure!(actual == dim, "expected {dim:?} sample, got {actual:?}");
            let (backing, binding) = if dim == sv_shader::ImageDim::D3 {
                crate::native_geometry::mesh_route::tiled_volume(&mem, self.image, slot)?
            } else {
                let (wrapper, backing, record) = if self.ordinal == 123 {
                    super::classifier_shared::cs123_sample(&mem, hash, slot)?
                } else {
                    let (texture, record) = super::classifier_shared::texture_source(&mem, hash, slot)?;
                    (0, texture, record)
                };
                let expected = if dim == sv_shader::ImageDim::D1 {
                    vk::ImageViewType::TYPE_1D
                } else {
                    vk::ImageViewType::TYPE_2D
                };
                let binding = (|| -> Result<NativeBinding> {
                    if self.ordinal == 123 {
                        if wrapper != 0 && hash == 0x8144_66D0 {
                            ensure!(comp == Comp::Float, "CS123 cascade mask expected float, got {comp:?}");
                            return super::cascade_storage::primary_mask(self.image, backing, record);
                        }
                        if wrapper != 0 {
                            if let Some(b) = sv_prim::startup_prim_keyedtarget::sampled_wrapper(
                                self.image, backing, wrapper, record,
                            )? {
                                return Ok(b);
                            }
                        }
                        if let Some((b, ty)) = crate::startup_reader_chokes::resolve_binding_with_view_type(self.image, record)? {
                            ensure!(ty.is_none_or(|t| t == expected), "expected {expected:?}, got {ty:?}");
                            return Ok(b);
                        }
                    }
                    crate::native_geometry::depth_lists::fixed_sampled_as(&mem, self.image, backing, record, expected)
                })().with_context(|| format!("{hash:08x} B{slot} wrapper={wrapper:#x} backing={backing:#x} record={record:#x}"))?;
                if self.ordinal == 123 && hash == 0x8144_66D0
                    && let NativeBinding::Image { image, range, .. } = &binding
                {
                    super::log_once("classifier-cascade-mask-source", || {
                        let source = if wrapper == 0 { "E3D1C30 default" } else { "scene+61C8" };
                        format!("MV-08 CS123 814466D0 {source} wrapper={wrapper:#x} backing={backing:#x} record={record:#x} image={image:?} range={range:?}")
                    });
                }
                if self.ordinal == 123 {
                    ensure!(matches!(&binding, NativeBinding::Image { range, extent, usage, .. }
                        if range.layer_count == 1 && extent.depth == 1
                            && usage.contains(vk::ImageUsageFlags::SAMPLED)
                            && matches!(range.aspect_mask, vk::ImageAspectFlags::COLOR | vk::ImageAspectFlags::DEPTH)),
                        "CS123 {hash:08x} needs a single-layer color or depth sample");
                }
                (backing, binding)
            };
            let NativeBinding::Image {
                owner, role: crate::startup_reader_chokes::ImageRole::Sampled, view, format, range, lease, ..
            } = &binding else {
                bail!("shared texture is not a sampled image")
            };
            let usage = if *owner == crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER {
                let RevealSource::Mounted { sample, .. } = reveal::mounted_source(self.frame, binding.clone(), self.owner.queue_family())? else {
                    bail!("missing mounted classifier sample")
                };
                InputUse::MountedSample { path: d.source.clone(), sample }
            } else {
                let publication = NonZeroU64::new(self.frame.publication).context("zero frame publication")?;
                InputUse::SceneImage {
                    path: d.source.clone(),
                    image: reveal::native_image(&binding, backing as u64, publication)?,
                    hash, storage: false, write: false,
                }
            };
            self.bindings.push(Binding {
                resource: Resource::Image {
                    info: vk::DescriptorImageInfo::default().image_view(*view)
                        .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
                    format: *format, comp, dim, arrayed: false, multisampled: false,
                    storage: false, mip_count: range.level_count,
                },
                lease: lease.clone(),
                binding: d.binding,
                source: d.source.clone(),
            });
            self.uses.push(usage);
            return Ok(());
        }
        if let Some(field) = owned(hash) {
            let buffer = self.owner.field(field)?;
            self.bindings.push(buffer.binding(d.source.clone(), d.binding, &d.kind)?);
            self.uses.push(buffer.input(d.source.clone(), d.writable, None));
            return Ok(());
        }
        if hash == H_PLANES {
            ensure!(!d.writable, "{hash:08x} planes reflected writable");
            self.bindings.push(self.quads.binding(d.source.clone(), d.binding, &d.kind)?);
            self.uses.push(InputUse::Planes {
                path: d.source.clone(),
                upload: self.quads.clone(),
            });
            return Ok(());
        }
        let source = self
            .sources
            .get(&hash)
            .with_context(|| format!("{hash:08x} has no native binder"))?;
        self.bind(d, hash, source)
    }

    fn ring(&mut self, d: &sv_shader::Descriptor, hash: u32, slice: &RingSlice) -> Result<()> {
        ensure!(
            d.kind == DescKind::StorageBuffer && !d.writable,
            "{hash:08x} CPU row bound as {:?} writable={}",
            d.kind,
            d.writable
        );
        self.bindings.push(Binding {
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
        self.uses.push(InputUse::Ring {
            path: d.source.clone(),
            slice: slice.clone(),
        });
        Ok(())
    }

    fn bind(&mut self, d: &sv_shader::Descriptor, hash: u32, source: &Src) -> Result<()> {
        match source {
            Src::EmptySlot(table, _) => {
                let path = d.source.clone();
                let (resource, usage) = match table {
                    Table::A => (Resource::NullClassifierBuffer, InputUse::EmptyClassifierBuffer { path }),
                    Table::B => (Resource::NullClassifierSample, InputUse::EmptyClassifierSample { path }),
                    Table::D => (Resource::NullClassifierStorage, InputUse::EmptyClassifierStorage { path }),
                    _ => bail!("unexpected empty classifier table {table:?}"),
                };
                self.bindings.push(Binding {
                    binding: d.binding, source: d.source.clone(), resource, lease: Arc::new(()),
                });
                self.uses.push(usage);
            }
            Src::EmptyClassifierAux => {
                self.bindings.push(Binding {
                    binding: d.binding, source: d.source.clone(),
                    resource: Resource::NullClassifierAux, lease: Arc::new(()),
                });
                self.uses.push(InputUse::EmptyClassifierAux { path: d.source.clone() });
            }
            Src::Refused(why) => bail!("{hash:08x}: {why}"),
            Src::Ring(slice) => self.ring(d, hash, slice)?,
            Src::Lights {
                slice,
                texel,
                comp,
                components,
            } => match d.kind {
                DescKind::TexelBuffer { storage: false, comp: c } => {
                    ensure!(!d.writable, "{hash:08x} light array reflected writable");
                    ensure!(c == *comp, "{hash:08x} light array reflected {c:?}, typed view is {comp:?}");
                    let texel = texel
                        .as_ref()
                        .map_err(|why| anyhow::anyhow!("{hash:08x} CS123 light array refused: {why}"))?;
                    self.bindings.push(Binding {
                        resource: Resource::Texel {
                            view: texel.view,
                            format: texel.format,
                            comp: *comp,
                            components: *components,
                            storage: false,
                        },
                        lease: texel.clone(),
                        binding: d.binding,
                        source: d.source.clone(),
                    });
                    self.uses.push(InputUse::RingTexel {
                        path: d.source.clone(),
                        texel: texel.clone(),
                    });
                }
                DescKind::StorageBuffer => self.ring(d, hash, slice)?,
                _ => bail!("{hash:08x} light array reflected as {:?}", d.kind),
            },
            Src::Scene(input) => {
                let (resource, storage) = super::cascade_live::image_resource(input, &d.kind)?;
                ensure!(
                    !storage && !d.writable,
                    "{hash:08x} scene input reflected as {:?} writable={}",
                    d.kind,
                    d.writable
                );
                self.bindings.push(Binding {
                    resource,
                    lease: input.lease.clone(),
                    binding: d.binding,
                    source: d.source.clone(),
                });
                self.uses.push(InputUse::SceneImage {
                    path: d.source.clone(),
                    image: input.clone(),
                    hash,
                    storage: false,
                    write: false,
                });
            }
            Src::Image { input, dependency } => {
                let (resource, storage) = super::cascade_live::image_resource(input, &d.kind)?;
                ensure!(storage || !d.writable, "{hash:08x} sampled image reflected writable");
                let usage = if storage && d.writable && !self.write_only.contains(&d.source) {
                    // Read-write storage keeps old contents: admission refuses it by name
                    // for CS123..CS130 (no producer of this frame is known).
                    InputUse::SceneImage {
                        path: d.source.clone(),
                        image: input.clone(),
                        hash,
                        storage: true,
                        write: true,
                    }
                } else {
                    ensure!(
                        storage || dependency.is_some(),
                        "{hash:08x} sampled image without its producer receipt"
                    );
                    InputUse::Image {
                        path: d.source.clone(),
                        image: input.clone(),
                        dependency: dependency.clone(),
                        storage,
                        write: d.writable,
                    }
                };
                self.bindings.push(Binding {
                    resource,
                    lease: input.lease.clone(),
                    binding: d.binding,
                    source: d.source.clone(),
                });
                self.uses.push(usage);
            }
            Src::Feedback(buffer, view, target) => {
                ensure!(hash == H_DIRECTIONAL, "unexpected classifier feedback hash {hash:08x}");
                self.bindings.push(Binding {
                    resource: Resource::Texel {
                        view: *view, format: vk::Format::R32_SFLOAT, comp: Comp::Float,
                        components: 1, storage: true,
                    },
                    lease: buffer.lease.clone(),
                    binding: d.binding,
                    source: d.source.clone(),
                });
                self.uses.push(InputUse::Feedback {
                    path: d.source.clone(), buffer: buffer.clone(), view: *view, target: *target,
                });
            }
            Src::Buffer(buffer) => {
                ensure!(
                    d.kind == DescKind::StorageBuffer && !d.writable,
                    "{hash:08x} scene buffer bound as {:?} writable={}",
                    d.kind,
                    d.writable
                );
                self.bindings.push(Binding {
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
                self.uses.push(InputUse::SceneBuffer { path: d.source.clone(), buffer: buffer.clone(), hash });
            }
            Src::Mounted { sample, binding } => {
                ensure!(!d.writable, "{hash:08x} mounted texture reflected writable");
                let NativeBinding::Image { lease, .. } = binding else {
                    bail!("{hash:08x} mounted texture is a buffer")
                };
                self.bindings.push(Binding {
                    resource: reveal::mounted_resource(binding, &d.kind)?,
                    lease: lease.clone(),
                    binding: d.binding,
                    source: d.source.clone(),
                });
                self.uses.push(InputUse::MountedSample {
                    path: d.source.clone(),
                    sample: sample.clone(),
                });
            }
        }
        Ok(())
    }

    fn finish(
        mut self,
        push: &sv_shader::PushLayout,
        strides: &BTreeMap<u32, Result<u32, String>>,
    ) -> Result<BindingPacket> {
        let mut words = vec![0; push.dwords as usize];
        self.errors
            .extend(super::cascade_live::fill_strides_with_empty(&mut words, push, &self.bound, strides,
                |local| self.bindings.iter().any(|b| b.binding == local
                    && matches!(b.resource, Resource::NullClassifierBuffer))));
        let ordinal = self.ordinal;
        let joined = std::mem::take(&mut self.joined);
        super::log_once(&format!("cascade-classifier-cs{ordinal}-joins"), || {
            format!("MV-08 CS{ordinal} joins {joined:?}")
        });
        ensure!(self.errors.is_empty(), "CS{ordinal} bindings {:?}", self.errors);
        Ok(BindingPacket {
            bindings: self.bindings,
            push: words,
            uses: self.uses,
        })
    }
}

fn check_streamed_shape(shape: Option<vk::ImageViewType>) -> Result<()> {
    ensure!(
        shape == Some(vk::ImageViewType::TYPE_2D),
        "CS124 streamed light texture needs a 2D view, got {shape:?}"
    );
    Ok(())
}

/// CS124 light texture array. Retain the selected view and its publication per element.
fn texture_element(
    frame: FrameIdentity,
    family: u32,
    d: &sv_shader::Descriptor,
    texture: &super::record::Access,
    shape: Option<vk::ImageViewType>,
) -> Result<(Binding, InputUse)> {
    ensure!(
        !d.writable && matches!(d.kind, DescKind::SampledImage {
            dim: sv_shader::ImageDim::D2, arrayed: false, ms: false, ..
        }),
        "CS124 light texture requires a read-only 2D sample, got {d:?}"
    );
    let mut access = texture.clone();
    let super::record::Access::Image {
        binding,
        stage,
        access: flags,
        reads_old,
        ..
    } = &mut access
    else {
        bail!("CS124 light texture is a buffer access")
    };
    // PS344 and CS124 share the source. Narrow a real compute sample only.
    let compute = vk::PipelineStageFlags2::COMPUTE_SHADER;
    ensure!(
        (*stage == compute || *stage == (compute | vk::PipelineStageFlags2::FRAGMENT_SHADER))
            && *flags == vk::AccessFlags2::SHADER_SAMPLED_READ && *reads_old,
        "CS124 light texture requires a compute sampled read, got {stage:?} {flags:?}"
    );
    *stage = compute;
    let NativeBinding::Image { owner, lease, .. } = &*binding else {
        bail!("CS124 light texture is a buffer binding")
    };
    let owner = *owner;
    let lease = lease.clone();
    let resource = reveal::mounted_resource(binding, &d.kind)?;
    let usage = match owner {
        crate::startup_reader_draws::MOUNTED_TXD_SAMPLE_OWNER => InputUse::MountedSample {
            path: d.source.clone(),
            sample: MountedSample::from_classifier_access(frame, &access, family)?,
        },
        sv_prim::startup_prim_texfamily::STREAMED_OWNER => {
            check_streamed_shape(shape)?;
            InputUse::StreamedSample {
                path: d.source.clone(),
                sample: super::record::StreamedLightSample::new(frame, &access, family)?,
            }
        }
        _ => bail!("CS124 light texture owner {owner:?} has no producer receipt for its contents"),
    };
    Ok((
        Binding {
            resource,
            lease,
            binding: d.binding,
            source: d.source.clone(),
        },
        usage,
    ))
}

// ------------------------------------------------------------------ row 99

fn device_limits() -> Result<(u64, bool)> {
    let guard = crate::vk_device::lock_renderer_pool()?;
    let pool = guard.as_ref().context("classifier renderer")?;
    let props = unsafe { pool.owner.instance.get_physical_device_properties(pool.physical) };
    let format = unsafe {
        pool.owner
            .instance
            .get_physical_device_format_properties(pool.physical, lights::BOUNDS_FORMAT)
    };
    Ok((
        u64::from(props.limits.max_storage_buffer_range),
        format
            .buffer_features
            .contains(vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER),
    ))
}

/// The 0x50-byte owner+0xB8 block CS123..CS130 read: 0298FF80's stores with the 0643B3A0
/// `owner+0x100 = v169` store (block offset 0x48); `+0x104` (0x4C) is the quad count.
pub(super) fn classifier_block(payload: &[u8; 0x50], texel_count: u32) -> [u8; 0x50] {
    let mut block = *payload;
    block[0x48..0x4C].copy_from_slice(&texel_count.to_le_bytes());
    block
}

/// Light-array bytes bound for `v169 == 0` (stock uploads nothing; CS123 reads
/// `< owner+0x100`): two zero texels, a multiple of each typed view's texel size.
fn light_bytes(bytes: &[u8], texel: usize) -> Vec<u8> {
    if bytes.is_empty() { vec![0; 2 * texel] } else { bytes.to_vec() }
}

fn active_parts(key: FrameGeneration, frame: FrameIdentity) -> Result<(Arc<ClassifierOwner>, ClassifierKernel, InitializedImage)> {
    super::cascade_live::with_initialized(key, frame, |init: &ArgumentsInitialized| {
        let primary = init
            .written()
            .iter()
            .find(|w| w.hash == 0xD21D_C24E)
            .cloned()
            .context("the CS121/CS122 clear wrote no D21DC24E (BE85BF0) primary")?;
        Ok((init.owner().clone(), init.kernel(), primary))
    })
}

#[allow(clippy::too_many_arguments)]
fn row99(
    ctx: &mut JobCtx<'_>,
    t: &dyn TitleRead,
    image: usize,
    parity: u32,
    base: u32,
    owner_va: u64,
    empty_word: Option<u16>,
    captured: Captured<Row88, (ShadowPayloads, Result<RingSlice>), ClassifierLights>,
    mask: Option<(usize, NativeBinding)>,
) -> Result<impl FnOnce() -> Result<u32> + use<>> {
    let key = super::cascade_live::active_frame()?;
    let frame = super::cascade_live::frame_identity(parity, key)?;
    let publication = NonZeroU64::new(frame.publication).context("zero frame publication")?;
    let selector = t.u8(Addr::Ptr(owner_va + TECHNIQUE_SELECTOR))?;
    let (max_range, bounds_texel) = device_limits()?;
    let mut missing = Vec::new();
    let mut log = Vec::new();
    // Prerequisites, all collected (AGENTS: report missing slots together).
    let clear = active_parts(key, frame).map_err(|e| missing.push(format!("clear receipt: {e:#}"))).ok();
    match &captured.row88 {
        Ok(Row88::Ray(Err(reason))) => missing.push(format!(
            "row 88 ({ROW88_SITE:08X}) feedback resources: {reason}"
        )),
        Ok(r) => log.push(format!("row88 {r:?}")),
        Err(e) => missing.push(format!("row 88 ({ROW88_SITE:08X}) 0643AA30: {e:#}")),
    }
    if let Some((_, kernel, _)) = &clear
        && *kernel == ClassifierKernel::UnifiedClearRay
    {
        missing.push(
            "ray classification (CS122 clear): 063D3C80 ray-only pre-dispatch hook and CS126/CS129 \
             inputs have no native owner"
                .to_owned(),
        );
    }
    let payloads = captured
        .payloads
        .map_err(|e| missing.push(format!("row 89 ({ROW89_SITE:08X}) 0298FF80/064398F0 payloads: {e:#}")))
        .ok();
    let light = captured
        .lights
        .map_err(|e| missing.push(format!("row 89 ({ROW89_SITE:08X}) 0643B3A0 light arrays: {e:#}")))
        .ok();
    if let Some((p, block)) = &payloads {
        log.push(format!("quads={} 37F2F968 slot={:#x}", p.quad_count, p.reveal_slot));
        if let Err(e) = block {
            missing.push(format!("row 89 ({ROW89_SITE:08X}) 37F2F968 publication: {e:#}"));
        }
    }
    if let Some(l) = &light {
        log.push(format!(
            "lights={} texels={} bank={} words={:#x}/{:#x}",
            l.lights(),
            l.texel_count,
            l.camera_bank,
            l.bounds_word,
            l.mask_word
        ));
    }
    // CS124 N1 + selection from the seq-86 light upload of this frame.
    let cs124 = crate::startup_output::with_lighting(key, |o| Ok((o.classifier(key)?, o.classifier_selection(key)?)))
        .map_err(|e| missing.push(format!("CS124: {e:#}")))
        .ok();
    // Scene and CPU sources: the reveal's shared resolver, then the classifier's own.
    let mut words: BTreeMap<u32, Result<u16, String>> = OWNER_WORDS
        .iter()
        .map(|&(hash, off)| {
            let mut b = [0; 2];
            (
                hash,
                t.bytes(Addr::Ptr(owner_va + off), &mut b)
                    .map(|_| u16::from_le_bytes(b))
                    .map_err(|e| format!("owner+{off:#x}: {e:#}")),
            )
        })
        .collect();
    let reveal_words = reveal::semantic_words(t);
    let (shared, _) = reveal::sources(
        ctx,
        t,
        image,
        key,
        frame,
        parity,
        base,
        owner_va,
        None,
        None,
        &reveal_words,
        max_range,
    )?;
    let mut sources: BTreeMap<u32, Src> = shared.into_iter().map(|(h, s)| (h, Src::from(s))).collect();
    // Owner-word roles are bound from the classifier owner, never from reveal sources.
    for (hash, _) in OWNED {
        sources.remove(&hash);
    }
    sources.insert(H_TAIL_A4A0, reveal::tail_a4a0(t, image, key, publication).into());
    for (hash, pick) in picks(t, owner_va)? {
        log.push(format!("{hash:08x} {pick:x?}"));
        // Row 180 owns this root and deliberately leaves the guest wrapper
        // null. Preserve the stock default arm and any actual guest binding.
        let source = if hash == H_BF00008 && matches!(pick, ViewPick::Wrapper { cell: BF00008_WRAPPER, .. })
            && t.u64(Addr::Global(BF00008_WRAPPER))? == 0
        {
            crate::native_geometry::hair_tiles::sample(image, key)
                .and_then(|(identity, binding)| reveal::native_image(&binding, identity, publication))
                .map(Src::Scene)
                .unwrap_or_else(|e| Src::Refused(format!("D9865C25 hair tiles: {e:#}")))
        } else {
            resolve_pick(t, image, pick, publication)
        };
        sources.insert(hash, source);
    }
    sources.insert(H_STORE_F937, f937_store(ctx, image, publication));
    for (hash, table, global) in [
        (H_A4C0, Table::B, None),
        (H_A4D0_COMPANION, Table::D, None),
        (HISTORY_TEXTURE, Table::B, Some(0x0B9A_AA5E)),
        (HISTORY_A, Table::A, Some(0x0B9A_AA62)),
        (HISTORY_B, Table::A, Some(0x0B9A_AA5C)),
    ] {
        if let Some(word) = global {
            let mut bytes = [0; 2];
            words.insert(hash, t.bytes(Addr::Global(word), &mut bytes)
                .map(|_| u16::from_le_bytes(bytes)).map_err(|e| format!("{word:08X}: {e:#}")));
        } else if t.u64(Addr::Global(a4c0_cell()))? != 0
            || t.u8(Addr::Ptr(owner_va + OWNER_A4C0_ENABLE))? & 1 == 0 {
            continue;
        }
        let id = slots::engine_semantic_id(image, slots::semantic_class(table), hash);
        if words.get(&hash) == Some(&Ok(id))
            && matches!(classifier_slot(ctx, image, table, id), Ok(sv_prim::bind_tables::Resolution::Null))
        {
            sources.insert(hash, Src::EmptySlot(table, id));
        }
    }
    // 036A7729 selects the full mask for CS2706. The reduced mask is
    // rebound later at 036B6339 for the graphics pass. 062F7FD1 selects
    // scene 19 during CS2712. Keep the actual sampled leases from each.
    for (hash, word, format, sample) in [
        (FULL_MASK, 0x0B9A_AA4C, vk::Format::R32_UINT,
            mask.context("no recorded CS2705/6 material mask")),
        (CLUSTER_DEPTH, 0x0B9A_AA48, vk::Format::R32G32_SFLOAT, (|| -> Result<_> {
            let selected = crate::startup_output::with_lighting(key, |o| o.cluster_sample(key))?;
            let token = t.u64(Addr::Global(0x0BF1_A470))?;
            let hit = reveal::scene_target_view(token, publication)?.context("missing cluster depth")?;
            ensure!(hit.index == 19 && !hit.companion
                && matches!(&selected, NativeBinding::Image { image, view, .. }
                    if *image == hit.input.image && *view == hit.input.view),
                "CS2712 scene 19 primary changed");
            Ok((token as usize, selected))
        })()),
    ] {
        let mut bytes = [0; 2];
        words.insert(hash, t.bytes(Addr::Global(word), &mut bytes)
            .map(|_| u16::from_le_bytes(bytes)).map_err(|e| format!("{word:08X}: {e:#}")));
        let source = sample.and_then(|(backing, binding)| {
            let input = reveal::native_image(&binding, backing as u64, publication)?;
            ensure!(input.format == format, "{hash:08X} expected {format:?}, got {:?}", input.format);
            Ok(Src::Scene(input))
        });
        sources.insert(hash, source.unwrap_or_else(|e| Src::Refused(format!("{hash:08X}: {e:#}"))));
    }
    let aux = match empty_word {
        Some(id) if words.get(&H_EMPTY_AUX) == Some(&Ok(id)) => Src::EmptyClassifierAux,
        _ => Src::Refused("no matching explicit empty D122 from the classifier clear".into()),
    };
    sources.insert(H_EMPTY_AUX, aux);
    let depth = owner_depth(t, owner_va, &sources).unwrap_or_else(|e| Src::Refused(format!("{e:#}")));
    sources.insert(OWNER_DEPTH, depth);
    // Keep the selected owners alive through validation. The writable view
    // cannot be submitted until its write is tracked through CPU retirement.
    let device = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("classifier renderer")?
        .device
        .clone();
    let row = crate::native_mainview::job::services(ctx)
        .context("MV-08 light row tables")
        .and_then(|(binds, _)| super::classifier_light_row::resolve(t, image, &binds.tables));
    let light_stride = match row {
        Ok((word, slice, stride)) => {
            words.insert(H_LIGHT_ROW, Ok(word));
            sources.insert(H_LIGHT_ROW, Src::Buffer(slice));
            Ok(stride)
        }
        Err(e) => {
            sources.insert(H_LIGHT_ROW, Src::Refused(format!("{e:#}")));
            Err(format!("{e:#}"))
        }
    };
    let directional = matches!(&captured.row88, Ok(Row88::Ray(_)));
    if let Ok(Row88::Ray(resources)) = &captured.row88 {
        let source = match resources {
            Ok(bindings) => match bindings.writer(t, owner_va)
                .and_then(|slice| super::classifier_feedback::scalar_view(&device, slice)) {
                Ok((slice, view)) => {
                    Src::Feedback(slice, view, super::cascade_record::FeedbackTarget {
                        shell: bindings.plan.shell, lane: bindings.plan.write_lane,
                        root: bindings.write_root, generation: bindings.write.generation,
                    })
                }
                Err(e) => Src::Refused(format!("{e:#}")),
            },
            Err(reason) => Src::Refused(reason.clone()),
        };
        sources.insert(H_DIRECTIONAL, source);
    }
    // CPU rings: reuse row 89's 560-byte block independently of the light arrays.
    if let Some((_, Ok(slice))) = &payloads {
        sources.insert(H_CASCADE_BLOCK, Src::Ring(slice.clone()));
    }
    let mut quads = None;
    if let (Some((p, _)), Some(l)) = (&payloads, &light) {
        let (_, ring) = crate::native_mainview::job::services(ctx).context("MV-08 classifier ring")?;
        ring.enter_frame(key);
        let aux = (|| -> Result<_> {
            let (id, bytes) = aux_binding(t, max_range)?;
            words.insert(H_AUX_CONSTANTS, Ok(id));
            Ok(Src::Ring(ring.ring.write(&bytes, bytes.len() as u64)?))
        })();
        sources.insert(H_AUX_CONSTANTS, aux.unwrap_or_else(|e| Src::Refused(format!("{e:#}"))));
        let constants = classifier_block(&p.classifier_constants, l.texel_count);
        sources.insert(H_CONSTANTS, Src::Ring(ring.ring.write(&constants, constants.len() as u64)?));
        for (hash, bytes, format, texel, comp, components) in [
            (lights::BOUNDS_ID, &l.bounds, lights::BOUNDS_FORMAT, 12usize, Comp::Float, 3u8),
            (lights::MASK_ID, &l.masks, lights::MASK_FORMAT, 2, Comp::Uint, 1),
        ] {
            let bytes = light_bytes(bytes, texel);
            let slice = ring.ring.write(&bytes, bytes.len() as u64)?;
            let supported = hash != lights::BOUNDS_ID || bounds_texel;
            let view = if supported {
                // SAFETY: the renderer ring of this device (UNIFORM_TEXEL_BUFFER usage), bytes
                // immutable after this write; the format feature was checked above
                // (R16_UINT uniform texel buffers are mandatory).
                unsafe { RingTexelView::create(&device, slice.clone(), format, texel as u64) }
                    .map_err(|e| format!("{e:#}"))
            } else {
                Err(format!(
                    "{format:?} has no UNIFORM_TEXEL_BUFFER buffer feature on this device"
                ))
            };
            sources.insert(
                hash,
                Src::Lights {
                    slice,
                    texel: view,
                    comp,
                    components,
                },
            );
        }
        match QuadUpload::prepare(&device, &mut ring.ring, &p.quads) {
            Ok(q) => quads = Some(q),
            Err(e) => missing.push(format!("277A0A74 planes: {e:#}")),
        }
        ring.flush()?;
    }
    super::log_once("cascade-classify-rows", || {
        format!(
            "MV-08 rows 88/89/99 selector={selector} owner={owner_va:#x} key={key:?} {log:?} missing={missing:?}"
        )
    });
    // Row 88 reads a previous feedback lane. Its absence forbids recording,
    // but does not prevent checking this frame's descriptors and shader links.
    // Run that check once per process while the feedback owner is unavailable.
    if !missing.is_empty() {
        static CHECKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        ensure!(
            directional && missing.len() == 1
                && !CHECKED.swap(true, std::sync::atomic::Ordering::Relaxed),
            "MV-08 CS123..CS130 ({ROW89_SITE:08X}/{ROW99_SITE:08X}) not recorded: {missing:?}"
        );
    }
    let (owner, _, primary) = clear.context("checked above")?;
    let quads = quads.context("checked above")?;
    let (n1, selection) = cs124.context("checked above")?;
    let mut strides = super::cascade_live::buffer_strides_of(t, image, owner_va);
    strides.extend(reveal::strides(t, image, owner_va));
    strides.insert(lights::BOUNDS_ID, Ok(12));
    strides.insert(lights::MASK_ID, Ok(2));
    strides.insert(H_LIGHT_RECORDS, Ok(512));
    strides.insert(REMAP_KEY, Ok(12));
    strides.insert(H_LIGHT_ROW, light_stride);
    let db = crate::startup_post_services::effect_readiness(CLASSIFY_EFFECT)?;
    let mounted = NonZeroU64::new(Arc::as_ptr(&db) as u64).context("mounted publication")?;
    let selection_kind = ClassificationSelection {
        ray_counts: false,
        directional_visible: directional,
    };
    let kernels = shadow::classification_sequence(selection_kind);
    let mut passes = Vec::with_capacity(kernels.len());
    let mut failed = Vec::new();
    for kernel in kernels.iter().copied() {
        let variation = (kernel.stage() - 123) as usize;
        let groups = shadow::classifier_groups(owner.layout, kernel);
        let result = (|| -> Result<PreparedCompute> {
            let links = super::cascade_live::linked_stage_paths(&db, image, CLASSIFY_EFFECT, u16::from(selector), variation)?;
            let packer = |write_only: Vec<ResourcePath>| Packer {
                image,
                frame,
                ordinal: kernel.stage(),
                links: &links,
                words: &words,
                sources: &sources,
                owner: &owner,
                quads: &quads,
                write_only,
                bound: BTreeMap::new(),
                bindings: Vec::new(),
                uses: Vec::new(),
                errors: Vec::new(),
                joined: Vec::new(),
            };
            if kernel == ClassifierKernel::BalanceCost {
                let selected = super::light_live::balance_pipeline(&db, &n1, &selection)?;
                let mut p = packer(Vec::new());
                let remap = super::stage_transform::cs124_n1::remap_path();
                for d in selected.descriptors(0) {
                    match d.detail {
                        sv_shader::BindingDetail::RuntimeSampledImageArray { .. } => {
                            ensure!(n1.textures.len() == n1.view_types.len(), "CS124 view type count changed");
                            for (i, texture) in n1.textures.iter().enumerate() {
                                match texture_element(n1.frame, owner.queue_family(), d, texture, n1.view_types[i]) {
                                    Ok((b, u)) => {
                                        p.bindings.push(b);
                                        p.uses.push(u);
                                    }
                                    Err(e) => p.errors.push(format!("{}[{i}]: {e:#}", d.source.key())),
                                }
                            }
                        }
                        sv_shader::BindingDetail::RuntimeSampledImageCount { .. } => {
                            p.bound.insert(d.binding, REMAP_KEY);
                            let count = n1.count.clone();
                            if let Err(e) = p.ring(d, 0, &count) {
                                p.errors.push(format!("{}: {e:#}", d.source.key()));
                            }
                        }
                        _ if d.source == ResourcePath::user(2, 0xb0) => {
                            p.bound.insert(d.binding, H_LIGHT_RECORDS);
                            let numeric = n1.numeric().clone();
                            if let Err(e) = p.ring(d, H_LIGHT_RECORDS, &numeric) {
                                p.errors.push(format!("{}: {e:#}", d.source.key()));
                            }
                        }
                        _ if d.source == remap => {
                            p.bound.insert(d.binding, REMAP_KEY);
                            match n1.remap.clone() {
                                Some(slice) => {
                                    if let Err(e) = p.ring(d, REMAP_KEY, &slice) {
                                        p.errors.push(format!("{}: {e:#}", d.source.key()));
                                    }
                                }
                                None => p.errors.push("CS124 remap reflected without N1 textures".into()),
                            }
                        }
                        _ => p.descriptor(d),
                    }
                }
                let packet = p.finish(selected.push_layout(0), &strides)?;
                // SAFETY: the selected pipeline, N1 and ring publications are this frame's
                // seq-86 upload (same epoch); ring bytes stay frozen through completion.
                unsafe {
                    PreparedCompute::prepare_balance(
                        n1.frame,
                        mounted,
                        u16::from(selector),
                        &selected,
                        &n1,
                        groups,
                        packet,
                    )
                }
            } else {
                let guard = crate::vk_device::lock_renderer_pool()?;
                let pool = guard.as_ref().context("classifier renderer")?;
                let inputs = DeviceInputs {
                    instance: &pool.owner.instance,
                    physical: pool.physical,
                    device: &pool.device,
                    features: &pool.core_features,
                    shader_features: pool.enabled_shader_features,
                };
                PreparedCompute::prepare(
                    inputs,
                    &db,
                    mounted,
                    ShadowProgram::Classifier(kernel),
                    u16::from(selector),
                    groups,
                    &Default::default(),
                    |lowered| {
                        let mut p = packer(shadow::write_only_storage_paths(lowered));
                        for d in &lowered.descriptors {
                            p.descriptor(d);
                        }
                        p.finish(&lowered.push, &strides)
                    },
                )
            }
        })();
        match result {
            Ok(pass) => passes.push(pass),
            Err(e) => failed.push(format!("CS{} selector={selector} groups={groups:?}: {e:#}", kernel.stage())),
        }
    }
    // Never let successful sibling preparation satisfy a missing producer.
    failed.splice(0..0, missing);
    super::log_once("cascade-classify-prepared", || {
        format!("MV-08 CS123..CS130 prepared={} failed={failed:?}", passes.len())
    });
    // CS124 is mandatory and every later kernel consumes it: no partial classification.
    ensure!(
        failed.is_empty(),
        "MV-08 CS123..CS130 not recorded (a classification is one sequence): {failed:?}"
    );
    let prepared = PreparedClassification::prepare(owner.clone(), passes, selection_kind, quads.clone())?;
    ensure!(
        prepared.frame() == frame,
        "CS124 light frame {:?} differs from the cascade frame {frame:?}",
        prepared.frame()
    );
    let family = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("classifier renderer")?
        .family;
    Ok(move || {
        let mut prepared = Some(prepared);
        let mut produced = None;
        services::with_job_recording(&mut |rec| {
            ensure!(rec.key == Some(key), "MV-08 recording changed before CS123..CS130");
            let classification = prepared.take().context("classification recorded twice")?;
            let initialized = super::cascade_live::take_initialized(key, frame)?;
            // SAFETY: frame-owned range 70 primary outside rendering on the renderer family;
            // every input was resolved above and the clear receipt is this frame's.
            produced = Some(unsafe { classification.record(rec, image, family, initialized) }?);
            Ok(())
        })?;
        let produced = produced.context("classification not recorded")?;
        let commands = produced.commands.get();
        super::log_once("cascade-classify-recorded", || {
            format!(
                "MV-08 CS123..CS130 recorded {commands} dispatches quads={} key={key:?} (row 89 {ROW89_SITE:08X}, row 99 {ROW99_SITE:08X})",
                quads.count()
            )
        });
        reveal::publish_classified(reveal::Classified {
            key,
            frame,
            owner,
            quads,
            produced,
            primary,
        })?;
        Ok(commands)
    })
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;

    #[test]
    fn empty_slots_require_paired_stage_class_and_offset() {
        let p = ResourcePath::user(4, 0x20);
        assert!(empty_path(124, HISTORY_A, Table::A, &p));
        assert!(!empty_path(124, HISTORY_B, Table::A, &p));
        assert!(!empty_path(123, HISTORY_A, Table::A, &p));
        assert!(!empty_path(124, HISTORY_A, Table::B, &p));
        assert!(!empty_path(124, H_A4C0, Table::B, &ResourcePath::user(2, 0x70)));
    }

    const OWNER: u64 = 0x10000;

    #[test]
    fn owner_depth_requires_the_qword_gate_and_selected_owner() -> Result<()> {
        let mut t = FakeTitle::default();
        let image = ImageInput {
            engine_backing: 0x20000,
            publication: NonZeroU64::new(3).unwrap(),
            image: vk::Image::from_raw(1),
            view: vk::ImageView::from_raw(2),
            format: vk::Format::R32G32_SFLOAT,
            usage: vk::ImageUsageFlags::SAMPLED,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
            total_mips: 1,
            total_layers: 1,
            backing_extent: [16, 16],
            lease: Arc::new(1u8),
        };
        let sources = BTreeMap::from([(CLUSTER_DEPTH, Src::Scene(image.clone()))]);
        t.put_u64(Addr::Global(title::CLASSIFIER_OWNER_CELL), OWNER);
        assert!(owner_depth(&t, OWNER, &sources).is_err());
        t.put_u64(Addr::Global(OWNER_DEPTH_GATE), 1 << 32);
        assert!(owner_depth(&t, OWNER + 8, &sources).is_err());
        assert!(owner_depth(&t, OWNER, &BTreeMap::new()).is_err());
        let Src::Scene(alias) = owner_depth(&t, OWNER, &sources)? else { panic!("missing scene 19") };
        assert!(Arc::ptr_eq(&alias.lease, &image.lease));
        assert_eq!((alias.view, alias.publication), (image.view, image.publication));
        t.put_u64(Addr::Global(title::CLASSIFIER_OWNER_CELL), 0);
        assert!(owner_depth(&t, 0, &sources).is_err());
        Ok(())
    }

    #[test]
    fn owner_depth_uses_only_the_two_b529_links() {
        use sv_shader::ImageDim;
        let image = |dim, arrayed, ms, comp| DescKind::SampledImage { dim, arrayed, ms, comp };
        let valid = image(ImageDim::D2, false, false, Comp::Float);
        for (ordinal, root) in [(123, 0), (124, 2)] {
            let path = ResourcePath::user(root, 0x3a0);
            let check = |table, path: &ResourcePath, kind: &DescKind| {
                inherited_sample(OWNER_DEPTH, ordinal, table, path, kind)
            };
            assert!(check(Table::B, &path, &valid).is_ok());
            assert!(check(Table::A, &path, &valid).is_err());
            assert!(check(Table::B, &ResourcePath::user(root ^ 2, 0x3a0), &valid).is_err());
            assert!(check(Table::B, &ResourcePath::user(root, 0x3c0), &valid).is_err());
            for wrong in [
                image(ImageDim::D3, false, false, Comp::Float),
                image(ImageDim::D2, true, false, Comp::Float),
                image(ImageDim::D2, false, true, Comp::Float),
                image(ImageDim::D2, false, false, Comp::Uint),
            ] {
                assert!(check(Table::B, &path, &wrong).is_err());
            }
            assert!(inherited_sample(OWNER_DEPTH, 125, Table::B, &path, &valid).is_err());
        }
    }

    #[test]
    fn cs124_inherited_inputs_are_distinct() {
        for (hash, offset, comp) in [(FULL_MASK, 0x90, Comp::Uint), (CLUSTER_DEPTH, 0xd0, Comp::Float)] {
            let path = ResourcePath::user(4, offset);
            let image = |comp| DescKind::SampledImage {
                dim: sv_shader::ImageDim::D2, arrayed: false, ms: false, comp,
            };
            assert!(inherited_sample(hash, 124, Table::B, &path, &image(comp)).is_ok());
            assert!(inherited_sample(hash, 123, Table::B, &path, &image(comp)).is_err());
            assert!(inherited_sample(hash, 124, Table::D, &path, &image(comp)).is_err());
            assert!(inherited_sample(hash, 124, Table::B, &ResourcePath::user(4, offset ^ 0x40), &image(comp)).is_err());
            assert!(inherited_sample(hash, 124, Table::B, &path, &image(Comp::Sint)).is_err());
        }
    }

    #[test]
    fn streamed_classifier_requires_known_2d_view() {
        assert!(check_streamed_shape(Some(vk::ImageViewType::TYPE_2D)).is_ok());
        for shape in [None, Some(vk::ImageViewType::CUBE), Some(vk::ImageViewType::TYPE_2D_ARRAY)] {
            assert!(check_streamed_shape(shape).is_err());
        }
    }

    #[test]
    fn classifier_reads_current_aux_constants_and_word() -> Result<()> {
        let mut t = FakeTitle::default();
        t.put_u64(Addr::Global(title::AUX_ROOT_CELL), OWNER);
        t.put(Addr::Ptr(OWNER + 0x33c), &31u16.to_le_bytes());
        t.put(Addr::Ptr(OWNER + 0x370), &[42; 240]);
        let (word, row) = aux_binding(&t, 240)?;
        assert_eq!((word >> 2, row), (7, vec![42; 240]));
        t.put(Addr::Ptr(OWNER + 0x45f), &[99]);
        assert_eq!(aux_binding(&t, 240)?.1[239], 99);
        assert!(aux_binding(&t, 239).is_err());
        t.put_u64(Addr::Global(title::AUX_ROOT_CELL), u64::MAX);
        assert!(aux_binding(&t, 240).is_err());
        Ok(())
    }

    #[test]
    fn rows_capture_in_stock_order_before_recording() {
        let order = std::cell::RefCell::new(Vec::new());
        let c = run_rows(
            || {
                order.borrow_mut().push("row88");
                Ok(1u8)
            },
            || {
                order.borrow_mut().push("row89 payloads");
                Err::<u8, _>(anyhow::anyhow!("payload failed"))
            },
            || {
                order.borrow_mut().push("row89 lights");
                Ok(3u8)
            },
        );
        // A failed CPU row reaches row 99 (reported there), later rows still ran.
        assert_eq!(*c.row88.as_ref().unwrap(), 1);
        assert!(c.payloads.is_err());
        assert_eq!(*c.lights.as_ref().unwrap(), 3);
        assert_eq!(*order.borrow(), ["row88", "row89 payloads", "row89 lights"]);
    }

    #[test]
    fn row89_publishes_f86_before_failed_light_capture() -> Result<()> {
        use sv_prim::bind_tables::ring::{RingLimits, RingMemory, RingPage};
        struct Heap;
        impl RingMemory for Heap {
            fn allocate(&mut self, size: u64) -> Result<RingPage> {
                let mut bytes = vec![0u128; size.div_ceil(16) as usize].into_boxed_slice();
                Ok(RingPage {
                    buffer: vk::Buffer::null(),
                    memory: vk::DeviceMemory::null(),
                    memory_offset: 0,
                    mapped: std::ptr::NonNull::new(bytes.as_mut_ptr().cast()).unwrap(),
                    size,
                    coherent: true,
                    lease: Arc::new(bytes),
                })
            }
        }
        let limits = RingLimits {
            min_storage_buffer_offset_alignment: 16,
            min_uniform_buffer_offset_alignment: 16,
            min_texel_buffer_offset_alignment: 16,
            non_coherent_atom_size: 16,
        };
        let mut ring = FrameRing::new(Box::new(Heap), limits, 1024);
        let mut tables = BindTables::new(true);
        let bytes = std::array::from_fn::<_, 560, _>(|i| i as u8);
        let captured = run_rows(
            || Ok(()),
            || publish_reveal(&mut tables, &mut ring, 0x159, &bytes),
            || Err::<(), _>(anyhow::anyhow!("lights unavailable")),
        );
        assert!(captured.lights.is_err());
        let slice = captured.payloads?;
        assert!(publish_reveal(&mut tables, &mut ring, 0, &bytes).is_err());
        let Some(Bound::Transient(bound)) = tables.gfx.get(SlotClass::C3, 86) else {
            bail!("missing F86");
        };
        assert_eq!(bound.slice.ring().unwrap().cpu_ptr(), slice.cpu_ptr());
        assert_eq!(bound.generation, slice.generation);
        // SAFETY: this test owns the ring and keeps the immutable slice alive.
        assert_eq!(unsafe { slice.bytes() }, &bytes);
        assert!(matches!(tables.compute.as_ref().unwrap().get(SlotClass::C3, 86), Some(Bound::Null)));
        Ok(())
    }

    #[test]
    fn classifier_block_stores_v169_at_owner_0x100() {
        let mut payload = [0u8; 0x50];
        payload[0x4C..0x50].copy_from_slice(&9u32.to_le_bytes());
        let b = classifier_block(&payload, 1400);
        assert_eq!(&b[0x48..0x4C], &1400u32.to_le_bytes());
        // +0x104 quad count untouched (PreparedClassification joins it to the planes).
        assert_eq!(&b[0x4C..0x50], &9u32.to_le_bytes());
        assert_eq!(&b[..0x48], &payload[..0x48]);
    }

    #[test]
    fn empty_light_arrays_bind_whole_texels() {
        assert_eq!(light_bytes(&[], 12).len(), 24);
        assert_eq!(light_bytes(&[], 2).len(), 4);
        assert_eq!(light_bytes(&[1; 36], 12).len(), 36);
    }

    #[test]
    fn d9865c25_takes_bf00008_only_under_the_stock_masks() -> Result<()> {
        let default = ViewPick::Default(DefaultKind::TransparentBlack2d);
        let image = ViewPick::Wrapper { cell: BF00008_WRAPPER, scene: None };
        let mut t = FakeTitle::default();
        assert_eq!(d9865c25_pick(&t)?, default);
        t.put_u64(Addr::Global(E676600_MASK), 0b0110);
        t.put_u64(Addr::Global(C2FD0A0_MASK), 0b0100);
        // Masks intersect but byte BF032F6 bit 0 is clear.
        t.put_u8(Addr::Global(BF032F6_FLAG), 2);
        assert_eq!(d9865c25_pick(&t)?, default);
        t.put_u8(Addr::Global(BF032F6_FLAG), 3);
        assert_eq!(d9865c25_pick(&t)?, image);
        // Disjoint masks: the default even with the flag set.
        t.put_u64(Addr::Global(C2FD0A0_MASK), 0b1000);
        assert_eq!(d9865c25_pick(&t)?, default);
        Ok(())
    }

    #[test]
    fn e34dd70e_takes_bf0e628_when_wrapper_and_object_exist() -> Result<()> {
        let mut t = FakeTitle::default();
        assert_eq!(e34dd70e_pick(&t)?, ViewPick::Default(DefaultKind::BlackOpaque2d));
        // Wrapper set, object [wrapper+8] null (stock reads it whenever the wrapper is nonzero).
        t.put_u64(Addr::Global(BF0E628_WRAPPER), 0x5000);
        t.put_u64(Addr::Ptr(0x5008), 0);
        assert_eq!(e34dd70e_pick(&t)?, ViewPick::Default(DefaultKind::BlackOpaque2d));
        t.put_u64(Addr::Ptr(0x5008), 0x6000);
        assert_eq!(
            e34dd70e_pick(&t)?,
            ViewPick::Wrapper { cell: BF0E628_WRAPPER, scene: None }
        );
        Ok(())
    }

    #[test]
    fn six_semantics_follow_the_p2c_owner_table() -> Result<()> {
        let mut t = FakeTitle::default();
        // Stock reads owner[270] unconditionally (0643B3A0:305): map it.
        t.put_u8(Addr::Ptr(OWNER + OWNER_A4C0_ENABLE), 0);
        // Gate false: A4C0 / A4D0 companion are not bound by stock.
        let p = picks(&t, OWNER)?;
        let hashes: Vec<u32> = p.iter().map(|(h, _)| *h).collect();
        assert_eq!(hashes, [H_SECOND_TILE, H_BF00008, H_MOTION0, H_A4C0, H_A4D0_COMPANION, H_BF0E628]);
        assert_eq!(p[0].1, ViewPick::Wrapper { cell: second_tile_cell(), scene: Some(20) });
        assert_eq!(p[2].1, ViewPick::Wrapper { cell: motion0_cell(), scene: None });
        assert_eq!(p[3].1, ViewPick::Unbound(A4C0_GATE_FALSE));
        assert_eq!(p[4].1, ViewPick::Unbound(A4C0_GATE_FALSE));
        // owner[270] set but A4C0 null: still unbound.
        t.put_u8(Addr::Ptr(OWNER + OWNER_A4C0_ENABLE), 1);
        assert!(!a4c0_enabled(&t, OWNER)?);
        t.put_u64(Addr::Global(a4c0_cell()), 0x7000);
        assert!(a4c0_enabled(&t, OWNER)?);
        let p = picks(&t, OWNER)?;
        assert_eq!(p[3].1, ViewPick::Wrapper { cell: a4c0_cell(), scene: Some(24) });
        assert_eq!(p[4].1, ViewPick::Storage { cell: a4d0_companion_cell(), scene: 25 });
        // Only bit 0 of owner[270] counts (u8 & bool).
        t.put_u8(Addr::Ptr(OWNER + OWNER_A4C0_ENABLE), 2);
        assert_eq!(picks(&t, OWNER)?[3].1, ViewPick::Unbound(A4C0_GATE_FALSE));
        Ok(())
    }

    #[test]
    fn unbound_and_unresolved_picks_are_named_refusals() {
        let t = FakeTitle::default();
        let publication = NonZeroU64::new(1).unwrap();
        match resolve_pick(&t, 0, ViewPick::Unbound(A4C0_GATE_FALSE), publication) {
            Src::Refused(why) => assert!(why.contains("keeps the previous slot value"), "{why}"),
            _ => panic!("unbound slot resolved"),
        }
        // Null storage cell / null wrapper / non-native default: refused, never substituted.
        for pick in [
            ViewPick::Storage { cell: a4d0_companion_cell(), scene: 25 },
            ViewPick::Wrapper { cell: second_tile_cell(), scene: Some(20) },
            ViewPick::Default(DefaultKind::BlackOpaque2d),
        ] {
            assert!(matches!(resolve_pick(&t, 0, pick, publication), Src::Refused(_)), "{pick:?}");
        }
    }

    #[test]
    fn owner_words_and_owned_fields_follow_contract_n() {
        let mut seen = std::collections::BTreeSet::new();
        for (h, _) in OWNER_WORDS {
            assert!(seen.insert(h), "{h:08x} twice");
        }
        assert_eq!(owned(0x7BBD_A276), Some(0x28));
        assert_eq!(owned(0xDBF6_3774), Some(0x40));
        assert_eq!(owned(0x5D60_8F34), Some(0x48));
        assert_eq!(owned(H_CONSTANTS), None);
        let word = |h| OWNER_WORDS.iter().find(|(x, _)| *x == h).map(|(_, o)| *o);
        assert_eq!(word(OWNER_DEPTH), Some(0x8A));
        assert_eq!(word(H_SECOND_TILE), Some(0x8C));
        assert_eq!(word(H_BF00008), Some(0x94));
        assert_eq!(word(H_MOTION0), Some(0x96));
        assert_eq!(word(H_A4C0), Some(0x9A));
        assert_eq!(word(H_A4D0_COMPANION), Some(0x9C));
        assert_eq!(word(H_BF0E628), Some(0xA8));
    }
}
