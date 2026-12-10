//! r405: the global bindless sampled-image set over the console T32 descriptor heap.
//!
//! The title indexes runtime T# tables with the stock heap index `(view+0x18 - [0E7911F8]) >> 5`
//! (`sv-shader` `BindingDetail::RuntimeSampledImageArray { entry_bytes: 32 }`, e.g.
//! `USER[0]{0x10}+0x0[]` of the tiled lighting PS). Native views own real slots of that heap
//! (`startup_descriptor_heap`), so one descriptor set mirrors the heap densely: element `i` of
//! binding 0 (`SAMPLED_IMAGE`, 2D view) and binding 1 (`SAMPLED_IMAGE`, CUBE view) is the native
//! view of heap slot `i`. Both arrays have the heap count; the set uses
//! `UPDATE_AFTER_BIND | PARTIALLY_BOUND | UPDATE_UNUSED_WHILE_PENDING` (Vulkan 1.2 descriptor
//! indexing) so slots are written while command buffers that bound the set are recorded or
//! pending, as long as the written element is not used by a pending command buffer.
//!
//! Element lifetime: a write keeps the view's lease (the native image) alive. A released element
//! keeps its old lease until every submission that was already pending at release time has
//! completed (`note_submitted` / `retire_completed`, timeline serials of submissions that bind
//! the set); only then is it rewritten (the registered default of its view type, or the next
//! native view that took the same slot meanwhile). Before any submission bound the set, a
//! release is applied at once.

use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

pub const BINDING_2D: u32 = 0;
pub const BINDING_CUBE: u32 = 1;
pub const BINDINGS: usize = 2;

pub type Lease = Arc<dyn Send + Sync>;

/// One descriptor update the Vulkan layer applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op<V> {
    /// `dstArrayElement = index` of `binding` gets `view`.
    Write { index: u32, binding: u32, view: V },
    /// The element no longer names a native view: rewrite it with the binding's default.
    Default { index: u32, binding: u32 },
}

struct Entry<V, L> {
    views: [Option<V>; BINDINGS],
    lease: L,
}

struct Element<V, L> {
    generation: u64,
    live: Option<Entry<V, L>>,
    /// Lease of a released entry still possibly read by a pending submission.
    retiring: Option<L>,
    busy_until: u64,
    /// A write that arrived while the element was retiring.
    deferred: Option<Entry<V, L>>,
}

impl<V, L> Default for Element<V, L> {
    fn default() -> Self {
        Self { generation: 0, live: None, retiring: None, busy_until: 0, deferred: None }
    }
}

/// GPU-free element state machine of the set.
pub struct Table<V: Copy, L> {
    elements: Vec<Element<V, L>>,
    retiring: VecDeque<(u64, u32, u64)>,
    last_submitted: u64,
    completed: u64,
}

impl<V: Copy, L> Table<V, L> {
    pub fn new(count: u32) -> Self {
        Self {
            elements: (0..count).map(|_| Element::default()).collect(),
            retiring: VecDeque::new(),
            last_submitted: 0,
            completed: 0,
        }
    }

    pub fn count(&self) -> u32 {
        self.elements.len() as u32
    }

    fn element(&mut self, index: u32) -> Result<&mut Element<V, L>> {
        let count = self.elements.len();
        self.elements.get_mut(index as usize).with_context(|| format!("bindless heap index {index} outside the heap ({count} slots)"))
    }

    fn apply(index: u32, e: &mut Element<V, L>, entry: Entry<V, L>, ops: &mut Vec<Op<V>>) {
        for (binding, view) in entry.views.iter().enumerate() {
            ops.push(match view {
                Some(view) => Op::Write { index, binding: binding as u32, view: *view },
                None => Op::Default { index, binding: binding as u32 },
            });
        }
        e.generation += 1;
        e.live = Some(entry);
    }

    /// Slot `index` got a native view (`views[binding]`, `None` = the binding has no view of
    /// that type). A live element is a double write (refused: the slot was never released).
    pub fn write(&mut self, index: u32, views: [Option<V>; BINDINGS], lease: L) -> Result<Vec<Op<V>>> {
        let completed = self.completed;
        let e = self.element(index)?;
        ensure!(e.live.is_none() && e.deferred.is_none(), "bindless heap slot {index} written twice without a release");
        let mut ops = Vec::new();
        let entry = Entry { views, lease };
        if e.retiring.is_some() && e.busy_until > completed {
            e.deferred = Some(entry);
        } else {
            e.retiring = None;
            Self::apply(index, e, entry, &mut ops);
        }
        Ok(ops)
    }

    /// Slot `index` went back to the pool. Releasing a slot that holds no native view is refused
    /// (double release).
    pub fn release(&mut self, index: u32) -> Result<Vec<Op<V>>> {
        let (completed, need) = (self.completed, self.last_submitted);
        let e = self.element(index)?;
        if e.deferred.take().is_some() {
            // Released before its deferred write ever reached the set.
            return Ok(Vec::new());
        }
        let Some(entry) = e.live.take() else { bail!("bindless heap slot {index} released twice") };
        e.generation += 1;
        if need <= completed {
            e.retiring = None;
            return Ok(vec![Op::Default { index, binding: BINDING_2D }, Op::Default { index, binding: BINDING_CUBE }]);
        }
        e.retiring = Some(entry.lease);
        e.busy_until = need;
        let generation = e.generation;
        self.retiring.push_back((need, index, generation));
        Ok(Vec::new())
    }

    /// A submission with timeline `serial` that binds the set was made.
    pub fn note_submitted(&mut self, serial: u64) {
        self.last_submitted = self.last_submitted.max(serial);
    }

    /// Every submission up to `completed` has finished: retire released elements.
    pub fn retire(&mut self, completed: u64) -> Vec<Op<V>> {
        self.completed = self.completed.max(completed);
        let mut ops = Vec::new();
        while let Some(&(need, index, generation)) = self.retiring.front() {
            if need > self.completed {
                break;
            }
            self.retiring.pop_front();
            let e = &mut self.elements[index as usize];
            if e.generation != generation || e.retiring.is_none() {
                continue;
            }
            e.retiring = None;
            match e.deferred.take() {
                Some(entry) => Self::apply(index, e, entry, &mut ops),
                None => ops.extend([Op::Default { index, binding: BINDING_2D }, Op::Default { index, binding: BINDING_CUBE }]),
            }
        }
        ops
    }

    pub fn live_views(&self, index: u32) -> Option<[Option<V>; BINDINGS]> {
        self.elements.get(index as usize)?.live.as_ref().map(|e| e.views)
    }

    pub fn retiring_len(&self) -> usize {
        self.retiring.len()
    }
}

/// Device support the set needs (enabled features and limits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Support {
    pub runtime_descriptor_array: bool,
    pub sampled_image_array_non_uniform_indexing: bool,
    pub partially_bound: bool,
    pub update_unused_while_pending: bool,
    pub sampled_image_update_after_bind: bool,
    pub max_descriptor_set_update_after_bind_sampled_images: u32,
    pub max_per_stage_descriptor_update_after_bind_sampled_images: u32,
    pub max_per_stage_update_after_bind_resources: u32,
    pub max_update_after_bind_descriptors_in_all_pools: u32,
}

/// Named device-init refusal when a feature or limit is missing (no fallback in r405).
pub fn check_support(s: &Support, count: u32) -> Result<()> {
    for (ok, name) in [
        (s.runtime_descriptor_array, "runtimeDescriptorArray"),
        (s.sampled_image_array_non_uniform_indexing, "shaderSampledImageArrayNonUniformIndexing"),
        (s.partially_bound, "descriptorBindingPartiallyBound"),
        (s.update_unused_while_pending, "descriptorBindingUpdateUnusedWhilePending"),
        (s.sampled_image_update_after_bind, "descriptorBindingSampledImageUpdateAfterBind"),
    ] {
        ensure!(ok, "bindless heap set refused: device feature {name} is not enabled");
    }
    ensure!(count != 0, "bindless heap set refused: console T32 heap count is 0 (heap not published)");
    let need = u64::from(count) * BINDINGS as u64;
    for (limit, name) in [
        (s.max_descriptor_set_update_after_bind_sampled_images, "maxDescriptorSetUpdateAfterBindSampledImages"),
        (s.max_per_stage_descriptor_update_after_bind_sampled_images, "maxPerStageDescriptorUpdateAfterBindSampledImages"),
        (s.max_per_stage_update_after_bind_resources, "maxPerStageUpdateAfterBindResources"),
        (s.max_update_after_bind_descriptors_in_all_pools, "maxUpdateAfterBindDescriptorsInAllPools"),
    ] {
        ensure!(u64::from(limit) >= need, "bindless heap set refused: {name} {limit} below {need} (2 x {count} heap slots)");
    }
    Ok(())
}

struct Heap {
    device: ash::Device,
    layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    table: Table<vk::ImageView, Lease>,
    defaults: [Option<(vk::ImageView, Lease)>; BINDINGS],
}

static HEAP: Mutex<Option<Heap>> = Mutex::new(None);

impl Heap {
    fn flush(&self, ops: &[Op<vk::ImageView>]) {
        let infos: Vec<(u32, u32, vk::DescriptorImageInfo)> = ops
            .iter()
            .filter_map(|op| {
                let (index, binding, view) = match *op {
                    Op::Write { index, binding, view } => (index, binding, view),
                    Op::Default { index, binding } => (index, binding, self.defaults[binding as usize].as_ref()?.0),
                };
                Some((index, binding, vk::DescriptorImageInfo::default()
                    .image_view(view)
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)))
            })
            .collect();
        if infos.is_empty() {
            return;
        }
        let writes: Vec<vk::WriteDescriptorSet> = infos
            .iter()
            .map(|(index, binding, info)| {
                vk::WriteDescriptorSet::default()
                    .dst_set(self.set)
                    .dst_binding(*binding)
                    .dst_array_element(*index)
                    .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                    .image_info(std::slice::from_ref(info))
            })
            .collect();
        // SAFETY: the set is externally synchronised by HEAP; UPDATE_AFTER_BIND bindings, and every
        // written element is unused by pending submissions (see `Table`).
        unsafe { self.device.update_descriptor_sets(&writes, &[]) };
    }
}

/// Create the set at device init for a heap of `count` slots. Named refusal if the device lacks
/// a feature or limit. Idempotent for the same device.
///
/// # Safety
/// `instance` / `physical` / `device` are the live renderer objects.
pub unsafe fn init(
    instance: &ash::Instance, physical: vk::PhysicalDevice, device: &ash::Device,
    enabled: sv_vkcore::vk_device::EnabledShaderFeatures, count: u32,
) -> Result<()> {
    let mut guard = HEAP.lock().map_err(|_| anyhow::anyhow!("bindless heap lock poisoned"))?;
    if let Some(h) = guard.as_ref() {
        ensure!(h.device.handle() == device.handle() && h.table.count() == count, "bindless heap set already exists for another device or heap");
        return Ok(());
    }
    let mut v12 = vk::PhysicalDeviceVulkan12Properties::default();
    let mut props = vk::PhysicalDeviceProperties2::default().push_next(&mut v12);
    unsafe { instance.get_physical_device_properties2(physical, &mut props) };
    let d = enabled.descriptor_indexing();
    check_support(&Support {
        runtime_descriptor_array: enabled.runtime_descriptor_array(),
        sampled_image_array_non_uniform_indexing: enabled.sampled_image_array_non_uniform_indexing(),
        partially_bound: d.partially_bound,
        update_unused_while_pending: d.update_unused_while_pending,
        sampled_image_update_after_bind: d.sampled_image_update_after_bind,
        max_descriptor_set_update_after_bind_sampled_images: v12.max_descriptor_set_update_after_bind_sampled_images,
        max_per_stage_descriptor_update_after_bind_sampled_images: v12.max_per_stage_descriptor_update_after_bind_sampled_images,
        max_per_stage_update_after_bind_resources: v12.max_per_stage_update_after_bind_resources,
        max_update_after_bind_descriptors_in_all_pools: v12.max_update_after_bind_descriptors_in_all_pools,
    }, count)?;
    let flags = [vk::DescriptorBindingFlags::UPDATE_AFTER_BIND
        | vk::DescriptorBindingFlags::PARTIALLY_BOUND
        | vk::DescriptorBindingFlags::UPDATE_UNUSED_WHILE_PENDING; BINDINGS];
    let bindings = [BINDING_2D, BINDING_CUBE].map(|b| {
        vk::DescriptorSetLayoutBinding::default()
            .binding(b)
            .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
            .descriptor_count(count)
            .stage_flags(vk::ShaderStageFlags::ALL)
    });
    let mut flag_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&flags);
    let layout = unsafe {
        device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default()
                .flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL)
                .bindings(&bindings)
                .push_next(&mut flag_info),
            None,
        )
    }
    .context("bindless heap set layout")?;
    let sizes = [vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: count * BINDINGS as u32 }];
    let pool = match unsafe {
        device.create_descriptor_pool(
            &vk::DescriptorPoolCreateInfo::default()
                .flags(vk::DescriptorPoolCreateFlags::UPDATE_AFTER_BIND)
                .max_sets(1)
                .pool_sizes(&sizes),
            None,
        )
    } {
        Ok(pool) => pool,
        Err(e) => {
            unsafe { device.destroy_descriptor_set_layout(layout, None) };
            return Err(e).context("bindless heap descriptor pool");
        }
    };
    let layouts = [layout];
    let set = match unsafe {
        device.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts))
    } {
        Ok(sets) => sets[0],
        Err(e) => {
            unsafe {
                device.destroy_descriptor_pool(pool, None);
                device.destroy_descriptor_set_layout(layout, None);
            }
            return Err(e).context("bindless heap descriptor set");
        }
    };
    *guard = Some(Heap { device: device.clone(), layout, pool, set, table: Table::new(count), defaults: [None, None] });
    eprintln!("SkylineVice bindless heap set: 2 x {count} sampled images (2D, CUBE), update-after-bind, partially bound");
    Ok(())
}

/// Create the set on the renderer pool's device (device stage, after the T32 heap cells exist).
pub fn init_on_renderer_device(count: u32) -> Result<()> {
    let pool = sv_vkcore::vk_device::lock_renderer_pool()?;
    let pool = pool.as_ref().context("missing renderer device")?;
    // SAFETY: the live renderer pool objects, held locked for the call.
    unsafe { init(&pool.owner.instance, pool.physical, &pool.device, pool.enabled_shader_features, count) }
}

/// `(layout, set)` of the bindless heap on `device`, for binders. `None` before device init.
pub fn bindless_set(device: vk::Device) -> Option<(vk::DescriptorSetLayout, vk::DescriptorSet)> {
    let g = HEAP.lock().ok()?;
    let h = g.as_ref()?;
    (h.device.handle() == device).then_some((h.layout, h.set))
}

pub fn is_active() -> bool {
    HEAP.lock().map(|g| g.is_some()).unwrap_or(false)
}

/// Element `index` names `views` (2D, CUBE); `lease` keeps them alive while the set references
/// them. No-op before device init.
pub fn write(index: u32, views: [Option<vk::ImageView>; BINDINGS], lease: Lease) -> Result<()> {
    let mut g = HEAP.lock().map_err(|_| anyhow::anyhow!("bindless heap lock poisoned"))?;
    let Some(h) = g.as_mut() else { return Ok(()) };
    let ops = h.table.write(index, views, lease)?;
    h.flush(&ops);
    Ok(())
}

/// Slot `index` went back to the pool. No-op before device init.
pub fn release(index: u32) -> Result<()> {
    let mut g = HEAP.lock().map_err(|_| anyhow::anyhow!("bindless heap lock poisoned"))?;
    let Some(h) = g.as_mut() else { return Ok(()) };
    let ops = h.table.release(index)?;
    h.flush(&ops);
    Ok(())
}

/// A submission (timeline `serial`) that binds the set was made.
pub fn note_submitted(serial: u64) {
    if let Ok(mut g) = HEAP.lock() {
        if let Some(h) = g.as_mut() {
            h.table.note_submitted(serial);
        }
    }
}

/// Submissions up to `completed` finished: released elements are rewritten.
pub fn retire_completed(completed: u64) {
    if let Ok(mut g) = HEAP.lock() {
        if let Some(h) = g.as_mut() {
            let ops = h.table.retire(completed);
            h.flush(&ops);
        }
    }
}

/// Views written into released elements (engine black defaults of each type, held by `lease`).
pub fn set_defaults(flat: Option<(vk::ImageView, Lease)>, cube: Option<(vk::ImageView, Lease)>) {
    if let Ok(mut g) = HEAP.lock() {
        if let Some(h) = g.as_mut() {
            h.defaults = [flat, cube];
        }
    }
}

/// Device teardown (before the device is destroyed): the set, its pool and layout.
pub fn retire_device() -> bool {
    let Some(h) = HEAP.lock().unwrap_or_else(|e| e.into_inner()).take() else { return false };
    // SAFETY: device teardown; the caller has waited for the device to be idle.
    unsafe {
        h.device.destroy_descriptor_pool(h.pool, None);
        h.device.destroy_descriptor_set_layout(h.layout, None);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    type T = Table<u32, Arc<u32>>;

    #[test]
    fn writes_are_immediate_before_any_submission() {
        let mut t = T::new(4);
        let lease = Arc::new(7);
        assert_eq!(t.write(2, [Some(10), None], lease.clone()).unwrap(),
            vec![Op::Write { index: 2, binding: 0, view: 10 }, Op::Default { index: 2, binding: 1 }]);
        assert_eq!(Arc::strong_count(&lease), 2, "the set keeps the lease");
        assert!(t.write(2, [Some(11), None], lease.clone()).is_err(), "double write refused");
        assert_eq!(t.release(2).unwrap(), vec![Op::Default { index: 2, binding: 0 }, Op::Default { index: 2, binding: 1 }]);
        assert_eq!(Arc::strong_count(&lease), 1, "nothing pending: lease dropped at release");
        assert!(format!("{}", t.release(2).unwrap_err()).contains("released twice"));
        assert!(t.write(4, [None, Some(1)], lease).is_err(), "outside the heap");
    }

    #[test]
    fn release_waits_for_pending_submissions_and_defers_reuse() {
        let mut t = T::new(4);
        let (a, b) = (Arc::new(1), Arc::new(2));
        t.write(1, [None, Some(20)], a.clone()).unwrap();
        t.note_submitted(5);
        assert!(t.release(1).unwrap().is_empty(), "submission 5 may still read element 1");
        assert_eq!(Arc::strong_count(&a), 2, "old view kept alive");
        assert!(t.write(1, [Some(30), None], b.clone()).unwrap().is_empty(), "reuse deferred");
        assert!(t.retire(4).is_empty());
        assert_eq!(t.retire(5), vec![Op::Write { index: 1, binding: 0, view: 30 }, Op::Default { index: 1, binding: 1 }]);
        assert_eq!(Arc::strong_count(&a), 1);
        assert_eq!(t.live_views(1), Some([Some(30), None]));
        assert_eq!(t.retiring_len(), 0);
        t.note_submitted(6);
        assert!(t.release(1).unwrap().is_empty());
        assert_eq!(t.retire(6), vec![Op::Default { index: 1, binding: 0 }, Op::Default { index: 1, binding: 1 }]);
        assert_eq!(Arc::strong_count(&b), 1);
    }

    #[test]
    fn deferred_write_released_before_retire_never_lands() {
        let mut t = T::new(2);
        t.write(0, [Some(1), None], Arc::new(0)).unwrap();
        t.note_submitted(3);
        t.release(0).unwrap();
        t.write(0, [Some(2), None], Arc::new(0)).unwrap();
        assert!(t.release(0).unwrap().is_empty());
        assert_eq!(t.retire(3), vec![Op::Default { index: 0, binding: 0 }, Op::Default { index: 0, binding: 1 }]);
        assert_eq!(t.live_views(0), None);
    }

    #[test]
    fn support_refusals_are_named() {
        let full = Support {
            runtime_descriptor_array: true, sampled_image_array_non_uniform_indexing: true, partially_bound: true,
            update_unused_while_pending: true, sampled_image_update_after_bind: true,
            max_descriptor_set_update_after_bind_sampled_images: 1 << 20,
            max_per_stage_descriptor_update_after_bind_sampled_images: 1 << 20,
            max_per_stage_update_after_bind_resources: 1 << 20, max_update_after_bind_descriptors_in_all_pools: 1 << 20,
        };
        check_support(&full, 131072).unwrap();
        let e = |s: Support, n| format!("{}", check_support(&s, n).unwrap_err());
        assert!(e(Support { partially_bound: false, ..full }, 8).contains("descriptorBindingPartiallyBound"));
        assert!(e(Support { update_unused_while_pending: false, ..full }, 8).contains("UpdateUnusedWhilePending"));
        assert!(e(Support { sampled_image_update_after_bind: false, ..full }, 8).contains("SampledImageUpdateAfterBind"));
        assert!(e(Support { max_per_stage_descriptor_update_after_bind_sampled_images: 262143, ..full }, 131072)
            .contains("maxPerStageDescriptorUpdateAfterBindSampledImages"));
        assert!(e(full, 0).contains("count is 0"));
    }
}
