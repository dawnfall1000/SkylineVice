//! Native buffer/range owner for the engine geometry at retail ELF 025D58D0.
//! No retail call site is admitted until its guest readers and teardown are lowered.

use crate::{renderer_memory::with_startup_device, startup_font_atlas::OwnedBuffer};
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, Instance, vk};
use std::{
    collections::BTreeMap,
    sync::{Arc, LazyLock, Mutex},
};

const SHIFT: usize = 0x10000;
const ROOT: u32 = 0x025D58D0;
const RAW: u32 = 0x0135DB40;
const SAMPLED: u32 = 0x014CCAA0;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOP: u32 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Geometry {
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
pub(crate) enum ViewKind {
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
pub(crate) struct Recipe {
    pub first: u32,
    pub count: u32,
    pub selector: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Range {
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
    geometry: Geometry,
    alignment: u64,
    inline: Option<Range>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Cell {
    pub image: usize,
    pub elf: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub cell: Cell,
    pub generation: u64,
}

pub(crate) struct Binding {
    backing: Arc<Backing>,
    pub range: Range,
}

impl Binding {
    pub(crate) fn geometry(&self) -> Geometry {
        self.backing.geometry
    }
    pub(crate) fn descriptor(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.backing.buffer.handle())
            .offset(self.range.offset)
            .range(self.range.bytes)
    }
    /// Keep this lease in the frame's GPU-retirement set until last use, not
    /// merely until the title releases the alias or root cell.
    pub(crate) fn into_frame_lease(self) -> Arc<dyn std::any::Any + Send + Sync> {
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
pub(crate) struct Bank {
    roots: BTreeMap<Cell, Root>,
    aliases: BTreeMap<Cell, Alias>,
    epoch: u64,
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

    pub(crate) unsafe fn create(
        &mut self,
        cell: Cell,
        geometry: Geometry,
        source: Option<&[u8]>,
        instance: &Instance,
        physical: vk::PhysicalDevice,
        device: &Device,
    ) -> Result<Identity> {
        let bytes = geometry.byte_len()?;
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
        let mut buffer = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                bytes,
                vk::BufferUsageFlags::STORAGE_BUFFER
                    | vk::BufferUsageFlags::TRANSFER_SRC
                    | vk::BufferUsageFlags::TRANSFER_DST,
                location,
            )?
        };
        if let Some(src) = source {
            unsafe { buffer.write_prefix(src)? };
        }
        self.roots.insert(
            cell,
            Root {
                id,
                backing: Arc::new(Backing {
                    buffer,
                    geometry,
                    alignment: limits.min_storage_buffer_offset_alignment.max(1),
                    inline,
                }),
            },
        );
        Ok(id)
    }

    pub(crate) fn alias(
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

    pub(crate) fn identity(&self, cell: Cell) -> Option<Identity> {
        self.roots
            .get(&cell)
            .map(|p| p.id)
            .or_else(|| self.aliases.get(&cell).map(|p| p.id))
    }

    pub(crate) fn lookup(&self, id: Identity) -> Option<Binding> {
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
            range: alias.range,
        })
    }

    pub(crate) fn retire(&mut self, id: Identity) -> Result<()> {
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

pub(crate) fn lookup(id: Identity) -> Option<Binding> {
    BANK.lock().ok()?.lookup(id)
}
pub(crate) fn identity(cell: Cell) -> Option<Identity> {
    BANK.lock().ok()?.identity(cell)
}
pub(crate) fn retire(id: Identity) -> Result<()> {
    BANK.lock()
        .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))?
        .retire(id)
}

/// Device teardown: aliases before roots; outstanding frame leases persist.
pub(crate) fn retire_device() -> bool {
    let mut bank = BANK.lock().unwrap_or_else(|e| e.into_inner());
    let live = !bank.aliases.is_empty() || !bank.roots.is_empty();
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
const ADMISSIONS: &[Admission] = &[];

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
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prim_typedgrid_entry(
    image: usize,
    site: u32,
    spill: *const u8,
) -> u32 {
    if image == 0 || spill.is_null() || ADMISSIONS.is_empty() {
        return STOCK;
    }
    unsafe { dispatch(image, site, Spill(spill), ADMISSIONS) }
}

unsafe fn dispatch(image: usize, site: u32, s: Spill, admissions: &[Admission]) -> u32 {
    let Some(rva) = (unsafe { s.word(0xd0) })
        .checked_sub(image)
        .and_then(|r| r.checked_sub(SHIFT))
    else {
        return STOCK;
    };
    let Some(rule) = admissions
        .iter()
        .find(|r| r.site == site && r.return_elf as usize == rva)
    else {
        return STOCK;
    };
    let root = Cell {
        image,
        elf: rule.root,
    };
    with_startup_device(|instance, physical, device| {
        let mut bank = BANK
            .lock()
            .map_err(|_| anyhow::anyhow!("grid owner lock poisoned"))?;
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
    let occupied = |cell: Cell| unsafe {
        ((image + SHIFT + cell.elf as usize) as *const usize).read_unaligned() != 0
    };
    let current = bank.identity(root);
    let a = |offset| unsafe { s.word(offset) };
    if site == ROOT {
        // No stock ownership or guest-source borrowing is inferred from a raw pointer.
        if current.is_some() {
            return Ok(STOP);
        }
        if occupied(root) || a(0xe8) != 0 || a(0x38) != 0 {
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
        if geometry.byte_len().is_err() {
            return Ok(STOCK);
        }
        ensure!(a(0x18) <= u16::MAX as usize, "unknown grid option bits");
        // On an uncommitted allocation failure the real stock factory still owns diagnostics.
        match unsafe { bank.create(root, geometry, None, instance, physical, device) } {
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
            RAW => ViewKind::Raw,
            SAMPLED => ViewKind::Sampled,
            _ => return Ok(STOP),
        };
        if occupied(root) || occupied(cell) || a(0x20) != 0 || a(0x30) != 0 || a(0x28) == 0 {
            return Ok(STOP);
        }
        let pointer = a(0x28) as *mut Recipe;
        let recipe = unsafe { pointer.read_unaligned() };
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
            let device = inst.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                None,
            )?;
            let mut bank = Bank::default();
            let mut guest = vec![0usize; SHIFT / 8 + 4];
            // Deliberate conflicting ELF-relative sentinel: only PE-relative cells are consulted.
            guest[1] = usize::MAX;
            let image = guest.as_ptr() as usize;
            let cell = |elf| Cell { image, elf };
            let rule = Admission {
                site: ROOT,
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
                site: SAMPLED,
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
            device.destroy_device(None);
            inst.destroy_instance(None);
        }
        Ok(())
    }
}
