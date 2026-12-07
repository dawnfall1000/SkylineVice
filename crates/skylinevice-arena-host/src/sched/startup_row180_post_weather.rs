//! Row 180 C11 sampled companions: four engine publications, one native owner.
//! The four List10 requests normalize to the existing G4 full-range sampled views.
//! Keep the stock CPU roots; there is no guest alias shell or List10 node on this arm.

use super::startup_transient_transition::{TEXTURES, TransientTexture};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::{
    collections::BTreeMap,
    sync::{LazyLock, Mutex},
};

const PE: usize = 0x10000;
const PASS: u16 = 0x32;
static READS: LazyLock<[u32; 4]> = LazyLock::new(|| [sv_core::sym!("LoadFirstC11AliasForTrackedAccess") as u32, sv_core::sym!("Row180PostWeatherReadsSite6") as u32, sv_core::sym!("Row180PostWeatherReadsSite7") as u32, sv_core::sym!("Row180PostWeatherReadsSite8") as u32]);
static RETIRES: LazyLock<[u32; 4]> = LazyLock::new(|| [sv_core::sym!("Row180PostWeatherRetiresSite9") as u32, sv_core::sym!("Row180PostWeatherRetiresSite10") as u32, sv_core::sym!("Row180PostWeatherRetiresSite11") as u32, sv_core::sym!("Row180PostWeatherRetiresSite12") as u32]);
const STOCK: u32 = 0;
const DONE: u32 = 1;
const REJECT: u32 = 2;

#[derive(Clone, Copy)]
struct Route {
    site: u32,
    root: usize,
    alias: usize,
    root_format: u8,
}
const ROUTES_COUNT: usize = 4;
static ROUTES: LazyLock<[Route; ROUTES_COUNT]> = LazyLock::new(|| [
    Route {
        site: sv_core::sym!("Row180PostWeatherCutsSite1") as u32,
        root: sv_core::sym!("Row180PostWeatherCell0BF1FAC0"),
        alias: sv_core::sym!("Row180PostWeatherCell0BF1FB00"),
        root_format: 0x1D,
    },
    Route {
        site: sv_core::sym!("Row180PostWeatherCutsSite2") as u32,
        root: sv_core::sym!("Row180PostWeatherCell0BF1FAC8"),
        alias: sv_core::sym!("Row180PostWeatherCell0BF1FB08"),
        root_format: 0x1C,
    },
    Route {
        site: sv_core::sym!("Row180PostWeatherCutsSite3") as u32,
        root: sv_core::sym!("Row180PostWeatherCell0BF1FAD0"),
        alias: sv_core::sym!("Row180PostWeatherCell0BF1FB10"),
        root_format: 0x1C,
    },
    Route {
        site: sv_core::sym!("Row180PostWeatherCutsSite4") as u32,
        root: sv_core::sym!("Row180PostWeatherCell0BF1FAD8"),
        alias: sv_core::sym!("Row180PostWeatherCell0BF1FB18"),
        root_format: 0x1C,
    },
]);

#[derive(Clone)]
pub(crate) struct Alias {
    backing: usize,
    pub(crate) texture: TransientTexture,
    pub(crate) view: vk::ImageView,
    pub(crate) format: vk::Format,
    pub(crate) range: vk::ImageSubresourceRange,
}

// A cloned Alias owns a lease through TransientTexture. Consumers must also
// retain that texture on the recording/fence and use its actual layout/barrier.
static ALIASES: LazyLock<Mutex<BTreeMap<(usize, usize), Alias>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

unsafe fn get<T: Copy>(base: usize, off: usize) -> T {
    unsafe { (base as *const u8).add(off).cast::<T>().read_unaligned() }
}

fn exact_explicit_request(req: [u8; 28]) -> bool {
    req[..24]
        .chunks_exact(4)
        .zip([2u32, 0, 15, 0, 0xfff, 0])
        .all(|(value, expected)| value == expected.to_le_bytes())
        && req[24..] == [0, 0, 0x1c, 0]
}

/// The stock world serializes these cells against scene teardown. Keep the
/// alias lock out of both engine calls and native owner lookup, including drops.
unsafe fn publish(image: usize, route: Route, a: usize, b: usize, c: usize) -> Result<u32> {
    ensure!(image != 0, "missing title image");
    let prior = if route.root_format == 0x1d { c } else { b };
    let key = (image, route.alias);
    let was_native = ALIASES
        .lock()
        .ok()
        .context("C11 alias lock poisoned")?
        .contains_key(&key);
    if a == 0 {
        ensure!(!was_native, "retire C11 alias before owner change");
        return Ok(STOCK);
    }
    let backing = if route.root_format == 0x1d {
        // Unlike the three defaults, this call receives the backing directly;
        // the immediately preceding stock store has already published the root.
        let root = unsafe { get::<usize>(image, route.root + PE) };
        ensure!(
            root != 0 && unsafe { get::<usize>(root, 8) } == a,
            "wrong C11 explicit backing"
        );
        ensure!(
            b != 0 && unsafe { exact_explicit_request(get(b, 0)) },
            "wrong C11 explicit request"
        );
        a
    } else {
        // The default adapter uses RDI wrapper+8 and format byte +13. The
        // wrapper's RIP cell is written only AFTER the alias call returns.
        ensure!(
            unsafe { get::<u8>(a, 0x13) } == 0x1c,
            "wrong C11 default wrapper format"
        );
        unsafe { get::<usize>(a, 8) }
    };
    ensure!(backing != 0, "missing C11 backing");
    if unsafe { get::<u16>(backing, 0x10) } != 0x0981 {
        ensure!(!was_native, "retire C11 alias before switching to stock");
        return Ok(STOCK);
    }
    // A tag-2 CPU backing alone is also produced by the untouched planner.
    // Only the native publication for this exact backing can claim its alias.
    // G4 publishes this prebound image before row 252 flips mode to 1.
    // The title mode is a drain receipt, not a condition for alias creation.
    let Some(texture) = prebound_texture(image, backing)? else {
        ensure!(
            !was_native,
            "retire C11 alias before switching to stock placement"
        );
        return Ok(STOCK);
    };
    ensure!(prior == 0, "C11 alias has uncleared prior stock resource");
    ensure!(
        unsafe { get::<u16>(backing, 0x38) } != 0
            && unsafe { get::<u16>(backing, 0x38) } == unsafe { get::<u16>(backing, 0x3a) }
            && unsafe { get::<u16>(backing, 0x3c) } == 1
            && unsafe { get::<[u8; 2]>(backing, 0x3e) } == [1, route.root_format]
            && unsafe { get::<u8>(backing, 0x42) } == 1,
        "C11 backing shape/format mismatch"
    );
    ensure!(
        (texture.first_pass, texture.last_pass) == (PASS, PASS)
            && unsafe { get::<u16>(backing, 0x12) } == texture.id,
        "wrong C11 backing ID or pass interval"
    );
    let mapped = crate::vk_formats::engine_format_to_vk(0x1c, 0)
        .context("no verified C11 UNORM view format")?;
    ensure!(
        mapped.aspect == vk::ImageAspectFlags::COLOR,
        "C11 non-color view"
    );
    // G4 produces this exact sampled view: for 0x1D+0x1A8 it used a
    // mutable sRGB image and a UNORM view; 0x1C already is UNORM.
    let view = texture.views.sampled.context("missing C11 sampled view")?;
    let record = Alias {
        backing,
        texture,
        view,
        format: mapped.format,
        range: vk::ImageSubresourceRange::default()
            .aspect_mask(mapped.aspect)
            .level_count(1)
            .layer_count(1),
    };
    let old = {
        let mut aliases = ALIASES.lock().ok().context("C11 alias lock poisoned")?;
        if let Some(old) = aliases.get(&key) {
            ensure!(
                old.backing == record.backing
                    && old.texture.image == record.texture.image
                    && std::sync::Arc::ptr_eq(&old.texture.lease, &record.texture.lease)
                    && old.view == record.view,
                "retire C11 alias before changing its generation"
            );
        }
        aliases.insert(key, record)
    };
    drop(old);
    Ok(DONE)
}

/// Reader lookup uses the exact live backing identity, never console descriptors.
/// `alias` is an ELF cell VA. The caller has already checked the owning pass
/// and extracted the backing from the current engine root publication.
pub(crate) fn acquire(image: usize, alias: usize, backing: usize) -> Option<Alias> {
    ALIASES
        .lock()
        .ok()?
        .get(&(image, alias))
        .filter(|v| v.backing == backing)
        .cloned()
}

/// Final device shutdown fallback, ordered before root owners. No guest call.
pub(crate) fn retire_device() -> bool {
    let retired = match ALIASES.lock() {
        Ok(mut aliases) => std::mem::take(&mut *aliases),
        Err(_) => return false,
    };
    !retired.is_empty()
}

/// Called before retiring or replacing the root; cloned recorder leases survive.
pub(crate) fn retire(image: usize, alias: usize, backing: usize) -> Result<bool> {
    let old = {
        let mut aliases = ALIASES.lock().ok().context("C11 alias lock poisoned")?;
        let key = (image, alias);
        if aliases.get(&key).is_some_and(|v| v.backing == backing) {
            aliases.remove(&key)
        } else {
            None
        }
    };
    Ok(old.is_some())
}

fn prebound_texture(image: usize, backing: usize) -> Result<Option<TransientTexture>> {
    Ok(TEXTURES
        .lock()
        .map_err(|_| anyhow::anyhow!("C11 transient registry poisoned"))?
        .get(&(image, backing))
        .cloned())
}

/// Resolve one alias only after reconciling its CPU root and live publication.
/// No registry lock is held while looking up placement or dropping a lease.
unsafe fn live_alias(image: usize, route: Route, retiring_root: Option<usize>) -> Result<Option<Alias>> {
    ensure!(image != 0, "missing title image");
    let key = (image, route.alias);
    let snapshot = {
        let aliases = ALIASES.lock().ok().context("C11 alias lock poisoned")?;
        aliases.get(&key).cloned()
    };
    let Some(record) = snapshot else {
        return Ok(None);
    };
    ensure!(
        unsafe { get::<usize>(image, route.alias + PE) } == 0,
        "mixed C11 alias cell"
    );
    let current_root = unsafe { get::<usize>(image, route.root + PE) };
    ensure!(
        current_root != 0 && retiring_root.is_none_or(|root| root == current_root),
        "C11 live root changed"
    );
    let backing = unsafe { get::<usize>(current_root, 8) };
    ensure!(backing == record.backing, "C11 backing changed");
    if retiring_root.is_none() {
        let current = prebound_texture(image, backing)?.context("C11 root publication missing")?;
        ensure!(
            (current.first_pass, current.last_pass) == (PASS, PASS)
                && current.id == record.texture.id
                && unsafe { get::<u16>(backing, 0x12) } == current.id
                && current.image == record.texture.image
                && current.views.sampled == Some(record.view)
                && std::sync::Arc::ptr_eq(&current.lease, &record.texture.lease),
            "C11 stale placement"
        );
    }
    Ok(Some(record))
}

/// Native recorder ingress in the exact stock alias-load order at 0650872B..40.
/// `None` is an unclaimed slot, not a null native binding. The recorder must
/// order the real access against the image's producer, with its actual layout.
/// Context 0x3D is the stock recorder selection, not the placement pass 0x32.
///
/// # Safety
/// Call only for the selected 065086E0 renderer operation while the title's
/// mapped image and published roots are live and serialized against teardown.
#[allow(dead_code)] // The 065086E0 weathering recorder still needs to call this.
pub(crate) unsafe fn acquire_weathering_accesses(
    image: usize,
    commands: &mut crate::startup_frame_commands::FrameCommands,
    frame: crate::startup_frame_commands::FrameGeneration,
) -> Result<[Option<Alias>; ROUTES_COUNT]> {
    let mut aliases = std::array::from_fn(|_| None);
    for (slot, route) in aliases.iter_mut().zip(*ROUTES) {
        *slot = unsafe { live_alias(image, route, None) }?;
    }
    for alias in aliases.iter().flatten() {
        alias.texture.retain_for_recording(commands, frame, PASS)?;
    }
    Ok(aliases)
}

/// The stock read shim verifies identity; it does not record Vulkan access.
unsafe fn at_alias_cell(image: usize, route: Route, root: usize, retiring: bool) -> Result<u32> {
    let Some(record) = (unsafe { live_alias(image, route, retiring.then_some(root)) })? else {
        return Ok(STOCK);
    };
    if retiring {
        ensure!(retire(image, route.alias, record.backing)?, "C11 alias retired twice");
    }
    Ok(DONE)
}

/// # Safety
/// Exact checked caller; all engine pointers and root/alias cells must remain
/// live until the original continuation. No callback to guest code is made.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_row180_post_weather_c11_alias(
    image: usize,
    site: u32,
    rdi: usize,
    rsi: usize,
    rdx: usize,
) -> u32 {
    let result = std::panic::catch_unwind(|| {
        if let Some(i) = READS.iter().position(|&s| s == site) {
            return unsafe { at_alias_cell(image, ROUTES[i], 0, false) };
        }
        if let Some(i) = RETIRES.iter().position(|&s| s == site) {
            return unsafe { at_alias_cell(image, ROUTES[i], rdi, true) };
        }
        let route = ROUTES
            .iter()
            .find(|r| r.site == site)
            .context("unknown C11 alias cut")?;
        unsafe { publish(image, *route, rdi, rsi, rdx) }
    });
    match result {
        Ok(Ok(status)) => status,
        Ok(Err(err)) => {
            eprintln!("SkylineVice C11 alias {site:#010x}: {err:#}");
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
    use std::{ffi::CStr, sync::Arc};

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
    fn post_weather_exact_request() {
        let mut req = [0; 28];
        for (i, n) in [2u32, 0, 15, 0, 0xfff, 0].into_iter().enumerate() {
            req[i * 4..i * 4 + 4].copy_from_slice(&n.to_le_bytes());
        }
        req[26] = 0x1c;
        assert!(exact_explicit_request(req));
        for i in 0..28 {
            let mut bad = req;
            bad[i] ^= 1;
            assert!(!exact_explicit_request(bad), "wrong byte {i}");
        }
    }

    #[test]
    #[ignore = "requires RTX 5080"]
    fn post_weather_rtx_5080() -> Result<()> {
        let api = unsafe { ash::Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_2);
        let instance = unsafe {
            api.create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )?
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
        fn mode() -> usize {
            sv_core::sym!("RetailTransientRendererMode")
        }
        let mut guest = vec![0u8; mode() + PE + 1];
        let image = guest.as_mut_ptr().addr();
        let mut request = [0; 28];
        for (i, n) in [2u32, 0, 15, 0, 0xfff, 0].into_iter().enumerate() {
            request[i * 4..i * 4 + 4].copy_from_slice(&n.to_le_bytes());
        }
        request[26] = 0x1c;
        // The real mode byte remains 0 through the first alias publication.
        assert_eq!(
            unsafe { skylinevice_row180_post_weather_c11_alias(image, ROUTES[0].site, 0, 0, 0) },
            STOCK
        );
        for (i, route) in (*ROUTES).into_iter().enumerate() {
            let mut backing = [0u8; 0x48];
            let mut wrapper = [0u8; 0x20];
            let address = backing.as_mut_ptr().addr();
            backing[0x10..0x12].copy_from_slice(&0x0981u16.to_le_bytes());
            backing[0x12..0x14].copy_from_slice(&(i as u16 + 1).to_le_bytes());
            backing[0x38..0x40].copy_from_slice(&[16, 0, 16, 0, 1, 0, 1, route.root_format]);
            backing[0x42] = 1;
            wrapper[8..16].copy_from_slice(&address.to_le_bytes());
            wrapper[0x13] = route.root_format;
            let wrapper = wrapper.as_mut_ptr().addr();
            guest[route.root + PE..route.root + PE + 8].copy_from_slice(&wrapper.to_le_bytes());
            let (rdi, rsi) = if i == 0 {
                (address, request.as_ptr().addr())
            } else {
                (wrapper, 0)
            };
            assert_eq!(
                unsafe {
                    skylinevice_row180_post_weather_c11_alias(image, route.site, rdi, rsi, 0)
                },
                STOCK
            );
            assert!(acquire(image, route.alias, address).is_none());
            let format = if i == 0 {
                vk::Format::R8G8B8A8_SRGB
            } else {
                vk::Format::R8G8B8A8_UNORM
            };
            let formats = [format, vk::Format::R8G8B8A8_UNORM];
            let mut format_list = vk::ImageFormatListCreateInfo::default().view_formats(&formats);
            let mut info = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(format)
                .extent(vk::Extent3D {
                    width: 16,
                    height: 16,
                    depth: 1,
                })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(vk::ImageUsageFlags::SAMPLED);
            if i == 0 {
                info = info
                    .flags(vk::ImageCreateFlags::MUTABLE_FORMAT)
                    .push_next(&mut format_list);
            }
            let native = unsafe { device.create_image(&info, None)? };
            let req = unsafe { device.get_image_memory_requirements(native) };
            let ty = (0..memory.memory_type_count)
                .find(|&n| req.memory_type_bits & (1 << n) != 0)
                .context("no image memory type")?;
            let allocation = unsafe {
                device.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(req.size)
                        .memory_type_index(ty),
                    None,
                )?
            };
            unsafe {
                device.bind_image_memory(native, allocation, 0)?;
            }
            let range = vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1);
            let view = unsafe {
                device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(native)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(vk::Format::R8G8B8A8_UNORM)
                        .subresource_range(range),
                    None,
                )?
            };
            let owner = Arc::new(ImageLease(device.clone(), native, allocation, view));
            let lifetime = Arc::downgrade(&owner);
            unsafe {
                publish_transient_texture(
                    image as *const u8,
                    address,
                    PASS,
                    PASS,
                    native,
                    TransientViews {
                        sampled: Some(view),
                        storage: None,
                        attachment: None,
                    },
                    owner,
                )?;
            }
            assert_eq!(
                unsafe {
                    skylinevice_row180_post_weather_c11_alias(image, route.site, rdi, rsi, 0)
                },
                DONE
            );
            assert_eq!(
                unsafe {
                    skylinevice_row180_post_weather_c11_alias(image, route.site, rdi, rsi, 0)
                },
                DONE
            );
            let (prior_rsi, prior_rdx) = if i == 0 { (rsi, 1) } else { (1, 0) };
            assert_eq!(
                unsafe {
                    skylinevice_row180_post_weather_c11_alias(
                        image, route.site, rdi, prior_rsi, prior_rdx,
                    )
                },
                REJECT
            );
            assert!(acquire(image, route.alias, address + 1).is_none());
            let alias = acquire(image, route.alias, address).context("missing alias")?;
            assert_eq!(alias.view, view);
            assert_eq!(alias.format, vk::Format::R8G8B8A8_UNORM);
            assert_eq!(alias.range.level_count, 1);
            assert_eq!(alias.texture.image, native);
            assert!(!retire(image, route.alias, address + 1)?);
            let call = |site, root| unsafe {
                skylinevice_row180_post_weather_c11_alias(image, site, root, 0, 0)
            };
            assert_eq!(call(READS[i], 0), DONE);
            guest[route.alias + PE] = 1;
            assert_eq!(call(READS[i], 0), REJECT);
            assert_eq!(call(RETIRES[i], wrapper), REJECT);
            guest[route.alias + PE] = 0;
            assert_eq!(call(RETIRES[i], wrapper + 8), REJECT);
            assert_eq!(call(RETIRES[i], wrapper), DONE);
            assert_eq!(call(READS[i], 0), STOCK);
            assert_eq!(call(RETIRES[i], wrapper), STOCK);
            retire_transient_texture(image as *const u8, address)?;
            assert!(acquire(image, route.alias, address).is_none());
            assert!(lifetime.upgrade().is_some());
            drop(alias);
            assert!(lifetime.upgrade().is_none());
        }
        unsafe {
            device.destroy_device(None);
            instance.destroy_instance(None);
        }
        Ok(())
    }
}
