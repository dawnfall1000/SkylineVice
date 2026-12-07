//! Row 180 C11 continuation, two owner-qualified cuts (census package P2):
//! the readerless alias at `0386980E` and the F18 depth request at `03869ADA`.
//!
//! Static evidence (original ELF, capstone, whole-image rip-relative scan; no boot):
//!
//! * `038697C1` is a G4 keyed site (`0386A690`, key `320032`, flags `1A8`, format `22`).
//!   Its stock wrapper is published at root cell `0BF1FAE0` by `038697E3`.
//! * `0386980E` calls `01BC9780(RDI = [wrapper+8] backing, RSI = request, RDX =
//!   [0BF1FB20] prior)` with request `{2,0,1,0,1,0 | mode 0, dimension 4, format 22, 0}`.
//!   Dimension `4` forces a plain 2D view (`01BC99CE`); for a one-layer 2D backing it
//!   equals the default view.
//! * Stock behaviour on a G4 backing (CPU planner tag 2 present) enqueues a List10 node
//!   (`01BC9924..99A6`). Row 252 decodes it with `texture_recipe`, which only accepts
//!   dimension `0`, so the stock replay is rejected at placement (`0852FEF2` UD2 class).
//! * The alias cell `0BF1FB20` has exactly four rip-relative references in the whole
//!   ELF: prior load `038697D3`, store `03869826`, and the two teardown accesses
//!   `064E066C` (load, null-tested at `064E0682`) and `064E06EC` (clear). **No
//!   operational reader exists**, so the view is never consumed.
//!
//! Native contract: when the exact G4 native publication for this backing is live (same
//! registry as the four `post_weather` aliases) and the request/backing shape is exactly
//! the one above, skip the stock alias. The guest cell stays null; stock teardown takes
//! its original null arm. No Vulkan object, lease or List10 node is created, so no
//! lifetime has to be retired. Any other backing replays stock; a wrong shape or an occupied prior is
//! rejected once the exact native publication exists.
//!
//! ## Second cut, `03869ADA` (`CALL 01BCA250`, alias cell `0BF1FB68`)
//!
//! Root `0BF1FB40` is the G4 keyed depth target (format `14`, key `340032`, flags `48`).
//! `01BCA250(RDI = [root+8], RSI = request, RDX = [0BF1FB68])` with request
//! `{0,0,0xFFF | fmt 0, ro_depth 1, ro_stencil 1}`. On a tag-2 backing it tail-jumps to
//! `085177B0`, which enqueues an F18 node holding the first 16 request bytes. Row 252
//! `decode_views` requires `first_layer + layers <= texture.layers` for a depth rebuild
//! and `0xFFF` ("to the last layer", never clamped by the CPU: `08517A80` only packs the
//! T# fields) fails it, so the stock replay is rejected at placement. This alias, unlike
//! `0BF1FB20`, **has** a reader (`0650871D` -> `0633B760` RDI, dereferenced at `0633B87D`),
//! so the stock shell must stay. The cut therefore only normalizes `0xFFF` to `1` in the
//! caller's stack request when the exact G4 native one-layer, one-mip backing is live,
//! and replays the original call; the title's own T# bits are never consumed on PC.
//!
//! No lock is held here across an engine call: `acquire_transient_texture` only takes
//! the transient registry briefly and nothing calls back into the title.

use super::startup_transient_transition::acquire_transient_texture;
use anyhow::{Context, Result, ensure};

const PE: usize = 0x10000;
/// `0E384158`: transient placement mode byte, 1 while native placement owns the frame.
static MODE: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("RetailTransientRendererMode"));
const PASS: u16 = 0x32;
pub(crate) static SITE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180P2C11ContSite") as u32);
/// `CALL 01BCA250` after the G4 depth root `03869AA4`; root cell `0BF1FB40`.
pub(crate) static DEPTH_SITE: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| sv_core::sym!("Row180P2C11ContDepthSite") as u32);
static DEPTH_ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180P2C11ContDepthRoot"));
/// Alias cell `0BF1FB20`, root cell `0BF1FAE0`.
static ALIAS: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180P2C11ContAlias"));
static ROOT: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180P2C11ContRoot"));
const STOCK: u32 = 0;
const DONE: u32 = 1;
const REJECT: u32 = 2;

unsafe fn get<T: Copy>(base: usize, off: usize) -> T {
    unsafe { (base as *const u8).add(off).cast::<T>().read_unaligned() }
}

fn exact_request(req: [u8; 28]) -> bool {
    req[..24]
        .chunks_exact(4)
        .zip([2u32, 0, 1, 0, 1, 0])
        .all(|(value, expected)| value == expected.to_le_bytes())
        && req[24..] == [0, 4, 0x22, 0]
}

/// One-layer, one-mip square 2D backing of format `22`, a texture-kind row.
unsafe fn exact_backing(backing: usize) -> bool {
    unsafe {
        get::<u16>(backing, 0x10) == 0x0981
            && get::<u16>(backing, 0x38) != 0
            && get::<u16>(backing, 0x38) == get::<u16>(backing, 0x3a)
            && get::<u16>(backing, 0x3c) == 1
            && get::<[u8; 2]>(backing, 0x3e) == [1, 0x22]
            && get::<u8>(backing, 0x41) == 0
            && get::<i8>(backing, 0x45) >= 0
            && get::<u8>(backing, 0x42) == 1
    }
}

unsafe fn claim(image: usize, backing: usize, request: usize, prior: usize) -> Result<u32> {
    ensure!(image != 0, "missing title image");
    if unsafe { get::<u8>(image, *MODE + PE) } != 1 || backing == 0 {
        return Ok(STOCK);
    }
    if unsafe { get::<u16>(backing, 0x10) } != 0x0981 {
        return Ok(STOCK);
    }
    // A tag-2 CPU backing is also produced by the untouched planner: only the exact
    // native publication for this backing may claim the alias.
    let published = super::startup_transient_transition::TEXTURES
        .lock()
        .ok()
        .context("transient registry poisoned")?
        .contains_key(&(image, backing));
    if !published {
        return Ok(STOCK);
    }
    ensure!(prior == 0, "C11 continuation alias has an uncleared stock prior");
    ensure!(
        request != 0 && exact_request(unsafe { get(request, 0) }),
        "wrong C11 continuation request"
    );
    ensure!(unsafe { exact_backing(backing) }, "C11 continuation backing shape mismatch");
    let root = unsafe { get::<usize>(image, *ROOT + PE) };
    ensure!(
        root != 0 && unsafe { get::<usize>(root, 8) } == backing,
        "C11 continuation root does not own the backing"
    );
    let texture = unsafe { acquire_transient_texture(image as *const u8, backing, PASS) }?;
    ensure!(
        (texture.first_pass, texture.last_pass) == (PASS, PASS),
        "wrong C11 continuation pass interval"
    );
    ensure!(
        unsafe { get::<usize>(image, *ALIAS + PE) } == 0,
        "C11 continuation alias cell is not null"
    );
    Ok(DONE)
}

fn exact_depth_request(req: [u8; 15]) -> bool {
    req[..8] == [0; 8] && req[8..12] == 0xfffu32.to_le_bytes() && req[12..] == [0, 1, 1]
}

/// One-layer, one-mip square depth-role backing of format `14`.
unsafe fn exact_depth_backing(backing: usize) -> bool {
    unsafe {
        get::<u16>(backing, 0x10) == 0x0981
            && get::<u16>(backing, 0x0e) & 0x40 != 0
            && get::<u16>(backing, 0x38) != 0
            && get::<u16>(backing, 0x38) == get::<u16>(backing, 0x3a)
            && get::<u16>(backing, 0x3c) == 1
            && get::<[u8; 2]>(backing, 0x3e) == [1, 0x14]
            && get::<u8>(backing, 0x42) == 1
    }
}

unsafe fn normalize_depth(image: usize, backing: usize, request: usize, prior: usize) -> Result<u32> {
    ensure!(image != 0, "missing title image");
    if unsafe { get::<u8>(image, *MODE + PE) } != 1 || backing == 0 {
        return Ok(STOCK);
    }
    if unsafe { get::<u16>(backing, 0x10) } != 0x0981 {
        return Ok(STOCK);
    }
    let published = super::startup_transient_transition::TEXTURES
        .lock()
        .ok()
        .context("transient registry poisoned")?
        .contains_key(&(image, backing));
    if !published {
        return Ok(STOCK);
    }
    ensure!(prior == 0, "C11 depth alias has an uncleared stock prior");
    ensure!(
        request != 0 && exact_depth_request(unsafe { get(request, 0) }),
        "wrong C11 depth request"
    );
    ensure!(unsafe { exact_depth_backing(backing) }, "C11 depth backing shape mismatch");
    let root = unsafe { get::<usize>(image, *DEPTH_ROOT + PE) };
    ensure!(
        root != 0 && unsafe { get::<usize>(root, 8) } == backing,
        "C11 depth root does not own the backing"
    );
    let texture = unsafe { acquire_transient_texture(image as *const u8, backing, PASS) }?;
    ensure!(
        (texture.first_pass, texture.last_pass) == (PASS, PASS),
        "wrong C11 depth pass interval"
    );
    // `0xFFF` = through the last layer; the backing has exactly one.
    unsafe { ((request + 8) as *mut u32).write_unaligned(1) };
    Ok(STOCK)
}

/// Cuts at `0386980E` (`CALL 01BC9780`) and `03869ADA` (`CALL 01BCA250`). Returns `0`
/// stock replay (after normalizing the request at `03869ADA`), `1` native (`0386980E`
/// only: guest alias stays null, continue at `CALL+5`), `2` reject (focused UD2).
///
/// # Safety
/// Exact checked caller; the pointers are the original call's RDI/RSI/RDX and must stay
/// live for the call. No guest callback is made.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_p2_c11_cont(
    image: usize,
    site: u32,
    rdi: usize,
    rsi: usize,
    rdx: usize,
) -> u32 {
    let result = std::panic::catch_unwind(|| {
        match site {
            candidate if candidate == *SITE => unsafe { claim(image, rdi, rsi, rdx) },
            candidate if candidate == *DEPTH_SITE => unsafe { normalize_depth(image, rdi, rsi, rdx) },
            _ => anyhow::bail!("unknown C11 continuation cut"),
        }
    });
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("SkylineVice C11 continuation {site:#010x}: {err:#}");
            REJECT
        }
        Err(_) => REJECT,
    }
}

#[cfg(test)]
mod tests {
    use super::super::startup_transient_transition::{
        TransientViews, publish_transient_texture, retire_transient_texture,
    };
    use super::*;
    use ash::vk;
    use std::{ffi::CStr, sync::Arc};

    fn request() -> [u8; 28] {
        let mut req = [0; 28];
        for (i, n) in [2u32, 0, 1, 0, 1, 0].into_iter().enumerate() {
            req[i * 4..i * 4 + 4].copy_from_slice(&n.to_le_bytes());
        }
        req[25] = 4;
        req[26] = 0x22;
        req
    }

    fn backing_bytes() -> [u8; 0x48] {
        let mut backing = [0u8; 0x48];
        backing[0x10..0x12].copy_from_slice(&0x0981u16.to_le_bytes());
        backing[0x12..0x14].copy_from_slice(&7u16.to_le_bytes());
        backing[0x38..0x40].copy_from_slice(&[16, 0, 16, 0, 1, 0, 1, 0x22]);
        backing[0x42] = 1;
        backing
    }

    #[test]
    fn request_and_shape_are_exact() {
        assert!(exact_request(request()));
        for i in 0..28 {
            let mut bad = request();
            bad[i] ^= 1;
            assert!(!exact_request(bad), "wrong request byte {i}");
        }
        let mut backing = backing_bytes();
        assert!(unsafe { exact_backing(backing.as_ptr().addr()) });
        for (at, flip) in [
            (0x10, 1u8),
            (0x38, 1),
            (0x3a, 1),
            (0x3c, 1),
            (0x3e, 1),
            (0x3f, 1),
            (0x41, 1),
            (0x42, 1),
            (0x45, 0x80),
        ] {
            let saved = backing[at];
            backing[at] ^= flip;
            assert!(!unsafe { exact_backing(backing.as_ptr().addr()) }, "byte {at:#x}");
            backing[at] = saved;
        }
    }

    fn depth_request() -> [u8; 16] {
        let mut req = [0u8; 16];
        req[8..12].copy_from_slice(&0xfffu32.to_le_bytes());
        req[13] = 1;
        req[14] = 1;
        req
    }

    fn depth_backing() -> [u8; 0x48] {
        let mut backing = backing_bytes();
        backing[0x0e..0x10].copy_from_slice(&0x48u16.to_le_bytes());
        backing[0x3f] = 0x14;
        backing
    }

    #[test]
    fn depth_request_and_shape_are_exact() {
        let req = depth_request();
        assert!(exact_depth_request(req[..15].try_into().unwrap()));
        for i in 0..15 {
            let mut bad = req;
            bad[i] ^= 1;
            assert!(!exact_depth_request(bad[..15].try_into().unwrap()), "byte {i}");
        }
        let mut backing = depth_backing();
        assert!(unsafe { exact_depth_backing(backing.as_ptr().addr()) });
        for (at, flip) in [(0x10, 1u8), (0x0e, 0x40), (0x38, 1), (0x3a, 1), (0x3c, 1), (0x3e, 1), (0x3f, 1), (0x42, 1)] {
            let saved = backing[at];
            backing[at] ^= flip;
            assert!(!unsafe { exact_depth_backing(backing.as_ptr().addr()) }, "byte {at:#x}");
            backing[at] = saved;
        }
    }

    #[test]
    fn unclaimed_backings_replay_stock() {
        let mut guest = vec![0u8; *MODE + PE + 1];
        let image = guest.as_mut_ptr().addr();
        let req = request();
        let backing = backing_bytes();
        let go = |g: &Vec<u8>, b: usize, r: usize, p: usize| unsafe {
            skylinevice_row180_p2_c11_cont(g.as_ptr().addr(), *SITE, b, r, p)
        };
        // Decoy at the ELF offset catches a missing PE shift.
        guest[*MODE] = 1;
        assert_eq!(go(&guest, backing.as_ptr().addr(), req.as_ptr().addr(), 0), STOCK);
        guest[*MODE + PE] = 1;
        // No native publication for this backing: the untouched planner owns it.
        assert_eq!(go(&guest, backing.as_ptr().addr(), req.as_ptr().addr(), 0), STOCK);
        assert_eq!(go(&guest, 0, req.as_ptr().addr(), 0), STOCK);
        assert_eq!(unsafe { skylinevice_row180_p2_c11_cont(image, *SITE + 1, 1, 0, 0) }, REJECT);
    }

    struct ImageLease(ash::Device, vk::Image, vk::DeviceMemory, vk::ImageView);
    impl Drop for ImageLease {
        fn drop(&mut self) {
            unsafe {
                self.0.destroy_image_view(self.3, None);
                self.0.destroy_image(self.1, None);
                self.0.free_memory(self.2, None);
            }
        }
    }

    #[test]
    #[ignore = "requires RTX 5080"]
    #[allow(unused_assignments)] // the shapes are read through raw pointers
    fn p2_c11_cont_rtx_5080() -> Result<()> {
        let api = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
        let instance = unsafe {
            api.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)?
        };
        let physical = unsafe { instance.enumerate_physical_devices()? }
            .into_iter()
            .find(|&p| {
                let props = unsafe { instance.get_physical_device_properties(p) };
                unsafe { CStr::from_ptr(props.device_name.as_ptr()) }
                    .to_string_lossy()
                    .contains("RTX 5080")
            })
            .context("RTX 5080 not found")?;
        let family = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            .iter()
            .position(|q| q.queue_count != 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .context("no graphics queue")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&[1.0])];
        let device = unsafe {
            instance.create_device(
                physical,
                &vk::DeviceCreateInfo::default().queue_create_infos(&queues),
                None,
            )?
        };
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let mut guest = vec![0u8; *MODE + PE + 8];
        let image = guest.as_mut_ptr().addr();
        guest[*MODE + PE] = 1;
        let req = request();
        let mut backing = backing_bytes();
        let address = backing.as_mut_ptr().addr();
        let mut wrapper = [0u8; 0x20];
        wrapper[8..16].copy_from_slice(&address.to_le_bytes());
        wrapper[0x13] = 0x22;
        let wrapper = wrapper.as_mut_ptr().addr();
        guest[*ROOT + PE..*ROOT + PE + 8].copy_from_slice(&wrapper.to_le_bytes());
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(vk::Format::R8G8B8A8_UNORM)
            .extent(vk::Extent3D { width: 16, height: 16, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .usage(vk::ImageUsageFlags::SAMPLED);
        let native = unsafe { device.create_image(&info, None)? };
        let reqs = unsafe { device.get_image_memory_requirements(native) };
        let ty = (0..memory.memory_type_count)
            .find(|&n| reqs.memory_type_bits & (1 << n) != 0)
            .context("no image memory type")?;
        let allocation = unsafe {
            device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(reqs.size)
                    .memory_type_index(ty),
                None,
            )?
        };
        unsafe { device.bind_image_memory(native, allocation, 0)? };
        let view = unsafe {
            device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(native)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(vk::Format::R8G8B8A8_UNORM)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .level_count(1)
                            .layer_count(1),
                    ),
                None,
            )?
        };
        let owner = Arc::new(ImageLease(device.clone(), native, allocation, view));
        let lifetime = Arc::downgrade(&owner);
        let call = |b: usize, r: usize, p: usize| unsafe {
            skylinevice_row180_p2_c11_cont(image, *SITE, b, r, p)
        };
        assert_eq!(call(address, req.as_ptr().addr(), 0), STOCK); // not yet published
        unsafe {
            publish_transient_texture(
                image as *const u8,
                address,
                PASS,
                PASS,
                native,
                TransientViews { sampled: Some(view), storage: None, attachment: None },
                owner,
            )?;
        }
        assert_eq!(call(address, req.as_ptr().addr(), 0), DONE);
        assert_eq!(call(address, req.as_ptr().addr(), 0), DONE); // idempotent, no state
        assert_eq!(call(address, req.as_ptr().addr(), 1), REJECT); // occupied prior
        let mut wrong = req;
        wrong[25] = 0; // dimension 0 is the default request: not ours
        assert_eq!(call(address, wrong.as_ptr().addr(), 0), REJECT);
        backing[0x3c] = 2;
        assert_eq!(call(address, req.as_ptr().addr(), 0), REJECT);
        backing[0x3c] = 1;
        guest[*ALIAS + PE] = 1;
        assert_eq!(call(address, req.as_ptr().addr(), 0), REJECT); // mixed cell
        guest[*ALIAS + PE] = 0;
        // A different wrapper at the root cell with another backing: refuse.
        let mut other = [0u8; 0x20];
        guest[*ROOT + PE..*ROOT + PE + 8].copy_from_slice(&other.as_mut_ptr().addr().to_le_bytes());
        assert_eq!(call(address, req.as_ptr().addr(), 0), REJECT);
        guest[*ROOT + PE..*ROOT + PE + 8].copy_from_slice(&wrapper.to_le_bytes());
        assert_eq!(call(address, req.as_ptr().addr(), 0), DONE);
        guest[*MODE + PE] = 0;
        assert_eq!(call(address, req.as_ptr().addr(), 0), STOCK);
        guest[*MODE + PE] = 1;
        retire_transient_texture(image as *const u8, address)?;
        assert_eq!(call(address, req.as_ptr().addr(), 0), STOCK); // retired: stock again
        // The owner holds no lease at all: retirement dropped the last one.
        assert!(lifetime.upgrade().is_none());
        // ---- second cut: F18 depth request through the same registry --------------
        let make = || -> Result<(vk::Image, Arc<ImageLease>)> {
            let info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk::Format::D32_SFLOAT)
                .extent(vk::Extent3D { width: 16, height: 16, depth: 1 })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED);
            let native = unsafe { device.create_image(&info, None)? };
            let reqs = unsafe { device.get_image_memory_requirements(native) };
            let ty = (0..memory.memory_type_count)
                .find(|&n| reqs.memory_type_bits & (1 << n) != 0)
                .context("no depth memory type")?;
            let allocation = unsafe {
                device.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(reqs.size)
                        .memory_type_index(ty),
                    None,
                )?
            };
            unsafe { device.bind_image_memory(native, allocation, 0)? };
            let view = unsafe {
                device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(native)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(vk::Format::D32_SFLOAT)
                        .subresource_range(
                            vk::ImageSubresourceRange::default()
                                .aspect_mask(vk::ImageAspectFlags::DEPTH)
                                .level_count(1)
                                .layer_count(1),
                        ),
                    None,
                )?
            };
            Ok((native, Arc::new(ImageLease(device.clone(), native, allocation, view))))
        };
        let mut dbacking = depth_backing();
        let daddress = dbacking.as_mut_ptr().addr();
        let mut dwrapper = [0u8; 0x20];
        dwrapper[8..16].copy_from_slice(&daddress.to_le_bytes());
        dwrapper[0x13] = 0x14;
        let dwrapper = dwrapper.as_mut_ptr().addr();
        guest[*DEPTH_ROOT + PE..*DEPTH_ROOT + PE + 8].copy_from_slice(&dwrapper.to_le_bytes());
        let dcall = |b: usize, r: usize, p: usize| unsafe {
            skylinevice_row180_p2_c11_cont(image, *DEPTH_SITE, b, r, p)
        };
        let mut dreq = depth_request();
        let layers = |r: &[u8; 16]| u32::from_le_bytes(r[8..12].try_into().unwrap());
        assert_eq!(dcall(daddress, dreq.as_ptr().addr(), 0), STOCK); // unpublished
        assert_eq!(layers(&dreq), 0xfff, "no mutation without a native publication");
        let (dnative, downer) = make()?;
        let dview = downer.3;
        let dlifetime = Arc::downgrade(&downer);
        unsafe {
            publish_transient_texture(
                image as *const u8,
                daddress,
                PASS,
                PASS,
                dnative,
                TransientViews { sampled: Some(dview), storage: None, attachment: None },
                downer,
            )?;
        }
        assert_eq!(dcall(daddress, dreq.as_ptr().addr(), 1), REJECT); // occupied prior
        assert_eq!(layers(&dreq), 0xfff);
        let mut wrong = depth_request();
        wrong[8] = 0; // not the 0xFFF sentinel: not ours
        assert_eq!(dcall(daddress, wrong.as_ptr().addr(), 0), REJECT);
        dbacking[0x3c] = 2;
        assert_eq!(dcall(daddress, dreq.as_ptr().addr(), 0), REJECT);
        dbacking[0x3c] = 1;
        assert_eq!(layers(&dreq), 0xfff);
        guest[*MODE + PE] = 0;
        assert_eq!(dcall(daddress, dreq.as_ptr().addr(), 0), STOCK);
        assert_eq!(layers(&dreq), 0xfff, "mode off: stock keeps the original request");
        guest[*MODE + PE] = 1;
        assert_eq!(dcall(daddress, dreq.as_ptr().addr(), 0), STOCK); // normalized, stock replays
        assert_eq!(layers(&dreq), 1);
        dreq[8..12].copy_from_slice(&0xfffu32.to_le_bytes());
        assert_eq!(dcall(daddress, dreq.as_ptr().addr(), 0), STOCK); // idempotent per call
        assert_eq!(layers(&dreq), 1);
        retire_transient_texture(image as *const u8, daddress)?;
        assert!(dlifetime.upgrade().is_none());
        dreq[8..12].copy_from_slice(&0xfffu32.to_le_bytes());
        assert_eq!(dcall(daddress, dreq.as_ptr().addr(), 0), STOCK);
        assert_eq!(layers(&dreq), 0xfff, "retired: untouched");
        unsafe {
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        Ok(())
    }
}
