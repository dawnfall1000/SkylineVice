//! Row 181 terrain recorder inputs. All guest addresses are retail ELF VAs.
//! Guest records remain CPU records; no console descriptor/token is dereferenced.
#![allow(dead_code)] // Installed shared readers consume these APIs in the integration batch.

use sv_vkcore::startup_default_textures::DefaultTexture as MountedTexture;
use crate::sched::archive_services;
use crate::startup_output::startup_transient_transition::TransientTexture;
use crate::startup_output::startup_transient_transition::acquire_transient_texture;
use crate::startup_prim_rawview as rawview;
use crate::startup_prim_texfamily as tex;
use crate::startup_reader_chokes::{ImageRole, NativeBinding};
use crate::startup_row181_rest::{
    AtlasLease, BcRoot, PagedImage, bc_buffer_image_copy, terrain_atlas, terrain_bc_root,
    terrain_page_table, terrain_paged_image,
};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::collections::BTreeMap;
use std::sync::{LazyLock, Arc, Mutex};

const SHIFT: usize = 0x10000;
fn shell_cell() -> usize {
    sv_core::sym!("Row181TerrainConsumersShell")
}
fn atlas() -> usize {
    sv_core::sym!("Row181RestAtlasCell")
}
fn alias_count() -> usize {
    sv_core::sym!("Row181TerrainConsumersAliasCount")
}
fn alias_vector() -> usize {
    sv_core::sym!("Row181TerrainConsumersAliasVector")
}
fn lookup_owner() -> usize {
    sv_core::sym!("Row181TerrainConsumersLookupOwner")
}
fn lookup() -> usize {
    sv_core::sym!("Row181TerrainPedRow181TerrainPedGlobal46")
}
fn table_root() -> usize {
    sv_core::sym!("Row181RestPageRootCell")
}
fn table() -> usize {
    sv_core::sym!("Row181TerrainConsumersTable")
}
fn paged_owner() -> usize {
    sv_core::sym!("Row181RestPagedOwnerCell")
}
static BC: LazyLock<[usize; 3]> = LazyLock::new(|| [sv_core::sym!("Row181TerrainConsumersBcRoot0C36BA08"), sv_core::sym!("Row181TerrainConsumersBcRoot0C36BA10"), sv_core::sym!("Row181TerrainConsumersBcRoot0C36BA18")]);
static DEFAULTS: LazyLock<[usize; 3]> = LazyLock::new(|| [sv_core::sym!("RetailDefaultBlackOpaque2dSlot"), sv_core::sym!("RetailDefaultMidRedGreenBlueOne2dSlot"), sv_core::sym!("RetailDefaultTransparentBlack2dSlot")]);
const PAGE_TEXELS: u32 = 0x108;
const PAGE_BLOCKS: u32 = PAGE_TEXELS / 4;
pub(crate) const PAGE_BYTES: u64 = PAGE_BLOCKS as u64 * PAGE_BLOCKS as u64 * 8;
fn legacy_ready() -> usize {
    sv_core::sym!("Row181TerrainConsumersLegacyReady")
}

/// Refuse the legacy five-way publication if even one member has a native
/// owner. Never publish host pointer arithmetic as a bindless index. Stock
/// fallback words and the separate 373100 phase flag remain unchanged.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_terrain_index_mode(
    image: usize,
    mode: u32,
) -> u32 {
    if image == 0 {
        return 0;
    }
    let native = match mode {
        0 => {
            let bc = BC
                .into_iter()
                .any(|va| tex::resolve_backing(image, unsafe { cell(image, va) }).is_some());
            let owner = unsafe { cell(image, paged_owner()) };
            let paged =
                owner != 0 && tex::resolve_backing(image, unsafe { read(owner + 8) }).is_some();
            let lookup = sampled(image, unsafe { cell(image, lookup()) }).is_some();
            bc || paged || lookup
        }
        1 => unsafe { default_is_native(image, DEFAULTS[0]) }, // EE70 fallback restore
        _ => false,
    };
    if !native {
        return 0;
    }
    unsafe { ((image + SHIFT + legacy_ready()) as *mut u8).write(0) };
    1
}

unsafe fn read<T: Copy>(address: usize) -> T {
    unsafe { (address as *const T).read_unaligned() }
}
unsafe fn cell(image: usize, va: usize) -> usize {
    unsafe { read(image + SHIFT + va) }
}

/// The startup cut saves identities only; each recorder resolves fresh leases.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ShellOwner {
    shell: usize,
    backing: usize,
    aliases: usize,
}
static SHELLS: Mutex<BTreeMap<usize, ShellOwner>> = Mutex::new(BTreeMap::new());

fn remember_shell(image: usize, shell: usize) -> Result<bool> {
    if image == 0 || shell == 0 || shell != unsafe { cell(image, shell_cell()) } {
        return Ok(false);
    }
    let mut shells = SHELLS
        .lock()
        .map_err(|_| anyhow::anyhow!("terrain shell registry poisoned"))?;
    shells.remove(&image);
    let backing = unsafe { cell(image, atlas()) };
    if backing == 0 || terrain_atlas(image)?.is_none() {
        return Ok(false);
    }
    // Prove the transient still exists for this exact backing, not merely this image.
    let _atlas = unsafe { acquire_transient_texture(image as *const u8, backing, 0x22) }?;
    let aliases = unsafe { cell(image, alias_vector()) };
    ensure!(
        unsafe {
            read::<[u16; 3]>(shell) == [0x528, 0x528, 1]
                && read::<u8>(shell + 6) == 1
                && read::<u8>(shell + 0x0a) == 1
                && read::<u32>(shell + 0x10) == 0
                && read::<usize>(shell + 0x18) == 0
                && read::<u8>(shell + 0x58) == 1
                && read::<u8>(shell + 0x59) == 1
                && read::<usize>(shell + 0x20) == backing
                && read::<usize>(shell + 0x28) == 0
                && read::<usize>(shell + 0x30) == 0
                && aliases != 0
                && read::<usize>(shell + 0x38) == aliases
                && read::<u32>(shell + 0x40) == 1
                && read::<u32>(image + SHIFT + alias_count()) == 1
        },
        "terrain external-root shell no longer aliases the stock atlas vector/backing"
    );
    shells.insert(
        image,
        ShellOwner {
            shell,
            backing,
            aliases,
        },
    );
    Ok(true)
}

/// Reproduce the non-index scalar stores from the interleaved DDB1..E03B
/// block. Guest bindless words are deliberately left as-is for native owners.
pub(crate) unsafe fn publish_default_scalars(image: usize) {
    unsafe fn put<T>(image: usize, va: usize, value: T) {
        unsafe { ((image + SHIFT + va) as *mut T).write_unaligned(value) }
    }
    unsafe {
        let dword = |va| read::<u32>(image + SHIFT + va);
        let f = dword(sv_core::sym!("RegularUiSkylinevicePrepareRegularUiOutputImageOperand2"));
        put(image, sv_core::sym!("Row181TerrainConsumersCell0C36F35C"), 0x4000_0000u32);
        put(image, sv_core::sym!("Row181TerrainConsumersCell0C36F360"), 0u8);
        put(image, sv_core::sym!("Row181TerrainConsumersCell0C36F364"), [0u8; 64]);
        put(image, sv_core::sym!("Row181TerrainConsumersCell0C36F4CC"), [0u8; 12]);
        put(
            image,
            sv_core::sym!("Row181TerrainConsumersCell0C36F4E0"),
            [read::<u64>(image + SHIFT + sv_core::sym!("Row181TerrainConsumersTerrainAtlasDefaultQword09AAC210")), 0],
        );
        put(image, sv_core::sym!("Row181TerrainConsumersCell0C36F4F0"), [f; 4]);
        put(image, sv_core::sym!("Row181TerrainConsumersCell0C36F500"), 0x3f80_0000u32);
        put(image, sv_core::sym!("Row181TerrainConsumersCell0C36F504"), [0u8; 16]);
        put(image, sv_core::sym!("Row181TerrainConsumersCell0C36F514"), [f, 0, 0]);
        put(
            image,
            sv_core::sym!("Row181TerrainConsumersCell0C36F520"),
            read::<[u32; 4]>(image + SHIFT + sv_core::sym!("Row181TerrainConsumersTerrainAtlasDefaultVector09AB69B0")),
        );
        put(image, sv_core::sym!("Row181TerrainConsumersTerrainAtlasScalarOwner0C36F530"), [dword(sv_core::sym!("Row181TerrainConsumersTerrainAtlasScalarOwner09C7BE34")), 0, 0, 0]);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row181_terrain_shell(image: usize, shell: usize) -> u32 {
    let status = match remember_shell(image, shell) {
        Ok(active) => u32::from(active),
        Err(err) => {
            eprintln!("[arena] terrain external-root recipe not published: {err:#}");
            2 // Diagnostic only; startup has no nonempty trap.
        }
    };
    if image == 0 || shell == 0 || shell != unsafe { cell(image, shell_cell()) } {
        return status;
    }
    if DEFAULTS
        .into_iter()
        .any(|va| unsafe { default_is_native(image, va) })
    {
        unsafe { publish_default_scalars(image) };
        return 3;
    }
    status
}

pub(crate) fn retire_shell(image: usize) -> bool {
    SHELLS
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .remove(&image)
        .is_some()
}

/// Packet grouping derived from the index publications at 0643DDB1..E03B.
/// Values are *logical* default selectors, not fabricated legacy pool indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DefaultTexture {
    A,
    B,
    C,
}
use DefaultTexture::{A, B, C};
pub(crate) const DEFAULT_F348: [DefaultTexture; 5] = [A; 5];
pub(crate) const DEFAULT_ROWS: [DefaultTexture; 4] = [A, B, A, B]; // 4 rows x 16 entries
pub(crate) const DEFAULT_F4A4: [DefaultTexture; 10] = [C, C, A, A, A, A, A, A, A, A];
pub(crate) const DEFAULT_F550: [DefaultTexture; 3] = [A, B, A];

pub(crate) enum DefaultBinding {
    Mounted(Arc<MountedTexture>),
    Texfamily(NativeBinding),
}

fn mounted_default(image: usize, backing_va: usize) -> Option<Arc<MountedTexture>> {
    archive_services::sampled_default_backing(image, backing_va as u32)
}

unsafe fn default_is_native(image: usize, va: usize) -> bool {
    let backing = unsafe { cell(image, va) };
    if backing == 0 {
        return mounted_default(image, va).is_some();
    }
    tex::resolve_backing(image, backing).is_some()
}

pub(crate) struct ShellRecipe {
    pub(crate) atlas: TransientTexture,
    pub(crate) alias: AtlasLease,
    /// A/B/C by default owner or exact registered texture backing.
    /// `None` means still stock/not published.
    pub(crate) defaults: [Option<DefaultBinding>; 3],
}

fn sampled(image: usize, record: usize) -> Option<NativeBinding> {
    let (role, view, img, range) = tex::resolve_view(image, record)?;
    if role != tex::Role::Sampled {
        return None;
    }
    Some(NativeBinding::Image {
        owner: "row181-terrain",
        role: ImageRole::Sampled,
        image: img.image,
        view,
        format: img.format,
        extent: img.extent,
        usage: img.usage,
        range,
        clear: None,
        lease: img,
    })
}

/// Checked owner lookup; the caller must supply the live retail image base.
pub(crate) unsafe fn shell_recipe(
    image: usize,
    shell: usize,
    pass: u16,
) -> Result<Option<ShellRecipe>> {
    let owner = SHELLS
        .lock()
        .map_err(|_| anyhow::anyhow!("terrain shell registry poisoned"))?
        .get(&image)
        .copied();
    let Some(owner) = owner.filter(|owner| owner.shell == shell) else {
        return Ok(None);
    };
    if unsafe { cell(image, shell_cell()) } != shell
        || unsafe { cell(image, atlas()) } != owner.backing
        || unsafe { cell(image, alias_vector()) } != owner.aliases
    {
        return Ok(None);
    }
    let Some(alias) = terrain_atlas(image)? else {
        return Ok(None);
    };
    let atlas = unsafe { acquire_transient_texture(image as *const u8, owner.backing, pass) }?;
    let defaults = DEFAULTS.map(|va| {
        if let Some(texture) = mounted_default(image, va) {
            return Some(DefaultBinding::Mounted(texture));
        }
        let backing = unsafe { cell(image, va) };
        let native = tex::resolve_backing(image, backing)?;
        let record = unsafe { read(backing + 0x28) };
        let binding = sampled(image, record)?;
        match &binding {
            NativeBinding::Image { image, .. } if *image == native.image.image => {
                Some(DefaultBinding::Texfamily(binding))
            }
            _ => None,
        }
    });
    Ok(Some(ShellRecipe {
        atlas,
        alias,
        defaults,
    }))
}

/// The broad keyed raw-view resolver must defer this exact root to the
/// terrain resolver. Comparing the publication prevents double ownership.
pub(crate) unsafe fn is_page_table_root(image: usize, root: usize) -> bool {
    image != 0 && root != 0 && root == unsafe { cell(image, table_root()) }
}

/// Descriptor-builder input. `record` is a CPU view record, not its +18 token.
/// Keep the returned lease with the recording through its submission fence.
pub(crate) unsafe fn binding(image: usize, record: usize) -> Result<Option<NativeBinding>> {
    if image == 0 || record == 0 {
        return Ok(None);
    }
    if record == unsafe { cell(image, table()) } {
        let Some(view) = rawview::acquire(image, record)? else {
            return Ok(None);
        };
        ensure!(
            view.root == unsafe { cell(image, table_root()) },
            "stale terrain page-table root"
        );
        let (range, _) =
            terrain_page_table(image)?.context("native page-table root unavailable")?;
        ensure!(
            range.buffer == view.buffer && range.offset == view.offset && range.range == view.range,
            "terrain raw alias is not the full page-table view"
        );
        return Ok(Some(NativeBinding::Buffer {
            owner: "row181-terrain-page-table",
            buffer: range.buffer,
            offset: range.offset,
            range: range.range,
            shader_offset: view.shader_offset,
            format: None,
            lease: view,
        }));
    }
    if record == unsafe { cell(image, lookup()) } {
        let Some(binding @ NativeBinding::Image { image: handle, .. }) = sampled(image, record)
        else {
            return Ok(None);
        };
        let owner = unsafe { cell(image, lookup_owner()) };
        ensure!(owner != 0, "native BA48 alias has no lookup owner");
        let backing = unsafe { read::<usize>(owner + 8) };
        ensure!(
            tex::resolve_backing(image, backing).is_some_and(|b| b.image.image == handle)
                && unsafe { read::<usize>(record + 8) } == backing,
            "native BA48 alias does not belong to BA40's backing"
        );
        return Ok(Some(binding));
    }
    // Registry proves the candidate is a live CPU record before any record/owner field reads.
    let Some(candidate @ NativeBinding::Image { image: handle, .. }) = sampled(image, record)
    else {
        return Ok(None);
    };
    for (which, va) in (*BC).into_iter().enumerate() {
        let backing = unsafe { cell(image, va) };
        if tex::resolve_backing(image, backing).is_some()
            && unsafe { read::<usize>(backing + 0x28) } == record
        {
            let root = terrain_bc_root(image, which)?.context("terrain BC backing disappeared")?;
            ensure!(
                root.image == handle,
                "terrain BC inline view belongs to a different root"
            );
            return Ok(Some(candidate));
        }
    }
    let owner = unsafe { cell(image, paged_owner()) };
    if owner != 0 {
        let backing = unsafe { read::<usize>(owner + 8) };
        // Avoid walking the mip vector for any non-terrain sampled view.
        if tex::resolve_backing(image, backing).is_some_and(|b| b.image.image == handle) {
            let paged = terrain_paged_image(image)?.context("terrain paged backing disappeared")?;
            let NativeBinding::Image { view, range, .. } = &candidate else {
                unreachable!()
            };
            if paged.mip_views.get(range.base_mip_level as usize) == Some(view) {
                let vector = unsafe { read::<usize>(owner + 0x48) };
                if vector != 0
                    && unsafe { read::<usize>(vector + 8 * range.base_mip_level as usize) }
                        == record
                {
                    return Ok(Some(candidate));
                }
            }
        }
    }
    Ok(None)
}

/// Backing-level access only, for the terrain callers of 0023F890. The caller
/// must run this *before* the stock resource-ID comparison. This operation
/// does not submit work; do not model access 0x98/0x99 as an upload.
pub(crate) unsafe fn bc_access(image: usize, backing: usize) -> Result<Option<BcRoot>> {
    if backing == 0 {
        return Ok(None);
    }
    for (which, va) in (*BC).into_iter().enumerate() {
        if backing == unsafe { cell(image, va) } {
            return terrain_bc_root(image, which);
        }
    }
    Ok(None)
}

/// Paged owner, qualified by exact shell pointer before reading its CPU fields.
pub(crate) unsafe fn paged_access(image: usize, owner: usize) -> Result<Option<PagedImage>> {
    if owner == 0 || owner != unsafe { cell(image, paged_owner()) } {
        return Ok(None);
    }
    terrain_paged_image(image)
}

/// BC1 copy of a tightly packed block rectangle into a mip. `limit` is the
/// inherited usable buffer size, not the memory allocation's padded size.
pub(crate) fn bc_copy_region(
    offset: u64,
    limit: u64,
    mip: u32,
    base: [u32; 2],
    origin: [u32; 2],
    extent: [u32; 2],
) -> Result<vk::BufferImageCopy> {
    ensure!(
        offset % 8 == 0 && base.into_iter().all(|d| d != 0) && mip < 32,
        "invalid BC1 copy offset, base extent or mip"
    );
    ensure!(
        mip <= base[0].max(base[1]).ilog2(),
        "BC1 mip exceeds the image chain"
    );
    for ((n, start), span) in base.into_iter().zip(origin).zip(extent) {
        let n = (n >> mip).max(1);
        let end = start.checked_add(span).context("BC1 box overflow")?;
        ensure!(
            span != 0 && end <= n && start % 4 == 0 && (span % 4 == 0 || end == n),
            "BC1 box cuts a block away from the image edge"
        );
    }
    let bytes = u64::from(extent[0].div_ceil(4))
        .checked_mul(u64::from(extent[1].div_ceil(4)))
        .and_then(|n| n.checked_mul(8))
        .context("BC1 block count overflow")?;
    ensure!(
        offset.checked_add(bytes).is_some_and(|end| end <= limit),
        "short BC1 buffer"
    );
    ensure!(
        extent
            .into_iter()
            .chain(origin)
            .all(|n| i32::try_from(n).is_ok()),
        "BC1 box exceeds signed coordinates"
    );
    let mut region = bc_buffer_image_copy(offset, 0, extent[0], extent[1]);
    region.image_subresource.mip_level = mip;
    region.image_offset = vk::Offset3D {
        x: origin[0] as i32,
        y: origin[1] as i32,
        z: 0,
    };
    Ok(region)
}

/// # Safety
/// The active graphics recording has the source bytes visible for transfer
/// read, transitioned this native BC root to TRANSFER_DST_OPTIMAL, and retains
/// both leases through the fence. Caller owns barriers and final layout.
pub(crate) unsafe fn record_bc_page(
    device: &Device,
    command: vk::CommandBuffer,
    buffer: vk::Buffer,
    limit: u64,
    offset: u64,
    root: &BcRoot,
    page: [u32; 2],
) -> Result<vk::BufferImageCopy> {
    ensure!(
        root.format == vk::Format::BC1_RGBA_UNORM_BLOCK && root.extent.depth == 1,
        "terrain page destination is not the native BC1 2D root"
    );
    let x = page[0]
        .checked_mul(PAGE_TEXELS)
        .context("terrain page x overflow")?;
    let y = page[1]
        .checked_mul(PAGE_TEXELS)
        .context("terrain page y overflow")?;
    let copy = bc_copy_region(
        offset,
        limit,
        0,
        [root.extent.width, root.extent.height],
        [x, y],
        [PAGE_TEXELS; 2],
    )?;
    unsafe {
        device.cmd_copy_buffer_to_image(
            command,
            buffer,
            root.image,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &[copy],
        );
    }
    Ok(copy)
}

/// The `03745721` copy expands one 66x66 atlas box of 64-bit BC1 blocks
/// into one 264x264 BC page at mip zero. Both region subresource words are 0.
pub(crate) struct AtlasPageCopy {
    pub(crate) shell: ShellRecipe,
    pub(crate) root: BcRoot,
    pub(crate) page: [u32; 2],
}

/// `return_va` is the caller return word converted back to an ELF VA by the
/// shared copy-entry shim. `dst` and `src` are checked engine region records.
pub(crate) unsafe fn decode_atlas_page_copy(
    image: usize,
    return_va: usize,
    pass: u16,
    dst: usize,
    src: usize,
) -> Result<Option<AtlasPageCopy>> {
    if return_va != sv_core::sym!("Row181TerrainConsumersTerrainAtlasPageCopyReturn03745726") || dst == 0 || src == 0 {
        return Ok(None);
    }
    let dest = unsafe { read::<usize>(dst + 8) };
    if dest != unsafe { cell(image, BC[0]) } {
        return Ok(None);
    }
    let Some(root) = (unsafe { bc_access(image, dest) })? else {
        return Ok(None);
    };
    let shell = unsafe { cell(image, shell_cell()) };
    let shell = unsafe { shell_recipe(image, shell, pass) }?
        .context("native BC copy lacks the external atlas shell")?;
    let src_bounds = unsafe { read::<[u32; 6]>(src + 0x20) };
    let [x, y, z, end_x, end_y, end_z] = unsafe { read::<[u32; 6]>(dst + 0x20) };
    ensure!(
        unsafe {
            read::<u32>(dst) == 0
                && read::<u32>(src) == 0
                && read::<usize>(src + 8) == cell(image, atlas())
                && read::<u64>(dst + 0x10) == 0
                && read::<u64>(src + 0x10) == 0
                && read::<u64>(dst + 0x18) == u64::MAX
                && read::<u64>(src + 0x18) == u64::MAX
                && read::<u32>(dst + 0x38) == 0
                && read::<u32>(src + 0x38) == 0
        } && src_bounds == [0, 0, 0, PAGE_BLOCKS, PAGE_BLOCKS, 1]
            && x % PAGE_TEXELS == 0
            && y % PAGE_TEXELS == 0
            && z == 0
            && end_z == 1
            && x.checked_add(PAGE_TEXELS) == Some(end_x)
            && y.checked_add(PAGE_TEXELS) == Some(end_y),
        "terrain atlas page records no longer match 0374567B..03745721"
    );
    // Validate before allocating scratch or recording any commands.
    bc_copy_region(
        0,
        PAGE_BYTES,
        0,
        [root.extent.width, root.extent.height],
        [x, y],
        [PAGE_TEXELS; 2],
    )?;
    Ok(Some(AtlasPageCopy {
        shell,
        root,
        page: [x / PAGE_TEXELS, y / PAGE_TEXELS],
    }))
}

/// # Safety
/// Transition the written atlas to TRANSFER_SRC_OPTIMAL and the BC root to
/// TRANSFER_DST_OPTIMAL first. The scratch range is exclusive through this
/// operation, has TRANSFER_DST|TRANSFER_SRC usage, and all three leases live
/// through submission. If reusing scratch in the same submission, order the
/// prior buffer read before this write. Source/destination images must have
/// transfer usage; this function never transitions a previously unknown layout.
pub(crate) unsafe fn record_atlas_bc_page(
    device: &Device,
    command: vk::CommandBuffer,
    scratch: vk::Buffer,
    scratch_size: u64,
    copy: &AtlasPageCopy,
) -> Result<vk::BufferImageCopy> {
    ensure!(
        scratch_size >= PAGE_BYTES,
        "terrain BC page scratch is short"
    );
    let page = copy.page;
    let root = &copy.root;
    let x = page[0]
        .checked_mul(PAGE_TEXELS)
        .context("terrain page x overflow")?;
    let y = page[1]
        .checked_mul(PAGE_TEXELS)
        .context("terrain page y overflow")?;
    bc_copy_region(
        0,
        scratch_size,
        0,
        [root.extent.width, root.extent.height],
        [x, y],
        [PAGE_TEXELS; 2],
    )?;
    let packed = vk::BufferImageCopy::default()
        .image_subresource(
            vk::ImageSubresourceLayers::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .layer_count(1),
        )
        .image_extent(vk::Extent3D {
            width: PAGE_BLOCKS,
            height: PAGE_BLOCKS,
            depth: 1,
        });
    let ready = vk::BufferMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::COPY)
        .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::COPY)
        .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(scratch)
        .size(PAGE_BYTES);
    unsafe {
        device.cmd_copy_image_to_buffer(
            command,
            copy.shell.atlas.image,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            scratch,
            &[packed],
        );
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&[ready]),
        );
        record_bc_page(device, command, scratch, scratch_size, 0, root, page)
    }
}
