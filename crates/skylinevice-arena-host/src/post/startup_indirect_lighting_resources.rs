//! Native ownership for the four indirect-lighting startup buffers.

use sv_core::startup_guard_log::effect_bridge_result;
use sv_core::startup_title_memory::read_title_memory;
use super::startup_indirect_lighting::selectors_are_native;
use sv_vkcore::vk_device::with_startup_device;
use sv_vkcore::vk_buffers::OwnedBuffer;
use sv_frame::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

const PE_SHIFT: usize = 0x10000;

struct Recipe {
    group: usize,
    root: usize,
    count: u32,
    stride: u32,
    heap_result: bool,
}

const RECIPES_COUNT: usize = 4;
static RECIPES: std::sync::LazyLock<[Recipe; RECIPES_COUNT]> = std::sync::LazyLock::new(|| {
    [
        Recipe {
            group: 0,
            root: sv_core::sym!("IndirectLightingRootReadsGlobal23"),
            count: 0x23,
            stride: 0x10,
            heap_result: false,
        },
        Recipe {
            group: 1,
            root: sv_core::sym!("IndirectLightingRootReadsGlobal24"),
            count: 0x22,
            stride: 0x10,
            heap_result: false,
        },
        Recipe {
            group: 2,
            root: sv_core::sym!("IndirectLightingRootReadsGlobal25"),
            count: 0x34,
            stride: 0x10,
            heap_result: false,
        },
        Recipe {
            group: 0,
            root: sv_core::sym!("IndirectLightingRootReadsGlobal26"),
            count: 0x1c,
            stride: 0x80,
            heap_result: true,
        },
    ]
});

pub(crate) struct IndirectLightingBuffer {
    backing: OwnedBuffer,
    size: u64,
}

impl IndirectLightingBuffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.backing.handle())
            .range(self.size)
    }

    pub(crate) fn retain_for_recording(
        self: &Arc<Self>,
        commands: &mut FrameCommands,
        frame: FrameGeneration,
    ) -> Result<()> {
        commands.retain(frame, self.clone())
    }
}

struct Owner {
    image: usize,
    backing: Option<Arc<IndirectLightingBuffer>>,
}

static OWNERS: Mutex<[Option<Owner>; RECIPES_COUNT]> = Mutex::new([const { None }; RECIPES_COUNT]);

/// Acquire a native binding by the original engine-owned root address.
pub(crate) fn acquire(image: usize, root: usize) -> Result<Option<Arc<IndirectLightingBuffer>>> {
    let index = RECIPES
        .iter()
        .position(|recipe| recipe.root == root)
        .context("unknown indirect lighting root")?;
    let owners = OWNERS
        .lock()
        .map_err(|_| anyhow::anyhow!("indirect lighting owner lock poisoned"))?;
    let Some(owner) = &owners[index] else {
        return Ok(None);
    };
    ensure!(owner.image == image, "indirect lighting image changed");
    Ok(owner.backing.clone())
}

#[repr(C)]
struct CallRegisters {
    _r11: usize,
    _r10: usize,
    r9: usize,
    r8: usize,
    rdi: usize,
    rsi: usize,
    rdx: usize,
    rcx: usize,
}

fn initialize(bytes: &[u8]) -> Result<Arc<IndirectLightingBuffer>> {
    let size = bytes.len() as u64;
    with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            size <= u64::from(limits.max_storage_buffer_range),
            "indirect lighting storage range unsupported"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_DST;
        let mut backing = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                size,
                usage,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?
        };
        unsafe { backing.write_full(bytes)? };
        Ok(Arc::new(IndirectLightingBuffer { backing, size }))
    })
}

fn allocation_refused(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

/// EAX 0 replays stock, 1 supplies the native resource, 2 rejects a changed
/// contract, and 3 reports native allocation failure to the original caller.
///
/// The byte-checked installer supplies the saved register frame of the stock
/// call. These sites copy scratch bytes before the reservation dies.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_indirect_lighting_resource(
    image: *const u8,
    index: usize,
    saved: *const u8,
) -> u32 {
    effect_bridge_result("indirect lighting resource", || {
        let recipe = RECIPES
            .get(index)
            .context("unknown indirect lighting recipe")?;
        if !selectors_are_native(recipe.group) {
            return Ok(0);
        }
        ensure!(
            !image.is_null() && !saved.is_null(),
            "missing indirect lighting call frame"
        );
        let args = unsafe { &*saved.cast::<CallRegisters>() };
        // The saved registers include RAX and flags, followed by the red zone.
        let sp = unsafe { saved.add(0xd0) };
        let word = |p: *const u8| unsafe { p.cast::<usize>().read_unaligned() };
        let root = unsafe { image.add(PE_SHIFT + recipe.root) };
        let source = if recipe.heap_result {
            ensure!(
                (
                    args.rdi as u32,
                    args.rsi as u32,
                    args.rdx as u32,
                    args.r8 as u32,
                    args.r9 as u32
                ) == (recipe.stride, recipe.count, 1, 0x108, 0),
                "changed indirect probe view inputs"
            );
            // The native buffer is the structured (engine 0x2D) full-range view.
            ensure!(
                word(sp) == 0x2d
                    && word(unsafe { sp.add(8) }) == 0
                    && word(unsafe { sp.add(16) }) == 0,
                "changed indirect probe view mode"
            );
            if word(root) != 0 {
                sv_core::startup_guard_log::observe_once("indirect probe view stock owner", recipe.root as u64, || {
                    format!("indirect probe view root ELF {:#x} already holds {:#x}; native buffer published", recipe.root, word(root))
                });
            }
            args.rcx as *const u8
        } else {
            ensure!(
                args.rdi == root.addr()
                    && (
                        args.rsi as u32,
                        args.rdx as u32,
                        args.rcx as u32,
                        args.r9 as u32
                    ) == (recipe.count, recipe.stride, 1, 0x104)
                    && word(sp) == 0,
                "changed indirect structured backing inputs"
            );
            let stock_owner = unsafe { root.add(8).cast::<u32>().read_unaligned() };
            if stock_owner != 0 {
                sv_core::startup_guard_log::observe_once("indirect structured backing stock owner", recipe.root as u64, || {
                    format!("indirect structured backing ELF {:#x} has stock owner word {stock_owner:#x}; native buffer published", recipe.root)
                });
            }
            args.r8 as *const u8
        };
        let mut desc = [0; 0x25];
        read_title_memory(source, &mut desc)?;
        let data = usize::from_le_bytes(desc[..8].try_into()?);
        let size = (recipe.count * recipe.stride) as usize;
        let delta = if recipe.heap_result { 0x20 } else { 0x10 };
        ensure!(
            data == sp.addr() + delta
                && usize::from_le_bytes(desc[8..16].try_into()?) == size
                && desc[16..].iter().all(|&byte| byte == 0),
            "changed indirect lighting scratch or borrowed backing"
        );
        let mut owners = OWNERS
            .lock()
            .map_err(|_| anyhow::anyhow!("indirect lighting owner lock poisoned"))?;
        if owners[index].is_some() {
            // Recorded bindings retain their Arc; the new title data replaces the owner.
            sv_core::startup_guard_log::observe_once("indirect lighting owner replaced", index as u64, || {
                format!("indirect lighting resource ELF {:#x} created again without retirement; native owner replaced", recipe.root)
            });
        }
        let mut bytes = vec![0; size];
        read_title_memory(data as *const u8, &mut bytes)?;
        let backing = match initialize(&bytes) {
            Ok(backing) => Some(backing),
            Err(error) if allocation_refused(&error) => {
                eprintln!(
                    "SkylineVice indirect lighting backing failed at ELF {:#x}: {error:#}",
                    recipe.root
                );
                None
            }
            Err(error) => return Err(error),
        };
        let status = if backing.is_some() {
            eprintln!(
                "SkylineVice retained indirect lighting buffer ELF {:#x}, {} x {} bytes",
                recipe.root, recipe.count, recipe.stride
            );
            1
        } else {
            3
        };
        owners[index] = Some(Owner {
            image: image.addr(),
            backing,
        });
        Ok(status)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_indirect_lighting_resource(
    image: *const u8,
    index: usize,
) -> u32 {
    effect_bridge_result("indirect lighting resource consumer", || {
        let recipe = RECIPES
            .get(index)
            .context("unknown indirect lighting consumer")?;
        let owners = OWNERS
            .lock()
            .map_err(|_| anyhow::anyhow!("indirect lighting owner lock poisoned"))?;
        let Some(owner) = &owners[index] else {
            return Ok(0);
        };
        let _ = image;
        if recipe.heap_result && owner.backing.is_none() {
            return Ok(0); // The original heap factory returned null.
        }
        anyhow::bail!(
            "indirect lighting GPU consumer still needs native binding for ELF {:#x}",
            recipe.root
        )
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_indirect_lighting_resource(
    _image: *const u8,
    index: usize,
) -> u32 {
    effect_bridge_result("indirect lighting resource retirement", || {
        let mut owners = OWNERS
            .lock()
            .map_err(|_| anyhow::anyhow!("indirect lighting owner lock poisoned"))?;
        let slot = owners
            .get_mut(index)
            .context("unknown indirect lighting retirement")?;
        let Some(_) = slot else { return Ok(0) };
        // Recorded bindings retain their Arc until abort or actual GPU retirement.
        let retired = slot.take();
        drop(owners);
        drop(retired);
        Ok(1)
    })
    .unwrap_or(2)
}
