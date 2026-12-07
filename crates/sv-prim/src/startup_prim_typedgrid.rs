//! Native buffer/range owner for the engine geometry at retail ELF 025D58D0.
//! No retail call site is admitted until its guest readers and teardown are lowered.

use crate::device_service::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, LazyLock, Mutex},
};

#[path = "startup_prim_ambient_shell.rs"]
mod ambient_shell;
pub use ambient_shell::retire as retire_ambient_shell;

const SHIFT: usize = 0x10000;
static ROOT: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("CreateRetailTypedDisplayGridBuffer") as u32);
static RAW: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("PrimRawviewRaw") as u32);
static SAMPLED: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("CreateRetailBufferSampledViewAlias") as u32);
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Geometry {
    pub count: u32,
    pub stride: u32,
    pub flags: u16,
    pub kind: u8,
    pub mode: u8,
    pub selector: u8,
}

impl Geometry {
    fn byte_len(self) -> Result<u64> {
        ensure!(
            self.count != 0 && (1..=0xfff).contains(&self.stride),
            "invalid grid geometry"
        );
        // Stock multiplies these in 32 bits. Do not silently use its wrapped size.
        Ok(u64::from(
            self.count
                .checked_mul(self.stride)
                .context("grid byte product overflows stock width")?,
        ))
    }
}

// Verified format/bit-width subset from 09E8DF00 and 09E8DC40 (row252-formats.tsv).
// 00, 27 and 2D are NOT Vulkan formats. 27/2D inherit authored stride here.
fn format(code: u8) -> Result<Option<(vk::Format, u32)>> {
    use vk::Format as F;
    Ok(Some(match code {
        0 | 0x27 | 0x2d => return Ok(None),
        0x03 => (F::R32G32B32A32_UINT, 16),
        0x0a => (F::R16G16B16A16_SFLOAT, 8),
        0x0c => (F::R16G16B16A16_UINT, 8),
        0x1e => (F::R8G8B8A8_UINT, 4),
        0x24 => (F::R16G16_UINT, 4),
        0x29 => (F::R32_SFLOAT, 4),
        0x2a => (F::R32_UINT, 4),
        0x2b => (F::R32_SINT, 4),
        _ => bail!("unverified grid format {code:#x}"),
    }))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewKind {
    Raw,
    Sampled,
}

fn check_format(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    format: vk::Format,
    kind: ViewKind,
) -> Result<()> {
    let features =
        unsafe { instance.get_physical_device_format_properties(physical, format) }.buffer_features;
    let needed = match kind {
        ViewKind::Raw => vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER,
        ViewKind::Sampled => vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER,
    };
    // Conservative format admission only. The allocated resource and the binding
    // below remain storage-buffer ranges; this does not create texel descriptors.
    ensure!(
        features.contains(needed),
        "grid format {format:?} lacks {needed:?}"
    );
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct Recipe {
    pub first: u32,
    pub count: u32,
    pub selector: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Range {
    pub offset: u64,
    pub bytes: u64,
    pub format: Option<vk::Format>,
    pub stride: u32,
    pub kind: ViewKind,
}

fn resolve(geometry: Geometry, mut recipe: Recipe, kind: ViewKind) -> Result<(Recipe, Range)> {
    let total = geometry.byte_len()?;
    let selected = if recipe.selector == 0 {
        format(geometry.selector)?
    } else {
        ensure!(
            !matches!(geometry.selector, 0x13 | 0x27 | 0x2c | 0x2d),
            "explicit selector under special raw root"
        );
        Some(format(u8::try_from(recipe.selector)?)?.context("explicit untyped selector")?)
    };
    let width = if recipe.selector == 0 {
        geometry.stride
    } else {
        selected.unwrap().1
    };
    let cells = u32::try_from(total / u64::from(width))?;
    ensure!(cells != 0, "grid view has no full element");
    if u64::from(width.wrapping_mul(recipe.first)) >= total {
        recipe.first = cells - 1;
    }
    if u64::from(width.wrapping_mul(recipe.first.wrapping_add(recipe.count))) > total {
        recipe.count = cells - recipe.first;
    }
    ensure!(
        recipe.first < cells && recipe.count != 0 && recipe.count <= cells - recipe.first,
        "empty or wrapped grid view"
    );
    Ok((
        recipe,
        Range {
            offset: u64::from(recipe.first) * u64::from(width),
            bytes: u64::from(recipe.count) * u64::from(width),
            format: selected.map(|f| f.0),
            stride: width,
            kind,
        },
    ))
}

struct Backing {
    buffer: OwnedBuffer,
    usage: vk::BufferUsageFlags,
    geometry: Geometry,
    alignment: u64,
    inline: Option<Range>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    pub image: usize,
    pub elf: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub cell: Cell,
    pub generation: u64,
}

/// Logical access identity and element span, captured with the same binding
/// lease. Use the root identity to correlate hazards across alias and inline
/// views; publication identity distinguishes the two views. Neither is a
/// legacy descriptor-table index or a title context-slot generation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccessSpan {
    pub publication: Identity,
    pub root: Identity,
    pub first: u64,
    pub count: u64,
}

pub struct Binding {
    backing: Arc<Backing>,
    publication: Identity,
    root: Identity,
    pub range: Range,
}

impl Binding {
    pub fn access(&self) -> AccessSpan {
        let stride = u64::from(self.range.stride);
        AccessSpan {
            publication: self.publication,
            root: self.root,
            first: self.range.offset / stride,
            count: self.range.bytes / stride,
        }
    }

    pub fn retain_for_recording(
        &self,
        commands: &mut sv_frame::startup_frame_commands::FrameCommands,
        frame: sv_frame::startup_frame_commands::FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.backing.clone())
    }

    pub fn buffer_size_and_usage(&self) -> (u64, vk::BufferUsageFlags) {
        (
            u64::from(self.backing.geometry.count) * u64::from(self.backing.geometry.stride),
            self.backing.usage,
        )
    }
    pub fn geometry(&self) -> Geometry {
        self.backing.geometry
    }
    pub fn descriptor(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.backing.buffer.handle())
            .offset(self.range.offset)
            .range(self.range.bytes)
    }
    /// Keep this lease in the frame's GPU-retirement set until last use, not
    /// merely until the title releases the alias or root cell.
    pub fn into_frame_lease(self) -> Arc<dyn std::any::Any + Send + Sync> {
        self.backing
    }
}

struct Root {
    id: Identity,
    backing: Arc<Backing>,
}
struct Alias {
    id: Identity,
    root: Identity,
    range: Range,
}

#[derive(Default)]
pub struct Bank {
    roots: BTreeMap<Cell, Root>,
    aliases: BTreeMap<Cell, Alias>,
    epoch: u64,
    direct_images: BTreeSet<usize>,
    indirect_images: BTreeSet<usize>,
    shells: BTreeMap<(usize, usize), Identity>, // (image, stock root record)
}

impl Bank {
    fn generation(&mut self, cell: Cell) -> Result<Identity> {
        ensure!(
            !self.roots.contains_key(&cell) && !self.aliases.contains_key(&cell),
            "grid owner cell is busy"
        );
        self.epoch = self
            .epoch
            .checked_add(1)
            .context("grid generation exhausted")?;
        Ok(Identity {
            cell,
            generation: self.epoch,
        })
    }

    pub unsafe fn create(
        &mut self,
        cell: Cell,
        geometry: Geometry,
        source: Option<&[u8]>,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
    ) -> Result<Identity> {
        unsafe {
            self.create_with_indirect(cell, geometry, source, instance, physical, device, false)
        }
    }

    unsafe fn create_with_indirect(
        &mut self,
        cell: Cell,
        geometry: Geometry,
        source: Option<&[u8]>,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
        indirect: bool,
    ) -> Result<Identity> {
        let bytes = geometry.byte_len()?;
        let mut usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::TRANSFER_SRC
            | vk::BufferUsageFlags::TRANSFER_DST;
        if indirect {
            ensure!(
                cell.elf == direct_args_root_site() && geometry == ARGS_GEOMETRY && source.is_none(),
                "indirect usage is reserved for the exact ambient args admission"
            );
            // DispatchIndirect itself needs no optional draw-indirect feature.
            // The producer/consumer barrier for this arm uses core synchronization2.
            let mut sync2 = vk::PhysicalDeviceSynchronization2Features::default();
            let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut sync2);
            unsafe { instance.get_physical_device_features2(physical, &mut features) };
            ensure!(
                sync2.synchronization2 == vk::TRUE,
                "ambient args need synchronization2"
            );
            let mut maintenance = vk::PhysicalDeviceMaintenance4Properties::default();
            let mut properties =
                vk::PhysicalDeviceProperties2::default().push_next(&mut maintenance);
            unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
            let limits = properties.properties.limits;
            ensure!(
                properties.properties.api_version >= vk::API_VERSION_1_3
                    && bytes <= maintenance.max_buffer_size
                    && limits.max_compute_work_group_invocations >= 64
                    && limits.max_compute_work_group_size[0] >= 8
                    && limits.max_compute_work_group_size[1] >= 8
                    && limits.max_compute_work_group_count.iter().all(|&n| n >= 1),
                "ambient args exceed native buffer/compute capabilities"
            );
            usage |= vk::BufferUsageFlags::INDIRECT_BUFFER;
        }
        ensure!(
            geometry.kind == 1
                && geometry.mode == 0
                && matches!(geometry.flags, 0x80 | 0x88 | 0x90 | 0x98),
            "unsupported engine grid route {geometry:?}"
        );
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            bytes <= u64::from(limits.max_storage_buffer_range),
            "grid exceeds maxStorageBufferRange"
        );
        if let Some((vk_format, width)) = format(geometry.selector)? {
            ensure!(
                width <= geometry.stride,
                "grid format wider than authored stride"
            );
            check_format(instance, physical, vk_format, ViewKind::Raw)?;
        }
        let inline = if geometry.flags & 8 != 0 {
            let range = resolve(
                geometry,
                Recipe {
                    first: 0,
                    count: u32::MAX,
                    selector: 0,
                },
                ViewKind::Sampled,
            )?
            .1;
            if let Some(f) = range.format {
                check_format(instance, physical, f, range.kind)?;
            }
            Some(range)
        } else {
            None
        };
        if let Some(src) = source {
            ensure!(src.len() as u64 <= bytes, "grid seed exceeds backing");
        }
        let id = self.generation(cell)?;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let location = if source.is_some() {
            vk::MemoryPropertyFlags::HOST_VISIBLE
        } else {
            vk::MemoryPropertyFlags::DEVICE_LOCAL
        };
        let mut buffer = unsafe { OwnedBuffer::allocate(device, &memory, bytes, usage, location)? };
        if let Some(src) = source {
            unsafe { buffer.write_prefix(src)? };
        }
        self.roots.insert(
            cell,
            Root {
                id,
                backing: Arc::new(Backing {
                    buffer,
                    usage,
                    geometry,
                    alignment: limits.min_storage_buffer_offset_alignment.max(1),
                    inline,
                }),
            },
        );
        Ok(id)
    }

    pub fn alias(
        &mut self,
        root: Identity,
        cell: Cell,
        recipe: Recipe,
        kind: ViewKind,
        instance: &Instance,
        physical: vk::PhysicalDevice,
    ) -> Result<(Identity, Recipe)> {
        ensure!(root.cell.image == cell.image, "cross-image grid alias");
        let backing = self
            .roots
            .get(&root.cell)
            .filter(|r| r.id == root)
            .context("missing grid generation")?;
        let (recipe, range) = resolve(backing.backing.geometry, recipe, kind)?;
        ensure!(
            range.offset % backing.backing.alignment == 0,
            "grid alias requires lowering an unaligned byte offset in the shader"
        );
        if let Some(f) = range.format {
            check_format(instance, physical, f, kind)?;
        }
        let id = self.generation(cell)?;
        self.aliases.insert(cell, Alias { id, root, range });
        Ok((id, recipe))
    }

    pub fn identity(&self, cell: Cell) -> Option<Identity> {
        self.roots
            .get(&cell)
            .map(|p| p.id)
            .or_else(|| self.aliases.get(&cell).map(|p| p.id))
    }

    pub fn lookup(&self, id: Identity) -> Option<Binding> {
        if let Some(root) = self.roots.get(&id.cell).filter(|r| r.id == id) {
            let range = root.backing.inline.or_else(|| {
                resolve(
                    root.backing.geometry,
                    Recipe {
                        first: 0,
                        count: u32::MAX,
                        selector: 0,
                    },
                    ViewKind::Raw,
                )
                .ok()
                .map(|(_, r)| r)
            })?;
            return Some(Binding {
                backing: root.backing.clone(),
                publication: root.id,
                root: root.id,
                range,
            });
        }
        let alias = self.aliases.get(&id.cell).filter(|r| r.id == id)?;
        let root = self
            .roots
            .get(&alias.root.cell)
            .filter(|r| r.id == alias.root)?;
        Some(Binding {
            backing: root.backing.clone(),
            publication: alias.id,
            root: root.id,
            range: alias.range,
        })
    }

    pub fn retire(&mut self, id: Identity) -> Result<()> {
        ensure!(self.identity(id.cell) == Some(id), "stale grid retirement");
        ensure!(
            !self.aliases.values().any(|a| a.root == id),
            "retire grid aliases before root"
        );
        self.aliases.remove(&id.cell);
        self.roots.remove(&id.cell);
        Ok(())
    }
}

static BANK: LazyLock<Mutex<Bank>> = LazyLock::new(|| Mutex::new(Bank::default()));

pub fn lookup(id: Identity) -> Option<Binding> {
    BANK.lock().ok()?.lookup(id)
}
pub fn identity(cell: Cell) -> Option<Identity> {
    BANK.lock().ok()?.identity(cell)
}
pub fn retire(id: Identity) -> Result<()> {
    BANK.lock()
        .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))?
        .retire(id)
}

/// Device teardown: aliases before roots; outstanding frame leases persist.
pub fn retire_device() -> bool {
    let mut bank = BANK.lock().unwrap_or_else(|e| e.into_inner());
    let live = !bank.aliases.is_empty() || !bank.roots.is_empty();
    bank.direct_images.clear();
    bank.indirect_images.clear();
    bank.shells.clear();
    bank.aliases.clear();
    bank.roots.clear();
    live
}

// An admission is only legal once all guest readers and teardown of both cells
// have been proven native or guarded. Entry RVAs alone do not prove ownership.
#[derive(Clone, Copy)]
struct Admission {
    site: u32,
    return_elf: u32,
    root: u32,
    alias: Option<u32>,
}
// Compatibility for callers outside this migration shard.
const DIRECT_ROOT: u32 = 0x0D0B5510;

fn direct_root_site() -> u32 {
    sv_core::sym!("PrimTypedgridLifecycleThunkGlobal17") as u32
}
// Compatibility for callers outside this migration shard.
const DIRECT_ALIAS: u32 = 0x0D0B5538;

fn direct_alias_site() -> u32 {
    sv_core::sym!("PrimTypedgridDirectAlias") as u32
}
// Compatibility for callers outside this migration shard.
const DIRECT_ARGS_ROOT: u32 = 0x0D0B5518;

fn direct_args_root_site() -> u32 {
    sv_core::sym!("PrimTypedgridDirectArgsRoot") as u32
}
// Compatibility for callers outside this migration shard.
const DIRECT_ARGS_ALIAS: u32 = 0x0D0B5540;

fn direct_args_alias_site() -> u32 {
    sv_core::sym!("PrimTypedgridDirectArgsAlias") as u32
}
const ARGS_GEOMETRY: Geometry = Geometry {
    count: 16,
    stride: 4,
    kind: 1,
    mode: 0,
    flags: 0x90,
    selector: 0x27,
};
static DIRECT_ADMISSIONS: std::sync::LazyLock<[Admission; 2]> = std::sync::LazyLock::new(|| [
    Admission {
        site: *ROOT,
        return_elf: sv_core::sym!("PrimTypedgridAddress01BC5021") as u32,
        root: direct_root_site(),
        alias: Some(direct_alias_site()),
    },
    Admission {
        site: *RAW,
        return_elf: sv_core::sym!("PrimTypedgridAddress01BC508A") as u32,
        root: direct_root_site(),
        alias: Some(direct_alias_site()),
    },
]);
static INDIRECT_ADMISSIONS: std::sync::LazyLock<[Admission; 2]> = std::sync::LazyLock::new(|| [
    Admission {
        site: *ROOT,
        return_elf: sv_core::sym!("PrimTypedgridAddress01BC5059") as u32,
        root: direct_args_root_site(),
        alias: Some(direct_args_alias_site()),
    },
    Admission {
        site: *RAW,
        return_elf: sv_core::sym!("PrimTypedgridAddress01BC50AA") as u32,
        root: direct_args_root_site(),
        alias: Some(direct_args_alias_site()),
    },
]);

/// Opt into the first direct pair only. No startup code calls this yet.
///
/// # Safety
/// Call during renderer startup, before the stock producer can run. Both entry
/// hooks, the direct lifecycle windows, and every reader of the exact root and
/// alias cells must be installed. The installed readers must consume acquired
/// native bindings, not the null guest publications. `image` must stay mapped
/// through title/device teardown.
pub unsafe fn qualify_direct_pair(image: usize) -> Result<()> {
    ensure!(image != 0, "missing title image");
    ensure!(
        !unsafe {
            guest_occupied(Cell {
                image,
                elf: direct_root_site(),
            })
        } && !unsafe {
            guest_occupied(Cell {
                image,
                elf: direct_alias_site(),
            })
        },
        "direct grid slots are not cold"
    );
    BANK.lock()
        .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))?
        .direct_images
        .insert(image);
    Ok(())
}

/// Acquire the current exact operand and its lease under one bank lock. A
/// caller must separately select the actual bind/dispatch operation and retain
/// this backing through GPU completion.
pub fn direct_binding(image: usize, inline: bool) -> Result<Option<Binding>> {
    if let Some(binding) = ambient_shell::binding(image, false, inline)? {
        return Ok(Some(binding));
    }
    let bank = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))?;
    let (root, alias) = unsafe { direct_identities(&bank, image)? };
    ensure!(
        inline || root.is_none() || alias.is_some(),
        "direct grid alias is not yet published"
    );
    let selected = if inline { root } else { alias };
    let Some(id) = selected else { return Ok(None) };
    Ok(Some(
        bank.lookup(id)
            .context("direct grid binding lost its generation")?,
    ))
}

/// Opt into the args sibling only after every args reader is native or guarded.
/// The startup device must have core synchronization2 enabled. No caller yet.
/// # Safety
/// Same image/lifetime contract as `qualify_direct_pair`. In particular the
/// early `02D759CC` access bookkeeping must not dereference the null guest view.
pub unsafe fn qualify_indirect_pair(image: usize) -> Result<()> {
    ensure!(image != 0, "missing title image");
    let mut bank = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))?;
    ensure!(
        bank.direct_images.contains(&image),
        "qualify ambient list pair first"
    );
    ensure!(
        [direct_args_root_site(), direct_args_alias_site()]
            .into_iter()
            .all(|elf| {
                let cell = Cell { image, elf };
                bank.identity(cell).is_none() && !unsafe { guest_occupied(cell) }
            }),
        "indirect grid slots are not cold"
    );
    bank.indirect_images.insert(image);
    Ok(())
}

/// The entire ambient arm must be opted in before its A8 upload can be replaced.
pub fn ambient_arm_admitted(image: usize) -> bool {
    BANK.lock().is_ok_and(|bank| {
        (bank.direct_images.contains(&image) && bank.indirect_images.contains(&image))
            || [direct_root_site(), direct_args_root_site()].into_iter().all(|elf| {
                bank.shells.values().any(|id| id.cell == (Cell { image, elf }))
            })
    })
}

/// Acquire the exact full raw view of the ambient dispatch-args backing.
pub fn direct_args_binding(image: usize) -> Result<Option<Binding>> {
    if let Some(binding) = ambient_shell::binding(image, true, false)? {
        return Ok(Some(binding));
    }
    let bank = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))?;
    let (root, alias) =
        unsafe { direct_identities_for(&bank, image, direct_args_root_site(), direct_args_alias_site())? };
    ensure!(
        root.is_none() || alias.is_some(),
        "ambient args alias is not yet published"
    );
    alias
        .map(|id| bank.lookup(id).context("ambient args lost its generation"))
        .transpose()
}

unsafe fn guest_occupied(cell: Cell) -> bool {
    unsafe { ((cell.image + SHIFT + cell.elf as usize) as *const usize).read_unaligned() != 0 }
}

unsafe fn direct_identities(
    bank: &Bank,
    image: usize,
) -> Result<(Option<Identity>, Option<Identity>)> {
    unsafe { direct_identities_for(bank, image, direct_root_site(), direct_alias_site()) }
}

unsafe fn direct_identities_for(
    bank: &Bank,
    image: usize,
    root_elf: u32,
    alias_elf: u32,
) -> Result<(Option<Identity>, Option<Identity>)> {
    let root = Cell {
        image,
        elf: root_elf,
    };
    let alias = Cell {
        image,
        elf: alias_elf,
    };
    let (root_id, alias_id) = (bank.identity(root), bank.identity(alias));
    if root_id.is_some() || alias_id.is_some() {
        ensure!(
            !unsafe { guest_occupied(root) } && !unsafe { guest_occupied(alias) },
            "mixed native and stock direct grid cells"
        );
        ensure!(root_id.is_some(), "direct grid alias outlived its root");
    }
    Ok((root_id, alias_id))
}

fn direct_lifecycle(bank: &mut Bank, image: usize, site: u32) -> Result<u32> {
    if bank.shells.keys().any(|&(i, _)| i == image) {
        // These are real guest records. The stock recreate/release branches own
        // them; the shared destructors observe retirement. A cold-reset store
        // cannot dispose of warm guest records by simply zeroing their cells.
        ensure!(site != sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor10") as u32, "ambient cold reset with live stock shells");
        if site == sv_core::sym!("PrimTypedgridRecreate") as u32 && !unsafe { guest_occupied(Cell { image, elf: direct_root_site() }) } {
            // Args may have succeeded independently after a list failure.
            // Take the existing alias-before-root cleanup in that case too.
            return Ok(NATIVE);
        }
        return Ok(STOCK);
    }
    let (root, alias) = unsafe { direct_identities(bank, image)? };
    let (args_root, args_alias) = if bank.indirect_images.contains(&image) {
        unsafe { direct_identities_for(bank, image, direct_args_root_site(), direct_args_alias_site())? }
    } else {
        (None, None)
    };
    match site {
        candidate if candidate == sv_core::sym!("PrimTypedgridRecreate") as u32 => {
            return Ok(if root.is_some() || args_root.is_some() {
                NATIVE
            } else {
                STOCK
            });
        }
        candidate if candidate == sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor6") as u32 || candidate == sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor8") as u32 => {
            for id in [alias, args_alias].into_iter().flatten() {
                bank.retire(id)?;
            }
        }
        candidate if candidate == sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor7") as u32 || candidate == sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor9") as u32 => {
            for id in [root, args_root].into_iter().flatten() {
                bank.retire(id)?;
            }
        }
        candidate if candidate == sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor10") as u32 => {
            for id in [alias, args_alias, root, args_root].into_iter().flatten() {
                bank.retire(id)?;
            }
        }
        _ => bail!("unknown direct grid lifecycle site {site:#x}"),
    }
    Ok(STOCK) // Re-execute the original loads or stores. Null guest releases are stock no-ops.
}

/// # Safety
/// Called only at the checked inline windows, with the live PE base.
pub unsafe extern "sysv64" fn skylinevice_prim_typedgrid_lifecycle(image: usize, site: u32) -> u32 {
    let result = BANK
        .lock()
        .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))
        .and_then(|mut bank| direct_lifecycle(&mut bank, image, site));
    result.unwrap_or_else(|e| {
        eprintln!("SkylineVice direct grid lifecycle at {site:#x}: {e:#}");
        STOP
    })
}

// Layout imposed by attach_ps5_txd_views._SAVE, not a guest object layout.
struct Spill(*const u8);
impl Spill {
    unsafe fn word(&self, offset: usize) -> usize {
        unsafe { self.0.add(offset).cast::<usize>().read_unaligned() }
    }
}

/// Shared raw/typed view entry policy; a unified raw-view entry can dispatch this
/// before deciding whether its other native families or stock own the arguments.
/// # Safety
/// Called only from the entry shim with its live spill and mapped retail image.
/// Grid prerender store site `025D5B20`: the ambient shell answers first, then the
/// shared grid-root owner (`startup_prim_grid_roots::PRERENDER_STORE` aliases this).
// Compatibility for callers outside this migration shard.
pub const GRID_PRERENDER_STORE: u32 = 0x025D_5B20;

pub fn grid_prerender_store_site() -> u32 {
    sv_core::sym!("ComputeRetailBufferByteExtent") as u32
}

pub unsafe extern "sysv64" fn skylinevice_prim_typedgrid_entry(
    image: usize,
    site: u32,
    spill: *const u8,
) -> u32 {
    if image == 0 || spill.is_null() {
        return STOCK;
    }
    if site == grid_prerender_store_site() {
        let a = Spill(spill);
        let (frame, root) = unsafe { (a.word(0), a.word(8)) };
        return match ambient_shell::store(image, frame, root) {
            Ok(Some(status)) => status,
            Ok(None) => crate::host_services::grid_root_prerender_store(image, frame, root).unwrap_or(STOCK),
            Err(error) => {
                eprintln!("SkylineVice ambient grid backing stopped: {error:#}");
                STOP
            }
        };
    }
    unsafe { dispatch(image, site, Spill(spill)) }
}

unsafe fn dispatch(image: usize, site: u32, s: Spill) -> u32 {
    let Some(rva) = (unsafe { s.word(0xd0) })
        .checked_sub(image)
        .and_then(|r| r.checked_sub(SHIFT))
    else {
        return STOCK;
    };
    let Some(rule) = (&*DIRECT_ADMISSIONS as &[Admission])
        .iter()
        .chain((&*INDIRECT_ADMISSIONS as &[Admission]))
        .find(|r| r.site == site && r.return_elf as usize == rva)
    else {
        // r22-p2: unclaimed 025D58D0 callers go to the shared grid-root owner
        // (exact admitted return words only; everything else replays stock).
        if site == *ROOT {
            return unsafe { crate::host_services::grid_root_admit(image, rva as u32, s.0) }.unwrap_or(STOCK);
        }
        return STOCK;
    };
    let root = Cell {
        image,
        elf: rule.root,
    };
    let enabled = |bank: &Bank| {
        if rule.root == direct_args_root_site() {
            bank.indirect_images.contains(&image)
        } else {
            bank.direct_images.contains(&image)
        }
    };
    match BANK.lock() {
        Ok(bank) if !enabled(&bank) => return STOCK,
        Ok(_) => {}
        Err(_) => return STOP,
    }
    with_startup_device(|instance, physical, device| {
        let mut bank = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))?;
        if !enabled(&bank) {
            return Ok(STOCK);
        }
        unsafe { dispatch_in(&mut bank, root, *rule, s, instance, physical, device) }
    })
    .unwrap_or_else(|e| {
        eprintln!("SkylineVice typed-grid {root:?} stopped at {site:#x}, return {rva:#x}: {e:#}");
        STOP
    })
}

unsafe fn dispatch_in(
    bank: &mut Bank,
    root: Cell,
    rule: Admission,
    s: Spill,
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
) -> Result<u32> {
    let image = root.image;
    let site = rule.site;
    let occupied = |cell: Cell| unsafe { guest_occupied(cell) };
    let direct = rule.root == direct_root_site();
    let indirect = rule.root == direct_args_root_site();
    let current = bank.identity(root);
    let a = |offset| unsafe { s.word(offset) };
    if site == *ROOT {
        // No stock ownership or guest-source borrowing is inferred from a raw pointer.
        if current.is_some() {
            return Ok(STOP);
        }
        if occupied(root)
            || a(0xe8) != 0
            || a(0x38) != 0
            || rule.alias.is_some_and(|elf| occupied(Cell { image, elf }))
        {
            return Ok(STOCK);
        }
        let format = a(0xd8) as u8;
        let geometry = Geometry {
            count: a(0x20) as u32,
            stride: (a(0x28) as u32) & 0xfff,
            kind: (a(0x30) as u8) & 3,
            mode: (a(0x10) as u8) & 3,
            flags: (a(0x18) as u16) | 0x80,
            selector: (if format == 0xff {
                a(0xe0) as u8
            } else {
                format
            }) & 0x3f,
        };
        if direct
            && (
                a(0x28) as u32,
                a(0x30) as u32,
                a(0x18) as u32,
                a(0x10) as u32,
                a(0xd8) as u8,
                a(0xe0) as u8,
            ) != (4, 1, 0x88, 0, 0xff, 0x2a)
        {
            return Ok(STOCK);
        }
        if indirect
            && (geometry != ARGS_GEOMETRY
                || a(0x20) != 16
                || a(0x28) != 4
                || a(0x30) != 1
                || a(0x18) != 0x90
                || a(0x10) != 0
                || a(0xd8) != 0x27
                || a(0xe0) != 0)
        {
            return Ok(STOCK);
        }
        if geometry.byte_len().is_err() {
            return Ok(STOCK);
        }
        ensure!(a(0x18) <= u16::MAX as usize, "unknown grid option bits");
        // On an uncommitted allocation failure the real stock factory still owns diagnostics.
        match unsafe {
            bank.create_with_indirect(root, geometry, None, instance, physical, device, indirect)
        } {
            Ok(_) => Ok(NATIVE),
            Err(e)
                if matches!(
                    e.downcast_ref::<vk::Result>(),
                    Some(
                        &vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                            | &vk::Result::ERROR_OUT_OF_HOST_MEMORY
                            | &vk::Result::ERROR_TOO_MANY_OBJECTS
                    )
                ) =>
            {
                Ok(STOCK)
            }
            Err(e) => Err(e),
        }
    } else {
        let Some(root_id) = current else {
            return Ok(STOCK);
        };
        let Some(cell) = rule.alias.map(|elf| Cell { image, elf }) else {
            return Ok(STOP);
        };
        let kind = match site {
            candidate if candidate == *RAW => ViewKind::Raw,
            candidate if candidate == *SAMPLED => ViewKind::Sampled,
            _ => return Ok(STOP),
        };
        if occupied(root) || occupied(cell) || a(0x20) != 0 || a(0x30) != 0 || a(0x28) == 0 {
            return Ok(STOP);
        }
        let pointer = a(0x28) as *mut Recipe;
        let recipe = unsafe { pointer.read_unaligned() };
        if (direct || indirect)
            && recipe
                != (Recipe {
                    first: 0,
                    count: u32::MAX,
                    selector: 0,
                })
        {
            return Ok(STOP); // Claimed native root; stock cannot accept the null pointer.
        }
        let (_, adjusted) = bank.alias(root_id, cell, recipe, kind, instance, physical)?;
        // Write only the out fields the original clamp changed.
        unsafe {
            if adjusted.first != recipe.first {
                pointer.cast::<u32>().write_unaligned(adjusted.first);
            }
            if adjusted.count != recipe.count {
                pointer.cast::<u32>().add(1).write_unaligned(adjusted.count);
            }
        }
        Ok(NATIVE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_math_and_untyped_selector() {
        let g = Geometry {
            count: 125,
            stride: 36,
            flags: 0x88,
            kind: 1,
            mode: 0,
            selector: 0x2d,
        };
        let (_, full) = resolve(
            g,
            Recipe {
                first: 0,
                count: u32::MAX,
                selector: 0,
            },
            ViewKind::Raw,
        )
        .unwrap();
        assert_eq!(
            (full.offset, full.bytes, full.stride, full.format),
            (0, 4500, 36, None)
        );
        let (recipe, _) = resolve(
            g,
            Recipe {
                first: 500,
                count: 20,
                selector: 0,
            },
            ViewKind::Raw,
        )
        .unwrap();
        assert_eq!((recipe.first, recipe.count), (124, 1));
        assert!(
            resolve(
                g,
                Recipe {
                    first: 0,
                    count: 1,
                    selector: 0x2a
                },
                ViewKind::Raw
            )
            .is_err()
        );
        assert!(
            Geometry {
                count: u32::MAX,
                ..g
            }
            .byte_len()
            .is_err()
        );
    }

    #[test]
    #[ignore = "requires RTX 5080"]
    fn rtx5080_grid_alias_and_gpu_lease() -> Result<()> {
        unsafe {
            let entry = ash::Entry::load()?;
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
            let inst = entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?;
            let physical = inst
                .enumerate_physical_devices()?
                .into_iter()
                .find(|&p| {
                    inst.get_physical_device_properties(p)
                        .device_name_as_c_str()
                        .is_ok_and(|s| s.to_string_lossy().contains("RTX 5080"))
                })
                .context("RTX 5080 not present")?;
            let props = inst.get_physical_device_properties(physical);
            eprintln!(
                "Device: {}",
                props.device_name_as_c_str()?.to_string_lossy()
            );
            let family = inst
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::COMPUTE))
                .unwrap() as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let mut vk13 = vk::PhysicalDeviceVulkan13Features::default().synchronization2(true);
            let device = inst.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .push_next(&mut vk13),
                None,
            )?;
            let mut bank = Bank::default();
            let mut guest = vec![0usize; SHIFT / 8 + 4];
            // Deliberate conflicting ELF-relative sentinel: only PE-relative cells are consulted.
            guest[1] = usize::MAX;
            let image = guest.as_ptr() as usize;
            let cell = |elf| Cell { image, elf };
            let rule = Admission {
                site: *ROOT,
                return_elf: 0x200,
                root: 8,
                alias: None,
            };
            let mut stack = [0usize; 0xf0 / 8];
            stack[0x28 / 8] = 4;
            stack[0x30 / 8] = 1;
            stack[0x18 / 8] = 0x88;
            stack[0xd8 / 8] = 0xff;
            stack[0xe0 / 8] = 0x2a;
            let mut run = |rule: Admission, stack: &[usize]| {
                dispatch_in(
                    &mut bank,
                    cell(rule.root),
                    rule,
                    Spill(stack.as_ptr().cast()),
                    &inst,
                    physical,
                    &device,
                )
            };
            assert_eq!(run(rule, &stack)?, STOCK); // zero-byte constructor retains stock failure
            stack[0x20 / 8] = 0x01e0_0000;
            assert_eq!(run(rule, &stack)?, NATIVE);
            assert_eq!(run(rule, &stack)?, STOP); // replacement must retire prior generation first
            let alias_rule = Admission {
                site: *SAMPLED,
                alias: Some(16),
                ..rule
            };
            let mut recipe = Recipe {
                first: 0,
                count: u32::MAX,
                selector: 0x29,
            };
            stack[0x28 / 8] = (&mut recipe as *mut Recipe) as usize;
            stack[0x30 / 8] = 0;
            assert_eq!(run(alias_rule, &stack)?, STOP); // non-null guest root conflicts
            stack[0x20 / 8] = 0;
            assert_eq!(run(alias_rule, &stack)?, NATIVE);
            let root = bank.identity(cell(8)).unwrap();
            let alias = bank.identity(cell(16)).unwrap();
            let g = Geometry {
                count: 0x01e0_0000,
                stride: 4,
                flags: 0x88,
                kind: 1,
                mode: 0,
                selector: 0x2a,
            };
            assert_eq!(recipe.count, g.count);
            assert_eq!(recipe.selector, 0x29);
            assert_eq!(&guest[SHIFT / 8 + 1..SHIFT / 8 + 3], &[0, 0]);
            assert!(bank.retire(root).is_err());
            let binding = bank.lookup(alias).unwrap();
            assert_eq!(binding.geometry(), g);
            let info = binding.descriptor();
            assert_eq!(info.buffer, bank.lookup(root).unwrap().descriptor().buffer);
            assert_eq!(info.range, 0x0780_0000);
            assert_eq!(binding.range.format, Some(vk::Format::R32_SFLOAT));
            let lease = binding.into_frame_lease();
            bank.retire(alias)?;
            bank.retire(root)?;
            assert!(bank.lookup(alias).is_none() && bank.lookup(root).is_none());
            let next = bank.create(
                cell(8),
                Geometry { count: 16, ..g },
                Some(&[1, 2, 3, 4]),
                &inst,
                physical,
                &device,
            )?;
            assert_ne!(next, root);
            assert_ne!(bank.lookup(next).unwrap().descriptor().buffer, info.buffer);
            assert!(bank.retire(root).is_err());
            bank.retire(next)?;
            drop(lease); // No GPU commands were submitted in this allocation fixture.

            // Use the real entry rules/cell addresses, with decoys at the ELF
            // offsets, and drive the exact lifecycle with a real Vulkan buffer.
            let mut mapped = vec![0usize; (SHIFT + direct_args_alias_site() as usize) / 8 + 1];
            mapped[direct_root_site() as usize / 8] = usize::MAX;
            mapped[direct_alias_site() as usize / 8] = usize::MAX;
            let image = mapped.as_ptr() as usize;
            let root_cell = Cell {
                image,
                elf: direct_root_site(),
            };
            let alias_cell = Cell {
                image,
                elf: direct_alias_site(),
            };
            let mut recipe = Recipe {
                first: 0,
                count: u32::MAX,
                selector: 0,
            };
            let mut root_args = [0usize; 0xf0 / 8];
            root_args[0x20 / 8] = 16;
            root_args[0x28 / 8] = 4;
            root_args[0x30 / 8] = 1;
            root_args[0x18 / 8] = 0x88;
            root_args[0xd8 / 8] = 0xff;
            root_args[0xe0 / 8] = 0x2a;
            root_args[0xd0 / 8] = image + SHIFT + sv_core::sym!("PrimTypedgridAddress01BC5021");
            let mut alias_args = [0usize; 0xf0 / 8];
            alias_args[0x28 / 8] = (&mut recipe as *mut Recipe) as usize;
            alias_args[0xd0 / 8] = image + SHIFT + sv_core::sym!("PrimTypedgridAddress01BC508A");
            assert_eq!(
                skylinevice_prim_typedgrid_entry(image, *ROOT, root_args.as_ptr().cast()),
                STOCK
            );
            let root_rule = (&*DIRECT_ADMISSIONS as &[Admission])[0];
            let alias_rule = (&*DIRECT_ADMISSIONS as &[Admission])[1];
            let run = |bank: &mut Bank, rule, args: &[usize]| {
                dispatch_in(
                    bank,
                    root_cell,
                    rule,
                    Spill(args.as_ptr().cast()),
                    &inst,
                    physical,
                    &device,
                )
            };
            assert_eq!(run(&mut bank, alias_rule, &alias_args)?, STOCK);
            assert_eq!(run(&mut bank, root_rule, &root_args)?, NATIVE);
            assert_eq!(direct_lifecycle(&mut bank, image, sv_core::sym!("PrimTypedgridRecreate") as u32)?, NATIVE);
            assert_eq!(run(&mut bank, alias_rule, &alias_args)?, NATIVE);
            assert_eq!(recipe.count, 16);
            let first = bank.identity(root_cell).unwrap();
            let alias = bank.identity(alias_cell).unwrap();
            let binding = bank.lookup(alias).unwrap();
            assert_eq!(binding.descriptor().range, 64);
            let access = binding.access();
            let inline = bank.lookup(first).unwrap();
            assert_eq!(
                (access.publication, access.root, access.first, access.count),
                (alias, first, 0, 16)
            );
            assert_eq!(inline.access().root, access.root);
            assert_eq!(inline.access().publication, first);
            let weak = Arc::downgrade(&binding.backing);
            let queue = device.get_device_queue(family, 0);
            let mut frames =
                sv_frame::startup_frame_commands::FrameCommands::new(&device, queue, family)?;
            let frame = frames.begin(0)?.context("fixture frame slot busy")?;
            binding.retain_for_recording(&mut frames, frame.key())?;
            device.cmd_fill_buffer(
                frame.command_buffer(),
                binding.descriptor().buffer,
                0,
                64,
                0x9a1d,
            );
            let submitted = frames.submit(frame.key(), vk::SubmitInfo::default())?;
            drop((binding, inline));
            assert!(direct_lifecycle(&mut bank, image, sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor7") as u32).is_err());
            for site in [sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor6") as u32, sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor7") as u32] {
                assert_eq!(direct_lifecycle(&mut bank, image, site)?, STOCK);
            }
            assert!(
                weak.upgrade().is_some(),
                "retired grid still owned by pending frame"
            );
            assert!(frames.wait_complete(submitted, 10_000_000_000)?);
            assert!(
                weak.upgrade().is_none(),
                "grid backing released after GPU fence"
            );
            drop(frames);
            for sites in [[sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor8") as u32, sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor9") as u32].as_slice(), [sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor10") as u32].as_slice()] {
                assert_eq!(run(&mut bank, root_rule, &root_args)?, NATIVE);
                assert_ne!(bank.identity(root_cell), Some(first));
                let again = Recipe {
                    first: 0,
                    count: u32::MAX,
                    selector: 0,
                };
                (alias_args[0x28 / 8] as *mut Recipe).write(again);
                assert_eq!(run(&mut bank, alias_rule, &alias_args)?, NATIVE);
                for &site in sites {
                    assert_eq!(direct_lifecycle(&mut bank, image, site)?, STOCK);
                }
                assert!(bank.identity(root_cell).is_none() && bank.identity(alias_cell).is_none());
            }
            assert_eq!(direct_lifecycle(&mut bank, image, sv_core::sym!("PrimTypedgridRecreate") as u32)?, STOCK);

            let indirect_cell = Cell {
                image,
                elf: direct_args_root_site(),
            };
            let indirect_view = Cell {
                image,
                elf: direct_args_alias_site(),
            };
            let mut args_spill = root_args;
            args_spill[0x18 / 8] = 0x90;
            args_spill[0xd8 / 8] = 0x27;
            args_spill[0xe0 / 8] = 0;
            args_spill[0xd0 / 8] = image + SHIFT + sv_core::sym!("PrimTypedgridAddress01BC5059");
            let mut view_spill = alias_args;
            view_spill[0xd0 / 8] = image + SHIFT + sv_core::sym!("PrimTypedgridAddress01BC50AA");
            assert_eq!(
                skylinevice_prim_typedgrid_entry(image, *ROOT, args_spill.as_ptr().cast()),
                STOCK
            );
            let call = |bank: &mut Bank, rule, spill: &[usize]| {
                dispatch_in(
                    bank,
                    indirect_cell,
                    rule,
                    Spill(spill.as_ptr().cast()),
                    &inst,
                    physical,
                    &device,
                )
            };
            let mut invalid = args_spill;
            invalid[0x20 / 8] = 15;
            assert_eq!(call(&mut bank, (&*INDIRECT_ADMISSIONS as &[Admission])[0], &invalid)?, STOCK);
            assert_eq!(
                call(&mut bank, (&*INDIRECT_ADMISSIONS as &[Admission])[0], &args_spill)?,
                NATIVE
            );
            (view_spill[0x28 / 8] as *mut Recipe).write(Recipe {
                first: 0,
                count: u32::MAX,
                selector: 0,
            });
            assert_eq!(
                call(&mut bank, (&*INDIRECT_ADMISSIONS as &[Admission])[1], &view_spill)?,
                NATIVE
            );
            let id = bank.identity(indirect_view).context("ambient args alias")?;
            let indirect = bank.lookup(id).context("ambient args binding")?;
            assert_eq!(indirect.descriptor().range, 64);
            assert_eq!(indirect.descriptor().offset, 0);
            assert!(
                indirect
                    .buffer_size_and_usage()
                    .1
                    .contains(vk::BufferUsageFlags::INDIRECT_BUFFER)
            );
            assert_eq!(indirect.geometry(), ARGS_GEOMETRY);
            bank.indirect_images.insert(image);
            for site in [sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor6") as u32, sv_core::sym!("PrimTypedgridLifecycleWindowsAnchor7") as u32] {
                assert_eq!(direct_lifecycle(&mut bank, image, site)?, STOCK);
            }
            assert!(
                bank.identity(indirect_cell).is_none() && bank.identity(indirect_view).is_none()
            );
            drop(indirect);
            eprintln!(
                "ambient args: exact factory recipes, 64-byte indirect-capable alias, stock unqualified, retirement verified"
            );
            device.destroy_device(None);
            inst.destroy_instance(None);
        }
        Ok(())
    }
}
