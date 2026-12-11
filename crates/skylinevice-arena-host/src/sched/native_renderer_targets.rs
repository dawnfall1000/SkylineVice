//! bc-targets: shared native entry owner for 011EBD40 / 011EB9D0 / 0648E6C0 / 011DA9C0.
//! Select is CPU-only. Prepare/draw owns native resource resolution, leases and GPU access.
//! The removed renderer's BF18A50 stack and ctx fields are never read or written.
use anyhow::{Result, ensure};
use sv_frame::renderer_context::{TargetView, ThreadRenderState, with_thread_render_state};

fn with_state<T>(
    image: usize,
    work: impl FnOnce(&mut ThreadRenderState) -> Result<T>,
) -> Result<T> {
    ensure!(image != 0, "native target state missing title image");
    // Same title epoch that FrameCommands::begin uses (startup_output.rs).
    let epoch = unsafe {
        ((image + 0x10000 + sv_core::sym!("OutputAdvancePresentedFrameImageOperand5"))
            as *const u32)
            .read_unaligned()
    };
    with_thread_render_state(|state| {
        state.reset_epoch(epoch)?;
        work(state)
    })
}

/// The stock selectors read only this CPU view prefix, not its console descriptor.
/// # Safety
/// `title` is zero or a live title view whose +8 resource pointer has bytes through +65.
unsafe fn target_view(title: usize) -> Result<TargetView> {
    if title == 0 {
        return Ok(TargetView::default());
    }
    let view = title as *const u8;
    let resource = unsafe { view.add(8).cast::<usize>().read_unaligned() };
    ensure!(resource != 0, "selected title view has no resource");
    let resource = resource as *const u8;
    let mip = unsafe { (view.add(18).read() >> 1) & 15 };
    Ok(TargetView {
        title,
        size: unsafe {
            [
                resource.add(56).cast::<u16>().read_unaligned() as u32 >> mip,
                resource.add(58).cast::<u16>().read_unaligned() as u32 >> mip,
            ]
        },
        format: unsafe { view.add(19).read() },
        samples: unsafe { resource.add(65).read() },
    })
}

fn bridge(work: impl FnOnce() -> Result<()> + std::panic::UnwindSafe) -> u32 {
    crate::startup_guard_log::effect_bridge_result("native render-target selection/stack", || {
        work()?;
        Ok(0)
    })
    .unwrap_or(2)
}

/// # Safety
/// Byte-checked entry: ctx rdi is unused; views rdx contains count title pointers. Image is r8.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_select_render_phase_color_targets(
    _ctx: usize,
    count: u32,
    views: *const usize,
    flag: u8,
    image: usize,
) -> u32 {
    bridge(|| {
        let count = count as usize;
        ensure!(
            count == 0 || !views.is_null(),
            "nonempty color selection has no view array"
        );
        // Stock trims trailing null pointers of the caller span first; interior nulls stay.
        // Capacity applies to the trimmed span only, and only that span is dereferenced.
        let admitted = (0..count)
            .rev()
            .find(|&i| unsafe { views.add(i).read_unaligned() } != 0)
            .map_or(0, |i| i + 1);
        ensure!(admitted <= 8, "native MRT capacity exceeded");
        let mut selected = [TargetView::default(); 8];
        for (i, slot) in selected.iter_mut().take(admitted).enumerate() {
            *slot = unsafe { target_view(views.add(i).read_unaligned())? };
        }
        with_state(image, |state| {
            state.select_color(&selected[..admitted], flag != 0)
        })
    })
}

/// # Safety
/// Byte-checked entry: ctx rdi unused, view rsi, flag3 edx (low byte), flag4 cl, image r8.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_select_render_phase_depth_target(
    _ctx: usize,
    view: usize,
    flag3: u32,
    flag4: u8,
    image: usize,
) -> u32 {
    bridge(|| {
        let view = unsafe { target_view(view)? };
        with_state(image, |state| {
            state.select_depth(view, flag3 as u8 != 0, flag4);
            Ok(())
        })
    })
}

/// # Safety
/// Byte-checked 0648E6C0 entry, ctx rdi unused, image rsi. Return is unused by callers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_push_renderer_state_stack(
    _ctx: usize,
    image: usize,
) -> u32 {
    bridge(|| {
        with_state(image, |state| {
            state.push();
            Ok(())
        })
    })
}

/// # Safety
/// Byte-checked 011DA9C0 entry, ctx rdi unused, image rsi. Return is unused by callers.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_pop_renderer_state_stack(
    _ctx: usize,
    image: usize,
) -> u32 {
    bridge(|| with_state(image, ThreadRenderState::pop))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn target_view_reads_mip_metadata_without_console_descriptor() {
        let mut resource = [0u8; 66];
        resource[56..58].copy_from_slice(&128u16.to_ne_bytes());
        resource[58..60].copy_from_slice(&64u16.to_ne_bytes());
        resource[65] = 4;
        let mut view = [0u8; 20];
        view[8..16].copy_from_slice(&(resource.as_ptr() as usize).to_ne_bytes());
        view[18] = 3 << 1;
        view[19] = 0x14;
        let selected = unsafe { target_view(view.as_ptr() as usize).unwrap() };
        assert_eq!(selected.size, [16, 8]);
        assert_eq!((selected.format, selected.samples), (0x14, 4));
        assert_eq!(unsafe { target_view(0).unwrap() }, TargetView::default());
    }
}
