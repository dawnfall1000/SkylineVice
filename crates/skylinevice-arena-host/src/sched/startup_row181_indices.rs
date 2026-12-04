//! Row 181's two immutable authored UINT16 index buffers. The title still
//! assembles both sources and publishes their scalar counts; no guest object
//! represents the Vulkan backing.

use crate::{
    renderer_resources::with_startup_row181_indices,
    vk_buffers::OwnedBuffer,
    startup_frame_commands::{FrameCommands, FrameGeneration},
    startup_guard_log::effect_bridge_result,
};
use anyhow::{Context, Result, ensure};
use ash::vk::{self, Handle};
use std::{collections::BTreeMap, sync::Arc};

const PE_SHIFT: usize = 0x10000;
const STRIDE: u32 = 2;
const STOCK: u32 = 0;
const NATIVE: u32 = 1;
const STOCK_NULL: u32 = 2;
const TRAP: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub(crate) enum Row181Index {
    Indices36 = 0,
    Indices42 = 1,
}

struct Recipe {
    slot: usize,
    count: u32,

    fingerprint: u64,
}

impl Row181Index {
    fn decode(selector: u32) -> Result<Self> {
        match selector {
            0 => Ok(Self::Indices36),
            1 => Ok(Self::Indices42),
            _ => anyhow::bail!("unknown row 181 index selector {selector}"),
        }
    }

    fn recipe(self) -> Recipe {
        match self {
            // ELF 02C170EF: 09C8D0C0[32], 09C82F00[32], imm64 0x0006000700050005.
            Self::Indices36 => Recipe {
                slot: 0x0be4_5c58,
                count: 36,

                fingerprint: 0xbfc4_c307_30f6_b775,
            },
            // ELF 02C17169: 09C8F980[32], 09C8EFE0[32], 09AC0350[16], imm32 0x00060002.
            Self::Indices42 => Recipe {
                slot: 0x0b3e_fc88,
                count: 42,

                fingerprint: 0xc8d0_e0ee_0ba4_f1b0,
            },
        }
    }
}

struct Publication {
    buffer: Arc<OwnedBuffer>,
    retired: bool,
}

#[derive(Default)]
pub(crate) struct IndexOwners {
    roots: BTreeMap<(usize, Row181Index), Publication>,
    // Replacing a retired root must not free a backing still used by the GPU.
    superseded: Vec<Arc<OwnedBuffer>>,
}

impl IndexOwners {
    pub(crate) fn is_empty(&self) -> bool {
        self.roots.is_empty() && self.superseded.is_empty()
    }

    /// Clear at renderer teardown, after GPU idle and before device destruction.
    pub(crate) fn clear(&mut self) {
        self.roots.clear();
        self.superseded.clear();
    }
}

pub(crate) struct Row181IndexLease {
    buffer: Arc<OwnedBuffer>,
    pub(crate) index_count: u32,
}

impl Row181IndexLease {
    /// Bind at offset zero, using `vk::IndexType::UINT16`.
    pub(crate) fn buffer(&self) -> vk::Buffer {
        self.buffer.handle()
    }

    /// Keep the backing alive through abort or submission fence completion.
    pub(crate) fn retain_for_recording(
        &self,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, Arc::clone(&self.buffer) as Arc<dyn Send + Sync>)
    }
}

/// Only an active native root can be leased. Retired roots still fence legacy
/// consumers, but cannot be used to record new native commands.
pub(crate) fn row181_index(image: usize, kind: Row181Index) -> Result<Option<Row181IndexLease>> {
    Ok(with_startup_row181_indices(|_, _, _, owners| {
        Ok(owners
            .roots
            .get(&(image, kind))
            .filter(|root| !root.retired)
            .map(|root| Row181IndexLease {
                buffer: Arc::clone(&root.buffer),
                index_count: kind.recipe().count,
            }))
    })?
    .flatten())
}

/// # Safety
/// `image` must be the pinned mapped PE with the selected pointer slot readable.
unsafe fn require_empty_guest_slot(image: usize, recipe: &Recipe) -> Result<()> {
    ensure!(image != 0, "missing row 181 title image");
    let slot = image
        .checked_add(PE_SHIFT + recipe.slot)
        .context("row 181 slot address overflow")?;
    // SAFETY: the bridge supplies a live mapped title image for the selected slot.
    let guest = unsafe { (slot as *const usize).read_unaligned() };
    ensure!(guest == 0, "row 181 index guest slot is already occupied");
    Ok(())
}

fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

/// # Safety
/// Only the byte-checked producer cuts (ELF 02C170EF / 02C17169) may call this.
/// `image` is the live mapped PE; `source` must be the initialized original
/// stack payload readable for `byte_len` bytes for this call. The bridge
/// checks the stock descriptor and arguments and serializes guest slot writers.
/// Returns 0 to replay stock, 1 for a native publication, 2 for a handled
/// stock-null failure (no new publication), or 3 to trap. On 1 and 2, the
/// bridge returns RAX=0 to the original continuation and never stores a host
/// handle in the guest shell.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row181_indices(
    image: usize,
    selector: u32,
    source: *const u8,
    count: u32,
    stride: u32,
    byte_len: u32,
) -> u32 {
    effect_bridge_result("row 181 index upload", || {
        let kind = Row181Index::decode(selector)?;
        let recipe = kind.recipe();
        ensure!(
            count == recipe.count && stride == STRIDE && byte_len == recipe.count * STRIDE,
            "row 181 index shape changed: selector {selector}, count {count}, stride {stride}, bytes {byte_len}"
        );
        ensure!(image != 0, "missing row 181 title image");
        let len = byte_len as usize;
        ensure!(
            !source.is_null() && source.addr().checked_add(len).is_some(),
            "invalid row 181 index source span"
        );
        Ok(with_startup_row181_indices(|instance, physical, device, owners| {
            // SAFETY: the bridge supplies the mapped PE and readable payload,
            // and serializes against the title's slot writers.
            unsafe { require_empty_guest_slot(image, &recipe)? };
            let bytes = unsafe { std::slice::from_raw_parts(source, len) };
            let hash = fingerprint(bytes);
            ensure!(
                hash == recipe.fingerprint,
                "row 181 index input {selector} fingerprint {hash:016x} != {:016x}",
                recipe.fingerprint
            );
            let key = (image, kind);
            ensure!(
                owners.roots.get(&key).is_none_or(|root| root.retired),
                "duplicate live row 181 index publication for image {image:#x}, selector {selector}"
            );
            let upload = || -> Result<OwnedBuffer> {
                // SAFETY: this is the live startup physical/logical device;
                // the new buffer has not yet been published or submitted.
                unsafe {
                    let memory = instance.get_physical_device_memory_properties(physical);
                    let mut buffer = OwnedBuffer::allocate(
                        device,
                        &memory,
                        u64::from(byte_len),
                        vk::BufferUsageFlags::INDEX_BUFFER,
                        vk::MemoryPropertyFlags::HOST_VISIBLE,
                    )?;
                    buffer.write_full(bytes)?;
                    Ok(buffer)
                }
            };
            let buffer = match upload() {
                Ok(buffer) => buffer,
                Err(error)
                    if matches!(
                        error.downcast_ref::<vk::Result>().copied(),
                        Some(
                            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                                | vk::Result::ERROR_TOO_MANY_OBJECTS
                                | vk::Result::ERROR_MEMORY_MAP_FAILED
                        )
                    ) =>
                {
                    eprintln!(
                        "SkylineVice row 181 index {selector} image {image:#x}: allocation/upload failed: {error:#}"
                    );
                    return Ok(STOCK_NULL);
                }
                Err(error) => return Err(error),
            };
            let handle = buffer.handle().as_raw();
            if let Some(previous) = owners.roots.insert(
                key,
                Publication {
                    buffer: Arc::new(buffer),
                    retired: false,
                },
            ) {
                owners.superseded.push(previous.buffer);
            }
            eprintln!(
                "SkylineVice row 181 index {selector} image {image:#x}: published VkBuffer={handle:#x}, {count}x{stride}, FNV1a {hash:016x}"
            );
            Ok(NATIVE)
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(TRAP)
}

/// Return nonzero to fence an unlowered reader, even after native retirement.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row181_indices_status(image: usize, selector: u32) -> u32 {
    effect_bridge_result("guard row 181 index consumer", || {
        let kind = Row181Index::decode(selector)?;
        ensure!(image != 0, "missing row 181 title image");
        Ok(with_startup_row181_indices(|_, _, _, owners| {
            let native = owners.roots.contains_key(&(image, kind));
            if native {
                // r36-c1: typed refusal; the bridge executes UD2 next. Readers are
                // 06424BB2 (bind cache, root 36), 062FA395 (three 062FCD80 box
                // draws, root 36) and 062FA412 (fourth box draw, root 42), all in
                // the per-frame job 0369E590. Not lowered: the native root has no
                // engine index object for the 0008DF30 reader draw to resolve.
                eprintln!(
                    "SkylineVice row 181 index consumer refused: selector {selector} has a native root and its \
                     legacy reader (06424BB2 / 062FA395 / 062FA412) is not lowered"
                );
            }
            Ok(u32::from(native))
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(TRAP)
}

/// # Safety
/// The stock retirement cuts (ELF 0699EE8B / 0699EEA8) supply their live mapped
/// PE and selector 0 / 1 and serialize the corresponding guest slot writers.
/// Return 0 to replay stock, 1 for native ownership (including already
/// retired), or 3 to trap. Retired roots stay recognizable and their backing
/// stays alive until renderer teardown, even if the root is recreated.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row181_indices(
    image: usize,
    selector: u32,
) -> u32 {
    effect_bridge_result("row 181 index retire", || {
        let kind = Row181Index::decode(selector)?;
        ensure!(image != 0, "missing row 181 title image");
        Ok(with_startup_row181_indices(|_, _, _, owners| {
            let Some(root) = owners.roots.get_mut(&(image, kind)) else {
                return Ok(STOCK);
            };
            // SAFETY: the bridge supplies and serializes the original live title slot.
            unsafe { require_empty_guest_slot(image, &kind.recipe())? };
            if !root.retired {
                root.retired = true;
                let handle = root.buffer.handle().as_raw();
                eprintln!(
                    "SkylineVice row 181 index {selector} image {image:#x}: retired VkBuffer={handle:#x}"
                );
            }
            Ok(NATIVE)
        })?
        .unwrap_or(STOCK))
    })
    .unwrap_or(TRAP)
}
