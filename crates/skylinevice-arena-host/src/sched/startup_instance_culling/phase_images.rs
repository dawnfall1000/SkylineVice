//! Sampled-view identity at 064488FA / 06448A08 before T32 conversion.
//! Leases preserve the selected allocation and view, not upload readiness.

use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::startup_guard_log::effect_bridge_result;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use sv_prim::startup_prim_texfamily::{OwnedSampledView, acquire_sampled_read, acquire_sampled_view};

const COMPANION_RECORD: u32 = 0x0B3E_FCA0;
const COMPANION_WRAPPER: u32 = 0x0B3E_FC98;

struct Slot {
    image: usize,
    record: usize,
    expected: Option<usize>,
    view: Result<OwnedSampledView>,
}

struct Views {
    primary: Slot,
    companion: Option<Slot>,
}

pub(super) struct Capture {
    route: u32,
    primary: usize,
    views: OnceLock<Result<Views>>,
}

type Blocks = HashMap<usize, Arc<Capture>>;
static IMAGES: LazyLock<Mutex<HashMap<usize, Blocks>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn reserve(image: usize, block: usize, primary: usize, route: u32) -> Arc<Capture> {
    // Replace before reading any input. Completion writes only this Arc, so
    // neither an older lookup nor a lookup spanning reset can republish itself.
    let capture = Arc::new(Capture { route, primary, views: OnceLock::new() });
    let old = IMAGES.lock().unwrap_or_else(|e| e.into_inner())
        .entry(image).or_default().insert(block, capture.clone());
    drop(old);
    capture
}

pub(super) fn lookup(image: usize, worker: usize, shared: usize) -> [Option<Arc<Capture>>; 2] {
    let images = IMAGES.lock().unwrap_or_else(|e| e.into_inner());
    [worker, shared].map(|block| {
        if block == 0 { return None; }
        images.get(&image)?.get(&block).cloned()
    })
}

fn records(mem: &dyn TitleMemory, primary: usize, route: u32) -> Result<(usize, Option<(usize, usize)>)> {
    ensure!(route <= 2, "unknown phase image route {route}");
    let record = mem.u64_at(primary.checked_add(0x28).context("phase image object overflow")?)? as usize;
    let companion = if route == 0 {
        // 01BC7B3C..01BC7B4B publishes a wrapper and its backing's +28h record.
        let wrapper = mem.global_ptr(COMPANION_WRAPPER)?;
        let backing = mem.u64_at(wrapper.checked_add(8).context("phase companion wrapper overflow")?)?;
        Some((mem.global_ptr(COMPANION_RECORD)?, backing as usize))
    } else {
        None
    };
    Ok((record, companion))
}

fn acquire(image: usize, primary: usize, route: u32) -> Result<Views> {
    let mem = ImageMemory::live()?;
    let (record, companion) = records(&mem, primary, route)?;
    let lease = |record, expected| Slot {
        image,
        record,
        expected,
        view: acquire_sampled_view(image, record, expected),
    };
    Ok(Views {
        primary: lease(record, Some(primary)),
        companion: companion.map(|(record, backing)| lease(record, Some(backing))),
    })
}

/// 0645C53E, after fallback publication and before the next phase jobs.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_begin_cull_phase_images(image: usize) {
    let old = IMAGES.lock().unwrap_or_else(|e| e.into_inner()).remove(&image);
    drop(old);
}

/// # Safety
/// Called at the pre-T32 producer with the live primary object and image globals.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_capture_cull_phase_images(
    image: usize, block: usize, primary: usize, route: u32,
) {
    let _ = effect_bridge_result("cull phase image capture", || {
        let capture = reserve(image, block, primary, route);
        // Keep failures on this block for the batch summary. Stock continues.
        let _ = capture.views.set(acquire(image, primary, route));
        Ok(())
    });
}

/// Compact native descriptor order and copies of the masked CPU constants.
/// A fallback block still has no sampled-image selection of its own.
pub(super) struct PhaseTable {
    pub(super) views: Vec<OwnedSampledView>,
    pub(super) worker: Vec<u8>,
    pub(super) shared: Vec<u8>,
}

fn selected(capture: Option<&Capture>) -> Result<(&OwnedSampledView, Option<&OwnedSampledView>)> {
    let capture = capture.context("missing phase image capture")?;
    let views = capture.views.get().context("phase image capture pending")?
        .as_ref().map_err(|err| anyhow::anyhow!("{err:#}"))?;
    fn view(slot: &Slot) -> Result<&OwnedSampledView> {
        slot.view.as_ref().map_err(|err| anyhow::anyhow!("record {:#x}: {err:#}", slot.record))
    }
    Ok((view(&views.primary)?, views.companion.as_ref().map(view).transpose()?))
}

fn cs619_format(route: u32, companion: bool, format: vk::Format) -> Result<()> {
    // At 064488FA route 2 can select the title's default UNORM primary.
    // Preserve its native view and swizzle. The depth paths remain scalar.
    ensure!(
        format == vk::Format::R32_SFLOAT
            || (route == 2 && !companion && format == vk::Format::R8G8B8A8_UNORM),
        "CS619 route {route} companion={companion} incompatible sampled format {format:?}"
    );
    Ok(())
}

/// Validate the original slots while their roles are still distinct. This is
/// CS619-specific and must not restrict shared table packing or CS621.
pub(super) fn validate_cs619(inputs: &super::phase_inputs::PhaseInputs) -> Result<()> {
    fn validate(capture: Option<&Capture>) -> Result<()> {
        let capture = capture.context("missing phase image capture")?;
        let (primary, companion) = selected(Some(capture))?;
        cs619_format(capture.route, false, primary.format())?;
        if let Some(view) = companion {
            cs619_format(capture.route, true, view.format())?;
        }
        Ok(())
    }
    validate(inputs.worker_capture.as_deref()).context("CS619 worker phase images")?;
    if !inputs.fallback {
        validate(inputs.shared_capture.as_deref()).context("CS619 shared phase images")?;
    }
    Ok(())
}

// CS619 D3C/D48 gates the companion on nonzero. D5C/D68/D70 can select
// primary index zero. If a companion aliases slot zero it needs a nonzero alias.
fn pack_block<T: Clone, K: Eq>(
    source: Option<&[u8]>,
    selection: Option<(&T, Option<&T>)>,
    views: &mut Vec<T>,
    key: impl Fn(&T) -> K,
) -> Result<Vec<u8>> {
    let source = source.context("missing phase constants")?;
    ensure!(source.len() == 0x3cc, "phase constants length {:#x}", source.len());
    let mut bytes = source.to_vec();
    let mut index = |view: &T, first: usize| {
        if let Some(i) = views.iter().enumerate().skip(first).find_map(|(i, v)| (key(v) == key(view)).then_some(i)) {
            return i as u32;
        }
        let i = views.len();
        views.push(view.clone());
        i as u32
    };
    let (primary, companion) = match selection {
        Some((primary, companion)) => (index(primary, 0), companion.map_or(0, |v| index(v, 1))),
        None => (0, 0),
    };
    bytes[0x39c..0x3a0].copy_from_slice(&primary.to_le_bytes());
    bytes[0x3a0..0x3a4].copy_from_slice(&companion.to_le_bytes());
    Ok(bytes)
}

pub(super) fn table(inputs: &super::phase_inputs::PhaseInputs) -> Result<PhaseTable> {
    let mut views = Vec::with_capacity(4);
    let key = |v: &OwnedSampledView| (v.backing_key(), v.backing_generation(), v.view_generation(), v.view());
    let local = selected(inputs.worker_capture.as_deref()).context("worker phase images")?;
    let worker = pack_block(inputs.worker.as_deref(), Some(local), &mut views, key)?;
    let other = if inputs.fallback {
        None
    } else {
        Some(selected(inputs.shared_capture.as_deref()).context("shared phase images")?)
    };
    let shared = pack_block(inputs.shared.as_deref(), other, &mut views, key)?;
    Ok(PhaseTable { views, worker, shared })
}

fn slot_summary(slot: &Slot) -> String {
    match &slot.view {
        Ok(view) => {
            let r = view.range();
            // Only the once-per-phase diagnostics query the initial upload.
            // A receipt does not prove completion or a GPU producer dependency.
            let receipt = match acquire_sampled_read(slot.image, slot.record, view.backing_key()) {
                Ok(read) if read.backing_generation() == view.backing_generation()
                    && read.view_generation() == view.view_generation() =>
                    format!("generation={}", read.content().backing_generation()),
                _ => "unavailable".to_owned(),
            };
            let cpu_lock = sv_prim::startup_prim_texfamily::cpu_lock_receipt(
                slot.image, view.backing_key(), view.backing_generation(),
            );
            format!(
                "{:#x}->backing={:#x} gen={}/{} image_mips={} mip={}+{} layer={}+{} {:?} initial_upload={receipt} cpu_lock={cpu_lock:?}",
                slot.record, view.backing_key(), view.backing_generation(), view.view_generation(),
                view.image().mips, r.base_mip_level, r.level_count, r.base_array_layer, r.layer_count, view.format(),
            )
        }
        Err(err) => format!("{:#x} expected={:x?} error={err:#}", slot.record, slot.expected),
    }
}

pub(super) fn summary(capture: Option<&Capture>) -> String {
    let Some(capture) = capture else { return "none".into() };
    let detail = match capture.views.get() {
        Some(Ok(views)) => {
            let mut s = slot_summary(&views.primary);
            if let Some(other) = &views.companion {
                s.push_str(" companion=");
                s.push_str(&slot_summary(other));
            }
            s
        }
        Some(Err(err)) => format!("error={err:#}"),
        None => "pending".into(),
    };
    format!("[route={} primary={:#x} record={detail}]", capture.route, capture.primary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn cs619_default_unorm_is_primary_only_and_route_specific() {
        for route in 0..=2 {
            for companion in [false, true] {
                assert!(cs619_format(route, companion, vk::Format::R32_SFLOAT).is_ok());
                assert_eq!(
                    cs619_format(route, companion, vk::Format::R8G8B8A8_UNORM).is_ok(),
                    route == 2 && !companion
                );
                assert!(cs619_format(route, companion, vk::Format::R8G8B8A8_UINT).is_err());
                assert!(cs619_format(route, companion, vk::Format::R32_UINT).is_err());
            }
        }
    }

    #[test]
    fn native_phase_indices_use_worker_first_and_preserve_sources() -> Result<()> {
        let bytes = [0xab; 0x3cc];
        let mut views = Vec::new();
        let key = |v: &u32| *v;
        let worker = pack_block(Some(&bytes), Some((&12, Some(&23))), &mut views, key)?;
        let shared = pack_block(Some(&bytes), Some((&34, Some(&23))), &mut views, key)?;
        assert_eq!(views, [12, 23, 34]);
        assert_eq!(&worker[0x39c..0x3a4], &[0, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(&shared[0x39c..0x3a4], &[2, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(bytes, [0xab; 0x3cc]);
        assert_eq!(&worker[..0x39c], &bytes[..0x39c]);
        assert_eq!(&shared[0x3a4..], &bytes[0x3a4..]);
        Ok(())
    }

    #[test]
    fn companion_zero_is_reserved_and_fallback_has_no_selection() -> Result<()> {
        let bytes = [0xff; 0x3cc];
        let mut views = Vec::new();
        let key = |v: &u32| *v;
        let worker = pack_block(Some(&bytes), Some((&7, None)), &mut views, key)?;
        let shared = pack_block(Some(&bytes), Some((&7, Some(&7))), &mut views, key)?;
        let fallback = pack_block(Some(&bytes), None, &mut views, key)?;
        assert_eq!(views, [7, 7]);
        assert_eq!(&worker[0x39c..0x3a4], &[0; 8]);
        assert_eq!(&shared[0x39c..0x3a4], &[0, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(&fallback[0x39c..0x3a4], &[0; 8]);
        assert!(pack_block(None, None, &mut views, key).is_err());
        assert!(pack_block(Some(&bytes[..0x3cb]), None, &mut views, key).is_err());
        Ok(())
    }

    #[test]
    fn missing_pending_and_failed_real_captures_are_not_indices() {
        assert!(selected(None).is_err());
        let capture = Capture { route: 1, primary: 0x10000, views: OnceLock::new() };
        assert!(selected(Some(&capture)).is_err());
        assert!(capture.views.set(Err(anyhow::anyhow!("failed lookup"))).is_ok());
        assert!(selected(Some(&capture)).is_err());
    }

    #[test]
    fn only_route_zero_uses_the_companion_pair() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x10028, 0x1_0000_0000)?;
        mem.put_u64(mem.g(COMPANION_RECORD), 0x20000)?;
        mem.put_u64(mem.g(COMPANION_WRAPPER), 0x40000)?;
        mem.put_u64(0x40008, 0x30000)?;
        assert_eq!(records(&mem, 0x10000, 0)?, (0x1_0000_0000, Some((0x20000, 0x30000))));
        mem.put_u64(mem.g(COMPANION_WRAPPER), u64::MAX)?;
        assert!(records(&mem, 0x10000, 0).is_err());
        for route in [1, 2] {
            assert_eq!(records(&mem, 0x10000, route)?, (0x1_0000_0000, None));
        }
        assert!(records(&mem, 0x10000, 3).is_err());
        assert!(records(&mem, usize::MAX, 1).is_err());
        Ok(())
    }

    #[test]
    fn block_selection_retains_worker_and_shared_but_excludes_reused_fallback() -> Result<()> {
        let image = 0x2345_6789;
        let mut mem = FakeMemory::default();
        mem.put_u64(0x10150, 0x20000)?;
        mem.put_u64(mem.g(0x0BF0_4578), 0x30000)?;
        let worker = reserve(image, 0x20000, 0x40000, 1);
        let shared = reserve(image, 0x30000, 0x50000, 2);
        let fallback = super::super::phase_inputs::build(&mem, image, 0x10000)?;
        assert!(fallback.fallback && fallback.shared_capture.is_none());
        assert!(Arc::ptr_eq(&worker, fallback.worker_capture.as_ref().unwrap()));

        mem.put_u64(mem.g(0x0D65_C1D0), 0x60000)?;
        mem.put_u64(0x60760, 0x70000)?;
        mem.put_u64(0x70150, 0x30000)?;
        let phase = super::super::phase_inputs::build(&mem, image, 0x10000)?;
        skylinevice_begin_cull_phase_images(image);
        assert!(Arc::ptr_eq(&shared, phase.shared_capture.as_ref().unwrap()));
        assert!(Arc::ptr_eq(&worker, phase.worker_capture.as_ref().unwrap()));
        Ok(())
    }

    #[test]
    fn reuse_failure_and_reset_cannot_restore_an_old_capture() {
        let image = 0x1234_5678;
        let other = image + 1;
        let old = reserve(image, 1, 2, 0);
        let separate = reserve(other, 1, 3, 1);
        let [worker, shared] = lookup(image, 1, 1);
        assert!(Arc::ptr_eq(&old, worker.as_ref().unwrap()));
        assert!(Arc::ptr_eq(&old, shared.as_ref().unwrap()));
        let new = reserve(image, 1, 4, 2);
        assert!(new.views.set(Err(anyhow::anyhow!("replacement failed"))).is_ok());
        assert!(old.views.set(Err(anyhow::anyhow!("late lookup"))).is_ok());
        assert!(summary(lookup(image, 1, 0)[0].as_deref()).contains("replacement failed"));
        let pending = reserve(image, 2, 5, 1);
        skylinevice_begin_cull_phase_images(image);
        assert!(pending.views.set(Err(anyhow::anyhow!("after reset"))).is_ok());
        assert!(lookup(image, 1, 2).iter().all(Option::is_none));
        assert!(Arc::ptr_eq(&separate, lookup(other, 1, 0)[0].as_ref().unwrap()));
        assert!(summary(worker.as_deref()).contains("late lookup"));
        skylinevice_begin_cull_phase_images(other);
    }
}
