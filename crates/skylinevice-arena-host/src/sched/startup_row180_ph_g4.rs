//! Row 180 post-hair group G4 (ledger items C12, C17).
//!
//! Evidence is static (original ELF, IDA queries, Capstone). ELF VAs throughout;
//! PE RVA = ELF + 0x10000.
//!
//! Cut rework phase 2 (p2/phg45): the keyed-root arms (C11/C13, C16 keyed and mip-bank
//! textures, C17 ColorPicker pair, C18: 42 calls of `0386A690` / `01BC6540` / `0386A650`)
//! and the C16 typed raw buffers (`02996430`: four `025D58D0` roots, four `0135DB40` and
//! three `014CCAA0` aliases) run stock. The shared owners serve them by their arguments
//! and key the native half by the engine record (`startup_prim_keyedtarget`,
//! `startup_prim_texfamily`, `startup_prim_grid_roots`, `startup_prim_rawview`,
//! `startup_grid_sampled`); the private keyed registry, the C16 mip-bank and ColorPicker
//! retire hooks and the C16 owner flag are gone. What stays here:
//!
//! * **Nested bank, third owner (C12).** `03869A40 -> 038693D0 -> 0386948F` tail-jumps into
//!   `0386E900` with the heap `0xA0` shell published at `0BF1FBA0` in `RBX`. The shared
//!   nested installer (`attach_ps5_row180_nested_subsurface`, another family) admits it and
//!   calls the exports of part 1; its reader fences (`_NESTED_FENCES`) stay with it because
//!   that arm stores Rust tokens in the shell.
//! * **C17 ColorPicker colour table (`02F320F0`).** The typed root (`02F32192`) and its raw
//!   alias (`02F321C1`) stay native with null guest cells, and so do the seven C17 fences:
//!   `startup_color_picker` (another family) refuses unless `0BED1A20`/`0BED1A28` are null
//!   and owned here. Phase-2 debt of that consumer.
//! * [`color_picker_target`]: the ColorPicker pair resolved through the shared transient
//!   registry by the wrapper's backing (the keyed owner keeps the pair stock through its
//!   `color_picker_replay`, so this answers `None` until a raster recorder arms it).


use crate::startup_targets::StartupClear;
use crate::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{LazyLock, Arc, Mutex};

const PE: usize = 0x10000;

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn nullable<T>(site: usize, what: &str, result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(err)
            if matches!(
                err.downcast_ref::<vk::Result>().copied(),
                Some(
                    vk::Result::ERROR_OUT_OF_HOST_MEMORY
                        | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                        | vk::Result::ERROR_TOO_MANY_OBJECTS
                )
            ) =>
        {
            eprintln!("SkylineVice row 180 G4 {what} allocation {site:#x}: {err:#}");
            Ok(None)
        }
        Err(err) => Err(err),
    }
}

fn token<T: ?Sized>(value: &T) -> usize {
    std::ptr::from_ref(value).cast::<u8>().addr()
}

// ---------------------------------------------------------------------------
// Part 1 — C12: nested 0386E900 bank for the shell published at 0BF1FBA0
// ---------------------------------------------------------------------------

/// Nonzero once any token keyed by the `0BF1FBA0` shell may be published.
/// Fences the title readers of that cell (`064E1A7B`, `06505DAA`, `065085EB`,
/// `0650864D`, `06508FC1`, `06508FD2`, `06508FEA`). Stored before any token leaves Rust.
#[unsafe(no_mangle)]
pub static skylinevice_ph_g4_nested_bank_active: AtomicU8 = AtomicU8::new(0);

struct NestedRoot {
    buffer: OwnedBuffer,
    size: u64,
    texel: bool,
}

struct NestedAlias {
    device: Device,
    view: Option<vk::BufferView>,
}

impl Drop for NestedAlias {
    fn drop(&mut self) {
        if let Some(view) = self.view {
            unsafe { self.device.destroy_buffer_view(view, None) };
        }
    }
}

// Aliases drop before roots if this bank is ever retired; today it is
// boot-lifetime and the stock destructor is fenced.
struct Nested {
    owner: usize,
    image_alias: Option<Box<OwnedImageView>>,
    images: BTreeMap<u8, Box<OwnedAttachment>>,
    buffer_aliases: BTreeMap<u8, Box<NestedAlias>>,
    buffers: BTreeMap<u8, Box<NestedRoot>>,
    geometry: Option<([Box<OwnedBuffer>; 3], usize)>,
}

static NESTED: Mutex<Nested> = Mutex::new(Nested {
    owner: 0,
    image_alias: None,
    images: BTreeMap::new(),
    buffer_aliases: BTreeMap::new(),
    buffers: BTreeMap::new(),
    geometry: None,
});

impl Nested {
    fn admit(&mut self, owner: usize, previous: usize) -> Result<()> {
        ensure!(
            owner != 0 && owner % 16 == 0 && (self.owner == 0 || self.owner == owner),
            "wrong 0BF1FBA0 shell owner"
        );
        ensure!(
            previous == 0,
            "0BF1FBA0 shell replacement requires retirement"
        );
        self.owner = owner;
        skylinevice_ph_g4_nested_bank_active.store(1, Ordering::Release);
        Ok(())
    }
}

fn bridge(run: impl FnOnce() -> Result<usize> + std::panic::UnwindSafe) -> usize {
    match std::panic::catch_unwind(run) {
        Ok(Ok(value)) => value,
        Ok(Err(err)) => {
            eprintln!("SkylineVice row 180 G4 refused: {err:#}");
            usize::MAX
        }
        Err(_) => usize::MAX,
    }
}

fn nested_image_recipe(
    site: usize,
    desc: [u8; 14],
    usage: u32,
) -> Result<(u8, vk::Extent2D, vk::Format, u32)> {
    let (slot, engine_format, format, levels) = match site {
        candidate if candidate == sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor26") => (0, 0x39, vk::Format::R16_UINT, 1),
        candidate if candidate == sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor29") => (0x90, 0x0a, vk::Format::R16G16B16A16_SFLOAT, 4),
        _ => bail!("unknown G4 nested image site {site:#x}"),
    };
    ensure!(
        desc[4..14] == [1, 0, 1, engine_format, 0xff, 0, levels, 0, 0, 0] && usage == 0x88,
        "G4 nested image recipe changed"
    );
    Ok((
        slot,
        vk::Extent2D {
            width: u32::from(u16::from_le_bytes([desc[0], desc[1]])),
            height: u32::from(u16::from_le_bytes([desc[2], desc[3]])),
        },
        format,
        u32::from(levels),
    ))
}

/// # Safety
/// Installed only for the checked chain `03869A45`, `064D69D5` with `RBX ==
/// [0BF1FBA0]`. `desc` is the live 14-byte descriptor; R16 also passes 16
/// readable clear bytes.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_ph_g4_nested_image(
    site: usize,
    owner: usize,
    desc: *const [u8; 14],
    usage: u32,
    clear: *const [u32; 4],
    previous: usize,
) -> usize {
    bridge(|| {
        ensure!(!desc.is_null(), "missing G4 nested image recipe");
        let (slot, extent, format, levels) =
            nested_image_recipe(site, unsafe { desc.read_unaligned() }, usage)?;
        ensure!(
            if levels == 1 {
                !clear.is_null() && unsafe { clear.read_unaligned() } == [0; 4]
            } else {
                clear.is_null()
            },
            "G4 nested clear recipe changed"
        );
        let mut bank = NESTED
            .lock()
            .map_err(|_| anyhow::anyhow!("G4 nested poisoned"))?;
        bank.admit(owner, previous)?;
        ensure!(
            !bank.images.contains_key(&slot),
            "G4 nested image already published"
        );
        if extent.width == 0 || extent.height == 0 {
            return Ok(0);
        }
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE;
        let spec = AttachmentSpec {
            extent,
            format,
            usage,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(levels)
                .layer_count(1),
            clear: if levels == 1 {
                StartupClear::UintColor([0; 4])
            } else {
                StartupClear::Color([0.0; 4])
            },
        };
        let result = with_startup_device(|instance, physical, device| {
            let properties = unsafe {
                instance.get_physical_device_image_format_properties(
                    physical,
                    format,
                    vk::ImageType::TYPE_2D,
                    vk::ImageTiling::OPTIMAL,
                    usage,
                    vk::ImageCreateFlags::empty(),
                )
            }
            .context("query G4 nested image format")?;
            ensure!(
                levels <= properties.max_mip_levels
                    && levels <= extent.width.max(extent.height).ilog2() + 1,
                "G4 nested mip count unavailable"
            );
            let view_usage = if levels == 1 {
                usage
            } else {
                vk::ImageUsageFlags::SAMPLED
            };
            unsafe {
                OwnedAttachment::allocate(
                    instance,
                    physical,
                    device,
                    spec,
                    view_usage,
                    &spec.image_info().mip_levels(levels),
                    properties,
                )
            }
        });
        let Some(image) = nullable(site, "image", result)? else {
            return Ok(0);
        };
        let image = Box::new(image);
        let value = token(&image.view);
        bank.images.insert(slot, image);
        Ok(value)
    })
}

/// Reached only on the non-null arm of the R16 factory (`0386E9BD`).
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_create_ph_g4_nested_image_view(
    owner: usize,
    source: usize,
    previous: usize,
) -> usize {
    bridge(|| {
        let mut bank = NESTED
            .lock()
            .map_err(|_| anyhow::anyhow!("G4 nested poisoned"))?;
        bank.admit(owner, previous)?;
        ensure!(
            bank.image_alias.is_none(),
            "G4 nested R16 alias already published"
        );
        let root = bank
            .images
            .get(&0)
            .context("missing G4 nested R16 backing")?;
        ensure!(source == token(&root.view), "wrong G4 nested R16 backing");
        let result = unsafe { OwnedImageView::create(root, vk::ImageUsageFlags::STORAGE) };
        let Some(alias) = nullable(sv_core::sym!("Row180NestedSubsurfaceAnchorsAnchor16"), "image alias", result.map_err(Into::into))? else {
            return Ok(0);
        };
        let alias = Box::new(alias);
        let value = token(&alias.view);
        bank.image_alias = Some(alias);
        Ok(value)
    })
}

/// (root site, alias site, root slot, alias slot, stride)
static PAIRS: LazyLock<[(usize, usize, u8, u8, u32); 8]> = LazyLock::new(|| [
    (sv_core::sym!("Row181MirrorBuffersAnchor48"), sv_core::sym!("Row181MirrorBufferViewsAnchor56"), 0x10, 0x18, 8),
    (sv_core::sym!("Row181MirrorBuffersAnchor49"), sv_core::sym!("Row181MirrorBufferViewsAnchor57"), 0x20, 0x28, 4),
    (sv_core::sym!("Row181MirrorBuffersAnchor50"), sv_core::sym!("Row181MirrorBufferViewsAnchor58"), 0x30, 0x38, 8),
    (sv_core::sym!("Row181MirrorBuffersAnchor51"), sv_core::sym!("Row181MirrorBufferViewsAnchor59"), 0x40, 0x48, 4),
    (sv_core::sym!("Row181MirrorBuffersAnchor52"), sv_core::sym!("Row181MirrorBufferViewsAnchor60"), 0x50, 0x70, 4),
    (sv_core::sym!("Row181MirrorBuffersAnchor53"), sv_core::sym!("Row181MirrorBufferViewsAnchor61"), 0x58, 0x78, 4),
    (sv_core::sym!("Row181MirrorBuffersAnchor54"), sv_core::sym!("Row181MirrorBufferViewsAnchor62"), 0x60, 0x80, 4),
    (sv_core::sym!("Row181MirrorBuffersAnchor55"), sv_core::sym!("Row181MirrorBufferViewsAnchor63"), 0x68, 0x88, 4),
]);

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_create_ph_g4_nested_buffer(
    site: usize,
    owner: usize,
    count: u32,
    stride: u32,
    previous: usize,
) -> usize {
    bridge(|| {
        let &(_, _, root, _, expected) = PAIRS
            .iter()
            .find(|pair| pair.0 == site)
            .context("unknown G4 nested buffer site")?;
        ensure!(
            stride == expected && (!matches!(root, 0x20 | 0x40) || count == 1),
            "G4 nested buffer recipe changed"
        );
        let mut bank = NESTED
            .lock()
            .map_err(|_| anyhow::anyhow!("G4 nested poisoned"))?;
        bank.admit(owner, previous)?;
        ensure!(
            !bank.buffers.contains_key(&root),
            "G4 nested buffer already published"
        );
        let size = u64::from(count) * u64::from(stride);
        if size == 0 {
            return Ok(0);
        }
        let texel = stride == 4;
        let result = with_startup_device(|instance, physical, device| {
            let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
            let flags = if texel {
                ensure!(
                    count <= limits.max_texel_buffer_elements,
                    "G4 nested texel limit exceeded"
                );
                let format = unsafe {
                    instance.get_physical_device_format_properties(physical, vk::Format::R32_UINT)
                };
                ensure!(
                    format.buffer_features.contains(
                        vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
                            | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER
                    ),
                    "G4 nested R32_UINT texel views unavailable"
                );
                vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                    | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
            } else {
                ensure!(
                    size <= u64::from(limits.max_storage_buffer_range),
                    "G4 nested storage limit exceeded"
                );
                vk::BufferUsageFlags::STORAGE_BUFFER
            };
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    &memory,
                    size,
                    flags,
                    vk::MemoryPropertyFlags::DEVICE_LOCAL,
                )
            }?;
            Ok(NestedRoot {
                buffer,
                size,
                texel,
            })
        });
        let Some(buffer) = nullable(site, "buffer", result)? else {
            return Ok(0);
        };
        let buffer = Box::new(buffer);
        let value = token(buffer.as_ref());
        bank.buffers.insert(root, buffer);
        Ok(value)
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_create_ph_g4_nested_buffer_view(
    site: usize,
    owner: usize,
    source: usize,
    previous: usize,
) -> usize {
    bridge(|| {
        let &(.., root, alias_slot, _) = PAIRS
            .iter()
            .find(|pair| pair.1 == site)
            .context("unknown G4 nested buffer view site")?;
        let mut bank = NESTED
            .lock()
            .map_err(|_| anyhow::anyhow!("G4 nested poisoned"))?;
        bank.admit(owner, previous)?;
        ensure!(
            !bank.buffer_aliases.contains_key(&alias_slot),
            "G4 nested buffer alias already published"
        );
        let backing = bank
            .buffers
            .get(&root)
            .context("missing G4 nested buffer backing")?;
        ensure!(
            source == token(backing.as_ref()),
            "wrong G4 nested buffer backing"
        );
        let result = with_startup_device(|_, _, device| {
            // Structured aliases are offset-zero storage descriptor ranges; no VkBufferView.
            let view = if backing.texel {
                let info = vk::BufferViewCreateInfo::default()
                    .buffer(backing.buffer.handle())
                    .format(vk::Format::R32_UINT)
                    .offset(0)
                    .range(backing.size);
                Some(
                    unsafe { device.create_buffer_view(&info, None) }
                        .context("create G4 nested R32_UINT alias")?,
                )
            } else {
                None
            };
            Ok(NestedAlias {
                device: device.clone(),
                view,
            })
        });
        let Some(alias) = nullable(site, "buffer alias", result)? else {
            return Ok(0);
        };
        let alias = Box::new(alias);
        let value = token(alias.as_ref());
        bank.buffer_aliases.insert(alias_slot, alias);
        Ok(value)
    })
}

const GEOMETRY_FAILED: u32 = 0;
const GEOMETRY_READY: u32 = 1;
const GEOMETRY_TRAP: u32 = 2;
const GEOMETRY_BYTES: u64 = 8 * 16;

/// Cold `+0x98` child at `0386EE38` for the third owner. `0`/`1`: resume
/// `0386EE3D` with that AL; `2`: trap. Same recipe as the row 180 bank
/// (`05C7E740 → 08541E80`: three private 8 × 16 uniform roots, flags word 0).
///
/// # Safety
/// Call only after the stock site checked the ancestry, `RBX == [0BF1FBA0]`,
/// `[RBX+98] == child` and 64 zero bytes at `child`. Arguments 1–6 are the
/// unchanged stock registers; argument 7 is stock RBX.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_ph_g4_nested_geometry(
    shell: *mut u8,
    selector: u32,
    count: u32,
    stride: u32,
    mode: u32,
    flags: u32,
    owner: *const u8,
) -> u32 {
    let result = std::panic::catch_unwind(|| -> Result<u32> {
        ensure!(
            [selector, count, stride, mode, flags] == [0, 8, 16, 1, 4],
            "unexpected G4 cold bank args"
        );
        ensure!(
            !owner.is_null() && !shell.is_null() && shell.addr() % 16 == 0,
            "bad G4 cold bank address"
        );
        let mut bank = NESTED
            .lock()
            .map_err(|_| anyhow::anyhow!("G4 nested poisoned"))?;
        // The alias bank must already be keyed by this exact owner (0386E98C runs first).
        ensure!(
            bank.owner == owner.addr(),
            "G4 cold child owner is not the keyed nested owner"
        );
        ensure!(
            bank.geometry.is_none(),
            "G4 cold bank reload requires native retirement"
        );
        // SAFETY: the checked detour supplies the live owner and an exclusive 0x40-byte child.
        unsafe {
            ensure!(
                owner.add(0x98).cast::<*mut u8>().read_unaligned() == shell,
                "G4 cold shell not published by this owner"
            );
            ensure!(
                shell.cast::<[u8; 0x40]>().read() == [0; 0x40],
                "G4 cold shell is not zeroed"
            );
            shell.add(0x18).cast::<u32>().write_unaligned(selector);
        }
        let roots = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut roots = Vec::with_capacity(3);
            for _ in 0..3 {
                // Title fills these later; contents stay undefined here.
                roots.push(Box::new(unsafe {
                    OwnedBuffer::allocate(
                        device,
                        &memory,
                        GEOMETRY_BYTES,
                        vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                        vk::MemoryPropertyFlags::HOST_VISIBLE,
                    )
                }?));
            }
            let [a, b, c]: [Box<OwnedBuffer>; 3] = roots
                .try_into()
                .map_err(|_| anyhow::anyhow!("three roots"))?;
            Ok([a, b, c])
        });
        let Some(roots) = nullable(shell.addr(), "cold geometry", roots)? else {
            return Ok(GEOMETRY_FAILED);
        };
        let tokens = [
            token(roots[0].as_ref()),
            token(roots[1].as_ref()),
            token(roots[2].as_ref()),
        ];
        bank.geometry = Some((roots, shell.addr()));
        skylinevice_ph_g4_nested_bank_active.store(1, Ordering::Release);
        unsafe { shell.cast::<[usize; 3]>().write_unaligned(tokens) };
        Ok(GEOMETRY_READY)
    });
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice row 180 G4 cold bank rejected: {error:#}");
            GEOMETRY_TRAP
        }
        Err(_) => GEOMETRY_TRAP,
    }
}


// ---------------------------------------------------------------------------
// Frame ABI shared by the inline sites below
// ---------------------------------------------------------------------------

/// Offsets into the register block saved by the shared `_SAVE` prologue
/// (`R11` points at it). Guest `[rsp]` is at `+0xD0`.
mod frame {
    pub const R9: usize = 0x10;
    pub const R8: usize = 0x18;
    pub const RDI: usize = 0x20;
    pub const RSI: usize = 0x28;
    pub const RDX: usize = 0x30;
    pub const RCX: usize = 0x38;
    pub const RAX: usize = 0x40;
    pub const STACK: usize = 0xd0;
}

unsafe fn get<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { (base as *const u8).add(offset).cast::<T>().read_unaligned() }
}

/// `0`: handled (RAX in the frame is the result); `1`: replay stock; `2`: trap.
const DONE: u32 = 0;
const STOCK: u32 = 1;
const REJECT: u32 = 2;

/// Saved-return chain of the title frame the inline site belongs to.
/// `first` is the accepted `[rbp+8]` word, `second` the `[[rbp]+8]` word.
#[derive(Clone, Copy)]
struct Chain {
    first: u32,
    second: u32,
}

static C17_BUFFER: LazyLock<Chain> = LazyLock::new(|| Chain {
    first: sv_core::sym!("Row180PhG4Site02F32078") as u32,
    second: sv_core::sym!("Row180PhG4CallerAnchorsAnchor84") as u32,
});

unsafe fn chain_ok(image: usize, rbp: usize, chain: Chain) -> bool {
    if rbp == 0 || rbp % 8 != 0 {
        return false;
    }
    let first: usize = unsafe { get(rbp, 8) };
    if first != image + PE + chain.first as usize {
        return false;
    }
    let parent: usize = unsafe { get(rbp, 0) };
    parent % 8 == 0
        && parent != 0
        && unsafe { get::<usize>(parent, 8) } == image + PE + chain.second as usize
}

// ---------------------------------------------------------------------------
// Part 2 - ColorPicker pair through the shared transient registry
// ---------------------------------------------------------------------------

fn color_picker_depth_site() -> u32 {
    sv_core::sym!("DeclareColorPickerDepthTarget") as u32
}
/// (producer call site, publication cell) of the G4 ColorPicker colour and depth targets.
static COLOR_PICKER_TARGETS: LazyLock<[(u32, usize); 2]> = LazyLock::new(|| [
    (sv_core::sym!("call_ColorPickerTargetKeyedRoot") as u32, sv_core::sym!("Row180PhG4ColorPickerTargetPublication0BED19F0")),
    (color_picker_depth_site(), sv_core::sym!("Row180PhG4ColorPickerDepthPublication0BED19F8")),
]);

/// The G4 ColorPicker attachment or the distinct SAMPLED view of that same image, resolved
/// from the wrapper in its publication cell through the shared transient registry (keyed
/// by the wrapper's backing). `None` while the shared keyed owner keeps the pair stock.
/// Stock reduction reads the wrapper's backing+0x28 at 013183F4/01318469, not the
/// attachment's body at wrapper+0x20.
pub(crate) unsafe fn color_picker_target(
    image: usize, wrapper: usize, pass: u16, sampled: bool,
) -> Result<Option<crate::startup_reader_chokes::NativeBinding>> {
    use crate::startup_output::startup_transient_transition::{TEXTURES, acquire_transient_texture};
    use crate::startup_reader_chokes::{ImageRole, NativeBinding};
    if image == 0 || wrapper == 0 { return Ok(None); }
    let Some(&(site, _)) = COLOR_PICKER_TARGETS.iter()
        .find(|&&(_, cell)| unsafe { get::<usize>(image + PE, cell) } == wrapper)
    else { return Ok(None); };
    let backing: usize = unsafe { get(wrapper, 8) };
    let published = TEXTURES.lock().ok().context("transient owner lock poisoned")?
        .contains_key(&(image, backing));
    if !published {
        return Ok(None);
    }
    let texture = unsafe { acquire_transient_texture(image as *const u8, backing, pass) }?;
    let engine_format = if site == color_picker_depth_site() { 0x37 } else { 0x1d };
    ensure!(
        (texture.first_pass, texture.last_pass) == (0xc, 0xd)
            && unsafe { get::<[u16; 3]>(backing, 0x38) } == [560, 16, 1]
            && unsafe { get::<[u8; 2]>(backing, 0x3e) } == [1, engine_format]
            && unsafe { get::<u8>(backing, 0x42) } == 1,
        "ColorPicker target shape or lifetime changed"
    );
    let view = if sampled { texture.views.sampled } else { texture.views.attachment }
        .context("ColorPicker requested view is not published")?;
    let (role, format, aspect, attachment) = if site == color_picker_depth_site() {
        (ImageRole::Depth, vk::Format::D16_UNORM, vk::ImageAspectFlags::DEPTH,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
    } else {
        (ImageRole::Color, vk::Format::R8G8B8A8_SRGB, vk::ImageAspectFlags::COLOR,
            vk::ImageUsageFlags::COLOR_ATTACHMENT)
    };
    Ok(Some(NativeBinding::Image {
        owner: "ColorPicker G4", role, image: texture.image, view, format, dimensions: (1, 1),
        extent: vk::Extent3D { width: 560, height: 16, depth: 1 },
        usage: attachment | vk::ImageUsageFlags::SAMPLED,
        range: vk::ImageSubresourceRange::default().aspect_mask(aspect).level_count(1).layer_count(1),
        // Attachment clear is a separate stock operation at 01317DFF; do not
        // invent it as a lazy creation clear on the sampling path.
        clear: None,
        lease: texture.lease,
    }))
}

// ---------------------------------------------------------------------------
// Part 3 - C17 typed raw buffer (02F320F0)
// ---------------------------------------------------------------------------

struct GridSite {
    site: u32,
    stride: u32,
    usage: u32,
    /// `[rsp]` (type) and `[rsp+8]` (secondary) stock arguments.
    kind: u64,
    secondary: u64,
    chain: Chain,
}

static GRIDS: LazyLock<[GridSite; 1]> = LazyLock::new(|| [
    GridSite {
        site: sv_core::sym!("Row180PhG4RootSitesSite69") as u32,
        stride: 4,
        usage: 0x88,
        kind: 0x2d,
        secondary: 0,
        chain: *C17_BUFFER,
    },
]);

/// Alias constructor (`0135DB40`) -> the root site it views.
struct RawSite {
    site: u32,
    root: u32,
}

static RAWS: LazyLock<[RawSite; 1]> = LazyLock::new(|| [
    RawSite {
        site: sv_core::sym!("Row180PhG4AliasSitesSite77") as u32,
        root: sv_core::sym!("Row180PhG4RootSitesSite69") as u32,
    },
]);

pub(crate) struct BufferRoot {
    buffer: OwnedBuffer,
    pub(crate) size: u64,
}

impl BufferRoot {
    pub(crate) fn handle(&self) -> vk::Buffer {
        self.buffer.handle()
    }
}

fn c17_root() -> u32 {
    sv_core::sym!("Row180PhG4RootSitesSite69") as u32
}
const C17_DWORDS: u32 = 0x2304;

// (image, owner key, root site) -> root (owner key 0: C17 is a static owner).
#[derive(Default)]
struct Buffers {
    roots: BTreeMap<(usize, usize, u32), Arc<BufferRoot>>,
    c17_live: BTreeMap<usize, usize>, // image → graphics alias token
    // Keep retired identities reserved so a stale guest slot can never acquire
    // a later generation. These markers own no Vulkan resources.
    c17_tokens: BTreeMap<usize, (usize, Box<u64>)>,
}

static BUFFERS: Mutex<Buffers> = Mutex::new(Buffers {
    roots: BTreeMap::new(),
    c17_live: BTreeMap::new(),
    c17_tokens: BTreeMap::new(),
});

impl Buffers {
    fn publish_c17_alias(&mut self, image: usize) {
        self.c17_live.entry(image).or_insert_with(|| {
            let marker = Box::new(0u64);
            let token = (&*marker as *const u64).addr();
            self.c17_tokens.insert(token, (image, marker));
            token
        });
    }

    fn retire_c17(&mut self, image: usize) -> Option<Arc<BufferRoot>> {
        self.c17_live.remove(&image);
        self.roots.remove(&(image, 0, c17_root()))
    }
}

/// Acquire the live table generation for a ColorPicker dispatch. The recorder
/// must retain this lease until completion, independently of title teardown.
pub(crate) fn c17_table_root(image: usize) -> Result<Option<Arc<BufferRoot>>> {
    let buffers = BUFFERS.lock().ok().context("G4 buffer lock poisoned")?;
    if !buffers.c17_live.contains_key(&image) {
        return Ok(None);
    }
    Ok(buffers.roots.get(&(image, 0, c17_root())).cloned())
}

pub(crate) fn c17_graphics_binding(
    image: usize,
    token: usize,
) -> Result<Option<crate::startup_reader_chokes::NativeBinding>> {
    let buffers = BUFFERS.lock().ok().context("G4 buffer lock poisoned")?;
    let Some((owner, _)) = buffers.c17_tokens.get(&token) else {
        return Ok(None);
    };
    ensure!(*owner == image, "foreign ColorPicker table alias");
    ensure!(buffers.c17_live.get(&image) == Some(&token), "retired ColorPicker table alias");
    let root = buffers.roots.get(&(image, 0, c17_root())).context("missing ColorPicker root")?;
    Ok(Some(crate::startup_reader_chokes::NativeBinding::Buffer {
        owner: "ColorPicker colour table",
        buffer: root.handle(),
        offset: 0,
        range: root.size,
        element_stride: None,
        shader_offset: 0,
        format: None,
        lease: root.clone(),
    }))
}

// The close sites share the same alias-before-root retirement. Returning the
// Arc from the registry makes VkBuffer destruction occur outside the lock.
fn retire_c17(image: usize) -> Result<bool> {
    let root = BUFFERS.lock().ok().context("G4 buffer lock poisoned")?.retire_c17(image);
    Ok(root.is_some())
}

pub(crate) fn retire_c17_device() -> bool {
    let roots = {
        let Ok(mut buffers) = BUFFERS.lock() else { return false };
        let images: Vec<_> = buffers.roots.keys().filter(|key| key.2 == c17_root()).map(|key| key.0).collect();
        images.into_iter().filter_map(|image| buffers.retire_c17(image)).collect::<Vec<_>>()
    };
    !roots.is_empty()
}

/// G4 C17's shared fence dispatcher. All addresses are ELF VAs. The producer
/// and draw recorder own Vulkan visibility; no site polls a legacy receipt.
/// # Safety
/// `image` is the current mapped retail PE and the graphics bind runs on the
/// guest thread owning the two TLS contexts.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ph_g4_c17_fence(image: usize, site: u32) -> u32 {
    let result = std::panic::catch_unwind(|| -> Result<u32> {
        if [sv_core::sym!("Row180PhG4C17FencesAnchor104") as u32, sv_core::sym!("Row180PhG4C17FencesAnchor106") as u32, sv_core::sym!("Row180PhG4C17FencesAnchor108") as u32].contains(&site) {
            return Ok(if retire_c17(image)? { DONE } else { STOCK });
        }
        let token = {
            let buffers = BUFFERS.lock().ok().context("G4 buffer lock poisoned")?;
            if !buffers.roots.contains_key(&(image, 0, c17_root())) {
                return Ok(STOCK);
            }
            *buffers.c17_live.get(&image).context("C17 root published without its alias")?
        };
        match site {
            candidate if candidate == sv_core::sym!("Row180PhG4C17FencesAnchor96") as u32 || candidate == sv_core::sym!("Row180PhG4C17FencesAnchor98") as u32 => {} // stock enumeration / access metadata only
            candidate if candidate == sv_core::sym!("Row180PhG4C17FencesAnchor102") as u32 => {} // live alias: take the original non-null branch
            candidate if candidate == sv_core::sym!("Row180PhG4C17FencesAnchor100") as u32 => unsafe {
                let semantic = get::<u16>(image, PE + sv_core::sym!("Row180PhG4ColorPickerGraphicsSemantic0C036AD4"));
                if semantic != 0 {
                    let (tls, primary) = crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(image);
                    ensure!(tls != 0, "ColorPicker graphics bind without guest TLS");
                    let secondary = get::<usize>(tls - 0x3f0, 0);
                    publish_c17_graphics(image, site, tls, primary, secondary, semantic, token)?;
                }
            },
            _ => bail!("unknown C17 fence {site:#010x}"),
        }
        Ok(DONE)
    });
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("SkylineVice C17 fence {site:#010x}: {err:#}");
            REJECT
        }
        Err(_) => REJECT,
    }
}

/// 013394FE can publish the ColorPicker alias before a render job installs its block.
/// # Safety
/// Same guest thread, image and live contexts as [`skylinevice_ph_g4_c17_fence`].
unsafe fn publish_c17_graphics(
    image: usize,
    site: u32,
    tls: usize,
    primary: usize,
    secondary: usize,
    semantic: u16,
    token: usize,
) -> Result<()> {
    if primary != 0 || semantic == 0 {
        return unsafe { bind_c17_graphics(primary, secondary, semantic, token) };
    }
    let lane = sv_frame::renderer_context::thread_context_id();
    let block = unsafe { sv_frame::thread_render_state::block_for_publication(image, tls, lane)? };
    unsafe { bind_c17_graphics(block, secondary, semantic, token)? };
    sv_core::startup_guard_log::observe_once("C17 native graphics publication", u64::from(site), || {
        format!("C17 site {site:#010x} primary {primary:#x} semantic {semantic:#x} token {token:#x} block {block:#x}")
    });
    Ok(())
}

unsafe fn bind_c17_graphics(
    primary: usize,
    secondary: usize,
    semantic: u16,
    token: usize,
) -> Result<()> {
    unsafe {
        crate::startup_reader_draws::bind_graphics_storage(primary, semantic, token)?;
        if secondary != 0 && secondary != primary {
            crate::startup_reader_draws::bind_graphics_storage(secondary, semantic, token)?;
        }
    }
    Ok(())
}

fn allocate_buffer(count: u32, stride: u32) -> Result<Option<Arc<BufferRoot>>> {
    let size = u64::from(count) * u64::from(stride);
    ensure!(size != 0, "empty G4 buffer");
    let result = with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            size <= u64::from(limits.max_storage_buffer_range),
            "G4 storage limit exceeded"
        );
        let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        if stride == 4 && count <= limits.max_texel_buffer_elements {
            let format = unsafe {
                instance.get_physical_device_format_properties(physical, vk::Format::R32_UINT)
            };
            let wanted = vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER
                | vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER;
            if format.buffer_features.contains(wanted) {
                usage |= vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                    | vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;
            }
        }
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                size,
                usage,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )
        }?;
        Ok(BufferRoot { buffer, size })
    });
    Ok(nullable(0, "buffer", result)?.map(Arc::new))
}

/// C17 typed root constructor (`025D58D0` at `02F32192`). Native root -> guest RAX = 0
/// and status `DONE`; a different shape or a warm slot replays stock.
///
/// # Safety
/// `frame` is the register block saved by the checked thunk; `_owner_key` is the
/// guest `RBX` (unused: C17 is a static owner).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ph_g4_buffer_root(
    image: usize,
    site: u32,
    frame: usize,
    rbp: usize,
    _owner_key: usize,
) -> u32 {
    let result = std::panic::catch_unwind(|| unsafe {
        let Some(entry) = GRIDS.iter().find(|entry| entry.site == site) else {
            return REJECT;
        };
        if !chain_ok(image, rbp, entry.chain) {
            return STOCK;
        }
        let reg = |at: usize| get::<u64>(frame, at);
        let stack = |at: usize| get::<u64>(frame, frame::STACK + at);
        let count = reg(frame::RDI) as u32;
        // old root (3rd stack argument) is the cold guest slot
        if reg(frame::RSI) as u32 != entry.stride
            || reg(frame::RDX) as u32 != 1
            || reg(frame::RCX) != 0
            || reg(frame::R8) as u32 != entry.usage
            || reg(frame::R9) as u32 != 0
            || stack(0) != entry.kind
            || stack(8) != entry.secondary
            || stack(16) != 0
            || count != C17_DWORDS
        {
            return STOCK;
        }
        let key = (image, 0, site);
        let already_published = match BUFFERS.lock() {
            Ok(buffers) => buffers.roots.contains_key(&key),
            Err(_) => return REJECT,
        };
        // Never nest the G4 registry with the renderer/device mutex.
        if !already_published {
            let root = match allocate_buffer(count, entry.stride) {
                Ok(Some(root)) => root,
                Ok(None) => return STOCK, // original failure/constructor path
                Err(error) => {
                    eprintln!("SkylineVice row 180 G4 buffer {site:#010x} left stock: {error:#}");
                    return STOCK;
                }
            };
            let Ok(mut buffers) = BUFFERS.lock() else { return REJECT };
            buffers.roots.entry(key).or_insert(root);
        }
        (frame as *mut u8)
            .add(frame::RAX)
            .cast::<u64>()
            .write_unaligned(0);
        DONE
    });
    result.unwrap_or(REJECT)
}

/// C17 raw full-range alias (`0135DB40` at `02F321C1`) over the native root: the
/// stock call would assert on the uninitialized legacy pool. The alias is a
/// storage-buffer range (`offset 0`, whole size), not a texel view.
///
/// # Safety
/// As [`skylinevice_ph_g4_buffer_root`].
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ph_g4_buffer_alias(
    image: usize,
    site: u32,
    frame: usize,
    rbp: usize,
    _owner_key: usize,
) -> u32 {
    let result = std::panic::catch_unwind(|| unsafe {
        let Some(entry) = RAWS.iter().find(|entry| entry.site == site) else {
            return REJECT;
        };
        let Some(root_site) = GRIDS.iter().find(|grid| grid.site == entry.root) else {
            return REJECT;
        };
        if !chain_ok(image, rbp, root_site.chain) {
            return STOCK;
        }
        let reg = |at: usize| get::<u64>(frame, at);
        let desc = reg(frame::RSI) as usize;
        // The guest root slot is null by contract; a non-null one is a stock root.
        if reg(frame::RDI) != 0 || reg(frame::RDX) != 0 || desc == 0 {
            return STOCK;
        }
        let shape: [u8; 12] = get(desc, 0);
        if shape != [0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0] {
            return STOCK;
        }
        let mut buffers = match BUFFERS.lock() {
            Ok(buffers) => buffers,
            Err(_) => return REJECT,
        };
        if !buffers.roots.contains_key(&(image, 0, entry.root)) {
            return STOCK;
        }
        buffers.publish_c17_alias(image);
        (frame as *mut u8)
            .add(frame::RAX)
            .cast::<u64>()
            .write_unaligned(0);
        DONE
    });
    result.unwrap_or(REJECT)
}

/// Size in bytes of the native root behind `site` (test/diagnostic hook).
#[allow(dead_code)]
pub(crate) fn buffer_root_size(image: usize, owner: usize, site: u32) -> Option<u64> {
    BUFFERS
        .lock()
        .ok()?
        .roots
        .get(&(image, owner, site))
        .map(|root| root.size)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE: usize = 0x5000_0000;

    fn frame_block(stack: [u64; 3]) -> Vec<u64> {
        let mut block = vec![0u64; 0x40];
        for (i, value) in stack.into_iter().enumerate() {
            block[frame::STACK / 8 + i] = value;
        }
        block
    }

    fn set(block: &mut [u64], at: usize, value: u64) {
        block[at / 8] = value;
    }

    /// Fake guest stack: frame words `[rbp] = parent, [rbp+8] = return`.
    struct Chainmem {
        words: Vec<usize>,
    }

    impl Chainmem {
        fn new(first: u32, second: u32) -> (Self, usize) {
            let mut words = vec![0usize; 8];
            let base = words.as_ptr().addr();
            // child frame at words[0..2], parent frame at words[2..4]
            words[0] = base + 16;
            words[1] = IMAGE + PE + first as usize;
            words[2] = 0;
            words[3] = IMAGE + PE + second as usize;
            (Self { words }, base)
        }
    }

    #[test]
    fn chain_is_exact_and_two_level() {
        let (mem, rbp) = Chainmem::new(sv_core::sym!("Row180PhG4Site02F32078") as u32, sv_core::sym!("Row180PhG4CallerAnchorsAnchor84") as u32);
        assert!(unsafe { chain_ok(IMAGE, rbp, *C17_BUFFER) });
        assert!(!unsafe { chain_ok(IMAGE + 0x1000, rbp, *C17_BUFFER) });
        let (mem2, rbp2) = Chainmem::new(sv_core::sym!("Row180PhG4Site02F32078") as u32, 0x0000_1234);
        assert!(!unsafe { chain_ok(IMAGE, rbp2, *C17_BUFFER) });
        drop((mem.words, mem2.words));
    }

    #[test]
    fn c17_site_tables_pair_the_alias_with_its_root() {
        assert!(RAWS.iter().all(|raw| GRIDS.iter().any(|grid| grid.site == raw.root)));
        assert_eq!(GRIDS[0].site, c17_root());
    }

    #[test]
    fn c17_root_replays_stock_for_any_other_shape() {
        let (_mem, rbp) = Chainmem::new(sv_core::sym!("Row180PhG4Site02F32078") as u32, sv_core::sym!("Row180PhG4CallerAnchorsAnchor84") as u32);
        let mut block = frame_block([0x2d, 0, 0]);
        set(&mut block, frame::RDI, u64::from(C17_DWORDS) + 1);
        set(&mut block, frame::RSI, 4);
        set(&mut block, frame::RDX, 1);
        set(&mut block, frame::R8, 0x88);
        let site = c17_root();
        assert_eq!(unsafe { skylinevice_ph_g4_buffer_root(IMAGE, site, block.as_mut_ptr().addr(), rbp, 0) }, STOCK);
        assert_eq!(unsafe { skylinevice_ph_g4_buffer_root(IMAGE, site, block.as_mut_ptr().addr(), rbp + 8, 0) }, STOCK);
        assert_eq!(unsafe { skylinevice_ph_g4_buffer_root(IMAGE, 0x1234, block.as_mut_ptr().addr(), rbp, 0) }, REJECT);
    }

    #[test]
    fn color_picker_targets_resolve_nothing_without_a_wrapper() {
        assert!(unsafe { color_picker_target(0, 0x1000, 0x0c, true) }.unwrap().is_none());
        assert!(unsafe { color_picker_target(IMAGE, 0, 0x0c, true) }.unwrap().is_none());
    }

    #[test]
    fn c17_null_primary_publishes_to_the_thread_block_and_live_secondary_without_installing_tls() -> Result<()> {
        let tls = Box::leak(Box::new([0usize; 128])).as_mut_ptr() as usize + 0x400;
        let mut secondary = vec![0u64; 0xD00];
        let other = secondary.as_mut_ptr().addr();
        let semantic = (0x11 << 2) | 2;
        let slot = 0x40 / 8 + 0x11;
        let lane = sv_frame::renderer_context::thread_context_id();
        unsafe {
            let block = sv_frame::thread_render_state::block_for_publication(IMAGE, tls, lane)?;
            publish_c17_graphics(IMAGE, 0x0133_94FE, tls, 0, other, 0, 0x5555)?;
            assert_eq!((get::<usize>(block, 8 * slot), secondary[slot]), (0, 0));
            publish_c17_graphics(IMAGE, 0x0133_94FE, tls, 0, other, semantic, 0x5555)?;
            assert_eq!((get::<usize>(block, 8 * slot), secondary[slot]), (0x5555, 0x5555));
            assert_eq!((get::<u64>(block, 0x20), secondary[4]), (4, 4));
            publish_c17_graphics(IMAGE, 0x0133_94FE, tls, 0, 0, semantic, 0x6666)?;
            assert_eq!((get::<usize>(block, 8 * slot), secondary[slot]), (0x6666, 0x5555));
            assert_eq!(get::<usize>(tls - 0x28, 0), 0);
            assert_eq!(sv_frame::thread_render_state::current(), None);
        }
        Ok(())
    }

    fn c17_vulkan_lifetime() -> Result<()> {
        use crate::startup_reader_chokes::{self as chokes, NativeBinding};
        crate::startup_sched_reader_hooks::register();
        let image = IMAGE + 0x1000;
        let fence = |site| unsafe { skylinevice_ph_g4_c17_fence(image, site) };
        let reads = [sv_core::sym!("Row180PhG4C17FencesAnchor96") as u32, sv_core::sym!("Row180PhG4C17FencesAnchor98") as u32, sv_core::sym!("Row180PhG4C17FencesAnchor102") as u32];
        let closes = [sv_core::sym!("Row180PhG4C17FencesAnchor104") as u32, sv_core::sym!("Row180PhG4C17FencesAnchor106") as u32, sv_core::sym!("Row180PhG4C17FencesAnchor108") as u32];
        for site in reads.into_iter().chain(closes).chain([sv_core::sym!("Row180PhG4C17FencesAnchor100") as u32]) {
            assert_eq!(fence(site), STOCK);
        }
        let tls = Box::leak(Box::new([0usize; 128])).as_mut_ptr() as usize + 0x400;
        let mut old_token = 0;
        for site in closes {
            let root = allocate_buffer(C17_DWORDS, 4)?.context("fixture allocation failed")?;
            let weak = Arc::downgrade(&root);
            let token = {
                let mut buffers = BUFFERS.lock().unwrap();
                buffers.roots.insert((image, 0, c17_root()), root.clone());
                buffers.publish_c17_alias(image);
                buffers.c17_live[&image]
            };
            assert_ne!(token, old_token);
            old_token = token;
            for site in reads { assert_eq!(fence(site), DONE); }
            let mut primary = vec![0u64; 0xD00];
            let mut secondary = primary.clone();
            let semantic = (0x11 << 2) | 2;
            let slot = 0x40 / 8 + 0x11;
            let pending = 0x6200 + 2 * 0x11;
            unsafe {
                (primary.as_mut_ptr().cast::<u8>().add(pending) as *mut u16).write(16);
                bind_c17_graphics(primary.as_mut_ptr().addr(), secondary.as_mut_ptr().addr(), 0, token)?;
                assert_eq!(primary[slot], 0);
                bind_c17_graphics(primary.as_mut_ptr().addr(), secondary.as_mut_ptr().addr(), semantic, token)?;
                assert_eq!((primary.as_ptr().cast::<u8>().add(pending) as *const u16).read(), 0);
            }
            assert_eq!((primary[slot], secondary[slot]), (token as u64, token as u64));
            assert_eq!((primary[4], secondary[4]), (4, 4));
            unsafe {
                publish_c17_graphics(image, 0x0133_94FE, tls, 0, 0, semantic, token)?;
                let lane = sv_frame::renderer_context::thread_context_id();
                let block = sv_frame::thread_render_state::block_for_publication(image, tls, lane)?;
                assert_eq!(get::<usize>(block, 8 * slot), token);
            }
            let binding = chokes::resolve_binding(image, token)?.context("unbound C17 storage descriptor")?;
            let NativeBinding::Buffer { buffer, offset, range, shader_offset, .. } = &binding else {
                bail!("C17 slot did not resolve as a storage range");
            };
            assert_eq!((*buffer, *offset, *range, *shader_offset), (root.handle(), 0, root.size, 0));
            assert!(chokes::resolve_binding(image + 1, token).is_err());
            let compute_lease = c17_table_root(image)?.unwrap();
            drop(root);
            assert_eq!(fence(site), DONE);
            assert_eq!(fence(site), STOCK);
            assert!(c17_table_root(image)?.is_none());
            assert!(chokes::resolve_binding(image, token).is_err());
            drop(binding);
            assert!(weak.upgrade().is_some());
            drop(compute_lease);
            assert!(weak.upgrade().is_none());
        }
        Ok(())
    }

    #[test]
    #[ignore = "needs a Vulkan device and the process-global renderer pool"]
    fn g4_vulkan() -> Result<()> {
        ensure!(crate::renderer_resources::skylinevice_initialize_renderer_pool(256));
        let mut owner_block = vec![0u8; 0xc0 + 16];
        let owner_ptr = ((owner_block.as_mut_ptr().addr() + 15) & !15) as *mut u8;
        let owner = owner_ptr.addr();
        let valid = |token: usize| token != 0 && token != usize::MAX;

        // --- nested third bank: images, alias, eight pairs, cold geometry -----------------
        let uint = [32, 0, 16, 0, 1, 0, 1, 0x39, 0xff, 0, 1, 0, 0, 0];
        let float = [128, 0, 64, 0, 1, 0, 1, 0x0a, 0xff, 0, 4, 0, 0, 0];
        let root = unsafe {
            skylinevice_create_ph_g4_nested_image(sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor26"), owner, &uint, 0x88, &[0; 4], 0)
        };
        assert!(valid(root));
        assert_eq!(
            skylinevice_create_ph_g4_nested_image_view(owner, root + 8, 0),
            usize::MAX
        );
        let alias = skylinevice_create_ph_g4_nested_image_view(owner, root, 0);
        assert!(valid(alias) && alias != root);
        let float_root = unsafe {
            skylinevice_create_ph_g4_nested_image(
                sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor29"),
                owner,
                &float,
                0x88,
                std::ptr::null(),
                0,
            )
        };
        assert!(valid(float_root));
        let mut tokens = std::collections::BTreeSet::from([root, alias, float_root]);
        for (root_site, alias_site, root_slot, _, stride) in *PAIRS {
            let count = if matches!(root_slot, 0x20 | 0x40) { 1 } else { 128 };
            let r = skylinevice_create_ph_g4_nested_buffer(root_site, owner, count, stride, 0);
            assert!(valid(r) && tokens.insert(r));
            let a = skylinevice_create_ph_g4_nested_buffer_view(alias_site, owner, r, 0);
            assert!(valid(a) && tokens.insert(a));
        }
        assert_eq!(tokens.len(), 19);
        let mut shell = vec![0u8; 0x40 + 16];
        let child = ((shell.as_mut_ptr().addr() + 15) & !15) as *mut u8;
        unsafe { owner_ptr.add(0x98).cast::<*mut u8>().write(child) };
        let prepare = |args: [u32; 5], owner: *const u8| unsafe {
            skylinevice_prepare_ph_g4_nested_geometry(
                child, args[0], args[1], args[2], args[3], args[4], owner,
            )
        };
        assert_eq!(prepare([0, 8, 16, 1, 5], owner_ptr), GEOMETRY_TRAP);
        assert_eq!(prepare([0, 8, 16, 1, 4], owner_ptr), GEOMETRY_READY);

        c17_vulkan_lifetime()?;

        // --- C17 typed raw buffer: root, alias, republish, foreign shapes ----------------
        let (_mem, rbp) = Chainmem::new(sv_core::sym!("Row180PhG4Site02F32078") as u32, sv_core::sym!("Row180PhG4CallerAnchorsAnchor84") as u32);
        let mut block = frame_block([0x2d, 0, 0]);
        set(&mut block, frame::RDI, u64::from(C17_DWORDS));
        set(&mut block, frame::RSI, 4);
        set(&mut block, frame::RDX, 1);
        set(&mut block, frame::R8, 0x88);
        let rooted = |block: &mut Vec<u64>| unsafe {
            skylinevice_ph_g4_buffer_root(IMAGE, c17_root(), block.as_mut_ptr().addr(), rbp, 0)
        };
        assert_eq!(rooted(&mut block), DONE);
        assert_eq!(block[frame::RAX / 8], 0);
        assert_eq!(buffer_root_size(IMAGE, 0, c17_root()), Some(u64::from(C17_DWORDS) * 4));
        let shape: [u8; 12] = [0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0];
        let mut alias_block = frame_block([0, 0, 0]);
        set(&mut alias_block, frame::RSI, shape.as_ptr().addr() as u64);
        let alias_site = sv_core::sym!("Row180PhG4AliasSitesSite77") as u32;
        assert_eq!(unsafe { skylinevice_ph_g4_buffer_alias(IMAGE, alias_site, alias_block.as_mut_ptr().addr(), rbp, 0) }, DONE);
        set(&mut alias_block, frame::RDI, 0x5555);
        assert_eq!(
            unsafe { skylinevice_ph_g4_buffer_alias(IMAGE, alias_site, alias_block.as_mut_ptr().addr(), rbp, 0) },
            STOCK,
            "a stock (non-null) root"
        );
        Ok(())
    }
}
