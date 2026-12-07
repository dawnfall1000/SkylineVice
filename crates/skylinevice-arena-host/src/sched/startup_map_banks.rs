//! Device-backed host-written fog-of-war geometry banks.
use crate::vk_device::with_startup_device;
use crate::vk_buffers::OwnedBuffer;
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

const SLOT_COUNT: usize = 3;

pub(crate) const VERTEX_STRIDE: usize = 20;
pub(crate) const POSITION_FORMAT: vk::Format = vk::Format::R32G32B32_SFLOAT;
pub(crate) const UV_FORMAT: vk::Format = vk::Format::R32G32_SFLOAT;
pub(crate) const UV_OFFSET: u32 = 12;
pub(crate) const INDEX_TYPE: vk::IndexType = vk::IndexType::UINT16;

#[derive(Clone, Copy)]
enum BankKind {
    Vertex = 0,
    Index = 1,
}

impl BankKind {
    fn from_argument(kind: u32) -> Result<Self> {
        match kind {
            1 => Ok(Self::Vertex),
            2 => Ok(Self::Index),
            _ => anyhow::bail!("unexpected map geometry buffer kind {kind}"),
        }
    }

    fn shell_rva(self) -> usize {
        match self {
            Self::Vertex => (sv_core::sym!("RetailFogGpsVertexBankShell") + 0x10000),
            Self::Index => (sv_core::sym!("RetailFogGpsIndexBankShell") + 0x10000),
        }
    }

    fn gate_rva(self) -> usize {
        match self {
            Self::Vertex => (sv_core::sym!("MapBanksVertexGateRva") + 0x10000),
            Self::Index => (sv_core::sym!("MapBanksIndexGateRva") + 0x10000),
        }
    }

    fn capacity(self) -> usize {
        match self {
            Self::Vertex => 0x870,
            Self::Index => 0x1680,
        }
    }

    fn stride(self) -> usize {
        match self {
            Self::Vertex => VERTEX_STRIDE,
            Self::Index => 2,
        }
    }

    fn usage(self) -> vk::BufferUsageFlags {
        match self {
            Self::Vertex => vk::BufferUsageFlags::VERTEX_BUFFER,
            Self::Index => vk::BufferUsageFlags::INDEX_BUFFER,
        }
    }

    fn mask(self) -> u8 {
        1 << (self as usize)
    }
}

struct Slot {
    buffer: OwnedBuffer,
    elements: Option<usize>,
}

#[derive(Clone, Copy, Default)]
struct Rotation {
    sequence: u32,
    epoch: u32,
}

impl Rotation {
    // At 0133E939 the low dword increments once for a different write epoch.
    fn begin_write(&mut self, epoch: u32) -> usize {
        if self.epoch != epoch {
            self.sequence = self.sequence.wrapping_add(1);
            self.epoch = epoch;
        }
        self.slot(self.sequence)
    }

    // At 0021EC65 a reader on an older epoch selects the previous slot.
    fn read_slot(&self, epoch: u32) -> usize {
        self.slot(
            self.sequence
                .wrapping_add(if self.epoch > epoch { 2 } else { 0 }),
        )
    }

    fn slot(&self, sequence: u32) -> usize {
        sequence as usize % SLOT_COUNT
    }
}

struct Bank {
    image: usize,
    shell: usize,
    slots: [Arc<Slot>; SLOT_COUNT],
    rotation: Rotation,
}

impl Bank {
    fn create(
        image: usize,
        shell: usize,
        kind: BankKind,
        device: &Device,
        memory: &vk::PhysicalDeviceMemoryProperties,
    ) -> Result<Self> {
        let bytes = (kind.capacity() * kind.stride()) as u64;
        let create = || -> Result<Arc<Slot>> {
            let buffer = unsafe {
                OwnedBuffer::allocate(
                    device,
                    memory,
                    bytes,
                    kind.usage(),
                    vk::MemoryPropertyFlags::HOST_VISIBLE,
                )
            }?;
            // Stock passes no source. The scheduled CPU upload writes the
            // used prefix before its count becomes visible to the draw.
            Ok(Arc::new(Slot {
                buffer,
                elements: None,
            }))
        };
        Ok(Self {
            image,
            shell,
            slots: [create()?, create()?, create()?],
            rotation: Rotation::default(),
        })
    }

    fn owns(&self, image: *const u8, shell: *const u8) -> bool {
        self.image == image.addr() && self.shell == shell.addr()
    }
}

static BANKS: Mutex<[Option<Bank>; 2]> = Mutex::new([None, None]);

/// The stock shells remain live, but the guarded CPU writer and draw must not
/// dereference their empty guest child slots after native publication.
#[unsafe(no_mangle)]
pub static skylinevice_startup_map_bank_ready_mask: AtomicU8 = AtomicU8::new(0);

/// Original SysV arguments plus the mapped title image as the seventh argument.
/// 1 succeeds, 0 returns stock AL=false (gate disabled or allocation refusal),
/// and 2 diagnoses invalid native input before a legacy operation.
///
/// # Safety
/// Only the opcode-checked producer at ELF 0363C291 or 0363C2F6 may supply
/// these arguments. Its published allocator-owned shell must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_map_bank(
    shell: *mut u8,
    flags: u32,
    count: u32,
    stride: u32,
    mode: u32,
    kind: u32,
    image: *const u8,
) -> u32 {
    effect_bridge_result("startup map geometry bank", || {
        ensure!(!image.is_null() && !shell.is_null(), "missing map geometry shell");
        let kind = BankKind::from_argument(kind)?;
        let published = unsafe { image.add(kind.shell_rva()).cast::<*mut u8>().read_unaligned() };
        let enabled = unsafe { image.add(kind.gate_rva()).read() } != 0;
        ensure!(
            published == shell && flags == 3 && mode == 1
                && stride as usize == kind.stride()
                && count as usize == if enabled { kind.capacity() } else { 0 },
            "unexpected map geometry bank producer inputs"
        );
        let cold_slots = unsafe { std::slice::from_raw_parts(shell, 0x18) };
        ensure!(
            cold_slots.iter().all(|&byte| byte == 0),
            "map geometry shell has live legacy children"
        );

        let mut banks = BANKS.lock().ok().context("map geometry bank lock poisoned")?;
        let slot = &mut banks[kind as usize];
        let rotation = if let Some(previous) = slot {
            ensure!(previous.owns(image, shell), "map geometry shell identity changed");
            previous.rotation
        } else {
            let mode_word = unsafe { shell.add(0x18).cast::<u32>().read_unaligned() };
            let tail = unsafe { std::slice::from_raw_parts(shell.add(0x1c), 0x24) };
            ensure!(
                matches!(mode_word, 0 | 3) && tail.iter().all(|&byte| byte == 0),
                "map geometry shell is not a cold or failed title owner"
            );
            Rotation::default()
        };
        // Stock retires old children before attempting the new allocation.
        skylinevice_startup_map_bank_ready_mask.fetch_and(!kind.mask(), Ordering::Release);
        drop(slot.take());
        unsafe { shell.add(0x18).cast::<u32>().write_unaligned(flags) };
        if !enabled {
            return Ok(0);
        }

        with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut bank = match Bank::create(image.addr(), shell.addr(), kind, device, &memory) {
                Err(error) if matches!(
                    error.downcast_ref::<vk::Result>().copied(),
                    Some(vk::Result::ERROR_OUT_OF_HOST_MEMORY
                        | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                        | vk::Result::ERROR_TOO_MANY_OBJECTS)
                ) => {
                    eprintln!("SkylineVice map geometry allocation refused: {error:#}");
                    return Ok(0);
                }
                ready => ready?,
            };
            bank.rotation = rotation;
            eprintln!(
                "SkylineVice retained {} map geometry slots for shell {:#x}, {} elements of {} bytes",
                SLOT_COUNT, shell.addr(), count, stride
            );
            *slot = Some(bank);
            skylinevice_startup_map_bank_ready_mask.fetch_or(kind.mask(), Ordering::Release);
            Ok(1)
        })
    })
    .unwrap_or(2)
}

/// Detach the native children after all writer entry points have quiesced.
/// Existing recording and submission leases still own their child buffers.
/// Return 1 when detached, 0 for a shell without a native bank, 2 on mismatch.
///
/// # Safety
/// Use at a verified shell release before the title clears its publication.
/// This callable does not free or write the stock shell.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_map_bank(
    shell: *const u8,
    kind: u32,
    image: *const u8,
) -> u32 {
    effect_bridge_result("retire startup map geometry bank", || {
        ensure!(
            !image.is_null() && !shell.is_null(),
            "missing map geometry shell"
        );
        let kind = BankKind::from_argument(kind)?;
        let mut banks = BANKS
            .lock()
            .ok()
            .context("map geometry bank lock poisoned")?;
        let slot = &mut banks[kind as usize];
        let Some(bank) = slot else { return Ok(0) };
        ensure!(
            bank.owns(image, shell)
                && unsafe {
                    image
                        .add(kind.shell_rva())
                        .cast::<*const u8>()
                        .read_unaligned()
                } == shell,
            "map geometry release owner mismatch"
        );
        skylinevice_startup_map_bank_ready_mask.fetch_and(!kind.mask(), Ordering::Release);
        drop(slot.take());
        Ok(1)
    })
    .unwrap_or(2)
}

/// Consume the real stock writer's two CPU spans. The caller publishes the
/// stock completion flag only after both writes succeed. Host writes and
/// noncoherent flushes precede queue submission for the selected children.
pub(crate) fn write_map_geometry(
    image: usize,
    epoch: u32,
    vertices: &[u8],
    indices: &[u8],
) -> Result<()> {
    for (kind, bytes) in [(BankKind::Vertex, vertices), (BankKind::Index, indices)] {
        ensure!(
            bytes.len().is_multiple_of(kind.stride())
                && bytes.len() <= kind.capacity() * kind.stride(),
            "map geometry upload exceeds its element layout"
        );
    }
    let mut banks = BANKS
        .lock()
        .ok()
        .context("map geometry bank lock poisoned")?;
    let [vertex, index] = &mut *banks;
    let vertex = vertex.as_mut().context("missing map vertex bank")?;
    let index = index.as_mut().context("missing map index bank")?;
    ensure!(
        vertex.image == image && index.image == image,
        "map geometry writer generation mismatch"
    );

    // Preview the transition so busy slots leave both ring selectors intact.
    let mut vertex_rotation = vertex.rotation;
    let mut index_rotation = index.rotation;
    let vertex_slot = vertex_rotation.begin_write(epoch);
    let index_slot = index_rotation.begin_write(epoch);
    let vertex_target =
        Arc::get_mut(&mut vertex.slots[vertex_slot]).context("map vertex slot still in flight")?;
    let index_target =
        Arc::get_mut(&mut index.slots[index_slot]).context("map index slot still in flight")?;
    vertex_target.elements = None;
    index_target.elements = None;
    unsafe {
        vertex_target.buffer.write_prefix(vertices)?;
        index_target.buffer.write_prefix(indices)?;
    }
    vertex_target.elements = Some(vertices.len() / VERTEX_STRIDE);
    index_target.elements = Some(indices.len() / BankKind::Index.stride());
    vertex.rotation = vertex_rotation;
    index.rotation = index_rotation;
    Ok(())
}

pub(crate) struct MapGeometry {
    vertex: Arc<Slot>,
    index: Arc<Slot>,
    pub(crate) index_count: u32,
}

impl MapGeometry {
    pub(crate) fn vertex_buffer(&self) -> vk::Buffer {
        self.vertex.buffer.handle()
    }

    pub(crate) fn index_buffer(&self) -> vk::Buffer {
        self.index.buffer.handle()
    }
}

/// Hold the returned object with the frame's recorded resources through
/// submission retirement. This keeps both slots immutable until completion.
pub(crate) fn read_map_geometry(image: usize, epoch: u32, index_count: u32) -> Result<MapGeometry> {
    let banks = BANKS
        .lock()
        .ok()
        .context("map geometry bank lock poisoned")?;
    let vertex = banks[BankKind::Vertex as usize]
        .as_ref()
        .context("missing map vertex bank")?;
    let index = banks[BankKind::Index as usize]
        .as_ref()
        .context("missing map index bank")?;
    ensure!(
        vertex.image == image && index.image == image,
        "map geometry reader generation mismatch"
    );
    let vertex = &vertex.slots[vertex.rotation.read_slot(epoch)];
    let index = &index.slots[index.rotation.read_slot(epoch)];
    ensure!(
        vertex.elements.is_some_and(|count| count != 0)
            && index.elements == Some(index_count as usize)
            && index_count != 0,
        "map geometry draw count does not match the published child"
    );
    Ok(MapGeometry {
        vertex: Arc::clone(vertex),
        index: Arc::clone(index),
        index_count,
    })
}
