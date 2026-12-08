//! Row 180 seeded vertex roots at the shared 02C1F370 primitive.
//!
//! The 0x104 arm has no auxiliary view, but may allocate a legacy registry
//! ID and addressable backing. Neither belongs in the native vertex binding.
use super::read_title_memory;
use crate::{vk_device::with_startup_device, vk_buffers::OwnedBuffer};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::{Arc, Mutex};

/// Format contract of the existing deferred-frame bank at 0386B19A. Leave
/// the CPU factory and its default-alias request builder intact. The first
/// root is sRGB with an explicit same-backing UNORM alias; do not make that
/// root UNORM or request storage directly on its sRGB view.
pub(crate) fn deferred_frame_formats(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    code: u8,
) -> Result<(vk::Format, vk::Format)> {
    use crate::vk_formats::engine_format_to_vk;
    use vk::FormatFeatureFlags as Feature;
    ensure!(
        matches!(code, 0x1c | 0x1d | 0x22),
        "unexpected deferred frame format {code:#x}"
    );
    let map = |engine| {
        engine_format_to_vk(engine, 0)
            .map(|recipe| recipe.format)
            .context("no shared Vulkan mapping for deferred frame format")
    };
    let root = map(code)?;
    let alias = map(if code == 0x1d { 0x1c } else { code })?;
    let features = |format| unsafe { instance.get_physical_device_format_properties(physical, format) }.optimal_tiling_features;
    ensure!(
        features(root).contains(Feature::COLOR_ATTACHMENT | Feature::SAMPLED_IMAGE),
        "deferred frame root {root:?} lacks optimal attachment/sample features"
    );
    ensure!(
        features(alias).contains(Feature::SAMPLED_IMAGE | Feature::STORAGE_IMAGE),
        "deferred frame alias {alias:?} lacks optimal sample/storage features"
    );
    Ok((root, alias))
}

const SHIFT: usize = 0x10000;
const ROOT_COUNT: usize = 3;
const STOCK: u32 = 0;
const DONE: u32 = 1;
const STOP: u32 = 2;
const FAILED: u32 = 3;

struct Recipe {
    root: usize,
    ret: usize,
    parent: usize,
    count: u32,
    source: Option<usize>,
}

static ROOTS: std::sync::LazyLock<[Recipe; 3]> =
    std::sync::LazyLock::new(|| [
    Recipe {
        root: sv_core::sym!("Row180PostdrainResetGlobal25"),
        ret: sv_core::sym!("CountStoreDeferredTiledModeTwoConstant128Return"),
        parent: sv_core::sym!("Row180PostdrainParent0"),
        count: 128,
        source: Some(sv_core::sym!("Row180PostdrainSource0")),
    },
    Recipe {
        root: sv_core::sym!("Row180PostdrainResetGlobal27"),
        ret: sv_core::sym!("CountStoreDeferredC11Constant48Return"),
        parent: sv_core::sym!("Row180PostdrainParent1"),
        count: 48,
        source: Some(sv_core::sym!("Row180PostdrainSource1")),
    },
    Recipe {
        root: sv_core::sym!("Row180DescriptorBanksRow180DescriptorBanksGlobal36"),
        ret: sv_core::sym!("Row180PostdrainRet2"),
        parent: sv_core::sym!("Row180PostdrainParent2"),
        count: 34,
        source: None,
    },
]);

pub(crate) struct PostDrainVertex {
    buffer: OwnedBuffer,
    pub(crate) count: u32,
}

impl PostDrainVertex {
    pub(crate) fn handle(&self) -> vk::Buffer {
        self.buffer.handle()
    }
}

struct Owner {
    image: usize,
    vertex: Arc<PostDrainVertex>,
}

static OWNERS: Mutex<[Option<Owner>; ROOT_COUNT]> = Mutex::new([const { None }; ROOT_COUNT]);

pub(crate) fn acquire(image: usize, root: usize) -> Result<Option<Arc<PostDrainVertex>>> {
    let Some(index) = ROOTS.iter().position(|row| row.root == root) else {
        return Ok(None);
    };
    let slots = OWNERS
        .lock()
        .map_err(|_| anyhow::anyhow!("post-drain vertex owner lock poisoned"))?;
    Ok(slots[index]
        .as_ref()
        .filter(|o| o.image == image)
        .map(|o| o.vertex.clone()))
}

fn allocate(
    device: &ash::Device,
    memory: &vk::PhysicalDeviceMemoryProperties,
    count: u32,
    bytes: &[u8],
) -> Result<PostDrainVertex> {
    ensure!(bytes.len() == count as usize * 16, "wrong seed size");
    let mut buffer = unsafe {
        OwnedBuffer::allocate(
            device,
            memory,
            bytes.len() as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            vk::MemoryPropertyFlags::HOST_VISIBLE,
        )?
    };
    unsafe {
        buffer.write_full(bytes)?;
    }
    Ok(PostDrainVertex { buffer, count })
}

unsafe fn get<T: Copy>(p: usize, offset: usize) -> T {
    unsafe { ((p + offset) as *const T).read_unaligned() }
}

unsafe fn put<T>(p: usize, offset: usize, value: T) {
    unsafe { ((p + offset) as *mut T).write_unaligned(value) }
}

fn bridge(f: impl FnOnce() -> Result<u32>) -> u32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Ok(status)) => status,
        Ok(Err(e)) => {
            eprintln!("SkylineVice post-drain vertex: {e:#}");
            STOP
        }
        Err(_) => STOP,
    }
}

/// Shared 02C1F370 entry. `saved` is the frozen _SAVE block and `rbp` is
/// still the caller's frame pointer. No unrelated caller dereferences RBP.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_postdrain_vertex(
    image: usize,
    saved: usize,
    rbp: usize,
) -> u32 {
    bridge(|| unsafe {
        prepare_vertex(image, saved, rbp, |count, bytes| {
            with_startup_device(|instance, physical, device| {
                allocate(
                    device,
                    &instance.get_physical_device_memory_properties(physical),
                    count,
                    bytes,
                )
            })
        })
    })
}

unsafe fn prepare_vertex(
    image: usize,
    saved: usize,
    rbp: usize,
    make: impl FnOnce(u32, &[u8]) -> Result<PostDrainVertex>,
) -> Result<u32> {
    unsafe {
        ensure!(
            image != 0 && saved != 0,
            "missing title image or entry spill"
        );
        let shell = get::<usize>(saved, 0x20);
        let Some(index) = ROOTS
            .iter()
            .position(|row| shell == image + SHIFT + row.root)
        else {
            return Ok(STOCK);
        };
        let row = &ROOTS[index];
        let mut slots = OWNERS
            .lock()
            .map_err(|_| anyhow::anyhow!("post-drain vertex owner lock poisoned"))?;
        let existing = &mut slots[index];
        // 02C1F392 checks the live count before touching any factory
        // arguments or console backing. Its nonzero exit is CPU-only.
        let count = get::<u32>(shell, 8);
        if count != 0 {
            let ret = get::<usize>(saved, 0xd0);
            sv_core::startup_guard_log::observe_once(
                "row 180 post-drain constructor 02C1F392",
                ret.wrapping_sub(image + SHIFT) as u64,
                || format!("return={ret:#x} shell={shell:#x} count={count}; stock initialized exit"),
            );
            return Ok(STOCK);
        }
        // A live native shell with a zeroed count would fall into stock
        // reallocation. Do not lose that generation or its leases.
        ensure!(existing.is_none(), "native vertex shell reset without retirement");
        if get::<usize>(saved, 0xd0) != image + SHIFT + row.ret
            || rbp == 0
            || get::<usize>(rbp, 8) != image + SHIFT + row.parent
        {
            return Ok(STOCK);
        }
        ensure!(
            (
                get::<u32>(saved, 0x28),
                get::<u32>(saved, 0x30),
                get::<u8>(saved, 0x38),
                get::<u32>(saved, 0x10),
                get::<u8>(saved, 0xd8)
            ) == (row.count, 16, 1, 0x104, 0),
            "changed vertex declaration"
        );
        ensure!(
            get::<u64>(shell, 0x18) == 0 && get::<u64>(shell, 0x28) == 0,
            "mixed stock/native vertex ownership"
        );
        ensure!(get::<u16>(shell, 0x12) == 0, "unexpected stock registry id");
        let desc = get::<usize>(saved, 0x18);
        let mut wire = [0; 0x25];
        read_title_memory(desc as *const u8, &mut wire)?;
        let source = usize::from_le_bytes(wire[..8].try_into()?);
        let size = row.count as usize * 16;
        ensure!(
            usize::from_le_bytes(wire[8..16].try_into()?) == size
                && wire[16..].iter().all(|&b| b == 0)
                && match row.source {
                    Some(elf) => source == image + SHIFT + elf,
                    None => source == saved + 0xe8,
                },
            "changed seed or borrowed GPU backing"
        );
        let mut bytes = vec![0; size];
        read_title_memory(source as *const u8, &mut bytes)?;
        let vertex = match make(row.count, &bytes) {
            Ok(v) => v,
            Err(e)
                if matches!(
                    e.downcast_ref::<vk::Result>().copied(),
                    Some(
                        vk::Result::ERROR_OUT_OF_HOST_MEMORY
                            | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                            | vk::Result::ERROR_TOO_MANY_OBJECTS
                    )
                ) =>
            {
                return Ok(FAILED);
            }
            Err(e) => return Err(e),
        };
        let stride = (get::<u16>(shell, 0x0c) & 0xf000) | 16;
        let kind = (get::<u16>(shell, 0x10) & 0x8040) | 0x1601;
        put(shell, 0x0c, stride);
        put(shell, 0x0e, 0x0104_u16);
        put(shell, 0x10, kind); // no legacy allocation bit
        put(shell, 0x14, 0_u32);
        *existing = Some(Owner {
            image,
            vertex: Arc::new(vertex),
        });
        put(shell, 8, row.count);
        Ok(DONE)
    }
}

/// The exact shell addresses qualify the legacy bind/retirement frontiers.
/// Retirement precedes the stock destructor; a recording lease is an Arc.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_row180_postdrain_frontier(
    image: usize,
    shell: usize,
    retire: u32,
) -> u32 {
    bridge(|| {
        let Some(index) = ROOTS
            .iter()
            .position(|row| shell == image + SHIFT + row.root)
        else {
            return Ok(STOCK);
        };
        let mut slots = OWNERS
            .lock()
            .map_err(|_| anyhow::anyhow!("post-drain vertex owner lock poisoned"))?;
        let slot = &mut slots[index];
        let Some(owner) = slot.as_ref().filter(|owner| owner.image == image) else {
            return Ok(STOCK);
        };
        if retire == 1 {
            *slot = None;
            return Ok(STOCK);
        }
        anyhow::bail!(
            "native vertex root {:#x} ({} vertices) reached an unported bind",
            ROOTS[index].root,
            owner.vertex.count
        );
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialized_shell_replays_stock_before_spill_or_parent_checks() -> Result<()> {
        let mut shell = [0u64; 8];
        let mut spill = [0u64; 0xe0 / 8];
        let shell = shell.as_mut_ptr().addr();
        let image = shell - SHIFT - ROOTS[0].root;
        spill[0x20 / 8] = shell as u64;
        spill[0xd0 / 8] = (image + SHIFT + ROOTS[0].ret) as u64;
        unsafe {
            put(shell, 8, 52u32);
            let mut parent = [0usize, image + SHIFT + ROOTS[0].parent];
            let rbp = parent.as_mut_ptr().addr();
            for frame in [rbp, 0] {
                assert_eq!(
                    prepare_vertex(image, spill.as_ptr().addr(), frame, |_, _| {
                        panic!("stock initialized path must not allocate")
                    })?,
                    STOCK
                );
            }
        }
        Ok(())
    }

    #[test]
    fn postdrain_geometry_rtx5080() -> Result<()> {
        // Standalone real-device fixture; never loads or boots the title.
        let entry = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
        let instance = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?
        };
        let result = (|| {
            for physical in unsafe { instance.enumerate_physical_devices()? } {
                let props = unsafe { instance.get_physical_device_properties(physical) };
                let name = unsafe { std::ffi::CStr::from_ptr(props.device_name.as_ptr()) }
                    .to_string_lossy();
                if !name.contains("RTX 5080") {
                    continue;
                }
                let family =
                    unsafe { instance.get_physical_device_queue_family_properties(physical) }
                        .iter()
                        .position(|q| {
                            q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                        })
                        .context("graphics queue")?;
                let queues = [vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(family as u32)
                    .queue_priorities(&[1.0])];
                let device = unsafe {
                    instance.create_device(
                        physical,
                        &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                        None,
                    )?
                };
                let result = (|| {
                    let memory =
                        unsafe { instance.get_physical_device_memory_properties(physical) };
                    assert_eq!(
                        deferred_frame_formats(&instance, physical, 0x1d)?,
                        (vk::Format::R8G8B8A8_SRGB, vk::Format::R8G8B8A8_UNORM)
                    );
                    for (code, format) in [
                        (0x1c, vk::Format::R8G8B8A8_UNORM),
                        (0x22, vk::Format::R16G16_SFLOAT),
                    ] {
                        assert_eq!(
                            deferred_frame_formats(&instance, physical, code)?,
                            (format, format)
                        );
                    }
                    assert!(deferred_frame_formats(&instance, physical, 0).is_err());
                    let mut guest = vec![0_u8; SHIFT + 0x0bdb_0500];
                    let image = guest.as_mut_ptr().addr();
                    for row in ROOTS.iter() {
                        let shell = image + SHIFT + row.root;
                        let mut spill = [0_u8; 0xe8 + 0x220];
                        let saved = spill.as_mut_ptr().addr();
                        let frame = [0, image + SHIFT + row.parent];
                        let rbp = frame.as_ptr().addr();
                        let source = row.source.map_or(saved + 0xe8, |elf| image + SHIFT + elf);
                        let bytes: Vec<u8> =
                            (0..row.count * 16).map(|i| (i ^ (i >> 7)) as u8).collect();
                        let mut desc = [0_u8; 0x28];
                        let wire = desc.as_mut_ptr().addr();
                        unsafe {
                            std::ptr::copy_nonoverlapping(
                                bytes.as_ptr(),
                                source as *mut u8,
                                bytes.len(),
                            );
                            put(wire, 0, source);
                            put(wire, 8, bytes.len());
                            put(saved, 0x10, 0x104_u32);
                            put(saved, 0x18, wire);
                            put(saved, 0x20, shell);
                            put(saved, 0x28, row.count);
                            put(saved, 0x30, 16_u32);
                            put(saved, 0x38, 1_u8);
                            let must_not_allocate =
                                |_, _: &[u8]| anyhow::bail!("called allocator on non-owner");
                            assert_eq!(
                                prepare_vertex(image, saved, rbp, must_not_allocate)?,
                                STOCK
                            );
                            put(saved, 0xd0, image + SHIFT + row.ret);
                            assert_eq!(
                                prepare_vertex(image, saved, rbp, |_, _| Err(
                                    vk::Result::ERROR_OUT_OF_DEVICE_MEMORY.into()
                                ))?,
                                FAILED
                            );
                            assert_eq!(get::<u32>(shell, 8), 0);
                            assert!(acquire(image, row.root)?.is_none());
                            assert_eq!(
                                prepare_vertex(image, saved, rbp, |count, live| {
                                    assert_eq!(live, bytes);
                                    allocate(&device, &memory, count, live)
                                })?,
                                DONE
                            );
                            assert_eq!(get::<u32>(shell, 8), row.count);
                            put(saved, 0xd0, 0usize); // same initialized shell, foreign caller
                            assert_eq!(prepare_vertex(image, saved, 0, must_not_allocate)?, STOCK);
                            put(shell, 8, 0u32); // would enter stock allocator with live backing
                            assert!(prepare_vertex(image, saved, 0, must_not_allocate).is_err());
                            put(shell, 8, row.count);
                            assert_eq!(get::<u64>(shell, 0x18), 0);
                            assert_eq!(get::<u64>(shell, 0x28), 0);
                            put(saved, 0xd0, image + SHIFT + row.ret);
                            assert_eq!(prepare_vertex(image, saved, rbp, must_not_allocate)?, STOCK);
                        }
                        let vertex =
                            acquire(image, row.root)?.context("native vertex publication")?;
                        assert_ne!(vertex.handle(), vk::Buffer::null());
                        assert_eq!(vertex.count, row.count);
                        assert_eq!(
                            skylinevice_row180_postdrain_frontier(image, shell + 8, 0),
                            STOCK
                        );
                        assert_eq!(skylinevice_row180_postdrain_frontier(image, shell, 0), STOP);
                        assert_eq!(
                            skylinevice_row180_postdrain_frontier(image, shell, 1),
                            STOCK
                        );
                        assert!(acquire(image, row.root)?.is_none());
                        assert_ne!(vertex.handle(), vk::Buffer::null()); // retained lease survives retirement
                    }
                    eprintln!(
                        "{name}: checked three deferred formats and uploaded all three post-drain vertex sizes"
                    );
                    Ok(())
                })();
                unsafe {
                    device.destroy_device(None);
                }
                return result;
            }
            anyhow::bail!("RTX 5080 not found")
        })();
        unsafe {
            instance.destroy_instance(None);
        }
        result
    }
}
