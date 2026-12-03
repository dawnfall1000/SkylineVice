//! Title boundary for the TxdStore relocation callback and its eager sampled views.

use super::{
    BANK_RVA, LEASES, PRIMARY_POOL, SCRATCH_ALLOCATOR, SLOT_BYTES, SLOT_LIMIT, STREAMING_MEMORY,
    ScratchClass, ScratchReadLease,
};
use crate::startup_txd_layout::{TxdLayout, TxdSourceDesc, plan_txd_layout};
use crate::startup_txd_view::{TxdSampledView, resolve_txd_sampled_view};
use crate::startup_txd_views::{TxdDictionaryIdentity, TxdViewIdentity, create_startup_txd_view};
use crate::stream_upload::{EagerTextureDesc, EagerTextureKind, EagerTextureMip};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;

const STORE_RVA: usize = 0x0e7a_23b0;
const STORE_VTABLE_RVA: usize = 0x0a2c_9a08;
const BASE_FORMATS_RVA: usize = 0x09e9_df00;
const AUX_VTABLE_RVA: usize = 0x0a3a_8de0;
const STOCK_VIEW: usize = usize::MAX;

struct DictionaryScope {
    image: usize,
    identity: TxdDictionaryIdentity,
    spans: Vec<ScratchReadLease>,
    cpu_count: usize,
    expected: usize,
    created: usize,
    failed: bool,
}

thread_local! {
    static DICTIONARY: RefCell<Option<DictionaryScope>> = const { RefCell::new(None) };
}

impl DictionaryScope {
    fn span(&self, address: usize, len: usize, cpu: bool) -> Result<*const u8> {
        let spans = if cpu {
            &self.spans[..self.cpu_count]
        } else {
            &self.spans[self.cpu_count..]
        };
        for span in spans {
            if let Some(offset) = address.checked_sub(span.destination.as_ptr().addr())
                && offset.checked_add(len).is_some_and(|end| end <= span.bytes)
            {
                return Ok(span.destination.as_ptr().wrapping_add(offset));
            }
        }
        anyhow::bail!("TXD address {address:#x} length {len:#x} is outside its generation");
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
    ensure!(
        !image.is_null() && !node.is_null(),
        "missing TXD callback owner"
    );
    let bank = unsafe { image.add(BANK_RVA).cast::<*const u8>().read_unaligned() };
    ensure!(!bank.is_null(), "missing TXD streaming owner");
    let pool = unsafe { bank.add(PRIMARY_POOL) };
    let base = unsafe { pool.cast::<usize>().read_unaligned() };
    let stride = unsafe { pool.add(8).cast::<u32>().read_unaligned() } as usize;
    let capacity = unsafe { pool.add(0xc).cast::<u32>().read_unaligned() } as usize;
    let displacement = node
        .addr()
        .checked_sub(base)
        .context("invalid TXD worker node")?;
    ensure!(
        base != 0
            && stride == SLOT_BYTES
            && capacity <= SLOT_LIMIT
            && displacement.is_multiple_of(SLOT_BYTES)
            && displacement / SLOT_BYTES < capacity,
        "TXD callback node is outside the current worker pool"
    );
    let data = unsafe { node.cast::<[u8; SLOT_BYTES]>().read_unaligned() };
    let cpu_count = data[8] as usize;
    let gpu_count = data[9] as usize;
    if gpu_count == 0 {
        return Ok(None);
    }
    ensure!(
        store.addr() == image.addr() + STORE_RVA
            && unsafe { store.cast::<usize>().read_unaligned() } == image.addr() + STORE_VTABLE_RVA,
        "untranslated class-6 store"
    );
    ensure!(
        cpu_count != 0 && cpu_count + gpu_count <= 4 && half(&data, 0xa) == 0,
        "unsupported TXD relocation span counts"
    );
    ensure!(!descriptor.is_null(), "missing TXD relocation descriptor");
    let relocation = unsafe { descriptor.cast::<*const u8>().read_unaligned() };
    ensure!(!relocation.is_null(), "missing TXD relocation rows");
    // 08AE5487..5503 copies these counts, root and rows from node+8
    // before 08BFA51A takes them as the original store's relocation input.
    let len = 0x10 + (cpu_count + gpu_count) * 0x18;
    ensure!(
        unsafe { std::slice::from_raw_parts(relocation, len) } == &data[8..8 + len],
        "TXD relocation rows differ from their worker node"
    );

    let object = NonZeroUsize::new(word(&data, 0x10)).context("missing TXD dictionary root")?;
    let stream_id = dword(&data, 0);
    let callback_order = word(&data, 0x98) as u64;
    let allocator = unsafe { bank.add(SCRATCH_ALLOCATOR) }.addr();
    let mut leases = LEASES
        .lock()
        .map_err(|_| anyhow::anyhow!("TXD scratch registry poisoned"))?;
    let mut memory = STREAMING_MEMORY
        .lock()
        .map_err(|_| anyhow::anyhow!("TXD scratch memory poisoned"))?;
    let memory = memory.owner_mut().context("missing TXD scratch memory")?;
    let mut order = None;
    let mut checked = Vec::with_capacity(cpu_count + gpu_count);
    for index in 0..cpu_count + gpu_count {
        let row = 0x18 + index * 0x18;
        let region = word(&data, row) as u64;
        let base = word(&data, row + 8);
        let bytes = word(&data, row + 16);
        let class = if index < cpu_count {
            ScratchClass::Cpu
        } else {
            ScratchClass::ResourceStaging
        };
        let lease = leases
            .live
            .get(&base)
            .context("TXD source lease unavailable")?;
        ensure!(
            !lease.read_pinned
                && class.regions().contains(&region)
                && lease.region == region
                && lease.owner == allocator
                && lease.segment.node == node.addr()
                && lease.segment.stream_id == stream_id
                && lease.segment.address == base
                && lease.segment.order <= callback_order
                && *order.get_or_insert(lease.segment.order) == lease.segment.order
                && bytes != 0
                && bytes as u64 == lease.logical_bytes
                && bytes as u64 <= lease.reservation.requested_bytes
                && !checked.iter().any(|&(address, _, _, _)| address == base),
            "TXD source lease does not match the current relocation generation"
        );
        let backing = memory
            .cpu_bytes(lease.reservation.id)
            .map_err(|error| anyhow::anyhow!("TXD mapping is unavailable: {error:?}"))?;
        ensure!(
            backing.as_ptr().addr() == base && backing.len() >= bytes,
            "TXD mapping changed"
        );
        // Construct the address from the owning mapping, without borrowing its
        // contents across the subsequent title relocation calls.
        let destination = NonNull::new(backing.as_ptr().cast_mut()).context("null TXD mapping")?;
        checked.push((base, lease.reservation, destination, bytes));
    }
    let expected = checked[..cpu_count]
        .iter()
        .find_map(|&(base, _, destination, bytes)| {
            let offset = object.get().checked_sub(base)?;
            if offset.checked_add(0x3a)? > bytes {
                return None;
            }
            let field = unsafe { destination.as_ptr().add(offset + 0x38) };
            Some(unsafe { field.cast::<u16>().read_unaligned() } as usize)
        })
        .context("TXD dictionary root is outside CPU spans")?;
    ensure!(expected != 0, "empty class-6 TXD dictionary");
    let identity = TxdDictionaryIdentity {
        object,
        stream_id,
        order: order.context("missing TXD allocation generation")?,
    };
    // No failure after marking a pin. Drop the completed scope outside the
    // registry lock so each ScratchReadLease can clear its reservation pin.
    let mut spans = Vec::with_capacity(checked.len());
    for (base, reservation, destination, bytes) in checked {
        leases.live.get_mut(&base).unwrap().read_pinned = true;
        spans.push(ScratchReadLease {
            base,
            reservation,
            destination,
            bytes,
        });
    }
    Ok(Some(DictionaryScope {
        image: image.addr(),
        identity,
        spans,
        cpu_count,
        expected,
        created: 0,
        failed: false,
    }))
}

/// Enter only around the completed worker relocation call at ELF 08AE5506.
/// 1 admits a native TXD scope, 0 leaves CPU-only descriptors stock, and
/// -1 stops unsupported, unfinished or mismatched class-6 descriptors.
///
/// # Safety
/// The byte-checked bridge passes the live image, RDI, R15 and RDX. Stock
/// ordering must place the callback after the completed mounted-read receipt.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_begin_startup_txd_views(
    image: *const u8,
    store: *const u8,
    node: *const u8,
    descriptor: *const u8,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        DICTIONARY.with_borrow_mut(|current| {
            ensure!(current.is_none(), "nested TXD relocation callback");
            let scope = unsafe { open_dictionary(image, store, node, descriptor) }?;
            let active = scope.is_some();
            *current = scope;
            Ok::<_, anyhow::Error>(i32::from(active))
        })
    }));
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            eprintln!("SkylineVice TXD scope: {error:#}");
            -1
        }
        Err(_) => -1,
    }
}

/// Leave the scope after the original store callback and before its result
/// is published. A failed or incomplete generation cannot proceed.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_finish_startup_txd_views() -> i32 {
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

fn recipe(scope: &DictionaryScope, image: *const u8, texture: &[u8; 0x60]) -> Result<Recipe> {
    ensure!(image.addr() == scope.image, "TXD image owner changed");
    // Flags restrict the stock geometry call to retaining supplied backing.
    // +0x41 == 0 is the witnessed non-MSAA, no override path.
    ensure!(
        texture[0x41] == 0 && texture[0x10] & 4 == 0,
        "unsupported TXD backing flags"
    );
    let engine_format = texture[0x3f];
    let sampled = resolve_txd_sampled_view(engine_format, half(texture, 0xe), half(texture, 0x4c))?;
    // The pinned stock base lookup at 01BCC554 uses this immutable table.
    // The sampled mapper has already bounded the engine format.
    let base_format = unsafe {
        image
            .add(BASE_FORMATS_RVA + 8 * usize::from(engine_format - 2))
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
#[unsafe(no_mangle)]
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
        word(&aux, 0) == scope.image + AUX_VTABLE_RVA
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
#[unsafe(no_mangle)]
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
