//! Row 180 post-hair C01, C05, C23: unseeded roots and full-range storage aliases.
//! C23 also owns its eight startup/empty-frame reader records (see `c23_read`).
//! As in the tiled raw and render family owners, guest publications remain null.
//! Unlike the small tiled views these are storage-buffer ranges, not texel views.

use crate::sched::renderer_banks::with_startup_row180_ph_g1;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::{Device, Instance, vk};
use std::{cell::Cell, collections::BTreeMap, sync::Arc};

const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const REFUSE: u32 = 2;
const FAILED: u32 = 3;
const ELF_TO_PE: usize = 0x10000;

// Index order shared with the verified callsite table in the installer.
// (root ELF cell, alias ELF cell, count, stride)
static PAIRS: std::sync::LazyLock<[(usize, usize, u32, u32); 5]> = std::sync::LazyLock::new(|| [
    (sv_core::sym!("PostHazeStateRoot"), sv_core::sym!("PostHazeStateAlias"), 0xAB81A, 4),
    (sv_core::sym!("PostHazeHistoryRoot"), sv_core::sym!("PostHazeHistoryAlias"), 0xAB81A, 4),
    (sv_core::sym!("PostHazeScratchRoot"), sv_core::sym!("PostHazeScratchAlias"), 0x8000, 32),
    (sv_core::sym!("PostHazePair3Root"), sv_core::sym!("PostHazePair3Alias"), 0x60000, 16),
    (sv_core::sym!("PostHazePair4Root"), sv_core::sym!("PostHazePair4Alias"), 0x18040, 16),
]);

type Key = (usize, usize); // image base, root ELF cell

pub(crate) struct PhG1Buffer {
    root: OwnedBuffer,
    range: u64,
    count: u32,
    stride: u32,
    generation: u64,
}

impl PhG1Buffer {
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// The caller orders GPU writer/reader access and retains this lease until completion.
    pub(crate) fn descriptor(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.root.handle())
            .offset(0)
            .range(self.range)
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

#[derive(Default)]
struct Pair {
    // Same backing, independently published; remove the alias before the root.
    alias: Option<Arc<PhG1Buffer>>,
    root: Option<Arc<PhG1Buffer>>,
    failed: bool,
    alias_closed: bool,
}

#[derive(Default)]
pub(crate) struct PhG1Buffers {
    pairs: BTreeMap<Key, Pair>,
    generation: u64,
    c01_forwarded: BTreeMap<usize, C01Selection>,
    c01_reads: BTreeMap<(usize, u32, usize), C01Read>,
    c23_reads: BTreeMap<(usize, u32, usize), C23Read>,
}

impl PhG1Buffers {
    pub(crate) fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// Pool shutdown drains frame leases before destroying the active device.
    pub(crate) fn clear(&mut self) {
        self.c23_reads.clear();
        self.c01_reads.clear();
        self.c01_forwarded.clear();
        self.pairs.clear();
    }

    fn prepare(
        &mut self,
        key: Key,
        recreate: bool,
        allocate: impl FnOnce(u64) -> Result<PhG1Buffer>,
    ) -> Result<u32> {
        if let Some(pair) = self.pairs.get_mut(&key) {
            ensure!(recreate || pair.root.is_none(), "duplicate cold root");
            pair.alias.take();
            pair.root.take();
        }
        let next = self
            .generation
            .checked_add(1)
            .context("generation exhausted")?;
        let pair = match allocate(next) {
            Ok(root) => {
                self.generation = next;
                Pair {
                    root: Some(Arc::new(root)),
                    ..Pair::default()
                }
            }
            Err(error) => {
                eprintln!(
                    "SkylineVice row 180 post-hair root {:08X}: {error:#}",
                    key.1
                );
                self.pairs.insert(
                    key,
                    Pair {
                        failed: true,
                        ..Pair::default()
                    },
                );
                return Ok(FAILED);
            }
        };
        self.pairs.insert(key, pair);
        Ok(NATIVE)
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        address: *const u8,
        buffer: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}

fn cold(image: usize, cells: [usize; 2]) -> Result<bool> {
    for cell in cells {
        let address = image
            .checked_add(ELF_TO_PE + cell)
            .context("cell overflow")?;
        let mut bytes = [0u8; 8];
        let mut read = 0;
        let ok = unsafe {
            ReadProcessMemory(
                GetCurrentProcess(),
                address as *const u8,
                bytes.as_mut_ptr(),
                bytes.len(),
                &mut read,
            )
        };
        ensure!(
            ok != 0 && read == bytes.len(),
            "unreadable post-hair cell {address:#x}"
        );
        if bytes != [0; 8] {
            return Ok(false);
        }
    }
    Ok(true)
}

fn allocate(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    device: &Device,
    buffer_shape: (u32, u32),
    generation: u64,
) -> Result<PhG1Buffer> {
    let (count, stride) = buffer_shape;
    let range = u64::from(count) * u64::from(stride);
    let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
    ensure!(
        range > 0 && range <= u64::from(limits.max_storage_buffer_range),
        "storage buffer range {range:#x} exceeds the device limit"
    );
    let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
    let root = unsafe {
        OwnedBuffer::allocate(
            device,
            &memory,
            range,
            vk::BufferUsageFlags::STORAGE_BUFFER,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )
    }?;
    // No original seed; allocation gives no guarantee of initialized contents.
    Ok(PhG1Buffer {
        root,
        range,
        count,
        stride,
        generation,
    })
}

fn cells(image: usize, index: u32) -> Result<(Key, [usize; 2], u64)> {
    ensure!(image != 0, "missing title image");
    let &(root, alias, count, stride) = PAIRS.get(index as usize).context("unknown pair")?;
    Ok((
        (image, root),
        [root, alias],
        u64::from(count) * u64::from(stride),
    ))
}

fn bridge(index: u32, op: &str, work: impl FnOnce() -> Result<u32>) -> u32 {
    match work() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("SkylineVice row 180 post-hair {index} {op}: {error:#}");
            REFUSE
        }
    }
}

/// The stock-shaped callsite has checked ancestry, registers and stack words.
/// The title serializes construction, reading and teardown of the guest cells.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_ph_g1(image: usize, index: u32) -> u32 {
    bridge(index, "root", || {
        let (key, slots, _) = cells(image, index)?;
        let (_, _, count, stride) = (*PAIRS)[index as usize];
        if !cold(image, slots)? {
            return Ok(
                if with_startup_row180_ph_g1(|_, _, _, bank| Ok(bank.pairs.contains_key(&key)))?
                    .unwrap_or(false)
                {
                    REFUSE
                } else {
                    STOCK
                },
            );
        }
        Ok(
            with_startup_row180_ph_g1(|instance, physical, device, bank| {
                bank.prepare(key, index == 2, |generation| {
                    allocate(instance, physical, device, (count, stride), generation)
                })
            })?
            .unwrap_or(FAILED),
        )
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_row180_ph_g1(image: usize, index: u32) -> u32 {
    bridge(index, "alias", || {
        let (key, slots, _) = cells(image, index)?;
        Ok(with_startup_row180_ph_g1(|_, _, _, bank| {
            let Some(pair) = bank.pairs.get_mut(&key) else {
                return Ok(STOCK);
            };
            ensure!(cold(image, slots)?, "mixed stock/native publication");
            if pair.failed {
                return Ok(FAILED);
            }
            ensure!(
                !pair.alias_closed && pair.alias.is_none(),
                "alias already published or retired"
            );
            pair.alias = Some(pair.root.as_ref().context("missing admitted root")?.clone());
            if index < 2 {
                eprintln!(
                    "SkylineVice row 180 display-grid C01 lane {index} published at {:08X}/{:08X}",
                    slots[0], slots[1]
                );
            }
            Ok(NATIVE)
        })?
        .unwrap_or(STOCK))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_ph_g1(
    image: usize,
    index: u32,
    part: u32,
) -> u32 {
    bridge(index, "retire", || {
        let (key, slots, _) = cells(image, index)?;
        Ok(with_startup_row180_ph_g1(|_, _, _, bank| {
            let Some(pair) = bank.pairs.get_mut(&key) else {
                return Ok(STOCK);
            };
            ensure!(cold(image, slots)?, "mixed stock/native retirement");
            match part {
                0 => {
                    pair.alias.take();
                    pair.alias_closed = true;
                }
                1 => {
                    ensure!(pair.alias_closed, "retire alias before root");
                    pair.root.take();
                }
                _ => anyhow::bail!("unknown teardown part"),
            }
            if index == 3 || index == 4 {
                // Records of the retired root's old generation; recordings keep their Arc.
                bank.c23_reads
                    .retain(|(owner, site, _), _| *owner != image || c23_site(*site).map(|s| s.0) != Some(index));
            }
            if index < 2 {
                // Drop only requests for the retired lane. Actual recordings
                // keep their separate Arc lease until FrameCommands reaps them.
                let selected = bank
                    .c01_forwarded
                    .get(&image)
                    .is_some_and(|s| s.lane == index);
                if selected {
                    bank.c01_forwarded.remove(&image);
                }
                bank.c01_reads
                    .retain(|(owner, _, _), v| *owner != image || v.lane != index);
            }
            Ok(NATIVE)
        })?
        .unwrap_or(STOCK))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_status_row180_ph_g1(image: usize, index: u32) -> u32 {
    bridge(index, "status", || {
        let (key, slots, _) = cells(image, index)?;
        Ok(with_startup_row180_ph_g1(|_, _, _, bank| {
            if !bank.pairs.contains_key(&key) {
                return Ok(STOCK);
            }
            ensure!(cold(image, slots)?, "mixed stock/native ownership");
            Ok(NATIVE)
        })?
        .unwrap_or(STOCK))
    })
}

/// Native readers resolve the original cell rather than treating absence as stock.
/// The caller checks ownership separately before consuming an optional lease.
pub(crate) fn acquire(image: usize, slot: usize) -> Result<Option<Arc<PhG1Buffer>>> {
    let index = PAIRS
        .iter()
        .position(|&(root, alias, _, _)| slot == root || slot == alias)
        .context("unknown post-hair cell")? as u32;
    let (key, slots, _) = cells(image, index)?;
    Ok(with_startup_row180_ph_g1(|_, _, _, bank| {
        let Some(pair) = bank.pairs.get(&key) else {
            return Ok(None);
        };
        ensure!(cold(image, slots)?, "mixed stock/native acquire");
        Ok(if slot == slots[0] {
            pair.root.clone()
        } else {
            pair.alias.clone()
        })
    })?
    .flatten())
}

static C01_FORWARD: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180PhG1ReadersBuildC01ReadersGlobal106"));
const C01_RECORD_LIMIT: usize = 2048;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct C01Selection {
    image: usize,
    lane: u32,
    generation: u64,
}

// Four synchronous selector/cache pairs. Keep the current and previous
// generations independently for the render-setup and render-callback paths;
// do not recompute the lane from a later mutable guest selector.
thread_local! {
    static C01_LOCAL: Cell<[Option<C01Selection>; 4]> = const { Cell::new([None; 4]) };
}

fn c01_set_local(slot: usize, selection: Option<C01Selection>) {
    C01_LOCAL.with(|cell| {
        let mut value = cell.get();
        value[slot] = selection;
        if slot % 2 == 0 {
            value[slot + 1] = selection;
        }
        cell.set(value);
    });
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum C01Operation {
    Semantic(u16),
    RenderSlot(u32),
    State {
        recorder: usize,
        mode: u8,
        flag: bool,
    },
}

/// Generation-qualified CPU descriptor state, not a Vulkan submission or a
/// console view. `acquire_c01_read` resolves and leases the native backing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct C01Read {
    pub(crate) lane: u32,
    pub(crate) generation: u64,
    pub(crate) explicit_alias: bool,
    pub(crate) operation: C01Operation,
    pub(crate) auxiliary: usize,
    pub(crate) count: u32,
    pub(crate) stride: u32,
    pub(crate) range: u64,
}

fn c01_cache_slot(site: u32) -> Option<usize> {
    match site {
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersCacheSite32") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersCacheSite34") as u32 => Some(0),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersCacheSite33") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersCacheSite35") as u32 => Some(1),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersCacheSite36") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersCacheSite38") as u32 => Some(2),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersCacheSite37") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersCacheSite39") as u32 => Some(3),
        _ => None,
    }
}

fn c01_select_slot(site: u32) -> Option<usize> {
    match site {
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersSelectSite28") as u32 => Some(0),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersLaneSite104") as u32 => Some(1),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersSelectSite30") as u32 => Some(2),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersLaneSite105") as u32 => Some(3),
        _ => None,
    }
}

fn c01_is_forwarded(site: u32) -> bool {
    [sv_core::sym!("Row180PhG1ReadersForwardedSite40") as u32, sv_core::sym!("Row180PhG1ReadersForwardedSite41") as u32, sv_core::sym!("Row180PhG1ReadersForwardedSite42") as u32, sv_core::sym!("Row180PhG1ReadersForwardedSite43") as u32, sv_core::sym!("Row180PhG1ReadersBuildC01ReadersSite103") as u32, sv_core::sym!("Row180PhG1ReadersForwardedSite45") as u32, sv_core::sym!("Row180PhG1ReadersForwardedSite46") as u32].contains(&site)
}

fn c01_explicit(site: u32) -> bool {
    [sv_core::sym!("Row180PhG1ReadersRecordedSite51") as u32, sv_core::sym!("Row180PhG1ReadersRecordedSite52") as u32, sv_core::sym!("Row180PhG1ReadersRecordedSite53") as u32, sv_core::sym!("Row180PhG1ReadersRecordedSite54") as u32, sv_core::sym!("Row180PhG1ReadersRecordedSite55") as u32, sv_core::sym!("Row180PhG1ReadersRecordedSite66") as u32, sv_core::sym!("Row180PhG1ReadersRecordedSite67") as u32].contains(&site)
}

fn c01_operation(site: u32, arg: usize) -> Result<(C01Operation, usize)> {
    use C01Operation::*;
    let mode = if site == sv_core::sym!("Row180PhG1ReadersRecordedSite66") as u32 { 5 } else { 1 };
    let flag = ![sv_core::sym!("Row180PhG1ReadersRecordedSite66") as u32, sv_core::sym!("Row180PhG1ReadersForwardedSite46") as u32].contains(&site);
    let state = |recorder| State {
        recorder,
        mode,
        flag,
    };
    Ok(match site {
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite51") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite52") as u32 => (Semantic(u16::try_from(arg)?), 0),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite53") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite54") as u32 => {
            ensure!(arg == 5, "unexpected display-grid render slot");
            (RenderSlot(5), 0)
        }
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersBuildC01ReadersSite103") as u32 => (Semantic(u16::try_from(arg)?), 0),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite55") as u32 => (state(sv_core::sym!("Row180PhG1Address001FDA90")), arg),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite56") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite57") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersForwardedSite40") as u32 => (state(sv_core::sym!("Row180PhG1Address00123540")), arg),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersKeepSite108") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite59") as u32 => (state(sv_core::sym!("Row180PhG1Address0021C160")), arg),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersForwardedSite41") as u32 => (state(sv_core::sym!("Row180PhG1Address00208620")), arg),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersForwardedSite42") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersForwardedSite43") as u32 => (state(sv_core::sym!("Row180PhG1Address002205B0")), arg),
        // Stock supplies the recorder and its nullable context; retain the
        // actual target as opaque identity rather than call a console ABI.
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite64") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite65") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite66") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite67") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersRecordedSite68") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersForwardedSite45") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersForwardedSite46") as u32 => (state(arg), 0),
        _ if c01_cache_slot(site).is_some() => (Semantic(u16::try_from(arg)?), 0),
        _ => anyhow::bail!("unknown display-grid read {site:08X}"),
    })
}

impl PhG1Buffers {
    fn c01_read(
        &mut self,
        image: usize,
        site: u32,
        lane: u32,
        context: usize,
        arg: usize,
    ) -> Result<u32> {
        ensure!(image != 0, "missing title image");
        let local = c01_cache_slot(site);
        let select = c01_select_slot(site);
        let any_owned = || {
            (*PAIRS)[..2]
                .iter()
                .any(|&(root, _, _, _)| self.pairs.contains_key(&(image, root)))
        };
        let captured = if c01_is_forwarded(site) {
            ensure!(lane == 2, "wrong forwarded display-grid selector kind");
            let snap = self.c01_forwarded.get(&image).copied();
            if snap.is_none() {
                // The inlined cache alone allows a true unbound guest view.
                // All other forwarded readers dereference the publication.
                ensure!(
                    !any_owned() || site == sv_core::sym!("Row180PhG1ReadersBuildC01ReadersSite103") as u32,
                    "C01 view was not published"
                );
                return Ok(STOCK);
            }
            ensure!(
                cold(image, [*C01_FORWARD, *C01_FORWARD])?,
                "mixed C01 forwarded publication"
            );
            snap
        } else if let Some(slot) = local {
            ensure!(lane == 3, "wrong display-grid cache selector kind");
            let snap = C01_LOCAL.get()[slot].filter(|s| s.image == image);
            if snap.is_none() {
                return Ok(STOCK);
            }
            snap
        } else {
            ensure!(lane < 2, "out-of-range display-grid lane {lane}");
            None
        };
        let lane = captured.map_or(lane, |s| s.lane);
        let (key, slots, _) = cells(image, lane)?;
        let Some(pair) = self.pairs.get(&key) else {
            ensure!(
                captured.is_none() && !any_owned(),
                "missing native display-grid lane {lane}"
            );
            if let Some(slot) = select {
                c01_set_local(slot, None);
            }
            return Ok(STOCK);
        };
        ensure!(cold(image, slots)?, "mixed stock/native C01 ownership");
        ensure!(!pair.alias_closed, "C01 reader after alias retirement");
        let explicit = c01_explicit(site);
        let lease = if explicit { &pair.alias } else { &pair.root };
        let buffer = lease
            .as_ref()
            .context("native display-grid publication unavailable")?;
        let selection = C01Selection {
            image,
            lane,
            generation: buffer.generation,
        };
        ensure!(
            captured.is_none_or(|s| s == selection),
            "stale display-grid generation"
        );

        if let Some(slot) = select {
            c01_set_local(slot, Some(selection));
        } else if site == sv_core::sym!("Row180PhG1ReadersBuildC01ReadersSite101") as u32 {
            ensure!(
                cold(image, [*C01_FORWARD, *C01_FORWARD])?,
                "non-null stock C01 forward"
            );
            self.c01_forwarded.insert(image, selection);
        } else if site != sv_core::sym!("Row180PhG1ReadersBuildC01ReadersSite100") as u32 {
            let (operation, auxiliary) = c01_operation(site, arg)?;
            let k = (image, site, context);
            ensure!(
                self.c01_reads.len() < C01_RECORD_LIMIT || self.c01_reads.contains_key(&k),
                "native C01 descriptor recorder is full"
            );
            self.c01_reads.insert(
                k,
                C01Read {
                    lane,
                    generation: selection.generation,
                    explicit_alias: explicit,
                    operation,
                    auxiliary,
                    count: buffer.count,
                    stride: buffer.stride,
                    range: buffer.range,
                },
            );
        }
        Ok(NATIVE)
    }
}

/// See the reader compiler's exact site table. Lanes 0/1 are explicit,
/// 2 means the globally published embedded view, 3 the current thread's
/// synchronous semantic-cache selection. All view identities stay native.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_read_row180_ph_g1(
    image: usize,
    site: u32,
    lane: u32,
    context: usize,
    arg: usize,
) -> u32 {
    bridge(site, "display-grid reader", || {
        Ok(with_startup_row180_ph_g1(|_, _, _, bank| {
            bank.c01_read(image, site, lane, context, arg)
        })?
        .unwrap_or(STOCK))
    })
}

/// Resolve the descriptor written at a particular title recorder edge. The
/// command owner must retain the returned Arc in its recording before submit.
pub(crate) fn acquire_c01_read(
    image: usize,
    site: u32,
    context: usize,
) -> Result<Option<(C01Read, Arc<PhG1Buffer>)>> {
    Ok(with_startup_row180_ph_g1(|_, _, _, bank| {
        let Some(&read) = bank.c01_reads.get(&(image, site, context)) else {
            return Ok(None);
        };
        let (key, slots, _) = cells(image, read.lane)?;
        let pair = bank.pairs.get(&key).context("missing C01 read's pair")?;
        ensure!(cold(image, slots)?, "mixed stock/native C01 descriptor use");
        let resource = if read.explicit_alias {
            &pair.alias
        } else {
            &pair.root
        };
        let resource = resource.as_ref().context("retired C01 descriptor")?;
        ensure!(
            resource.generation == read.generation,
            "retired C01 generation"
        );
        Ok(Some((read, resource.clone())))
    })?
    .flatten())
}

// ---------------------------------------------------------------------------
// C23 readers (roots 0D6634B0 / 0D6634B8). Guest publications stay null, so the
// eight stock readers outside the producer/retire/nonempty guards are replaced
// by generation-qualified records. See attach_ps5_row180_ph_g1_readers._C23.

const C23_RECORD_LIMIT: usize = 512;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum C23Operation {
    /// sub_23CC20: access mode 0x81 over the whole 48-bit range; the engine's own
    /// no-resource arm (`test rdx,rdx; jz`) is replayed with a null view.
    Access { mode: u8 },
    /// sub_925430: bind the root's embedded view at a per-thread semantic slot.
    /// `context` is the title's thread context (identity only).
    SemanticBind { semantic: u16 },
    /// sub_6405850: opaque stock enumeration callback `(context, callback)`.
    StateEnumeration { recorder: usize, callback: usize },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct C23Read {
    /// 3 = root 0D6634B0 (0x60000 x 16), 4 = root 0D6634B8 (0x18040 x 16).
    pub(crate) pair: u32,
    pub(crate) generation: u64,
    pub(crate) operation: C23Operation,
    pub(crate) count: u32,
    pub(crate) stride: u32,
    pub(crate) range: u64,
    /// Number of times this edge ran against this generation.
    pub(crate) hits: u64,
}

/// (pair index, kind: 0 access, 1 semantic bind, 2 enumeration)
fn c23_site(site: u32) -> Option<(u32, u8)> {
    Some(match site {
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersC23Site77") as u32 => (3, 0),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersC23Site78") as u32 => (4, 0),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersC23Site79") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersC23Site81") as u32 => (3, 1),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersC23Site80") as u32 || candidate == sv_core::sym!("Row180PhG1ReadersC23Site82") as u32 => (4, 1),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersC23Site83") as u32 => (3, 2),
        candidate if candidate == sv_core::sym!("Row180PhG1ReadersC23ResumeSite89") as u32 => (4, 2),
        _ => return None,
    })
}

impl PhG1Buffers {
    fn c23_read(&mut self, image: usize, site: u32, context: usize, arg: usize) -> Result<u32> {
        ensure!(image != 0, "missing title image");
        let (pair_index, kind) = c23_site(site).context("unknown C23 reader site")?;
        let (key, slots, _) = cells(image, pair_index)?;
        let Some(pair) = self.pairs.get(&key) else {
            return Ok(STOCK);
        };
        ensure!(cold(image, slots)?, "mixed stock/native C23 ownership");
        let Some(root) = pair.root.as_ref() else {
            // After retirement stock sees the cleared (null) cell again. Only the
            // access arm has a null path; the others would dereference it.
            ensure!(kind == 0 && !pair.failed, "C23 reader {site:08X} after retirement");
            return Ok(STOCK);
        };
        let operation = match kind {
            0 => C23Operation::Access { mode: 0x81 },
            1 => {
                let semantic = u16::try_from(arg).context("semantic id out of range")?;
                ensure!(semantic != 0, "unbound semantic reached the bind arm");
                C23Operation::SemanticBind { semantic }
            }
            _ => C23Operation::StateEnumeration {
                recorder: arg,
                callback: context,
            },
        };
        let record_context = if kind == 2 { 0 } else { context };
        let k = (image, site, record_context);
        ensure!(
            self.c23_reads.len() < C23_RECORD_LIMIT || self.c23_reads.contains_key(&k),
            "native C23 recorder is full"
        );
        let entry = self.c23_reads.entry(k).or_insert(C23Read {
            pair: pair_index,
            generation: root.generation,
            operation,
            count: root.count,
            stride: root.stride,
            range: root.range,
            hits: 0,
        });
        if entry.generation != root.generation {
            entry.generation = root.generation;
            entry.hits = 0;
        }
        entry.operation = operation;
        entry.hits = entry.hits.saturating_add(1);
        Ok(NATIVE)
    }
}

/// `(image, site, context, arg)`: 0 stock (cells are real), 1 native record taken,
/// 2 refuse. Context/arg are the site-specific words of the installer table.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_read_c23_row180_ph_g1(
    image: usize,
    site: u32,
    context: usize,
    arg: usize,
) -> u32 {
    bridge(site, "C23 reader", || {
        Ok(with_startup_row180_ph_g1(|_, _, _, bank| {
            bank.c23_read(image, site, context, arg)
        })?
        .unwrap_or(STOCK))
    })
}

/// The command owner resolves a recorded C23 edge and must retain the lease until
/// its recording completes.
pub(crate) fn acquire_c23_read(
    image: usize,
    site: u32,
    context: usize,
) -> Result<Option<(C23Read, Arc<PhG1Buffer>)>> {
    Ok(with_startup_row180_ph_g1(|_, _, _, bank| {
        let Some(&read) = bank.c23_reads.get(&(image, site, context)) else {
            return Ok(None);
        };
        let (key, slots, _) = cells(image, read.pair)?;
        let pair = bank.pairs.get(&key).context("missing C23 read's pair")?;
        ensure!(cold(image, slots)?, "mixed stock/native C23 descriptor use");
        let root = pair.root.as_ref().context("retired C23 root")?;
        ensure!(root.generation == read.generation, "retired C23 generation");
        Ok(Some((read, root.clone())))
    })?
    .flatten())
}
