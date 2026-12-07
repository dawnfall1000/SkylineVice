//! Title boundary for the TxdStore relocation callback and its eager sampled views.

use sv_stream_bridge::startup_stream_scratch::{ScratchReadLease, startup_allocation_store::pin_allocation_store};
use sv_stream_bridge::startup_stream_scratch::startup_txd_pins::{PinnedDictionary, pin_dictionary};
use sv_stream_bridge::startup_txd_layout::{TxdLayout, TxdSourceDesc, plan_txd_layout};
use crate::startup_txd_view::{TxdSampledView, resolve_txd_sampled_view};
use crate::startup_txd_views::{TxdDictionaryIdentity, TxdViewIdentity, create_startup_txd_view};
use sv_stream_bridge::stream_upload::{EagerTextureDesc, EagerTextureKind, EagerTextureMip};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};

static BASE_FORMATS_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RenderConfigurationFormatMap") + 0x10000);
static AUX_VTABLE_RVA: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTextureSampledAuxiliaryVtable") + 0x10000);
const STOCK_VIEW: usize = usize::MAX;

struct DictionaryScope {
    image: usize,
    identity: TxdDictionaryIdentity,
    pins: PinnedDictionary,
    expected: usize,
    created: usize,
    failed: bool,
}

thread_local! {
    static DICTIONARY: RefCell<Option<DictionaryScope>> = const { RefCell::new(None) };
    static PLAIN_ALLOCATION: RefCell<Option<ScratchReadLease>> = const { RefCell::new(None) };
}

impl DictionaryScope {
    fn span(&self, address: usize, len: usize, cpu: bool) -> Result<*const u8> {
        self.pins.span(address, len, cpu)
    }

    fn cpu_record<const N: usize>(&self, address: usize) -> Result<[u8; N]> {
        let record = self.span(address, N, true)?;
        // Stock mutates these pinned records between calls. Copy metadata
        // inside this call and never retain a Rust slice over the CPU objects.
        Ok(unsafe { record.cast::<[u8; N]>().read_unaligned() })
    }

    fn texture(&self, address: usize) -> Result<[u8; 0x60]> {
        let root = self.cpu_record::<0x3a>(self.identity.object.get())?;
        let members = word(&root, 0x30);
        ensure!(
            half(&root, 0x38) as usize == self.expected,
            "TXD member count changed"
        );
        let entries = self.span(members, self.expected * 8, true)?;
        let is_member = (0..self.expected).any(|index| {
            // 08BFA63F relocates the current entry before calling the leaf
            // constructor. Later entries may still be serialized addresses.
            unsafe { entries.add(index * 8).cast::<usize>().read_unaligned() == address }
        });
        ensure!(is_member, "texture is outside the current TXD dictionary");
        self.cpu_record(address)
    }
}

fn half(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

fn dword(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn word(bytes: &[u8], offset: usize) -> usize {
    usize::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

unsafe fn open_dictionary(
    image: *const u8,
    store: *const u8,
    node: *const u8,
    descriptor: *const u8,
) -> Result<Option<DictionaryScope>> {
    let Some(pins) = (unsafe { pin_dictionary(image, store, node, descriptor) })? else {
        return Ok(None);
    };
    let identity = TxdDictionaryIdentity {
        object: pins.object,
        stream_id: pins.stream_id,
        order: pins.order,
    };
    Ok(Some(DictionaryScope {
        image: image.addr(),
        identity,
        expected: pins.expected,
        pins,
        created: 0,
        failed: false,
    }))
}

/// Enter only around the completed worker relocation call at ELF 08AE5506.
/// 1 admits a native relocation scope, 0 leaves CPU-only descriptors stock,
/// and -1 stops unsupported, unfinished or mismatched class-6 descriptors.
///
/// # Safety
/// The byte-checked bridge passes the live image, RDI, R15 and RDX. Stock
/// ordering must place the callback after the completed mounted-read receipt.
pub unsafe extern "sysv64" fn skylinevice_begin_startup_txd_views(
    image: *const u8,
    store: *const u8,
    node: *const u8,
    descriptor: *const u8,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        DICTIONARY.with_borrow_mut(|current| {
            ensure!(
                current.is_none() && PLAIN_ALLOCATION.with_borrow(Option::is_none),
                "nested streaming relocation callback"
            );
            if let Some(pin) = unsafe { pin_allocation_store(image, store, node, descriptor) }? {
                PLAIN_ALLOCATION.with_borrow_mut(|current| *current = Some(pin));
                return Ok(1);
            }
            let scope = unsafe { open_dictionary(image, store, node, descriptor) }?;
            let active = scope.is_some();
            *current = scope;
            Ok::<_, anyhow::Error>(i32::from(active))
        })
    }));
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            sv_core::startup_guard_log::log_now(&format!("SkylineVice streaming relocation scope: {error:#}"));
            -1
        }
        Err(_) => -1,
    }
}

/// Leave the scope after the original store callback and before its result
/// is published. A failed or incomplete generation cannot proceed.
pub extern "sysv64" fn skylinevice_finish_startup_txd_views() -> i32 {
    if let Some(pin) = PLAIN_ALLOCATION.with_borrow_mut(Option::take) {
        drop(pin);
        return 1;
    }
    let Some(scope) = DICTIONARY.with_borrow_mut(Option::take) else {
        return 0;
    };
    if scope.failed || scope.created != scope.expected {
        eprintln!(
            "SkylineVice TXD {:#x} generation {} created {} of {} views",
            scope.identity.stream_id, scope.identity.order, scope.created, scope.expected
        );
        return -1;
    }
    1
}

struct Recipe {
    sampled: TxdSampledView,
    layout: TxdLayout,
    kind: u8,
    footprint: usize,
    source: *const u8,
}

/// Stock relocation predicate at 00AC3A03 and 00AC3A2A..4D. A texture
/// selecting this arm needs a generation-owned writer/reader/retirement
/// contract, not the sampled-view uploader below.
fn needs_txd_state_record(flags: u16) -> bool {
    flags & 0x00e0 != 0
        || ((flags & flags.wrapping_sub(1)) != 0
            && flags & 0x0200 == 0
            && u32::from(flags & 0xfd17).wrapping_sub(3) <= 0xffff_fffd)
}

fn recipe(scope: &DictionaryScope, image: *const u8, texture: &[u8; 0x60]) -> Result<Recipe> {
    ensure!(image.addr() == scope.image, "TXD image owner changed");
    let flags = half(texture, 0xe);
    ensure!(
        !needs_txd_state_record(flags),
        "TXD flags {flags:#x} select an unserved generation-owned state record"
    );
    // Flags restrict the stock geometry call to retaining supplied backing.
    // +0x41 == 0 is the witnessed non-MSAA, no override path.
    ensure!(
        texture[0x41] == 0 && texture[0x10] & 4 == 0,
        "unsupported TXD backing flags"
    );
    let engine_format = texture[0x3f];
    let sampled = resolve_txd_sampled_view(engine_format, flags, half(texture, 0x4c))?;
    // The pinned stock base lookup at 01BCC554 uses this immutable table.
    // The sampled mapper has already bounded the engine format.
    let base_format = unsafe {
        image
            .add((*BASE_FORMATS_RVA) + 8 * usize::from(engine_format - 2))
            .cast::<u32>()
            .read_unaligned()
    };
    let kind = texture[0x3e];
    let footprint = (dword(texture, 8) as usize)
        .checked_mul(usize::from(half(texture, 0xc) & 0x0fff))
        .context("TXD backing footprint overflow")?;
    let layout = plan_txd_layout(TxdSourceDesc {
        kind,
        hw_format: u8::try_from(base_format)?,
        tile_mode: texture[0x40],
        width: u32::from(half(texture, 0x38)),
        height: u32::from(half(texture, 0x3a)),
        depth_or_layers: u32::from(half(texture, 0x3c)),
        mip_levels: u32::from(texture[0x42]),
        footprint,
    })
    .map_err(anyhow::Error::msg)?;
    let source = scope.span(word(texture, 0x18), layout.source_bytes, false)?;
    Ok(Recipe {
        sampled,
        layout,
        kind,
        footprint,
        source,
    })
}

/// Gate the stock CPU geometry/backing call at ELF 00AC41E4. Return 1 to
/// execute the original call only on the borrowed backing arm, 0 outside
/// the scope, or -1 to stop before the title can take an unported arm.
///
/// # Safety
/// The bridge supplies the genuine texture and stock stack request.
pub unsafe extern "sysv64" fn skylinevice_check_startup_txd_backing(
    image: *const u8,
    texture: *const u8,
    request: *const u8,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        DICTIONARY.with_borrow_mut(|current| {
            let Some(scope) = current.as_mut() else {
                return Ok(0);
            };
            let checked = (|| {
                let texture = scope.texture(texture.addr())?;
                let recipe = recipe(scope, image, &texture)?;
                ensure!(!request.is_null(), "missing TXD backing request");
                let request = unsafe { request.cast::<[u8; 0x25]>().read_unaligned() };
                ensure!(
                    word(&request, 0) == 0
                        && word(&request, 8) == 0
                        && word(&request, 0x10) == recipe.source.addr()
                        && word(&request, 0x18) == recipe.footprint
                        && dword(&request, 0x20) == 0
                        && request[0x24] == 0,
                    "unsupported TXD backing request"
                );
                Ok::<_, anyhow::Error>(1)
            })();
            scope.failed |= checked.is_err();
            checked
        })
    }));
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice TXD backing: {error:#}");
            -1
        }
        Err(_) => -1,
    }
}

unsafe fn create(
    scope: &DictionaryScope,
    image: *const u8,
    texture: *const u8,
    request: *const u8,
) -> Result<usize> {
    ensure!(
        !scope.failed && scope.created < scope.expected,
        "TXD generation is closed"
    );
    let fields = scope.texture(texture.addr())?;
    let Recipe {
        sampled,
        layout,
        kind,
        source,
        ..
    } = recipe(scope, image, &fields)?;
    ensure!(!request.is_null(), "missing TXD sampled request");
    let request = unsafe { request.cast::<[u8; 0x1c]>().read_unaligned() };
    let mip_levels = layout.mips.len() as u32;
    let stock_layers = match kind {
        2 => layout.array_layers / 6,
        _ => layout.array_layers,
    };
    ensure!(
        dword(&request, 0) == 2
            && dword(&request, 4) == 0
            && dword(&request, 8) == mip_levels
            && dword(&request, 0xc) == 0
            && dword(&request, 0x10) == stock_layers
            && dword(&request, 0x14) == 0
            && request[0x18..0x1c] == [0, 0, fields[0x3f], 0],
        "TXD sampled request is not the normalized full default"
    );
    let auxiliary = NonZeroUsize::new(word(&fields, 0x28)).context("missing TXD auxiliary")?;
    let aux = scope.cpu_record::<0x20>(auxiliary.get())?;
    ensure!(
        word(&aux, 0) == scope.image + (*AUX_VTABLE_RVA)
            && word(&aux, 8) == texture.addr()
            && word(&aux, 0x18) == 0,
        "TXD auxiliary is not the stock uncommitted sampled view"
    );
    let texture = NonZeroUsize::new(texture.addr()).context("null TXD texture")?;
    let identity = TxdViewIdentity {
        dictionary: scope.identity,
        texture,
        auxiliary,
    };

    let kind = match (kind, layout.array_layers) {
        (1, 1) => EagerTextureKind::D2,
        (1, _) => EagerTextureKind::D2Array,
        (2, 6) => EagerTextureKind::Cube,
        (2, _) => EagerTextureKind::CubeArray,
        (3, _) => EagerTextureKind::D3,
        _ => anyhow::bail!("unsupported TXD image kind"),
    };
    let extent = |[width, height, depth]: [u32; 3]| vk::Extent3D {
        width,
        height,
        depth,
    };
    let image = EagerTextureDesc {
        format: sampled.format,
        components: sampled.components,
        kind,
        extent: extent(layout.mips[0].extent),
        array_layers: layout.array_layers,
        mip_levels,
    };
    let range = vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(image.mip_levels)
        .layer_count(image.array_layers);

    // The completed class-6 reservation stays pinned throughout detiling.
    // The active Vulkan uploader copies the tight bytes into owned staging.
    let source = unsafe { std::slice::from_raw_parts(source, layout.source_bytes) };
    let mut storage = Vec::with_capacity(layout.mips.len());
    let mut total = 0usize;
    for (level, mip) in layout.mips.iter().enumerate() {
        let len = mip
            .tight_layer_bytes
            .checked_mul(image.array_layers as usize)
            .context("TXD tight mip size overflow")?;
        total = total
            .checked_add(len)
            .context("TXD packed mip size overflow")?;
        ensure!(
            total <= source.len(),
            "TXD tight data exceeds its stock source footprint"
        );
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(len)?;
        bytes.resize(len, 0);
        layout
            .detile_mip(source, level as u32, 0, image.array_layers, &mut bytes)
            .map_err(anyhow::Error::msg)?;
        storage.push(bytes);
    }
    let mips: Vec<_> = layout
        .mips
        .iter()
        .zip(&storage)
        .map(|(mip, bytes)| EagerTextureMip {
            extent: extent(mip.extent),
            bytes,
        })
        .collect();
    Ok(create_startup_txd_view(identity, image, range, &mips)?
        .0
        .get())
}

/// Replace the eager sampled creation call at ELF 00AC428B. Zero selects
/// the original failure at 00AC4298; the stock caller stores a real native
/// token on success. MAX means this call was outside a checked TXD scope.
///
/// # Safety
/// The checked call supplies the current image, relocated title texture,
/// and the stock normalized stack request (original RDI and RSI).
pub unsafe extern "sysv64" fn skylinevice_create_startup_txd_view(
    image: *const u8,
    texture: *const u8,
    request: *const u8,
) -> usize {
    let result = catch_unwind(AssertUnwindSafe(|| {
        DICTIONARY.with_borrow_mut(|current| {
            let Some(scope) = current.as_mut() else {
                return Ok(STOCK_VIEW);
            };
            let token = unsafe { create(scope, image, texture, request) };
            if token.is_ok() {
                scope.created += 1;
            } else {
                scope.failed = true;
            }
            token
        })
    }));
    match result {
        Ok(Ok(token)) => token,
        Ok(Err(error)) => {
            eprintln!("SkylineVice TXD view for {texture:p}: {error:#}");
            0
        }
        Err(_) => 0,
    }
}
