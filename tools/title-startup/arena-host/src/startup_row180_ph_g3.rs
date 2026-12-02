//! Row 180 G3 probe-lane and temporal constant backing; no guest GPU objects.

use crate::renderer_memory::with_startup_device;
use crate::startup_font_atlas::OwnedBuffer;
use crate::startup_frame_commands::{FrameCommands, FrameGeneration};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{
    collections::BTreeMap,
    ptr,
    sync::{Arc, Mutex},
};

const SHIFT: usize = 0x10000;
const PROBE_ROOT: usize = 0x0B3F2480;
const PROBE_ALIAS: usize = 0x0B3F2490;
const TEMPORAL: usize = 0x0BF0BFB0;
const TEMPORAL_INDEX: usize = 0x0E76B398;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    image: usize,
    cell: usize,
}

pub(crate) struct G3Buffer {
    root: OwnedBuffer,
    size: u64,
    pub(crate) generation: u64,
}

impl G3Buffer {
    pub(crate) fn binding(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.root.handle())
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

struct Registry {
    resources: BTreeMap<Key, Arc<G3Buffer>>,
    generation: u64,
}

static BANK: Mutex<Registry> = Mutex::new(Registry {
    resources: BTreeMap::new(),
    generation: 0,
});

fn bank() -> Result<std::sync::MutexGuard<'static, Registry>> {
    BANK.lock()
        .map_err(|_| anyhow::anyhow!("row 180 G3 lock poisoned"))
}

pub(crate) fn acquire(image: usize, cell: usize) -> Result<Option<Arc<G3Buffer>>> {
    Ok(bank()?.resources.get(&Key { image, cell }).cloned())
}

fn allocate(size: u64, generation: u64) -> Result<Arc<G3Buffer>> {
    with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        if size == 0 || size > u64::from(limits.max_storage_buffer_range) {
            return Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY.into());
        }
        // Unseeded storage: leave undefined until the actual engine writer is lowered.
        let root = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                size,
                vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?
        };
        Ok(Arc::new(G3Buffer {
            root,
            size,
            generation,
        }))
    })
}

#[repr(C)]
struct Spill {
    _r11: usize,
    _r10: usize,
    r9: usize,
    r8: usize,
    rdi: usize,
    rsi: usize,
    rdx: usize,
    rcx: usize,
    _rax: usize,
    _flags: usize,
}

unsafe fn word(ptr: usize) -> usize {
    unsafe { ptr::read_unaligned(ptr as *const usize) }
}
unsafe fn dword(ptr: usize) -> u32 {
    unsafe { ptr::read_unaligned(ptr as *const u32) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn prepare(
    image: usize,
    site: u32,
    spill: &Spill,
    lane: usize,
    local: usize,
    frame: usize,
    alloc: impl FnOnce(u64, u64) -> Result<Arc<G3Buffer>>,
) -> Result<u32> {
    ensure!(image != 0, "missing image");
    let (parent, root, alias) = match site {
        0x04249083 | 0x042490B2 => {
            // First loop lane is 0; the remainder need their own consumer/variant proof.
            if lane != 0 {
                return Ok(0);
            }
            (0x02998C3E, PROBE_ROOT, Some(PROBE_ALIAS))
        }
        0x02992E58 => (0x064D68C7, TEMPORAL, None),
        _ => anyhow::bail!("unknown G3 callsite"),
    };
    let key = Key { image, cell: root };
    let alias = alias.map(|cell| Key { image, cell });
    let mut registry = bank()?;
    let present = registry.resources.contains_key(&key);
    let cold = unsafe { word(image + SHIFT + root) } == 0
        && alias.is_none_or(|a| unsafe { word(image + SHIFT + a.cell) } == 0);
    if unsafe { word(frame + 8) } != image + SHIFT + parent || !cold {
        ensure!(!present, "stock G3 route conflicts with native ownership");
        return Ok(0);
    }
    let args = [
        spill.rdi, spill.rsi, spill.rdx, spill.rcx, spill.r8, spill.r9,
    ];
    if site == 0x042490B2 {
        // If native allocation returned null, stock would enter its existing
        // null-root diagnostic arm; preserve all arguments on that arm.
        let Some(backing) = registry.resources.get(&key).cloned() else {
            return Ok(0);
        };
        let alias = alias.context("missing probe alias key")?;
        ensure!(
            args[0] == 0 && args[1] == local + 0x90 && args[2] == 0,
            "probe native alias input changed"
        );
        ensure!(
            unsafe { word(args[1]) } == 0xFFFF_FFFF_0000_0000 && unsafe { dword(args[1] + 8) } == 0,
            "probe alias no longer full-range"
        );
        ensure!(
            !registry.resources.contains_key(&alias),
            "probe alias recreation not lowered"
        );
        registry.resources.insert(alias, backing);
        return Ok(1);
    }
    let stock_stack = ptr::from_ref(spill).addr() + std::mem::size_of::<Spill>() + 0x80;
    let stack = unsafe {
        [
            word(stock_stack),
            word(stock_stack + 8),
            word(stock_stack + 16),
        ]
    };
    let size = if root == TEMPORAL {
        ensure!(
            args == [1, 4, 1, 0, 0x108, 0] && stack == [0x2d, 0, 0],
            "temporal backing arguments changed"
        );
        // A nonzero index could be a prior stock publication, not a native descriptor.
        if unsafe { dword(image + SHIFT + TEMPORAL_INDEX) } != 0 {
            ensure!(!present, "temporal index conflicts with native ownership");
            return Ok(0);
        }
        4
    } else {
        let count = unsafe { dword(local + 0x60) };
        ensure!(
            args == [count as usize, 1, 1, 0, 0x88, 0] && stack == [0xff, 0x3e, 0],
            "probe lane-0 backing arguments changed"
        );
        u64::from(count)
    };
    ensure!(
        !present || root == TEMPORAL,
        "probe prior-root recreation not lowered"
    );
    let generation = registry
        .generation
        .checked_add(1)
        .context("G3 generation overflow")?;
    match alloc(size, generation) {
        Ok(backing) => {
            registry.generation = generation;
            registry.resources.insert(key, backing);
            Ok(1)
        }
        Err(error)
            if matches!(
                error.downcast_ref::<vk::Result>().copied(),
                Some(
                    vk::Result::ERROR_OUT_OF_HOST_MEMORY
                        | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                        | vk::Result::ERROR_TOO_MANY_OBJECTS
                )
            ) =>
        {
            eprintln!("SkylineVice G3 {site:08X} allocation returned null: {error:#}");
            // Permit the stock failure path, but never confuse an old lease
            // (retained by FrameCommands if submitted) with the failed publication.
            registry.resources.remove(&key);
            Ok(3)
        }
        Err(error) => Err(error),
    }
}

/// Save-area ABI: image, ELF cut, saved GPRs/red zone, original R14/RBX/RBP.
/// 0=stock call, 1=native sidecar, 2=contract trap, 3=stock null continuation.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g3_produce(
    image: usize,
    site: u32,
    spill: usize,
    lane: usize,
    local: usize,
    frame: usize,
) -> u32 {
    match unsafe {
        prepare(
            image,
            site,
            &*(spill as *const Spill),
            lane,
            local,
            frame,
            allocate,
        )
    } {
        Ok(result) => result,
        Err(error) => {
            eprintln!("SkylineVice G3 {site:08X}: {error:#}");
            2
        }
    }
}

unsafe fn edge(image: usize, site: u32) -> Result<()> {
    let mut registry = bank()?;
    let cell = match site {
        0x0630E9BA => {
            // Teardown begins the lane loop with lane 0: first alias test is
            // 0630E9E2, then the root's null-safe release at 0630EA39.
            let root = Key {
                image,
                cell: PROBE_ROOT,
            };
            let alias = Key {
                image,
                cell: PROBE_ALIAS,
            };
            if registry.resources.contains_key(&root) {
                ensure!(
                    unsafe { word(image + SHIFT + PROBE_ROOT) | word(image + SHIFT + PROBE_ALIAS) }
                        == 0,
                    "probe retirement found conflicting guest ownership"
                );
                registry.resources.remove(&alias);
                registry.resources.remove(&root);
            }
            return Ok(());
        }
        0x064E0472 => {
            let key = Key {
                image,
                cell: TEMPORAL,
            };
            if registry.resources.contains_key(&key) {
                ensure!(
                    unsafe { word(image + SHIFT + TEMPORAL) } == 0,
                    "temporal retirement found a conflicting guest handle"
                );
                registry.resources.remove(&key);
            }
            return Ok(());
        }
        0x0384BFB0 | 0x0384C037 | 0x0384C08E | 0x08CF62E0 => TEMPORAL,
        _ => PROBE_ROOT,
    };
    ensure!(
        !registry.resources.contains_key(&Key { image, cell }),
        "legacy reader awaits native binding"
    );
    Ok(())
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_ph_g3_edge(image: usize, site: u32) -> bool {
    match unsafe { edge(image, site) } {
        Ok(()) => true,
        Err(error) => {
            eprintln!("SkylineVice G3 edge {site:08X}: {error:#}");
            false
        }
    }
}
