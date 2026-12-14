//! Device-local ordinal constants for the reflected GpuParticleUpdate row.
//!
//! Retail ELF 0x02C248AB submits the descriptor built by the unchanged parser
//! at 0x02C24832..0x02C24855. The class-3 parent supplies a 0x80-byte range.
//! Only the first 29 dwords are initialized by the parser for this row.
//! Context constant-buffer bindings at 0x00268379, 0x00B72C0D and 0x08D2E4E0
//! consume the root at 0x0E7744E0. The DF69 state buffers have separate owners.

use crate::startup_guard_log::effect_bridge_result;
use super::startup_particle_effects::skylinevice_startup_particle_effects_native;
use crate::stream_upload::with_eager_texture_upload;
use crate::vk_buffers::OwnedBuffer;
use crate::stream_upload::{AccessScope, BufferTarget, UploadCopy, UploadPoint};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

const ELF_TO_PE: usize = 0x1_0000;
static TITLE_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ParticleOrdinalsTitleRoot"));
static REFLECTED_COUNT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("ParticleOrdinalsReflectedCount"));
static SHELL_VTABLE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("CameraConstantResourceRecordVtable"));
const RECORDS: u32 = 8;
const STRIDE: u32 = 16;
const ORDINALS: u16 = 29;
const INITIALIZED: usize = ORDINALS as usize * size_of::<u32>();
const BYTES: u64 = RECORDS as u64 * STRIDE as u64;

static TABLE: Mutex<Option<PublishedTable>> = Mutex::new(None);

struct PublishedTable {
    image: usize,
    shell: usize,
    table: Arc<ParticleOrdinals>,
}

pub(crate) struct ParticleOrdinals {
    buffer: Arc<OwnedBuffer>,
    upload: UploadPoint,
}

impl ParticleOrdinals {
    /// Consume on the renderer queue after the upload and retain the acquired
    /// owner through the recording's GPU last use.
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.buffer.handle())
            .range(BYTES)
    }

    pub(crate) fn upload_point(&self) -> UploadPoint {
        self.upload
    }
}

pub(crate) fn startup_particle_ordinals(image: usize) -> Result<Arc<ParticleOrdinals>> {
    TABLE
        .lock()
        .ok()
        .context("particle ordinal table lock poisoned")?
        .as_ref()
        .filter(|table| table.image == image)
        .map(|table| Arc::clone(&table.table))
        .context("missing native particle ordinal table")
}

fn upload_ordinals(source: &[u8]) -> Result<ParticleOrdinals> {
    with_eager_texture_upload(|instance, physical, device, _, uploads| {
        uploads.collect()?;
        let source = uploads.arena().reserve(source.len(), 4)?.fill(source)?;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let buffer = Arc::new(unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                BYTES,
                vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?
        });
        let mut batch = vec![UploadCopy::Buffer(
            source,
            BufferTarget {
                buffer: buffer.handle(),
                capacity: BYTES,
                offset: 0,
                before: AccessScope::NONE,
                after: AccessScope {
                    stages: vk::PipelineStageFlags2::ALL_COMMANDS,
                    access: vk::AccessFlags2::UNIFORM_READ,
                },
                owner: buffer.clone(),
            },
        )];
        let upload = unsafe { uploads.submit(&mut batch) }?;
        Ok(ParticleOrdinals { buffer, upload })
    })
}

/// 0 executes the original initialization call and its failure behavior.
/// 1 rejoins at 0x02C248B0 with AL=1. 2 guards inconsistent ownership.
/// The shell remains a stock CPU allocation and is freed by stock cleanup.
///
/// # Safety
/// Only the byte-checked hook at ELF 0x02C248AB supplies these arguments.
/// The title image, published shell and stack source descriptor are live.
/// The parser initialized the first 29 dwords of the descriptor's source.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_particle_ordinals(
    image: *mut u8,
    shell: *mut u8,
    count: u32,
    stride: u32,
    source_desc: *const u8,
    mode: u32,
) -> u32 {
    effect_bridge_result("startup particle ordinal table", || {
        let mut active = TABLE
            .lock()
            .ok()
            .context("particle ordinal table lock poisoned")?;
        ensure!(active.is_none(), "particle ordinal table already published");
        if skylinevice_startup_particle_effects_native.load(Ordering::Acquire) == 0
            || image.is_null()
            || shell.is_null()
            || source_desc.is_null()
            || (count, stride, mode) != (RECORDS, STRIDE, 4)
        {
            return Ok(0);
        }
        let title_root = unsafe {
            image
                .add(*TITLE_ROOT + ELF_TO_PE)
                .cast::<*mut u8>()
                .read_unaligned()
        };
        let reflected_count = unsafe {
            image
                .add(*REFLECTED_COUNT + ELF_TO_PE)
                .cast::<u16>()
                .read_unaligned()
        };
        if title_root != shell || reflected_count != ORDINALS {
            return Ok(0);
        }
        let vtable = unsafe { shell.cast::<*mut u8>().read_unaligned() };
        let old_count = unsafe { shell.add(8).cast::<u32>().read_unaligned() };
        let old_backing = unsafe { shell.add(0x18).cast::<usize>().read_unaligned() };
        if vtable != unsafe { image.add(*SHELL_VTABLE + ELF_TO_PE) }
            || old_count != 0
            || old_backing != 0
        {
            return Ok(0);
        }
        let capacity = unsafe { source_desc.add(8).cast::<u64>().read_unaligned() };
        let source = unsafe { source_desc.cast::<*const u8>().read_unaligned() };
        if capacity != BYTES || source.is_null() {
            return Ok(0);
        }
        // The stock vector stores do not initialize the last three lanes.
        // Leave those padding bytes undefined in device memory as well.
        let source = unsafe { std::slice::from_raw_parts(source, INITIALIZED) };
        let Some(table) = effect_bridge_result("upload reflected particle ordinals", || {
            upload_ordinals(source)
        }) else {
            return Ok(0);
        };
        *active = Some(PublishedTable {
            image: image.addr(),
            shell: shell.addr(),
            table: Arc::new(table),
        });
        Ok(1)
    })
    .unwrap_or(2)
}

/// Remove native publication, then let ELF 0x081E502A destroy and clear the
/// original shell. 0 replays the original cleanup and 2 guards a mismatch.
/// The upload and accepted consumer recordings retain their own owners.
///
/// # Safety
/// The checked cleanup hook supplies the same live title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_startup_particle_ordinals(image: *mut u8) -> u32 {
    effect_bridge_result("retire startup particle ordinals", || {
        let mut active = TABLE
            .lock()
            .ok()
            .context("particle ordinal table lock poisoned")?;
        if let Some(table) = active.as_ref() {
            ensure!(
                table.image == image.addr(),
                "particle ordinal table image changed"
            );
            let shell = unsafe {
                image
                    .add(*TITLE_ROOT + ELF_TO_PE)
                    .cast::<usize>()
                    .read_unaligned()
            };
            ensure!(table.shell == shell, "particle ordinal table shell changed");
            drop(active.take());
        }
        Ok(0)
    })
    .unwrap_or(2)
}
