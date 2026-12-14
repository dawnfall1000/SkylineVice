//! Four authored mesh builders reached from the row 180 initializer.

use crate::startup_guard_log::effect_bridge_result;
use crate::{
    vk_device::with_startup_device,
    vk_buffers::OwnedBuffer,
    startup_frame_commands::{FrameCommands, FrameGeneration},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU8, Ordering},
};

const PE: usize = 0x10000;
static INITIALIZER_RETURN: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180GeometryInitializerReturn"));
static SLOTS: std::sync::LazyLock<[usize; 4]> =
    std::sync::LazyLock::new(|| [sv_core::sym!("Row180GeometrySlot0"), sv_core::sym!("WitnessR51S11ProbesG100"), sv_core::sym!("Row180GeometrySlot2"), sv_core::sym!("Row180GeometrySlot3")]);
static BUILDER_RETURNS: std::sync::LazyLock<[usize; 4]> =
    std::sync::LazyLock::new(|| [sv_core::sym!("Row180GeometryBuilderReturn0"), sv_core::sym!("Row180GeometryBuilderReturn1"), sv_core::sym!("Row180GeometryBuilderReturn2"), sv_core::sym!("Row180GeometryBuilderReturn3")]);
static PARENT_RETURNS: std::sync::LazyLock<[usize; 4]> =
    std::sync::LazyLock::new(|| [sv_core::sym!("Row180GeometryParentReturn0"), sv_core::sym!("Row180GeometryParentReturn1"), sv_core::sym!("Row180GeometryParentReturn2"), sv_core::sym!("Row180GeometryParentReturn3")]);
const COUNTS: [[u32; 2]; 4] = [[256, 1440], [24, 36], [32, 180], [130, 768]];
const STRIDES: [u32; 2] = [24, 2];
static ALLOCATOR: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180GpuScratchCommandStorageAllocator"));
const INDEX_FINGERPRINTS: [u64; 4] = [
    0x87bc_ddba_589c_75e5,
    0x8407_c22e_2ea3_b795,
    0x3499_a414_e369_eba5,
    0x20c6_d388_51df_2815,
];

struct Mesh {
    shell: usize,
    buffers: [Option<Arc<OwnedBuffer>>; 2],
}

struct Bank {
    image: usize,
    next: usize,
    meshes: [Option<Mesh>; 4],
}

struct State {
    active: Option<Bank>,
    retired_shells: Option<(usize, [usize; 4])>,
}

static BANK: Mutex<State> = Mutex::new(State {
    active: None,
    retired_shells: None,
});

#[unsafe(no_mangle)]
pub static skylinevice_startup_row180_geometry_native: AtomicU8 = AtomicU8::new(0);

pub(crate) struct Row180Geometry {
    vertex: Arc<OwnedBuffer>,
    index: Arc<OwnedBuffer>,
    pub(crate) index_count: u32,
}

impl Row180Geometry {
    pub(crate) fn vertex(&self) -> vk::Buffer {
        self.vertex.handle()
    }

    pub(crate) fn index(&self) -> vk::Buffer {
        self.index.handle()
    }

    /// The two buffer leases, for a job recording's `retain` (through its fence).
    pub(crate) fn leases(&self) -> [crate::startup_reader_chokes::Lease; 2] {
        [self.vertex.clone(), self.index.clone()]
    }

    /// Binding uses 24-byte vertex records and UINT16 indices. Keep these
    /// references through the submission fence, including across teardown.
    pub(crate) fn retain_for_recording(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.vertex.clone())?;
        commands.retain(frame, self.index.clone())
    }
}

/// The retained Vulkan buffers of bank mesh `mesh_index` (builder order
/// F28, F30, F38, F40) for the live `image`. `Ok(None)`: that mesh or one of
/// its streams has no native buffer (stock-owned or failed allocation).
pub(crate) fn geometry(image: usize, mesh_index: usize) -> Result<Option<Row180Geometry>> {
    ensure!(mesh_index < 4, "row 180 mesh index {mesh_index} outside the bank");
    let state = BANK.lock().ok().context("row 180 geometry owner poisoned")?;
    let Some(bank) = state.active.as_ref().filter(|bank| bank.image == image) else {
        return Ok(None);
    };
    let Some(Mesh { buffers: [Some(vertex), Some(index)], .. }) = &bank.meshes[mesh_index] else {
        return Ok(None);
    };
    Ok(Some(Row180Geometry {
        vertex: vertex.clone(),
        index: index.clone(),
        index_count: COUNTS[mesh_index][1],
    }))
}

unsafe fn read<T: Copy>(base: usize, offset: usize) -> T {
    unsafe { (base as *const u8).add(offset).cast::<T>().read_unaligned() }
}

/// # Safety
/// The byte-checked bridge supplies the live mesh allocator frame, stock CPU
/// metadata shell, and logical engine upload descriptor before either upload.
/// The frame chain and the descriptor/source spans must remain readable.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_upload_row180_geometry(
    image: usize,
    frame: usize,
    stream: u32,
    count_and_stride: u64,
    shell: usize,
    descriptor: usize,
) -> u32 {
    effect_bridge_result("row 180 geometry upload", || {
        ensure!(image != 0 && frame != 0, "missing mesh allocator frame");
        let caller = unsafe { read::<usize>(frame, 8) };
        let Some(mesh_index) = BUILDER_RETURNS.iter().position(|&elf| caller == image + PE + elf) else {
            return Ok(0);
        };
        let builder = unsafe { read::<usize>(frame, 0) };
        let parent = unsafe { read::<usize>(builder, 0) };
        if unsafe { read::<usize>(builder, 8) } != image + PE + PARENT_RETURNS[mesh_index]
            || unsafe { read::<usize>(parent, 8) } != image + PE + (*INITIALIZER_RETURN) {
            return Ok(0);
        }
        // Keep the original abnormal stock outcome if its CPU shell allocation failed.
        if shell == 0 { return Ok(0) }
        let stream = stream as usize;
        ensure!(stream < 2 && descriptor != 0, "invalid geometry stream");
        let count = count_and_stride as u32;
        let stride = (count_and_stride >> 32) as u32;
        ensure!(count == COUNTS[mesh_index][stream] && stride == STRIDES[stream],
            "row 180 mesh {mesh_index} stream {stream} has changed count or stride");
        let byte_count = count as usize * stride as usize;
        let source = unsafe { read::<usize>(descriptor, 0) };
        ensure!(source != 0 && source.checked_add(byte_count).is_some()
            && unsafe { read::<usize>(descriptor, 8) } == byte_count
            && unsafe { std::slice::from_raw_parts((descriptor + 0x10) as *const u8, 0x15) }
                .iter().all(|&byte| byte == 0), "invalid geometry source span");
        let bytes = unsafe { std::slice::from_raw_parts(source as *const u8, byte_count) };
        let fingerprint = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte|
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3));
        if stream == 0 {
            ensure!(bytes.chunks_exact(4).all(|word|
                f32::from_le_bytes(word.try_into().unwrap()).is_finite()), "nonfinite authored vertex");
            // This builder uses only literal vertex data. The other three
            // preserve their original math results and log the exact input.
            ensure!(mesh_index != 1 || fingerprint == 0x53a5_9d67_43eb_96a5,
                "literal mesh vertex fingerprint changed");
        } else {
            ensure!(bytes.chunks_exact(2).all(|word|
                u32::from(u16::from_le_bytes(word.try_into().unwrap())) < COUNTS[mesh_index][0]),
                "authored index exceeds its vertex span");
            ensure!(
                fingerprint == INDEX_FINGERPRINTS[mesh_index],
                "row 180 mesh {mesh_index} index fingerprint {fingerprint:016x} differs from {:016x}",
                INDEX_FINGERPRINTS[mesh_index],
            );
        }
        let mut active = BANK.lock().ok().context("row 180 geometry owner poisoned")?;
        // Stock leaves its old CPU slots in place after freeing the shells.
        // Compare that previous generation's exact identities before reuse.
        let previous = active.retired_shells.filter(|&(prior, _)| prior == image)
            .map_or(0, |(_, shells)| shells[mesh_index]);
        ensure!(unsafe { read::<usize>(image, PE + SLOTS[mesh_index]) } == previous,
            "row 180 geometry has an unexpected prior CPU shell");
        let bank = active.active.get_or_insert_with(|| Bank { image, next: 0, meshes: Default::default() });
        ensure!(bank.image == image && bank.next == 2 * mesh_index + stream, "geometry upload order changed");
        let mesh = bank.meshes[mesh_index].get_or_insert_with(|| Mesh { shell, buffers: Default::default() });
        ensure!(mesh.shell == shell, "geometry stream changed its CPU shell");

        let usage = if stream == 0 { vk::BufferUsageFlags::VERTEX_BUFFER } else { vk::BufferUsageFlags::INDEX_BUFFER };
        let result = with_startup_device(|instance, physical, device| {
            let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
            let mut buffer = unsafe { OwnedBuffer::allocate(device, &memory, byte_count as u64,
                usage, vk::MemoryPropertyFlags::HOST_VISIBLE)? };
            unsafe { buffer.write_full(bytes)? };
            Ok(buffer)
        });
        let status = match result {
            Ok(buffer) => {
                mesh.buffers[stream] = Some(Arc::new(buffer));
                eprintln!("SkylineVice retained row 180 mesh {mesh_index} stream {stream}: {count}x{stride}, FNV1a {fingerprint:016x}");
                1
            }
            Err(error) if matches!(error.downcast_ref::<vk::Result>().copied(),
                Some(vk::Result::ERROR_OUT_OF_HOST_MEMORY | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY |
                     vk::Result::ERROR_TOO_MANY_OBJECTS)) => {
                let allocator = unsafe { read::<usize>(image, PE + (*ALLOCATOR)) };
                ensure!(allocator != 0, "missing stock geometry allocation policy");
                eprintln!("SkylineVice row 180 mesh {mesh_index} stream {stream} allocation failed: {error:#}");
                if unsafe { read::<u8>(allocator, 0x18) } == 1 { 4 } else { 3 }
            }
            Err(error) => return Err(error),
        };
        bank.next += 1;
        skylinevice_startup_row180_geometry_native.fetch_or(1 << mesh_index, Ordering::Release);
        Ok(status)
    }).unwrap_or(2)
}

/// # Safety
/// The original teardown supplies its mapped image before the first shell
/// destructor. Recorded native work must retain its own buffer references.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_geometry(image: usize) -> bool {
    effect_bridge_result("row 180 geometry retire", || {
        let mut active = BANK
            .lock()
            .ok()
            .context("row 180 geometry owner poisoned")?;
        if let Some(bank) = active.active.as_ref() {
            ensure!(
                bank.image == image && bank.next == 8,
                "foreign or incomplete row 180 geometry retirement"
            );
            for (&slot, mesh) in SLOTS.iter().zip(&bank.meshes) {
                ensure!(
                    mesh.as_ref().is_some_and(
                        |mesh| unsafe { read::<usize>(image, PE + slot) } == mesh.shell
                    ),
                    "row 180 mesh shell changed before retirement"
                );
            }
            let shells = std::array::from_fn(|i| bank.meshes[i].as_ref().unwrap().shell);
            active.retired_shells = Some((image, shells));
        }
        let retired = active.active.take();
        skylinevice_startup_row180_geometry_native.store(0, Ordering::Release);
        drop(active);
        drop(retired);
        Ok(())
    })
    .is_some()
}
