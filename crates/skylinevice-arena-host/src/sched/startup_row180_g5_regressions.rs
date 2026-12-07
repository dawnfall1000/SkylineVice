// Failure-injecting dispatch for the separate lifetime and OOM regressions;
// the parent's driver-only allocation-count fixture remains untouched.
use ash::vk::Handle as _;
use std::{cell::RefCell, ffi::c_void};

#[derive(Default)]
struct Driver {
    next: u64,
    allocations: usize,
    buffers: BTreeMap<u64, u64>,
    memories: BTreeMap<u64, Vec<u8>>,
    max_allocation: Option<u64>,
    failure: Option<vk::Result>,
}

thread_local! {
    static DRIVER: RefCell<Driver> = RefCell::new(Driver::default());
}

unsafe extern "system" fn properties(
    _: vk::PhysicalDevice,
    out: *mut vk::PhysicalDeviceProperties,
) {
    let mut props = vk::PhysicalDeviceProperties {
        api_version: vk::API_VERSION_1_1,
        ..Default::default()
    };
    props.limits.max_storage_buffer_range = 1 << 27;
    props.limits.min_storage_buffer_offset_alignment = 256;
    props.limits.min_texel_buffer_offset_alignment = 512;
    unsafe { out.write(props) };
}

unsafe extern "system" fn properties2(
    physical: vk::PhysicalDevice,
    out: *mut vk::PhysicalDeviceProperties2<'_>,
) {
    unsafe {
        properties(physical, &mut (*out).properties);
        // The API 1.1 query chains just the maintenance3 limits.
        (*(*out)
            .p_next
            .cast::<vk::PhysicalDeviceMaintenance3Properties<'_>>())
        .max_memory_allocation_size = DRIVER.with_borrow(|d| d.max_allocation.unwrap_or(1 << 30));
    }
}

unsafe extern "system" fn memory_properties(
    _: vk::PhysicalDevice,
    out: *mut vk::PhysicalDeviceMemoryProperties,
) {
    let mut props = vk::PhysicalDeviceMemoryProperties {
        memory_type_count: 1,
        memory_heap_count: 1,
        ..Default::default()
    };
    props.memory_types[0].property_flags = vk::MemoryPropertyFlags::HOST_VISIBLE
        | vk::MemoryPropertyFlags::HOST_COHERENT
        | vk::MemoryPropertyFlags::DEVICE_LOCAL;
    props.memory_heaps[0].size = 1 << 30;
    unsafe { out.write(props) };
}

unsafe extern "system" fn create_buffer(
    _: vk::Device,
    info: *const vk::BufferCreateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    out: *mut vk::Buffer,
) -> vk::Result {
    DRIVER.with_borrow_mut(|d| {
        d.next += 1;
        d.buffers.insert(d.next, unsafe { (*info).size });
        unsafe { out.write(vk::Buffer::from_raw(d.next)) };
    });
    vk::Result::SUCCESS
}

unsafe extern "system" fn requirements(
    _: vk::Device,
    buffer: vk::Buffer,
    out: *mut vk::MemoryRequirements,
) {
    let size = DRIVER.with_borrow(|d| d.buffers[&buffer.as_raw()]);
    unsafe {
        out.write(vk::MemoryRequirements {
            size: size.next_multiple_of(256),
            alignment: 256,
            memory_type_bits: 1,
        })
    };
}

unsafe extern "system" fn allocate_memory(
    _: vk::Device,
    info: *const vk::MemoryAllocateInfo<'_>,
    _: *const vk::AllocationCallbacks<'_>,
    out: *mut vk::DeviceMemory,
) -> vk::Result {
    DRIVER.with_borrow_mut(|d| {
        if d.failure == Some(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY) {
            return vk::Result::ERROR_OUT_OF_DEVICE_MEMORY;
        }
        d.next += 1;
        d.allocations += 1;
        d.memories.insert(
            d.next,
            vec![0xEF; unsafe { (*info).allocation_size } as usize],
        );
        unsafe { out.write(vk::DeviceMemory::from_raw(d.next)) };
        vk::Result::SUCCESS
    })
}

unsafe extern "system" fn bind(
    _: vk::Device,
    _: vk::Buffer,
    _: vk::DeviceMemory,
    _: u64,
) -> vk::Result {
    vk::Result::SUCCESS
}

unsafe extern "system" fn map(
    _: vk::Device,
    memory: vk::DeviceMemory,
    offset: u64,
    _: u64,
    _: vk::MemoryMapFlags,
    out: *mut *mut c_void,
) -> vk::Result {
    DRIVER.with_borrow_mut(|d| {
        if d.failure == Some(vk::Result::ERROR_MEMORY_MAP_FAILED) {
            return vk::Result::ERROR_MEMORY_MAP_FAILED;
        }
        let bytes = d.memories.get_mut(&memory.as_raw()).unwrap();
        unsafe { out.write(bytes.as_mut_ptr().add(offset as usize).cast()) };
        vk::Result::SUCCESS
    })
}

unsafe extern "system" fn unmap(_: vk::Device, _: vk::DeviceMemory) {}

unsafe extern "system" fn free(
    _: vk::Device,
    memory: vk::DeviceMemory,
    _: *const vk::AllocationCallbacks<'_>,
) {
    DRIVER.with_borrow_mut(|d| d.memories.remove(&memory.as_raw()));
}

unsafe extern "system" fn destroy(
    _: vk::Device,
    buffer: vk::Buffer,
    _: *const vk::AllocationCallbacks<'_>,
) {
    DRIVER.with_borrow_mut(|d| d.buffers.remove(&buffer.as_raw()));
}

fn regression_driver(max_allocation: Option<u64>) -> (Instance, Device) {
    DRIVER.with_borrow_mut(|d| {
        *d = Driver {
            max_allocation,
            ..Driver::default()
        }
    });
    // SAFETY: all entry points used by the buffer path are stubbed below.
    unsafe {
        let instance = Instance::load_with(
            |name| match name.to_bytes() {
                b"vkGetPhysicalDeviceProperties" => properties as *const c_void,
                b"vkGetPhysicalDeviceProperties2" => properties2 as *const c_void,
                b"vkGetPhysicalDeviceMemoryProperties" => memory_properties as *const c_void,
                _ => std::ptr::null(),
            },
            vk::Instance::from_raw(1),
        );
        let device = Device::load_with(
            |name| match name.to_bytes() {
                b"vkCreateBuffer" => create_buffer as *const c_void,
                b"vkGetBufferMemoryRequirements" => requirements as *const c_void,
                b"vkAllocateMemory" => allocate_memory as *const c_void,
                b"vkBindBufferMemory" => bind as *const c_void,
                b"vkMapMemory" => map as *const c_void,
                b"vkUnmapMemory" => unmap as *const c_void,
                b"vkFreeMemory" => free as *const c_void,
                b"vkDestroyBuffer" => destroy as *const c_void,
                _ => std::ptr::null(),
            },
            vk::Device::from_raw(1),
        );
        (instance, device)
    }
}

fn key(row: &Row) -> super::Handle {
    super::Handle {
        image: IMAGE,
        owner: 0,
        cell: row.cell,
        index: 0,
    }
}

#[test]
fn g5_retire_preserves_live_alias() {
    let (instance, device) = regression_driver(None);
    let mut alloc = DeviceAlloc {
        instance: &instance,
        device: &device,
        physical: vk::PhysicalDevice::from_raw(1),
    };
    let mut bank = Bank::default();
    let filler = row((sv_core::sym!("Row180PhG5CutsAnchor10")) as u32, C27);
    let root = row((sv_core::sym!("Row180PhG5CutsAnchor15")) as u32, C27);
    let view = row((sv_core::sym!("Row180PhG5CutsAnchor16")) as u32, C27);
    let publish = |bank: &mut Bank, alloc: &mut DeviceAlloc<'_>, row: Row, count| {
        let (guest, regs) = setup(&row, count);
        assert_eq!(
            decide(bank, &guest, alloc, IMAGE, row.va, &regs).unwrap(),
            NATIVE
        );
    };
    publish(&mut bank, &mut alloc, filler, 1);
    publish(&mut bank, &mut alloc, root, 1);
    publish(&mut bank, &mut alloc, view, 0);
    let Some(Entry::Live(Res::View { backing, .. })) = bank.map.get(&key(&view)) else {
        panic!("missing alias")
    };
    let lease = backing.clone();
    let pending_receipt: Arc<dyn Send + Sync> = lease.clone();
    let old = lease.binding();
    assert_ne!(old.offset, 0);
    assert!(bank.retire_cell(IMAGE, root.cell));
    assert!(bank.retire_cell(IMAGE, view.cell));
    let (mut guest, regs) = setup(&root, 1);
    guest.put(DESC as usize + 0x100, &[0xCD; 4]);
    assert_eq!(
        decide(&mut bank, &guest, &mut alloc, IMAGE, root.va, &regs).unwrap(),
        NATIVE
    );
    let replacement = bank.buffer_of(key(&root)).unwrap();
    assert_eq!(replacement.binding().buffer, old.buffer);
    assert_ne!(replacement.binding().offset, old.offset);
    assert_eq!(unsafe { *(lease.host_ptr() as *const u8) }, 0xAB);
    assert_eq!(unsafe { *(replacement.host_ptr() as *const u8) }, 0xCD);
    drop(lease);
    let next = row((sv_core::sym!("Row180PhG5CutsAnchor44")) as u32, C25);
    publish(&mut bank, &mut alloc, next, 1);
    assert_ne!(
        bank.buffer_of(key(&next)).unwrap().binding().offset,
        old.offset
    );
    // Model the matching completion dropping its retained owner.
    drop(pending_receipt);
    publish(&mut bank, &mut alloc, next, 1);
    assert_eq!(
        bank.buffer_of(key(&next)).unwrap().binding().offset,
        old.offset
    );
    assert_eq!(DRIVER.with_borrow(|d| d.allocations), 1);
}

#[test]
fn g5_exhaustion_preserves_stock_null() {
    for failure in [
        vk::Result::ERROR_OUT_OF_DEVICE_MEMORY,
        vk::Result::ERROR_MEMORY_MAP_FAILED,
    ] {
        // One 256-byte reservation per slab forces actual Vulkan growth
        // when recreating the root with an older retained generation.
        let (instance, device) = regression_driver(Some(256));
        let mut alloc = DeviceAlloc {
            instance: &instance,
            device: &device,
            physical: vk::PhysicalDevice::from_raw(1),
        };
        let mut bank = Bank::default();
        let root = row((sv_core::sym!("Row180PhG5CutsAnchor10")) as u32, C27);
        let view = row((sv_core::sym!("Row180PhG5CutsAnchor11")) as u32, C27);
        let (g, regs) = setup(&root, 1);
        let (g_view, view_regs) = setup(&view, 0);
        assert_eq!(
            decide(&mut bank, &g, &mut alloc, IMAGE, root.va, &regs).unwrap(),
            NATIVE
        );
        assert_eq!(
            decide(&mut bank, &g_view, &mut alloc, IMAGE, view.va, &view_regs).unwrap(),
            NATIVE
        );
        let old = bank.buffer_of(key(&root)).unwrap();
        DRIVER.with_borrow_mut(|d| d.failure = Some(failure));
        assert_eq!(
            decide(&mut bank, &g, &mut alloc, IMAGE, root.va, &regs).unwrap(),
            FAILED
        );
        assert!(!bank.map.contains_key(&key(&root)) && !bank.map.contains_key(&key(&view)));
        assert_eq!(g.cell(IMAGE, root.cell).unwrap(), 0);
        assert_eq!(
            decide(&mut bank, &g_view, &mut alloc, IMAGE, view.va, &view_regs).unwrap(),
            STOCK
        );
        assert_eq!(unsafe { *(old.host_ptr() as *const u8) }, 0xAB);
        DRIVER.with_borrow(|d| {
            assert_eq!(d.buffers.len(), 1);
            assert_eq!(d.memories.len(), 1);
        });
        DRIVER.with_borrow_mut(|d| d.failure = None);
        assert_eq!(
            decide(&mut bank, &g, &mut alloc, IMAGE, root.va, &regs).unwrap(),
            NATIVE
        );
        assert_ne!(
            bank.buffer_of(key(&root)).unwrap().binding().buffer,
            old.binding().buffer
        );
        // Device shutdown frees even the backing of an outstanding CPU
        // lease, which must not use it again or call Vulkan when dropped.
        bank.clear();
        DRIVER.with_borrow(|d| {
            assert!(d.buffers.is_empty());
            assert!(d.memories.is_empty());
        });
        assert_eq!(old.binding().buffer, vk::Buffer::null());
        assert_eq!(old.host_ptr(), 0);
        drop(old);
    }
}

#[test]
fn g5_record_slice_uses_texel_alignment_and_a_logical_host_pointer() {
    let (instance, device) = regression_driver(None);
    let physical = vk::PhysicalDevice::from_raw(1);
    let mut pool = SlicePool::default();
    let mut allocate = |class, range, seed: &[u8]| {
        pool.allocate(&instance, physical, &device, class, range, seed)
            .unwrap()
    };
    let first = allocate(Class::HostRecord, 0x104, &[0xAB; 4]);
    let second = allocate(Class::HostRecord, 0x104, &[0xCD; 4]);
    let ordinary = allocate(Class::HostStorage, 0x410, &[0x12; 0x404]);
    assert_eq!(first.binding().buffer, second.binding().buffer);
    assert_ne!(ordinary.binding().buffer, second.binding().buffer);
    assert_eq!(
        (second.binding().offset, second.binding().range),
        (512, 0x104)
    );
    assert_eq!(second.host_ptr() - first.host_ptr(), 512);
    let read = |slice: &BufferSlice, at| unsafe { *((slice.host_ptr() + at) as *const u8) };
    assert_eq!(read(&first, 0), 0xAB);
    assert_eq!(read(&second, 0), 0xCD);
    assert_eq!(read(&second, 0x103), 0);
    assert_eq!(read(&ordinary, 0x403), 0x12);
    assert_eq!(read(&ordinary, 0x404), 0xEF); // unseeded 0xC-byte tail not touched
}

#[test]
fn g5_shell_retirement_removes_only_that_shell() {
    let (instance, device) = regression_driver(None);
    let mut alloc = DeviceAlloc {
        instance: &instance,
        device: &device,
        physical: vk::PhysicalDevice::from_raw(1),
    };
    let mut bank = Bank::default();
    let row = row((sv_core::sym!("Row189ResourcesRoot")) as u32, C16_TRIPLE);
    let (mut guest, mut regs) = setup(&row, 1);
    let old_shell = regs.rbx as usize;
    assert_eq!(
        decide(&mut bank, &guest, &mut alloc, IMAGE, row.va, &regs).unwrap(),
        NATIVE
    );
    regs.rbx += 0x100;
    guest.put64(regs.rbx as usize, 0);
    assert_eq!(
        decide(&mut bank, &guest, &mut alloc, IMAGE, row.va, &regs).unwrap(),
        NATIVE
    );
    assert!(!bank.remove_shell_slots(IMAGE, old_shell));
    assert_eq!(bank.map.len(), 1);
    let remaining = Handle {
        owner: regs.rbx as usize,
        ..key(&row)
    };
    assert!(bank.buffer_of(remaining).is_some());
}
