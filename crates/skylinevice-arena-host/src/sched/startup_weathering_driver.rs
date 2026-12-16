//! Weathering stage-three owners that serve the tiled generator chain at the engine decision,
//! before the console resources exist (r54-p9). Child of `startup_row180_weathering3`.
//!
//! ELF VAs; PE RVA = VA + `0x10000`. Static evidence only (Capstone over the retail ELF,
//! `tools/census/r54_p9_cut_liveness.py`, `docs/engine/ps5-weathering-tiled-generators.md`); no title
//! edge of this module is observed.
//!
//! # What this owns
//!
//! * **Pixel extent** (`041EAFBB`, inside the tile-resource factory `041EA650`): the factory
//!   computes `tiles = (w + 31) >> 5` from the frame extent and creates the tile-flag image
//!   (`1BC6540`, `1BC9780`), the C09 args root (`041EB039`) and the tile list (`041EB161`) from
//!   it. Only the tile counts survive in `[0B3F53E4]/[0B3F53E8]`. The generator's push
//!   constants are the *pixel* extents, so a window at the `lea eax,[r12+0x1F]` of the height
//!   half reads `R14D = w + 31` (the `cmovns` result of `041EAF57`) and `R12D = h` and publishes
//!   them here ([`skylinevice_weathering_extent`]). Inference: the CS cbuffer extent (+0x44) is the
//!   same frame extent; witness it at the first generator dispatch.
//! * **Generator dispatch** (`0633C8E8 .. 0633CA6A`, CS 5-3147): the stock block selects stage
//!   `[effect+C60][...]` (the owned CPU effect has no console stage objects), binds three view
//!   slots and calls `00920B80(ctx, (tx+7)>>3, (ty+7)>>3, 1)`. The owner skips exactly that
//!   window (`r54_p9_cut_liveness.py`: no callee-saved register or stack slot written by the
//!   window is read after the join `0633CA6F`) and records the same dispatch natively over the live
//!   views: tile flags (sampled view of root `[0B3F53A0]`, slot value `[[root+8]+0x28]`), C09
//!   args alias `[0B3F53C0]` and list alias `[0B3F53D8]` (G3 registry views), then publishes the
//!   [`RecordedArgs`](super::indirect_args::RecordedArgs) the shared tiled draw consumes.
//! * Stock sets `byte [ctx+0x12124] = 1` right before the dispatch (work byte read by the draw
//!   primitive); the owner stores the same byte.
//!
//! * **Reset** (`0315DCFC .. 0315DED9`, CS 5-3148, r55-n3): the stock window selects the stage,
//!   uploads `{3,0,0,0}` through `WriteComputeScalarArguments` (`001537B0`) and dispatches
//!   `((tx+7)>>3, (ty+7)>>3, 64)`. The join `0315DEDE` is **not** a pure skip, but the live
//!   values are plain arithmetic of registers set before the window, which the installer thunk
//!   reproduces after the native owner returns: `R14D = ((R14D >> EBX) >> 1) + 7` (`0315DD0F`,
//!   `0315DE67`, `0315DEA2`) and `[RSP+0x60] = (R9D >> 1) + 7` (`0315DE64`, `0315DE8F`,
//!   `0315DEA6`); `0315DF2D`/`0315DF35` consume them as `>> 3` group counts of the next stage.
//!   (There is no compare of the stage object in that arithmetic: the halving is unconditional;
//!   the earlier note that it depends on the stage compare was wrong, the compare at `0315DD56`
//!   only decides the dirty bits stored at `ctx+0x10/+0x20`, which nothing after the join reads for
//!   the owned effect.) The owner records `weathering_pass::record_reset`: C09 args from the
//!   prebuilt `ArgsReset` (`vertex_count` 3 from `0315DCEF`), flags clear, list fill.
//! * Accumulate (`0633AF55`) and classifier (`0633BFE2`): see `startup_weathering_compute`.
use super::{DONE, STOCK, SHIFT, bridge, guest_u64, indirect_args, read, weathering_pass};
use crate::startup_reader_chokes::{self as chokes, ImageRole, NativeBinding};
use crate::startup_row180_ph_g3::{G3View, view};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::{collections::BTreeMap, sync::Mutex};

/// Tile-flag texture root (`mov rcx,[0B3F53A0]; rcx=[rcx+8]; rcx=[rcx+0x28]` at `0633C82A`).
pub(crate) static FLAGS_ROOT_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WeatheringDriverFlagsRootCell"));
/// C09 args root `0B3F53B8` and its UAV alias (generator slot value, `0633C880`).
pub(crate) static ARGS_ALIAS_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WeatheringDriverArgsAliasCell"));
/// Tile list root `0B3F53D0` and its UAV alias (`0633C8BA`).
pub(crate) static LIST_ALIAS_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WeatheringDriverListAliasCell"));
/// Tile counts (`0633CA42/0633CA48`: groups are `(count + 7) >> 3`).
pub(crate) static TILES_X_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WeatheringDriverTilesXCell"));
pub(crate) static TILES_Y_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WeatheringDriverTilesYCell"));
/// The cut site: the effect-cell reader `mov rax,[0B3F4EB8]` that opens the generator block.
pub(crate) static GENERATOR_SITE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering2AnchorsAnchor7"));
/// Tile-resource factory window (`lea eax,[r12+0x1F]`).
pub(crate) static EXTENT_SITE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering3ExtentAnchor9"));
const CTX_WORK: usize = 0x12124;
/// Reset cut site (`mov rax,[0B3F4EB8]` that opens the reset block) and its join.
pub(crate) static RESET_SITE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180Weathering2AnchorsAnchor3"));
/// Tile-flags UAV view record cell (`0315DC1C..0315DCC0` stores it into slot word `0B3F53B0`).
pub(crate) static FLAGS_UAV_CELL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("WeatheringDriverFlagsUavCell"));
/// Widest/tallest frame the generator's two 16-bit pixel coordinates represent.
const MAX_WIDTH: u32 = 65528;
const MAX_HEIGHT: u32 = 65535;

static EXTENTS: Mutex<BTreeMap<usize, [u32; 2]>> = Mutex::new(BTreeMap::new());

// Keep only the latest reset per title. Vulkan resource leases belong to the recording.
static RESETS: Mutex<BTreeMap<usize, ResetWitness>> = Mutex::new(BTreeMap::new());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AliasIdentity {
    generation: u64,
    buffer: vk::Buffer,
    offset: u64,
    range: u64,
    stride: u32,
}

impl From<&G3View> for AliasIdentity {
    fn from(view: &G3View) -> Self {
        let desc = view.descriptor();
        Self { generation: view.generation, buffer: desc.buffer, offset: desc.offset,
            range: desc.range, stride: view.stride }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResetWitness {
    key: sv_frame::FrameGeneration,
    flags: vk::Image,
    args: AliasIdentity,
    list: AliasIdentity,
    contract: TileContract,
}

impl ResetWitness {
    fn capture(key: sv_frame::FrameGeneration, flags: &NativeBinding, args: &G3View,
               list: &G3View, contract: TileContract) -> Result<Self> {
        let NativeBinding::Image { image, .. } = flags else { bail!("C09 flags must be an image") };
        Ok(Self { key, flags: *image, args: args.into(), list: list.into(), contract })
    }

    fn require(self, reset: Option<Self>) -> Result<()> {
        ensure!(reset == Some(self), "C09 generator requires matching job 82 reset: reset={reset:?} generator={self:?}");
        Ok(())
    }
}

/// `R14D = w + 31`, `R12D = h` at the factory window. Returns 0 (the thunk ignores it).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_weathering_extent(image: usize, width_plus_31: u32, height: u32) -> u32 {
    match capture_extent(image, width_plus_31, height) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("SkylineVice weathering extent {EXTENT_SITE:08X}: {error:#}");
            1
        }
    }
}

/// Pure: the pixel extent the factory's `w + 31` / `h` registers carry.
pub(crate) fn pixels_from_factory(width_plus_31: u32, height: u32) -> Result<[u32; 2]> {
    let width = width_plus_31.checked_sub(31).context("factory width register below 31")?;
    ensure!(
        (1..=MAX_WIDTH).contains(&width) && (1..=MAX_HEIGHT).contains(&height),
        "factory extent {width}x{height} is not representable by the tile generator"
    );
    Ok([width, height])
}

fn capture_extent(image: usize, width_plus_31: u32, height: u32) -> Result<()> {
    ensure!(image != 0, "missing title image");
    let pixels = pixels_from_factory(width_plus_31, height)?;
    EXTENTS
        .lock()
        .ok()
        .context("weathering extent registry poisoned")?
        .insert(image, pixels);
    Ok(())
}

pub(crate) fn extent(image: usize) -> Result<Option<[u32; 2]>> {
    Ok(EXTENTS
        .lock()
        .ok()
        .context("weathering extent registry poisoned")?
        .get(&image)
        .copied())
}

pub(crate) fn retire_extents() -> bool {
    fn clear<T>(registry: &Mutex<BTreeMap<usize, T>>) -> bool {
        registry.lock().map(|mut all| {
            let had = !all.is_empty();
            all.clear();
            had
        }).unwrap_or(false)
    }
    let had_resets = clear(&RESETS);
    clear(&EXTENTS) || had_resets
}

/// The engine tile geometry the whole chain agrees on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TileContract {
    pub(crate) tiles: [u32; 2],
    pub(crate) pixels: [u32; 2],
}

impl TileContract {
    /// Pure join of the engine tile counts and the captured pixel extent.
    pub(crate) fn derive(tiles: [u32; 2], pixels: Option<[u32; 2]>) -> Result<(Self, indirect_args::TileArgsGrid)> {
        let pixels = pixels.context(
            "no pixel extent captured from the tile-resource factory 041EA650 (window 041EAFBB not installed or not yet run)",
        )?;
        ensure!(tiles[0] != 0 && tiles[1] != 0, "tile counts are zero: the tile resources are not created");
        // `grid` proves tiles == ceil(pixels / 32) in both axes.
        let grid = indirect_args::grid(pixels[0], pixels[1], tiles)?;
        Ok((Self { tiles, pixels }, grid))
    }

    pub(crate) fn read(image: usize) -> Result<(Self, indirect_args::TileArgsGrid)> {
        let cell = |at: usize| -> Result<u32> { Ok(u32::from_le_bytes(read::<4>(image + SHIFT + at)?)) };
        Self::derive([cell((*TILES_X_CELL))?, cell((*TILES_Y_CELL))?], extent(image)?)
    }
}

/// Sampled tile-flag view: the slot value of `0633C82A` is `[[[0B3F53A0]+8]+0x28]`.
fn flags_srv_record(image: usize) -> Result<usize> {
    let root = guest_u64(image + SHIFT + (*FLAGS_ROOT_CELL))?;
    ensure!(root != 0, "tile flags root {FLAGS_ROOT_CELL:#010x} is null");
    let backing = guest_u64(root + 8)?;
    ensure!(backing != 0, "tile flags root {root:#x} has no backing at +8");
    let record = guest_u64(backing + 0x28)?;
    ensure!(record != 0, "tile flags backing {backing:#x} has no sampled view at +0x28");
    Ok(record)
}

/// Checks the resolved flags binding the generator fetches (`OpImageFetch`, R32_UINT, LOD 0).
pub(crate) fn check_flags(binding: &NativeBinding, tiles: [u32; 2]) -> Result<()> {
    let NativeBinding::Image { role, format, extent, usage, view, range, .. } = binding else {
        bail!("tile flags view resolved to a buffer");
    };
    ensure!(
        *role == ImageRole::Sampled
            && *format == vk::Format::R32_UINT
            && usage.contains(vk::ImageUsageFlags::SAMPLED)
            && *view != vk::ImageView::null()
            && [extent.width, extent.height] == tiles
            && extent.depth == 1
            && range.base_mip_level == 0
            && range.level_count == 1
            && range.layer_count == 1,
        "tile flags view {binding:?} is not the R32_UINT {}x{} sampled image the generator fetches",
        tiles[0],
        tiles[1]
    );
    Ok(())
}

fn flags_srv(image: usize, tiles: [u32; 2]) -> Result<NativeBinding> {
    let record = flags_srv_record(image)?;
    let binding = chokes::resolve_binding(image, record)?
        .with_context(|| format!("tile flags view record {record:#x} has no native owner"))?;
    check_flags(&binding, tiles)?;
    Ok(binding)
}

/// Classifier binding 11 is the C09 UAV, not merely any R32_UINT view of the same size.
/// Verify that the reset/classifier allocation is the backing the generator will sample.
pub(super) fn check_classifier_flags(image: usize, tiles: [u32; 2], uav: &NativeBinding) -> Result<()> {
    let srv = flags_srv(image, tiles)?;
    let (NativeBinding::Image { image: write, format, extent, range, .. },
         NativeBinding::Image { image: read, extent: expected, .. }) = (uav, &srv) else {
        bail!("Weathering flag backing did not resolve to two native image views");
    };
    ensure!(write == read && format == &vk::Format::R32_UINT && extent == expected
        && range.base_mip_level == 0 && range.level_count == 1
        && range.base_array_layer == 0 && range.layer_count == 1
        && range.aspect_mask == vk::ImageAspectFlags::COLOR,
        "Weathering classifier UAV is not the generator's exact R32_UINT flag backing");
    ensure!(chokes::tracked_upload_layout(image, *write)?.is_some(),
        "Weathering classifier would read/modify flags before a tracked producer wrote them");
    Ok(())
}

fn alias(image: usize, cell: usize, what: &str) -> Result<G3View> {
    let view = view(image, cell)?.with_context(|| format!("{what} {cell:#010x} has no native G3 view"))?;
    ensure!(view.alias, "{what} {cell:#010x} is the root, not its UAV alias");
    Ok(view)
}

/// `0633CA6A` natively. `Ok(DONE)` = recorded and published; the thunk resumes at the join.
///
/// # Safety
/// `image` is the live attached title image and `ctx` the renderer context of the stock block
/// (`R14` at `0633C8E8`), on the thread that owns the active recording.
pub(crate) unsafe fn generator_cut(image: usize, ctx: usize) -> Result<u32> {
    ensure!(image != 0 && ctx != 0, "missing generator image or context");
    dispatch_generator(image, false)?;
    // 0633CA51..: byte [ctx+0x12124] = 1 right before the stock call.
    unsafe { (ctx as *mut u8).add(CTX_WORK).write(1) };
    Ok(DONE)
}

/// 0633CC7B snapshots this byte before the first of the 64 state changes.
/// 0633D9C3 uses only bit zero. Never use the bank offset for C09.
pub(crate) fn tiled_flags(image: usize) -> Result<u8> {
    ensure!(image != 0, "missing weathering image");
    Ok(read::<1>(image + SHIFT + sv_core::sym!("WeatheringDriverTiledBankFlags") as usize)?[0])
}

#[derive(Debug)]
pub(crate) struct TileSelection {
    pub bin: u32,
    pub slot: u8,
    pub pass: usize,
    pub vertex: crate::startup_effect_readiness::StageId,
    pub pixel: crate::startup_effect_readiness::StageId,
}

/// Resolve the linked pass and mounted stages independently of draw state.
/// Keep the per-bin errors in engine order so a missing sibling stays visible.
pub(crate) fn select_tiles(image: usize, flags: u8) -> Result<Vec<Result<TileSelection>>> {
    use crate::startup_output::startup_full_effect_mount::startup_weathering_pipeline;
    let passes = crate::startup_weathering_tiled_draw::bank_passes(image);
    let recipes = startup_weathering_pipeline::recipes(image);
    let (passes, recipes) = match (passes, recipes) {
        (Ok(p), Ok(r)) => (p, r),
        (p, r) => anyhow::bail!("weathering bank={:?} mounted recipes={:?}", p.err(), r.err()),
    };
    Ok(weathering_pass::tiled_order(flags).map(|(bin, slot)| {
        let (vertex, pixel) = recipes.tiled_stages(slot)
            .with_context(|| format!("bin {bin} slot {slot}"))?;
        Ok(TileSelection { bin, slot, pass: passes[usize::from(slot)], vertex, pixel })
    }).collect())
}

/// Native MainView consumes the reset recorded by job 82 in this same frame.
pub(crate) fn record_generator(image: usize) -> Result<()> {
    dispatch_generator(image, true)
}

fn dispatch_generator(image: usize, require_reset: bool) -> Result<()> {
    ensure!(image != 0, "missing weathering generator image");
    let (contract, grid) = TileContract::read(image)?;
    let flags = flags_srv(image, contract.tiles)?;
    let args = alias(image, (*ARGS_ALIAS_CELL), "C09 args alias")?;
    let list = alias(image, (*LIST_ALIAS_CELL), "tile list alias")?;
    chokes::with_recording(image, &mut |rec| {
        if require_reset {
            let key = rec.key.context("C09 generator has no recording identity")?;
            let current = ResetWitness::capture(key, &flags, &args, &list, contract)?;
            let reset = RESETS.lock().ok().context("C09 reset registry poisoned")?.get(&image).copied();
            current.require(reset)?;
        }
        let recorded = unsafe { weathering_pass::record_generator_dispatch(rec, image, &grid, &flags, &args, &list)? };
        indirect_args::publish_generator(recorded)
    })
    .context("weathering generator dispatch")?;
    Ok(())
}

/// `0315DEDE` natively: the reset of the C09 args buffer, the tile-flag image and the tile list.
/// `Ok(DONE)` = recorded; the thunk reproduces `R14D`/`[RSP+0x60]` and resumes at the join.
///
/// # Safety
/// `image` is the live attached title image and `ctx` the renderer context of the stock block
/// (`R12` at `0315DCFC`), on the thread that owns the active recording.
pub(crate) unsafe fn reset_cut(image: usize, ctx: usize) -> Result<u32> {
    ensure!(image != 0 && ctx != 0, "missing reset image or context");
    record_reset(image)?;
    // 0315DEC4: byte [ctx+0x12124] = 1 right before the stock call.
    unsafe { (ctx as *mut u8).add(CTX_WORK).write(1) };
    Ok(DONE)
}

/// Shared by the stock cut and native job 82 before depth processing.
/// The caller opens the frame primary before entering this operation.
pub(crate) fn record_reset(image: usize) -> Result<()> {
    ensure!(image != 0, "missing weathering reset image");
    let (contract, grid) = TileContract::read(image)?;
    let record = guest_u64(image + SHIFT + (*FLAGS_UAV_CELL))?;
    ensure!(record != 0, "tile flags UAV view cell {FLAGS_UAV_CELL:#010x} is null");
    let flags = chokes::resolve_binding(image, record)?
        .with_context(|| format!("tile flags UAV view record {record:#x} has no native owner"))?;
    let args = alias(image, (*ARGS_ALIAS_CELL), "C09 args alias")?;
    let list = alias(image, (*LIST_ALIAS_CELL), "tile list alias")?;
    let prepared = crate::startup_output::startup_full_effect_mount::startup_weathering_pipeline::reset_args(image)?;
    let groups = [grid.groups[0], grid.groups[1], indirect_args::BINS];
    chokes::with_recording(image, &mut |rec| {
        let inputs = weathering_pass::ResetInputs {
            flags_uav: &flags,
            args_uav: &args,
            list_uav: &list,
            pixels: contract.pixels,
            tiles: contract.tiles,
            groups,
            vertex_count: crate::startup_output::startup_full_effect_mount::startup_weathering_pipeline::RESET_VERTEX_COUNT,
        };
        unsafe { weathering_pass::record_reset(rec, image, &prepared, inputs)? };
        let mut resets = RESETS.lock().ok().context("C09 reset registry poisoned")?;
        if let Some(key) = rec.key {
            resets.insert(image, ResetWitness::capture(key, &flags, &args, &list, contract)?);
        } else {
            // Fixtures without a frame owner cannot establish a native receipt.
            resets.remove(&image);
        }
        Ok(())
    })
    .context("weathering reset")
}

/// Reset cut thunk ABI `(image, site, ctx)`: 0 = stock (foreign effect), 1 = native, resume at the
/// join `0315DEDE` after the thunk reproduced the live values, 2 = focused stop.
///
/// # Safety
/// `site` is the guest address of the cut instruction; `ctx` is guest `R12`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_weathering_reset(image: usize, site: usize, ctx: usize) -> u32 {
    let Ok(cell) = guest_u64(image + SHIFT + super::EFFECT_CELL) else {
        return STOCK;
    };
    if cell == 0 || super::skylinevice_row180_passtables_is_effect(image, cell) != 1 {
        return STOCK;
    }
    bridge("reset dispatch", || {
        ensure!(
            site.wrapping_sub(image + SHIFT) == (*RESET_SITE),
            "reset cut at {:#x} is not ELF {RESET_SITE:#x}",
            site.wrapping_sub(image + SHIFT)
        );
        unsafe { reset_cut(image, ctx) }
    })
}

/// Cut thunk ABI `(image, site, ctx)`: 0 = stock (foreign effect), 1 = native, resume at the join
/// `0633CA6F`, 2 = focused stop. Never replays stock for the owned effect: the stock block would
/// walk console stage objects the owned CPU effect does not have.
///
/// # Safety
/// `site` is the guest address of the cut instruction; `ctx` is guest `R14`.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_weathering_generator(image: usize, site: usize, ctx: usize) -> u32 {
    let Ok(cell) = guest_u64(image + SHIFT + super::EFFECT_CELL) else {
        return STOCK;
    };
    if cell == 0 || super::skylinevice_row180_passtables_is_effect(image, cell) != 1 {
        return STOCK;
    }
    bridge("generator dispatch", || {
        ensure!(
            site.wrapping_sub(image + SHIFT) == (*GENERATOR_SITE),
            "generator cut at {:#x} is not ELF {GENERATOR_SITE:#x}",
            site.wrapping_sub(image + SHIFT)
        );
        unsafe { generator_cut(image, ctx) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generator_requires_the_same_recording_and_reset_resources() {
        use ash::vk::Handle;
        let args = AliasIdentity { generation: 3, buffer: vk::Buffer::from_raw(1), offset: 64, range: 1024, stride: 16 };
        let reset = ResetWitness {
            key: sv_frame::FrameGeneration::synthetic(1, 7),
            flags: vk::Image::from_raw(2),
            args,
            list: AliasIdentity { buffer: vk::Buffer::from_raw(3), ..args },
            contract: TileContract { tiles: [60, 34], pixels: [1920, 1080] },
        };
        assert!(reset.require(Some(reset)).is_ok());
        assert!(reset.require(None).is_err());
        for current in [
            ResetWitness { key: sv_frame::FrameGeneration::synthetic(2, 7), ..reset },
            ResetWitness { key: sv_frame::FrameGeneration::synthetic(1, 8), ..reset },
            ResetWitness { flags: vk::Image::from_raw(4), ..reset },
            ResetWitness { args: AliasIdentity { generation: 4, ..args }, ..reset },
            ResetWitness { args: AliasIdentity { offset: 128, ..args }, ..reset },
            ResetWitness { list: AliasIdentity { range: 512, ..reset.list }, ..reset },
            ResetWitness { list: AliasIdentity { stride: 4, ..reset.list }, ..reset },
            ResetWitness { list: args, ..reset },
            ResetWitness { contract: TileContract { pixels: [1920, 1079], ..reset.contract }, ..reset },
        ] {
            assert!(current.require(Some(reset)).is_err());
        }
    }

    #[test]
    fn factory_registers_give_the_pixel_extent() {
        assert_eq!(pixels_from_factory(1920 + 31, 1080).unwrap(), [1920, 1080]);
        assert!(pixels_from_factory(30, 1080).is_err(), "w + 31 cannot be below 31");
        assert!(pixels_from_factory(31, 1080).is_err(), "zero width");
        assert!(pixels_from_factory(1920 + 31, 0).is_err(), "zero height");
        assert!(pixels_from_factory(65529 + 31, 8).is_err(), "past the 16-bit pixel coordinate");
    }

    #[test]
    fn contract_requires_the_exact_tile_grid() {
        let (contract, grid) = TileContract::derive([60, 34], Some([1920, 1080])).unwrap();
        assert_eq!(contract.pixels, [1920, 1080]);
        // CS 5-3147 dispatch of 0633CA6A: (tiles + 7) >> 3.
        assert_eq!(grid.groups, [8, 5, 1]);
        assert_eq!(grid.list_bytes, 60 * 34 * 64 * 4);
        assert_eq!(&grid.push[..4], &1920u32.to_le_bytes());
        assert_eq!(&grid.push[4..], &1080u32.to_le_bytes());
        assert!(TileContract::derive([61, 34], Some([1920, 1080])).is_err(), "tile count disagrees with the extent");
        assert!(TileContract::derive([60, 34], None).is_err(), "extent never captured");
        assert!(TileContract::derive([0, 0], Some([1920, 1080])).is_err(), "resources not created");
    }

    #[test]
    fn extent_registry_is_per_image_and_retires() {
        let image = 0x5100_0000_usize;
        assert_eq!(extent(image).unwrap(), None);
        capture_extent(image, 2560 + 31, 1440).unwrap();
        assert_eq!(extent(image).unwrap(), Some([2560, 1440]));
        assert!(retire_extents());
        assert_eq!(extent(image).unwrap(), None);
    }

    #[test]
    fn stop_and_stock_codes_stay_distinct() {
        assert!(STOCK != DONE && DONE != super::super::STOP && STOCK != super::super::STOP);
    }
}
