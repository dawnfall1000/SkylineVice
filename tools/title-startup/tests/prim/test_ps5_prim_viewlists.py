"""Offline x64, ELF/PE preflight, and native Vulkan viewlist fixture. No title boot."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
import ctypes as C
import mmap
import os
from pathlib import Path
import struct
import subprocess
import sys

import installers.prim.attach_ps5_prim_viewlists as edge
from tests.sched.test_ps5_row180_nested_subsurface import readers
from tests.sched.test_ps5_row252_placement import FIXTURE as PLACEMENT_FIXTURE, assemble

ROOT = _SV_ROOT
SRC = ROOT / "crates/skylinevice-arena-host/src/prim/startup_prim_viewlists.rs"
OUT = ROOT / "target/wk-prim-viewlists"
DEPS = ROOT / "target/arena-host/release/deps"
ASH = DEPS / "libash-1a73d902eb6b27d5.rlib"
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BASE_PE = ROOT / "target/ps5-boot-current/retail.exe"
STAGE_PE = ROOT / "target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe"
SCENE, IAT, WORK = 0x10010000, 0x10020000, 0x10030000
pe = edge._pe


def preflight():
    with ELF.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        prepared = None
        for path in (BASE_PE, STAGE_PE):
            with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as win:
                for read in readers(elf, win):
                    scene, iats, patches = bytearray(), {}, []
                    edge.install_prim_viewlists(
                        scene, SCENE, lambda name: iats.setdefault(name, IAT + 8 * len(iats)),
                        lambda *patch: patches.append(patch), read)
                    here = (scene, iats, patches)
                    assert prepared is None or here == prepared
                    prepared = here
    assert prepared is not None and len(prepared[2]) == len(edge.CUTS)
    print(f"{len(edge.CUTS)} patches and {len(edge.ANCHORS)} anchors match ELF and both PEs")
    return prepared


def combined():
    source = ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py'
    text = source.read_text(encoding='utf-8')
    integrated = 'install_prim_viewlists(scene_code,' in text
    for old, new in () if integrated else (
        ('from installers.sched.attach_ps5_row252_placement import',
         'from installers.prim.attach_ps5_prim_viewlists import EXPORTS as PRIM_VIEWLISTS, install_prim_viewlists\n'
         'from installers.sched.attach_ps5_row252_placement import'),
        ('+ TRANSIENT_TRANSITION + ROW252_PLACEMENT +',
         '+ TRANSIENT_TRANSITION + ROW252_PLACEMENT + PRIM_VIEWLISTS +'),
        ('    install_row252_placement(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)',
         '    install_row252_placement(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
         '    install_prim_viewlists(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'),
    ):
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    OUT.mkdir(parents=True, exist_ok=True)
    scratch = OUT / source.name
    scratch.write_text(text, encoding='utf-8')
    output = OUT / 'combined.exe'
    output.unlink(missing_ok=True)
    env = os.environ | {'PYTHONPATH': str(_SV_START)}
    subprocess.run([sys.executable, str(scratch), str(BASE_PE), str(output)], env=env, check=True)
    with ELF.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        with output.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as win:
            _, read = readers(elf, win)
            for site, stock in edge.CUTS:
                patched = read(pe(site), len(stock) // 2)
                assert patched[0] == 0xe9 and patched[5:] == b'\x90' * (len(patched) - 5)
            for site, stock in edge.ANCHORS:
                assert read(pe(site), len(stock) // 2).hex() == stock
            for name in edge.EXPORTS:
                assert win.find(name + b'\0') >= 0
    print('full combined installer passed; window ownership and all three import names checked')


FIXTURE = r'''
#![allow(dead_code, unused_imports)]
__PLACEMENT__
#[path = "__SRC__"]
mod startup_prim_viewlists;
#[path = "__ROW252_VIEWS__"]
mod startup_row252_views;
#[path = "__FORMATS__"]
mod startup_prim_formats;
use startup_prim_viewlists::*;
use startup_row252_views::*;
use startup_output::startup_transient_transition::row252_placement::{
    TransientKey, PlacedHandle, PlacedTransient, NativeTransientDesc, enroll_native_transient,
    withdraw_native_transient, find_placed_transient, retire_transient_placements,
};
use ash::{Entry, Instance, Device, vk};
use ash::vk::Handle;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

struct Backing {
    _loader: Entry,
    instance: Instance,
    device: Device,
    image: vk::Image,
    image_memory: vk::DeviceMemory,
    buffer: vk::Buffer,
    buffer_memory: vk::DeviceMemory,
}
impl Drop for Backing {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_image(self.image, None);
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.image_memory, None);
            self.device.free_memory(self.buffer_memory, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
struct Alias(Arc<Backing>, vk::ImageView);
impl Drop for Alias {
    fn drop(&mut self) {
        unsafe { self.0.device.destroy_image_view(self.1, None) };
        DROPS.fetch_add(1, SeqCst);
    }
}
static BACKING: Mutex<Option<Arc<Backing>>> = Mutex::new(None);
static HOLD: Mutex<Option<Arc<ResidentView>>> = Mutex::new(None);
static DROPS: AtomicU32 = AtomicU32::new(0);
static MODE: AtomicU32 = AtomicU32::new(0);
const SIZE: u64 = 512 * 1024;
const FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
fn key(image: usize, generation: u64, slot: u64) -> ViewKey {
    ViewKey { owner: OwnerKey { image, cell: 0x11223, generation }, slot }
}
fn lazy(image: usize, lane: ViewLane, slot: u64, recipe: Rebuild) -> ViewRecord {
    ViewRecord { lane, key: key(image, 1, slot), input: ViewInput::Deferred(recipe) }
}
fn range(backing: Arc<Backing>) -> ResidentView {
    ResidentView { binding: ViewBinding::StorageRange { buffer: backing.buffer, offset: 0, size: SIZE }, lease: backing }
}
fn image_view(backing: Arc<Backing>) -> Result<ResidentView, ViewError> {
    let range = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR)
        .base_array_layer(1).layer_count(1).base_mip_level(1).level_count(1);
    let info = vk::ImageViewCreateInfo::default().image(backing.image).view_type(vk::ImageViewType::TYPE_2D)
        .format(FORMAT).subresource_range(range);
    let view = unsafe { backing.device.create_image_view(&info, None) }.map_err(|_| ViewError::RebuildFailed)?;
    Ok(ResidentView { binding: ViewBinding::Image { view, layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL },
        lease: Arc::new(Alias(backing, view)) })
}
unsafe fn init() -> Arc<Backing> {
    unsafe {
        let loader = Entry::load().expect("Vulkan loader");
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
        let instance = loader.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).unwrap();
        let phys = instance.enumerate_physical_devices().unwrap().into_iter().find(|&p| {
            instance.get_physical_device_properties(p).device_name_as_c_str().unwrap().to_string_lossy().contains("RTX 5080")
        }).expect("RTX 5080 is required");
        let props = instance.get_physical_device_properties(phys);
        println!("Vulkan fixture device: {}", props.device_name_as_c_str().unwrap().to_string_lossy());
        let flags = instance.get_physical_device_format_properties(phys, FORMAT).optimal_tiling_features;
        assert!(flags.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE));
        assert!(u64::from(props.limits.max_storage_buffer_range) >= SIZE);
        let qi = instance.get_physical_device_queue_family_properties(phys).iter()
            .position(|p| p.queue_flags.contains(vk::QueueFlags::GRAPHICS)).unwrap() as u32;
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(qi).queue_priorities(&[1.0])];
        let device = instance.create_device(phys, &vk::DeviceCreateInfo::default().queue_create_infos(&queues), None).unwrap();
        let mem = instance.get_physical_device_memory_properties(phys);
        let alloc = |req: vk::MemoryRequirements| {
            let index = (0..mem.memory_type_count).find(|&i| req.memory_type_bits & (1 << i) != 0 &&
                mem.memory_types[i as usize].property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)).unwrap();
            device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None).unwrap()
        };
        let image = device.create_image(&vk::ImageCreateInfo::default().image_type(vk::ImageType::TYPE_2D)
            .format(FORMAT).extent(vk::Extent3D { width: 32, height: 16, depth: 1 }).mip_levels(2).array_layers(2)
            .samples(vk::SampleCountFlags::TYPE_1).usage(vk::ImageUsageFlags::SAMPLED), None).unwrap();
        let image_memory = alloc(device.get_image_memory_requirements(image));
        device.bind_image_memory(image, image_memory, 0).unwrap();
        let buffer = device.create_buffer(&vk::BufferCreateInfo::default().size(SIZE).usage(vk::BufferUsageFlags::STORAGE_BUFFER), None).unwrap();
        let buffer_memory = alloc(device.get_buffer_memory_requirements(buffer));
        device.bind_buffer_memory(buffer, buffer_memory, 0).unwrap();
        Arc::new(Backing { _loader: loader, instance, device, image, image_memory, buffer, buffer_memory })
    }
}
const BUFFER_KEY: TransientKey = TransientKey::Native { cell: 0x11223, ordinal: 1 };
const IMAGE_KEY: TransientKey = TransientKey::Native { cell: 0x11223, ordinal: 2 };
fn late_record(image: usize) -> ViewRecord {
    lazy(image, ViewLane::List10, 5, Arc::new(move || placed_storage_range(image, BUFFER_KEY, 0, SIZE)))
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_prepare(image: usize) {
    assert_ne!(renderer_memory::fixture_init(), 0);
    let shape = FreshTexture2D { engine_format: 0x1C, extent: vk::Extent2D { width: 32, height: 16 },
        layers: 2, mip_levels: 2, first_pass: 0x10, last_pass: 0x12 };
    assert_eq!(enroll_fresh_texture(image, 0x11223, 2, FreshTexture2D { engine_format: 0x77, ..shape }), Err(ViewError::Invalid));
    enroll_fresh_texture(image, 0x11223, 2, shape).unwrap();
    enroll_native_transient(image as *const u8, 0, 0x11223, 1, NativeTransientDesc::Buffer { size: SIZE }, 0x11, 0x13).unwrap();
    assert!(matches!(find_placed_transient(image as *const u8, IMAGE_KEY), Ok(None)));
    assert_eq!(publish_placed(late_record(image)), Err(ViewError::NotReady));
    let backing = unsafe { init() };
    let sampled = Arc::clone(&backing);
    let storage = Arc::clone(&backing);
    // Intentionally reverse lane order, so a failed final callback tests rollback.
    let deferred = vec![
        lazy(image, ViewLane::List18, 3, Arc::new(move || match MODE.load(SeqCst) {
            1 => Err(ViewError::NotReady),
            2 => Err(ViewError::RebuildFailed),
            _ => Ok(range(Arc::clone(&storage))),
        })),
        lazy(image, ViewLane::List08, 1, Arc::new(move || {
            if !matches!(resolve(ViewLane::List18, key(image, 1, 3)), Err(ViewError::NotReady)) {
                return Err(ViewError::RebuildFailed);
            }
            image_view(Arc::clone(&sampled))
        })),
        ViewRecord { lane: ViewLane::DescriptorTable, key: key(image, 1, 2), input: ViewInput::Ready(range(Arc::clone(&backing))) },
        ViewRecord { lane: ViewLane::TextureAliasPool, key: key(image, 1, 4), input: ViewInput::Ready(image_view(Arc::clone(&backing)).unwrap()) },
    ];
    publish_batch(deferred).unwrap();
    let pending = |recipe| lazy(image, ViewLane::List10, 6, recipe);
    upsert_pending(pending(Arc::new(|| Err(ViewError::RebuildFailed)))).unwrap();
    upsert_pending(pending(Arc::new(move || placed_storage_range(image, BUFFER_KEY, 0, SIZE)))).unwrap();
    assert!(matches!(resolve(ViewLane::List08, key(image, 1, 1)), Err(ViewError::NotReady)));
    assert!(resolve(ViewLane::DescriptorTable, key(image, 1, 2)).is_ok());
    assert!(resolve(ViewLane::TextureAliasPool, key(image, 1, 4)).is_ok());
    let record = |generation, slot| ViewRecord { lane: ViewLane::DescriptorTable, key: key(image, generation, slot), input: ViewInput::Ready(range(Arc::clone(&backing))) };
    assert!(matches!(publish_batch(vec![record(1, 5), record(1, 2)]), Err(ViewError::Duplicate)));
    assert!(matches!(resolve(ViewLane::DescriptorTable, key(image, 1, 5)), Err(ViewError::Missing)));
    assert!(matches!(publish(record(2, 6)), Err(ViewError::StaleOwner)));
    assert!(matches!(resolve(ViewLane::List08, key(image + 1, 1, 1)), Err(ViewError::Missing)));
    *BACKING.lock().unwrap() = Some(backing);
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_mode(mode: u32) { MODE.store(mode, SeqCst); }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_drops() -> u32 { DROPS.load(SeqCst) }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_placed(image: usize) -> u64 {
    let Some(placed) = find_placed_transient(image as *const u8, IMAGE_KEY).unwrap() else { return 0 };
    assert_eq!(placed.slot, 0);
    assert!(matches!(placed.handle, PlacedHandle::Image { format: FORMAT, layers: 2, mip_levels: 2, .. }));
    placed.generation
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_late(image: usize) -> u64 {
    assert!(matches!(placed_storage_range(image, BUFFER_KEY, 0, SIZE + 1), Err(ViewError::Invalid)));
    publish_placed(late_record(image)).unwrap();
    let late = resolve(ViewLane::List10, key(image, 1, 5)).unwrap();
    let root = late.lease.downcast_ref::<PlacedTransient>().unwrap();
    assert_eq!(root.slot, 0);
    let PlacedHandle::Buffer { buffer, .. } = root.handle else { unreachable!() };
    assert_eq!(late.binding, ViewBinding::StorageRange { buffer, offset: 0, size: SIZE });
    root.generation
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_handle(image: usize, slot: u64) -> u64 {
    let lane = [ViewLane::List00, ViewLane::List08, ViewLane::DescriptorTable, ViewLane::List18, ViewLane::TextureAliasPool, ViewLane::List10, ViewLane::List10][slot as usize];
    match resolve(lane, key(image, 1, slot)) {
        Ok(view) => match view.binding {
            ViewBinding::Image { view, .. } => view.as_raw(),
            ViewBinding::StorageRange { buffer, offset: 0, size: SIZE } => buffer.as_raw(),
            _ => panic!("unexpected binding"),
        },
        Err(ViewError::NotReady) | Err(ViewError::Missing) => 0,
        Err(e) => panic!("unexpected lookup: {e}"),
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_hold(image: usize) {
    *HOLD.lock().unwrap() = Some(resolve(ViewLane::List08, key(image, 1, 1)).unwrap());
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_release() { drop(HOLD.lock().unwrap().take()); }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_retire(image: usize) {
    retire(key(image, 1, 1).owner).unwrap();
    let backing = BACKING.lock().unwrap().take().unwrap();
    let record = |generation| ViewRecord { lane: ViewLane::DescriptorTable, key: key(image, generation, 2), input: ViewInput::Ready(range(Arc::clone(&backing))) };
    assert!(matches!(publish(record(1)), Err(ViewError::StaleOwner)));
    publish(record(2)).unwrap();
    assert!(resolve(ViewLane::DescriptorTable, key(image, 2, 2)).is_ok());
    assert!(matches!(retire(key(image, 1, 2).owner), Err(ViewError::StaleOwner)));
    unpublish(ViewLane::DescriptorTable, key(image, 2, 2)).unwrap();
    retire(key(image, 2, 2).owner).unwrap();
    for ordinal in [1, 2] {
        withdraw_native_transient(image as *const u8, 0x11223, ordinal).unwrap();
    }
    assert!(matches!(find_placed_transient(image as *const u8, IMAGE_KEY), Ok(None)));
    enroll_native_transient(image as *const u8, 0, 0x11223, 1, NativeTransientDesc::Buffer { size: SIZE }, 0x11, 0x13).unwrap();
    assert!(matches!(find_placed_transient(image as *const u8, BUFFER_KEY), Ok(None)));  // ABA reuse must not bind stale placement
    withdraw_native_transient(image as *const u8, 0x11223, 1).unwrap();
    retire_transient_placements(image as *const u8).unwrap();
    renderer_memory::fixture_shutdown();
}
'''


def compile_fixture():
    OUT.mkdir(parents=True, exist_ok=True)
    code, dll = OUT / 'fixture.rs', OUT / 'viewlists_fixture.dll'
    src = SRC.parent
    transition = (src / 'post/startup_transient_transition.rs').read_text(encoding='utf-8')
    start = transition.index('#[derive(Clone, Copy, PartialEq, Eq)]\npub(crate) struct TransientViews')
    end = transition.index('unsafe fn inspect_color_rebuilds')
    output = (src / 'startup_output.rs').read_text(encoding='utf-8')
    def extract(signature):
        start = output.index(signature)
        return output[start:output.index('\n}', start) + 2]
    placement = PLACEMENT_FIXTURE[PLACEMENT_FIXTURE.index('mod startup_output {'):
                                  PLACEMENT_FIXTURE.index('\nuse ash::vk;\nuse anyhow::{Context, Result, ensure};')]
    replacements = {
        '__BRIDGE__': extract('pub(super) fn effect_bridge_result'),
        '__LOCK__': extract('unsafe fn frame_ring_lock'),
        '__TRANSITION__': transition[start:end],
        '__FRAME__': (src / 'frame/startup_frame_commands.rs').as_posix(),
        '__PLAN__': (src / 'post/startup_transient_placement_plan.rs').as_posix(),
        '__OWNER__': (src / 'sched/startup_row252_placement.rs').as_posix(),
        '__FORMATS__': (src / 'vkcore/startup_prim_formats.rs').as_posix(),
        '__SRC__': SRC.as_posix(),
        '__ROW252_VIEWS__': (_SV_ROOT / "crates/skylinevice-arena-host/src/sched/startup_row252_views.rs").as_posix(),
    }
    placement = placement.replace('#[path = "__FORMATS__"]\nmod startup_prim_formats;', '')
    build = FIXTURE.replace('__PLACEMENT__', placement)
    for placeholder, replacement in replacements.items():
        build = build.replace(placeholder, replacement)
    code.write_text(build, encoding='utf-8')
    subprocess.run(['rustc', '--edition=2024', '--crate-type=cdylib', '-O', str(code),
                    '-L', f'dependency={DEPS}', '--extern', f'ash={ASH}',
                    '--extern', f'anyhow={DEPS / "libanyhow-f75d33db06c286de.rlib"}', '-o', str(dll)], check=True)
    return dll


def execute(scene, iats, patches, dll_path):
    dll = C.WinDLL(str(dll_path))
    for name in ('prepare', 'hold', 'retire'):
        getattr(dll, 'fixture_' + name).argtypes = [C.c_size_t]
        getattr(dll, 'fixture_' + name).restype = None
    for name in ('placed', 'late'):
        getattr(dll, 'fixture_' + name).argtypes = [C.c_size_t]
        getattr(dll, 'fixture_' + name).restype = C.c_uint64
    dll.fixture_handle.argtypes = [C.c_size_t, C.c_uint64]
    dll.fixture_handle.restype = C.c_uint64
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = C.c_void_p, C.c_size_t, C.c_ulong
    base = k.VirtualAlloc(None, WORK + 0x10000, 0x2000, 0x40)
    assert base
    pages = set()

    def put(rva, data):
        data = bytes.fromhex(data) if isinstance(data, str) else bytes(data)
        for page in range(rva & -0x1000, (rva + len(data) + 0xfff) & -0x1000, 0x1000):
            if page not in pages:
                assert k.VirtualAlloc(base + page, 0x1000, 0x1000, 0x40)
                pages.add(page)
        C.memmove(base + rva, data, len(data))

    def q(rva, value):
        put(rva, struct.pack('<Q', value))

    def run(rva):
        return C.CFUNCTYPE(C.c_uint64)(base + rva)()

    traps, expected = [], [None]
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

    @handler_type
    def handler(pointers):
        record, context = pointers[0], pointers[1]
        code = C.c_uint32.from_address(record).value
        rip = C.c_uint64.from_address(context + 0xf8)
        if expected[0] == code:
            offset = rip.value - base
            in_scene = SCENE <= offset < SCENE + len(scene)
            if (code == 0xc000001d and in_scene and C.string_at(rip.value, 2) == b'\x0f\x0b') or (
                    code == 0xc0000005 and offset == pe(edge.STOCK_FAILURE)):
                traps.append(offset)
                rip.value = base + pe(0x08530BFD)   # true original job epilogue
                return -1
        return 0

    k.AddVectoredExceptionHandler.argtypes = C.c_ulong, handler_type
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = (C.c_void_p,)
    veh = k.AddVectoredExceptionHandler(1, handler)
    assert veh
    try:
        slot_count, ready, canary, physical = map(pe, (0x0E3D1F28, 0x0E384158, 0x0A3E9FA8, 0x0E3D1F00))
        q(slot_count, 0)  # exercise both stock early branches
        q(physical, base + WORK + 0x1000)
        q(WORK + 0x1040, 0)  # allocated slot 0, stock physical row count == 0
        q(ready, 0)
        q(WORK + 0x10, 0x9876543210)
        q(canary, base + WORK + 0x10)
        with ELF.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
            with BASE_PE.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as win:
                read, _ = readers(elf, win)
                for start, end in ((0x0852FE10, 0x0852FE89), (0x08530BD5, 0x08530C17), (0x09C95028, 0x09C95030)):
                    put(pe(start), read(pe(start), end - start))
        put(SCENE, scene)
        for name, addr in iats.items():
            q(addr, C.cast(getattr(dll, name.decode()), C.c_void_p).value)
        for site, stock, to, op in patches:
            put(site, assemble(site, (op.hex(), to)).ljust(len(stock) // 2, b'\x90'))
        for caller, sentinel in ((WORK + 0x100, 0x112233), (WORK + 0x200, 0x445566)):
            put(caller, assemble(caller, '4883ec28', ('e8', pe(edge.ENTRY[0])),
                                 '4883c428b8', struct.pack('<I', sentinel), 'c3'))
        put(pe(0x0852FAC6), '0f94c00fb6c0c3')  # capture reset CMP's flags at the existing reset cut
        reset_stub = WORK + 0x300
        put(reset_stub, assemble(reset_stub, '4883ec28', ('e8', pe(edge.RESET[0])), '4883c428c3'))

        def mode_byte():
            return C.c_uint8.from_address(base + ready).value

        def call(second=False, error=None):
            put(ready, b'\0')
            before = len(traps)
            expected[0] = error
            try:
                assert run(WORK + (0x200 if second else 0x100)) == (0x445566 if second else 0x112233)
                assert len(traps) == before + bool(error)
                assert mode_byte() == (0 if error else 1)
            finally:
                expected[0] = None

        call()  # empty native and guest job: exact stock return and ready
        dll.fixture_prepare(base)
        lookup = lambda slot: dll.fixture_handle(base, slot)
        assert not lookup(1) and lookup(2) and lookup(4) and not lookup(5)
        assert dll.fixture_placed(base) == 0
        q(slot_count, 1)  # real stock JE skips allocated-but-empty physical slot 0
        for mode, exception in ((1, 0xc000001d), (2, 0xc0000005)):
            dll.fixture_mode(mode)
            call(error=exception)
            assert not lookup(1) and not lookup(3)  # no partial publication
            assert dll.fixture_drops() == mode     # real Vulkan prior alias rolled back
        dll.fixture_mode(0)
        call(second=True)
        old = lookup(1)
        assert old and lookup(3) == lookup(2)
        generation = dll.fixture_placed(base)
        assert generation and not lookup(5) and lookup(6)
        assert dll.fixture_late(base) == generation and lookup(5) == lookup(6)  # no second job
        assert dll.fixture_late(base) == generation                 # same-key upsert
        dll.fixture_hold(base)
        before = dll.fixture_drops()
        q(slot_count, 0)
        assert run(reset_stub) == 1                 # count = 0, ZF = 1
        q(slot_count, 1)
        assert run(reset_stub) == 0                 # count != 0, ZF = 0
        assert not lookup(1) and not lookup(3) and not lookup(5) and not lookup(6) and lookup(2) and lookup(4)
        assert dll.fixture_placed(base) == 0
        assert dll.fixture_drops() == before         # in-flight lease retains the old alias
        call(second=True)
        assert lookup(1) and lookup(1) != old and lookup(3) == lookup(2)
        assert lookup(5) and lookup(5) == lookup(6) and dll.fixture_placed(base) > generation
        dll.fixture_release()
        assert dll.fixture_drops() == before + 1
        dll.fixture_retire(base)
        assert all(not lookup(slot) for slot in (1, 2, 3, 4, 5, 6))
        assert dll.fixture_drops() == before + 3      # new sampled and persistent alias retire
        call()
    finally:
        assert k.RemoveVectoredExceptionHandler(veh)
        assert k.VirtualFree(base, 0, 0x8000)
    print('emitted x64 + real Vulkan: both return paths, ready/failure, atomic rollback, reset flags, rebuild and lease retirement pass')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bytes-only', action='store_true')
    parser.add_argument('--combined', action='store_true')
    parser.add_argument('--execute', type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    prepared = preflight()
    if args.combined:
        combined()
    if args.execute:
        execute(*prepared, args.execute)
    elif not args.bytes_only:
        dll = compile_fixture()
        env = os.environ | {'VK_LOADER_LAYERS_DISABLE': '~implicit~'}
        subprocess.run([sys.executable, __file__, '--execute', str(dll)], env=env, timeout=120, check=True)
