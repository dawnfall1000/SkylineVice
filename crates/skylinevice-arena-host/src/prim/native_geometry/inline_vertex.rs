//! E4 Path B's raw vertex binding: graphics inline range 0, qword 0.
//! The GPU resource comes from the current item's native VB root, not the
//! console address mirror in ctx+D9C0.

use std::{cell::RefCell, sync::Arc};

use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};

use crate::startup_prim_rawview::{RootBacking, resolve_root};
use crate::startup_reader_chokes::Lease;
use crate::startup_reader_draws::{BufferSlice, DescriptorResource, DescriptorWrite, NativePipeline};
use crate::startup_sv_pixel_binding::binder::{BindPlan, PassUserData};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Draw {
    pub image: usize,
    pub ctx: usize,
    pub pass: usize,
}

thread_local! {
    static ACTIVE: RefCell<Option<(Draw, BufferSlice)>> = const { RefCell::new(None) };
}

/// A nested non-raw item masks the previous raw binding, even on the same pass.
pub(crate) fn with_scope<T>(draw: Draw, slice: Option<BufferSlice>, emit: impl FnOnce() -> T) -> T {
    struct Restore(Option<(Draw, BufferSlice)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            drop(ACTIVE.replace(self.0.take()));
        }
    }
    let _restore = Restore(ACTIVE.replace(slice.map(|slice| (draw, slice))));
    emit()
}

fn root_slice(backing: RootBacking, bytes: u64) -> Result<BufferSlice> {
    ensure!(backing.buffer != vk::Buffer::null(), "inline vertex root has no native buffer");
    ensure!(bytes != 0 && bytes <= backing.size && backing.base.checked_add(bytes).is_some(),
        "inline vertex range {}+{bytes} exceeds root bounds (size {}, generation {})",
        backing.base, backing.size, backing.generation);
    Ok(BufferSlice { buffer: backing.buffer, offset: backing.base, range: bytes, lease: backing.lease })
}

pub(crate) fn acquire(image: usize, root: usize, bytes: u64) -> Result<BufferSlice> {
    let backing = resolve_root(image, root)?.with_context(|| format!("inline vertex root {root:#x} has no native owner"))?;
    root_slice(backing, bytes).with_context(|| format!("inline vertex root {root:#x}"))
}

fn scoped_slice(draw: Draw, user: &PassUserData, dword: u16) -> Result<BufferSlice> {
    match user.inline_element(dword) {
        Some((0, 0)) => {}
        Some((range, element)) => bail!("inline buffer user dword {dword}: range {range} element {element} is unsupported"),
        None => bail!("inline buffer user dword {dword} is outside or ambiguous in the linked ranges"),
    }
    ACTIVE.with_borrow(|active| {
        active.as_ref().filter(|(bound, _)| *bound == draw).map(|(_, slice)| slice.clone())
            .with_context(|| format!("inline buffer user dword {dword}: no matching native item vertex scope"))
    })
}

pub(crate) fn check_descriptor(slice: &BufferSlice, ty: vk::DescriptorType, limits: &vk::PhysicalDeviceLimits) -> Result<()> {
    // The E4 raw VB root contract serves storage reads. RootBacking carries no
    // creation usage, and native vertex roots do not promise UNIFORM_BUFFER.
    // Never substitute an SSBO for a reflected UBO or issue an invalid UBO write.
    let (align, max_range) = match ty {
        vk::DescriptorType::STORAGE_BUFFER => (limits.min_storage_buffer_offset_alignment, limits.max_storage_buffer_range),
        vk::DescriptorType::UNIFORM_BUFFER => bail!("inline vertex root has no verified UNIFORM_BUFFER usage"),
        _ => bail!("inline vertex buffer cannot serve {ty:?}"),
    };
    ensure!(slice.offset % align.max(1) == 0 && slice.range <= u64::from(max_range),
        "inline vertex {ty:?} range {}+{} violates device limits (alignment {align}, max range {max_range})",
        slice.offset, slice.range);
    Ok(())
}

pub(crate) fn prepare(device: &Device, draw: Draw, user: &PassUserData, plan: &mut BindPlan) -> Result<Vec<DescriptorWrite>> {
    if !plan.has_inline_buffers() {
        return Ok(Vec::new());
    }
    let limits = crate::vk_device::with_startup_device(|instance, physical, owner| {
        ensure!(owner.handle() == device.handle(), "inline vertex buffer has a different Vulkan owner");
        // SAFETY: this physical device is from the matching startup device owner.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    })?;
    plan.bind_inline_buffers(|binding, dword| {
        let slice = scoped_slice(draw, user, dword)?;
        check_descriptor(&slice, binding.ty, &limits)
            .with_context(|| format!("inline buffer user dword {dword}, binding {}", binding.binding))?;
        Ok(slice)
    })
}

/// All writes in this batch view the same leased root. Keep it with the
/// pipeline lease that build_draw/prepare_draw_sets retain for the recording.
pub(crate) fn attach(native: &mut NativePipeline, writes: Vec<DescriptorWrite>) {
    if let Some(DescriptorWrite { resource: DescriptorResource::Buffer(slice), .. }) = writes.first() {
        let lease: Lease = Arc::new((native.lease.clone(), slice.lease.clone()));
        native.lease = lease;
    }
    native.extra_descriptors.extend(writes);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle;

    const DRAW: Draw = Draw { image: 1, ctx: 2, pass: 3 };

    fn root(base: u64, size: u64) -> RootBacking {
        RootBacking { buffer: vk::Buffer::from_raw(42), base, size, generation: 7, lease: Arc::new(()) }
    }

    fn user() -> PassUserData {
        PassUserData { inline: [Some((6, 2)), Some((12, 1))], ..Default::default() }
    }

    #[test]
    fn root_window_is_the_exact_requested_prefix() -> Result<()> {
        let slice = root_slice(root(256, 4096), 3072)?;
        assert_eq!((slice.buffer.as_raw(), slice.offset, slice.range), (42, 256, 3072));
        assert!(root_slice(root(256, 4096), 4097).is_err());
        assert!(root_slice(root(256, 4096), 0).is_err());
        assert!(root_slice(root(u64::MAX - 15, 4096), 16).is_err());
        assert!(root_slice(RootBacking { buffer: vk::Buffer::null(), ..root(0, 4096) }, 16).is_err());
        Ok(())
    }

    #[test]
    fn storage_descriptor_checks_device_limits_and_refuses_unproved_uniform_usage() -> Result<()> {
        let limits = vk::PhysicalDeviceLimits { min_storage_buffer_offset_alignment: 256,
            max_storage_buffer_range: 1024, ..Default::default() };
        let slice = root_slice(root(256, 4096), 1024)?;
        check_descriptor(&slice, vk::DescriptorType::STORAGE_BUFFER, &limits)?;
        let misaligned = BufferSlice { offset: 257, ..slice.clone() };
        assert!(check_descriptor(&misaligned, vk::DescriptorType::STORAGE_BUFFER, &limits).is_err());
        let too_large = BufferSlice { range: 1025, ..slice.clone() };
        assert!(check_descriptor(&too_large, vk::DescriptorType::STORAGE_BUFFER, &limits).is_err());
        assert!(check_descriptor(&slice, vk::DescriptorType::UNIFORM_BUFFER, &limits).is_err());
        Ok(())
    }

    #[test]
    fn only_first_element_of_the_linked_first_range_is_owned() -> Result<()> {
        with_scope(DRAW, Some(root_slice(root(256, 4096), 256)?), || {
            assert_eq!(scoped_slice(DRAW, &user(), 6)?.offset, 256);
            let shifted = PassUserData { inline: [Some((2, 1)), None], ..Default::default() };
            assert_eq!(scoped_slice(DRAW, &shifted, 2)?.offset, 256);
            for k in [7, 8, 12, 14] {
                assert!(scoped_slice(DRAW, &user(), k).is_err(), "user dword {k}");
            }
            assert!(scoped_slice(Draw { pass: 4, ..DRAW }, &user(), 6).is_err());
            Ok(())
        })
    }

    #[test]
    fn scope_masks_nested_nonraw_items_and_restores_on_panic() -> Result<()> {
        assert!(scoped_slice(DRAW, &user(), 6).is_err());
        with_scope(DRAW, Some(root_slice(root(256, 4096), 256)?), || {
            with_scope(DRAW, None, || assert!(scoped_slice(DRAW, &user(), 6).is_err()));
            let nested = root_slice(root(512, 4096), 512)?;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                with_scope(DRAW, Some(nested), || {
                    assert_eq!(scoped_slice(DRAW, &user(), 6).unwrap().offset, 512);
                    panic!("nested item emitter unwound");
                });
            }));
            assert!(result.is_err());
            assert_eq!(scoped_slice(DRAW, &user(), 6)?.offset, 256);
            Ok::<_, anyhow::Error>(())
        })?;
        assert!(scoped_slice(DRAW, &user(), 6).is_err());
        Ok(())
    }
}
