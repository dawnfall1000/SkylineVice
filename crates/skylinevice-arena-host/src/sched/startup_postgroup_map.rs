//! Post-group lifecycle and menu-path map owners (target/handoff-postgroup-map.md).
//!
//! Everything here is derived from the retail ELF (PE RVA = VA + 0x10000):
//!
//! 1. A lifecycle phase oracle. Three one-shot, observe-only cuts publish the
//!    outer return at `0449C70B`, the stage-3 publication at `041E4C7F` and the
//!    stage-3 enter after its game-state pump at `04498849`. They never change
//!    a register, a stack word or the original continuation.
//! 2. Engine recipes for the console texture roots that the first menu frames
//!    request through `01BCBCD0`: the regular-frame auxiliary pair of
//!    `0184DAF0` (fixed and per-owner branches) and the AvPlayer output pair of
//!    `08D57E20`. A recipe is decoded from the guest cells the engine itself
//!    reads, before any console layout is prepared.
//! 3. A placement registry for the "borrowed" root arm (`cfg+0x10/+0x18` carry
//!    an address and a span resolved by `02C21360`). It refuses overlapping
//!    claims by different owners so no native image can silently alias another
//!    owner's storage.
//! 4. A Vulkan realisation of a recipe (format through `vk_formats`,
//!    optimal-tiling features queried first) used by the admission owner.
//!
//! No console pool, descriptor word or legacy table is written, and no recipe
//! is admitted by a hook in this file: the admission owner (texfamily at
//! `01BCBCD8`) calls `PlacementRegistry::claim` and `RootRecipe::realize`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};

use crate::vk_formats::engine_format_to_vk;

pub(crate) const PE_SHIFT: usize = 0x10000;

// ---------------------------------------------------------------- guest cells
/// g_retailStartupScheduler
static SCHEDULER: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("MenuWitnessR56MenuA3Operand0DCDBCA0"));
const SCHEDULER_EVENT_WORD: usize = 0x48;
const SCHEDULER_PENDING: usize = 0xB0;
const GAME_STATE: usize = 0x0DCE_C710;
const MODE_BYTE: usize = 0x0DCE_C758;
const MODE_SELECTOR: usize = 0x0C05_D4B8;
static OWNER_PTR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WitnessR25WitnessGenG191"));
const OWNER_FLAG: usize = 0x1B3;
static HANDSHAKE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WitnessR56MenuProbesG21"));
const STAGE3_ENTER_DONE: usize = 0x0AFA_9508;
// 08D57E20 / 08D57C70
const AV_PAIR: usize = 0x0E7B_B5E8; // {root, alias}
const AV_STATE: usize = 0x0E7B_B5B0;
const AV_FAILED: usize = 0x0E7B_B610;
const AV_EXTENT: usize = 0x0E7B_B4B8; // {u32 width, u32 height}
// 0184DB26: fixed arm borrowed storage published by 064F1750
const FIXED_ADDRESS: usize = 0x0BF1_89E8;
const FIXED_SPAN: usize = 0x0BF1_89F0;

/// Retail console texture-root flags passed in R8D by both producers.
pub(crate) const ROOT_FLAGS: u32 = 0x28;
/// Format codes whose desc+0xB word is 1 (`0184DBC5..0184DBE0`, `01BCBCD0`).
const DEPTH_CLASS: [u8; 4] = [0x14, 0x24, 0x37, 0x76];

// ------------------------------------------------------------------ guest I/O
pub(crate) trait Guest {
    fn read(&self, addr: usize, out: &mut [u8]) -> bool;
    fn u8(&self, addr: usize) -> Option<u8> {
        let mut b = [0; 1];
        self.read(addr, &mut b).then_some(b[0])
    }
    fn u16(&self, addr: usize) -> Option<u16> {
        let mut b = [0; 2];
        self.read(addr, &mut b).then(|| u16::from_le_bytes(b))
    }
    fn u32(&self, addr: usize) -> Option<u32> {
        let mut b = [0; 4];
        self.read(addr, &mut b).then(|| u32::from_le_bytes(b))
    }
    fn u64(&self, addr: usize) -> Option<u64> {
        let mut b = [0; 8];
        self.read(addr, &mut b).then(|| u64::from_le_bytes(b))
    }
}

/// Reads retail memory in place. Only cells the title itself dereferences on
/// the same path are read, each behind the title's own null test.
struct Live;

impl Guest for Live {
    fn read(&self, addr: usize, out: &mut [u8]) -> bool {
        if addr < 0x10000 {
            return false;
        }
        unsafe { std::ptr::copy_nonoverlapping(addr as *const u8, out.as_mut_ptr(), out.len()) };
        true
    }
}

fn va(image: usize, va: usize) -> usize {
    image + PE_SHIFT + va
}

// ----------------------------------------------------------- lifecycle oracle
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub(crate) enum Phase {
    /// The startup group has not returned on the initial thread.
    Group = 0,
    /// `0449C70B`: outer completion helper returned (rows 180..252 drained).
    OuterReturn = 1,
    /// `041E4C7F`: install lifecycle stage 3 published.
    Stage3Published = 2,
    /// `04498849`: stage-3 enter ran its game-state pump.
    Stage3Entered = 3,
}

static NOTE_SITES: std::sync::LazyLock<[(u32, &str, Phase); 3]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("MenuWitnessStartupGroupMainReturn") as u32, "outer-return", Phase::OuterReturn),
    (sv_core::sym!("PublishRetailInstallLifecycleStageThree") as u32, "stage3-publish", Phase::Stage3Published),
    (sv_core::sym!("PostgroupMapNotesAnchor4") as u32, "stage3-enter", Phase::Stage3Entered),
]);

static PHASE: AtomicU8 = AtomicU8::new(Phase::Group as u8);
static HITS: [AtomicU32; 3] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];

pub(crate) fn phase() -> Phase {
    match PHASE.load(Ordering::Acquire) {
        1 => Phase::OuterReturn,
        2 => Phase::Stage3Published,
        3 => Phase::Stage3Entered,
        _ => Phase::Group,
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Receipt {
    pub(crate) scheduler: u64,
    pub(crate) pending: Option<u32>,
    pub(crate) event_word: Option<u32>,
    pub(crate) game_state: Option<u32>,
    pub(crate) mode_byte: Option<u8>,
    pub(crate) mode_selector: Option<u32>,
    pub(crate) owner_flag: Option<u8>,
    pub(crate) handshake: Option<u8>,
    pub(crate) enter_done: Option<u8>,
    /// Stage object words `+0x10/+0x12/+0x14` (site 1 only).
    pub(crate) stage_words: Option<[u16; 3]>,
}

pub(crate) fn receipt(g: &dyn Guest, image: usize, stage_object: Option<usize>) -> Receipt {
    let scheduler = g.u64(va(image, *SCHEDULER)).unwrap_or(0);
    let sched = scheduler as usize;
    let owner = g.u64(va(image, *OWNER_PTR)).unwrap_or(0) as usize;
    Receipt {
        scheduler,
        pending: (sched != 0)
            .then(|| g.u32(sched + SCHEDULER_PENDING))
            .flatten(),
        event_word: (sched != 0)
            .then(|| g.u32(sched + SCHEDULER_EVENT_WORD))
            .flatten(),
        game_state: g.u32(va(image, GAME_STATE)),
        mode_byte: g.u8(va(image, MODE_BYTE)),
        mode_selector: g.u32(va(image, MODE_SELECTOR)),
        owner_flag: (owner != 0).then(|| g.u8(owner + OWNER_FLAG)).flatten(),
        handshake: g.u8(va(image, *HANDSHAKE)),
        enter_done: g.u8(va(image, STAGE3_ENTER_DONE)),
        stage_words: stage_object
            .and_then(|s| Some([g.u16(s + 0x10)?, g.u16(s + 0x12)?, g.u16(s + 0x14)?])),
    }
}

impl Receipt {
    fn describe(&self) -> String {
        let mut s = format!("sched={:#x}", self.scheduler);
        let mut put = |name: &str, v: Option<u64>| {
            let _ = match v {
                Some(v) => write!(s, " {name}={v:#x}"),
                None => write!(s, " {name}=?"),
            };
        };
        put("pending", self.pending.map(u64::from));
        put("event", self.event_word.map(u64::from));
        put("game_state", self.game_state.map(u64::from));
        put("mode_byte", self.mode_byte.map(u64::from));
        put("mode_selector", self.mode_selector.map(u64::from));
        put("owner_1b3", self.owner_flag.map(u64::from));
        put("handshake", self.handshake.map(u64::from));
        put("enter_done", self.enter_done.map(u64::from));
        if let Some(w) = self.stage_words {
            let _ = write!(s, " stage[+10,+12,+14]={:#x},{:#x},{:#x}", w[0], w[1], w[2]);
        }
        s
    }
}

fn note(g: &dyn Guest, image: usize, site: u32, rax: Option<usize>) -> Option<Receipt> {
    let (index, &(_, name, to)) = NOTE_SITES.iter().enumerate().find(|(_, s)| s.0 == site)?;
    let first = HITS[index].fetch_add(1, Ordering::AcqRel) == 0;
    PHASE.fetch_max(to as u8, Ordering::AcqRel);
    if !first {
        return None;
    }
    let r = receipt(g, image, (site == sv_core::sym!("PublishRetailInstallLifecycleStageThree") as u32).then_some(rax).flatten());
    eprintln!("SkylineVice postgroup lifecycle {name}: {}", r.describe());
    Some(r)
}

/// Observe lifecycle and arm the native launch-pad notification on the first
/// stage-three publication. `frame` is the thunk's saved-register frame (RAX
/// at +0x40). Always returns 0: the thunk replays the original instruction.
///
/// # Safety
/// `image` is the retail image base and `frame` the live saved-register frame.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_postgroup_map_note(
    image: usize,
    site: u32,
    frame: usize,
) -> u32 {
    if image == 0 {
        return 0;
    }
    let rax = (frame != 0)
        .then(|| Live.u64(frame + 0x40))
        .flatten()
        .map(|v| v as usize);
    let observed = note(&Live, image, site, rax);
    if site == sv_core::sym!("PublishRetailInstallLifecycleStageThree") as u32 && observed.is_some()
    {
        sv_input::guest::arm_startup_pad_login();
    }
    0
}

// ------------------------------------------------------------- root recipes
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Branch {
    /// `0184DB20`: `[owner+0x71]==1`, fixed 512x1024 format 0x1D.
    FrameFixed,
    /// `0184DB97`: geometry/format from the owner.
    FrameOwner,
    /// `08D57E20`: AvPlayer colour output.
    AvOutput,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RootRecipe {
    pub(crate) branch: Branch,
    pub(crate) width: u16,
    pub(crate) height: u16,
    /// desc+4 (word): array/mip count word the engine stores as 1.
    pub(crate) count_word: u16,
    pub(crate) format: u8,
    pub(crate) depth_class: bool,
    pub(crate) desc_flags: u8,
    pub(crate) flags: u32,
    /// cfg+0x10/+0x18 when the producer borrows storage (frame roots only).
    pub(crate) borrowed: Option<(u64, u64)>,
    pub(crate) clear: [f32; 4],
    /// Format byte of the auxiliary view built right after the root.
    pub(crate) aux_format: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FrameDecode {
    /// `[owner+0x40]` is already published (`0184DB1A -> 0184DE13`).
    Reuse {
        root: u64,
        alias_pending: bool,
        aux_format: u8,
    },
    /// Construct a root for this recipe.
    Create(RootRecipe),
    /// Dynamic arm with `[owner+0x48]` unresolved: stock resolves through
    /// `02C21360([owner+0x60])` first, so no recipe can be formed yet.
    Unresolved { owner_handle: u64 },
}

fn aux_format(g: &dyn Guest, owner: usize) -> Option<u8> {
    // 0184DE2E..0184DE3B: bit 9 of word [owner+0x6D] selects +0x28 else +0x2C.
    let word = g.u16(owner + 0x6D)?;
    g.u8(owner + if word & (1 << 9) != 0 { 0x28 } else { 0x2C })
}

/// Decodes what `0184DAF0(owner)` is about to ask `01BCBCD0` for.
pub(crate) fn decode_frame_textures(
    g: &dyn Guest,
    image: usize,
    owner: usize,
) -> Result<FrameDecode> {
    ensure!(owner != 0, "null frame-texture owner");
    let aux = aux_format(g, owner).context("owner format bytes unreadable")?;
    let root = g.u64(owner + 0x40).context("owner+0x40 unreadable")?;
    if root != 0 {
        let alias = g.u64(owner + 0x50).context("owner+0x50 unreadable")?;
        return Ok(FrameDecode::Reuse {
            root,
            alias_pending: alias == 0,
            aux_format: aux,
        });
    }
    if g.u8(owner + 0x71).context("owner+0x71 unreadable")? == 1 {
        let address = g
            .u64(va(image, FIXED_ADDRESS))
            .context("0BF189E8 unreadable")?;
        let span = g
            .u64(va(image, FIXED_SPAN))
            .context("0BF189F0 unreadable")?;
        return Ok(FrameDecode::Create(RootRecipe {
            branch: Branch::FrameFixed,
            width: 512,
            height: 1024,
            count_word: 1,
            format: 0x1D,
            depth_class: false,
            desc_flags: 3,
            flags: ROOT_FLAGS,
            borrowed: Some((address, span)),
            clear: [0.0; 4],
            aux_format: Some(aux),
        }));
    }
    let format = g.u8(owner + 0x2C).context("owner+0x2C unreadable")?;
    let width = g.u32(owner + 0x30).context("owner+0x30 unreadable")? as u16;
    let height = g.u32(owner + 0x34).context("owner+0x34 unreadable")? as u16;
    ensure!(width != 0 && height != 0, "empty frame-texture extent");
    let address = g.u64(owner + 0x48).context("owner+0x48 unreadable")?;
    if address == 0 {
        return Ok(FrameDecode::Unresolved {
            owner_handle: g.u64(owner + 0x60).unwrap_or(0),
        });
    }
    // The span is the legacy sizer's result (03819340); the cfg carries it.
    let alpha = if g.u8(owner + 0x6F).context("owner+0x6F unreadable")? & 0x40 != 0 {
        0.0
    } else {
        1.0
    };
    Ok(FrameDecode::Create(RootRecipe {
        branch: Branch::FrameOwner,
        width,
        height,
        count_word: 1,
        format,
        depth_class: DEPTH_CLASS.contains(&format),
        desc_flags: 3,
        flags: ROOT_FLAGS,
        borrowed: Some((address, 0)),
        clear: [0.0, 0.0, 0.0, alpha],
        aux_format: Some(aux),
    }))
}

/// Decodes `08D57E20`. `None` means the stock gate does not construct a pair.
pub(crate) fn decode_av_output(g: &dyn Guest, image: usize) -> Result<Option<RootRecipe>> {
    let root = g.u64(va(image, AV_PAIR)).context("0E7BB5E8 unreadable")?;
    let alias = g
        .u64(va(image, AV_PAIR + 8))
        .context("0E7BB5F0 unreadable")?;
    let state = g.u32(va(image, AV_STATE)).context("0E7BB5B0 unreadable")?;
    if root != 0 && alias != 0 {
        return Ok(None);
    }
    // 0184: `add ecx,-2; cmp ecx,2; ja` -> states 2..=4.
    if state.wrapping_sub(2) > 2 {
        return Ok(None);
    }
    let width = g.u32(va(image, AV_EXTENT)).context("0E7BB4B8 unreadable")? as u16;
    let height = g
        .u32(va(image, AV_EXTENT + 4))
        .context("0E7BB4BC unreadable")? as u16;
    // 01BCBCD0 returns null for a zero width or height (`01BCBCE?`).
    ensure!(
        width != 0 && height != 0,
        "empty AvPlayer output extent {width}x{height}"
    );
    Ok(Some(RootRecipe {
        branch: Branch::AvOutput,
        width,
        height,
        count_word: 1,
        format: 0x1C,
        depth_class: false,
        desc_flags: 0,
        flags: ROOT_FLAGS,
        borrowed: None,
        // xmmword 09AB2320: three zero floats, then binary32 1.0.
        clear: [0.0, 0.0, 0.0, 1.0],
        aux_format: None,
    }))
}

/// 08D57C70: pair construction is only attempted while the state is 4 and the
/// failure latch is not 3.
pub(crate) fn av_pair_gate(g: &dyn Guest, image: usize) -> Option<bool> {
    let state = g.u32(va(image, AV_STATE))?;
    let failed = g.u32(va(image, AV_FAILED))?;
    Some(failed != 3 && state == 4)
}

// ------------------------------------------------------ placement registry
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Lease {
    pub(crate) id: u64,
    pub(crate) generation: u64,
}

#[derive(Debug)]
struct Claim {
    end: u64,
    owner: u64,
    lease: Lease,
    reusable: bool,
}

#[derive(Default)]
pub(crate) struct PlacementRegistry {
    claims: BTreeMap<u64, Claim>,
    next: u64,
    generation: u64,
}

impl PlacementRegistry {
    /// Claims `[address, address+span)` for the engine object `owner`.
    ///
    /// The same owner re-claiming the identical range gets its lease back (the
    /// engine reuses `[owner+0x40]` on later calls). A different owner, or the
    /// same owner with a different extent, over a live range is refused: the
    /// engine decides aliasing explicitly and this registry never guesses it.
    pub(crate) fn claim(&mut self, address: u64, span: u64, owner: u64) -> Result<Lease> {
        self.claim_impl(address, span, owner, true)
    }

    /// A frame texture owns its claim independently of other image generations, even at
    /// the same address. Combine the overlap test and claim under the registry lock.
    pub(crate) fn claim_exclusive(&mut self, address: u64, span: u64, owner: u64) -> Result<Lease> {
        self.claim_impl(address, span, owner, false)
    }

    fn claim_impl(&mut self, address: u64, span: u64, owner: u64, reusable: bool) -> Result<Lease> {
        ensure!(address != 0 && span != 0, "empty placement range");
        let end = address.checked_add(span).context("placement range wraps")?;
        if let Some((&start, c)) = self
            .claims
            .range(..end)
            .next_back()
            .filter(|(_, c)| c.end > address)
        {
            ensure!(
                reusable && c.reusable && start == address && c.end == end && c.owner == owner,
                "placement {address:#x}+{span:#x} overlaps live claim {start:#x}..{:#x} of owner {:#x}",
                c.end,
                c.owner
            );
            return Ok(c.lease);
        }
        self.next += 1;
        self.generation += 1;
        let lease = Lease {
            id: self.next,
            generation: self.generation,
        };
        self.claims.insert(address, Claim { end, owner, lease, reusable });
        Ok(lease)
    }

    /// Retires every claim of `owner` (its destructor `0184FD00`).
    pub(crate) fn retire_owner(&mut self, owner: u64) -> usize {
        let before = self.claims.len();
        self.claims.retain(|_, c| c.owner != owner);
        before - self.claims.len()
    }

    /// Releases the claim that starts at `address` (backing retirement).
    pub(crate) fn release_address(&mut self, address: u64) -> bool {
        self.claims.remove(&address).is_some()
    }

    /// An old image must not remove a replacement's claim after address reuse.
    pub(crate) fn release_lease(&mut self, address: u64, lease: Lease) -> bool {
        if self.claims.get(&address).is_some_and(|c| c.lease == lease) {
            self.claims.remove(&address);
            true
        } else {
            false
        }
    }

    pub(crate) fn live(&self) -> usize {
        self.claims.len()
    }
}

pub(crate) static PLACEMENT: LazyLock<Mutex<PlacementRegistry>> =
    LazyLock::new(|| Mutex::new(PlacementRegistry::default()));

// ----------------------------------------------------------- Vulkan realise
pub(crate) struct NativeRoot {
    pub(crate) image: vk::Image,
    pub(crate) view: vk::ImageView,
    pub(crate) memory: vk::DeviceMemory,
    pub(crate) format: vk::Format,
    pub(crate) extent: vk::Extent2D,
}

impl NativeRoot {
    /// # Safety
    /// The caller owns `device` and destroys the root before it.
    pub(crate) unsafe fn destroy(self, device: &Device) {
        unsafe {
            device.destroy_image_view(self.view, None);
            device.destroy_image(self.image, None);
            device.free_memory(self.memory, None);
        }
    }
}

impl RootRecipe {
    pub(crate) const USAGE: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
        vk::ImageUsageFlags::COLOR_ATTACHMENT.as_raw()
            | vk::ImageUsageFlags::SAMPLED.as_raw()
            | vk::ImageUsageFlags::TRANSFER_SRC.as_raw()
            | vk::ImageUsageFlags::TRANSFER_DST.as_raw(),
    );

    /// Creates a device-local colour image for the recipe. Depth-class
    /// formats are refused (their producer needs the depth owner).
    ///
    /// # Safety
    /// Standard Vulkan object-lifetime rules apply.
    pub(crate) unsafe fn realize(
        &self,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
    ) -> Result<NativeRoot> {
        ensure!(
            !self.depth_class,
            "depth-class root {:#x} is not lowered here",
            self.format
        );
        let mapped = engine_format_to_vk(self.format, 0)
            .with_context(|| format!("engine format {:#x} has no Vulkan mapping", self.format))?;
        let props =
            unsafe { instance.get_physical_device_format_properties(physical, mapped.format) };
        mapped
            .check_optimal_features(
                props.optimal_tiling_features,
                Self::USAGE,
                vk::FormatFeatureFlags::empty(),
            )
            .map_err(|e| anyhow::anyhow!("{:?}: {e}", mapped.format))?;
        let extent = vk::Extent2D {
            width: u32::from(self.width),
            height: u32::from(self.height),
        };
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            extent.width <= limits.max_image_dimension2_d
                && extent.height <= limits.max_image_dimension2_d,
            "root extent {}x{} exceeds device limits",
            extent.width,
            extent.height
        );
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(mapped.format)
            .extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(Self::USAGE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let image = unsafe { device.create_image(&info, None)? };
        let made = (|| unsafe {
            let req = device.get_image_memory_requirements(image);
            let mem = instance.get_physical_device_memory_properties(physical);
            let kind = (0..mem.memory_type_count)
                .find(|&i| {
                    req.memory_type_bits & (1 << i) != 0
                        && mem.memory_types[i as usize]
                            .property_flags
                            .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
                })
                .context("no device-local memory type")?;
            let memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(kind),
                None,
            )?;
            if let Err(e) = device.bind_image_memory(image, memory, 0) {
                device.free_memory(memory, None);
                bail!(e);
            }
            let view = device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(mapped.format)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .level_count(1)
                            .layer_count(1),
                    ),
                None,
            );
            match view {
                Ok(view) => Ok(NativeRoot {
                    image,
                    view,
                    memory,
                    format: mapped.format,
                    extent,
                }),
                Err(e) => {
                    device.free_memory(memory, None);
                    bail!(e)
                }
            }
        })();
        if made.is_err() {
            unsafe { device.destroy_image(image, None) };
        }
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Sparse little-endian guest memory.
    #[derive(Default)]
    struct Fake(HashMap<usize, u8>);

    impl Fake {
        fn put(&mut self, addr: usize, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.0.insert(addr + i, *b);
            }
        }
        fn put32(&mut self, a: usize, v: u32) {
            self.put(a, &v.to_le_bytes());
        }
        fn put64(&mut self, a: usize, v: u64) {
            self.put(a, &v.to_le_bytes());
        }
    }

    impl Guest for Fake {
        fn read(&self, addr: usize, out: &mut [u8]) -> bool {
            for (i, o) in out.iter_mut().enumerate() {
                match self.0.get(&(addr + i)) {
                    Some(b) => *o = *b,
                    None => return false,
                }
            }
            true
        }
    }

    const IMAGE: usize = 0x1_4000_0000;
    const OWNER: usize = 0x2_0000_0000;

    fn frame_owner(fixed: bool) -> Fake {
        let mut g = Fake::default();
        g.put64(OWNER + 0x40, 0);
        g.put64(OWNER + 0x50, 0);
        g.put(OWNER + 0x71, &[fixed as u8]);
        g.put(OWNER + 0x2C, &[0x1C]);
        g.put(OWNER + 0x28, &[0x1D]);
        g.put(OWNER + 0x6D, &0x0200u16.to_le_bytes());
        g.put(OWNER + 0x6F, &[0x40]);
        g.put32(OWNER + 0x30, 1920);
        g.put32(OWNER + 0x34, 1080);
        g.put64(OWNER + 0x48, 0x40_0000);
        g.put64(OWNER + 0x60, 0x77);
        g.put64(va(IMAGE, FIXED_ADDRESS), 0xF0_0010_0000);
        g.put64(va(IMAGE, FIXED_SPAN), 0x20_0000);
        g
    }

    #[test]
    fn fixed_frame_root_matches_0184db26() {
        let FrameDecode::Create(r) =
            decode_frame_textures(&frame_owner(true), IMAGE, OWNER).unwrap()
        else {
            panic!("fixed arm must create");
        };
        assert_eq!(
            (r.width, r.height, r.format, r.desc_flags, r.flags),
            (512, 1024, 0x1D, 3, 0x28)
        );
        assert_eq!(r.borrowed, Some((0xF0_0010_0000, 0x20_0000)));
        assert_eq!(r.clear, [0.0; 4]);
        // bit 9 of owner+0x6D set -> aux format from +0x28.
        assert_eq!(r.aux_format, Some(0x1D));
    }

    #[test]
    fn owner_frame_root_matches_0184db97() {
        let FrameDecode::Create(r) =
            decode_frame_textures(&frame_owner(false), IMAGE, OWNER).unwrap()
        else {
            panic!("owner arm must create");
        };
        assert_eq!(
            (r.width, r.height, r.format, r.depth_class),
            (1920, 1080, 0x1C, false)
        );
        assert_eq!(r.borrowed, Some((0x40_0000, 0)));
        // [owner+0x6F] & 0x40 -> logical alpha 0.
        assert_eq!(r.clear, [0.0, 0.0, 0.0, 0.0]);
        let mut g = frame_owner(false);
        g.put(OWNER + 0x6F, &[0]);
        let FrameDecode::Create(r) = decode_frame_textures(&g, IMAGE, OWNER).unwrap() else {
            panic!()
        };
        assert_eq!(r.clear[3], 1.0);
        g.put(OWNER + 0x2C, &[0x14]);
        let FrameDecode::Create(r) = decode_frame_textures(&g, IMAGE, OWNER).unwrap() else {
            panic!()
        };
        assert!(r.depth_class);
        g.put64(OWNER + 0x48, 0);
        assert_eq!(
            decode_frame_textures(&g, IMAGE, OWNER).unwrap(),
            FrameDecode::Unresolved { owner_handle: 0x77 }
        );
        g.put32(OWNER + 0x30, 0);
        assert!(decode_frame_textures(&g, IMAGE, OWNER).is_err());
    }

    #[test]
    fn existing_root_is_reused_and_alias_state_is_exposed() {
        let mut g = frame_owner(true);
        g.put64(OWNER + 0x40, 0xAA);
        assert_eq!(
            decode_frame_textures(&g, IMAGE, OWNER).unwrap(),
            FrameDecode::Reuse {
                root: 0xAA,
                alias_pending: true,
                aux_format: 0x1D
            }
        );
        g.put64(OWNER + 0x50, 0xBB);
        assert!(matches!(
            decode_frame_textures(&g, IMAGE, OWNER).unwrap(),
            FrameDecode::Reuse {
                alias_pending: false,
                ..
            }
        ));
        assert!(decode_frame_textures(&g, IMAGE, 0).is_err());
    }

    #[test]
    fn av_output_matches_08d57e20() {
        let mut g = Fake::default();
        g.put64(va(IMAGE, AV_PAIR), 0);
        g.put64(va(IMAGE, AV_PAIR + 8), 0);
        g.put32(va(IMAGE, AV_STATE), 4);
        g.put32(va(IMAGE, AV_FAILED), 0);
        g.put32(va(IMAGE, AV_EXTENT), 1920);
        g.put32(va(IMAGE, AV_EXTENT + 4), 1080);
        let r = decode_av_output(&g, IMAGE).unwrap().unwrap();
        assert_eq!(
            (r.width, r.height, r.format, r.flags),
            (1920, 1080, 0x1C, 0x28)
        );
        assert_eq!(r.clear, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(r.borrowed, None);
        assert_eq!(av_pair_gate(&g, IMAGE), Some(true));
        for state in [0u32, 1, 5, 0xFFFF_FFFF] {
            g.put32(va(IMAGE, AV_STATE), state);
            assert_eq!(decode_av_output(&g, IMAGE).unwrap(), None, "state {state}");
        }
        g.put32(va(IMAGE, AV_STATE), 2);
        assert!(decode_av_output(&g, IMAGE).unwrap().is_some());
        assert_eq!(av_pair_gate(&g, IMAGE), Some(false));
        g.put64(va(IMAGE, AV_PAIR), 1);
        g.put64(va(IMAGE, AV_PAIR + 8), 2);
        assert_eq!(decode_av_output(&g, IMAGE).unwrap(), None);
        g.put64(va(IMAGE, AV_PAIR + 8), 0);
        g.put32(va(IMAGE, AV_EXTENT), 0);
        assert!(decode_av_output(&g, IMAGE).is_err());
    }

    #[test]
    fn exclusive_placement_does_not_share_or_release_a_new_generation() {
        let mut p = PlacementRegistry::default();
        let old = p.claim_exclusive(0x1000, 0x1000, 1).unwrap();
        assert!(p.claim_exclusive(0x1000, 0x1000, 1).is_err());
        assert!(p.claim(0x1000, 0x1000, 1).is_err());
        assert!(p.release_lease(0x1000, old));
        let new = p.claim_exclusive(0x1000, 0x1000, 1).unwrap();
        assert_ne!(old, new);
        assert!(!p.release_lease(0x1000, old));
        assert!(p.release_lease(0x1000, new));
    }

    #[test]
    fn placement_refuses_overlap_and_releases_with_the_owner() {
        let mut p = PlacementRegistry::default();
        let a = p.claim(0x1000, 0x1000, 1).unwrap();
        assert_eq!(
            p.claim(0x1000, 0x1000, 1).unwrap(),
            a,
            "same owner and extent is idempotent"
        );
        assert!(
            p.claim(0x1000, 0x2000, 1).is_err(),
            "same owner, different extent"
        );
        assert!(p.claim(0x1800, 0x100, 2).is_err(), "inside a live range");
        assert!(p.claim(0x0800, 0x900, 2).is_err(), "straddles the start");
        assert!(p.claim(0x1FFF, 0x10, 2).is_err(), "straddles the end");
        assert!(p.claim(0, 0x10, 2).is_err() && p.claim(0x4000, 0, 2).is_err());
        assert!(p.claim(u64::MAX - 4, 0x10, 2).is_err());
        let b = p.claim(0x2000, 0x1000, 2).unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!(p.retire_owner(1), 1);
        let l = p.claim(0x9000, 0x1000, 9).unwrap();
        assert!(p.release_address(0x9000));
        assert!(!p.release_address(0x9000));
        assert_ne!(p.claim(0x9000, 0x1000, 9).unwrap().generation, l.generation);
        assert!(p.release_address(0x9000));
        assert_eq!(p.live(), 1);
        let c = p.claim(0x1000, 0x1000, 3).unwrap();
        assert!(c.generation > b.generation, "reuse gets a fresh generation");
    }

    #[test]
    fn lifecycle_notes_are_one_shot_and_monotonic() {
        let mut g = Fake::default();
        let sched = 0x3_0000_0000usize;
        g.put64(va(IMAGE, *SCHEDULER), sched as u64);
        g.put32(sched + SCHEDULER_PENDING, 0);
        g.put32(sched + SCHEDULER_EVENT_WORD, 1);
        g.put32(va(IMAGE, GAME_STATE), 0);
        g.put(va(IMAGE, MODE_BYTE), &[0]);
        g.put32(va(IMAGE, MODE_SELECTOR), 0);
        g.put(va(IMAGE, *HANDSHAKE), &[1]);
        g.put(va(IMAGE, STAGE3_ENTER_DONE), &[0]);
        g.put64(va(IMAGE, *OWNER_PTR), (sched + 0x1000 - 0x1B3) as u64);
        g.put(sched + 0x1000, &[1]);
        let stage = 0x4_0000_0000usize;
        g.put(stage + 0x10, &2u16.to_le_bytes());
        g.put(stage + 0x12, &2u16.to_le_bytes());
        g.put(stage + 0x14, &0xFFFFu16.to_le_bytes());
        assert_eq!(phase(), Phase::Group);
        assert!(note(&g, IMAGE, 0x0449_9999, None).is_none(), "unknown site");
        let r = note(&g, IMAGE, sv_core::sym!("MenuWitnessStartupGroupMainReturn") as u32, None).expect("first outer return");
        assert_eq!(
            (r.pending, r.event_word, r.owner_flag),
            (Some(0), Some(1), Some(1))
        );
        assert!(note(&g, IMAGE, sv_core::sym!("MenuWitnessStartupGroupMainReturn") as u32, None).is_none());
        assert_eq!(phase(), Phase::OuterReturn);
        let r = note(&g, IMAGE, sv_core::sym!("PublishRetailInstallLifecycleStageThree") as u32, Some(stage)).expect("publish");
        assert_eq!(r.stage_words, Some([2, 2, 0xFFFF]));
        let _ = note(&g, IMAGE, sv_core::sym!("PostgroupMapNotesAnchor4") as u32, None);
        assert_eq!(phase(), Phase::Stage3Entered);
        // A late repeat of an earlier site cannot move the phase backwards.
        let _ = note(&g, IMAGE, sv_core::sym!("MenuWitnessStartupGroupMainReturn") as u32, None);
        assert_eq!(phase(), Phase::Stage3Entered);
        assert_eq!(
            unsafe { skylinevice_postgroup_map_note(0, sv_core::sym!("MenuWitnessStartupGroupMainReturn") as u32, 0) },
            0
        );
    }

    fn rtx_5080() -> Result<(ash::Entry, Instance, vk::PhysicalDevice)> {
        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?
        };
        let physical = unsafe { instance.enumerate_physical_devices()? }
            .into_iter()
            .find(|&p| {
                unsafe { instance.get_physical_device_properties(p) }
                    .device_name_as_c_str()
                    .is_ok_and(|n| n.to_string_lossy().contains("RTX 5080"))
            });
        match physical {
            Some(p) => Ok((entry, instance, p)),
            None => {
                unsafe { instance.destroy_instance(None) };
                bail!("RTX 5080 not found")
            }
        }
    }

    /// Clears the root to the recipe's logical clear value and reads texel 0
    /// and the last texel back through a host-visible buffer.
    unsafe fn clear_and_read(
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        queue: vk::Queue,
        family: u32,
        root: &NativeRoot,
        clear: [f32; 4],
    ) -> Result<([u8; 4], [u8; 4])> {
        unsafe {
            let bytes = u64::from(root.extent.width) * u64::from(root.extent.height) * 4;
            let buffer = device.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(bytes)
                    .usage(vk::BufferUsageFlags::TRANSFER_DST),
                None,
            )?;
            let req = device.get_buffer_memory_requirements(buffer);
            let mem = instance.get_physical_device_memory_properties(physical);
            let kind = (0..mem.memory_type_count)
                .find(|&i| {
                    req.memory_type_bits & (1 << i) != 0
                        && mem.memory_types[i as usize].property_flags.contains(
                            vk::MemoryPropertyFlags::HOST_VISIBLE
                                | vk::MemoryPropertyFlags::HOST_COHERENT,
                        )
                })
                .context("no host-visible memory")?;
            let memory = device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(kind),
                None,
            )?;
            device.bind_buffer_memory(buffer, memory, 0)?;
            let pool = device.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(family),
                None,
            )?;
            let cb = device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?[0];
            let range = vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1);
            let barrier = |old, new, src, dst| {
                vk::ImageMemoryBarrier::default()
                    .old_layout(old)
                    .new_layout(new)
                    .src_access_mask(src)
                    .dst_access_mask(dst)
                    .image(root.image)
                    .subresource_range(range)
            };
            device.begin_command_buffer(
                cb,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?; #[allow(unused_unsafe)] unsafe { sv_vkcore::vk_diag::mark_begin(cb) };
            device.cmd_pipeline_barrier(
                cb,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier(
                    vk::ImageLayout::UNDEFINED,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    vk::AccessFlags::empty(),
                    vk::AccessFlags::TRANSFER_WRITE,
                )],
            );
            device.cmd_clear_color_image(
                cb,
                root.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &vk::ClearColorValue { float32: clear },
                &[range],
            );
            device.cmd_pipeline_barrier(
                cb,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier(
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    vk::AccessFlags::TRANSFER_WRITE,
                    vk::AccessFlags::TRANSFER_READ,
                )],
            );
            device.cmd_copy_image_to_buffer(
                cb,
                root.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                buffer,
                &[vk::BufferImageCopy::default()
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .layer_count(1),
                    )
                    .image_extent(vk::Extent3D {
                        width: root.extent.width,
                        height: root.extent.height,
                        depth: 1,
                    })],
            );
            device.end_command_buffer(cb)?;
            let fence = device.create_fence(&vk::FenceCreateInfo::default(), None)?;
            let cbs = [cb];
            device.queue_submit(
                queue,
                &[vk::SubmitInfo::default().command_buffers(&cbs)],
                fence,
            )?;
            device.wait_for_fences(&[fence], true, 10_000_000_000)?;
            let ptr = device
                .map_memory(memory, 0, bytes, vk::MemoryMapFlags::empty())?
                .cast::<u8>();
            let head = [*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)];
            let at = bytes as usize - 4;
            let tail = [
                *ptr.add(at),
                *ptr.add(at + 1),
                *ptr.add(at + 2),
                *ptr.add(at + 3),
            ];
            device.unmap_memory(memory);
            device.destroy_fence(fence, None);
            device.destroy_command_pool(pool, None);
            device.destroy_buffer(buffer, None);
            device.free_memory(memory, None);
            Ok((head, tail))
        }
    }

    #[test]
    #[ignore = "requires NVIDIA GeForce RTX 5080 with Vulkan 1.3"]
    fn recipes_realise_and_clear_on_the_rtx_5080() -> Result<()> {
        let (_entry, instance, physical) = rtx_5080()?;
        let result = (|| unsafe {
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .context("no graphics queue")? as u32;
            let queue_info = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let device = instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queue_info),
                None,
            )?;
            let result = (|| {
                let queue = device.get_device_queue(family, 0);
                // 0184DB26: fixed 512x1024 SRGB, logical clear zero.
                let FrameDecode::Create(fixed) =
                    decode_frame_textures(&frame_owner(true), IMAGE, OWNER)?
                else {
                    bail!("fixed arm");
                };
                let root = fixed.realize(&instance, physical, &device)?;
                assert_eq!(root.format, vk::Format::R8G8B8A8_SRGB);
                assert_eq!((root.extent.width, root.extent.height), (512, 1024));
                let (head, tail) = clear_and_read(
                    &instance,
                    physical,
                    &device,
                    queue,
                    family,
                    &root,
                    fixed.clear,
                )?;
                assert_eq!((head, tail), ([0; 4], [0; 4]));
                root.destroy(&device);
                // 08D57E20: UNORM 1920x1080 cleared to (0,0,0,1) -> alpha 255.
                let mut g = Fake::default();
                g.put64(va(IMAGE, AV_PAIR), 0);
                g.put64(va(IMAGE, AV_PAIR + 8), 0);
                g.put32(va(IMAGE, AV_STATE), 4);
                g.put32(va(IMAGE, AV_EXTENT), 1920);
                g.put32(va(IMAGE, AV_EXTENT + 4), 1080);
                let av = decode_av_output(&g, IMAGE)?.context("gate")?;
                let root = av.realize(&instance, physical, &device)?;
                assert_eq!(root.format, vk::Format::R8G8B8A8_UNORM);
                let (head, tail) =
                    clear_and_read(&instance, physical, &device, queue, family, &root, av.clear)?;
                assert_eq!((head, tail), ([0, 0, 0, 255], [0, 0, 0, 255]));
                root.destroy(&device);
                // Owner arm with a depth-class format is refused, not remapped.
                let mut owner = frame_owner(false);
                owner.put(OWNER + 0x2C, &[0x14]);
                let FrameDecode::Create(depth) = decode_frame_textures(&owner, IMAGE, OWNER)?
                else {
                    bail!("owner arm");
                };
                assert!(depth.realize(&instance, physical, &device).is_err());
                // An unmapped engine format is refused too.
                let mut odd = fixed.clone();
                odd.format = 0xFE;
                assert!(odd.realize(&instance, physical, &device).is_err());
                Ok(())
            })();
            device.destroy_device(None);
            result
        })();
        unsafe { instance.destroy_instance(None) };
        result
    }
}
