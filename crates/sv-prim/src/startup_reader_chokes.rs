//! Reader choke points for the empty and menu frame (target/census/readers.md).
//!
//! ELF VAs; PE RVA = VA + 0x10000. The primitive owners (texfamily, rawview,
//! misc, keyedtarget, textureview) leave the console slots null or put a
//! host token where the stock readers expect console words. This module is the
//! single place where those readers meet native resources:
//!
//! * `SELECT`  `01989580` PrepareSelectedRenderTargets entry. For every
//!   selected native colour slot (mask ESI, count ctx+1251C, views ctx+124D0)
//!   and the native depth view (ctx+12510, gated by DL like the stock depth
//!   arm), record the first-use initialisation of the Vulkan image (creation
//!   clear colour when the backing requested one, otherwise an UNDEFINED
//!   transition) and move it to its attachment layout on the active recording.
//!   The stock body then continues: native backings carry no console metadata
//!   (+5A/+5C stay zero because 01BCC4E0 never ran), so its fast-clear
//!   materialisation and clear-state DMA arms skip them, and id 0 skips the
//!   registry bookkeeping.
//! * `MATERIALIZE` `01989C88` / `0002DDBC` -> `001945B0`. Console fast-clear
//!   expansion. A native record here contradicts the gate above (or is a
//!   deferred clear op copied from a native view), so it is a focused stop.
//! * `RT-COLOR` `0012A4D5` / `RT-DEPTH` `0012A541` (inside 00129BB0 dirty bit
//!   0x400000). Native attachment: skip `sceAgcDcbSetCxRegistersIndirect`
//!   (the "register list" would be a TXF1 token) and publish the attachment to
//!   the native attachment service. Stock views pack unchanged.
//! * Descriptor reads in `0006E830` (DRAW-AUTO), `0008DF30` (DRAW-INDEXED) and
//!   `0026A900` (COPY): resolve the slot's view through the primitive owners.
//!   Stock views replay. Native views are recorded as typed bindings and stop:
//!   the draw/copy operations themselves are not lowered yet, and copying a
//!   host token (or a null +18) as a T#/V# is never valid.
//!
//! Status protocol for every bridge: 0 stock, 1 native, 2 focused stop.

#![allow(unexpected_cfgs, dead_code)]

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};
use sv_frame::resource_access::{AccessState, PlannedBarrier, SubRange, Want};

/// Resolved ELF VA of a named retail symbol, as the `u32` site key the thunks pass.
macro_rules! v {
    ($name:literal) => {
        sv_core::sym!($name) as u32
    };
}

pub const STOCK: u32 = 0;
pub const NATIVE: u32 = 1;
pub const STOP: u32 = 2;

/// Engine call sites the thunks identify themselves by (ELF VAs resolved from the symbol sidecar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    Select,
    Materialize,
    DeferredClear,
    RtColor,
    RtDepth,
    DepthArm,
}

impl Site {
    pub fn va(self) -> u32 {
        match self {
            Site::Select => v!("PrepareSelectedRenderTargets"),
            Site::Materialize => v!("prepare_call_materialize_color_target"),
            Site::DeferredClear => v!("deferred_call_materialize_color_target"),
            Site::RtColor => v!("ReaderChokesSite4"),
            Site::RtDepth => v!("ReaderChokesSite6"),
            Site::DepthArm => v!("ReaderDepthArmDepthArm"),
        }
    }
}

impl From<Site> for u32 {
    fn from(site: Site) -> u32 {
        site.va()
    }
}

pub const SITE_SELECT: Site = Site::Select;
pub const SITE_MATERIALIZE: Site = Site::Materialize;
pub const SITE_DEFERRED_CLEAR: Site = Site::DeferredClear;
pub const SITE_RT_COLOR: Site = Site::RtColor;
pub const SITE_RT_DEPTH: Site = Site::RtDepth;
/// Descriptor read sites: (ELF VA, choke, copy bytes).
pub static READ_SITES: LazyLock<[(u32, &str, u8); 10]> = LazyLock::new(|| {
    [
        (v!("ReaderChokesReadsAnchor10"), "DRAW-AUTO", 16),
        (v!("ReaderChokesReadsAnchor11"), "DRAW-AUTO", 32),
        (v!("ReaderChokesReadsAnchor12"), "DRAW-AUTO", 16),
        (v!("ReaderChokesReadsAnchor13"), "DRAW-AUTO", 32),
        (v!("ReaderChokesReadsAnchor14"), "DRAW-INDEXED", 16),
        (v!("ReaderChokesReadsAnchor15"), "DRAW-INDEXED", 32),
        (v!("ReaderChokesReadsAnchor16"), "DRAW-INDEXED", 16),
        (v!("ReaderChokesReadsAnchor17"), "DRAW-INDEXED", 32),
        (v!("ReaderChokesReadsAnchor18"), "COPY", 32),
        (v!("ReaderChokesReadsAnchor19"), "COPY", 32),
    ]
});

/// r41-h1: slot-table descriptor copies (`mov reg,[view+18h]; vmov load [reg]`) of the remaining
/// stock draw/dispatch emitters, `(ELF site, emitter entry)`. Each emitter copies the views bound
/// through the context vtable `0A3DC2C8` (`+0x98` = `00226C20` stores the pointer in `ctx+0x39C0`,
/// pointer copy only) from `ctx+0x40` / `ctx+0x39C0` into its user-data tables; `085267F0` is the
/// table copy of the SH bind builder `002EC680` (shared tail of every pass body) and `00B76890` the
/// scheduled-compute flush of the dispatch `00226E30`. Static ELF scan, see
/// `tools/census/r41_h1/guard_sites.json`. The thunk only calls in when `[view+0x18]` is null,
/// so stock views and every non-null native token keep their exact stock path.
pub static SLOT_READ_SITES: LazyLock<[(u32, u32); 96]> = LazyLock::new(|| {
    [
        (v!("DrawDirectIndexedReader"), v!("EmitRetailDrawIndirectStateFlush_115B0")),
        (v!("DrawIndirectReader0"), v!("EmitRetailDrawIndirectStateFlush_115B0")),
        (v!("DrawIndirectReader1"), v!("EmitRetailDrawIndirectStateFlush_115B0")),
        (v!("DrawIndirectReader2"), v!("EmitRetailDrawIndirectStateFlush_115B0")),
        (v!("DrawInstancedIndexedReader"), v!("EmitRetailDrawIndirectStateFlush_14620")),
        (v!("DrawIndirectInstanceReader0"), v!("EmitRetailDrawIndirectStateFlush_14620")),
        (v!("DrawIndirectInstanceReader1"), v!("EmitRetailDrawIndirectStateFlush_14620")),
        (v!("DrawIndirectInstanceReader2"), v!("EmitRetailDrawIndirectStateFlush_14620")),
        (v!("ReaderChokesSlotReadsAnchor20"), v!("DrawRetailDirectIndexAuto")),
        (v!("DrawDirectIndexReader"), v!("DrawRetailDirectIndexAuto")),
        (v!("ReaderChokesSlotReadsAnchor23"), v!("DrawRetailDirectIndexAuto")),
        (v!("ReaderChokesSlotReadsAnchor25"), v!("DrawRetailDirectIndexAuto")),
        (v!("ReaderChokesSlotReadsAnchor27"), v!("EmitRetailComputeDispatchStateFlush_500F0")),
        (v!("ReaderChokesSlotReadsAnchor29"), v!("EmitRetailComputeDispatchStateFlush_500F0")),
        (v!("ReaderChokesSlotReadsAnchor31"), v!("EmitRetailComputeDispatchStateFlush_500F0")),
        (v!("ReaderChokesSlotReadsAnchor33"), v!("EmitRetailComputeDispatchStateFlush_500F0")),
        (v!("ReaderChokesSlotReadsAnchor35"), v!("EmitRetailDrawIndirectStateFlush_6B7D0")),
        (v!("ReaderChokesSlotReadsAnchor37"), v!("EmitRetailDrawIndirectStateFlush_6B7D0")),
        (v!("ReaderChokesSlotReadsAnchor39"), v!("EmitRetailDrawIndirectStateFlush_6B7D0")),
        (v!("ReaderChokesSlotReadsAnchor41"), v!("EmitRetailDrawIndirectStateFlush_6B7D0")),
        (v!("ReaderChokesSlotReadsAnchor43"), v!("EmitRetailDrawIndexIndirectStateFlush_71980")),
        (v!("ReaderChokesSlotReadsAnchor45"), v!("EmitRetailDrawIndexIndirectStateFlush_71980")),
        (v!("ReaderChokesSlotReadsAnchor47"), v!("EmitRetailDrawIndexIndirectStateFlush_71980")),
        (v!("ReaderChokesSlotReadsAnchor49"), v!("EmitRetailDrawIndexIndirectStateFlush_71980")),
        (v!("ReaderChokesSlotReadsAnchor51"), v!("ApplyRetailRectanglePassAndDrawState")),
        (v!("ReaderChokesSlotReadsAnchor53"), v!("ApplyRetailRectanglePassAndDrawState")),
        (v!("ReaderChokesSlotReadsAnchor55"), v!("ApplyRetailRectanglePassAndDrawState")),
        (v!("ReaderChokesSlotReadsAnchor57"), v!("ApplyRetailRectanglePassAndDrawState")),
        (v!("ReaderChokesSlotReadsAnchor59"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor61"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor63"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor65"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor67"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor69"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor71"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor73"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor75"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor77"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor79"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor81"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor83"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor85"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor87"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor89"), v!("RunRetailPassDrawIndirectAndDispatch_9B250")),
        (v!("ReaderChokesSlotReadsAnchor91"), v!("EmitRetailComputeDispatchStateFlush_AF2A0")),
        (v!("ReaderChokesSlotReadsAnchor93"), v!("EmitRetailComputeDispatchStateFlush_AF2A0")),
        (v!("ReaderChokesSlotReadsAnchor95"), v!("EmitRetailComputeDispatchStateFlush_AF2A0")),
        (v!("ReaderChokesSlotReadsAnchor97"), v!("EmitRetailComputeDispatchStateFlush_AF2A0")),
        (v!("ReaderChokesSlotReadsAnchor99"), v!("RunRetailRegularPostAdmissionOwner")),
        (v!("ReaderChokesSlotReadsAnchor101"), v!("RunRetailRegularPostAdmissionOwner")),
        (v!("ReaderChokesSlotReadsAnchor103"), v!("RunRetailRegularPostAdmissionOwner")),
        (v!("ReaderChokesSlotReadsAnchor105"), v!("RunRetailRegularPostAdmissionOwner")),
        (v!("ReaderChokesSlotReadsAnchor107"), v!("EmitRetailComputeDispatchStateFlush_F22A0")),
        (v!("ReaderChokesSlotReadsAnchor109"), v!("EmitRetailComputeDispatchStateFlush_F22A0")),
        (v!("ReaderChokesSlotReadsAnchor111"), v!("EmitRetailComputeDispatchStateFlush_F22A0")),
        (v!("ReaderChokesSlotReadsAnchor113"), v!("EmitRetailComputeDispatchStateFlush_F22A0")),
        (v!("ReaderChokesSlotReadsAnchor115"), v!("EmitRetailComputeDispatchStateFlush_F22A0")),
        (v!("ReaderChokesSlotReadsAnchor117"), v!("EmitRetailComputeDispatchStateFlush_F22A0")),
        (v!("ReaderChokesSlotReadsAnchor119"), v!("EmitRetailComputeDispatchStateFlush_F22A0")),
        (v!("ReaderChokesSlotReadsAnchor121"), v!("EmitRetailComputeDispatchStateFlush_F22A0")),
        (v!("ReaderChokesSlotReadsAnchor123"), v!("EmitRetailComputeDispatchStateFlush_1236D0")),
        (v!("ReaderChokesSlotReadsAnchor125"), v!("EmitRetailComputeDispatchStateFlush_1236D0")),
        (v!("ReaderChokesSlotReadsAnchor127"), v!("EmitRetailComputeDispatchStateFlush_1236D0")),
        (v!("ReaderChokesSlotReadsAnchor129"), v!("EmitRetailComputeDispatchStateFlush_1236D0")),
        (v!("ReaderChokesSlotReadsAnchor131"), v!("EmitRetailDrawIndexIndirectStateFlush_1279C0")),
        (v!("ReaderChokesSlotReadsAnchor133"), v!("EmitRetailDrawIndexIndirectStateFlush_1279C0")),
        (v!("ReaderChokesSlotReadsAnchor135"), v!("EmitRetailDrawIndexIndirectStateFlush_1279C0")),
        (v!("ReaderChokesSlotReadsAnchor137"), v!("EmitRetailDrawIndexIndirectStateFlush_1279C0")),
        (v!("ReaderChokesSlotReadsAnchor139"), v!("EmitRetailDrawIndexedWithCameraStateFlush")),
        (v!("ReaderChokesSlotReadsAnchor141"), v!("EmitRetailDrawIndexedWithCameraStateFlush")),
        (v!("ReaderChokesSlotReadsAnchor143"), v!("EmitRetailDrawIndexedWithCameraStateFlush")),
        (v!("ReaderChokesSlotReadsAnchor145"), v!("EmitRetailDrawIndexedWithCameraStateFlush")),
        (v!("ReaderChokesSlotReadsAnchor147"), v!("EmitRetailComputeDispatchStateFlush_14D220")),
        (v!("ReaderChokesSlotReadsAnchor149"), v!("EmitRetailComputeDispatchStateFlush_14D220")),
        (v!("ReaderChokesSlotReadsAnchor151"), v!("EmitRetailComputeDispatchStateFlush_14D220")),
        (v!("ReaderChokesSlotReadsAnchor153"), v!("EmitRetailComputeDispatchStateFlush_14D220")),
        (v!("ReaderChokesSlotReadsAnchor155"), v!("RunRetailPassDrawIndirectAndDispatch_2E2040")),
        (v!("ReaderChokesSlotReadsAnchor157"), v!("RunRetailPassDrawIndirectAndDispatch_2E2040")),
        (v!("ReaderChokesSlotReadsAnchor159"), v!("RunRetailPassDrawIndirectAndDispatch_2E2040")),
        (v!("ReaderChokesSlotReadsAnchor161"), v!("RunRetailPassDrawIndirectAndDispatch_2E2040")),
        (v!("ReaderChokesSlotReadsAnchor163"), v!("RunRetailPassDrawIndirectAndDispatch_301320")),
        (v!("ReaderChokesSlotReadsAnchor165"), v!("RunRetailPassDrawIndirectAndDispatch_301320")),
        (v!("ReaderChokesSlotReadsAnchor167"), v!("RunRetailPassDrawIndirectAndDispatch_301320")),
        (v!("ReaderChokesSlotReadsAnchor169"), v!("RunRetailPassDrawIndirectAndDispatch_301320")),
        (v!("ReaderChokesSlotReadsAnchor171"), v!("RetailAcbCondExecHelper_B76890")),
        (v!("ReaderChokesSlotReadsAnchor173"), v!("RetailAcbCondExecHelper_B76890")),
        (v!("ReaderChokesSlotReadsAnchor175"), v!("RetailAcbCondExecHelper_B76890")),
        (v!("ReaderChokesSlotReadsAnchor177"), v!("RetailAcbCondExecHelper_B76890")),
        (v!("ReaderChokesSlotReadsAnchor179"), v!("ReaderChokesSlotReadsSite180")),
        (v!("ReaderChokesSlotReadsAnchor181"), v!("ReaderChokesSlotReadsSite180")),
        (v!("ReaderChokesSlotReadsAnchor183"), v!("ReaderChokesSlotReadsSite180")),
        (v!("ReaderChokesSlotReadsAnchor185"), v!("ReaderChokesSlotReadsSite180")),
        (v!("ReaderChokesSlotReadsAnchor187"), v!("ResolveResourcePointersWithNullFallback")),
        (v!("ReaderChokesSlotReadsAnchor189"), v!("ResolveResourcePointersWithNullFallback")),
        (v!("ReaderChokesSlotReadsAnchor191"), v!("ResolveResourcePointersWithNullFallback")),
        (v!("ReaderChokesSlotReadsAnchor193"), v!("ResolveResourcePointersWithNullFallback")),
    ]
});

const CTX_COLOR_VIEWS: usize = 0x124D0;
const CTX_DEPTH_VIEW: usize = 0x12510;
const CTX_COLOR_COUNT: usize = 0x1251C;
const MAX_COLOR: usize = 8; // 124D0..12510
const VIEW_DESCRIPTOR: usize = 0x18; // sampled/buffer view: T#/V# pointer
const VIEW_BODY: usize = 0x20; // colour/depth attachment: register record
const BACKING_FLAGS: usize = 0x0E; // u16; 0x60 = creation clear requested
const TXF1: u32 = 0x3146_5854;

#[path = "startup_reader_image_access.rs"]
pub(crate) mod image_access;

pub type Lease = Arc<dyn Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageRole {
    Sampled,
    Color,
    Depth,
}

#[derive(Clone)]
pub enum NativeBinding {
    Image {
        owner: &'static str,
        role: ImageRole,
        image: vk::Image,
        view: vk::ImageView,
        format: vk::Format,
        extent: vk::Extent3D,
        usage: vk::ImageUsageFlags,
        range: vk::ImageSubresourceRange,
        /// Full backing counts (not the view endpoint).
        dimensions: (u32, u32),
        /// Creation clear value when the backing requested one (flags & 0x60).
        clear: Option<[f32; 4]>,
        lease: Lease,
    },
    Buffer {
        owner: &'static str,
        buffer: vk::Buffer,
        offset: vk::DeviceSize,
        range: vk::DeviceSize,
        shader_offset: u32,
        /// Element size in bytes captured with the view generation, when known.
        element_stride: Option<u32>,
        format: Option<vk::Format>,
        lease: Lease,
    },
}

impl std::fmt::Debug for NativeBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Image { owner, role, image, format, range, .. } => write!(
                f,
                "{owner} {role:?} image {image:?} {format:?} mips {}+{} layers {}+{}",
                range.base_mip_level, range.level_count, range.base_array_layer, range.layer_count
            ),
            Self::Buffer { owner, buffer, offset, range, shader_offset, .. } => write!(
                f,
                "{owner} buffer {buffer:?} [{offset:#x}+{range:#x}] shader offset {shader_offset}"
            ),
        }
    }
}

#[derive(Debug)]
pub enum Probe {
    Stock,
    Native(NativeBinding),
    Unresolved(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenState {
    None,
    Live,
    Retired,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Descriptor,
    Body,
}

unsafe fn rd<T: Copy>(p: usize) -> T {
    unsafe { (p as *const T).read_unaligned() }
}

// ------------------------------------------------------------------ sources

/// Extra owners (keyedtarget wrappers, textureview routes) plug in here.
pub type Resolver = fn(image: usize, record: usize) -> Option<NativeBinding>;
type EarlyResolver = fn(usize, usize, Field) -> Result<Option<NativeBinding>>;
static EARLY_RESOLVER: std::sync::OnceLock<EarlyResolver> = std::sync::OnceLock::new();

/// Install the composition's ordered, fallible probes ahead of generic owners.
pub fn register_early_resolver(resolve: EarlyResolver) {
    EARLY_RESOLVER.get_or_init(|| resolve);
}

static RESOLVERS: Mutex<Vec<Resolver>> = Mutex::new(Vec::new());

pub fn register_resolver(resolver: Resolver) -> Result<()> {
    let mut all = RESOLVERS.lock().ok().context("reader resolver lock poisoned")?;
    if !all.iter().any(|known| *known as usize == resolver as usize) {
        all.push(resolver);
    }
    Ok(())
}

mod owners {
    use super::*;
    use crate::{
        startup_prim_misc as misc, startup_prim_rawview as rawview, startup_prim_texfamily as texfamily,
    };

    struct MiscLease {
        image: usize,
        aux: usize,
    }
    impl Drop for MiscLease {
        fn drop(&mut self) {
            let _ = misc::with_owner(self.image, |owner| owner.release(self.aux));
        }
    }

    /// Pointer-identity classification of a texfamily token (never dereferenced).
    pub(super) fn token_state(word: usize) -> TokenState {
        #[cfg(feature = "fixture-support")]
        if fixture::enabled() { return fixture::token_state(word); }
        match texfamily::txd_guard(0, 0, word, 0) {
            None => TokenState::None,
            Some(-1) => TokenState::Retired,
            Some(_) => TokenState::Live,
        }
    }

    pub(super) fn probe(
        image: usize, record: usize, field: Field, streamed_type: &mut Option<vk::ImageViewType>, request_cube: bool,
    ) -> Result<Option<NativeBinding>> {
        #[cfg(feature = "fixture-support")]
        if fixture::enabled() { return fixture::probe(image, record, field); }
        // s686: whole seeded vertex/index shells carry a CPU mapping, not a descriptor.
        if let Some((buffer, range, format, lease)) = misc::count_store_parts(image, record) {
            return Ok(Some(NativeBinding::Buffer {
                owner: "count/stride", buffer, offset: 0, range, element_stride: None, shader_offset: 0, format, lease,
            }));
        }
        // Texfamily: resolve the native token the record carries (+0x20 body
        // word of colour/depth records, +0x18 of sampled views) through the
        // owner's token registry; console descriptor words are never read.
        let offset = if field == Field::Body { VIEW_BODY } else { VIEW_DESCRIPTOR };
        let token = unsafe { rd::<usize>(record + offset) };
        if let Some((owner_image, owner_record, backing, role, view, format, img, range)) =
            texfamily::resolve_token_with_format(token)
        {
            ensure!(
                owner_image == image && owner_record == record,
                "TXF1 token {token:#x} belongs to record {owner_record:#x}, read through {record:#x}"
            );
            let clear = texfamily::resolve_backing(image, backing).and_then(|b| {
                (unsafe { rd::<u16>(backing + BACKING_FLAGS) } & 0x60 != 0).then_some(b.clear)
            });
            // r78: an engine A8 (0x41) target stores the colour *alpha* in its single channel; the
            // native R8 identity view would receive R. No native consumer routes alpha to R yet.
            ensure!(
                !(matches!(role, texfamily::Role::ColorAttachment)
                    && img.attachment_route == texfamily::AttachmentRoute::AlphaToRed),
                "A8 (engine 0x41) colour target {record:#x} needs an alpha-to-red output route; no native consumer provides it"
            );
            let role = match role {
                texfamily::Role::Sampled => ImageRole::Sampled,
                texfamily::Role::ColorAttachment => ImageRole::Color,
                texfamily::Role::DepthAttachment => ImageRole::Depth,
            };
            return Ok(Some(NativeBinding::Image {
                owner: "texfamily", dimensions: (img.mips, img.layers),
                role,
                image: img.image,
                view,
                format,
                extent: img.extent,
                usage: img.usage,
                range,
                clear,
                lease: img.clone(),
            }));
        }
        if field == Field::Body {
            // 011E3B20 may pass a factory wrapper directly. Its +8 word is
            // an identity only. Never chase it into an unrelated backing.
            let backing = unsafe { rd::<usize>(record + 8) };
            if let Some(binding) = crate::startup_prim_keyedtarget::color_attachment(image, backing, record)? {
                return Ok(Some(binding));
            }
            if let Some(binding) = crate::startup_prim_keyedtarget::depth_attachment(image, backing, record)? {
                return Ok(Some(binding));
            }
        }
        // Streamed world textures: the embedded sampled view record of a backing seen at
        // 0133FEE0, matched by address only. Its native image over the resident levels, or the
        // logged placeholder of the same view shape when the texels are not held natively.
        if field == Field::Descriptor {
            if let Some((streamed, view_type)) = texfamily::streamed_binding_typed(image, record)? {
                let (streamed, view_type) = if request_cube && view_type == vk::ImageViewType::TYPE_2D {
                    match streamed.solid_cube() {
                        Some(cube) => (cube, vk::ImageViewType::CUBE),
                        None => (streamed, view_type),
                    }
                } else { (streamed, view_type) };
                *streamed_type = Some(view_type);
                return Ok(Some(NativeBinding::Image {
                    owner: if streamed.placeholder { texfamily::PLACEHOLDER_OWNER } else { texfamily::STREAMED_OWNER },
                    role: ImageRole::Sampled,
                    image: streamed.image.image,
                    view: streamed.view,
                    format: streamed.format,
                    extent: streamed.image.extent,
                    usage: streamed.image.usage,
                    range: streamed.range,
                    dimensions: (streamed.image.mips, streamed.image.layers),
                    clear: None,
                    lease: streamed.image.clone(),
                }));
            }
        }
        if let Some(raw) = rawview::acquire(image, record)? {
            let format = match raw.shape.class {
                rawview::ViewClass::Typed { format, .. } => Some(format),
                _ => None,
            };
            return Ok(Some(NativeBinding::Buffer {
                owner: "rawview",
                buffer: raw.buffer,
                offset: raw.offset,
                range: raw.range,
                element_stride: Some(raw.shape.class.element_stride()),
                shader_offset: raw.shader_offset,
                format,
                lease: raw.clone(),
            }));
        }
        if let Some((descriptor, lease)) = misc::rotating_shell_binding(image, record)? {
            return Ok(Some(NativeBinding::Buffer {
                owner: "row189-shell", buffer: descriptor.buffer.context("shell alias without a buffer")?,
                offset: descriptor.offset, range: descriptor.range, element_stride: descriptor.element_stride, shader_offset: 0,
                format: descriptor.format, lease,
            }));
        }
        if misc::live_descriptor(image, record)?.is_some() {
            let descriptor = misc::with_owner(image, |owner| owner.retain(record))?
                .context("misc owner vanished during retain")?;
            let lease: Lease = Arc::new(MiscLease { image, aux: record });
            let buffer = descriptor.buffer.context("misc alias without a root buffer")?;
            return Ok(Some(NativeBinding::Buffer {
                owner: "misc",
                buffer,
                offset: descriptor.offset,
                range: descriptor.range,
                element_stride: descriptor.element_stride,
                shader_offset: 0,
                format: descriptor.format,
                lease,
            }));
        }
        // w2-01: placed/late 3D F10 storage aliases have a null guest slot.
        if field == Field::Descriptor {
            return crate::host_services::textureview_late_volume_binding(image, record);
        }
        Ok(None)
    }
}

#[cfg(feature = "fixture-support")]
pub mod fixture {
    use super::*;
    static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    pub fn enable() { ENABLED.store(true, std::sync::atomic::Ordering::Release); }
    pub fn enabled() -> bool { ENABLED.load(std::sync::atomic::Ordering::Acquire) }
    pub static FIXTURE: Mutex<Vec<(usize, usize, NativeBinding)>> = Mutex::new(Vec::new());
    /// Fixture tokens live in test-owned memory: TXF1 magic = retired token.
    pub(super) fn token_state(word: usize) -> TokenState {
        if word != 0 && word % 16 == 0 && unsafe { rd::<u32>(word) } == TXF1 {
            TokenState::Retired
        } else {
            TokenState::None
        }
    }
    pub(super) fn probe(image: usize, record: usize, _field: Field) -> Result<Option<NativeBinding>> {
        let all = FIXTURE.lock().ok().context("fixture lock")?;
        Ok(all.iter().find(|(i, r, _)| *i == image && *r == record).map(|(_, _, b)| b.clone()))
    }
}

fn probe(image: usize, record: usize, field: Field) -> Result<Probe> {
    probe_with_type(image, record, field, &mut None, false)
}

fn probe_with_type(
    image: usize, record: usize, field: Field, streamed_type: &mut Option<vk::ImageViewType>, request_cube: bool,
) -> Result<Probe> {
    *streamed_type = None;
    ensure!(record != 0, "null view record");
    if let Some(resolve) = EARLY_RESOLVER.get() {
        if let Some(binding) = resolve(image, record, field)? {
            return Ok(Probe::Native(binding));
        }
    }
    if let Some(binding) = owners::probe(image, record, field, streamed_type, request_cube)? {
        return Ok(Probe::Native(binding));
    }
    let resolvers = RESOLVERS.lock().ok().context("reader resolver lock poisoned")?.clone();
    for resolver in resolvers {
        if let Some(binding) = resolver(image, record) {
            return Ok(Probe::Native(binding));
        }
    }
    let offset = if field == Field::Descriptor { VIEW_DESCRIPTOR } else { VIEW_BODY };
    let word = unsafe { rd::<usize>(record + offset) };
    if field == Field::Body {
        // A stock body is the packed register record itself, not a pointer:
        // never dereference it. Live texfamily tokens were matched by address
        // in owners::probe (owner_of_token compares pointers only).
        let _ = word;
        return Ok(Probe::Stock);
    }
    if word == 0 {
        return Ok(Probe::Unresolved("view record has null +18 and no native owner"));
    }
    if owners::token_state(word) != TokenState::None {
        return Ok(Probe::Unresolved("view +18 is a TXF1 token without a live owner record"));
    }
    Ok(Probe::Stock)
}

/// Native binding behind a class-A context slot (`ctx+0x40+8*slot` holding `record`), for bind
/// builders that know the context. A record that is the context's own inline buffer record
/// (`00936560` / `01342DE0`, see `startup_ctx_inline_buffer`) is uploaded from the CPU bytes its
/// descriptor names; every other record resolves through [`resolve_binding`]. The caller has
/// already honoured the stock pending-constants word `ctx+0x6200+2*slot` (nonzero = CPU constants
/// source, tested first by the stock flush `0008E4E4`); `00933580` / `009252B0` clear it.
///
/// # Safety
/// `ctx` is the live renderer context the slot word was read from.
pub unsafe fn resolve_slot_binding(image: usize, ctx: usize, slot: u16, record: usize) -> Result<Option<NativeBinding>> {
    if let Some(binding) = unsafe { crate::startup_ctx_inline_buffer::bind(image, ctx, slot, record) }? {
        return Ok(Some(binding));
    }
    resolve_binding(image, record)
}

/// S3 §3: the native form of [`resolve_slot_binding`]'s inline arm: `Bound::Inline` carries the
/// CPU array directly (no `ctx+0x1E840+32*slot` address test); its bytes are uploaded now.
pub fn resolve_inline(image: usize, buffer: &crate::startup_ctx_inline_buffer::InlineBuffer) -> Result<NativeBinding> {
    // SAFETY: bind_cpu reads the CPU range only after the committed-memory check.
    unsafe { crate::startup_ctx_inline_buffer::bind_cpu(image, buffer) }
}

/// Native binding behind a guest view record, for the lowered draw/copy owners.
pub fn resolve_binding(image: usize, record: usize) -> Result<Option<NativeBinding>> {
    resolve_descriptor(image, record, &mut None, false)
}

fn resolve_descriptor(
    image: usize, record: usize, streamed_type: &mut Option<vk::ImageViewType>, request_cube: bool,
) -> Result<Option<NativeBinding>> {
    Ok(match probe_with_type(image, record, Field::Descriptor, streamed_type, request_cube)? {
        Probe::Native(binding) => Some(binding),
        Probe::Stock => None,
        Probe::Unresolved(why) => bail!("view {record:#x}: {why}"),
    })
}

/// Keep the streamed view type together with its generation lease. Ordinary
/// texfamily records retain their existing type lookup. Other owners may
/// supply a native binding without exposing a view type.
pub fn resolve_binding_with_view_type(
    image: usize, record: usize,
) -> Result<Option<(NativeBinding, Option<vk::ImageViewType>)>> {
    resolve_sampled_shape(image, record, false)
}

/// Only a producer-proven solid texture has a second representation.
/// The original resolver order, typed view and generation lease stay together.
pub fn resolve_sampled_shape(
    image: usize, record: usize, request_cube: bool,
) -> Result<Option<(NativeBinding, Option<vk::ImageViewType>)>> {
    let mut view_type = None;
    let Some(binding) = resolve_descriptor(image, record, &mut view_type, request_cube)? else { return Ok(None) };
    if view_type.is_none() && matches!(&binding, NativeBinding::Image { .. }) {
        view_type = crate::startup_prim_texfamily::view_type_of(image, record);
    }
    Ok(Some((binding, view_type)))
}

#[cfg(test)]
#[test]
fn typed_descriptor_keeps_stock_and_unresolved_distinct() {
    let image = 0x5701_a000;
    let mut shell = [0usize; 16];
    let record = shell.as_mut_ptr() as usize;
    for rec in [0, record] {
        let expected = resolve_binding(image, rec).unwrap_err();
        let typed = resolve_binding_with_view_type(image, rec).unwrap_err();
        assert_eq!(typed.to_string(), expected.to_string());
    }
    // An ordinary nonzero descriptor outside the native token pool.
    shell[VIEW_DESCRIPTOR / size_of::<usize>()] = 1;
    let record = shell.as_ptr() as usize;
    assert!(resolve_binding(image, record).unwrap().is_none());
    assert!(resolve_binding_with_view_type(image, record).unwrap().is_none());
}

// ----------------------------------------------------------------- recorder

/// The active ordered graphics recording, supplied by the frame owner.
pub struct Recording<'a> {
    pub device: &'a Device,
    pub command: vk::CommandBuffer,
    /// Recording generation (FrameGeneration::generation()). Per command slot,
    /// so it repeats across the three slots: never a completion key on its own.
    pub frame: u64,
    /// Full recording identity for by-key completion queries
    /// (`FrameCommands::generation_status`). `None` only for fixtures with no
    /// frame owner; a consumer that needs a GPU receipt refuses it.
    pub key: Option<sv_frame::FrameGeneration>,
    pub dynamic_rendering: bool,
    /// Keep a resource alive until this recording's fence (FrameCommands::retain).
    pub retain: &'a mut dyn FnMut(Lease) -> Result<()>,
}

/// Runs `work` on the active recording of `image`. Ok(false) = no recording.
pub type RecorderFn =
    fn(image: usize, work: &mut dyn FnMut(&mut Recording<'_>) -> Result<()>) -> Result<bool>;
static RECORDER: Mutex<Option<RecorderFn>> = Mutex::new(None);

pub fn register_recorder(recorder: RecorderFn) -> Result<()> {
    *RECORDER.lock().ok().context("reader recorder lock poisoned")? = Some(recorder);
    Ok(())
}

#[track_caller]
pub fn with_recording(image: usize, work: &mut dyn FnMut(&mut Recording<'_>) -> Result<()>) -> Result<()> {
    ensure!(try_with_recording(image, work)?, "no active native recording");
    Ok(())
}

/// GPU breadcrumbs (AE, `SKYLINEVICE_GPU_BREADCRUMBS=1`): a checkpoint before and after each
/// recorder callback, labelled with the calling recorder's source location (`va` = line).
fn breadcrumb(rec: &Recording<'_>, at: &'static std::panic::Location<'static>, phase: sv_vkcore::vk_diag::Phase) {
    if !sv_vkcore::vk_diag::active() {
        return;
    }
    unsafe {
        sv_vkcore::vk_diag::mark(
            rec.command,
            sv_vkcore::vk_diag::Crumb {
                label: at.file(),
                va: at.line(),
                invocation: 0,
                frame_generation: rec.frame,
                phase,
            },
        )
    };
}

/// A producer with an idle-queue path may distinguish absence of a command
/// buffer from a failure while recording. A failed callback is not retryable.
#[track_caller]
pub fn try_with_recording(image: usize, work: &mut dyn FnMut(&mut Recording<'_>) -> Result<()>) -> Result<bool> {
    let recorder = RECORDER
        .lock()
        .ok()
        .context("reader recorder lock poisoned")?;
    if !sv_vkcore::vk_diag::active() {
        return recorder.map_or(Ok(false), |run| run(image, work));
    }
    let at = std::panic::Location::caller();
    let mut marked = |rec: &mut Recording<'_>| -> Result<()> {
        breadcrumb(rec, at, sv_vkcore::vk_diag::Phase::Enter);
        let result = work(rec);
        breadcrumb(rec, at, sv_vkcore::vk_diag::Phase::Exit);
        result
    };
    recorder.map_or(Ok(false), |run| run(image, &mut marked))
}

// -------------------------------------------------------- image state

/// One subresource's (or a whole image's) layout and last use.
type Tracked = AccessState;

#[derive(Default)]
struct State {
    /// S1 RA 2.2.3: per-subresource state per (image base, VkImage), a
    /// [`sv_frame::resource_access::SubresourceTracker`] over (mip, layer) with the aspect fixed by the
    /// image format. Whole-image owners use it as one cell until a ranged
    /// declaration fixes the mip/layer counts. Absent = never written.
    images: HashMap<(usize, u64), image_access::ImageTracker>,
    partial_uploads: HashSet<(usize, u64)>,
    /// Native attachments published by RT-EMIT per (image base, ctx).
    targets: HashMap<(usize, usize), Targets>,
    unlowered: Vec<UnloweredRead>,
    /// AG2: per-recording journal of the image state each recording replaced.
    journals: HashMap<sv_frame::FrameGeneration, Journal>,
}

/// AG2: the tracker entries a recording changed, as they were before its first change (one
/// save per image per recording, in save order). Restored on abort, dropped on acceptance.
#[derive(Default)]
struct Journal {
    saved: HashSet<(usize, u64)>,
    order: Vec<JournalEntry>,
}

struct JournalEntry {
    key: (usize, u64),
    tracker: Option<image_access::ImageTracker>,
    partial: bool,
}

thread_local! {
    /// AG2: >0 while a write on this thread records an external producer's state (a separate,
    /// already submitted upload), which an abort of the open frame recording must not undo.
    static JOURNAL_SUSPENDED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    #[cfg(test)]
    static TEST_RECORDING: std::cell::Cell<Option<sv_frame::FrameGeneration>> = const { std::cell::Cell::new(None) };
}

/// AG2: the recording a tracker write on this thread belongs to: the recording open on this
/// thread ([`sv_frame::startup_frame_commands::current_recording`]), unless suspended.
fn journal_key() -> Option<sv_frame::FrameGeneration> {
    if JOURNAL_SUSPENDED.with(|depth| depth.get()) != 0 {
        return None;
    }
    #[cfg(test)]
    if let Some(key) = TEST_RECORDING.with(|key| key.get()) {
        return Some(key);
    }
    sv_frame::startup_frame_commands::current_recording()
}

/// AG2: save the entry of `key` into the active recording's journal before its first change in
/// that recording. Call inside the state lock, before mutating `s.images` / `s.partial_uploads`.
fn journal_save(s: &mut State, key: (usize, u64)) {
    let Some(frame) = journal_key() else { return };
    let journal = s.journals.entry(frame).or_default();
    if journal.saved.insert(key) {
        journal.order.push(JournalEntry {
            key,
            tracker: s.images.get(&key).cloned(),
            partial: s.partial_uploads.contains(&key),
        });
    }
}

/// AG2: retirement wins over a journal: a retired image's saved entry is never restored.
fn journal_forget(s: &mut State, retired: impl Fn((usize, u64)) -> bool) {
    for journal in s.journals.values_mut() {
        journal.order.retain(|entry| !retired(entry.key));
        journal.saved.retain(|key| !retired(*key));
    }
}

/// AG2: run `work` with tracker writes on this thread outside the open recording's journal: for
/// state left by an external producer whose own submission already executed or was accepted
/// (texture uploads), which an abort of the frame recording does not undo.
pub fn outside_recording_journal<T>(work: impl FnOnce() -> T) -> T {
    struct Resume;
    impl Drop for Resume {
        fn drop(&mut self) {
            JOURNAL_SUSPENDED.with(|depth| depth.set(depth.get() - 1));
        }
    }
    JOURNAL_SUSPENDED.with(|depth| depth.set(depth.get() + 1));
    let _resume = Resume;
    work()
}

/// AG2 (`sv_frame` recording hook, abort): restore every tracker entry recording `frame`
/// changed, in reverse save order; an image retired meanwhile is skipped. Re-queues the
/// first-init clears the recording consumed.
pub fn journal_abort(frame: sv_frame::FrameGeneration) {
    let restored = with_state(|s| {
        let Some(journal) = s.journals.remove(&frame) else { return 0 };
        let count = journal.order.len();
        for entry in journal.order.into_iter().rev() {
            match entry.tracker {
                Some(tracker) => s.images.insert(entry.key, tracker),
                None => s.images.remove(&entry.key),
            };
            if entry.partial {
                s.partial_uploads.insert(entry.key);
            } else {
                s.partial_uploads.remove(&entry.key);
            }
        }
        count
    });
    let requeued = first_init::journal_abort(frame);
    match restored {
        Ok(count) if count != 0 || requeued != 0 => {
            sv_core::startup_guard_log::observe_once("reader tracker journal restore", frame.generation(), || {
                format!(
                    "SkylineVice reader image tracker: aborted recording {frame:?} restored {count} image state(s), re-queued {requeued} first-init clear(s)"
                )
            });
        }
        Ok(_) => {}
        Err(error) => sv_core::startup_guard_log::observe_once("reader tracker journal restore failed", 0, || {
            format!("SkylineVice reader image tracker: abort restore of {frame:?} failed: {error:#}")
        }),
    }
}

/// AG2 (`sv_frame` recording hook, queue acceptance of a final or segment submission): the
/// recording's tracker changes are final.
pub fn journal_accepted(frame: sv_frame::FrameGeneration) {
    if let Err(error) = with_state(|s| s.journals.remove(&frame)) {
        sv_core::startup_guard_log::observe_once("reader tracker journal drop failed", 0, || {
            format!("SkylineVice reader image tracker: journal drop of {frame:?} failed: {error:#}")
        });
    }
    first_init::journal_accepted(frame);
}

/// AG2: register [`journal_abort`] / [`journal_accepted`] with the frame command owner.
pub fn register_recording_journal() {
    sv_frame::startup_frame_commands::register_recording_hooks(journal_abort, journal_accepted);
}

#[derive(Clone, Default)]
pub struct Targets {
    pub color: [Option<(usize, NativeBinding)>; MAX_COLOR],
    pub depth: Option<(usize, NativeBinding)>,
}

#[derive(Clone, Debug)]
pub struct UnloweredRead {
    pub site: u32,
    pub view: usize,
    pub binding: Option<NativeBinding>,
    pub reason: &'static str,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// S1 LP 1.2: VkImages whose tracker state is dropped by their lease `Drop`
/// ([`release_lease_image`]), not at unpublish ([`forget_vk_image`]).
static LEASE_OWNED: Mutex<Option<HashSet<u64>>> = Mutex::new(None);
/// Lease drops that found the state lock held (a `Drop` inside a state
/// closure, or another thread): applied first thing by the next lock holder.
static PENDING_FORGET: Mutex<Vec<u64>> = Mutex::new(Vec::new());

fn forget_handle(s: &mut State, raw: u64) {
    s.images.retain(|k, _| k.1 != raw);
    s.partial_uploads.retain(|k| k.1 != raw);
    journal_forget(s, |k| k.1 == raw);
}

fn drain_pending_forgets(s: &mut State) {
    let pending = std::mem::take(&mut *PENDING_FORGET.lock().unwrap_or_else(|e| e.into_inner()));
    for raw in pending {
        forget_handle(s, raw);
    }
}

fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> Result<T> {
    let mut guard = STATE.lock().ok().context("reader choke state poisoned")?;
    let state = guard.get_or_insert_with(State::default);
    drain_pending_forgets(state);
    Ok(f(state))
}

/// Mark a VkImage as lease-owned: its tracker state lives until the lease's last `Drop`
/// calls [`release_lease_image`] (S1 LP 1.2 / test LP-9), so an alias that still records
/// after its root was unpublished keeps the right old layout.
pub fn mark_lease_owned(vk_image: vk::Image) {
    LEASE_OWNED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashSet::new)
        .insert(vk::Handle::as_raw(vk_image));
}

pub fn is_lease_owned(vk_image: vk::Image) -> bool {
    LEASE_OWNED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|set| set.contains(&vk::Handle::as_raw(vk_image)))
}

/// Called from the owner's `Drop` right before the VkImage is destroyed: forget its
/// layout under every image base. Never blocks on the state lock (a `Drop` may run
/// inside a state closure); a held lock defers the forget to the next lock holder.
pub fn release_lease_image(vk_image: vk::Image) {
    let raw = vk::Handle::as_raw(vk_image);
    if let Some(set) = LEASE_OWNED.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        set.remove(&raw);
    }
    match STATE.try_lock() {
        Ok(mut guard) => {
            if let Some(state) = guard.as_mut() {
                drain_pending_forgets(state);
                forget_handle(state, raw);
            }
        }
        Err(std::sync::TryLockError::Poisoned(poisoned)) => {
            if let Some(state) = poisoned.into_inner().as_mut() {
                forget_handle(state, raw);
            }
        }
        Err(std::sync::TryLockError::WouldBlock) => {
            PENDING_FORGET.lock().unwrap_or_else(|e| e.into_inner()).push(raw);
        }
    }
}

pub(crate) fn aspect_of(format: vk::Format) -> vk::ImageAspectFlags {
    match format {
        vk::Format::D16_UNORM | vk::Format::D32_SFLOAT | vk::Format::X8_D24_UNORM_PACK32 => vk::ImageAspectFlags::DEPTH,
        vk::Format::D16_UNORM_S8_UINT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT => {
            vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
        }
        vk::Format::S8_UINT => vk::ImageAspectFlags::STENCIL,
        _ => vk::ImageAspectFlags::COLOR,
    }
}

/// Float clear values are only exact for float/normalised formats. Integer
/// and sRGB formats need the title's PackClearColorForFormat semantics.
pub fn float_clear_supported(format: vk::Format) -> bool {
    let raw = format.as_raw();
    let name = format!("{format:?}");
    raw != 0 && !name.contains("UINT") && !name.contains("SINT") && !name.contains("SRGB")
        && !name.contains("SCALED")
}

/// Whole-image transition (every run of the image moves to `to`; one barrier per
/// distinct run, each with its own old layout).
fn transition(
    rec: &mut Recording<'_>,
    state_key: (usize, u64),
    image: vk::Image,
    aspect: vk::ImageAspectFlags,
    discard: bool,
    to: Tracked,
) -> Result<()> {
    transition_range(rec, state_key, image, aspect, None, None, discard, Want::State(to)).map(|_| ())
}

/// S1 RA 2.2.3 tracker update: plan the barriers of `want` over `range` (None =
/// whole image) against the per-subresource state, commit it and record one
/// `VkImageMemoryBarrier2` per distinct run (`vkCmdPipelineBarrier2`).
/// `dims` (mips, layers) fixes the subresource grid; a partial range needs it.
#[allow(clippy::too_many_arguments)]
fn transition_range(
    rec: &mut Recording<'_>,
    state_key: (usize, u64),
    image: vk::Image,
    aspect: vk::ImageAspectFlags,
    dims: Option<(u32, u32)>,
    range: Option<SubRange>,
    discard: bool,
    want: Want,
) -> Result<usize> {
    let planned = plan_transition(state_key, aspect, dims, range, discard, want)?;
    record_image_barriers(rec, image, aspect, &planned);
    Ok(planned.len())
}

fn plan_transition(
    state_key: (usize, u64),
    aspect: vk::ImageAspectFlags,
    dims: Option<(u32, u32)>,
    range: Option<SubRange>,
    discard: bool,
    want: Want,
) -> Result<Vec<PlannedBarrier>> {
    with_state(|s| -> Result<Vec<PlannedBarrier>> {
        ensure!(!s.partial_uploads.contains(&state_key), "native image has a partial subresource upload");
        if want == Want::OrderOnly && !s.images.contains_key(&state_key) {
            return Ok(Vec::new()); // an engine declaration never invents a first use
        }
        journal_save(s, state_key);
        let tracker = s.images.entry(state_key).or_default();
        if let Some((mips, layers)) = dims {
            tracker.set_dims(mips, layers)?;
        }
        Ok(tracker.plan(range, want, discard, aspect)?)
    })?
}

fn record_image_barriers(rec: &mut Recording<'_>, image: vk::Image, aspect: vk::ImageAspectFlags, planned: &[PlannedBarrier]) {
    if planned.is_empty() {
        return;
    }
    let barriers: Vec<_> = planned.iter().map(|b| b.image_barrier(image, aspect)).collect();
    unsafe {
        rec.device
            .cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().image_memory_barriers(&barriers));
    }
}

fn attachment_state(role: ImageRole) -> Tracked {
    match role {
        ImageRole::Depth => Tracked {
            layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            stage: vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
            access: vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
        },
        _ => Tracked {
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            access: vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        },
    }
}

/// Prepare a directly owned color attachment for a dynamic-rendering scope.
pub fn begin_color_image_attachment(rec: &mut Recording<'_>, image: usize, color: &NativeBinding) -> Result<()> {
    ensure!(matches!(color, NativeBinding::Image { role: ImageRole::Color, .. }), "not a color attachment");
    prepare_attachment(rec, image, color)
}

/// Job 65 (02E35CB1) loads the already initialized scene depth and stencil.
/// The caller supplies its live image lease. A partial or missing tracker
/// cannot establish a valid load and must never trigger a new creation clear.
pub fn prepare_tracked_depth_stencil(
    rec: &mut Recording<'_>,
    image_base: usize,
    image: vk::Image,
    format: vk::Format,
    lease: Lease,
) -> Result<()> {
    ensure!(image != vk::Image::null(), "missing depth/stencil image");
    let aspect = aspect_of(format);
    ensure!(
        aspect == (vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL),
        "expected combined depth/stencil format, got {format:?}"
    );
    let previous = tracked_whole_access(image_base, image)?
        .context("missing whole-image depth/stencil access")?;
    ensure!(previous.layout != vk::ImageLayout::UNDEFINED, "undefined depth/stencil load");
    (rec.retain)(lease)?;
    let key = (image_base, vk::Handle::as_raw(image));
    transition(rec, key, image, aspect, false, attachment_state(ImageRole::Depth))
}

/// Initialize a native attachment on first use; synchronize later uses even
/// when the whole image is already in its attachment layout.
pub fn prepare_attachment(rec: &mut Recording<'_>, image_base: usize, binding: &NativeBinding) -> Result<()> {
    let NativeBinding::Image { role, image, format, usage, clear, lease, .. } = binding else {
        bail!("buffer bound as attachment");
    };
    ensure!(*role != ImageRole::Sampled, "sampled view selected as attachment");
    let key = (image_base, vk::Handle::as_raw(*image));
    let aspect = aspect_of(*format);
    let first = with_state(|s| !s.images.contains_key(&key))?;
    (rec.retain)(lease.clone())?;
    if first {
        if let Some(value) = clear {
            ensure!(usage.contains(vk::ImageUsageFlags::TRANSFER_DST), "native target lacks TRANSFER_DST for its creation clear");
            let range = vk::ImageSubresourceRange {
                aspect_mask: aspect,
                base_mip_level: 0,
                level_count: vk::REMAINING_MIP_LEVELS,
                base_array_layer: 0,
                layer_count: vk::REMAINING_ARRAY_LAYERS,
            };
            let dst = Tracked {
                layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                stage: vk::PipelineStageFlags2::CLEAR,
                access: vk::AccessFlags2::TRANSFER_WRITE,
            };
            transition(rec, key, *image, aspect, true, dst)?;
            unsafe {
                if aspect.contains(vk::ImageAspectFlags::COLOR) {
                    ensure!(float_clear_supported(*format), "creation clear of {format:?} needs the title's packed clear conversion");
                    rec.device.cmd_clear_color_image(
                        rec.command,
                        *image,
                        dst.layout,
                        &vk::ClearColorValue { float32: *value },
                        &[range],
                    );
                } else {
                    rec.device.cmd_clear_depth_stencil_image(
                        rec.command,
                        *image,
                        dst.layout,
                        &vk::ClearDepthStencilValue { depth: value[0], stencil: 0 },
                        &[range],
                    );
                }
            }
            return transition(rec, key, *image, aspect, false, attachment_state(*role));
        }
        return transition(rec, key, *image, aspect, true, attachment_state(*role));
    }
    ensure!(with_state(|s| s.images.contains_key(&key))?, "tracked image vanished");
    // Separate rendering scopes need a STORE -> LOAD/write dependency even
    // without a layout change. The tracker emits a barrier for write states.
    transition(rec, key, *image, aspect, false, attachment_state(*role))
}

// ------------------------------------------------------------- operations

/// SELECT: returns STOCK after native preparation, STOP on an unresolved or
/// unrecordable native slot.
pub unsafe fn select_targets(image: usize, ctx: usize, mask: u32, depth_arm: bool) -> Result<u32> {
    ensure!(ctx != 0, "null renderer context");
    let count = (unsafe { rd::<u32>(ctx + CTX_COLOR_COUNT) } as usize).min(MAX_COLOR);
    let mut native = Vec::new();
    for slot in 0..count {
        if mask & (1 << slot) == 0 {
            continue;
        }
        let view = unsafe { rd::<usize>(ctx + CTX_COLOR_VIEWS + 8 * slot) };
        if view == 0 {
            continue;
        }
        match probe(image, view, Field::Body)? {
            Probe::Stock => {}
            Probe::Native(binding) => native.push(binding),
            Probe::Unresolved(why) => bail!("colour slot {slot} view {view:#x}: {why}"),
        }
    }
    if depth_arm {
        let view = unsafe { rd::<usize>(ctx + CTX_DEPTH_VIEW) };
        if view != 0 {
            match probe(image, view, Field::Body)? {
                Probe::Stock => {}
                Probe::Native(binding) => native.push(binding),
                Probe::Unresolved(why) => bail!("depth view {view:#x}: {why}"),
            }
        }
    }
    if native.is_empty() {
        return Ok(STOCK);
    }
    with_recording(image, &mut |rec| {
        for binding in &native {
            prepare_attachment(rec, image, binding)?;
        }
        Ok(())
    })?;
    Ok(STOCK)
}

/// RT-EMIT colour/depth case. `slot` 0xFF = depth.
pub unsafe fn emit_target(image: usize, site: impl Into<u32>, view: usize, slot: u32, ctx: usize) -> Result<u32> {
    let site = site.into();
    let depth = site == SITE_RT_DEPTH.va();
    ensure!(depth == (slot == 0xFF) && (depth || (slot as usize) < MAX_COLOR), "bad RT-EMIT slot {slot}");
    match probe(image, view, Field::Body)? {
        Probe::Stock => {
            with_state(|s| {
                if let Some(t) = s.targets.get_mut(&(image, ctx)) {
                    if depth { t.depth = None } else { t.color[slot as usize] = None }
                }
            })?;
            Ok(STOCK)
        }
        Probe::Unresolved(why) => bail!("RT-EMIT view {view:#x}: {why}"),
        Probe::Native(binding) => {
            let NativeBinding::Image { role, .. } = &binding else { bail!("buffer view in attachment slot") };
            ensure!(*role == if depth { ImageRole::Depth } else { ImageRole::Color }, "attachment role {role:?} in {} slot", if depth { "depth" } else { "colour" });
            with_state(|s| {
                let t = s.targets.entry((image, ctx)).or_default();
                if depth { t.depth = Some((view, binding)) } else { t.color[slot as usize] = Some((view, binding)) }
            })?;
            Ok(NATIVE)
        }
    }
}

/// Live attachment set of `ctx` (stock unbinds and count changes included).
/// Err if a selected slot is stock: mixed console/native passes are not recordable.
pub unsafe fn current_targets(image: usize, ctx: usize) -> Result<Targets> {
    let mut targets = Targets::default();
    let count = (unsafe { rd::<u32>(ctx + CTX_COLOR_COUNT) } as usize).min(MAX_COLOR);
    for slot in 0..count {
        let view = unsafe { rd::<usize>(ctx + CTX_COLOR_VIEWS + 8 * slot) };
        if view == 0 {
            continue;
        }
        match probe(image, view, Field::Body)? {
            Probe::Native(b) => targets.color[slot] = Some((view, b)),
            Probe::Stock => bail!("colour slot {slot} is a stock console target"),
            Probe::Unresolved(why) => bail!("colour slot {slot}: {why}"),
        }
    }
    let view = unsafe { rd::<usize>(ctx + CTX_DEPTH_VIEW) };
    if view != 0 {
        match probe(image, view, Field::Body)? {
            Probe::Native(b) => targets.depth = Some((view, b)),
            Probe::Stock => bail!("depth is a stock console target"),
            Probe::Unresolved(why) => bail!("depth: {why}"),
        }
    }
    Ok(targets)
}

/// Opens a LOAD/STORE dynamic rendering scope over the live native targets.
/// The caller records its draws and calls `cmd_end_rendering`.
pub unsafe fn begin_rendering(rec: &mut Recording<'_>, image: usize, ctx: usize) -> Result<vk::Extent2D> {
    unsafe { begin_rendering_impl(rec, image, ctx, false) }
}

/// Like `begin_rendering`, but preserve both selected depth/stencil aspects.
pub unsafe fn begin_mesh_rendering(rec: &mut Recording<'_>, image: usize, ctx: usize) -> Result<vk::Extent2D> {
    unsafe { begin_rendering_impl(rec, image, ctx, true) }
}

unsafe fn begin_rendering_impl(rec: &mut Recording<'_>, image: usize, ctx: usize, attachment_aspects: bool) -> Result<vk::Extent2D> {
    ensure!(rec.dynamic_rendering, "dynamic rendering unavailable");
    let targets = unsafe { current_targets(image, ctx)? };
    unsafe { begin_selected(rec, image, &targets, attachment_aspects, crate::startup_reader_draws::in_block_scope(ctx)) }
}

/// Begin rendering on engine-selected attachments without publishing them
/// into a console context. The caller ends the scope on this same command.
///
/// # Safety
/// All views must be retained for this recording, with a matching pipeline
/// and no active rendering scope.
pub unsafe fn begin_selected_mesh_rendering(rec: &mut Recording<'_>, image: usize, targets: &Targets) -> Result<vk::Extent2D> {
    ensure!(rec.dynamic_rendering, "dynamic rendering unavailable");
    unsafe { begin_selected(rec, image, targets, true, false) }
}

unsafe fn begin_selected(rec: &mut Recording<'_>, image: usize, targets: &Targets, attachment_aspects: bool, block: bool) -> Result<vk::Extent2D> {
    let mut colors = Vec::new();
    let mut extent: Option<vk::Extent2D> = None;
    let mut layers = 1;
    let mut fit = |b: &NativeBinding| -> Result<()> {
        let NativeBinding::Image { extent: e, range, .. } = b else { bail!("buffer attachment") };
        let mip = range.base_mip_level;
        let here = vk::Extent2D { width: (e.width >> mip).max(1), height: (e.height >> mip).max(1) };
        extent = Some(extent.map_or(here, |x| vk::Extent2D { width: x.width.min(here.width), height: x.height.min(here.height) }));
        layers = range.layer_count;
        Ok(())
    };
    for (_, b) in targets.color.iter().flatten() {
        fit(b)?;
    }
    if let Some((_, b)) = &targets.depth {
        fit(b)?;
    }
    let extent = extent.context("no bound native attachment")?;
    for slot in 0..MAX_COLOR {
        let info = match &targets.color[slot] {
            Some((_, b)) => {
                prepare_attachment(rec, image, b)?;
                let NativeBinding::Image { view, .. } = b else { unreachable!() };
                vk::RenderingAttachmentInfo::default()
                    .image_view(*view)
                    .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::LOAD)
                    .store_op(vk::AttachmentStoreOp::STORE)
            }
            None => vk::RenderingAttachmentInfo::default(),
        };
        colors.push(info);
    }
    while colors.last().is_some_and(|c| c.image_view == vk::ImageView::null()) {
        colors.pop();
    }
    let depth = match &targets.depth {
        Some((_, b)) => {
            prepare_attachment(rec, image, b)?;
            let NativeBinding::Image { view, .. } = b else { unreachable!() };
            Some(vk::RenderingAttachmentInfo::default()
                .image_view(*view)
                .image_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::LOAD)
                .store_op(vk::AttachmentStoreOp::STORE))
        }
        None => None,
    };
    // te3ff (d): inside a native job scope the selected depth view of a combined depth/stencil
    // format is also the stencil attachment (opaque world passes test/replace stencil). Every
    // pipeline provider derives `stencilAttachmentFormat` from the depth format the same way
    // (`depth_aspects`), and Vulkan requires the render pass's stencil attachment to match it.
    // Outside the scope the begin info stays as before.
    let stencil = match &targets.depth {
        Some((_, binding)) if block && stencil_attachment_view(binding) => depth,
        _ => None,
    };
    let mut info = vk::RenderingInfo::default()
        .render_area(vk::Rect2D { offset: vk::Offset2D::default(), extent })
        .layer_count(layers)
        .color_attachments(&colors);
    if let Some(depth) = depth.as_ref() {
        // Scoped world passes use the destination's actual depth/stencil aspects.
        // Keep the historical depth-only reader behavior outside the state block.
        if attachment_aspects {
            if let Some((_, NativeBinding::Image { range, .. })) = targets.depth.as_ref() {
                if range.aspect_mask.contains(vk::ImageAspectFlags::DEPTH) {
                    info = info.depth_attachment(depth);
                }
                if range.aspect_mask.contains(vk::ImageAspectFlags::STENCIL) {
                    info = info.stencil_attachment(depth);
                }
            }
        } else {
            info = info.depth_attachment(depth);
        }
    }
    if let Some(stencil) = stencil.as_ref() {
        info = info.stencil_attachment(stencil);
    }
    unsafe { rec.device.cmd_begin_rendering(rec.command, &info) };
    Ok(extent)
}

/// The depth view's format has a stencil aspect, so in a dynamic rendering scope the same view
/// is bound as `pStencilAttachment` (VUID-VkRenderingInfo-pDepthAttachment-06085: depth and
/// stencil attachments with views must use the same view; LOAD/STORE and
/// DEPTH_STENCIL_ATTACHMENT_OPTIMAL apply to both aspects).
pub fn stencil_attachment_format(format: vk::Format) -> bool {
    aspect_of(format).contains(vk::ImageAspectFlags::STENCIL) && aspect_of(format).contains(vk::ImageAspectFlags::DEPTH)
}

/// A selected depth attachment that is also bound as the stencil attachment inside a native job
/// scope: combined depth/stencil format and a view range that includes the stencil aspect.
/// Pipeline providers of block-scope draws set `stencilAttachmentFormat` from the same test.
pub fn stencil_attachment_view(binding: &NativeBinding) -> bool {
    match binding {
        NativeBinding::Image { format, range, .. } => {
            stencil_attachment_format(*format) && range.aspect_mask.contains(vk::ImageAspectFlags::STENCIL)
        }
        _ => false,
    }
}

/// MATERIALIZE guard: `record` is the stock register record (view+20 or the
/// deferred op's copy).
pub unsafe fn materialize(image: usize, site: u32, record: usize) -> Result<u32> {
    ensure!(record != 0, "null clear record");
    if site == SITE_MATERIALIZE.va() {
        return match probe(image, record - VIEW_BODY, Field::Body)? {
            Probe::Stock => Ok(STOCK),
            Probe::Native(_) => bail!("native target selected for console fast-clear materialization (metadata fields must be zero)"),
            Probe::Unresolved(why) => bail!("materialize: {why}"),
        };
    }
    ensure!(site == SITE_DEFERRED_CLEAR.va(), "unknown clear site {site:#x}");
    // The deferred op holds a copy of the register record. Only a pointer
    // equal to a live texfamily token identifies a native body (no deref).
    let word = unsafe { rd::<usize>(record) };
    if owners::token_state(word) != TokenState::None {
        bail!("deferred clear op carries a native TXF1 attachment body (deferred op not lowered)");
    }
    Ok(STOCK)
}

/// r63-toolkit DEPTH-ARM (ELF 0x01989CBF): the depth/stencil clear arm of
/// `PrepareSelectedRenderTargets`, entered when `[rbp-0x8DC]` (01989A7B) is
/// set. It first lazily builds the console Toolkit program bank
/// (`01989CDA → 00001340`, 62 `sceAgcCreateShader`), then packs the record's
/// console clear words (+0x9C depth, +0xA4 stencil) into HTILE fills
/// (`031DD2E0`, `02CF6030`) and `clearTexture` (`03149700 → 08F26700`) for the
/// mips the HTILE does not cover. 01989CDA dominates every one of those calls
/// (IDA flowchart, target/wk-r63-toolkit/ida/dominance.txt). Every exit rejoins
/// 01989EDA: OR ctx+0x123B8 |= 0x700002F0FF, ctx+0x18 = 0, ctx+0x1E728 = 0.
///
/// A native texfamily depth record (`target_view`) zeroes record+0x20..0xA8
/// apart from the token, so the stock arm would build the console bank and
/// then skip every GPU write (zero +0x24 format bits / +0x2C / HTILE address
/// +0x74,+0x84): the requested clear is lost and console shader objects are
/// created on a native device. Native: clear the depth aspect of the record's
/// view range to the backing's creation clear (the value the 08534F70 owner
/// also uses), then resume at 01989EDA so the stock CPU invalidations still
/// run. A stock record replays the original arm unchanged. Stencil clears and
/// a backing without a creation clear stop: the logical stencil value lives
/// only in the console word +0xA4 and is not recovered.
pub const SITE_DEPTH_ARM: Site = Site::DepthArm;

pub unsafe fn depth_arm(image: usize, ctx: usize, depth: bool, stencil: bool) -> Result<u32> {
    ensure!(ctx != 0, "null renderer context");
    let view = unsafe { rd::<usize>(ctx + CTX_DEPTH_VIEW) };
    if view == 0 {
        // 019899xx only selects the arm with a bound depth view; keep the
        // original behaviour for anything else.
        return Ok(STOCK);
    }
    let binding = match probe(image, view, Field::Body)? {
        Probe::Stock => return Ok(STOCK),
        Probe::Unresolved(why) => bail!("depth arm view {view:#x}: {why}"),
        Probe::Native(binding) => binding,
    };
    let NativeBinding::Image { role, image: vk_image, format, usage, range, clear, lease, .. } = &binding else {
        bail!("depth arm view {view:#x} resolved to a buffer");
    };
    ensure!(*role == ImageRole::Depth, "depth arm view {view:#x} is a {role:?} attachment");
    ensure!(
        !stencil,
        "stencil clear of native depth view {view:#x} not lowered (logical value is console word +0xA4)"
    );
    if !depth {
        // Neither aspect requested: the stock arm records nothing for a native
        // record (01989DC6/01989DE3 both fall through to 01989EDA).
        return Ok(NATIVE);
    }
    let value = clear.context("native depth backing has no creation clear; stock clear word +0x9C is console state")?[0];
    ensure!((0.0..=1.0).contains(&value), "invalid native depth clear {value}");
    ensure!(usage.contains(vk::ImageUsageFlags::TRANSFER_DST), "native depth target lacks TRANSFER_DST");
    ensure!(aspect_of(*format).contains(vk::ImageAspectFlags::DEPTH), "depth arm format {format:?} has no depth aspect");
    let (vk_image, format, range, lease) = (*vk_image, *format, *range, lease.clone());
    with_recording(image, &mut |rec| {
        prepare_attachment(rec, image, &binding)?;
        (rec.retain)(lease.clone())?;
        let key = (image, vk::Handle::as_raw(vk_image));
        let aspect = aspect_of(format);
        let dst = Tracked {
            layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            stage: vk::PipelineStageFlags2::CLEAR,
            access: vk::AccessFlags2::TRANSFER_WRITE,
        };
        transition(rec, key, vk_image, aspect, false, dst)?;
        let sub = vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::DEPTH, ..range };
        unsafe {
            rec.device.cmd_clear_depth_stencil_image(
                rec.command,
                vk_image,
                dst.layout,
                &vk::ClearDepthStencilValue { depth: value, stencil: 0 },
                &[sub],
            );
        }
        transition(rec, key, vk_image, aspect, false, attachment_state(ImageRole::Depth))
    })?;
    Ok(NATIVE)
}

/// Descriptor read guard (DRAW-AUTO / DRAW-INDEXED / COPY).
pub unsafe fn read_view(image: usize, site: u32, view: usize) -> Result<u32> {
    ensure!(READ_SITES.iter().any(|s| s.0 == site), "unknown read site {site:#x}");
    let (binding, reason) = match probe(image, view, Field::Descriptor)? {
        Probe::Stock => return Ok(STOCK),
        Probe::Native(b) => (Some(b), "native view reached a console descriptor copy; draw/copy op not lowered"),
        Probe::Unresolved(why) => (None, why),
    };
    with_state(|s| s.unlowered.push(UnloweredRead { site, view, binding: binding.clone(), reason }))?;
    bail!("{reason}: site {site:#010x} view {view:#x} {binding:?}")
}

/// Slot-table descriptor read guard of the stock emitters ([`SLOT_READ_SITES`]). The thunk calls
/// in only when `[view+0x18]` is null: stock would dereference address 0. A view a primitive owner
/// made native (raw view, misc, pool view) is recorded and stopped by name; an ownerless null slot
/// stops too. A non-null slot (stock V#/T# or a token) returns stock unchanged.
pub unsafe fn read_slot(image: usize, site: u32, view: usize) -> Result<u32> {
    let Some(&(_, emitter)) = SLOT_READ_SITES.iter().find(|s| s.0 == site) else {
        bail!("unknown slot read site {site:#x}");
    };
    ensure!(view != 0, "null view record at slot read {site:#010x}");
    if unsafe { rd::<usize>(view + VIEW_DESCRIPTOR) } != 0 {
        return Ok(STOCK);
    }
    let (binding, reason) = match probe(image, view, Field::Descriptor)? {
        Probe::Native(b) => (Some(b), "native view (null +18) reached a stock emitter's slot copy; emitter not lowered"),
        Probe::Unresolved(why) => (None, why),
        Probe::Stock => (None, "view +18 is null and no owner claims it"),
    };
    with_state(|s| s.unlowered.push(UnloweredRead { site, view, binding: binding.clone(), reason }))?;
    bail!("{reason}: emitter {emitter:#010x} site {site:#010x} view {view:#x} {binding:?}")
}

pub fn take_unlowered(_image: usize) -> Result<Vec<UnloweredRead>> {
    with_state(|s| std::mem::take(&mut s.unlowered))
}

/// Forget layouts/targets of `image` (device or image teardown).
pub fn retire_image(image: usize) -> Result<()> {
    with_state(|s| {
        s.images.retain(|k, _| k.0 != image);
        s.partial_uploads.retain(|k| k.0 != image);
        s.targets.retain(|k, _| k.0 != image);
        journal_forget(s, |k| k.0 == image);
    })
}

/// A retired VkImage must not keep a stale layout if its handle is reused.
/// A lease-owned image ([`mark_lease_owned`]) keeps its layout until its lease
/// drops ([`release_lease_image`]): unpublish is not destruction (S1 LP).
pub fn forget_vk_image(image: usize, vk_image: vk::Image) -> Result<()> {
    if is_lease_owned(vk_image) {
        return Ok(());
    }
    with_state(|s| {
        let key = (image, vk::Handle::as_raw(vk_image));
        s.images.remove(&key);
        s.partial_uploads.remove(&key);
        journal_forget(s, |k| k == key);
    })
}

// ------------------------------------------------ draw/copy owner interface

/// Non-attachment uses by the lowered draw/copy owner (startup_reader_draws).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageUse {
    Sampled,
    /// Sampled by a compute shader (e.g. the ColorPicker reduction).
    ComputeSampled,
    /// Sampled access in GENERAL because an overlapping descriptor requires it.
    ComputeSampledGeneral,
    Storage,
    ComputeStorageWrite,
    /// Storage image read/modify/write (e.g. a Weathering tile flag atomic).
    ComputeStorageReadWrite,
    TransferSrc,
    TransferDst,
    ClearDst,
}

/// Decision for the first read of an image by [`use_image`] (GPU-free).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstRead {
    /// A producer is tracked (or the use is not a read): normal transition.
    Tracked,
    /// No tracked producer: initialise to the owner's clear value, then read.
    Initialise,
    /// Read of an image bound as a written attachment of the open scope (hazard).
    FeedbackLoop,
    /// Initialisation needed but a rendering scope is open and no pre-pass hook exists.
    ScopeOpen,
}

pub fn first_read_decision(tracked: bool, read: bool, scope_open: bool, attachment_of_open_scope: bool) -> FirstRead {
    if !read {
        return FirstRead::Tracked;
    }
    if scope_open && attachment_of_open_scope {
        return FirstRead::FeedbackLoop;
    }
    if tracked {
        return FirstRead::Tracked;
    }
    if scope_open {
        return FirstRead::ScopeOpen;
    }
    FirstRead::Initialise
}

fn feedback_message(image: &vk::Image) -> String {
    format!("native image {image:?} is read while bound as a written attachment of the open rendering scope (feedback loop)")
}

fn scope_open_message(image: &vk::Image) -> String {
    format!(
        "native image {image:?} was read before any tracked producer wrote it while a rendering scope is open: \
         its first-use clear cannot be recorded (no pre-pass transfer hook)"
    )
}

/// r306: last-resort refusal of [`FirstRead::ScopeOpen`]. Every registered fresh target is
/// initialised by the frame-begin drain; what remains is an image created after this frame's
/// drain and read inside the already open scope, or one its creating owner never registered.
fn scope_open_refusal(image_base: usize, image: &vk::Image) -> String {
    let pending = pending_contains((image_base, vk::Handle::as_raw(*image)));
    let why = if pending {
        "it was created after this frame's pre-pass first-init drain and read within the same already open scope"
    } else {
        "its creating owner did not register it for first initialisation (register_fresh_target)"
    };
    format!("{}: {why}", scope_open_message(image))
}

fn usage_name(usage: ImageUse) -> &'static str {
    match usage {
        ImageUse::Sampled => "Sampled",
        ImageUse::ComputeSampled | ImageUse::ComputeSampledGeneral => "ComputeSampled",
        ImageUse::TransferSrc => "TransferSrc",
        _ => "other",
    }
}

fn in_open_scope(image_base: usize, image: vk::Image) -> Result<bool> {
    with_state(|s| {
        s.targets.iter().any(|(k, t)| {
            k.0 == image_base
                && t.color.iter().flatten().chain(t.depth.iter()).any(|(_, b)| {
                    matches!(b, NativeBinding::Image { image: i, .. } if *i == image)
                })
        })
    })
}

/// The value an unwritten image is initialised with (GPU-free mapping of the owner's clear).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InitClear {
    ColorFloat([f32; 4]),
    /// Integer colour format: only the all-zero value is exact.
    ColorZeroUint,
    DepthStencil { depth: f32, stencil: u32 },
}

pub fn init_clear_value(format: vk::Format, clear: Option<[f32; 4]>) -> Result<InitClear> {
    let value = clear.unwrap_or([0.0; 4]);
    let aspect = aspect_of(format);
    if aspect.contains(vk::ImageAspectFlags::COLOR) {
        if float_clear_supported(format) {
            return Ok(InitClear::ColorFloat(value));
        }
        ensure!(
            value.iter().all(|c| *c == 0.0),
            "first-use clear of {format:?} to {value:?} needs the title's packed clear conversion"
        );
        return Ok(InitClear::ColorZeroUint);
    }
    ensure!(aspect.contains(vk::ImageAspectFlags::DEPTH), "stencil-only first-use clear of {format:?} is not lowered");
    ensure!((0.0..=1.0).contains(&value[0]), "invalid first-use depth clear {}", value[0]);
    ensure!(value[1] >= 0.0 && value[1] <= 255.0, "invalid first-use stencil clear {}", value[1]);
    Ok(InitClear::DepthStencil { depth: value[0], stencil: value[1] as u32 })
}

/// First read of an image no tracked producer wrote: stock samples the target's initial contents,
/// i.e. its creation clear. Records UNDEFINED -> TRANSFER_DST, a clear of every mip/layer, and
/// registers the clear as the image's first tracked write. Outside any rendering scope only.
fn initialise_unwritten(rec: &mut Recording<'_>, image_base: usize, binding: &NativeBinding, reader: &'static str) -> Result<()> {
    let NativeBinding::Image { image, format, extent, usage, clear, lease, .. } = binding else {
        bail!("native buffer used as an image");
    };
    // The calling read decision has established that transfers are legal.
    // dynamic_rendering is a device capability and stays set between passes.
    ensure!(!in_open_scope(image_base, *image)?, "{}", feedback_message(image));
    ensure!(
        usage.contains(vk::ImageUsageFlags::TRANSFER_DST),
        "native image {image:?} ({format:?}) was read before any tracked producer wrote it and lacks TRANSFER_DST for its first-use clear"
    );
    let value = init_clear_value(*format, *clear)?;
    let key = (image_base, vk::Handle::as_raw(*image));
    let aspect = aspect_of(*format);
    (rec.retain)(lease.clone())?;
    let range = vk::ImageSubresourceRange {
        aspect_mask: aspect,
        base_mip_level: 0,
        level_count: vk::REMAINING_MIP_LEVELS,
        base_array_layer: 0,
        layer_count: vk::REMAINING_ARRAY_LAYERS,
    };
    let dst = Tracked {
        layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        stage: vk::PipelineStageFlags2::CLEAR,
        access: vk::AccessFlags2::TRANSFER_WRITE,
    };
    // Both aspects of a depth-stencil image are in one barrier and one clear.
    transition(rec, key, *image, aspect, true, dst)?;
    unsafe {
        match value {
            InitClear::ColorFloat(c) => rec.device.cmd_clear_color_image(
                rec.command, *image, dst.layout, &vk::ClearColorValue { float32: c }, &[range]),
            InitClear::ColorZeroUint => rec.device.cmd_clear_color_image(
                rec.command, *image, dst.layout, &vk::ClearColorValue { uint32: [0; 4] }, &[range]),
            InitClear::DepthStencil { depth, stencil } => rec.device.cmd_clear_depth_stencil_image(
                rec.command, *image, dst.layout, &vk::ClearDepthStencilValue { depth, stencil }, &[range]),
        }
    }
    let (f, e) = (*format, *extent);
    sv_core::startup_guard_log::observe_once("native-image-first-read-init", vk::Handle::as_raw(*image), || {
        format!("image {image:?} {f:?} {}x{} first read by {reader} before any tracked producer: initialised to {value:?} (owner clear {clear:?})", e.width, e.height)
    });
    Ok(())
}

/// Apply one disjoint compute region. `to` is the union of real accesses in
/// this region, not a layout-derived storage classification. The binding is a
/// narrowed view of the original lease; every clear and barrier stays in it.
pub(crate) fn use_compute_image(
    rec: &mut Recording<'_>, image_base: usize, binding: &NativeBinding,
    to: AccessState, sampled: bool,
) -> Result<()> {
    let NativeBinding::Image { image, format, dimensions, range, usage, clear, lease, role, .. } = binding else {
        bail!("native buffer used as a compute image");
    };
    // `Recording::dynamic_rendering` is the capability flag (every frame recorder sets it);
    // native passes begin and end their own rendering scope inside one call, so no
    // scope is open here. Refusing on the flag stopped every compute bind (r443a 0287118D).
    let range = image_access::resolve_range(*range, *dimensions)?;
    ensure!(aspect_of(*format).contains(range.aspect_mask), "compute view has invalid format aspect");
    let selected = image_access::rect(range)?;
    (rec.retain)(lease.clone())?;
    let key = (image_base, vk::Handle::as_raw(*image));
    // The creation queue can carry a clear/format that a sampled alias does
    // not repeat. Snapshot it before the state lock; never drain/clear siblings.
    let pending = first_init::pending_target(key)?;
    if let Some((_, pending_lease)) = &pending { (rec.retain)(pending_lease.clone())?; }
    let (missing, fresh) = with_state(|s| -> Result<_> {
        ensure!(!s.partial_uploads.contains(&key), "native image has a partial subresource upload");
        journal_save(s, key);
        let t = s.images.entry(key).or_default();
        t.set_dims(dimensions.0, dimensions.1)?;
        if let Some((target, _)) = &pending { t.fresh = Some(*target); }
        let missing = if sampled || t.fresh.is_some() || (*role != ImageRole::Sampled && clear.is_some()) {
            t.missing(selected, range.aspect_mask)
        } else { Vec::new() };
        Ok((missing, t.fresh))
    })??;
    // Layout transitions must include both DS aspects without
    // separateDepthStencilLayouts; clear contents and defined coverage do not.
    let backing_format = fresh.map_or(*format, |t| t.format);
    let backing_usage = fresh.map_or(*usage, |t| t.usage);
    let layout_aspect = aspect_of(backing_format);
    for (r, aspect) in missing {
        ensure!(backing_usage.contains(vk::ImageUsageFlags::TRANSFER_DST),
            "native compute image {image:?} needs TRANSFER_DST for its first-use clear");
        let value = if let Some(t) = fresh { fresh_clear_value(t.format, t.clear)? }
            else { init_clear_value(*format, *clear)? };
        let dst = AccessState { layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            stage: vk::PipelineStageFlags2::CLEAR, access: vk::AccessFlags2::TRANSFER_WRITE };
        let planned = with_state(|s| { journal_save(s, key); s.images.get_mut(&key).expect("compute tracker")
            .plan(Some(r), Want::State(dst), false, aspect) })??;
        record_image_barriers(rec, *image, layout_aspect, &planned);
        let sub = vk::ImageSubresourceRange { aspect_mask: aspect, base_mip_level: r.mip0,
            level_count: r.mips, base_array_layer: r.layer0, layer_count: r.layers };
        unsafe {
            match value {
                InitClear::ColorFloat(c) => rec.device.cmd_clear_color_image(rec.command, *image,
                    dst.layout, &vk::ClearColorValue { float32: c }, &[sub]),
                InitClear::ColorZeroUint => rec.device.cmd_clear_color_image(rec.command, *image,
                    dst.layout, &vk::ClearColorValue { uint32: [0; 4] }, &[sub]),
                InitClear::DepthStencil { depth, stencil } => rec.device.cmd_clear_depth_stencil_image(
                    rec.command, *image, dst.layout, &vk::ClearDepthStencilValue { depth, stencil }, &[sub]),
            }
        }
    }
    let planned = with_state(|s| { journal_save(s, key); s.images.get_mut(&key).expect("compute tracker")
        .plan(Some(selected), Want::State(to), false, range.aspect_mask) })??;
    record_image_barriers(rec, *image, layout_aspect, &planned);
    Ok(())
}

/// Puts a native image in the layout `usage` needs on the active recording,
/// ordered after its last tracked use. A never-tracked attachment first gets
/// its first-use initialisation (creation clear or discard); a read of an image
/// that no tracked producer wrote first initialises it to the owner's clear value (zero when none);
/// a read of a written attachment of the open scope is refused (feedback loop).
/// Record outside any rendering scope.
pub fn use_image(rec: &mut Recording<'_>, image_base: usize, binding: &NativeBinding, usage: ImageUse) -> Result<()> {
    if matches!(usage, ImageUse::ComputeSampled | ImageUse::ComputeSampledGeneral
        | ImageUse::ComputeStorageWrite | ImageUse::ComputeStorageReadWrite) {
        if let NativeBinding::Image { image, .. } = binding {
            let key = (image_base, vk::Handle::as_raw(*image));
            if with_state(|s| s.partial_uploads.contains(&key))? {
                return use_streamed_suffix(rec, image_base, binding, usage);
            }
        }
        let sampled = matches!(usage, ImageUse::ComputeSampled | ImageUse::ComputeSampledGeneral);
        let mut to = if sampled { image_access::sampled_state() } else { image_access::storage_state() };
        if usage == ImageUse::ComputeSampledGeneral { to.layout = vk::ImageLayout::GENERAL; }
        if usage == ImageUse::ComputeStorageWrite { to.access = vk::AccessFlags2::SHADER_STORAGE_WRITE; }
        return use_compute_image(rec, image_base, binding, to, sampled);
    }
    use_graphics_image(rec, image_base, binding, usage, vk::PipelineStageFlags2::VERTEX_SHADER)
}

/// Snapshot the upload state once before subdividing overlapping descriptor views.
pub fn partial_compute_views(
    image_base: usize, images: impl IntoIterator<Item = vk::Image>,
) -> Result<Vec<bool>> {
    with_state(|s| images.into_iter().map(|image| {
        s.partial_uploads.contains(&(image_base, vk::Handle::as_raw(image)))
    }).collect())
}

// streamed_view_for_snapshot only exposes the resident, uploaded mip suffix.
// Its upload submission already transitioned each level on the graphics queue
// to SHADER_READ_ONLY_OPTIMAL for ALL_COMMANDS / SHADER_SAMPLED_READ. Retain
// that exact snapshot without initializing or transitioning the absent levels.
pub(crate) fn use_streamed_suffix(rec: &mut Recording<'_>, image_base: usize, binding: &NativeBinding, usage: ImageUse) -> Result<()> {
    let NativeBinding::Image { owner, role, image, view, usage: flags, range, dimensions, lease, .. } = binding else {
        bail!("native buffer used as a streamed image");
    };
    ensure!(
        *owner == crate::startup_prim_texfamily::STREAMED_OWNER
            && *role == ImageRole::Sampled && matches!(usage, ImageUse::Sampled | ImageUse::ComputeSampled)
            && flags.contains(vk::ImageUsageFlags::SAMPLED)
            && *image != vk::Image::null() && *view != vk::ImageView::null(),
        "partial upload {image:?} view {view:?} owner={owner} role={role:?} flags={flags:?} cannot serve {usage:?}"
    );
    ensure!(
        range.aspect_mask == vk::ImageAspectFlags::COLOR && range.level_count != 0
            && range.base_mip_level.checked_add(range.level_count) == Some(dimensions.0)
            && range.base_array_layer == 0 && range.layer_count != 0 && range.layer_count == dimensions.1,
        "partial upload {image:?} view {view:?} range {range:?} is not a streamed suffix of {dimensions:?}"
    );
    if rec.dynamic_rendering && in_open_scope(image_base, *image)? {
        bail!("{}", feedback_message(image));
    }
    (rec.retain)(lease.clone())?;
    sv_core::startup_guard_log::observe_once("streamed-texture-sampled-suffix", 0, || {
        format!("streamed texture sampled uploaded suffix image={image:?} view={view:?} range={range:?} dimensions={dimensions:?}")
    });
    Ok(())
}

fn use_graphics_image(
    rec: &mut Recording<'_>, image_base: usize, binding: &NativeBinding, usage: ImageUse,
    pre_raster: vk::PipelineStageFlags2,
) -> Result<()> {
    // Generic users do not supply a guaranteed pre-pass point. Preserve
    // their existing conservative treatment of a possible active scope.
    let scope = if rec.dynamic_rendering { ReadPoint::Unknown } else { ReadPoint::BeforeRendering };
    use_graphics_image_at(rec, image_base, binding, usage, pre_raster, scope)
}

#[derive(Clone, Copy)]
pub(crate) enum ReadPoint {
    BeforeRendering,
    Unknown,
}

impl ReadPoint {
    fn first_sample(self, attached: bool) -> FirstRead {
        first_read_decision(false, true, attached || matches!(self, Self::Unknown), attached)
    }
}

/// BeforeRendering requires that the caller has not begun dynamic rendering
/// on this command buffer. The graphics draw preparer owns that ordering.
pub(crate) fn use_graphics_image_at(
    rec: &mut Recording<'_>, image_base: usize, binding: &NativeBinding, usage: ImageUse,
    pre_raster: vk::PipelineStageFlags2, point: ReadPoint,
) -> Result<()> {
    let NativeBinding::Image { role, image, format, lease, .. } = binding else {
        bail!("native buffer used as an image");
    };
    let key = (image_base, vk::Handle::as_raw(*image));
    let read = matches!(usage, ImageUse::Sampled | ImageUse::ComputeSampled | ImageUse::TransferSrc);
    let (tracked, partial) = with_state(|s| (s.images.contains_key(&key), s.partial_uploads.contains(&key)))?;
    if partial {
        return use_streamed_suffix(rec, image_base, binding, usage);
    }
    if !tracked {
        ensure!(usage != ImageUse::ComputeStorageReadWrite,
            "native image {image:?} read/modified before any tracked producer wrote it");
        if *role != ImageRole::Sampled {
            prepare_attachment(rec, image_base, binding)?;
        } else if read {
            match point.first_sample(in_open_scope(image_base, *image)?) {
                // r306: a registered fresh target is initialised from its queue entry (owner's
                // clear); anything else keeps r304's binding-clear initialisation.
                FirstRead::Initialise => {
                    if !drain_one(rec, key)? {
                        initialise_unwritten(rec, image_base, binding, usage_name(usage))?
                    }
                }
                FirstRead::FeedbackLoop => bail!("{}", feedback_message(image)),
                FirstRead::ScopeOpen => bail!("{}", scope_open_refusal(image_base, image)),
                FirstRead::Tracked => {}
            }
        }
    } else if read && rec.dynamic_rendering && in_open_scope(image_base, *image)? {
        bail!("{}", feedback_message(image));
    }
    (rec.retain)(lease.clone())?;
    let to = match usage {
        ImageUse::Sampled => Tracked {
            layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            stage: pre_raster | vk::PipelineStageFlags2::FRAGMENT_SHADER,
            access: vk::AccessFlags2::SHADER_SAMPLED_READ,
        },
        ImageUse::ComputeSampled | ImageUse::ComputeSampledGeneral => Tracked {
            layout: if usage == ImageUse::ComputeSampledGeneral { vk::ImageLayout::GENERAL }
                else { vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL },
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::SHADER_SAMPLED_READ,
        },
        ImageUse::Storage => Tracked {
            layout: vk::ImageLayout::GENERAL,
            stage: pre_raster | vk::PipelineStageFlags2::FRAGMENT_SHADER,
            access: vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
        },
        ImageUse::ComputeStorageWrite => Tracked {
            layout: vk::ImageLayout::GENERAL,
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::SHADER_STORAGE_WRITE,
        },
        ImageUse::ComputeStorageReadWrite => Tracked {
            layout: vk::ImageLayout::GENERAL,
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
        },
        ImageUse::TransferSrc => Tracked {
            layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            stage: vk::PipelineStageFlags2::COPY,
            access: vk::AccessFlags2::TRANSFER_READ,
        },
        ImageUse::TransferDst | ImageUse::ClearDst => Tracked {
            layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            stage: if usage == ImageUse::ClearDst {
                vk::PipelineStageFlags2::CLEAR
            } else {
                vk::PipelineStageFlags2::COPY
            },
            access: vk::AccessFlags2::TRANSFER_WRITE,
        },
    };
    // Read after read in the same layout: no barrier (the tracker accumulates the readers);
    // anything else: one barrier per distinct run. Never tracked: discard.
    let tracked = with_state(|s| s.images.get(&key).is_some_and(|t| t.is_tracked()))?;
    transition_range(rec, key, *image, aspect_of(*format), None, None, !tracked, Want::State(to)).map(|_| ())
}

const WRITES: vk::AccessFlags2 = vk::AccessFlags2::from_raw(
    vk::AccessFlags2::SHADER_STORAGE_WRITE.as_raw()
        | vk::AccessFlags2::TRANSFER_WRITE.as_raw()
        | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE.as_raw()
        | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE.as_raw()
        | vk::AccessFlags2::MEMORY_WRITE.as_raw(),
);

/// A producer outside this tracker (e.g. a texture upload owner) left
/// `vk_image` in `layout` after a write at `stage`/`access` on the same queue.
pub fn adopt_layout(image_base: usize, vk_image: vk::Image, layout: vk::ImageLayout, stage: vk::PipelineStageFlags2, access: vk::AccessFlags2) -> Result<()> {
    with_state(|s| {
        let key = (image_base, vk::Handle::as_raw(vk_image));
        journal_save(s, key);
        s.partial_uploads.remove(&key);
        s.images.entry(key).or_default().set_all(Some(Tracked { layout, stage, access }));
    })
}

/// Seed a completed, whole eager upload exactly once. Its submission
/// predates this recording and survives an abort. Never overwrite a later
/// transition, a partial upload, or an explicitly unknown tracker.
pub(crate) fn adopt_completed_sampled_if_absent(image_base: usize, handle: vk::Image) -> Result<()> {
    with_state(|s| {
        let key = (image_base, vk::Handle::as_raw(handle));
        if !s.partial_uploads.contains(&key) && !s.images.contains_key(&key) {
            s.images.entry(key).or_default().set_all(Some(Tracked {
                layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                stage: vk::PipelineStageFlags2::ALL_COMMANDS,
                access: vk::AccessFlags2::SHADER_SAMPLED_READ,
            }));
        }
    })
}

/// Eager uploads may update subresources independently. Do not invent a whole-image layout.
pub fn adopt_partial_upload(image_base: usize, vk_image: vk::Image) -> Result<()> {
    with_state(|s| {
        let key = (image_base, vk::Handle::as_raw(vk_image));
        journal_save(s, key);
        s.images.remove(&key);
        s.partial_uploads.insert(key);
    })
}

/// Whole-image layout of a tracked image (`None` = never tracked). A ranged image
/// with mixed layouts reports its first tracked subresource's layout.
pub fn tracked_upload_layout(image_base: usize, vk_image: vk::Image) -> Result<Option<vk::ImageLayout>> {
    with_state(|s| {
        s.images
            .get(&(image_base, vk::Handle::as_raw(vk_image)))
            .and_then(|t| t.uniform().map(|u| u.layout).or_else(|| t.first_layout()))
    })
}

// --------------------------------------------- S1 RA: ranged access interface

/// Last access shared by the entire image. A whole-image tracker can have one
/// cell regardless of mip count. Never infer a state from the first range.
pub fn tracked_whole_access(image_base: usize, vk_image: vk::Image) -> Result<Option<AccessState>> {
    with_state(|s| {
        let key = (image_base, vk::Handle::as_raw(vk_image));
        if s.partial_uploads.contains(&key) {
            return None;
        }
        s.images.get(&key).and_then(|tracker| tracker.uniform())
    })
}

/// Distinct runs of a tracked image (diagnostics, tests): `(mip0, mips, layer0, layers, layout)`.
pub fn tracked_runs(image_base: usize, vk_image: vk::Image) -> Result<Vec<(u32, u32, u32, u32, Option<vk::ImageLayout>)>> {
    with_state(|s| {
        s.images.get(&(image_base, vk::Handle::as_raw(vk_image))).map_or_else(Vec::new, |t| {
            t.runs().into_iter().map(|r| (r.mip0, r.mips, r.layer0, r.layers, r.value.map(|v| v.layout))).collect()
        })
    })
}

/// Read layout runs using the leased image's full (mips, layers) counts.
/// Before the first ranged access, the tracker's single cell describes the
/// entire image. Project it as `set_dims` would, without committing dimensions
/// or allocating cells. An absent tracker supplies no layout evidence.
pub fn tracked_image_runs(
    image_base: usize,
    vk_image: vk::Image,
    dimensions: (u32, u32),
) -> Result<Vec<(u32, u32, u32, u32, Option<vk::ImageLayout>)>> {
    let (mips, layers) = dimensions;
    ensure!(mips != 0 && layers != 0, "empty image dimensions {dimensions:?} for {vk_image:?}");
    with_state(|s| {
        let Some(tracker) = s.images.get(&(image_base, vk::Handle::as_raw(vk_image))) else {
            return Ok(Vec::new());
        };
        let Some(known) = tracker.dims() else {
            return Ok(vec![(0, mips, 0, layers, tracker.uniform().map(|v| v.layout))]);
        };
        ensure!(known == dimensions, "image {vk_image:?} tracked dimensions {known:?} differ from {dimensions:?}");
        Ok(tracker.runs().into_iter()
            .map(|r| (r.mip0, r.mips, r.layer0, r.layers, r.value.map(|v| v.layout)))
            .collect())
    })?
}

/// Any subresource of the image has a tracked state.
pub fn image_tracked(image_base: usize, vk_image: vk::Image) -> Result<bool> {
    with_state(|s| s.images.get(&(image_base, vk::Handle::as_raw(vk_image))).is_some_and(|t| t.is_tracked()))
}

/// First use of a newly active single-level, single-layer color storage alias.
/// The placement owner must prove full overwrite and same-queue ordering.
/// Prior accesses through other VkImages require a global dependency before
/// the image's discard transition. Returns the total number of barriers.
pub fn begin_aliased_compute_write(
    rec: &mut Recording<'_>,
    image_base: usize,
    image: vk::Image,
    format: vk::Format,
    lease: &Lease,
) -> Result<usize> {
    begin_aliased_compute_chain(rec, image_base, image, format, lease, 1)
}

/// Discard every mip of a newly active single-layer storage alias. The caller
/// supplies the full mip count, proves same-queue ordering, and must overwrite
/// each level completely before its first read, including mip generation reads.
pub fn begin_aliased_compute_chain(
    rec: &mut Recording<'_>,
    image_base: usize,
    image: vk::Image,
    format: vk::Format,
    lease: &Lease,
    levels: u32,
) -> Result<usize> {
    begin_aliased_write(rec, image_base, image, format, lease, levels, AccessState {
        layout: vk::ImageLayout::GENERAL,
        stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
        access: vk::AccessFlags2::SHADER_STORAGE_WRITE,
    })
}

/// First use of a single-level, single-layer color alias for a full attachment
/// clear (0615A719). The placement owner must prove same-queue ordering.
pub fn begin_aliased_color_clear(
    rec: &mut Recording<'_>,
    image_base: usize,
    image: vk::Image,
    format: vk::Format,
    lease: &Lease,
) -> Result<usize> {
    begin_aliased_write(rec, image_base, image, format, lease, 1, attachment_state(ImageRole::Color))
}

fn begin_aliased_write(
    rec: &mut Recording<'_>,
    image_base: usize,
    image: vk::Image,
    format: vk::Format,
    lease: &Lease,
    levels: u32,
    destination: AccessState,
) -> Result<usize> {
    ensure!(levels != 0, "empty aliased mip chain");
    ensure!(rec.command != vk::CommandBuffer::null(), "missing alias recording");
    ensure!(image != vk::Image::null(), "missing aliased image");
    let aspect = aspect_of(format);
    ensure!(format != vk::Format::UNDEFINED && aspect == vk::ImageAspectFlags::COLOR,
        "expected aliased color format, got {format:?}");
    (rec.retain)(lease.clone())?;
    // Validate the tracker before emitting either part of this dependency.
    let planned = plan_transition(
        (image_base, vk::Handle::as_raw(image)), aspect, Some((levels, 1)), None, true,
        Want::State(destination),
    )?;
    let memory = [vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)];
    unsafe {
        rec.device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&memory));
    }
    record_image_barriers(rec, image, aspect, &planned);
    Ok(1 + planned.len())
}

/// S1 RA: apply one declaration to a native image on the active recording, at
/// replay time. `dims` = the image's (mips, layers); `range` None = whole.
/// Retains `lease` on the recording. Returns the number of barriers recorded.
#[allow(clippy::too_many_arguments)]
pub fn apply_image_access(
    rec: &mut Recording<'_>,
    image_base: usize,
    vk_image: vk::Image,
    format: vk::Format,
    dims: Option<(u32, u32)>,
    range: Option<SubRange>,
    want: Want,
    lease: &Lease,
) -> Result<usize> {
    let aspect = aspect_of(format);
    if let Some(r) = range {
        let depth = aspect.intersects(vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL);
        ensure!(
            depth == (r.aspect == sv_frame::resource_access::AspectClass::DepthStencil),
            "declared {:?} range on a {format:?} image",
            r.aspect
        );
    }
    (rec.retain)(lease.clone())?;
    transition_range(rec, (image_base, vk::Handle::as_raw(vk_image)), vk_image, aspect, dims, range, false, want)
}

/// First write of a storage subresource range whose earlier contents the
/// writer does not read (its reflected access is write-only). Discards only
/// `range`: old layout UNDEFINED. A global MEMORY_WRITE dependency precedes the
/// layout transition, so earlier writes through aliased memory or other
/// VkImages are ordered before it (begin_aliased_write uses the same pair).
/// The caller decides that the range has no tracked contents to preserve.
#[allow(clippy::too_many_arguments)]
pub fn apply_image_discard(
    rec: &mut Recording<'_>,
    image_base: usize,
    vk_image: vk::Image,
    format: vk::Format,
    dims: Option<(u32, u32)>,
    range: SubRange,
    destination: AccessState,
    lease: &Lease,
) -> Result<usize> {
    let aspect = aspect_of(format);
    let depth = aspect.intersects(vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL);
    ensure!(
        depth == (range.aspect == sv_frame::resource_access::AspectClass::DepthStencil),
        "declared {:?} discard range on a {format:?} image",
        range.aspect
    );
    ensure!(rec.command != vk::CommandBuffer::null(), "missing discard recording");
    (rec.retain)(lease.clone())?;
    // Validate the tracker before emitting either part of this dependency.
    let planned = plan_transition(
        (image_base, vk::Handle::as_raw(vk_image)), aspect, dims, Some(range), true,
        Want::State(destination),
    )?;
    let memory = [vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)];
    unsafe {
        rec.device.cmd_pipeline_barrier2(rec.command, &vk::DependencyInfo::default().memory_barriers(&memory));
    }
    record_image_barriers(rec, vk_image, aspect, &planned);
    Ok(1 + planned.len())
}

/// AD5d: a registered fresh target of `vk_image` still waits for its first-use clear (the
/// native counterpart of a pending target clear; the frame begin drains the queue).
pub fn first_init_pending(image_base: usize, vk_image: vk::Image) -> bool {
    pending_contains((image_base, vk::Handle::as_raw(vk_image)))
}

/// AD5d: transition an already tracked (or, when `discard`, newly used) whole image into the
/// attachment state of `role` on `rec`, retaining `lease`; returns that state. Separate
/// rendering scopes get their STORE -> LOAD/write dependency even without a layout change.
pub fn begin_tracked_attachment(
    rec: &mut Recording<'_>,
    image_base: usize,
    vk_image: vk::Image,
    format: vk::Format,
    role: ImageRole,
    discard: bool,
    lease: &Lease,
) -> Result<AccessState> {
    ensure!(role != ImageRole::Sampled && vk_image != vk::Image::null(), "not an attachment image");
    let key = (image_base, vk::Handle::as_raw(vk_image));
    ensure!(discard || with_state(|s| s.images.contains_key(&key))?, "attachment image is not tracked");
    (rec.retain)(lease.clone())?;
    let state = attachment_state(role);
    transition(rec, key, vk_image, aspect_of(format), discard, state)?;
    Ok(state)
}

/// First-use initialisation of a registered fresh target (frame-begin queue entry), if any.
pub fn drain_first_init_of(rec: &mut Recording<'_>, image_base: usize, vk_image: vk::Image) -> Result<bool> {
    drain_one(rec, (image_base, vk::Handle::as_raw(vk_image)))
}

/// Native attachment behind a colour/depth view record (+0x20 body token), by identity.
pub fn resolve_attachment(image: usize, view: usize) -> Option<NativeBinding> {
    match probe(image, view, Field::Body) {
        Ok(Probe::Native(binding)) => Some(binding),
        _ => None,
    }
}

// --------------------------------------------------------------- exports

fn bridge(name: &str, f: impl FnOnce() -> Result<u32>) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice reader choke {name} stop: {error:#}");
            STOP
        }
        Err(_) => {
            eprintln!("SkylineVice reader choke {name} panicked");
            STOP
        }
    }
}

pub unsafe extern "sysv64" fn skylinevice_reader_choke_select(image: usize, ctx: usize, mask: u32, depth: u32) -> u32 {
    bridge("SELECT 01989580", || unsafe { select_targets(image, ctx, mask, depth & 0xFF != 0) })
}

pub unsafe extern "sysv64" fn skylinevice_reader_choke_target(image: usize, site: u32, view: usize, slot: u32, ctx: usize) -> u32 {
    bridge("RT-EMIT 00129BB0", || unsafe { emit_target(image, site, view, slot, ctx) })
}

pub unsafe extern "sysv64" fn skylinevice_reader_choke_materialize(image: usize, site: u32, record: usize) -> u32 {
    bridge("MATERIALIZE 001945B0", || unsafe { materialize(image, site, record) })
}

/// r63-toolkit: 0 stock (replay the original arm), 1 native (resume 01989EDA), else stop.
pub unsafe extern "sysv64" fn skylinevice_reader_choke_depth_arm(image: usize, ctx: usize, depth: u32, stencil: u32) -> u32 {
    bridge("DEPTH-ARM 01989CBF", || unsafe { depth_arm(image, ctx, depth & 0xFF != 0, stencil & 0xFF != 0) })
}

pub unsafe extern "sysv64" fn skylinevice_reader_choke_read(image: usize, site: u32, view: usize) -> u32 {
    bridge("READ", || unsafe { read_view(image, site, view) })
}

pub unsafe extern "sysv64" fn skylinevice_reader_choke_read_slot(image: usize, site: u32, view: usize) -> u32 {
    bridge("READ-SLOT", || unsafe { read_slot(image, site, view) })
}

#[cfg(not(reader_chokes_fixture))]
#[path = "startup_reader_deferred.rs"]
pub mod startup_reader_deferred;

/// r306: creation-time registration and frame-begin drain of native targets without initial data.
#[path = "startup_reader_first_init.rs"]
mod first_init;
pub use first_init::{
    InitialTransfer, initial_transfer,
    DrainReport, Dropped, FreshTarget, InitMethod, InitRecorder, VkInit, drain_pending_first_init, drain_pending_with,
    fresh_clear_value, init_method, pending_count, purge_first_init, register_fresh_target,
};
use first_init::{drain_one, pending_contains};


#[cfg(test)]
pub(crate) fn with_test_recording<T>(frame: Option<sv_frame::FrameGeneration>, work: impl FnOnce() -> T) -> T {
    let previous = TEST_RECORDING.with(|key| key.replace(frame));
    let result = work();
    TEST_RECORDING.with(|key| key.set(previous));
    result
}

#[cfg(test)]
mod journal_tests {
    use super::*;
    use vk::Handle;

    const READ: vk::ImageLayout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
    const DST: vk::ImageLayout = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
    const COLOR: vk::ImageLayout = vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL;

    fn adopt(base: usize, image: vk::Image, layout: vk::ImageLayout) {
        adopt_layout(base, image, layout, vk::PipelineStageFlags2::ALL_COMMANDS, vk::AccessFlags2::MEMORY_WRITE).unwrap();
    }

    fn layout(base: usize, image: vk::Image) -> Option<vk::ImageLayout> {
        tracked_whole_access(base, image).unwrap().map(|state| state.layout)
    }

    fn journaled(frame: sv_frame::FrameGeneration) -> usize {
        with_state(|s| s.journals.get(&frame).map_or(0, |journal| journal.order.len())).unwrap()
    }

    #[test]
    fn abort_restores_every_image_the_recording_changed() {
        const BASE: usize = 0x7_a620_0000;
        let (a, b) = (vk::Image::from_raw(0xa62_0001), vk::Image::from_raw(0xa62_0002));
        let frame = sv_frame::FrameGeneration::synthetic(0xa620, 1);
        adopt(BASE, a, READ); // before the recording
        with_test_recording(Some(frame), || {
            adopt(BASE, a, DST);
            adopt(BASE, a, COLOR); // second change: the first save is kept
            adopt(BASE, b, COLOR); // first use inside the recording
        });
        assert_eq!((layout(BASE, a), layout(BASE, b)), (Some(COLOR), Some(COLOR)));
        assert_eq!(journaled(frame), 2, "one save per image per recording");
        journal_abort(frame);
        assert_eq!((layout(BASE, a), layout(BASE, b)), (Some(READ), None));
        assert!(!image_tracked(BASE, b).unwrap(), "a first use inside the aborted recording is untracked again");
        assert_eq!(journaled(frame), 0);
    }

    #[test]
    fn abort_skips_an_image_retired_meanwhile() {
        const BASE: usize = 0x7_a621_0000;
        let (a, b) = (vk::Image::from_raw(0xa62_1001), vk::Image::from_raw(0xa62_1002));
        let frame = sv_frame::FrameGeneration::synthetic(0xa621, 1);
        adopt(BASE, a, READ);
        adopt(BASE, b, READ);
        with_test_recording(Some(frame), || {
            adopt(BASE, a, COLOR);
            adopt(BASE, b, COLOR);
        });
        // `b` is retired before the abort (its handle may be reused by a new image).
        forget_vk_image(BASE, b).unwrap();
        journal_abort(frame);
        assert_eq!(layout(BASE, a), Some(READ));
        assert_eq!(layout(BASE, b), None, "a retired image keeps no restored state");
    }

    #[test]
    fn acceptance_drops_the_journal_and_a_segment_starts_a_new_one() {
        const BASE: usize = 0x7_a622_0000;
        let image = vk::Image::from_raw(0xa62_2001);
        let frame = sv_frame::FrameGeneration::synthetic(0xa622, 1);
        adopt(BASE, image, READ);
        with_test_recording(Some(frame), || adopt(BASE, image, DST));
        // The queue accepted the prefix (segment): its writes are final.
        journal_accepted(frame);
        assert_eq!(journaled(frame), 0);
        with_test_recording(Some(frame), || adopt(BASE, image, COLOR));
        // The suffix aborts: only the post-segment change is undone.
        journal_abort(frame);
        assert_eq!(layout(BASE, image), Some(DST));
        // A final acceptance leaves the state alone; a later abort of that key is a no-op.
        with_test_recording(Some(frame), || adopt(BASE, image, READ));
        journal_accepted(frame);
        journal_abort(frame);
        assert_eq!(layout(BASE, image), Some(READ));
    }

    #[test]
    fn writes_outside_a_recording_or_suspended_are_not_journaled() {
        const BASE: usize = 0x7_a623_0000;
        let image = vk::Image::from_raw(0xa62_3001);
        let frame = sv_frame::FrameGeneration::synthetic(0xa623, 1);
        adopt(BASE, image, READ);
        with_test_recording(Some(frame), || {
            // A separately submitted upload's state, published while the recording is open.
            outside_recording_journal(|| adopt(BASE, image, DST));
        });
        assert_eq!(journaled(frame), 0);
        journal_abort(frame);
        assert_eq!(layout(BASE, image), Some(DST));
    }

    #[test]
    fn partial_upload_flag_is_restored() {
        const BASE: usize = 0x7_a624_0000;
        let image = vk::Image::from_raw(0xa62_4001);
        let frame = sv_frame::FrameGeneration::synthetic(0xa624, 1);
        adopt_partial_upload(BASE, image).unwrap();
        with_test_recording(Some(frame), || adopt(BASE, image, COLOR));
        assert!(!partial_compute_views(BASE, [image]).unwrap()[0]);
        journal_abort(frame);
        assert!(partial_compute_views(BASE, [image]).unwrap()[0]);
        assert!(!image_tracked(BASE, image).unwrap());
    }
}

#[cfg(test)]
mod attachment_sync_tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        static BARRIERS: RefCell<Vec<(Tracked, Tracked)>> = const { RefCell::new(Vec::new()) };
        static MEMORY: RefCell<Vec<(usize, u32, vk::PipelineStageFlags2, vk::AccessFlags2,
            vk::PipelineStageFlags2, vk::AccessFlags2)>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn capture_barriers(_: vk::CommandBuffer, dependency: *const vk::DependencyInfo<'_>) {
        // The recorder keeps the dependency and its barrier slice alive for this call.
        let dependency = unsafe { &*dependency };
        for i in 0..dependency.memory_barrier_count as usize {
            let barrier = unsafe { &*dependency.p_memory_barriers.add(i) };
            MEMORY.with(|out| out.borrow_mut().push((
                BARRIERS.with(|images| images.borrow().len()), dependency.image_memory_barrier_count,
                barrier.src_stage_mask, barrier.src_access_mask, barrier.dst_stage_mask, barrier.dst_access_mask,
            )));
        }
        for i in 0..dependency.image_memory_barrier_count as usize {
            let barrier = unsafe { &*dependency.p_image_memory_barriers.add(i) };
            BARRIERS.with(|out| {
                out.borrow_mut().push((
                    Tracked { layout: barrier.old_layout, stage: barrier.src_stage_mask, access: barrier.src_access_mask },
                    Tracked { layout: barrier.new_layout, stage: barrier.dst_stage_mask, access: barrier.dst_access_mask },
                ));
            });
        }
    }

    fn barrier_device() -> Device {
        // No driver or Vulkan objects: capture the barrier the production path records.
        unsafe {
            Device::load_with(
                |name| match name.to_bytes() {
                    b"vkCmdPipelineBarrier2" => capture_barriers as *const std::ffi::c_void,
                    _ => std::ptr::null(),
                },
                vk::Device::null(),
            )
        }
    }

    #[test]
    fn alias_write_orders_other_images_before_discard_and_tracks_the_writer() -> Result<()> {
        const BASE: usize = 0x7_7700_a170;
        let image: vk::Image = vk::Handle::from_raw(0x9_a170);
        let device = barrier_device();
        let lease: Lease = Arc::new(());
        let mut retained = Vec::new();
        let mut retain = |value: Lease| { retained.push(value); Ok(()) };
        let mut rec = Recording {
            device: &device,
            command: vk::Handle::from_raw(1),
            frame: 0,
            key: None,
            dynamic_rendering: false,
            retain: &mut retain,
        };
        BARRIERS.with(|out| out.borrow_mut().clear());
        MEMORY.with(|out| out.borrow_mut().clear());
        adopt_layout(BASE, image, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags2::FRAGMENT_SHADER, vk::AccessFlags2::SHADER_SAMPLED_READ)?;
        for invalid in [vk::Format::UNDEFINED, vk::Format::D32_SFLOAT] {
            assert!(begin_aliased_compute_write(&mut rec, BASE, image, invalid, &lease).is_err());
        }
        assert_eq!(begin_aliased_compute_write(&mut rec, BASE, image, vk::Format::R16G16_SFLOAT, &lease)?, 2);
        let all = vk::PipelineStageFlags2::ALL_COMMANDS;
        let write = vk::AccessFlags2::MEMORY_WRITE;
        assert_eq!(MEMORY.with(|out| out.take()), [(0, 0, all, write, all, write | vk::AccessFlags2::MEMORY_READ)]);
        let discard = Tracked { layout: vk::ImageLayout::UNDEFINED, stage: all, access: vk::AccessFlags2::NONE };
        let writer = Tracked {
            layout: vk::ImageLayout::GENERAL,
            stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
            access: vk::AccessFlags2::SHADER_STORAGE_WRITE,
        };
        assert_eq!(BARRIERS.with(|out| out.take()), [(discard, writer)]);
        assert_eq!(tracked_whole_access(BASE, image)?, Some(writer));
        assert_eq!(begin_aliased_color_clear(&mut rec, BASE, image, vk::Format::R32_UINT, &lease)?, 2);
        let color = attachment_state(ImageRole::Color);
        assert_eq!(BARRIERS.with(|out| out.take()), [(discard, color)]);
        assert_eq!(MEMORY.with(|out| out.take()), [(0, 0, all, write, all, write | vk::AccessFlags2::MEMORY_READ)]);
        assert_eq!(tracked_whole_access(BASE, image)?, Some(color));
        let chain: vk::Image = vk::Handle::from_raw(0x9_a171);
        let format = vk::Format::R8G8_SNORM;
        assert!(begin_aliased_compute_chain(&mut rec, BASE, chain, format, &lease, 0).is_err());
        assert!(!image_tracked(BASE, chain)?);
        assert_eq!(begin_aliased_compute_chain(&mut rec, BASE, chain, format, &lease, 4)?, 2);
        assert_eq!(MEMORY.with(|out| out.take()), [(0, 0, all, write, all, write | vk::AccessFlags2::MEMORY_READ)]);
        assert_eq!(BARRIERS.with(|out| out.take()), [(discard, writer)]);
        assert_eq!(tracked_runs(BASE, chain)?, [(0, 4, 0, 1, Some(writer.layout))]);
        assert_eq!(tracked_whole_access(BASE, chain)?, Some(writer));
        assert_eq!(retained.len(), 3);
        assert!(Arc::ptr_eq(&lease, &retained[0]));
        retire_image(BASE)?;
        Ok(())
    }

    #[test]
    fn tracked_depth_stencil_load_preserves_transfer_and_retains_only_valid_inputs() -> Result<()> {
        const BASE: usize = 0x7_7700_6500;
        let image: vk::Image = vk::Handle::from_raw(0x9_0065);
        let format = vk::Format::D32_SFLOAT_S8_UINT;
        let device = barrier_device();
        let lease: Lease = Arc::new(());
        let mut retained = Vec::new();
        let mut retain = |value: Lease| { retained.push(value); Ok(()) };
        let mut rec = Recording {
            device: &device,
            command: vk::CommandBuffer::null(),
            frame: 0,
            key: None,
            dynamic_rendering: false,
            retain: &mut retain,
        };
        BARRIERS.with(|out| out.borrow_mut().clear());
        assert!(prepare_tracked_depth_stencil(&mut rec, BASE, image, format, lease.clone()).is_err());
        assert!(!image_tracked(BASE, image)?);
        adopt_layout(BASE, image, vk::ImageLayout::UNDEFINED, vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE)?;
        assert!(prepare_tracked_depth_stencil(&mut rec, BASE, image, format, lease.clone()).is_err());
        let clear = Tracked {
            layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            stage: vk::PipelineStageFlags2::CLEAR,
            access: vk::AccessFlags2::TRANSFER_WRITE,
        };
        adopt_layout(BASE, image, clear.layout, clear.stage, clear.access)?;
        for invalid in [vk::Format::D32_SFLOAT, vk::Format::S8_UINT, vk::Format::R8G8B8A8_UNORM] {
            assert!(prepare_tracked_depth_stencil(&mut rec, BASE, image, invalid, lease.clone()).is_err());
        }
        assert!(prepare_tracked_depth_stencil(&mut rec, BASE, vk::Image::null(), format, lease.clone()).is_err());
        assert_eq!(tracked_whole_access(BASE, image)?, Some(clear));
        prepare_tracked_depth_stencil(&mut rec, BASE, image, format, lease.clone())?;
        let expected = attachment_state(ImageRole::Depth);
        assert_eq!(tracked_whole_access(BASE, image)?, Some(expected));
        retire_image(BASE)?;
        assert_eq!(retained.len(), 1);
        assert!(Arc::ptr_eq(&lease, &retained[0]));
        assert_eq!(BARRIERS.with(|out| out.take()), [(clear, expected)]);
        Ok(())
    }

    #[test]
    fn same_layout_attachment_reuse_records_store_to_load_dependency() {
        let device = barrier_device();
        let mut retain = |_: Lease| Ok(());
        let mut rec = Recording {
            device: &device,
            command: vk::CommandBuffer::null(),
            frame: 0,
            key: None,
            dynamic_rendering: true,
            retain: &mut retain,
        };
        const BASE: usize = 0x7_7700_3000;
        let image: vk::Image = vk::Handle::from_raw(0x9_0005);
        for (role, format, usage, layout, stage, access) in [
            (
                ImageRole::Color,
                vk::Format::R8G8B8A8_UNORM,
                vk::ImageUsageFlags::COLOR_ATTACHMENT,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            ),
            (
                ImageRole::Depth,
                vk::Format::D32_SFLOAT_S8_UINT,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
                vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
            ),
        ] {
            let binding = NativeBinding::Image {
                owner: "test",
                role,
                image,
                view: vk::ImageView::null(),
                format,
                extent: vk::Extent3D { width: 1, height: 1, depth: 1 },
                usage,
                range: vk::ImageSubresourceRange::default()
                    .aspect_mask(aspect_of(format))
                    .level_count(1)
                    .layer_count(1),
                dimensions: (1, 1),
                clear: None,
                lease: Arc::new(()),
            };
            prepare_attachment(&mut rec, BASE, &binding).unwrap();
            BARRIERS.with(|out| out.borrow_mut().clear());
            prepare_attachment(&mut rec, BASE, &binding).unwrap();
            let actual = BARRIERS.with(|out| out.take());
            retire_image(BASE).unwrap();
            let expected = Tracked { layout, stage, access };
            assert_eq!(actual.as_slice(), &[(expected, expected)], "{role:?}");
        }
    }
}

#[cfg(test)]
mod lease_tracker_tests {
    use super::*;

    const BASE: usize = 0x7_7700_0000;

    #[test]
    fn completed_upload_never_replaces_later_access_or_partial_state() -> Result<()> {
        let base = BASE + 0x4560;
        let handle = vk::Handle::from_raw(0x9_4560);
        adopt_completed_sampled_if_absent(base, handle)?;
        assert_eq!(tracked_upload_layout(base, handle)?, Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL));
        adopt_layout(base, handle, vk::ImageLayout::GENERAL,
            vk::PipelineStageFlags2::COMPUTE_SHADER, vk::AccessFlags2::SHADER_STORAGE_WRITE)?;
        adopt_completed_sampled_if_absent(base, handle)?;
        assert_eq!(tracked_upload_layout(base, handle)?, Some(vk::ImageLayout::GENERAL));
        adopt_partial_upload(base, handle)?;
        adopt_completed_sampled_if_absent(base, handle)?;
        assert!(tracked_whole_access(base, handle)?.is_none());
        forget_vk_image(base, handle)
    }

    #[test]
    fn lp9_forget_runs_on_lease_drop_not_on_unpublish() {
        let handle: vk::Image = vk::Handle::from_raw(0x9_0001);
        let plain: vk::Image = vk::Handle::from_raw(0x9_0002);
        mark_lease_owned(handle);
        adopt_layout(BASE, handle, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_WRITE).unwrap();
        adopt_layout(BASE, plain, vk::ImageLayout::GENERAL, vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_WRITE).unwrap();
        // Unpublish (owner retire observer) keeps the lease-owned layout.
        forget_vk_image(BASE, handle).unwrap();
        assert_eq!(tracked_upload_layout(BASE, handle).unwrap(), Some(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL));
        // Non-lease images keep the old immediate forget.
        forget_vk_image(BASE, plain).unwrap();
        assert_eq!(tracked_upload_layout(BASE, plain).unwrap(), None);
        // The lease Drop forgets it.
        release_lease_image(handle);
        assert_eq!(tracked_upload_layout(BASE, handle).unwrap(), None);
        assert!(!is_lease_owned(handle));
    }

    #[test]
    fn lease_drop_inside_the_state_lock_is_deferred_not_deadlocked() {
        const BASE: usize = super::lease_tracker_tests::BASE + 0x1000;
        let handle: vk::Image = vk::Handle::from_raw(0x9_0003);
        mark_lease_owned(handle);
        adopt_layout(BASE, handle, vk::ImageLayout::GENERAL, vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_WRITE).unwrap();
        with_state(|_| release_lease_image(handle)).unwrap();
        assert_eq!(tracked_upload_layout(BASE, handle).unwrap(), None, "applied by the next lock holder");
    }

    #[test]
    fn streamed_suffix_reads_retain_the_view_without_claiming_whole_image_state() -> Result<()> {
        use crate::startup_prim_texfamily::{PLACEHOLDER_OWNER, STREAMED_OWNER};
        use ash::vk::Handle;
        let base = BASE + 0x4000;
        let handle = vk::Image::from_raw(0x65_0007);
        let lease: Lease = Arc::new(());
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .base_mip_level(3).level_count(4).layer_count(2);
        let binding = NativeBinding::Image {
            owner: STREAMED_OWNER,
            role: ImageRole::Sampled,
            image: handle,
            view: vk::ImageView::from_raw(0x65_0008),
            format: vk::Format::R8G8B8A8_UNORM,
            extent: vk::Extent3D { width: 64, height: 64, depth: 1 },
            usage: vk::ImageUsageFlags::SAMPLED,
            range,
            dimensions: (7, 2),
            clear: None,
            lease: lease.clone(),
        };
        adopt_partial_upload(base, handle)?;
        // A valid suffix needs neither a first-read clear nor a Vulkan barrier.
        let device = unsafe { Device::load_with(|_| std::ptr::null(), vk::Device::null()) };
        let mut retained = Vec::new();
        {
            let mut rec = Recording {
                device: &device,
                command: vk::CommandBuffer::null(),
                frame: 1,
                key: None,
                dynamic_rendering: true,
                retain: &mut |owner| { retained.push(owner); Ok(()) },
            };
            let mut read = |b: &NativeBinding, usage| {
                use_graphics_image(&mut rec, base, b, usage, vk::PipelineStageFlags2::MESH_SHADER_EXT)
            };
            read(&binding, ImageUse::Sampled)?;
            for usage in [ImageUse::TransferSrc, ImageUse::Storage, ImageUse::ComputeSampledGeneral] {
                assert!(read(&binding, usage).is_err());
            }
            for bad in [
                range.level_count(0), range.level_count(3), range.level_count(5),
                range.base_mip_level(u32::MAX), range.layer_count(1), range.base_array_layer(1),
                range.aspect_mask(vk::ImageAspectFlags::DEPTH),
            ] {
                let mut other = binding.clone();
                let NativeBinding::Image { range, .. } = &mut other else { unreachable!() };
                *range = bad;
                assert!(read(&other, ImageUse::Sampled).is_err());
            }
            for tag in [PLACEHOLDER_OWNER, "texfamily"] {
                let mut other = binding.clone();
                let NativeBinding::Image { owner, .. } = &mut other else { unreachable!() };
                *owner = tag;
                assert!(read(&other, ImageUse::Sampled).is_err());
            }
            let mut other = binding.clone();
            let NativeBinding::Image { usage, .. } = &mut other else { unreachable!() };
            *usage = vk::ImageUsageFlags::TRANSFER_DST;
            assert!(read(&other, ImageUse::Sampled).is_err());
            use_image(&mut rec, base, &binding, ImageUse::ComputeSampled)?;
            for usage in [ImageUse::ComputeStorageWrite, ImageUse::ComputeStorageReadWrite, ImageUse::ComputeSampledGeneral] {
                assert!(use_image(&mut rec, base, &binding, usage).is_err());
            }
            use crate::startup_reader_draws::{DescriptorResource, DescriptorWrite, prepare_compute_images};
            let write = |index, level| {
                let mut selected = binding.clone();
                let NativeBinding::Image { range, .. } = &mut selected else { unreachable!() };
                range.base_mip_level = level;
                range.level_count = 7 - level;
                DescriptorWrite {
                    binding: index, set: 0, ty: vk::DescriptorType::SAMPLED_IMAGE,
                    sampler: vk::Sampler::null(),
                    resource: DescriptorResource::Image { binding: selected, layout_use: ImageUse::Sampled },
                }
            };
            // Both complete suffix views survive even though the region planner
            // splits the first into [3,5) and [5,7). Neither may be transitioned.
            let mut reads = [write(0, 3), write(1, 5)];
            prepare_compute_images(&mut rec, base, &mut reads)?;
            assert!(reads.iter().all(|w| matches!(w.resource, DescriptorResource::Image {
                layout_use: ImageUse::ComputeSampled, ..
            })));
            reads[1].ty = vk::DescriptorType::STORAGE_IMAGE;
            assert!(prepare_compute_images(&mut rec, base, &mut reads).is_err());
            let mut invalid = write(0, 3);
            if let DescriptorResource::Image { binding: NativeBinding::Image { range, .. }, .. } = &mut invalid.resource {
                range.level_count = 2;
            }
            assert!(prepare_compute_images(&mut rec, base, &mut [invalid]).is_err());
        }
        assert_eq!(retained.len(), 4);
        assert!(retained.iter().all(|item| Arc::ptr_eq(item, &lease)));
        assert!(Arc::ptr_eq(&retained[0], &lease));
        assert_eq!(tracked_whole_access(base, handle)?, None);
        let key = (base, handle.as_raw());
        assert!(with_state(|s| s.partial_uploads.contains(&key) && !s.images.contains_key(&key))?);
        retire_image(base)?;
        Ok(())
    }

    #[test]
    fn image_runs_project_whole_adoption_without_fixing_dimensions() -> Result<()> {
        let base = BASE + 0x4100;
        let image: vk::Image = vk::Handle::from_raw(0x64b0_4101);
        let layout = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        adopt_layout(base, image, layout, vk::PipelineStageFlags2::ALL_COMMANDS, vk::AccessFlags2::SHADER_SAMPLED_READ)?;
        for dims in [(7, 3), (2, 1)] {
            assert_eq!(tracked_image_runs(base, image, dims)?, [(0, dims.0, 0, dims.1, Some(layout))]);
        }
        assert_eq!(tracked_runs(base, image)?, [(0, 1, 0, 1, Some(layout))]);
        let key = (base, vk::Handle::as_raw(image));
        assert_eq!(with_state(|s| s.images[&key].dims())?, None);
        forget_vk_image(base, image)
    }

    #[test]
    fn image_runs_preserve_absent_unknown_and_partial_upload_states() -> Result<()> {
        let base = BASE + 0x4200;
        let image: vk::Image = vk::Handle::from_raw(0x64b0_4201);
        let key = (base, vk::Handle::as_raw(image));
        assert!(tracked_image_runs(base, image, (0, 1)).is_err());
        assert!(tracked_image_runs(base, image, (1, 0)).is_err());
        assert!(tracked_image_runs(base, image, (5, 2))?.is_empty());
        assert!(!with_state(|s| s.images.contains_key(&key))?);
        with_state(|s| s.images.entry(key).or_default().set_all(None))?;
        assert_eq!(tracked_image_runs(base, image, (5, 2))?, [(0, 5, 0, 2, None)]);
        assert!(!image_tracked(base, image)?);
        adopt_partial_upload(base, image)?;
        assert!(tracked_image_runs(base, image, (5, 2))?.is_empty());
        assert_eq!(partial_compute_views(base, [image])?, [true]);
        forget_vk_image(base, image)
    }

    #[test]
    fn image_runs_keep_known_ranges_and_reject_mismatched_backings() -> Result<()> {
        let base = BASE + 0x4300;
        let image: vk::Image = vk::Handle::from_raw(0x64b0_4301);
        let state = sv_frame::resource_access::NativeAccess::Sampled.state();
        with_state(|s| -> Result<()> {
            let tracker = s.images.entry((base, vk::Handle::as_raw(image))).or_default();
            tracker.set_dims(4, 2)?;
            let range = SubRange {
                mip0: 1, mips: 2, layer0: 1, layers: 1,
                aspect: sv_frame::resource_access::AspectClass::Color,
            };
            tracker.plan(Some(range), Want::State(state), false, vk::ImageAspectFlags::COLOR)?;
            Ok(())
        })??;
        let before = tracked_runs(base, image)?;
        assert!(before.contains(&(1, 2, 1, 1, Some(state.layout))));
        assert!(before.iter().any(|r| r.4.is_none()));
        assert_eq!(tracked_image_runs(base, image, (4, 2))?, before);
        for dims in [(3, 2), (4, 1)] {
            assert!(tracked_image_runs(base, image, dims).is_err());
        }
        assert_eq!(tracked_runs(base, image)?, before);
        forget_vk_image(base, image)
    }

    #[test]
    fn whole_access_requires_uniform_layout_stage_and_access() {
        let base = BASE + 0x3000;
        let handle: vk::Image = vk::Handle::from_raw(0x64b0_0007);
        let upload = AccessState {
            layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            stage: vk::PipelineStageFlags2::ALL_TRANSFER,
            access: vk::AccessFlags2::TRANSFER_WRITE,
        };
        let clear = AccessState { stage: vk::PipelineStageFlags2::CLEAR, ..upload };
        assert_eq!(tracked_whole_access(base, handle).unwrap(), None);
        adopt_layout(base, handle, upload.layout, upload.stage, upload.access).unwrap();
        assert_eq!(tracked_whole_access(base, handle).unwrap(), Some(upload));
        assert_eq!(tracked_runs(base, handle).unwrap(), vec![(0, 1, 0, 1, Some(upload.layout))]);

        with_state(|s| {
            let tracker = s.images.get_mut(&(base, vk::Handle::as_raw(handle))).unwrap();
            tracker.set_dims(7, 1).unwrap();
            let range = SubRange {
                mip0: 6, mips: 1, layer0: 0, layers: 1,
                aspect: sv_frame::resource_access::AspectClass::Color,
            };
            tracker.plan(Some(range), Want::State(clear), false, vk::ImageAspectFlags::COLOR).unwrap();
        }).unwrap();
        assert_eq!(tracked_whole_access(base, handle).unwrap(), None);
        adopt_layout(base, handle, clear.layout, clear.stage, clear.access).unwrap();
        assert_eq!(tracked_whole_access(base, handle).unwrap(), Some(clear));
        adopt_partial_upload(base, handle).unwrap();
        assert_eq!(tracked_whole_access(base, handle).unwrap(), None);
        retire_image(base).unwrap();
    }

    #[test]
    fn whole_image_api_keeps_working_over_ranged_state() {
        const BASE: usize = super::lease_tracker_tests::BASE + 0x2000;
        let handle: vk::Image = vk::Handle::from_raw(0x9_0004);
        adopt_layout(BASE, handle, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::PipelineStageFlags2::COPY, vk::AccessFlags2::TRANSFER_WRITE).unwrap();
        assert!(image_tracked(BASE, handle).unwrap());
        assert_eq!(tracked_runs(BASE, handle).unwrap(), vec![(0, 1, 0, 1, Some(vk::ImageLayout::TRANSFER_DST_OPTIMAL))]);
        // A ranged plan on the same entry (as the declare path does) splits it.
        with_state(|s| {
            let t = s.images.get_mut(&(BASE, vk::Handle::as_raw(handle))).unwrap();
            t.set_dims(2, 1).unwrap();
            let range = SubRange { mip0: 1, mips: 1, layer0: 0, layers: 1, aspect: sv_frame::resource_access::AspectClass::Color };
            t.plan(Some(range), Want::State(sv_frame::resource_access::NativeAccess::Sampled.state()), false, vk::ImageAspectFlags::COLOR).unwrap()
        })
        .unwrap();
        assert_eq!(tracked_runs(BASE, handle).unwrap().len(), 2);
        assert_eq!(tracked_upload_layout(BASE, handle).unwrap(), Some(vk::ImageLayout::TRANSFER_DST_OPTIMAL));
        retire_image(BASE).unwrap();
        assert!(!image_tracked(BASE, handle).unwrap());
    }
}

#[cfg(test)]
mod first_read_tests {
    use super::*;

    #[test]
    fn untracked_read_initialises_then_reads() {
        assert_eq!(first_read_decision(false, true, false, false), FirstRead::Initialise);
    }

    #[test]
    fn tracked_producer_is_unchanged() {
        assert_eq!(first_read_decision(true, true, false, false), FirstRead::Tracked);
        assert_eq!(first_read_decision(true, true, true, false), FirstRead::Tracked);
    }

    #[test]
    fn attachment_of_open_scope_is_a_feedback_loop() {
        assert_eq!(first_read_decision(true, true, true, true), FirstRead::FeedbackLoop);
        assert_eq!(first_read_decision(false, true, true, true), FirstRead::FeedbackLoop);
    }

    #[test]
    fn pre_pass_images_can_initialize_without_masking_attachment_feedback() {
        assert_eq!(ReadPoint::BeforeRendering.first_sample(false), FirstRead::Initialise);
        assert_eq!(ReadPoint::Unknown.first_sample(false), FirstRead::ScopeOpen);
        for point in [ReadPoint::BeforeRendering, ReadPoint::Unknown] {
            assert_eq!(point.first_sample(true), FirstRead::FeedbackLoop);
        }
    }

    #[test]
    fn open_scope_without_hook_is_named_missing_piece() {
        assert_eq!(first_read_decision(false, true, true, false), FirstRead::ScopeOpen);
    }

    #[test]
    fn writes_never_take_the_read_path() {
        assert_eq!(first_read_decision(false, false, false, false), FirstRead::Tracked);
    }

    #[test]
    fn depth_stencil_clear_value_mapping() {
        assert_eq!(
            init_clear_value(vk::Format::D32_SFLOAT_S8_UINT, Some([0.5, 3.0, 0.0, 0.0])).unwrap(),
            InitClear::DepthStencil { depth: 0.5, stencil: 3 }
        );
        assert_eq!(
            init_clear_value(vk::Format::D32_SFLOAT_S8_UINT, None).unwrap(),
            InitClear::DepthStencil { depth: 0.0, stencil: 0 }
        );
        assert!(init_clear_value(vk::Format::D32_SFLOAT, Some([2.0, 0.0, 0.0, 0.0])).is_err());
    }

    #[test]
    fn colour_clear_value_mapping() {
        assert_eq!(init_clear_value(vk::Format::R8G8B8A8_UNORM, None).unwrap(), InitClear::ColorFloat([0.0; 4]));
        assert_eq!(
            init_clear_value(vk::Format::R8G8B8A8_UNORM, Some([1.0, 0.5, 0.0, 1.0])).unwrap(),
            InitClear::ColorFloat([1.0, 0.5, 0.0, 1.0])
        );
        assert_eq!(init_clear_value(vk::Format::R32_UINT, None).unwrap(), InitClear::ColorZeroUint);
        assert!(init_clear_value(vk::Format::R32_UINT, Some([1.0, 0.0, 0.0, 0.0])).is_err());
    }
}

#[cfg(test)]
mod stencil_attachment_tests {
    use super::*;

    fn depth_view(format: vk::Format, aspect: vk::ImageAspectFlags) -> NativeBinding {
        NativeBinding::Image {
            owner: "test",
            role: ImageRole::Depth,
            image: vk::Image::null(),
            view: vk::ImageView::null(),
            format,
            extent: vk::Extent3D { width: 8, height: 8, depth: 1 },
            usage: vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            range: vk::ImageSubresourceRange { aspect_mask: aspect, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 },
            dimensions: (1, 1),
            clear: None,
            lease: Arc::new(()),
        }
    }

    /// te3ff (d): the scene depth target D32_SFLOAT_S8_UINT (both aspects in the view) is also the
    /// stencil attachment; depth-only formats, stencil-only formats and depth-only views are not.
    #[test]
    fn stencil_attachment_selected_by_format_and_view_aspects() {
        let both = vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL;
        for format in [vk::Format::D32_SFLOAT_S8_UINT, vk::Format::D24_UNORM_S8_UINT, vk::Format::D16_UNORM_S8_UINT] {
            assert!(stencil_attachment_format(format), "{format:?}");
            assert!(stencil_attachment_view(&depth_view(format, both)), "{format:?}");
            assert!(!stencil_attachment_view(&depth_view(format, vk::ImageAspectFlags::DEPTH)), "{format:?} depth-only view");
        }
        for format in [vk::Format::D32_SFLOAT, vk::Format::D16_UNORM, vk::Format::S8_UINT, vk::Format::R8G8B8A8_UNORM] {
            assert!(!stencil_attachment_format(format), "{format:?}");
            assert!(!stencil_attachment_view(&depth_view(format, both)), "{format:?}");
        }
    }
}
