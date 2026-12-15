//! Native owner of texel-buffer views for bound reads: the one place that turns a native buffer
//! binding (`NativeBinding::Buffer` with a typed `format`) into a `VkBufferView` for a
//! `UNIFORM_TEXEL_BUFFER` / `STORAGE_TEXEL_BUFFER` descriptor.
//!
//! Evidence and contract (static; no boot):
//! * The engine's typed/sampled buffer views (`014CA270` typed lane, `0135DB40` typed, `014CCAA0`)
//!   carry a title format selector, a first element and a count. Every native owner of such a view
//!   (`prim_misc`, `rawview`, `rawview_pool`, `grid_sampled`, the row-252 placement `PlacedView::Texel`)
//!   publishes a `NativeBinding::Buffer { offset, range, shader_offset, format: Some(f) }`: a storage
//!   range plus the Vulkan format of the shared `vk_formats` table. Nothing created a texel descriptor
//!   from it, so a typed read stopped at the bind builder (`reader_draws::build_draw`, "cannot back
//!   descriptor"). `reader_draws` now asks this owner (`register_texel_provider(provide)`).
//! * A binding's `offset` is aligned DOWN for storage-buffer rules and `shader_offset` is the bias
//!   the shader would add. A texel view has no shader offset: the view starts at
//!   `offset + shader_offset` and spans `range - shader_offset`, shrunk to whole elements. It must
//!   respect `minTexelBufferOffsetAlignment` (conservatively, also when `texelBufferAlignment` would
//!   relax it), element alignment, `maxTexelBufferElements` and the format's buffer features. Any
//!   violation is an error (focused stop at the bind), never a silently wrong view.
//! * A buffer may only back a texel view when it was created with the texel usage bits. Buffer
//!   owners register that with [`mark_texel_capable`] (a weak lease, so the buffer handle cannot be
//!   reused while the mark is live). [`provide_owned`] instead checks the actual allocation,
//!   without keeping a weak owner reference that would prevent exclusive refresh.
//! * Row-252 placement already owns a `VkBufferView` per `PlacedView::Texel`: [`binding_from_placed`]
//!   publishes it as a binding whose view is reused (not owned) by [`provide`], and marks the placed
//!   buffer capable (placement creates `UNIFORM_TEXEL_BUFFER | STORAGE_TEXEL_BUFFER` buffers).
//!
//! Lifetime: a view created here is owned by an `Arc<TexelView>` that also holds the buffer owner's
//! lease and the device; the draw retains the `Arc` until its fence, so the view dies first, then
//! the lease. A cache of `Weak<TexelView>` dedupes views per (buffer, format, offset, range, role).
//!
//! Lock audit: `VIEWS` and `CAPABLE` are leaf mutexes, never held across a Vulkan call, the renderer
//! pool lock (`with_startup_device`) or a title callback. Creation order: read `VIEWS` (release),
//! take the pool lock to create the view, take `VIEWS` to publish (release). Dropped entries are
//! released after unlocking.

use crate::sched::row252_placement::{PlacedTransientView, PlacedView, find_placed_view};
use crate::startup_reader_chokes::{Lease, NativeBinding};
use crate::startup_reader_draws::TexelBinding;
use crate::vk_device::with_startup_device;
use crate::vk_formats::engine_format_to_vk;
use anyhow::{Context, Result, bail, ensure};
use ash::{Device, vk};
use sv_vkcore::vk_buffers::OwnedBuffer;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, LazyLock, Mutex, Weak},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum TexelRole {
    Sampled,
    Storage,
}

impl TexelRole {
    pub(crate) fn of(ty: vk::DescriptorType) -> Option<Self> {
        match ty {
            vk::DescriptorType::UNIFORM_TEXEL_BUFFER => Some(Self::Sampled),
            vk::DescriptorType::STORAGE_TEXEL_BUFFER => Some(Self::Storage),
            _ => None,
        }
    }

    /// The buffer usage of the descriptor this role serves (the view's maintenance5 usage).
    fn usage(self) -> vk::BufferUsageFlags {
        match self {
            Self::Sampled => vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
            Self::Storage => vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER,
        }
    }

    fn feature(self) -> vk::FormatFeatureFlags {
        match self {
            Self::Sampled => vk::FormatFeatureFlags::UNIFORM_TEXEL_BUFFER,
            Self::Storage => vk::FormatFeatureFlags::STORAGE_TEXEL_BUFFER,
        }
    }
}

/// A texel view plus the resources that keep it valid. `owned` views are destroyed on drop (before
/// `_lease` releases the buffer); placement-owned views are only referenced.
pub(crate) struct TexelView {
    device: Device,
    view: vk::BufferView,
    owned: bool,
    _lease: Lease,
}

impl Drop for TexelView {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: the view was created on this device and every recording that used it has
            // retired (the draw retains the Arc until its fence); the buffer lease drops after.
            unsafe { self.device.destroy_buffer_view(self.view, None) };
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct Key {
    buffer: u64,
    format: i32,
    offset: u64,
    range: u64,
    role: TexelRole,
}

static VIEWS: Mutex<BTreeMap<Key, Weak<TexelView>>> = Mutex::new(BTreeMap::new());
static CAPABLE: Mutex<BTreeMap<u64, Weak<dyn Send + Sync>>> = Mutex::new(BTreeMap::new());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The buffer was created with `UNIFORM_TEXEL_BUFFER | STORAGE_TEXEL_BUFFER` usage and stays alive
/// while `owner` has a strong reference. Idempotent; stale entries are pruned.
pub(crate) fn mark_texel_capable(buffer: vk::Buffer, owner: Weak<dyn Send + Sync>) {
    use ash::vk::Handle;
    let stale = {
        let mut map = lock(&CAPABLE);
        let mut stale = Vec::new();
        map.retain(|handle, weak| {
            let live = weak.strong_count() != 0;
            if !live {
                stale.push(*handle);
            }
            live
        });
        map.insert(buffer.as_raw(), owner);
        stale
    };
    drop(stale);
}

fn is_capable(buffer: vk::Buffer) -> bool {
    use ash::vk::Handle;
    lock(&CAPABLE)
        .get(&buffer.as_raw())
        .is_some_and(|weak| weak.strong_count() != 0)
}

/// Bytes of one texel for a Vulkan format, through the one shared engine table (reverse scan of
/// every engine code; computed once).
pub(crate) fn texel_bytes(format: vk::Format) -> Option<u32> {
    static BY_FORMAT: LazyLock<HashMap<i32, u32>> = LazyLock::new(|| {
        let mut map = HashMap::new();
        for code in 0..=u8::MAX {
            if let Some(entry) = engine_format_to_vk(code, 0) {
                if entry.block_extent.width == 1
                    && entry.block_extent.height == 1
                    && entry.aspect == vk::ImageAspectFlags::COLOR
                    && entry.bytes_per_block != 0
                {
                    map.entry(entry.format.as_raw()).or_insert(entry.bytes_per_block);
                }
            }
        }
        map
    });
    BY_FORMAT.get(&format.as_raw()).copied()
}

/// The view window of a binding: `[start, start + bytes)` in whole texels. `None` when it cannot be
/// expressed (see module docs); the caller reports the reason.
pub(crate) fn plan_window(
    offset: u64,
    shader_offset: u32,
    range: u64,
    texel: u32,
    min_offset_alignment: u64,
    max_elements: u64,
) -> Option<(u64, u64)> {
    let texel = u64::from(texel);
    if texel == 0 {
        return None;
    }
    let start = offset.checked_add(u64::from(shader_offset))?;
    let range = range.checked_sub(u64::from(shader_offset))?;
    let elements = range / texel;
    if elements == 0 || elements > max_elements {
        return None;
    }
    if start % texel != 0 || start % min_offset_alignment.max(1) != 0 {
        return None;
    }
    Some((start, elements * texel))
}

fn binding_parts(
    binding: &NativeBinding,
) -> Result<(vk::Buffer, vk::DeviceSize, vk::DeviceSize, u32, vk::Format, Lease)> {
    let NativeBinding::Buffer { buffer, offset, range, shader_offset, format, lease, owner, .. } = binding else {
        bail!("image bound where a texel buffer is read");
    };
    let format = format.with_context(|| format!("{owner} buffer {buffer:?} has no texel format"))?;
    Ok((*buffer, *offset, *range, *shader_offset, format, lease.clone()))
}

/// `reader_draws::TexelProvider`: a texel view for a native typed buffer binding.
pub(crate) fn provide(binding: &NativeBinding, ty: vk::DescriptorType) -> Result<TexelBinding> {
    provide_view(binding, ty, None)
}

/// The binding's strong lease retains this allocation through view retirement.
/// Check the request against the live buffer even on a view-cache hit.
pub(crate) fn provide_owned(
    binding: &NativeBinding,
    ty: vk::DescriptorType,
    allocation: &OwnedBuffer,
) -> Result<TexelBinding> {
    provide_view(binding, ty, Some(allocation))
}

fn validate_owned(
    role: TexelRole,
    buffer: vk::Buffer,
    offset: u64,
    range: u64,
    handle: vk::Buffer,
    size: u64,
    usage: vk::BufferUsageFlags,
) -> Result<()> {
    ensure!(
        buffer != vk::Buffer::null() && buffer == handle,
        "texel binding {buffer:?} does not name owned buffer {handle:?}"
    );
    let required = match role {
        TexelRole::Sampled => vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
        TexelRole::Storage => vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER,
    };
    ensure!(usage.contains(required), "owned buffer {buffer:?} usage {usage:?} lacks {required:?}");
    ensure!(
        range != 0 && offset.checked_add(range).is_some_and(|end| end <= size),
        "texel binding {buffer:?} offset {offset:#x} range {range:#x} outside size {size:#x}"
    );
    Ok(())
}

fn provide_view(
    binding: &NativeBinding,
    ty: vk::DescriptorType,
    allocation: Option<&OwnedBuffer>,
) -> Result<TexelBinding> {
    use ash::vk::Handle;
    let role = TexelRole::of(ty).with_context(|| format!("{ty:?} is not a texel buffer descriptor"))?;
    let (buffer, offset, range, shader_offset, format, lease) = binding_parts(binding)?;
    if let Some(owner) = allocation {
        validate_owned(role, buffer, offset, range, owner.handle(), owner.size(), owner.usage())?;
    }
    let texel = texel_bytes(format).with_context(|| format!("{format:?} is outside the shared engine format table"))?;
    // Fast path: a live view of the same window (placement-owned views are registered here).
    let exact = Key {
        buffer: buffer.as_raw(),
        format: format.as_raw(),
        offset: offset.checked_add(u64::from(shader_offset)).context("texel offset overflow")?,
        range: range.checked_sub(u64::from(shader_offset)).context("texel bias exceeds range")?,
        role,
    };
    if let Some(view) = lock(&VIEWS).get(&exact).and_then(Weak::upgrade) {
        return Ok(TexelBinding { view: view.view, format, lease: view });
    }
    ensure!(
        allocation.is_some() || is_capable(buffer),
        "buffer {buffer:?} was not created with texel-buffer usage by a registered owner"
    );
    let created = with_startup_device(|instance, physical, device| {
        let features = unsafe { instance.get_physical_device_format_properties(physical, format) }.buffer_features;
        ensure!(features.contains(role.feature()), "{format:?} lacks {:?}", role.feature());
        let limits = unsafe { instance.get_physical_device_properties(physical) }.limits;
        let (start, bytes) = plan_window(
            offset,
            shader_offset,
            range,
            texel,
            limits.min_texel_buffer_offset_alignment,
            u64::from(limits.max_texel_buffer_elements),
        )
        .with_context(|| {
            format!(
                "texel window {offset:#x}+{shader_offset} range {range:#x} of {format:?} violates element size {texel}, \
                 minTexelBufferOffsetAlignment {} or maxTexelBufferElements {}",
                limits.min_texel_buffer_offset_alignment, limits.max_texel_buffer_elements
            )
        })?;
        // SAFETY: `buffer` is kept alive by `lease`, which the new view holds. The view's usage is restricted to
        // this descriptor's texel usage (maintenance5) or refused by name (VUID-VkBufferViewCreateInfo-format-08779).
        let view = unsafe {
            sv_vkcore::vk_device::create_texel_buffer_view(
                device,
                buffer,
                allocation.map(OwnedBuffer::usage),
                format,
                start,
                bytes,
                role.usage(),
            )
        }
        .context("create texel buffer view")?;
        Ok((start, bytes, Arc::new(TexelView { device: device.clone(), view, owned: true, _lease: lease })))
    })?;
    let (start, bytes, view) = created;
    let key = Key { offset: start, range: bytes, ..exact };
    let stale = {
        let mut map = lock(&VIEWS);
        let stale: Vec<Key> = map.iter().filter(|(_, w)| w.strong_count() == 0).map(|(k, _)| *k).collect();
        let dropped: Vec<_> = stale.iter().filter_map(|k| map.remove(k)).collect();
        map.insert(key, Arc::downgrade(&view));
        dropped
    };
    drop(stale);
    Ok(TexelBinding { view: view.view, format, lease: view })
}

/// Publish a placement-owned texel view (or storage-range fallback) as a native binding.
/// `PlacedView::Texel` keeps its `VkBufferView`: [`provide`] reuses it for a sampled descriptor;
/// every other consumer sees the byte range. Image views are not buffer bindings.
pub(crate) fn binding_from_placed(placed: &PlacedTransientView) -> Result<NativeBinding> {
    use ash::vk::Handle;
    let lease: Lease = Arc::new(placed.backing.clone());
    match placed.view {
        PlacedView::Texel { buffer, view, format, offset, range } => {
            // Cache for the role whose format features the placement owner checked.
            let role = if placed.role == crate::sched::row252_placement::ViewRole::Storage {
                TexelRole::Storage
            } else {
                TexelRole::Sampled
            };
            let device = with_startup_device(|_, _, device| Ok(device.clone()))?;
            let shared = Arc::new(TexelView { device, view, owned: false, _lease: lease });
            let key = Key {
                buffer: buffer.as_raw(),
                format: format.as_raw(),
                offset,
                range,
                role,
            };
            lock(&VIEWS).insert(key, Arc::downgrade(&shared));
            let weak: Weak<dyn Send + Sync> = Arc::downgrade(&(shared.clone() as Arc<dyn Send + Sync>));
            mark_texel_capable(buffer, weak);
            Ok(NativeBinding::Buffer {
                owner: "row252-placed-texel",
                buffer,
                offset,
                range,
                element_stride: None,
                shader_offset: 0,
                format: Some(format),
                lease: shared,
            })
        }
        PlacedView::Buffer { buffer, offset, range } => Ok(NativeBinding::Buffer {
            owner: "row252-placed-buffer",
            buffer,
            offset,
            range,
            element_stride: None,
            shader_offset: 0,
            format: None,
            lease,
        }),
        PlacedView::Image { .. } | PlacedView::G4StorageMips { .. } => {
            bail!("image view {:#x} is not a buffer binding", placed.view_record)
        }
    }
}

/// Reader-choke resolver (`register_resolver`): a queued row-252 buffer view record that the native
/// drain materialized resolves to its placed binding (texel view or storage range). Image views and
/// unknown records are not ours.
pub(crate) fn placed_resolver(image: usize, record: usize) -> Option<NativeBinding> {
    let placed = find_placed_view(image as *const u8, record)?;
    if matches!(placed.view, PlacedView::Image { .. } | PlacedView::G4StorageMips { .. }) {
        return None;
    }
    binding_from_placed(&placed).ok()
}

/// Startup registration (device request): the texel provider of the bind builder and the placed
/// buffer view resolver. Idempotent.
pub(crate) fn register() -> Result<()> {
    crate::startup_reader_draws::register_texel_provider(provide)?;
    crate::startup_reader_chokes::register_resolver(placed_resolver)
}

/// Device teardown (renderer pool drop, frames drained): forget every cached view and mark.
pub(crate) fn retire_device() -> bool {
    let (views, marks) = (std::mem::take(&mut *lock(&VIEWS)), std::mem::take(&mut *lock(&CAPABLE)));
    !views.is_empty() || !marks.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_texel_views_require_matching_handle_usage_and_complete_binding_range() {
        use ash::vk::Handle;
        let handle = vk::Buffer::from_raw(1);
        let other = vk::Buffer::from_raw(2);
        let uniform = vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER;
        let storage = vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER;
        for (role, required, wrong) in [
            (TexelRole::Sampled, uniform, storage),
            (TexelRole::Storage, storage, uniform),
        ] {
            let check = |buffer, offset, range, usage| {
                validate_owned(role, buffer, offset, range, handle, 64, usage)
            };
            assert!(check(handle, 16, 48, required).is_ok());
            assert!(check(handle, 0, 64, uniform | storage).is_ok());
            assert!(check(other, 16, 48, required).is_err());
            assert!(check(handle, 16, 48, wrong).is_err());
            assert!(check(handle, 16, 49, required).is_err());
            assert!(check(handle, 64, 0, required).is_err());
            assert!(check(handle, u64::MAX, 1, required).is_err());
        }
    }

    #[test]
    fn window_starts_after_the_shader_bias_and_keeps_whole_texels() {
        // storage range aligned down, shader offset 8: the texel view starts at the real element
        // (an 8-byte start needs minTexelBufferOffsetAlignment <= 8; 16 is refused below).
        assert_eq!(plan_window(0, 8, 28, 4, 4, 1 << 27), Some((8, 20)));
        // 21 bytes of range leave 5 elements, trailing byte dropped.
        assert_eq!(plan_window(0, 0, 21, 4, 1, 1 << 27), Some((0, 20)));
    }

    #[test]
    fn window_refuses_misaligned_empty_or_oversized() {
        assert_eq!(plan_window(0, 2, 16, 4, 1, 1 << 27), None); // start not texel aligned
        assert_eq!(plan_window(8, 0, 16, 4, 16, 1 << 27), None); // minTexelBufferOffsetAlignment
        assert_eq!(plan_window(0, 0, 3, 4, 1, 1 << 27), None); // no whole element
        assert_eq!(plan_window(0, 16, 16, 4, 1, 1 << 27), None); // bias consumes the range
        assert_eq!(plan_window(0, 0, 1 << 20, 4, 1, 1 << 10), None); // maxTexelBufferElements
        assert_eq!(plan_window(0, 0, 16, 0, 1, 1 << 27), None);
        assert_eq!(plan_window(u64::MAX, 8, 16, 4, 1, 1 << 27), None);
    }

    #[test]
    fn texel_size_comes_from_the_shared_engine_table() {
        assert_eq!(texel_bytes(vk::Format::R32_UINT), Some(4));
        assert_eq!(texel_bytes(vk::Format::R32G32B32A32_UINT), Some(16));
        assert_eq!(texel_bytes(vk::Format::UNDEFINED), None);
    }

    #[test]
    fn capability_marks_die_with_their_owner() {
        use ash::vk::Handle;
        let owner: Arc<dyn Send + Sync> = Arc::new(());
        let buffer = vk::Buffer::from_raw(0xB0F_FE12);
        assert!(!is_capable(buffer));
        mark_texel_capable(buffer, Arc::downgrade(&owner));
        assert!(is_capable(buffer));
        drop(owner);
        assert!(!is_capable(buffer));
    }

    #[test]
    fn roles_map_descriptor_types() {
        assert_eq!(TexelRole::of(vk::DescriptorType::UNIFORM_TEXEL_BUFFER), Some(TexelRole::Sampled));
        assert_eq!(TexelRole::of(vk::DescriptorType::STORAGE_TEXEL_BUFFER), Some(TexelRole::Storage));
        assert_eq!(TexelRole::of(vk::DescriptorType::STORAGE_BUFFER), None);
    }
}
