"""Offline row 189 checks: ELF / both PEs, actual emitted x64, real Vulkan owner."""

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
import os
from pathlib import Path
import struct
import subprocess
import sys

import installers.sched.attach_ps5_row189_visibility_attachment as edge
from tests.sched.test_ps5_row180_nested_subsurface import readers
from tests.sched.test_ps5_row252_placement import FIXTURE as PLACEMENT_FIXTURE

ROOT = _SV_ROOT
SRC = ROOT / "crates/skylinevice-arena-host/src"
OUT = ROOT / "target/wk-r189"
DEPS = ROOT / "target/arena-host/release/deps"
CELL = edge._pe(0x0D069C00)
SCENE, IAT, WORK = 0x10010000, 0x10020000, 0x10030000
STOCK_VALUE = 0x12344321


def assemble(rva, *pieces):
    body = bytearray()
    for piece in pieces:
        if isinstance(piece, tuple):
            opcode, target = piece
            body.extend(bytes.fromhex(opcode))
            body.extend(struct.pack('<i', target - rva - len(body) - 4))
        else:
            body.extend(bytes.fromhex(piece) if isinstance(piece, str) else piece)
    return body


def preflight():
    elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    out = None
    for stage in ('ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe'):
        pe = (ROOT / f'target/{stage}/retail.exe').read_bytes()
        for read in readers(elf, pe):
            iats, patches, scene = {}, {}, bytearray()

            def patch(site, stock, entry, opcode):
                assert read(site, len(stock)//2) == bytes.fromhex(stock)
                assert site not in patches
                patches[site] = (stock, entry, opcode)

            edge.install_row189_visibility_attachment(scene, SCENE,
                lambda name: iats.setdefault(name, IAT + 8*len(iats)), patch, read)
            if out is not None:
                assert out == (scene, iats, patches)
            out = scene, iats, patches
        del pe
    assert out is not None
    assert len(out[1]) == 3 and len(out[2]) == 15
    print(f'{len(edge._CHECKS)} windows match original ELF and both PEs; 15 unique cuts, {len(out[0])} thunk bytes', flush=True)
    return out


def compile_fixture(extra='', *, tag='visibility_fixture'):
    transition = (SRC / 'post/startup_transient_transition.rs').read_text(encoding='utf-8')
    start = transition.index('#[derive(Clone, Copy, PartialEq, Eq)]\npub(crate) struct TransientViews')
    end = transition.index('unsafe fn inspect_color_rebuilds')
    output = (SRC / 'startup_output.rs').read_text(encoding='utf-8')
    def extract(fn):
        start = output.index(fn)
        return output[start:output.index('\n}', start) + 2]
    placement = PLACEMENT_FIXTURE[PLACEMENT_FIXTURE.index('mod startup_output {'):
                                  PLACEMENT_FIXTURE.index('\nmod vk_device {')]
    for key, text in {
        '__BRIDGE__': '',  # the bridge is now a core module, not part of startup_output
        '__LOCK__': extract('pub(crate) unsafe fn frame_ring_lock'),
        '__TRANSITION__': transition[start:end],
        '__PLAN__': (SRC / 'post/startup_transient_placement_plan.rs').as_posix(),
        '__OWNER__': (SRC / 'sched/startup_row252_placement.rs').as_posix(),
        '__FORMATS__': (ROOT / 'crates/sv-vkcore/src/vk_formats.rs').as_posix(),
        '__FRAME__': (SRC.parents[1] / 'sv-frame/src/startup_frame_commands.rs').as_posix(),
    }.items():
        placement = placement.replace(key, text)
    placement = placement.replace('mod sched {', '''mod sched {
    #[path = "__BUFVIEW__"]
    pub(crate) mod row252_bufview;''', 1)
    fixture = r'''
#![allow(dead_code)]
#[path = "__GUARD_LOG__"]
mod startup_guard_log;
#[path = "__PRIM_MISC__"]
mod startup_prim_misc;
#[path = "__BUFFERS__"]
mod vk_buffers;
__PLACEMENT__
#[path = "__OWNER__"]
mod owner;
#[path = "__LISTS__"]
mod startup_prim_viewlists;
#[path = "__ROW252_VIEWS__"]
mod startup_row252_views;
mod vk_device {
    use anyhow::{Context, Result};
    use ash::{Device, Instance, Entry, vk};
    use std::sync::Mutex;
    type Vulkan = (Entry, Instance, vk::PhysicalDevice, Device);
    static DEVICE: Mutex<Option<Vulkan>> = Mutex::new(None);
    pub(crate) fn with_startup_device<T>(f: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>) -> Result<T> {
        let d = DEVICE.lock().unwrap();
        let (_, i, p, d) = d.as_ref().context("missing fixture renderer")?;
        f(i, *p, d)
    }
    fn init() -> Result<u32> {
        let entry = unsafe { Entry::load()? };
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let inst = unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)? };
        let physical = unsafe { inst.enumerate_physical_devices()? }[0];
        let props = unsafe { inst.get_physical_device_properties(physical) };
        let fmt = unsafe { inst.get_physical_device_format_properties(physical, vk::Format::R32G32B32A32_UINT) };
        let max = unsafe { inst.get_physical_device_image_format_properties(physical,
            vk::Format::R32G32B32A32_UINT, vk::ImageType::TYPE_2D, vk::ImageTiling::OPTIMAL,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::STORAGE,
            vk::ImageCreateFlags::empty())? };
        eprintln!("fixture device {:?}, optimal RGBA32_UINT {:?}, max extent {:?}", props.device_name_as_c_str()?, fmt.optimal_tiling_features, max.max_extent);
        let families = unsafe { inst.get_physical_device_queue_family_properties(physical) };
        let family = families.iter().position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS)).context("graphics queue")? as u32;
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.])];
        let dev = unsafe { inst.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&queues), None)? };
        *DEVICE.lock().unwrap() = Some((entry, inst, physical, dev));
        Ok(max.max_extent.width)
    }
    #[unsafe(no_mangle)]
    pub extern "system" fn fixture_init() -> u32 {
        init().unwrap_or_else(|e| { eprintln!("fixture Vulkan init failed: {e:#}"); 0 })
    }
    #[unsafe(no_mangle)]
    pub extern "system" fn fixture_shutdown() {
        if let Some((_entry, inst, _, dev)) = DEVICE.lock().unwrap().take() {
            unsafe { dev.destroy_device(None); inst.destroy_instance(None); }
        }
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_extent(base: usize) -> u64 {
    use sched::row252_placement::*;
    use startup_prim_viewlists::ViewLane;
    let key = TransientKey::Native { cell: 0x0d069c00, ordinal: 0 };
    let Some(root) = find_placed_transient(base as *const u8, key).unwrap() else { return 0; };
    let PlacedHandle::Image { extent, .. } = root.handle else { unreachable!() };
    for lane in [ViewLane::List08, ViewLane::List10, ViewLane::List18] {
        assert!(owner::resolve_view(base, lane).unwrap().is_some());
    }
    u64::from(extent.width) << 32 | u64::from(extent.height)
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_place(base: usize) -> u32 {
    use startup_prim_viewlists::*;
    assert_eq!(skylinevice_begin_viewlists(base), 0);
    startup_row252_views::skylinevice_finish_viewlists(base)
}
#[unsafe(no_mangle)]
pub extern "system" fn fixture_reset(base: usize) -> u32 {
    startup_row252_views::skylinevice_invalidate_viewlists(base)
}
'''
    fixture = (fixture.replace('__PLACEMENT__', placement)
               .replace('__GUARD_LOG__', (ROOT / 'crates/sv-core/src/startup_guard_log.rs').as_posix())
               .replace('__PRIM_MISC__', (SRC / 'prim/startup_prim_misc.rs').as_posix())
               .replace('__BUFFERS__', (ROOT / 'crates/sv-vkcore/src/vk_buffers.rs').as_posix())
               .replace('__BUFVIEW__', (SRC / 'sched/startup_row252_bufview.rs').as_posix())
               .replace('__OWNER__', (SRC/'sched/startup_row189_visibility_attachment.rs').as_posix())
               .replace('__LISTS__', (SRC/'prim/startup_prim_viewlists.rs').as_posix())
               .replace('__ROW252_VIEWS__', (SRC/"sched/startup_row252_views.rs").as_posix()))
    OUT.mkdir(parents=True, exist_ok=True)
    rs, dll = OUT / (tag + '.rs'), OUT / (tag + '.dll')
    rs.write_text(fixture + extra, encoding='utf-8')
    subprocess.run(['rustc', '--edition=2024', '--crate-type=cdylib', '-C', 'panic=abort', str(rs),
        '-L', f'dependency={DEPS}', '--extern', f'ash={DEPS}/libash-383b86b7fc98fc80.rlib',
        '--extern', f'anyhow={DEPS}/libanyhow-28f17ab0ff55bab7.rlib', '-o', str(dll)], check=True)
    return dll


def execute(scene, iats, patches, dll):
    dll = C.WinDLL(str(dll))
    for name in ('extent', 'place', 'reset'):
        fn = getattr(dll, 'fixture_' + name)
        fn.argtypes = [C.c_size_t]
        fn.restype = C.c_uint64 if name == 'extent' else C.c_uint32
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = C.c_void_p, C.c_size_t, C.c_ulong
    base = k.VirtualAlloc(None, WORK + 0x10000, 0x2000, 0x40)
    assert base
    committed = set()

    def put(rva, data):
        data = bytes.fromhex(data) if isinstance(data, str) else bytes(data)
        for page in range(rva & -0x1000, (rva+len(data)+0xfff) & -0x1000, 0x1000):
            if page not in committed:
                assert k.VirtualAlloc(base+page, 0x1000, 0x1000, 0x40)
                committed.add(page)
        C.memmove(base+rva, data, len(data))

    def number(rva):
        return C.c_uint64.from_address(base+rva).value

    def val(rva, n):
        put(rva, struct.pack('<Q', n))

    def run(rva):
        return C.CFUNCTYPE(C.c_uint64)(base+rva)()

    traps = []
    expected_trap = None
    handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

    @handler_type
    def handler(pointers):
        record, context = pointers[0], pointers[1]
        code = C.c_uint32.from_address(record).value
        rip = C.c_uint64.from_address(context + 0xf8)
        if not (expected_trap and base+SCENE <= rip.value < base+SCENE+len(scene)):
            return 0
        opcode = C.string_at(rip.value, 2)
        if (code, opcode) != expected_trap:
            return 0
        traps.append(opcode.hex())
        rsp = C.c_uint64.from_address(context + 0x98)
        if C.c_uint64.from_address(rsp.value).value == base + producer + 5:
            # Unwind only our synthetic producer CALL, without executing the
            # original publication (which a real trap never reaches).
            rsp.value += 8
            rip.value = base + producer + 5 + 11
        else:
            rip.value = base + WORK + 0x400
        return -1

    k.AddVectoredExceptionHandler.argtypes = C.c_ulong, handler_type
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = (C.c_void_p,)
    veh = k.AddVectoredExceptionHandler(1, handler)
    assert veh
    producer, release = edge._pe(edge._PRODUCER[0]), edge._pe(edge._RELEASE[0])
    reader = edge._pe(0x02523727)
    wrapper, capture = WORK, WORK+0x1000
    parent = edge._pe(0x025235F4) - 5
    wrong_parent = parent+0x40
    stock = edge._pe(edge._FACTORY)
    stock_release = edge._pe(edge._RELEASE_TARGET)

    def produce(width, height, *, usage=0xA8, prior=0, caller=parent):
        body = assemble(wrapper, '554889e556574883ec60', # [RBP+8] is the original caller

            b'\x48\xb8' + struct.pack('<Q', int.from_bytes(struct.pack('<HHBBBB', width,height,1,0,1,3),'little')),
            '488945c248b8ff00010000130000488945ca', # desc; its last two bytes overlap clear (zero)
            'c5f857c0c5f81145d0',
            b'\x48\xbe'+struct.pack('<Q', prior),
            'bf2e002e00488d55c2488d4dd041b8010000004531c9',
            b'\x48\xc7\x04\x24'+struct.pack('<I', usage), '48c74424080000000048c744241000000000',
            ('e9', producer))
        put(wrapper, body)
        return run(caller-4)

    def trap_witness(expected, action):
        nonlocal expected_trap
        expected_trap = expected
        before = len(traps)
        try:
            action()
            assert len(traps) == before + 1
        finally:
            expected_trap = None

    try:
        put(SCENE, scene)
        put(WORK+0x400, 'b8adde0000c3')
        val(CELL, 0)
        val(CELL-0x10000, 0xDEC0)  # decoy ELF offset: never admit/reject by this cell
        for name, addr in iats.items():
            val(addr, C.cast(getattr(dll, name.decode()), C.c_void_p).value)
        for site, (original, to, op) in patches.items():
            put(site, assemble(site, (op.hex(), to)).ljust(len(original)//2, b'\x90'))
        for call in (parent, wrong_parent):
            put(call-4, assemble(call-4, '4883ec28', ('e8', wrapper), '4883c428c3'))
        put(capture, b'\0' * 0x80)
        put(producer+5, bytes.fromhex(edge._CHECKS[4][1]) + bytes.fromhex('488b75f8488b7df0c9c3'))
        # Stock factory captures its exact SysV live-ins, real return, and all 3 stack args.
        put(stock, assemble(stock, ('4c8d15', capture), '49893a498972084989521049894a184d8942204d894a28',
            '488b042449894230488b44240849894238488b44241049894240488b44241849894248',
            'b821433412c3'))
        # Immediate reader replays its load; the value is returned instead of continuing retail.
        put(reader+7, '4889f0c3')
        reader_entry = WORK+0x600
        put(reader_entry, assemble(reader_entry, '56', ('e8', reader), '5ec3'))
        put(stock_release, assemble(stock_release, ('48893d', capture+0x60), 'b8bb000000c3'))
        put(release+5, '48891d4414e904c3')
        retire_entry = WORK+0x800
        put(retire_entry, assemble(retire_entry, '53574883ec28', ('488b3d', CELL), '31db',
                                   ('e8', release), '4883c4285f5bc3'))
        assert produce(37, 19, usage=0x71, prior=0xAB, caller=wrong_parent) == STOCK_VALUE
        cap = struct.unpack('<10Q', C.string_at(base+capture, 80))
        assert cap[:2] == (0x002E002E, 0xAB) and cap[2]-cap[3] == -14
        assert cap[4:] == (1, 0, base+producer+5, 0x71, 0, 0)
        assert number(CELL) == STOCK_VALUE == run(reader_entry)
        assert produce(37, 19, usage=0x71, prior=STOCK_VALUE) == STOCK_VALUE
        assert run(retire_entry) == 0xBB and number(CELL) == 0 and number(capture+0x60) == STOCK_VALUE
        trap_witness((0xC000001D, b'\x0f\x0b'), lambda: produce(37,19,usage=0x71))
        trap_witness((0xC0000005, b'\xcd\x41'), lambda: produce(37,19))  # provider absent, real bridge
        assert number(CELL) == 0 and dll.fixture_extent(base) == 0
        assert produce(0,19) == 0 and number(CELL) == 0 and dll.fixture_extent(base) == 0
        assert run(reader_entry) == 0
        assert run(retire_entry) == 0
        max_width = dll.fixture_init()
        assert max_width > 0
        if max_width < 0xffff:
            trap_witness((0xC0000005, b'\xcd\x41'), lambda: produce(max_width+1, 1))
            assert number(CELL) == 0 and dll.fixture_extent(base) == 0
        assert produce(37,19) == 0 and number(CELL) == 0
        assert dll.fixture_extent(base) == 0  # pending, not an eager image
        assert dll.fixture_place(base) == 0
        assert dll.fixture_extent(base) == (37<<32)|19
        assert dll.fixture_extent(base+0x1000) == 0
        trap_witness((0xC000001D, b'\x0f\x0b'), lambda: produce(37,19))
        assert run(reader_entry) == 0
        # Exact caller continuation and untouched args are verified with a
        # stand-in for the stock CPU shader enumeration, not a bypass.
        # r24-g5: the recipe reader at 025310F1 selects the registration arm (RSI=1)
        # while the native owner keeps the guest cell null.
        recipe_reader = edge._pe(0x025310F1)
        put(recipe_reader+7, '4889f0c3')
        recipe_entry = WORK+0x1000
        put(recipe_entry, assemble(recipe_entry, '56', ('e8', recipe_reader), '5ec3'))
        assert run(recipe_entry) == 1
        first = edge._pe(0x025238A0)
        put(first, '488b0424c3')  # return the real stock caller word
        put(edge._pe(0x025234E0), '488b0424c3')
        for i, (site, _, _) in enumerate(edge._REGISTRATIONS):
            entry = WORK+0xa00+i*0x20
            put(edge._pe(site)+5, 'c3')
            put(entry, assemble(entry, ('e9', edge._pe(site))))
            if site == 0x02531119:
                # r24-g5: native owner active -> emulate 025234E0 for a null-equivalent view
                # (out.q = 0, out.w = ref[+0x13]); no trap, no dereference of RSI.
                scratch, stub = WORK+0x1400, WORK+0x1200
                put(scratch, b'\xff' * 0x20)
                put(scratch+0x40+0x13, b'\x5a')
                put(stub, assemble(stub, '5752', '48bf' + struct.pack('<Q', base+scratch).hex(),
                                   '48ba' + struct.pack('<Q', base+scratch+0x40).hex(),
                                   ('e8', edge._pe(site)),
                                   '488b07' '0fb74f08' '48c1e120' '4809c8' '5a5fc3'))
                assert run(stub) == 0x5A << 32
            else:
                assert run(entry) == base + edge._pe(site) + 5
        assert run(retire_entry) == 0 and number(CELL) == 0 and dll.fixture_extent(base) == 0
        assert dll.fixture_reset(base) == 0
        assert produce(29,13) == 0 and dll.fixture_extent(base) == 0
        assert dll.fixture_place(base) == 0 and dll.fixture_extent(base) == (29<<32)|13
        assert run(retire_entry) == 0 and dll.fixture_extent(base) == 0
        assert dll.fixture_reset(base) == 0
        dll.fixture_shutdown()
    finally:
        assert k.RemoveVectoredExceptionHandler(veh)
        assert k.VirtualFree(base, 0, 0x8000)
    print('Executed stock replay, original publication, empty/failure paths, native Vulkan creation, guards and retire/recreate without boot', flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bytes-only', action='store_true')
    parser.add_argument('--execute', type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    prepared = preflight()
    if args.execute:
        execute(prepared[0], prepared[1], prepared[2], args.execute)
    elif not args.bytes_only:
        dll_path = compile_fixture()
        env = os.environ | {'VK_LOADER_LAYERS_DISABLE': '~implicit~'}
        subprocess.run([sys.executable, __file__, '--execute', str(dll_path)], env=env, timeout=60, check=True)
