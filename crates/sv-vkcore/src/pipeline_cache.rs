//! An internally synchronized Vulkan pipeline cache for each live renderer device.
//! Disk data is optional. Only the driver interprets the opaque payload.
use ash::{Device, vk};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

const HEADER: usize = 32;
const MAX_BYTES: usize = 128 << 20;
const MAGIC: &[u8; 8] = b"SVVKPC01";

#[derive(Clone, Copy)]
struct Identity {
    vendor: u32,
    device: u32,
    driver: u32,
    uuid: [u8; 16],
}

impl Identity {
    fn filename(self) -> String {
        format!(
            "v1-{:08x}-{:08x}-{:08x}-{:032x}.bin",
            self.vendor,
            self.device,
            self.driver,
            u128::from_be_bytes(self.uuid)
        )
    }

    fn accepts(self, bytes: &[u8]) -> bool {
        (HEADER..=MAX_BYTES).contains(&bytes.len())
            && bytes[..4] == (HEADER as u32).to_le_bytes()
            && bytes[4..8] == 1u32.to_le_bytes()
            && bytes[8..12] == self.vendor.to_le_bytes()
            && bytes[12..16] == self.device.to_le_bytes()
            && bytes[16..32] == self.uuid
    }
}

fn directory() -> Option<PathBuf> {
    match std::env::var_os("SKYLINEVICE_PIPELINE_CACHE_DIR") {
        Some(path) if path.is_empty() || path == "off" => None,
        Some(path) => Some(path.into()),
        None => std::env::var_os("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("SkylineVice").join("pipelines")),
    }
}

// The driver version supplements the Vulkan header, which already carries the UUID.
// Check the exact file length before allocating or offering a seed to Vulkan.
fn read_seed(path: &Path, id: Identity) -> Option<(Vec<u8>, [u8; 32])> {
    let mut file = File::open(path).ok()?;
    let mut header = [0u8; 48];
    file.read_exact(&mut header).ok()?;
    if &header[..8] != MAGIC || header[8..12] != id.driver.to_le_bytes() {
        return None;
    }
    let size = u32::from_le_bytes(header[12..16].try_into().ok()?) as usize;
    if !(HEADER..=MAX_BYTES).contains(&size)
        || file.metadata().ok()?.len() != (size + header.len()) as u64
    {
        return None;
    }
    let mut data = Vec::new();
    data.try_reserve_exact(size).ok()?;
    data.resize(size, 0);
    file.read_exact(&mut data).ok()?;
    let digest: [u8; 32] = header[16..].try_into().ok()?;
    (id.accepts(&data) && Sha256::digest(&data)[..] == digest).then_some((data, digest))
}

fn publish(path: &Path, id: Identity, data: &[u8], digest: &[u8; 32]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = File::create_new(&tmp)?;
    let result = (|| {
        file.write_all(MAGIC)?;
        file.write_all(&id.driver.to_le_bytes())?;
        file.write_all(&(data.len() as u32).to_le_bytes())?;
        file.write_all(digest)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

struct Cache {
    handle: vk::PipelineCache,
    identity: Identity,
    path: Option<PathBuf>,
    saved: Mutex<Option<[u8; 32]>>,
    requests: AtomicU64,
}

static CACHES: LazyLock<Mutex<HashMap<vk::Device, Arc<Cache>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// # Safety
/// Register once before publishing the live device. Properties must describe its physical device.
pub(crate) unsafe fn register(device: &Device, props: &vk::PhysicalDeviceProperties) {
    let identity = Identity {
        vendor: props.vendor_id,
        device: props.device_id,
        driver: props.driver_version,
        uuid: props.pipeline_cache_uuid,
    };
    let path = directory().map(|dir| dir.join(identity.filename()));
    let seed = path.as_deref().and_then(|p| read_seed(p, identity));
    let create = |bytes: &[u8]| unsafe {
        device.create_pipeline_cache(
            &vk::PipelineCacheCreateInfo::default().initial_data(bytes),
            None,
        )
    };
    let seeded = seed.as_ref().and_then(|(bytes, digest)| {
        create(bytes)
            .ok()
            .map(|cache| (cache, bytes.len(), Some(*digest)))
    });
    let Some((handle, loaded, digest)) = seeded.or_else(|| create(&[]).ok().map(|c| (c, 0, None)))
    else {
        let _ = writeln!(
            io::stderr(),
            "SkylineVice pipeline cache load caches=0 bytes=0"
        );
        return;
    };
    let cache = Arc::new(Cache {
        handle,
        identity,
        path,
        saved: Mutex::new(digest),
        requests: AtomicU64::new(0),
    });
    let mut caches = CACHES.lock().unwrap_or_else(|e| e.into_inner());
    if let std::collections::hash_map::Entry::Vacant(slot) = caches.entry(device.handle()) {
        slot.insert(cache);
        drop(caches);
        let _ = writeln!(
            io::stderr(),
            "SkylineVice pipeline cache load caches=1 bytes={loaded}"
        );
    } else {
        drop(caches);
        unsafe { device.destroy_pipeline_cache(handle, None) };
    }
}

/// # Safety
/// The device must remain registered and live until pipeline creation returns.
/// A device outside the renderer pool gets the Vulkan null cache.
pub unsafe fn handle(device: &Device) -> vk::PipelineCache {
    let caches = CACHES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(cache) = caches.get(&device.handle()) else {
        return vk::PipelineCache::null();
    };
    cache.requests.fetch_add(1, Ordering::Relaxed);
    cache.handle
}

// Bound both the driver's allocation request and retries if compilation is still growing the cache.
unsafe fn snapshot(device: &Device, cache: vk::PipelineCache) -> Option<Vec<u8>> {
    let get = device.fp_v1_0().get_pipeline_cache_data;
    for _ in 0..2 {
        let mut size = 0;
        if unsafe { get(device.handle(), cache, &mut size, std::ptr::null_mut()) }
            != vk::Result::SUCCESS
            || !(HEADER..=MAX_BYTES).contains(&size)
        {
            return None;
        }
        let mut data = Vec::<u8>::new();
        data.try_reserve_exact(size).ok()?;
        data.resize(size, 0);
        match unsafe { get(device.handle(), cache, &mut size, data.as_mut_ptr().cast()) } {
            vk::Result::SUCCESS if size <= data.len() => {
                data.truncate(size);
                return Some(data);
            }
            vk::Result::INCOMPLETE => continue,
            _ => return None,
        }
    }
    None
}

unsafe fn save(device: &Device, cache: &Cache) {
    let Some(path) = &cache.path else { return };
    let requests = cache.requests.load(Ordering::Relaxed);
    if requests == 0 {
        return;
    }
    let mut saved = cache.saved.lock().unwrap_or_else(|e| e.into_inner());
    let Some(bytes) = (unsafe { snapshot(device, cache.handle) }) else {
        return;
    };
    if !cache.identity.accepts(&bytes) {
        return;
    }
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    if *saved == Some(digest) {
        return;
    }
    let written = if publish(path, cache.identity, &bytes, &digest).is_ok() {
        *saved = Some(digest);
        bytes.len()
    } else {
        0
    };
    let _ = writeln!(
        io::stderr(),
        "SkylineVice pipeline cache save requests={requests} bytes={written}"
    );
}

/// Save at a loading boundary, outside the per-draw path.
///
/// # Safety
/// The device and cache must stay alive until this call returns.
pub unsafe fn checkpoint(device: &Device) {
    let cache = CACHES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&device.handle())
        .cloned();
    if let Some(cache) = cache {
        unsafe { save(device, &cache) };
    }
}

/// # Safety
/// Stop all cache users, including checkpoints, before retiring the device.
pub(crate) unsafe fn retire(device: &Device) {
    let cache = CACHES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&device.handle());
    if let Some(cache) = cache {
        unsafe {
            save(device, &cache);
            device.destroy_pipeline_cache(cache.handle, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: Identity = Identity {
        vendor: 0x10de,
        device: 42,
        driver: 123,
        uuid: [7; 16],
    };

    fn payload() -> Vec<u8> {
        let mut data = vec![0; HEADER + 4];
        data[..4].copy_from_slice(&32u32.to_le_bytes());
        data[4..8].copy_from_slice(&1u32.to_le_bytes());
        data[8..12].copy_from_slice(&ID.vendor.to_le_bytes());
        data[12..16].copy_from_slice(&ID.device.to_le_bytes());
        data[16..32].copy_from_slice(&ID.uuid);
        data
    }

    #[test]
    fn pipeline_cache_checks_complete_vulkan_identity() {
        let bytes = payload();
        assert!(ID.accepts(&bytes));
        assert!(!ID.accepts(&bytes[..31]));
        for at in [0, 4, 8, 12, 16, 31] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(!ID.accepts(&bad));
        }
    }

    #[test]
    fn pipeline_cache_replaces_atomically_and_rejects_bad_seeds() -> io::Result<()> {
        let path =
            std::env::temp_dir().join(format!("sv-{}-{}.test", std::process::id(), ID.filename()));
        let mut bytes = payload();
        for v in [1, 2] {
            bytes[HEADER] = v;
            let hash = Sha256::digest(&bytes).into();
            publish(&path, ID, &bytes, &hash)?;
            assert_eq!(read_seed(&path, ID), Some((bytes.clone(), hash)));
        }
        assert!(read_seed(&path, Identity { driver: 999, ..ID }).is_none());
        let mut file = fs::read(&path)?;
        for index in [0, 8, 15, 16, file.len() - 1] {
            file[index] ^= 0xff;
            fs::write(&path, &file)?;
            assert!(read_seed(&path, ID).is_none());
            file[index] ^= 0xff;
        }
        fs::write(&path, &file[..file.len() - 1])?;
        assert!(read_seed(&path, ID).is_none());
        fs::remove_file(path)
    }
}
