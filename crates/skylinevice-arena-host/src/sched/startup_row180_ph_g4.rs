//! Row 180 post-hair group G4 (ledger items C11–C13 and C16–C18).
//!
//! Evidence is static (original ELF, IDA queries, Capstone). Nothing here has
//! been witnessed in a title boot. ELF VAs throughout; PE RVA = ELF + 0x10000.
//!
//! * **Nested bank, third owner (C12).** `03869A40 → 038693D0 → 0386948F`
//!   tail-jumps into `0386E900` with the heap `0xA0` shell published at
//!   `0BF1FBA0` in `RBX`. The shared installer admits it by saved return
//!   words `03869A45`, `064D69D5` and `RBX == [0BF1FBA0]`; this module is the
//!   separate registry behind those cuts (row 180 and mirror banks untouched).
//! * **Keyed roots (C11, C13, C16 keyed textures, C17, C18).** The original
//!   `0386A690` / `01BC6540` / `0386A650` keeps its CPU planner bookkeeping and
//!   failure path; this module runs it and then publishes native storage for
//!   the stock backing through the transient registry. Aliases stay stock
//!   wrappers (they only reference the stock backing).
//! * **Typed raw buffers (C16 `02996430`, C17 `02F320F0`).** Root constructor
//!   and raw aliases are replaced, guest slots stay null, direct readers hit a
//!   focused UD2 once a root exists.
//!
//! The C16 key-zero pair replays into the shared texfamily backing/view owner.
//! Not covered here: `025D3360` typed buffers, `014C9990` structured pairs, C19.

use crate::startup_targets::StartupClear;
use crate::vk_targets::{AttachmentSpec, OwnedAttachment, OwnedImageView};
use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_output::startup_transient_transition::{
    G4MipViews, TransientViews, publish_transient_texture_with_g4_mips,
};
use crate::startup_output::startup_transient_transition::retire_transient_texture;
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
                        vk::BufferUsageFlags::UNIFORM_BUFFER,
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
// Frame ABI shared by every inline site below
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
/// `first` are the accepted `[rbp+8]` words, `second` the `[[rbp]+8]` word (0: unchecked).
#[derive(Clone, Copy)]
struct Chain {
    first: [u32; 2],
    second: u32,
}

static C11: LazyLock<Chain> = LazyLock::new(|| Chain {
    first: [sv_core::sym!("Row180NestedSubsurfaceThirdSite6") as u32, 0],
    second: 0,
});
static C16_DIRECT: LazyLock<Chain> = LazyLock::new(|| Chain {
    first: [sv_core::sym!("Row180PhG4C16DirectReturn02F2F967") as u32, 0],
    second: sv_core::sym!("Row180PhG4C16DirectParentReturn02F30E05") as u32,
});
static C16_NESTED: LazyLock<Chain> = LazyLock::new(|| Chain {
    first: [sv_core::sym!("Row180PhG4C16NestedReturn02F2F0B8") as u32, sv_core::sym!("Row180PhG4C16NestedReturn02F2F0D8") as u32],
    second: sv_core::sym!("Row180PhG4C16DirectReturn02F2F967") as u32,
});
static C17_KEYED: LazyLock<Chain> = LazyLock::new(|| Chain {
    first: [sv_core::sym!("Row180PhG4Site02F3206E") as u32, 0],
    second: sv_core::sym!("Row180PhG4CallerAnchorsAnchor84") as u32,
});
static C17_BUFFER: LazyLock<Chain> = LazyLock::new(|| Chain {
    first: [sv_core::sym!("Row180PhG4Site02F32078") as u32, 0],
    second: sv_core::sym!("Row180PhG4CallerAnchorsAnchor84") as u32,
});
static C18: LazyLock<Chain> = LazyLock::new(|| Chain {
    first: [sv_core::sym!("Row180P4CensusAnchorsSite5") as u32, 0],
    second: 0,
});
static C16_BUFFER: LazyLock<Chain> = LazyLock::new(|| Chain {
    first: [sv_core::sym!("Row180PhG4C16BufferReturn02F30341") as u32, 0],
    second: sv_core::sym!("Row180PhG4C16BufferParentReturn02F2F936") as u32,
});

unsafe fn chain_ok(image: usize, rbp: usize, chain: Chain) -> bool {
    if rbp == 0 || rbp % 8 != 0 {
        return false;
    }
    let first: usize = unsafe { get(rbp, 8) };
    if !chain
        .first
        .iter()
        .any(|&word| word != 0 && first == image + PE + word as usize)
    {
        return false;
    }
    if chain.second == 0 {
        return true;
    }
    let parent: usize = unsafe { get(rbp, 0) };
    parent % 8 == 0
        && parent != 0
        && unsafe { get::<usize>(parent, 8) } == image + PE + chain.second as usize
}

// ---------------------------------------------------------------------------
// Part 2 — keyed roots: run the stock factory, publish native storage
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    /// `0386A690 (key, prior, desc, clear, 1, 0 | flags, 0, 0)`
    Key,
    /// `01BC6540 (key, 0, prior, desc, clear, 0 | flags, 0)`
    Image,
    /// `0386A650 (key, prior, desc, clear, extra)`; flags are computed inside.
    Key650,
}

struct Keyed {
    site: u32,
    op: Op,
    flags: u32,
    chain: Chain,
}

macro_rules! keyed {
    ($site:expr, $op:ident, $flags:expr, $chain:expr) => {
        Keyed {
            site: $site,
            op: Op::$op,
            flags: $flags,
            chain: $chain,
        }
    };
}

/// Every site is inline in the named engine function; keyed zero (standalone)
/// and non-null priors replay stock at run time.
static KEYED: LazyLock<[Keyed; 42]> = LazyLock::new(|| [
    // C11/C13: 03869510 (caller 064D69D0). Stock rounds the size at 064D69CA.
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite19") as u32, Key, 0x1a8, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite20") as u32, Key, 0x1a8, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite21") as u32, Key, 0x1a8, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite22") as u32, Key, 0x1a8, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite23") as u32, Key, 0xa8, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite24") as u32, Key, 0x1a8, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite25") as u32, Key, 0xa8, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite26") as u32, Key, 0xa8, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite27") as u32, Key, 0x48, *C11),
    keyed!(sv_core::sym!("PostgroupSitesSite92") as u32, Image, 0x88, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite29") as u32, Key, 0x48, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite30") as u32, Key, 0x28, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite31") as u32, Key, 0x28, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite32") as u32, Key, 0x28, *C11),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite33") as u32, Key, 0x28, *C11),
    // C16: 02F2DB00 (caller 02F2F962)
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite34") as u32, Key, 0x48, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite35") as u32, Key, 0x48, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite36") as u32, Key, 0x48, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite37") as u32, Key, 0x28, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite38") as u32, Key, 0x28, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite39") as u32, Key, 0x48, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite40") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite41") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite42") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite43") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite44") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite45") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite46") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite47") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite48") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite49") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite50") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite51") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite52") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite53") as u32, Image, 0x88, *C16_DIRECT),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite54") as u32, Key, 0xa8, *C16_DIRECT),
    // C16: 01BC7390 (callers 02F2F0B3, 02F2F0D3)
    keyed!(sv_core::sym!("G4_keyed_image_R16G16_mip8_site") as u32, Image, 0x88, *C16_NESTED),
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite56") as u32, Image, 0x88, *C16_NESTED),
    keyed!(sv_core::sym!("G4_keyed_image_R16_mip3_site") as u32, Image, 0x88, *C16_NESTED),
    // C17: 0386B320 (caller 02F32069)
    keyed!(sv_core::sym!("call_ColorPickerTargetKeyedRoot") as u32, Key, 0x28, *C17_KEYED),
    keyed!(sv_core::sym!("DeclareColorPickerDepthTarget") as u32, Key650, 0x48, *C17_KEYED),
    // C18: 0386B4A0 (caller 064D7DE2)
    keyed!(sv_core::sym!("Row180PhG4KeyedSitesSite60") as u32, Key650, 0x48, *C18),
]);

#[derive(Debug, Clone)]
struct Recipe {
    extent: vk::Extent2D,
    engine_format: u8,
    format: vk::Format,
    depth: bool,
    stencil: bool,
    usage: vk::ImageUsageFlags,
    clear: StartupClear,
    mutable_srgb: bool,
    /// Descriptor byte 10 (`mov byte [rcx+0xa], N` at 01BC748C/01BC785B): the engine's mip count,
    /// stored by the stock descriptor copy at backing `+0x42`. Level 0 is `width x height`.
    mip_levels: u32,
}

/// Full mip chain length of a 2D extent.
fn full_chain(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

/// Engine format → Vulkan. Only formats already established in this repo
/// (`startup_txd_view`, `startup_mirror_targets`, `startup_taa_resources`).
/// `0x37`/`0x76` share hardware format 7 in the base table at `09E8DF00`.
fn engine_format(code: u8) -> Result<(vk::Format, bool, bool)> {
    Ok(match code {
        0x0a => (vk::Format::R16G16B16A16_SFLOAT, false, false),
        0x11 => (vk::Format::R32G32_UINT, false, false),
        0x14 => (vk::Format::D32_SFLOAT_S8_UINT, true, true),
        0x18 => (vk::Format::A2B10G10R10_UNORM_PACK32, false, false),
        0x1a => (vk::Format::B10G11R11_UFLOAT_PACK32, false, false),
        0x1c => (vk::Format::R8G8B8A8_UNORM, false, false),
        0x1d => (vk::Format::R8G8B8A8_SRGB, false, false),
        0x22 => (vk::Format::R16G16_SFLOAT, false, false),
        // C16 mip banks use the shared color format table, like the row-252 views.
        0x23 | 0x38 => (
            sv_vkcore::vk_formats::engine_format_to_vk(code, 0)
                .context("missing C16 G4 engine format")?.format,
            false,
            false,
        ),
        0x28 => (vk::Format::D32_SFLOAT, true, false),
        0x29 => (vk::Format::R32_SFLOAT, false, false),
        0x2a => (vk::Format::R32_UINT, false, false),
        0x31 => (vk::Format::R8G8_UNORM, false, false),
        0x36 => (vk::Format::R16_SFLOAT, false, false),
        0x37 | 0x76 => (vk::Format::D16_UNORM, true, false),
        0x39 => (vk::Format::R16_UINT, false, false),
        0x3d => (vk::Format::R8_UNORM, false, false),
        0x3e => (vk::Format::R8_UINT, false, false),
        _ => bail!("unsupported G4 engine format {code:#x}"),
    })
}

/// Usage bits observed on every G4 site: 0x08 sampled, 0x20 color attachment,
/// 0x40 depth attachment, 0x80 storage; 0x100 is carried by stock `1A8` color
/// targets (formats `1C`, `1D`, `22`) and has no native effect here (reinterpretation
/// is only built for the sRGB `1D` storage case, like `startup_deferred_frame_targets`).
fn engine_usage(flags: u32, format: u8, depth: bool) -> Result<vk::ImageUsageFlags> {
    ensure!(
        flags & !0x1e8 == 0 && flags & 0x8 != 0,
        "unsupported G4 usage flags {flags:#x}"
    );
    ensure!(
        (flags & 0x20 != 0) != depth || flags & 0x60 == 0,
        "G4 attachment kind disagrees with format {format:#x}"
    );
    let mut usage = vk::ImageUsageFlags::SAMPLED;
    if flags & 0x20 != 0 {
        usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
    }
    if flags & 0x40 != 0 {
        usage |= vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
    }
    if flags & 0x80 != 0 {
        usage |= vk::ImageUsageFlags::STORAGE;
    }
    Ok(usage)
}

fn recipe(desc: [u8; 14], flags: u32, clear: [u32; 4]) -> Result<Recipe> {
    recipe_impl(desc, flags, clear, false)
}

fn recipe_impl(
    desc: [u8; 14],
    flags: u32,
    clear: [u32; 4],
    color_picker_zero_selector: bool,
) -> Result<Recipe> {
    let word = |at: usize| u32::from(u16::from_le_bytes([desc[at], desc[at + 1]]));
    // `[w, h, 1 (depth), 1 (kind), fmt, 0xff (last level), 0, mips, ..]`. Byte 10 is the mip
    // count (01BC7390 builds 8 levels for the 01BC74B0/74FA pair and 3 for 01BC787C); the old
    // single-level form is `mips == 1`.
    let mips = u32::from(desc[10]);
    let single_level = desc[4..7] == [1, 0, 1]
        && desc[8] == 0xff
        && desc[9] == 0
        && mips >= 1
        && mips <= full_chain(word(0), word(2));
    let color_picker = color_picker_zero_selector
        && flags == 0x28
        && desc == [0x30, 0x02, 0x10, 0, 1, 0, 1, 0x1d, 0, 0, 1, 0, 0, 0];
    ensure!(
        word(0) != 0 && word(2) != 0 && (single_level || color_picker),
        "unexpected G4 attachment shape {desc:02x?}"
    );
    let (format, depth, stencil) = engine_format(desc[7])?;
    let usage = engine_usage(flags, desc[7], depth)?;
    // A mip chain is only built for sampled/storage images: attachment views, clears and the
    // transient color rebuild (`resolve_transient_color_rebuild`) are single-level contracts.
    ensure!(
        mips == 1
            || (!depth
                && !usage.intersects(
                    vk::ImageUsageFlags::COLOR_ATTACHMENT
                        | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                )
                && desc[7] != 0x1d),
        "G4 mip chain {mips} on an attachment, depth or sRGB root {desc:02x?}"
    );
    let floats = clear.map(f32::from_bits);
    let clear = if depth {
        StartupClear::Depth(floats[0])
    } else if matches!(
        format,
        vk::Format::R32_UINT | vk::Format::R16_UINT | vk::Format::R8_UINT | vk::Format::R32G32_UINT
    ) {
        StartupClear::UintColor(clear)
    } else {
        StartupClear::Color(floats)
    };
    Ok(Recipe {
        extent: vk::Extent2D {
            width: word(0),
            height: word(2),
        },
        engine_format: desc[7],
        format,
        depth,
        stencil,
        usage,
        clear,
        mutable_srgb: desc[7] == 0x1d && flags & 0x80 != 0,
        mip_levels: mips,
    })
}

/// Everything one published root keeps alive; the transient registry holds a
/// clone of the `Arc` until retirement and recordings clone it until their fence.
struct KeyedTarget {
    // Rust drops fields in declaration order. Destroy the mip/auxiliary views
    // before OwnedAttachment destroys the primary view and native image.
    #[allow(dead_code)]
    views: Vec<OwnedImageView>,
    #[allow(dead_code)]
    attachment: OwnedAttachment,
}

fn depth_aspects(recipe: &Recipe) -> (vk::ImageAspectFlags, vk::ImageAspectFlags) {
    // (attachment aspects, sampled aspect): a sampled view may not mix depth and stencil.
    if recipe.depth {
        let all = if recipe.stencil {
            vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
        } else {
            vk::ImageAspectFlags::DEPTH
        };
        (all, vk::ImageAspectFlags::DEPTH)
    } else {
        (vk::ImageAspectFlags::COLOR, vk::ImageAspectFlags::COLOR)
    }
}

fn build_target(recipe: &Recipe, c16: bool) -> Result<(Arc<KeyedTarget>, vk::Image, TransientViews, Option<G4MipViews>)> {
    with_startup_device(|instance, physical, device| {
        // Engine 0x76 (D16+S8): the stencil plane is sampled as mode 2, so use the
        // stencil-capable stand-in format (shared rule in `vk_formats`).
        let mut stencil_recipe;
        let recipe = if recipe.depth && recipe.engine_format == 0x76 {
            stencil_recipe = recipe.clone();
            stencil_recipe.format = sv_vkcore::vk_formats::stencil_depth_format_0x76(|f| unsafe {
                instance.get_physical_device_format_properties(physical, f).optimal_tiling_features
            })
            .context("no stencil-capable depth format for engine 0x76")?;
            stencil_recipe.stencil = true;
            &stencil_recipe
        } else {
            recipe
        };
        if c16 && recipe.mip_levels > 1 {
            // vk_device enables this optional feature whenever supported. A
            // VkImage format query alone does not establish shader capability.
            let features = unsafe { instance.get_physical_device_features(physical) };
            ensure!(features.shader_storage_image_extended_formats == vk::TRUE,
                "C16 G4 typed storage writes need shaderStorageImageExtendedFormats");
        }
        let (attachment_aspect, sampled_aspect) = depth_aspects(recipe);
        let attachment_usage = recipe.usage
            & (vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT);
        let spec = AttachmentSpec {
            extent: recipe.extent,
            format: recipe.format,
            usage: recipe.usage,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(attachment_aspect)
                .level_count(recipe.mip_levels)
                .layer_count(1),
            clear: recipe.clear,
        };
        // The primary view carries the attachment usage, or sampled when the
        // resource is never an attachment (e.g. the R32_UINT 0x88 image).
        let primary_usage = if attachment_usage.is_empty() {
            vk::ImageUsageFlags::SAMPLED
        } else {
            attachment_usage
        };
        let attachment = if recipe.mutable_srgb {
            let unorm = vk::Format::R8G8B8A8_UNORM;
            let formats = [recipe.format, unorm];
            let flags = vk::ImageCreateFlags::MUTABLE_FORMAT | vk::ImageCreateFlags::EXTENDED_USAGE;
            let mut list = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
            let query = vk::PhysicalDeviceImageFormatInfo2::default()
                .format(recipe.format)
                .ty(vk::ImageType::TYPE_2D)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(spec.usage)
                .flags(flags)
                .push_next(&mut list);
            let mut properties = vk::ImageFormatProperties2::default();
            unsafe {
                instance.get_physical_device_image_format_properties2(
                    physical,
                    &query,
                    &mut properties,
                )
            }
            .context("G4 sRGB root with its UNORM view")?;
            let mut image_formats = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
            let info = spec
                .image_info()
                .mip_levels(recipe.mip_levels)
                .flags(flags)
                .push_next(&mut image_formats);
            unsafe {
                OwnedAttachment::allocate(
                    instance,
                    physical,
                    device,
                    spec,
                    primary_usage,
                    &info,
                    properties.image_format_properties,
                )
            }?
        } else if recipe.mip_levels > 1 {
            // `AttachmentSpec::image_info` is single level; the chain is the only difference.
            let properties = unsafe {
                instance.get_physical_device_image_format_properties(
                    physical,
                    spec.format,
                    vk::ImageType::TYPE_2D,
                    vk::ImageTiling::OPTIMAL,
                    spec.usage,
                    vk::ImageCreateFlags::empty(),
                )
            }
            .context("G4 mip chain format support")?;
            ensure!(
                properties.max_mip_levels >= recipe.mip_levels,
                "G4 format {:?} supports {} mip levels, need {}",
                spec.format,
                properties.max_mip_levels,
                recipe.mip_levels
            );
            let info = spec.image_info().mip_levels(recipe.mip_levels);
            unsafe {
                OwnedAttachment::allocate(
                    instance,
                    physical,
                    device,
                    spec,
                    primary_usage,
                    &info,
                    properties,
                )
            }?
        } else {
            unsafe {
                OwnedAttachment::create_with_view_usage(
                    instance,
                    physical,
                    device,
                    spec,
                    primary_usage,
                )
            }?
        };
        let make = |format: vk::Format,
                    aspect: vk::ImageAspectFlags,
                    usage: vk::ImageUsageFlags,
                    base_mip: u32,
                    levels: u32|
         -> Result<OwnedImageView> {
            let mut view_usage = vk::ImageViewUsageCreateInfo::default().usage(usage);
            let info = vk::ImageViewCreateInfo::default()
                .image(attachment.image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format)
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(aspect)
                        .base_mip_level(base_mip)
                        .level_count(levels)
                        .layer_count(1),
                )
                .push_next(&mut view_usage);
            Ok(OwnedImageView {
                device: device.clone(),
                view: unsafe { device.create_image_view(&info, None) }.context("create G4 view")?,
            })
        };
        let view_format = if recipe.mutable_srgb {
            vk::Format::R8G8B8A8_UNORM
        } else {
            recipe.format
        };
        let mut views = Vec::new();
        views.push(make(
            view_format,
            sampled_aspect,
            vk::ImageUsageFlags::SAMPLED,
            0,
            recipe.mip_levels, // sampled view spans the whole chain (the stock view is the chain)
        )?);
        let sampled = views[0].view;
        let mut mip_handles = [vk::ImageView::null(); 8];
        let count = if c16 { recipe.mip_levels } else { 1 };
        let storage = if recipe.usage.contains(vk::ImageUsageFlags::STORAGE) {
            ensure!(count as usize <= mip_handles.len(), "G4 storage mip bank overflow");
            for (mip, handle) in mip_handles.iter_mut().take(count as usize).enumerate() {
                let view = make(
                    view_format,
                    sampled_aspect,
                    vk::ImageUsageFlags::STORAGE,
                    mip as u32,
                    1,
                )?;
                *handle = view.view;
                views.push(view);
            }
            Some(mip_handles[0])
        } else {
            None
        };
        let g4_mips = (c16 && count > 1 && storage.is_some()).then_some(G4MipViews {
            levels: mip_handles,
            count,
        });
        let handles = TransientViews {
            sampled: Some(sampled),
            storage,
            attachment: (!attachment_usage.is_empty()).then_some(attachment.view),
        };
        let image = attachment.image;
        Ok((Arc::new(KeyedTarget { attachment, views }), image, handles, g4_mips))
    })
}

struct Published {
    backing: usize,
    generation: u64,
}

static PUBLISHED: Mutex<BTreeMap<(usize, u32, usize), Published>> = Mutex::new(BTreeMap::new());

/// Validate the stock wrapper/backing/planner node like `startup_deferred_frame_targets`
/// and return `(backing, id)`. Any mismatch means the stock object is not what
/// this module understands; nothing native is published.
unsafe fn stock_backing(wrapper: usize, key: u32, recipe: &Recipe) -> Result<usize> {
    ensure!(wrapper % 8 == 0, "unaligned G4 wrapper");
    let backing: usize = unsafe { get(wrapper, 8) };
    ensure!(
        backing != 0 && backing % 8 == 0,
        "G4 wrapper has no backing"
    );
    unsafe {
        ensure!(
            get::<u16>(backing, 0x10) == 0x0981,
            "G4 backing has no transient type"
        );
        let id: u16 = get(backing, 0x12);
        let link: usize = get(backing, 0x30);
        let node = link.checked_sub(0x18).context("missing G4 planner node")?;
        let (first, last) = (key & 0xffff, key >> 16);
        ensure!(
            node & 7 == 0
                && id != 0
                && get::<usize>(link, 0) & 7 == 2
                && get::<usize>(node, 0x10) == backing
                && get::<u32>(node, 0x20) == first
                && get::<u32>(node, 0x24) == last,
            "G4 planner node/interval differs for key {key:#x}"
        );
        ensure!(
            get::<u16>(backing, 0x38) as u32 == recipe.extent.width
                && get::<u16>(backing, 0x3a) as u32 == recipe.extent.height
                && get::<u16>(backing, 0x3c) == 1
                && get::<u8>(backing, 0x42) as u32 == recipe.mip_levels
                && get::<[u8; 2]>(backing, 0x3e) == [1, recipe.engine_format]
                && get::<u8>(wrapper, 0x13) == recipe.engine_format,
            "G4 backing geometry/format differs"
        );
    }
    Ok(backing)
}

fn publish_keyed(image: usize, site: u32, bank: usize, wrapper: usize, key: u32, recipe: &Recipe) -> Result<()> {
    // SAFETY: wrapper is the live stock result of the factory that just returned.
    let backing = unsafe { stock_backing(wrapper, key, recipe) }?;
    let slot = (image, site, bank);
    let registry = || PUBLISHED.lock().map_err(|_| anyhow::anyhow!("G4 keyed registry poisoned"));
    if registry()?.get(&slot).is_some_and(|old| old.backing == backing) {
        return Ok(());
    }
    let c16 = [sv_core::sym!("G4_keyed_image_R16G16_mip8_site") as u32, sv_core::sym!("Row180PhG4KeyedSitesSite56") as u32, sv_core::sym!("G4_keyed_image_R16_mip3_site") as u32].contains(&site);
    // The title serializes construction with teardown. Do not hold PUBLISHED
    // across renderer-pool acquisition or Vulkan allocation.
    let (lease, vk_image, views, g4_mips) = build_target(recipe, c16)?;
    let mut published = registry()?;
    let generation = match published.get(&slot) {
        Some(old) if old.backing == backing => return Ok(()),
        Some(old) => {
            // Stock produced a fresh backing for this site: the old one is dead.
            // GPU users keep their lease clones until their fence.
            retire_transient_texture(image as *const u8, old.backing)?;
            old.generation + 1
        }
        None => 1,
    };
    // SAFETY: producer owns the handles through `lease` on the renderer device.
    unsafe {
        publish_transient_texture_with_g4_mips(
            image as *const u8,
            backing,
            (key & 0xffff) as u16,
            (key >> 16) as u16,
            vk_image,
            views,
            lease,
            g4_mips,
        )
    }?;
    published.insert(
        slot,
        Published {
            backing,
            generation,
        },
    );
    Ok(())
}

#[cfg(not(test))]
unsafe fn run_stock(image: usize, site: &Keyed, frame: usize) -> usize {
    type KeyFn =
        unsafe extern "sysv64" fn(u32, usize, usize, usize, u32, u32, u64, u64, u64) -> usize;
    type ImageFn = unsafe extern "sysv64" fn(u32, u32, usize, usize, usize, u32, u64, u64) -> usize;
    type Key650Fn = unsafe extern "sysv64" fn(u32, usize, usize, usize, u32) -> usize;
    unsafe {
        let reg = |at: usize| get::<u64>(frame, at);
        let stack = |at: usize| get::<u64>(frame, frame::STACK + at);
        match site.op {
            Op::Key => {
                let f: KeyFn = std::mem::transmute(image + PE + sv_core::sym!("PrimKeyedtargetTexture"));
                f(
                    reg(frame::RDI) as u32,
                    reg(frame::RSI) as usize,
                    reg(frame::RDX) as usize,
                    reg(frame::RCX) as usize,
                    reg(frame::R8) as u32,
                    reg(frame::R9) as u32,
                    stack(0),
                    stack(8),
                    stack(16),
                )
            }
            Op::Image => {
                let f: ImageFn = std::mem::transmute(image + PE + sv_core::sym!("CreateRetailColorTargetBacking"));
                f(
                    reg(frame::RDI) as u32,
                    reg(frame::RSI) as u32,
                    reg(frame::RDX) as usize,
                    reg(frame::RCX) as usize,
                    reg(frame::R8) as usize,
                    reg(frame::R9) as u32,
                    stack(0),
                    stack(8),
                )
            }
            Op::Key650 => {
                let f: Key650Fn = std::mem::transmute(image + PE + sv_core::sym!("Row180PhG5AnchorsAnchor330"));
                f(
                    reg(frame::RDI) as u32,
                    reg(frame::RSI) as usize,
                    reg(frame::RDX) as usize,
                    reg(frame::RCX) as usize,
                    reg(frame::R8) as u32,
                )
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    static STOCK_RESULT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static STOCK_CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
unsafe fn run_stock(_image: usize, _site: &Keyed, _frame: usize) -> usize {
    STOCK_CALLS.with(|calls| calls.set(calls.get() + 1));
    STOCK_RESULT.with(std::cell::Cell::get)
}

/// Admission of one keyed site: returns `None` to replay stock untouched.
unsafe fn admit_keyed(
    image: usize,
    site: &Keyed,
    frame: usize,
    rbp: usize,
) -> Option<(u32, [u8; 14], [u32; 4])> {
    if !unsafe { chain_ok(image, rbp, site.chain) } {
        return None;
    }
    unsafe {
        let reg = |at: usize| get::<u64>(frame, at);
        let stack = |at: usize| get::<u64>(frame, frame::STACK + at);
        let (key, prior, desc, clear, flags) = match site.op {
            Op::Key => {
                if reg(frame::R8) as u32 != 1
                    || reg(frame::R9) as u32 != 0
                    || stack(8) != 0
                    || stack(16) != 0
                {
                    return None;
                }
                (
                    reg(frame::RDI) as u32,
                    reg(frame::RSI),
                    reg(frame::RDX) as usize,
                    reg(frame::RCX) as usize,
                    stack(0) as u32,
                )
            }
            Op::Image => {
                if reg(frame::RSI) as u32 != 0 || reg(frame::R9) as u32 != 0 || stack(8) != 0 {
                    return None;
                }
                (
                    reg(frame::RDI) as u32,
                    reg(frame::RDX),
                    reg(frame::RCX) as usize,
                    reg(frame::R8) as usize,
                    stack(0) as u32,
                )
            }
            Op::Key650 => {
                if desc_ptr_null(reg(frame::RDX)) {
                    return None;
                }
                let desc = reg(frame::RDX) as usize;
                let flags =
                    ((u32::from(get::<u8>(desc, 0xd)) & 0x10) << 3) | reg(frame::R8) as u32 | 0x48;
                (
                    reg(frame::RDI) as u32,
                    reg(frame::RSI),
                    desc,
                    reg(frame::RCX) as usize,
                    flags,
                )
            }
        };
        // Keyed zero is the standalone image path (not a transient planner resource).
        if key == 0 || prior != 0 || flags != site.flags || desc == 0 || clear == 0 {
            return None;
        }
        Some((key, get(desc, 0), get(clear, 0)))
    }
}

/// `01BC7390` serves two simultaneously live banks. Never evict the other
/// call's texture just because it ran the same producer instruction.
fn c16_bank(site: u32, caller: usize) -> usize {
    if [sv_core::sym!("G4_keyed_image_R16G16_mip8_site") as u32, sv_core::sym!("Row180PhG4KeyedSitesSite56") as u32, sv_core::sym!("G4_keyed_image_R16_mip3_site") as u32].contains(&site) {
        caller
    } else {
        0
    }
}

fn desc_ptr_null(value: u64) -> bool {
    value == 0
}

static C16_RETIRE: LazyLock<[(u32, usize, usize); 2]> = LazyLock::new(|| [
    (sv_core::sym!("CallRetireC16FirstMipBank") as u32, sv_core::sym!("Row180PhG4C16MipBankRetire0BE85BF8"), sv_core::sym!("Row180PhG4C16NestedReturn02F2F0B8")),
    (sv_core::sym!("Row180PhG4MipRetireAnchor64") as u32, sv_core::sym!("Row180PhG4C16MipBankRetire0BE85CD0"), sv_core::sym!("Row180PhG4C16NestedReturn02F2F0D8")),
]);

fn retire_c16_mip_bank(image: usize, caller: usize) -> Result<()> {
    // Same lock order as keyed publication. Removing the registry reference
    // does not invalidate placement/recording leases already handed out.
    let mut published = PUBLISHED.lock().map_err(|_| anyhow::anyhow!("G4 keyed registry poisoned"))?;
    for site in [sv_core::sym!("G4_keyed_image_R16G16_mip8_site") as u32, sv_core::sym!("Row180PhG4KeyedSitesSite56") as u32, sv_core::sym!("G4_keyed_image_R16_mip3_site") as u32] {
        let key = (image, site, caller);
        if let Some(old) = published.get(&key) {
            retire_transient_texture(image as *const u8, old.backing)?;
            published.remove(&key);
        }
    }
    Ok(())
}

fn color_picker_target_site() -> u32 {
    sv_core::sym!("call_ColorPickerTargetKeyedRoot") as u32
}
fn color_picker_depth_site() -> u32 {
    sv_core::sym!("DeclareColorPickerDepthTarget") as u32
}
const COLOR_PICKER_TARGET_KEY: u32 = 0x000D_000C;
static COLOR_PICKER_TARGETS: LazyLock<[(u32, usize); 2]> = LazyLock::new(|| [
    (color_picker_target_site(), sv_core::sym!("Row180PhG4ColorPickerTargetPublication0BED19F0")),
    (color_picker_depth_site(), sv_core::sym!("Row180PhG4ColorPickerDepthPublication0BED19F8")),
]);

/// The exact G4 ColorPicker attachment or the distinct SAMPLED view of that
/// same image. Stock reduction reads the wrapper's backing+0x28 at
/// 013183F4/01318469, not the attachment's body at wrapper+0x20.
pub(crate) unsafe fn color_picker_target(
    image: usize, wrapper: usize, pass: u16, sampled: bool,
) -> Result<Option<crate::startup_reader_chokes::NativeBinding>> {
    use crate::startup_output::startup_transient_transition::acquire_transient_texture;
    use crate::startup_reader_chokes::{ImageRole, NativeBinding};
    if image == 0 || wrapper == 0 { return Ok(None); }
    let Some(&(site, _)) = COLOR_PICKER_TARGETS.iter()
        .find(|&&(_, cell)| unsafe { get::<usize>(image + PE, cell) } == wrapper)
    else { return Ok(None); };
    let backing: usize = unsafe { get(wrapper, 8) };
    let published = PUBLISHED.lock().ok().context("G4 keyed registry poisoned")?;
    if !published.get(&(image, site, 0)).is_some_and(|p| p.backing == backing) {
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
        owner: "ColorPicker G4", role, image: texture.image, view, format,
        extent: vk::Extent3D { width: 560, height: 16, depth: 1 },
        usage: attachment | vk::ImageUsageFlags::SAMPLED,
        range: vk::ImageSubresourceRange::default().aspect_mask(aspect).level_count(1).layer_count(1),
        // Attachment clear is a separate stock operation at 01317DFF; do not
        // invent it as a lazy creation clear on the sampling path.
        clear: None,
        lease: texture.lease,
    }))
}

/// Called before 039CED50 unlinks this wrapper and stock clears its cell.
fn retire_color_picker_target(image: usize, site: u32, backing: Option<usize>) -> Result<bool> {
    use crate::startup_output::startup_transient_transition::TEXTURES;
    let mut published = PUBLISHED.lock().ok().context("G4 keyed registry poisoned")?;
    let key = (image, site, 0);
    let Some(old) = published.get(&key) else { return Ok(false); };
    if let Some(backing) = backing {
        ensure!(old.backing == backing, "ColorPicker release does not match the live backing");
    }
    let retired = TEXTURES.lock().ok().context("transient owner lock poisoned")?
        .remove(&(image, old.backing));
    published.remove(&key);
    drop(published);
    if let Some(texture) = retired {
        crate::startup_reader_chokes::forget_vk_image(image, texture.image)?;
    }
    Ok(true)
}

/// Default for `SKYLINEVICE_ARM_G4_COLOR_PICKER_TARGET` when unset. Stays `false`
/// until the title's own raster writes (0131810A -> 013191B0 receiver vslot +30)
/// and the final FAC22BE4 graphics consumer are witnessed on the native recorder
/// (see target/handoff-r23-p9.md). `"1"` forces on and `"0"` forces off.
const COLOR_PICKER_TARGET_DEFAULT: bool = false;

fn color_picker_target_armed(value: Option<&std::ffi::OsStr>) -> bool {
    match value {
        Some(v) if v == "1" => true,
        Some(v) if v == "0" => false,
        _ => COLOR_PICKER_TARGET_DEFAULT,
    }
}

/// Entry for every keyed inline site. `rbp` is the unchanged guest frame pointer.
///
/// # Safety
/// `frame` is the live register block saved by the checked thunk, `image` the
/// mapped retail image base, `site` one of [`KEYED`]'s ELF addresses.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ph_g4_keyed_root(
    image: usize,
    site: u32,
    frame: usize,
    rbp: usize,
) -> u32 {
    if let Some(&(_, bank, caller)) = C16_RETIRE.iter().find(|&&(cut, _, _)| cut == site) {
        let result = std::panic::catch_unwind(|| {
            // Checked call sites leave the inline bank pointer in RDI.
            if unsafe { get::<usize>(frame, frame::RDI) } != image + PE + bank {
                return STOCK;
            }
            match retire_c16_mip_bank(image, image + PE + caller) {
                Ok(()) => STOCK, // keep stock unlink, free and exact continuation
                Err(error) => {
                    eprintln!("SkylineVice C16 mip bank teardown: {error:#}");
                    REJECT
                }
            }
        });
        return result.unwrap_or(REJECT);
    }
    if let Some(i) = [sv_core::sym!("ReleaseColorPickerColorTarget") as u32, sv_core::sym!("ReleaseColorPickerDepthTarget") as u32].iter().position(|&cut| cut == site) {
        let result = std::panic::catch_unwind(|| -> Result<()> {
            let (producer, cell) = COLOR_PICKER_TARGETS[i];
            // Checked call sites: stock loaded RDI from exactly this cell.
            let wrapper = unsafe { get::<usize>(frame, frame::RDI) };
            ensure!(wrapper != 0 && wrapper == unsafe { get::<usize>(image + PE, cell) },
                "ColorPicker release receiver changed");
            retire_color_picker_target(image, producer, Some(unsafe { get(wrapper, 8) }))?;
            Ok(())
        });
        return match result {
            Ok(Ok(())) => STOCK, // keep the original release, cell clear and exact return
            Ok(Err(error)) => {
                eprintln!("SkylineVice ColorPicker target release at {site:#x}: {error:#}");
                REJECT
            }
            Err(_) => REJECT,
        };
    }
    // Creation of the exact 560x16 pair is verified, but the raster work
    // before CS_Reduction still lacks a verified native pipeline. A texture
    // allocation alone is not evidence that the sampled targets contain it.
    let arm_color_picker = site == color_picker_target_site()
        && color_picker_target_armed(std::env::var_os("SKYLINEVICE_ARM_G4_COLOR_PICKER_TARGET").as_deref());
    unsafe { keyed_root(image, site, frame, rbp, arm_color_picker) }
}

unsafe fn keyed_root(image: usize, site: u32, frame: usize, rbp: usize, arm_color_picker: bool) -> u32 {
    let result = std::panic::catch_unwind(|| unsafe {
        let Some(entry) = KEYED.iter().find(|entry| entry.site == site) else {
            return REJECT;
        };
        let Some((key, desc, clear)) = admit_keyed(image, entry, frame, rbp) else {
            return STOCK;
        };
        if site == color_picker_target_site() && key == COLOR_PICKER_TARGET_KEY && !arm_color_picker {
            if crate::startup_witness_trace::enabled()
                && crate::startup_witness_trace::first("color_picker_target_disarmed", u64::from(site))
            {
                crate::startup_witness_trace::emit("m2", site, "color_picker_target_disarmed",
                    format_args!("key={key:#x} desc={desc:02x?} reason=raster_recorder_not_armed"));
            }
            return STOCK;
        }
        let selected = if arm_color_picker && site == color_picker_target_site() && key == COLOR_PICKER_TARGET_KEY {
            recipe_impl(desc, entry.flags, clear, true)
        } else {
            recipe(desc, entry.flags, clear)
        };
        let recipe = match selected {
            Ok(recipe) => recipe,
            Err(error) => {
                // Unported shape: stock alone is behavior-preserving; the lowered
                // consumer will refuse to find a native owner for this backing.
                eprintln!("SkylineVice row 180 G4 keyed {site:#010x} left stock: {error:#}");
                return STOCK;
            }
        };
        let wrapper = if site == color_picker_depth_site() && key == COLOR_PICKER_TARGET_KEY {
            crate::startup_prim_keyedtarget::with_g4_color_picker_depth_replay(image, || {
                run_stock(image, entry, frame)
            })
        } else {
            run_stock(image, entry, frame)
        };
        (frame as *mut u8)
            .add(frame::RAX)
            .cast::<u64>()
            .write_unaligned(wrapper as u64);
        if wrapper != 0 {
            // A null stock result keeps the title's own diagnostic path.
            let bank = c16_bank(site, get(rbp, 8)); // admitted frame/return chain
            if let Err(error) = publish_keyed(image, site, bank, wrapper, key, &recipe) {
                eprintln!("SkylineVice row 180 G4 keyed {site:#010x} not published: {error:#}");
            }
        }
        DONE
    });
    result.unwrap_or(REJECT)
}

// ---------------------------------------------------------------------------
// Part 3 — typed raw buffers (C16 02996430, C17 02F320F0)
// ---------------------------------------------------------------------------

/// Set when the first C16 root exists; fences direct loads of its owner cell.
#[unsafe(no_mangle)]
pub static skylinevice_ph_g4_c16_buffers_active: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Family {
    C16,
    C17,
}

struct GridSite {
    site: u32,
    family: Family,
    stride: u32,
    usage: u32,
    /// `[rsp]` (type) and `[rsp+8]` (secondary) stock arguments.
    kind: u64,
    secondary: u64,
    chain: Chain,
}

static GRIDS: LazyLock<[GridSite; 5]> = LazyLock::new(|| [
    GridSite {
        site: sv_core::sym!("Row180PhG4RootSitesSite65") as u32,
        family: Family::C16,
        stride: 4,
        usage: 0x90,
        kind: 0x27,
        secondary: 0,
        chain: *C16_BUFFER,
    },
    GridSite {
        site: sv_core::sym!("Row180PhG4RootSitesSite66") as u32,
        family: Family::C16,
        stride: 8,
        usage: 0x88,
        kind: 0x2d,
        secondary: 0,
        chain: *C16_BUFFER,
    },
    GridSite {
        site: sv_core::sym!("Row180PhG4RootSitesSite67") as u32,
        family: Family::C16,
        stride: 0x64,
        usage: 0x88,
        kind: 0x2d,
        secondary: 0,
        chain: *C16_BUFFER,
    },
    GridSite {
        site: sv_core::sym!("Row180PhG4RootSitesSite68") as u32,
        family: Family::C16,
        stride: 4,
        usage: 0x88,
        kind: 0xff,
        secondary: 0x2a,
        chain: *C16_BUFFER,
    },
    GridSite {
        site: sv_core::sym!("Row180PhG4RootSitesSite69") as u32,
        family: Family::C17,
        stride: 4,
        usage: 0x88,
        kind: 0x2d,
        secondary: 0,
        chain: *C17_BUFFER,
    },
]);

/// Alias constructors (`0135DB40` and `014CCAA0`) → the root site they view.
struct RawSite {
    site: u32,
    root: u32,
}

static RAWS: LazyLock<[RawSite; 8]> = LazyLock::new(|| [
    RawSite {
        site: sv_core::sym!("Row180PhG4AliasSitesSite70") as u32,
        root: sv_core::sym!("Row180PhG4RootSitesSite65") as u32,
    },
    RawSite {
        site: sv_core::sym!("Row180PhG4AliasSitesSite71") as u32,
        root: sv_core::sym!("Row180PhG4RootSitesSite66") as u32,
    },
    RawSite {
        site: sv_core::sym!("Row180PhG4AliasSitesSite72") as u32,
        root: sv_core::sym!("Row180PhG4RootSitesSite66") as u32,
    },
    RawSite {
        site: sv_core::sym!("Row180PhG4AliasSitesSite73") as u32,
        root: sv_core::sym!("Row180PhG4RootSitesSite67") as u32,
    },
    RawSite {
        site: sv_core::sym!("Row180PhG4AliasSitesSite74") as u32,
        root: sv_core::sym!("Row180PhG4RootSitesSite67") as u32,
    },
    RawSite {
        site: sv_core::sym!("Row180PhG4AliasSitesSite75") as u32,
        root: sv_core::sym!("Row180PhG4RootSitesSite68") as u32,
    },
    RawSite {
        site: sv_core::sym!("Row180PhG4AliasSitesSite76") as u32,
        root: sv_core::sym!("Row180PhG4RootSitesSite68") as u32,
    },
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
fn c17_alias() -> u32 {
    sv_core::sym!("Row180PhG4AliasSitesSite77") as u32
}
const C17_DWORDS: u32 = 0x2304;

// (image, owner key, root site) → root; (image, owner key, alias site) → root site.
#[derive(Default)]
struct Buffers {
    roots: BTreeMap<(usize, usize, u32), Arc<BufferRoot>>,
    aliases: BTreeMap<(usize, usize, u32), u32>,
    c17_live: BTreeMap<usize, usize>, // image → graphics alias token
    // Keep retired identities reserved so a stale guest slot can never acquire
    // a later generation. These markers own no Vulkan resources.
    c17_tokens: BTreeMap<usize, (usize, Box<u64>)>,
}

static BUFFERS: Mutex<Buffers> = Mutex::new(Buffers {
    roots: BTreeMap::new(),
    aliases: BTreeMap::new(),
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
    let images: Vec<_> = PUBLISHED.lock().unwrap_or_else(|e| e.into_inner()).keys()
        .filter_map(|&(image, site, _)| COLOR_PICKER_TARGETS.iter()
            .any(|&(producer, _)| site == producer).then_some((image, site)))
        .collect();
    for &(image, site) in &images {
        if let Err(error) = retire_color_picker_target(image, site, None) {
            eprintln!("SkylineVice retire ColorPicker target {site:#x}: {error:#}");
        }
    }
    !roots.is_empty() || !images.is_empty()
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
                    bind_c17_graphics(primary, secondary, semantic, token)?;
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

/// Typed root constructor (`025D58D0`). Native root → guest RAX = 0 and
/// status `DONE`; refusal, a different shape or a warm slot replay stock.
///
/// # Safety
/// `frame` is the register block saved by the checked thunk; `owner_key` is the
/// guest `RBX` (the 0x130-byte owner for C16, ignored for C17).
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_ph_g4_buffer_root(
    image: usize,
    site: u32,
    frame: usize,
    rbp: usize,
    owner_key: usize,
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
            || count == 0
            || (entry.family == Family::C17 && count != C17_DWORDS)
        {
            return STOCK;
        }
        let owner = if entry.family == Family::C16 {
            if owner_key == 0 || owner_key % 16 != 0 {
                return STOCK;
            }
            owner_key
        } else {
            0
        };
        let key = (image, owner, site);
        let already_published = match BUFFERS.lock() {
            Ok(buffers) => buffers.roots.contains_key(&key),
            Err(_) => return REJECT,
        };
        if already_published && entry.family == Family::C16 {
            eprintln!("SkylineVice row 180 G4 buffer {site:#010x}: republish requires retirement");
            return REJECT;
        }
        // Never nest the G4 registry with the renderer/device mutex.
        let root = if already_published {
            None
        } else {
            match allocate_buffer(count, entry.stride) {
                Ok(Some(root)) => Some(root),
                Ok(None) => return STOCK, // original failure/constructor path
                Err(error) => {
                    eprintln!("SkylineVice row 180 G4 buffer {site:#010x} left stock: {error:#}");
                    return STOCK;
                }
            }
        };
        {
            let Ok(mut buffers) = BUFFERS.lock() else { return REJECT };
            match (buffers.roots.entry(key), root.as_ref()) {
                (std::collections::btree_map::Entry::Vacant(slot), Some(root)) => {
                    slot.insert(root.clone());
                }
                (std::collections::btree_map::Entry::Occupied(_), _) if entry.family == Family::C17 => {},
                _ => return REJECT,
            }
            if entry.family == Family::C16 {
                skylinevice_ph_g4_c16_buffers_active.store(1, Ordering::Release);
            }
        }
        (frame as *mut u8)
            .add(frame::RAX)
            .cast::<u64>()
            .write_unaligned(0);
        DONE
    });
    result.unwrap_or(REJECT)
}

/// Raw full-range alias (`0135DB40` / `014CCAA0`) over a native root: the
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
    owner_key: usize,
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
        let owner = if root_site.family == Family::C16 {
            owner_key
        } else {
            0
        };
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
        let Some(root) = buffers.roots.get(&(image, owner, entry.root)) else {
            return STOCK;
        };
        debug_assert!(root.size != 0);
        if site == c17_alias() {
            buffers.publish_c17_alias(image);
        } else {
            if buffers.aliases.contains_key(&(image, owner, site)) {
                eprintln!("SkylineVice row 180 G4 alias {site:#010x}: republish requires retirement");
                return REJECT;
            }
            buffers.aliases.insert((image, owner, site), entry.root);
        }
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
        let (mem, rbp) = Chainmem::new(sv_core::sym!("Row180NestedSubsurfaceThirdSite6") as u32, 0);
        assert!(unsafe { chain_ok(IMAGE, rbp, *C11) });
        assert!(!unsafe { chain_ok(IMAGE, rbp, *C18) });
        assert!(!unsafe { chain_ok(IMAGE + 0x1000, rbp, *C11) });
        let (mem2, rbp2) = Chainmem::new(sv_core::sym!("Row180PhG4C16NestedReturn02F2F0D8") as u32, sv_core::sym!("Row180PhG4C16DirectReturn02F2F967") as u32);
        assert!(unsafe { chain_ok(IMAGE, rbp2, *C16_NESTED) });
        assert!(!unsafe { chain_ok(IMAGE, rbp2, *C16_DIRECT) });
        let (mem3, rbp3) = Chainmem::new(sv_core::sym!("Row180PhG4C16NestedReturn02F2F0D8") as u32, 0x0000_1234);
        assert!(!unsafe { chain_ok(IMAGE, rbp3, *C16_NESTED) });
        drop((mem, mem2, mem3));
    }

    #[test]
    fn engine_tables_agree_with_the_base_format_table() {
        // 0x37 and 0x76 share base-table hardware format 7 (09E8DF00 + 8 * (f - 2)).
        assert_eq!(
            engine_format(0x37).unwrap().0,
            engine_format(0x76).unwrap().0
        );
        assert!(engine_format(0x56).is_err());
        let depth = engine_format(0x14).unwrap();
        assert!(depth.1 && depth.2);
        assert!(
            engine_usage(0x1a8, 0x1d, false)
                .unwrap()
                .contains(vk::ImageUsageFlags::STORAGE)
        );
        assert!(engine_usage(0x1a8, 0x1c, false).is_ok()); // stock 1A8 on a UNORM target
        assert!(
            engine_usage(0x48, 0x37, true)
                .unwrap()
                .contains(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
        );
        assert!(engine_usage(0x28, 0x37, true).is_err()); // color bit on a depth format
        assert!(
            engine_usage(0x88, 0x2a, false)
                .unwrap()
                .contains(vk::ImageUsageFlags::STORAGE)
        );
        assert!(engine_usage(0x400, 0x1c, false).is_err());
    }

    fn desc(format: u8, w: u16, h: u16) -> [u8; 14] {
        let mut d = [0u8; 14];
        d[0..2].copy_from_slice(&w.to_le_bytes());
        d[2..4].copy_from_slice(&h.to_le_bytes());
        d[4..11].copy_from_slice(&[1, 0, 1, format, 0xff, 0, 1]);
        d[13] = 0x13;
        d
    }

    #[test]
    fn recipes_follow_the_descriptor() {
        let color = recipe(desc(0x1d, 64, 32), 0x1a8, [0; 4]).unwrap();
        assert_eq!(
            color.extent,
            vk::Extent2D {
                width: 64,
                height: 32
            }
        );
        assert!(color.mutable_srgb && color.usage.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT));
        let depth = recipe(desc(0x14, 16, 16), 0x48, [0, 7, 0, 0]).unwrap();
        assert!(depth.depth && depth.stencil && matches!(depth.clear, StartupClear::Depth(_)));
        let uint = recipe(desc(0x2a, 8, 8), 0x88, [0; 4]).unwrap();
        assert!(matches!(uint.clear, StartupClear::UintColor(_)));
        let mut bad = desc(0x1c, 8, 8);
        bad[10] = 2; // a chain on a color attachment is refused
        assert!(recipe(bad, 0x28, [0; 4]).is_err());
        // r21 menu1 shapes: 01BC74B0/74FA (128x512 R16G16_UNORM, 8 levels, flags 0x88) and
        // 01BC787C (512x2048 R16_UNORM, 3 levels, flags 0x88); also the 256x1024 / 256x... tiers.
        let chain = |w: u16, h: u16, format: u8, levels: u8| {
            let mut d = desc(format, w, h);
            d[10] = levels;
            d
        };
        let pair = recipe(chain(0x80, 0x200, 0x23, 8), 0x88, [0; 4]).unwrap();
        assert_eq!((pair.mip_levels, pair.format), (8, vk::Format::R16G16_UNORM));
        assert!(pair.usage.contains(vk::ImageUsageFlags::STORAGE) && !pair.mutable_srgb);
        let wide = recipe(chain(0x200, 0x800, 0x38, 3), 0x88, [0; 4]).unwrap();
        assert_eq!((wide.mip_levels, wide.format), (3, vk::Format::R16_UNORM));
        assert!(recipe(chain(0x100, 0x400, 0x23, 8), 0x88, [0; 4]).is_ok());
        assert_eq!(full_chain(0x80, 0x200), 10);
        assert!(recipe(chain(0x80, 0x200, 0x23, 11), 0x88, [0; 4]).is_err()); // longer than the chain
        assert!(recipe(chain(0x80, 0x200, 0x23, 0), 0x88, [0; 4]).is_err());
        assert!(recipe(chain(0x80, 0x200, 0x1d, 2), 0x88, [0; 4]).is_err()); // sRGB chain unported
        assert!(recipe(desc(0x1c, 0, 8), 0x28, [0; 4]).is_err());
    }

    #[test]
    fn site_tables_have_no_duplicates() {
        let mut sites: Vec<u32> = KEYED.iter().map(|entry| entry.site).collect();
        sites.extend(GRIDS.iter().map(|entry| entry.site));
        sites.extend(RAWS.iter().map(|entry| entry.site));
        sites.sort_unstable();
        let count = sites.len();
        sites.dedup();
        assert_eq!(count, sites.len());
        assert!(
            RAWS.iter()
                .all(|raw| GRIDS.iter().any(|grid| grid.site == raw.root))
        );
    }

    #[test]
    fn c16_g4_publishers_keep_the_two_return_chains_separate() {
        for site in [sv_core::sym!("G4_keyed_image_R16G16_mip8_site") as u32, sv_core::sym!("Row180PhG4KeyedSitesSite56") as u32, sv_core::sym!("G4_keyed_image_R16_mip3_site") as u32] {
            assert_ne!(c16_bank(site, sv_core::sym!("Row180PhG4C16NestedReturn02F2F0B8")), c16_bank(site, sv_core::sym!("Row180PhG4C16NestedReturn02F2F0D8")));
        }
        assert_eq!(c16_bank(sv_core::sym!("Row180PhG4KeyedSitesSite30") as u32, sv_core::sym!("Row180NestedSubsurfaceThirdSite6")), 0);
    }

    fn call_keyed(site: u32, rbp: usize, block: &mut Vec<u64>) -> u32 {
        unsafe { skylinevice_ph_g4_keyed_root(IMAGE, site, block.as_mut_ptr().addr(), rbp) }
    }

    #[test]
    fn r18_survey_g4_admits_only_single_mip_color_picker() {
        let (_mem, rbp) = Chainmem::new(sv_core::sym!("Row180PhG4Site02F3206E") as u32, sv_core::sym!("Row180PhG4CallerAnchorsAnchor84") as u32);
        let (_other, other_rbp) = Chainmem::new(sv_core::sym!("Row180NestedSubsurfaceThirdSite6") as u32, 0);
        let seen = [0x30, 2, 0x10, 0, 1, 0, 1, 0x1d, 0, 0, 1, 0, 0, 0];
        let clear = [0u32; 4];
        let frame = |d: &[u8; 14], flags| {
            let mut block = frame_block([flags, 0, 0]);
            set(&mut block, frame::RDI, 0x000D_000C);
            set(&mut block, frame::RDX, d.as_ptr().addr() as u64);
            set(&mut block, frame::RCX, clear.as_ptr().addr() as u64);
            set(&mut block, frame::R8, 1);
            block
        };
        let call = |site, rbp, block: &mut Vec<u64>, armed| unsafe {
            keyed_root(IMAGE, site, block.as_mut_ptr().addr(), rbp, armed)
        };
        let site = color_picker_target_site();
        STOCK_RESULT.with(|r| r.set(0));
        STOCK_CALLS.with(|c| c.set(0));
        assert_eq!(call(site, rbp, &mut frame(&seen, 0x28), false), STOCK);
        for (byte, value) in [(7, 0x1c), (8, 2), (9, 1), (10, 3), (13, 0x10)] {
            let mut other = seen;
            other[byte] = value;
            assert_eq!(call(site, rbp, &mut frame(&other, 0x28), true), STOCK);
        }
        assert_eq!(call(sv_core::sym!("Row180PhG4KeyedSitesSite30") as u32, other_rbp, &mut frame(&seen, 0x28), true), STOCK);
        assert_eq!(call(site, other_rbp, &mut frame(&seen, 0x28), true), STOCK);
        let mut wrong_key = frame(&seen, 0x28);
        set(&mut wrong_key, frame::RDI, 0x000D_000B);
        assert_eq!(call(site, rbp, &mut wrong_key, true), STOCK);
        assert_eq!(STOCK_CALLS.with(std::cell::Cell::get), 0);
        let mut observed = frame(&seen, 0x28);
        assert_eq!(call(site, rbp, &mut observed, true), DONE);
        assert_eq!(observed[frame::RAX / 8], 0);
        assert_eq!(STOCK_CALLS.with(std::cell::Cell::get), 1);
    }

    #[test]
    fn keyed_admission_replays_stock_unless_exact() {
        let (_mem, rbp) = Chainmem::new(sv_core::sym!("Row180NestedSubsurfaceThirdSite6") as u32, 0);
        let d = desc(0x1c, 8, 8);
        let clear = [0u32; 4];
        let make = |key: u64, prior: u64| {
            let mut block = frame_block([0x1a8, 0, 0]);
            set(&mut block, frame::RDI, key);
            set(&mut block, frame::RSI, prior);
            set(&mut block, frame::RDX, d.as_ptr().addr() as u64);
            set(&mut block, frame::RCX, clear.as_ptr().addr() as u64);
            set(&mut block, frame::R8, 1);
            block
        };
        STOCK_CALLS.with(|c| c.set(0));
        // key zero (standalone), non-cold prior and wrong flags never reach the stock call here
        let mut block = make(0, 0);
        assert_eq!(call_keyed(sv_core::sym!("Row180PhG4KeyedSitesSite20") as u32, rbp, &mut block), STOCK);
        let mut block = make(0x0032_0032, 0x1234);
        assert_eq!(call_keyed(sv_core::sym!("Row180PhG4KeyedSitesSite20") as u32, rbp, &mut block), STOCK);
        let mut block = make(0x0032_0032, 0);
        block[(frame::STACK) / 8] = 0xa8;
        assert_eq!(call_keyed(sv_core::sym!("Row180PhG4KeyedSitesSite20") as u32, rbp, &mut block), STOCK);
        let mut block = make(0x0032_0032, 0);
        assert_eq!(call_keyed(sv_core::sym!("Row180PhG4KeyedSitesSite29") as u32, rbp + 8, &mut block), STOCK); // wrong chain
        assert_eq!(STOCK_CALLS.with(std::cell::Cell::get), 0);
        // exact arguments run stock once; a null stock result stays null and publishes nothing
        STOCK_RESULT.with(|r| r.set(0));
        let mut block = make(0x0032_0032, 0);
        assert_eq!(call_keyed(sv_core::sym!("Row180PhG4KeyedSitesSite20") as u32, rbp, &mut block), DONE);
        assert_eq!(block[frame::RAX / 8], 0);
        assert_eq!(STOCK_CALLS.with(std::cell::Cell::get), 1);
        assert_eq!(call_keyed(0x1234_5678, rbp, &mut block), REJECT);
    }

    #[test]
    fn stock_backing_follows_the_planner_node() {
        // wrapper +8 -> backing; backing +0x30 -> link; node = link - 0x18
        let mut node = vec![0u64; 16]; // node at index 0, link at index 3 (offset 0x18)
        let mut backing = vec![0u8; 0x60];
        let mut wrapper = vec![0u8; 0x20];
        let node_addr = node.as_ptr().addr();
        let link = node_addr + 0x18;
        node[3] = 2; // link word low bits == 2
        node[2] = backing.as_ptr().addr() as u64; // node + 0x10 == backing
        node[4] = 0x32 | (0x32 << 32); // +0x20 first, +0x24 last
        backing[0x10..0x12].copy_from_slice(&0x0981u16.to_le_bytes());
        backing[0x12..0x14].copy_from_slice(&5u16.to_le_bytes());
        backing[0x30..0x38].copy_from_slice(&link.to_le_bytes());
        backing[0x38..0x3a].copy_from_slice(&8u16.to_le_bytes());
        backing[0x3a..0x3c].copy_from_slice(&8u16.to_le_bytes());
        backing[0x3c..0x3e].copy_from_slice(&1u16.to_le_bytes());
        backing[0x3e] = 1;
        backing[0x3f] = 0x1c;
        backing[0x42] = 1; // stock mip count, compared since chains are admitted
        wrapper[8..16].copy_from_slice(&backing.as_ptr().addr().to_le_bytes());
        wrapper[0x13] = 0x1c;
        let recipe = recipe(desc(0x1c, 8, 8), 0x28, [0; 4]).unwrap();
        let wrapper_addr = wrapper.as_ptr().addr() & !7;
        assert_eq!(wrapper_addr, wrapper.as_ptr().addr(), "Vec<u8> alignment");
        let found = unsafe { stock_backing(wrapper_addr, 0x0032_0032, &recipe) }.unwrap();
        assert_eq!(found, backing.as_ptr().addr());
        assert!(unsafe { stock_backing(wrapper_addr, 0x0033_0033, &recipe) }.is_err());
        backing[0x3f] = 0x1d;
        assert!(unsafe { stock_backing(wrapper_addr, 0x0032_0032, &recipe) }.is_err());
    }

    /// Fake stock objects for one transient registration: returns the wrapper address.
    struct FakeStock {
        _node: Vec<u64>,
        _backing: Vec<u8>,
        wrapper: Vec<u8>,
    }

    impl FakeStock {
        fn new(key: u32, format: u8, width: u16, height: u16) -> Self {
            let mut node = vec![0u64; 16];
            let mut backing = vec![0u8; 0x60];
            let mut wrapper = vec![0u8; 0x20];
            let link = node.as_ptr().addr() + 0x18;
            node[3] = 2;
            node[2] = backing.as_ptr().addr() as u64;
            node[4] = u64::from(key & 0xffff) | (u64::from(key >> 16) << 32);
            backing[0x10..0x12].copy_from_slice(&0x0981u16.to_le_bytes());
            backing[0x12..0x14].copy_from_slice(&(key as u16 | 1).to_le_bytes());
            backing[0x30..0x38].copy_from_slice(&link.to_le_bytes());
            backing[0x38..0x3a].copy_from_slice(&width.to_le_bytes());
            backing[0x3a..0x3c].copy_from_slice(&height.to_le_bytes());
            backing[0x3c..0x3e].copy_from_slice(&1u16.to_le_bytes());
            backing[0x3e] = 1;
            backing[0x3f] = format;
            wrapper[8..16].copy_from_slice(&backing.as_ptr().addr().to_le_bytes());
            wrapper[0x13] = format;
            Self {
                _node: node,
                _backing: backing,
                wrapper,
            }
        }

        fn address(&self) -> usize {
            self.wrapper.as_ptr().addr()
        }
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
        assert_eq!(
            unsafe {
                skylinevice_create_ph_g4_nested_image(
                    sv_core::sym!("Row180NestedSubsurfaceRow180NestedSubsurfaceAnchor29"),
                    owner + 16,
                    &float,
                    0x88,
                    std::ptr::null(),
                    0,
                )
            },
            usize::MAX,
            "a second shell is a foreign owner"
        );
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
            let count = if matches!(root_slot, 0x20 | 0x40) {
                1
            } else {
                128
            };
            let r = skylinevice_create_ph_g4_nested_buffer(root_site, owner, count, stride, 0);
            assert!(valid(r) && tokens.insert(r));
            assert_eq!(
                skylinevice_create_ph_g4_nested_buffer_view(alias_site, owner, r + 1, 0),
                usize::MAX
            );
            let a = skylinevice_create_ph_g4_nested_buffer_view(alias_site, owner, r, 0);
            assert!(valid(a) && tokens.insert(a));
        }
        assert_eq!(tokens.len(), 19);
        assert_eq!(
            skylinevice_ph_g4_nested_bank_active.load(Ordering::Acquire),
            1
        );
        // cold +0x98 geometry child: exact recipe only, three distinct roots, once
        let mut shell = vec![0u8; 0x40 + 16];
        let child = ((shell.as_mut_ptr().addr() + 15) & !15) as *mut u8;
        unsafe { owner_ptr.add(0x98).cast::<*mut u8>().write(child) };
        let prepare = |args: [u32; 5], owner: *const u8| unsafe {
            skylinevice_prepare_ph_g4_nested_geometry(
                child, args[0], args[1], args[2], args[3], args[4], owner,
            )
        };
        assert_eq!(prepare([0, 8, 16, 1, 5], owner_ptr), GEOMETRY_TRAP);
        assert_eq!(
            prepare([0, 8, 16, 1, 4], (owner + 16) as *const u8),
            GEOMETRY_TRAP
        );
        assert_eq!(prepare([0, 8, 16, 1, 4], owner_ptr), GEOMETRY_READY);
        let published: [usize; 3] = unsafe { child.cast::<[usize; 3]>().read() };
        assert!(
            published.iter().all(|&t| valid(t))
                && published[0] != published[1]
                && published[1] != published[2]
        );
        assert_eq!(
            prepare([0, 8, 16, 1, 4], owner_ptr),
            GEOMETRY_TRAP,
            "reload needs retirement"
        );

        // --- keyed roots: every recipe shape the sites use, then registry publication ------
        for (format, flags) in [
            (0x1d, 0x1a8),
            (0x1c, 0x1a8),
            (0x1c, 0xa8),
            (0x22, 0x1a8),
            (0x14, 0x48),
            (0x37, 0x48),
            (0x76, 0x48),
            (0x0a, 0x28),
            (0x2a, 0x88),
            (0x39, 0x88),
            (0x3d, 0xa8),
        ] {
            let recipe = recipe(desc(format, 64, 32), flags, [0; 4])?;
            let (lease, image, views, _) = build_target(&recipe, false)?;
            assert!(image != vk::Image::null() && views.sampled.is_some());
            assert_eq!(
                views.storage.is_some(),
                flags & 0x80 != 0,
                "format {format:#x}"
            );
            assert_eq!(
                views.attachment.is_some(),
                flags & 0x60 != 0,
                "format {format:#x}"
            );
            drop(lease);
        }
        for (engine, w, h, count) in [(0x23, 128, 512, 8), (0x38, 512, 2048, 3)] {
            let mut description = desc(engine, w, h);
            description[10] = count;
            let recipe = recipe(description, 0x88, [0; 4])?;
            let (lease, _, views, bank) = build_target(&recipe, true)?;
            let bank = bank.context("missing C16 storage bank")?;
            assert_eq!(bank.count, u32::from(count));
            assert_eq!(views.storage, Some(bank.levels[0]));
            assert_ne!(bank.levels[0], bank.levels[count as usize - 1]);
            assert!(views.attachment.is_none());
            drop(lease);
        }
        let color_picker = [0x30, 2, 0x10, 0, 1, 0, 1, 0x1d, 0, 0, 1, 0, 0, 0];
        let recipe_cp = recipe_impl(color_picker, 0x28, [0; 4], true)?;
        let (lease, image, views, _) = build_target(&recipe_cp, false)?;
        assert_ne!(image, vk::Image::null());
        assert!(views.sampled.is_some() && views.attachment.is_some() && views.storage.is_none());
        drop(lease);
        let mut picker_depth = color_picker;
        picker_depth[7..9].copy_from_slice(&[0x37, 0xff]);
        let depth_cp = recipe(picker_depth, 0x48, [0; 4])?;
        assert_eq!(depth_cp.extent, recipe_cp.extent);
        assert_eq!(depth_cp.format, vk::Format::D16_UNORM);
        assert_eq!(depth_aspects(&depth_cp), (vk::ImageAspectFlags::DEPTH, vk::ImageAspectFlags::DEPTH));
        let (lease, image, views, _) = build_target(&depth_cp, false)?;
        assert_ne!(image, vk::Image::null());
        assert!(views.sampled.is_some() && views.attachment.is_some() && views.storage.is_none());
        drop(lease);
        let key = 0x0034_0033;
        let stock = FakeStock::new(key, 0x0a, 16, 16);
        let recipe0 = recipe(desc(0x0a, 16, 16), 0x28, [0; 4])?;
        publish_keyed(IMAGE, sv_core::sym!("Row180PhG4KeyedSitesSite30") as u32, 0, stock.address(), key, &recipe0)?;
        publish_keyed(IMAGE, sv_core::sym!("Row180PhG4KeyedSitesSite30") as u32, 0, stock.address(), key, &recipe0)?; // same backing: no-op
        let second = FakeStock::new(key, 0x0a, 16, 16);
        publish_keyed(IMAGE, sv_core::sym!("Row180PhG4KeyedSitesSite30") as u32, 0, second.address(), key, &recipe0)?; // retires the old one
        assert_eq!(
            PUBLISHED.lock().unwrap()[&(IMAGE, sv_core::sym!("Row180PhG4KeyedSitesSite30") as u32, 0)].generation,
            2
        );
        let bad = FakeStock::new(0x0035_0033, 0x0a, 16, 16);
        assert!(publish_keyed(IMAGE, sv_core::sym!("Row180PhG4KeyedSitesSite31") as u32, 0, bad.address(), key, &recipe0).is_err());

        c17_vulkan_lifetime()?;

        // --- typed raw buffers: root, aliases, republish, foreign shapes ------------------
        let (_mem, rbp) = Chainmem::new(sv_core::sym!("Row180PhG4C16BufferReturn02F30341") as u32, sv_core::sym!("Row180PhG4C16BufferParentReturn02F2F936") as u32);
        let mut block = frame_block([0x27, 0, 0]);
        set(&mut block, frame::RDI, 200);
        set(&mut block, frame::RSI, 4);
        set(&mut block, frame::RDX, 1);
        set(&mut block, frame::R8, 0x90);
        let rooted = |block: &mut Vec<u64>, rbp: usize, owner: usize| unsafe {
            skylinevice_ph_g4_buffer_root(IMAGE, sv_core::sym!("Row180PhG4RootSitesSite65") as u32, block.as_mut_ptr().addr(), rbp, owner)
        };
        assert_eq!(
            rooted(&mut block, rbp, 0),
            STOCK,
            "C16 needs the owner object"
        );
        assert_eq!(rooted(&mut block, rbp + 8, 0x1000), STOCK, "wrong chain");
        set(&mut block, frame::R8, 0x88);
        assert_eq!(rooted(&mut block, rbp, 0x1000), STOCK, "wrong usage");
        set(&mut block, frame::R8, 0x90);
        block[frame::STACK / 8 + 2] = 0x1234;
        assert_eq!(rooted(&mut block, rbp, 0x1000), STOCK, "warm old root");
        block[frame::STACK / 8 + 2] = 0;
        assert_eq!(
            skylinevice_ph_g4_c16_buffers_active.load(Ordering::Acquire),
            0
        );
        assert_eq!(rooted(&mut block, rbp, 0x1000), DONE);
        assert_eq!(block[frame::RAX / 8], 0);
        assert_eq!(
            skylinevice_ph_g4_c16_buffers_active.load(Ordering::Acquire),
            1
        );
        assert_eq!(buffer_root_size(IMAGE, 0x1000, sv_core::sym!("Row180PhG4RootSitesSite65") as u32), Some(800));
        assert_eq!(rooted(&mut block, rbp, 0x1000), REJECT, "republish");
        // alias: guest root null, no prior, the {0,-1,0} descriptor
        let shape: [u8; 12] = [0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0];
        let mut alias_block = frame_block([0, 0, 0]);
        set(&mut alias_block, frame::RSI, shape.as_ptr().addr() as u64);
        let alias = |block: &mut Vec<u64>, site: u32, owner: usize| unsafe {
            skylinevice_ph_g4_buffer_alias(IMAGE, site, block.as_mut_ptr().addr(), rbp, owner)
        };
        assert_eq!(
            alias(&mut alias_block, sv_core::sym!("Row180PhG4AliasSitesSite71") as u32, 0x1000),
            STOCK,
            "no root behind this alias"
        );
        assert_eq!(
            alias(&mut alias_block, sv_core::sym!("Row180PhG4AliasSitesSite70") as u32, 0x2000),
            STOCK,
            "another owner"
        );
        assert_eq!(alias(&mut alias_block, sv_core::sym!("Row180PhG4AliasSitesSite70") as u32, 0x1000), DONE);
        assert_eq!(alias(&mut alias_block, sv_core::sym!("Row180PhG4AliasSitesSite70") as u32, 0x1000), REJECT);
        set(&mut alias_block, frame::RDI, 0x5555);
        assert_eq!(
            alias(&mut alias_block, sv_core::sym!("Row180PhG4AliasSitesSite70") as u32, 0x1000),
            STOCK,
            "a stock (non-null) root"
        );
        Ok(())
    }
}
