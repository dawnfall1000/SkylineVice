//! Separate Subsurface Scatter buffers, after the tiled child at ELF 064D3CC4.
//!
//! Keep 02997419 and the interleaved reflection lookups. 029976C6 owns an
//! uninitialized 128×48 record table: 0406A46A/0406A4AE writes its full 0x1800
//! bytes through the engine DMA path (026AF83), and 00932742 binds its inline
//! read view. Each 8×4 root has its own backing and receives the same initial
//! bytes, but 064AC0AA / 064ACD42 bind their separate writable byte views and
//! 064ACAEC / 064AD354 consume the respective roots as offset-zero dispatch
//! arguments (00923D92 / 00923DC5). Do not deduplicate the literal uploads.
//!
//! At 0406A3F5 the stock writer has filled R14. The native copy replaces
//! the 99h/81h declarations and kind-1 transfer before the stock dirty reset.
//! Remaining consumer guards precede the loads in `consumer_cut`, including
//! the null-skipping bookkeeping branches. The existing declaration guards
//! are later than some of these loads. This module does not lower those passes.

use crate::{
    stream_upload::with_eager_texture_upload,
    vk_device::with_startup_device,
    vk_buffers::OwnedBuffer,
    startup_frame_commands::{FrameCommands, FrameGeneration},
    startup_guard_log::effect_bridge_result,
    stream_upload::{AccessScope, BufferTarget, UploadCopy, UploadPoint},
};
use anyhow::{Context, Result, ensure};
use ash::{Device, vk};
use std::sync::{Arc, Mutex, MutexGuard};
use sv_prim::startup_prim_rawview::RootBacking;
use sv_prim::startup_reader_draws::BufferSlice;

const PE_SHIFT: usize = 0x10000;
static LITERAL: sv_core::startup_symbols::Address =
    sv_core::startup_symbols::Address::new(|| sv_core::sym!("Row180TiledRawBuffersSeed"));
const SEED_LEN: usize = 32;
const SEED_HASH: u64 = 0xdc68_b511_ddc2_e315;
const TABLE_SIZE: u64 = 0x1800;
const WHOLE_VIEW: [u8; 12] = [0, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0];

// Order of original calls, including the two explicit whole-range views.
static PRODUCERS: std::sync::LazyLock<[usize; 5]> = std::sync::LazyLock::new(|| [
    sv_core::sym!("Row180SubsurfaceBuffersProducersAnchor1"),
    sv_core::sym!("Row180SubsurfaceBuffersProducersAnchor2"),
    sv_core::sym!("Row180SubsurfaceBuffersProducersAnchor3"),
    sv_core::sym!("Row180SubsurfaceBuffersProducersAnchor4"),
    sv_core::sym!("Row180SubsurfaceBuffersProducersAnchor5"),
]);
const PAIR_COUNT: usize = 5;
static GUEST_SLOTS: std::sync::LazyLock<[usize; PAIR_COUNT]> = std::sync::LazyLock::new(|| [
    sv_core::sym!("Row180SubsurfaceBuffersAddress0BF1FEA0"),
    sv_core::sym!("Row180SubsurfaceBuffersAddress0BF1FE68"),
    sv_core::sym!("Row180SubsurfaceBuffersAddress0BF1FE70"),
    sv_core::sym!("Row180SubsurfaceBuffersAddress0BF1FE80"),
    sv_core::sym!("Row180SubsurfaceBuffersAddress0BF1FE88"),
]);
static RETIRE: std::sync::LazyLock<[usize; 5]> = std::sync::LazyLock::new(|| [
    sv_core::sym!("Row180SubsurfaceBuffersRetireAnchor18"),
    sv_core::sym!("Row180SubsurfaceBuffersRetireAnchor20"),
    sv_core::sym!("Row180SubsurfaceBuffersRetireAnchor19"),
    sv_core::sym!("Row180SubsurfaceBuffersRetireAnchor22"),
    sv_core::sym!("Row180SubsurfaceBuffersRetireAnchor21"),
]);

struct Buffer {
    backing: Arc<OwnedBuffer>,
    upload: Option<UploadPoint>,
}

struct WritableView {
    device: Device,
    view: vk::BufferView,
    root: Arc<Buffer>,
}

impl Drop for WritableView {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer_view(self.view, None) };
    }
}

#[derive(Clone)]
enum Resource {
    Buffer(Arc<Buffer>),
    View(Arc<WritableView>),
}

struct Publication {
    image: usize,
    // Set on this allocation only after the full 0406A3F5 copy records.
    table_uploaded: bool,
    // Handled native allocation failure: intentionally retains ownership of
    // the stock null store until cleanup. It is not a successful resource.
    resource: Option<Resource>,
}

static OWNERS: Mutex<[Option<Publication>; PAIR_COUNT]> =
    Mutex::new([const { None }; PAIR_COUNT]);

fn owners() -> Result<MutexGuard<'static, [Option<Publication>; PAIR_COUNT]>> {
    OWNERS
        .lock()
        .ok()
        .context("subsurface buffer owner lock poisoned")
}

#[cfg(test)]
fn acquire(image: usize, index: usize) -> Result<Resource> {
    let owners = owners()?;
    let owner = owners[index]
        .as_ref()
        .context("subsurface buffer not published")?;
    ensure!(owner.image == image, "foreign subsurface buffer image");
    owner
        .resource
        .clone()
        .context("subsurface buffer allocation failed")
}

/// 00932736..54 reads BF1FEA0+28. The native root owns that entire range
/// even though the factory deliberately leaves the guest pointer null.
pub(crate) fn sampled_table(image: usize) -> Result<BufferSlice> {
    let owners = owners()?;
    let owner = owners[0].as_ref().context("missing subsurface table")?;
    let root = upload_target(image, Some(owner))?.context("missing subsurface root")?;
    table_slice(root, owner.table_uploaded)
}

fn table_slice(root: RootBacking, uploaded: bool) -> Result<BufferSlice> {
    ensure!(uploaded, "subsurface table awaiting 0406A3F5 upload");
    ensure!(
        root.buffer != vk::Buffer::null() && root.base == 0 && root.size == TABLE_SIZE,
        "invalid subsurface table range"
    );
    Ok(BufferSlice { buffer: root.buffer, offset: 0, range: TABLE_SIZE, lease: root.lease })
}

/// Retain the uploaded allocation until this recording retires.
pub(crate) fn table_binding(
    image: usize,
    frames: &mut FrameCommands,
    frame: FrameGeneration,
) -> Result<vk::DescriptorBufferInfo> {
    let table = sampled_table(image)?;
    let info = vk::DescriptorBufferInfo::default()
        .buffer(table.buffer)
        .range(table.range);
    frames.retain(frame, table.lease)?;
    Ok(info)
}

fn make_table() -> Result<Resource> {
    with_startup_device(|instance, physical, device| {
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        ensure!(
            TABLE_SIZE <= u64::from(limits.max_storage_buffer_range),
            "subsurface table exceeds storage range"
        );
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let backing = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                TABLE_SIZE,
                vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?
        };
        Ok(Resource::Buffer(Arc::new(Buffer {
            backing: Arc::new(backing),
            upload: None,
        })))
    })
}

fn seed_hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

fn make_dispatch_root(seed: &[u8]) -> Result<Resource> {
    with_eager_texture_upload(|instance, physical, device, _, uploads| {
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        let backing = unsafe {
            OwnedBuffer::allocate(
                device,
                &memory,
                SEED_LEN as u64,
                vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                    | vk::BufferUsageFlags::INDIRECT_BUFFER
                    | vk::BufferUsageFlags::TRANSFER_DST,
                vk::MemoryPropertyFlags::DEVICE_LOCAL,
            )?
        };
        let backing = Arc::new(backing);
        // The upload retains the underlying lease even if startup is torn down
        // before command recording. Owner and handle are the same allocation.
        uploads.collect()?;
        let source = uploads.arena().reserve(SEED_LEN, 4)?.fill(seed)?;
        let mut batch = vec![UploadCopy::Buffer(
            source,
            BufferTarget {
                buffer: backing.handle(),
                capacity: SEED_LEN as u64,
                offset: 0,
                before: AccessScope::NONE,
                after: AccessScope {
                    stages: vk::PipelineStageFlags2::COMPUTE_SHADER
                        | vk::PipelineStageFlags2::DRAW_INDIRECT,
                    access: vk::AccessFlags2::SHADER_STORAGE_READ
                        | vk::AccessFlags2::SHADER_STORAGE_WRITE
                        | vk::AccessFlags2::INDIRECT_COMMAND_READ,
                },
                owner: backing.clone(),
            },
        )];
        let upload = unsafe { uploads.submit(&mut batch) }?;
        Ok(Resource::Buffer(Arc::new(Buffer {
            backing,
            upload: Some(upload),
        })))
    })
}

fn make_view(root: Arc<Buffer>) -> Result<Resource> {
    with_startup_device(|instance, physical, device| {
        // The 0x27 branch at 014CA369 creates a byte view whose texel count
        // is the parent count × stride, not an eight-element 32-bit view.
        let format = vk::Format::R8_UINT;
        let props = unsafe { instance.get_physical_device_format_properties(physical, format) };
        ensure!(
            props
                .buffer_features
                .contains(vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER),
            "subsurface R8_UINT storage texel buffers unsupported"
        );
        let info = vk::BufferViewCreateInfo::default()
            .buffer(root.backing.handle())
            .format(format)
            .range(SEED_LEN as u64);
        let view = unsafe { device.create_buffer_view(&info, None) }?;
        Ok(Resource::View(Arc::new(WritableView {
            device: device.clone(),
            view,
            root,
        })))
    })
}

fn nullable(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<vk::Result>().copied(),
        Some(
            vk::Result::ERROR_OUT_OF_HOST_MEMORY
                | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
                | vk::Result::ERROR_TOO_MANY_OBJECTS
        )
    )
}

unsafe fn guest_slot(image: usize, index: usize) -> Result<usize> {
    ensure!(image != 0, "missing subsurface title image");
    let addr = image
        .checked_add(PE_SHIFT + (*GUEST_SLOTS)[index])
        .context("subsurface slot overflow")?;
    // SAFETY: the checked producer/retirement hook supplies the pinned PE.
    Ok(unsafe { (addr as *const usize).read_unaligned() })
}

fn consumer_cut(site: usize) -> Option<usize> {
    match site {
        candidate if candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor6") || candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor8") || candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor9") => Some(0),
        candidate if candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor12") || candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor13") => Some(1),
        candidate if candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor10") || candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor11") => Some(2),
        candidate if candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor16") || candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor17") => Some(3),
        candidate if candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor14") || candidate == sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor15") => Some(4),
        _ => None,
    }
}

/// # Safety
/// Only the five byte-checked CALL cuts may invoke this with the pinned PE.
/// `saved` is the `_Thunk` saved-GPR base; its +D0,+D8,+E0 are the stock
/// outgoing stack arguments at the CALL cut, not callee stack offsets.
/// Stock RCX/RSI stack records, including the exact live copy at RBP-0x50,
/// must remain readable. Preserve the original pointer stores and all other
/// calls. Return 0 to replay stock, 1 or 3 to return stock RAX=0 to the next
/// instruction (success / handled allocation failure), or 2 to trap. Return
/// 4 replays the explicit view on a failed native root (stock null-root
/// INT 41 at 0135E038). Do not bypass that failure path.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_row180_subsurface_buffer(
    image: usize,
    site: usize,
    saved: usize,
    rbp: usize,
) -> u32 {
    effect_bridge_result("row 180 subsurface buffer", || {
        let index = PRODUCERS
            .iter()
            .position(|&s| s == site)
            .context("unknown subsurface producer")?;
        ensure!(saved != 0, "missing subsurface saved arguments");
        let arg = |offset: usize| unsafe { ((saved + offset) as *const usize).read_unaligned() };
        let mut owners = owners()?;
        ensure!(
            owners[index].is_none() && owners.iter().flatten().all(|owner| owner.image == image),
            "duplicate or foreign subsurface buffer publication"
        );
        let guest = unsafe { guest_slot(image, index)? };
        let resource = match index {
            0 | 1 | 3 => {
                let (count, stride, option, format) = if index == 0 {
                    (128, 48, 0x108, 0x2d)
                } else {
                    (8, 4, 0x90, 0x27)
                };
                ensure!(
                    [
                        arg(0x20) as u32,
                        arg(0x28) as u32,
                        arg(0x30) as u32,
                        arg(0x18) as u32,
                        arg(0x10) as u32,
                        arg(0xd0) as u32,
                        arg(0xd8) as u32
                    ] == [count, stride, 1, option, 0, format, 0]
                        && arg(0xe0) == if index == 0 { 0 } else { guest },
                    "subsurface root argument tuple changed"
                );
                // The table factory never takes the previous slot as input;
                // only the two dispatch root calls have a stock replacement arm.
                if guest != 0 {
                    ensure!(
                        index != 0 && owners.iter().all(Option::is_none),
                        "mixed stock/native subsurface roots"
                    );
                    return Ok(0);
                }
                if index == 0 {
                    ensure!(
                        arg(0x38) == 0,
                        "subsurface table has unexpected initialization"
                    );
                    make_table()
                } else {
                    let desc = rbp
                        .checked_sub(0x78)
                        .context("subsurface descriptor address underflow")?;
                    let data = rbp
                        .checked_sub(0x50)
                        .context("subsurface seed address underflow")?;
                    ensure!(arg(0x38) == desc, "subsurface seed descriptor moved");
                    // SAFETY: the call-site contract supplies these live stack and PE spans.
                    let descriptor = unsafe { std::slice::from_raw_parts(desc as *const u8, 0x25) };
                    ensure!(
                        descriptor[..8] == data.to_le_bytes()
                            && descriptor[8..16] == SEED_LEN.to_le_bytes()
                            && descriptor[16..].iter().all(|&b| b == 0),
                        "subsurface seed descriptor changed"
                    );
                    let seed = unsafe { std::slice::from_raw_parts(data as *const u8, SEED_LEN) };
                    let literal = image
                        .checked_add(PE_SHIFT + *LITERAL)
                        .context("subsurface literal address overflow")?;
                    let original =
                        unsafe { std::slice::from_raw_parts(literal as *const u8, SEED_LEN) };
                    ensure!(
                        seed == original && seed_hash(seed) == SEED_HASH,
                        "subsurface seed differed from pinned retail"
                    );
                    make_dispatch_root(seed)
                }
            }
            2 | 4 => {
                let stock_root = unsafe { guest_slot(image, index - 1)? };
                let desc = rbp
                    .checked_sub(0x84)
                    .context("subsurface view address underflow")?;
                ensure!(
                    arg(0x20) == stock_root && arg(0x28) == desc && arg(0x30) == 0,
                    "subsurface explicit-view argument tuple changed"
                );
                // SAFETY: the producer passes its live 12-byte stack record.
                ensure!(
                    unsafe { (desc as *const [u8; 12]).read_unaligned() } == WHOLE_VIEW,
                    "subsurface explicit view is not whole range"
                );
                let Some(root) = &owners[index - 1] else {
                    return Ok(0);
                };
                ensure!(
                    guest == 0 && stock_root == 0,
                    "mixed stock/native subsurface view"
                );
                match &root.resource {
                    Some(Resource::Buffer(root)) => make_view(root.clone()),
                    None => return Ok(4),
                    Some(Resource::View(_)) => {
                        anyhow::bail!("subsurface explicit view has no root")
                    }
                }
            }
            _ => unreachable!(),
        };
        let (status, resource) = match resource {
            Ok(resource) => (1, Some(resource)),
            Err(error) if nullable(&error) => {
                eprintln!(
                    "SkylineVice row 180 subsurface producer {site:#x} allocation failed: {error:#}"
                );
                (3, None)
            }
            Err(error) => return Err(error),
        };
        owners[index] = Some(Publication { image, resource, table_uploaded: false });
        eprintln!("SkylineVice row 180 subsurface producer {site:#x} status {status}");
        Ok(status)
    })
    .unwrap_or(2)
}

// Resolve and retain under the same lock, then drop the lock before entering
// the recorder. An allocation failure is still a native publication.
fn upload_target(image: usize, publication: Option<&Publication>) -> Result<Option<RootBacking>> {
    let Some(owner) = publication else { return Ok(None) };
    ensure!(owner.image == image, "foreign subsurface table upload");
    let Some(Resource::Buffer(root)) = &owner.resource else {
        anyhow::bail!("subsurface upload table allocation missing");
    };
    Ok(Some(RootBacking {
        buffer: root.backing.handle(),
        base: 0,
        size: TABLE_SIZE,
        generation: 0,
        lease: root.clone(),
    }))
}

fn mark_uploaded(ready: &mut bool, current: &RootBacking, copied: &RootBacking) -> Result<()> {
    ensure!(
        current.buffer == copied.buffer && Arc::ptr_eq(&current.lease, &copied.lease),
        "subsurface table replaced during upload"
    );
    *ready = true;
    Ok(())
}

/// # Safety
/// For a published table, records points at the 128 packed 48-byte records
/// built by 0406A342..0406A3E1. The producer owns them until this call returns.
unsafe fn upload_table(
    target: Option<RootBacking>,
    records: *const u8,
    record: impl FnOnce(&RootBacking, &[u8]) -> Result<bool>,
) -> Result<u32> {
    let Some(target) = target else { return Ok(0) };
    ensure!(!records.is_null(), "missing subsurface table CPU records");
    let bytes = unsafe { std::slice::from_raw_parts(records, TABLE_SIZE as usize) };
    ensure!(record(&target, bytes)?, "subsurface table upload has no active native recording");
    Ok(1)
}

/// # Safety
/// Only the 0406A3F5 thunk may pass the mapped title image and live R14.
/// Status 0 replays the original load, 1 resumes at the stock dirty clear,
/// and 2 stops without acknowledging the update.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_upload_row180_subsurface_table(
    image: usize,
    records: *const u8,
) -> u32 {
    effect_bridge_result("row 180 subsurface table upload 0406A3F5", || {
        let target = {
            let mut owners = owners()?;
            let target = upload_target(image, owners[0].as_ref())?;
            if let Some(owner) = owners[0].as_mut() {
                owner.table_uploaded = false;
            }
            target
        };
        let record = |root: &RootBacking, bytes: &[u8]| {
            let recorded = crate::startup_reader_chokes::try_with_recording(image, &mut |rec| {
                // Shared copy retains staging and destination until retirement,
                // orders prior accesses before COPY and publishes the range
                // through the Toolkit transfer-write dependency.
                sv_prim::startup_reader_draws::copy_transfer::record_cpu_buffer_copy(
                    image, root, 0, bytes, rec,
                ).context("subsurface table copy at 0406A4AE")
            })?;
            if recorded {
                let mut owners = owners()?;
                let owner = owners[0].as_mut().context("subsurface table retired during upload")?;
                let current = upload_target(image, Some(owner))?.context("missing subsurface root")?;
                mark_uploaded(&mut owner.table_uploaded, &current, root)?;
            }
            Ok(recorded)
        };
        unsafe { upload_table(target, records, record) }
    })
    .unwrap_or(2)
}

/// 0 replays the original load; 2 traps until that consumer is lowered.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_row180_subsurface_buffer(
    image: usize,
    site: usize,
) -> u32 {
    effect_bridge_result("row 180 subsurface buffer consumer", || {
        let index = consumer_cut(site).context("unknown subsurface consumer cut")?;
        if let Some(owner) = &owners()?[index] {
            ensure!(owner.image == image, "foreign subsurface buffer consumer");
            anyhow::bail!("subsurface buffer at ELF {site:#x} requires native consumer");
        }
        Ok(0)
    })
    .unwrap_or(2)
}

/// # Safety
/// The exact cleanup loads in RETIRE supply the mapped pinned PE. Preserve
/// stock cleanup around them, including the other owners and resets. The
/// guest pointer stays null; detached resources live through retained frames
/// and in-flight initialization uploads. Replay the load on status 0 or 1.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_row180_subsurface_buffer(
    image: usize,
    site: usize,
) -> u32 {
    effect_bridge_result("row 180 subsurface buffer retire", || {
        let index = RETIRE
            .iter()
            .position(|&s| s == site)
            .context("unknown subsurface retire cut")?;
        let mut owners = owners()?;
        let Some(owner) = &owners[index] else {
            return Ok(0);
        };
        ensure!(
            owner.image == image && unsafe { guest_slot(image, index)? } == 0,
            "subsurface retirement ownership changed"
        );
        if index == 1 || index == 3 {
            ensure!(
                owners[index + 1].is_none(),
                "subsurface root retired before its explicit view"
            );
        }
        let detached = owners[index].take();
        drop(owners);
        drop(detached);
        Ok(1)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsurface_upload_unpublished_replays_and_failed_publication_refuses() {
        let target = upload_target(1, None).unwrap();
        assert_eq!(unsafe { upload_table(target, std::ptr::null(), |_, _| unreachable!()) }.unwrap(), 0);
        let failed = Publication { image: 1, resource: None, table_uploaded: false };
        assert!(upload_target(1, Some(&failed)).is_err());
        assert!(upload_target(2, Some(&failed)).is_err());
        assert_eq!(consumer_cut(sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor7")), None);
        for site in [sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor6"),
                     sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor8"),
                     sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor9")] {
            assert_eq!(consumer_cut(site), Some(0));
        }
    }

    #[test]
    fn sampled_table_requires_recorded_copy_on_same_allocation() -> Result<()> {
        use ash::vk::Handle;
        let lease: Arc<dyn Send + Sync> = Arc::new(1u8);
        let root = |lease: Arc<dyn Send + Sync>| RootBacking {
            buffer: vk::Buffer::from_raw(71), size: TABLE_SIZE, base: 0, generation: 0, lease,
        };
        let mut ready = false;
        assert!(table_slice(root(lease.clone()), ready).is_err());
        let copied = root(lease.clone());
        mark_uploaded(&mut ready, &root(lease.clone()), &copied)?;
        let slice = table_slice(root(lease.clone()), ready)?;
        assert!(Arc::ptr_eq(&lease, &slice.lease));
        assert_eq!((slice.buffer, slice.offset, slice.range), (copied.buffer, 0, 128 * 48));
        let mut fresh = false;
        let replacement = root(Arc::new(2u8));
        assert!(mark_uploaded(&mut fresh, &replacement, &copied).is_err());
        assert!(table_slice(replacement, fresh).is_err());
        Ok(())
    }

    #[test]
    fn subsurface_upload_requires_recording_and_copies_all_records() {
        let bytes = std::array::from_fn::<_, {128 * 48}, _>(|i| (i / 48) as u8);
        let target = || Some(RootBacking {
            buffer: vk::Buffer::null(), size: TABLE_SIZE, base: 0, generation: 0, lease: Arc::new(()),
        });
        let result = unsafe { upload_table(target(), bytes.as_ptr(), |root, source| {
            assert_eq!(root.size, 0x1800);
            assert_eq!(source, bytes.as_slice());
            Ok(true)
        }) };
        assert_eq!(result.unwrap(), 1);
        assert!(unsafe { upload_table(target(), bytes.as_ptr(), |_, _| Ok(false)) }.is_err());
        assert!(unsafe { upload_table(target(), bytes.as_ptr(), |_, _| anyhow::bail!("record failed")) }.is_err());
    }

    #[test]
    fn dispatch_arguments_and_view_guards_correspond() {
        for (root, view, binding, dispatch) in [
            (1, 2, sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor10"), sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor13")),
            (3, 4, sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor14"), sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor17")),
        ] {
            assert_eq!(consumer_cut(binding), Some(view));
            assert_eq!(consumer_cut(dispatch), Some(root));
            assert!((*RETIRE)[view] < (*RETIRE)[root]);
            assert_ne!((*GUEST_SLOTS)[root], (*GUEST_SLOTS)[view]);
        }
        assert_eq!(consumer_cut(sv_core::sym!("Row180SubsurfaceBuffersAnchorsAnchor25")), None);
        assert_eq!(128 * 48, TABLE_SIZE);
    }

    #[test]
    #[ignore = "requires the local retail ELF and a Vulkan 1.3 adapter; no title execution"]
    fn retail_requests_create_distinct_vulkan_backings() -> Result<()> {
        use crate::renderer_resources::skylinevice_initialize_renderer_pool;
        use std::io::{Read, Seek};

        let elf = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../_decomp/ps5-retail/eboot.elf");
        let mut file = std::fs::File::open(elf)?;
        file.seek(std::io::SeekFrom::Start((*LITERAL + 0x4000) as u64))?;
        let mut seed = [0; SEED_LEN];
        file.read_exact(&mut seed)?;
        assert_eq!(seed_hash(&seed), SEED_HASH);
        ensure!(
            skylinevice_initialize_renderer_pool(1),
            "renderer pool unavailable"
        );

        let mut mapped = vec![0_u8; PE_SHIFT + (*GUEST_SLOTS)[0] + size_of::<usize>()];
        mapped[PE_SHIFT + (*LITERAL)..][..SEED_LEN].copy_from_slice(&seed);
        let image = mapped.as_mut_ptr().expose_provenance();
        let mut frame = [0_u8; 0x90];
        let rbp = frame.as_mut_ptr().wrapping_add(0x90).expose_provenance();
        let literal_offset = 0x90 - 0x50;
        let desc_offset = 0x90 - 0x78;
        let view_offset = 0x90 - 0x84;
        frame[literal_offset..][..SEED_LEN].copy_from_slice(&seed);
        frame[desc_offset..][..8].copy_from_slice(&(rbp - 0x50).to_le_bytes());
        frame[desc_offset + 8..][..8].copy_from_slice(&SEED_LEN.to_le_bytes());
        frame[view_offset..][..12].copy_from_slice(&WHOLE_VIEW);
        for (index, site) in PRODUCERS.into_iter().enumerate() {
            let args: &[(usize, usize)] = match index {
                0 => &[
                    (0x20, 128),
                    (0x28, 48),
                    (0x30, 1),
                    (0x18, 0x108),
                    (0xd0, 0x2d),
                ],
                1 | 3 => &[
                    (0x20, 8),
                    (0x28, 4),
                    (0x30, 1),
                    (0x38, rbp - 0x78),
                    (0x18, 0x90),
                    (0xd0, 0x27),
                ],
                2 | 4 => &[(0x28, rbp - 0x84)],
                _ => unreachable!(),
            };
            let mut saved = [0_usize; 0xe8 / 8];
            for &(offset, value) in args {
                saved[offset / 8] = value;
            }
            assert_eq!(
                unsafe {
                    skylinevice_prepare_row180_subsurface_buffer(
                        image,
                        site,
                        saved.as_ptr().expose_provenance(),
                        rbp,
                    )
                },
                1
            );
        }

        let Resource::Buffer(table) = acquire(image, 0)? else {
            anyhow::bail!("missing table")
        };
        let Resource::View(first) = acquire(image, 2)? else {
            anyhow::bail!("missing first view")
        };
        let Resource::View(second) = acquire(image, 4)? else {
            anyhow::bail!("missing second view")
        };
        assert_ne!(first.view, second.view);
        assert_ne!(first.root.backing.handle(), second.root.backing.handle());
        assert_ne!(first.root.backing.handle(), table.backing.handle());
        assert_ne!(first.root.upload, second.root.upload);
        assert_eq!(
            skylinevice_guard_row180_subsurface_buffer(image, sv_core::sym!("Row180SubsurfaceBuffersGuardsAnchor10")),
            2
        );
        for index in [0, 2, 1, 4, 3] {
            assert_eq!(
                unsafe { skylinevice_retire_row180_subsurface_buffer(image, (*RETIRE)[index]) },
                1
            );
            assert!(acquire(image, index).is_err());
        }
        assert_ne!(first.root.backing.handle(), vk::Buffer::null());
        with_eager_texture_upload(|_, _, device, _, uploads| {
            unsafe { device.device_wait_idle() }?;
            Ok(uploads.collect()?)
        })
    }
}
