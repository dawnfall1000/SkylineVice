"""Raw-view primitive 0135DB40: byte preflight, emitted x64 thunks, Rust owner on RTX 5080."""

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
import json
import mmap
import os
from pathlib import Path
import struct
import subprocess
import tempfile

import installers.prim.attach_ps5_prim_rawview as mod
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
U64, U32, I32 = struct.Struct('<Q'), struct.Struct('<I'), struct.Struct('<i')
STAGES = ('ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe')


def check_windows():
    with (ROOT / '_decomp/ps5-retail/eboot.elf').open('rb') as f, \
            mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, hexb in mod.WINDOWS + mod.ANCHORS:
            assert elf_bytes(elf, va, len(hexb) // 2) == bytes.fromhex(hexb), hex(va)
    print(f'ELF: {len(mod.WINDOWS)} patch windows + {len(mod.ANCHORS)} anchors match', flush=True)
    for stage in STAGES:
        path = ROOT / 'target' / stage / 'retail.exe'
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            patches, scene = [], bytearray()
            iat = lambda name: 0x30000000 + 8 * sorted(mod.SYMBOLS.values()).index(name)
            assert mod.install_prim_rawview(scene, 0x20000000, iat,
                                            lambda *p: patches.append(p), read) == len(mod.WINDOWS)
            assert [p[0] for p in patches] == [va + 0x10000 for va, _ in mod.WINDOWS]
            assert all(p[3] == (b'\xe8' if p[0] == mod.IMMEDIATE + 0x10000 else b'\xe9')
                       and 0x20000000 <= p[2] < 0x20000000 + len(scene) for p in patches)
            for wrong, hexb in mod.WINDOWS + mod.ANCHORS:
                def corrupt(r, n, wrong=wrong):
                    data = bytearray(read(r, n))
                    if r <= wrong + 0x10000 < r + n:
                        data[wrong + 0x10000 - r] ^= 0xff
                    return bytes(data)
                record, frag = [], bytearray()
                try:
                    mod.install_prim_rawview(frag, 0x20000000, iat, lambda *p: record.append(p), corrupt)
                except ValueError:
                    assert not record and not frag
                else:
                    raise AssertionError(f'corrupt window {wrong:#x} admitted')
        print(f'{stage}: windows match, {len(scene)} thunk bytes, corruption refused', flush=True)


def exercise_thunks():
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    image = k.VirtualAlloc(None, 0x8000, 0x3000, 0x40)
    assert image
    SITE, RESUME, DESTROY, SITE2, RESUME2 = 0x800, 0x808, 0xA00, 0xB00, 0xB08
    IAT = 0x980  # grid, entry, late, retire
    CELL = 0xC00  # destroy witness: rdi, rsp&15
    status = {'grid': 0, 'entry': 0, 'late': 0, 'retire': 0}
    calls, failures, traps = [], [], set()
    sysv = C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_size_t, C.c_size_t)
    veh = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_size_t))
    ARGS = [0x1111_0000_0001, 0x2222_0000_0010, 0x4444_0000_0100]
    ret_word = [0]

    def word(spill, off):
        return C.c_uint64.from_address(spill + off).value

    def make(name):
        @sysv
        def bridge(a, b, c):
            try:
                assert a == image, (name, hex(a))
                if name == 'grid':
                    assert b == mod.RAW
                    spill = c
                elif name == 'retire':
                    assert b == ARGS[0], hex(b)
                    spill = None
                else:
                    spill = b
                if spill is not None:
                    assert [word(spill, o) for o in (0x20, 0x28, 0x30)] == ARGS
                    if name != 'late':
                        assert word(spill, 0xd0) == ret_word[0], 'caller return word'
                    else:
                        assert word(spill, 0x40) == ARGS[0] ^ ARGS[1] ^ ARGS[2]
            except AssertionError as e:
                failures.append((name, e))
            calls.append(name)
            return status[name]
        return bridge
    bridges = {n: make(n) for n in status}

    @veh
    def trap(info):
        rec, ctx = info[0], info[1]
        if C.c_uint32.from_address(rec).value != 0xc000001d:
            return 0
        rip = C.c_uint64.from_address(ctx + 0xf8)
        if rip.value not in traps:
            return 0
        rip.value = image + 0x960
        return -1

    handle = k.AddVectoredExceptionHandler(1, trap)
    try:
        def emit(off, code):
            C.memmove(image + off, bytes(code), len(code))
        for n, name in enumerate(('grid', 'entry', 'late', 'retire')):
            addr = C.cast(bridges[name], C.c_void_p).value
            emit(0x1000 + 0x40 * n, bytes.fromhex('4989d04889f24889f94883ec2848b8') + U64.pack(addr)
                 + bytes.fromhex('ffd04883c428c3'))
            emit(IAT + 8 * n, U64.pack(image + 0x1000 + 0x40 * n))
        iats = {'grid': IAT, 'entry': IAT + 8, 'late': IAT + 16, 'retire': IAT + 24}
        emit(0x960, bytes.fromhex('b8adde0000c3'))
        # Stock body after the 8-byte prologue: rax = rdi^rsi^rdx, clobber args.
        emit(RESUME, bytes.fromhex('4889f84831f04831d031ff31f631d2415e415f5dc3'))
        # Stock destroyer: record rdi and rsp&15 at entry.
        destroy = bytearray.fromhex('48893d') + I32.pack(CELL - (DESTROY + 7))
        destroy += bytes.fromhex('4889e083e00f488905') + I32.pack(CELL + 8 - (DESTROY + 7 + 13))
        destroy += b'\xc3'
        emit(DESTROY, destroy)
        emit(RESUME2, bytes.fromhex('488d4701415e415f5dc3'))  # stock: rdi + 1

        def caller(site, args):
            code = bytearray.fromhex('57564883ec28')
            for op, v in zip(('48bf', '48be', '48ba'), args):
                code += bytes.fromhex(op) + U64.pack(v)
            call_at = 0x7000 + len(code)
            code += b'\xe8' + I32.pack(site - (call_at + 5))
            ret_word[0] = image + call_at + 5
            code += bytes.fromhex('4883c4285e5fc3')
            emit(0x7000, code)
            return C.WINFUNCTYPE(C.c_uint64)(image + 0x7000)()

        def install(grid):
            T1, T2 = 0x4000, 0x5800
            t1 = mod.entry_thunk(T1, SITE, RESUME, DESTROY, iats, grid=grid)
            t2 = mod.retire_thunk(T2, SITE2, iats)
            assert T1 + len(t1) < T2 and T2 + len(t2) < 0x7000
            traps.clear()
            traps.update({image + T1 + len(t1) - 2, image + T2 + len(t2) - 2})
            emit(T1, t1)
            emit(T2, t2)
            emit(SITE, b'\xe9' + I32.pack(T1 - (SITE + 5)) + b'\x90' * 3)
            emit(SITE2, b'\xe9' + I32.pack(T2 - (SITE2 + 5)) + b'\x90' * 3)

        view = ARGS[0] ^ ARGS[1] ^ ARGS[2]
        cases = 0
        for grid in (True, False):
            install(grid)
            grid_cases = [((1, 0, 0), 0, ['grid']), ((2, 0, 0), 0xdead, ['grid'])] if grid else []
            for (g, e, l), expected, seen in grid_cases + [
                ((0, 0, 0), view, ['entry']),
                ((0, 2, 0), 0xdead, ['entry']),
                ((0, 1, 0), 0xdead, ['entry']),  # 1 is not a valid entry status
                ((0, 4, 1), view, ['entry', 'late']),
                ((0, 4, 2), 0xdead, ['entry', 'late']),
                ((0, 4, 3), 0, ['entry', 'late']),
            ]:
                status.update(grid=g, entry=e, late=l)
                calls.clear()
                C.memset(image + CELL, 0, 16)
                got = caller(SITE, ARGS)
                want_calls = (['grid'] if grid and seen[0] != 'grid' else []) + seen
                assert got == expected, (grid, g, e, l, hex(got))
                assert calls == want_calls, (calls, want_calls)
                if l == 3:
                    assert C.c_uint64.from_address(image + CELL).value == view
                    assert C.c_uint64.from_address(image + CELL + 8).value == 8, 'destroy alignment'
                cases += 1
            # Stock null view: late bridge is not called, null returned.
            status.update(grid=0, entry=4, late=1)
            calls.clear()
            zero = [ARGS[0], ARGS[1], ARGS[0] ^ ARGS[1]]
            saved = ARGS[:]
            ARGS[:] = zero
            assert caller(SITE, ARGS) == 0 and calls == (['grid'] if grid else []) + ['entry']
            ARGS[:] = saved
            cases += 1
        for r, expected in ((0, ARGS[0] + 1), (1, ARGS[0] + 1), (2, 0xdead)):
            status['retire'] = r
            calls.clear()
            assert caller(SITE2, ARGS) == expected and calls == ['retire']
            cases += 1
        seen_immediate = []

        @C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_size_t, C.c_size_t, C.c_size_t)
        def immediate(base, view_arg, root_arg, recipe_arg):
            seen_immediate.append((base, view_arg, root_arg, recipe_arg))
            return status['immediate']

        emit(0x1140, bytes.fromhex('4989c94989d04889f24889f94883ec2848b8')
             + U64.pack(C.cast(immediate, C.c_void_p).value) + bytes.fromhex('ffd04883c428c3'))
        emit(IAT + 32, U64.pack(image + 0x1140))
        iats['immediate'] = IAT + 32
        th = mod.immediate_thunk(0x6000, 0x1200, 0x1280, iats)
        emit(0x6000, th)
        emit(0x1280, bytes.fromhex('488b0424c3'))  # stock result = stock caller word
        traps.add(image + 0x6000 + len(th) - 2)
        for s in (0, 1, 3, 2):
            status['immediate'] = s
            value = caller(0x6000, ARGS)
            assert value == {0: ret_word[0], 1: 1, 3: 0, 2: 0xdead}[s]
            assert seen_immediate[-1] == (image, *ARGS)
            cases += 1
        # Execute the unmodified stock selector-0 clamp body, swapping only its
        # CALL at 0135DC79. The bridge observes the real request writeback.
        original = (ROOT / '_decomp/ps5-retail/eboot.elf')
        start = 0x0135DC16
        with original.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
            clamp = elf_bytes(elf, start, mod.IMMEDIATE - start)
        caller_at = 0x1700
        prologue = bytes.fromhex('41574156534989f74989fe4889d3')  # R15=root, R14=view, RBX=recipe
        call_at = caller_at + len(prologue) + len(clamp)
        emit(caller_at, prologue + clamp + b'\xe8' + I32.pack(0x6000 - (call_at + 5))
             + bytes.fromhex('5b415e415fc3'))
        status['immediate'] = 1
        heap = (C.c_uint64 * 24)()
        base = C.addressof(heap)
        view_addr, root_addr, request_addr = base, base + 64, base + 128
        C.c_uint32.from_address(root_addr + 8).value = 0x100
        C.c_uint16.from_address(root_addr + 12).value = 4
        request = (C.c_uint32 * 3).from_address(request_addr)
        for root_count, first, count, clamped in ((0x100, 0, 0xffffffff, 0x100),
                                                   (0x100, 3, 0x200, 0xfd),
                                                   (1, 0, 0xffffffff, 1)):
            C.c_uint32.from_address(root_addr + 8).value = root_count
            request[:] = (first, count, 0)
            assert caller(caller_at, [view_addr, root_addr, request_addr]) == 1
            assert list(request) == [first, clamped, 0]
            assert seen_immediate[-1] == (image, view_addr, root_addr, request_addr)
            cases += 1
        # Execute stock TEST/JZ at 0135DC7E with the same displacement to the
        # 0135E05D failure target. Stubs stand in for the success/free tails.
        with original.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
            continuation = elf_bytes(elf, 0x0135DC7E, 8)
        assert continuation == bytes.fromhex('84c00f84d7030000')
        rejoin = call_at + 5
        epilogue = bytes.fromhex('5b415e415fc3')
        emit(rejoin, continuation + bytes.fromhex('b801000000') + epilogue)
        emit(rejoin + (0x0135E05D - 0x0135DC7E), bytes.fromhex('b802000000') + epilogue)
        for bridge_status, expected in ((1, 1), (3, 2)):
            status['immediate'] = bridge_status
            request[:] = (0, 0xffffffff, 0)
            assert caller(caller_at, [view_addr, root_addr, request_addr]) == expected
            assert list(request) == [0, 1, 0]
            cases += 1
        assert not failures, failures
    finally:
        k.RemoveVectoredExceptionHandler(handle)
        k.VirtualFree(image, 0, 0x8000)
    print(f'x64 thunks: {cases} synthetic calls; exact spill/return word, stock replay, typed-grid arm, '
          'late subroutine + rejoin, failure destroyer (aligned), focused UD2, retire', flush=True)


FIXTURE = r'''
#![allow(dead_code)]
#[path = @ALLOC@]
mod vk_buffers;
#[path = @FRAME@]
mod startup_frame_commands;
#[path = @OWNER@]
mod owner;
#[path = @FORMATS@]
mod vk_formats;
mod vk_device {
    use ash::{vk, Device, Instance};
    pub(crate) static GPU: std::sync::Mutex<Option<(Instance, vk::PhysicalDevice, Device)>> = std::sync::Mutex::new(None);
    pub(crate) fn with_startup_device<T>(work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> anyhow::Result<T>) -> anyhow::Result<T> {
        let g = GPU.lock().unwrap();
        let (i, p, d) = g.as_ref().ok_or_else(|| anyhow::anyhow!("no device"))?;
        work(i, *p, d)
    }
}
use ash::{vk, Entry};
use owner::*;
use std::sync::{Arc, Mutex};

struct Held(vk_buffers::OwnedBuffer);
static BACKING: Mutex<Option<(usize, RootBacking)>> = Mutex::new(None);
fn resolver(_image: usize, root: usize) -> Option<RootBacking> {
    BACKING.lock().unwrap().as_ref().filter(|(r, _)| *r == root).map(|(_, b)| b.clone())
}

#[test]
fn rtx5080_late_views_ranges_and_retirement() {
    let entry = unsafe { Entry::load().unwrap() };
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
    let inst = unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).unwrap() };
    let phys = unsafe { inst.enumerate_physical_devices().unwrap() }.into_iter().find(|&p| unsafe {
        inst.get_physical_device_properties(p).device_name_as_c_str().unwrap().to_string_lossy().contains("RTX 5080") }).expect("RTX 5080");
    let props = unsafe { inst.get_physical_device_properties(phys) };
    println!("Vulkan device: {}", props.device_name_as_c_str().unwrap().to_string_lossy());
    let family = unsafe { inst.get_physical_device_queue_family_properties(phys) }.iter()
        .position(|q| q.queue_flags.contains(vk::QueueFlags::COMPUTE)).unwrap() as u32;
    let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])];
    let device = unsafe { inst.create_device(phys, &vk::DeviceCreateInfo::default().queue_create_infos(&queues), None).unwrap() };
    let memory = unsafe { inst.get_physical_device_memory_properties(phys) };
    *vk_device::GPU.lock().unwrap() = Some((inst.clone(), phys, device.clone()));

    // PE-shaped guest: bit-width table at PE 09E9DC40, decoy at the ELF VA.
    let mut guest = vec![0u8; 0x09E9_E000];
    let image = guest.as_ptr() as usize;
    let bits = 0x09E8_DC40 + 0x10000 + 4 * (0x2a - 1);
    guest[bits..bits + 4].copy_from_slice(&0x20u32.to_le_bytes());
    guest[0x09E8_DC40 + 4 * (0x2a - 1)] = 0x80;
    // Guest records in a separate heap block.
    let mut heap = vec![0u8; 0x400];
    let h = heap.as_mut_ptr() as usize;
    let (root, node, view, recipe, spill) = (h, h + 0x80, h + 0x100, h + 0x180, h + 0x200);
    let w64 = |a: usize, v: u64| unsafe { (a as *mut u64).write_unaligned(v) };
    let w32 = |a: usize, v: u32| unsafe { (a as *mut u32).write_unaligned(v) };
    let set_root = |count: u32, stride: u16, flags: u16, materialized: u8, slot: u8| {
        w32(root + 8, count); unsafe { ((root + 0xc) as *mut u16).write_unaligned(stride); ((root + 0x10) as *mut u16).write_unaligned(flags); }
        w64(root + 0x30, node as u64); w64(node, 2); unsafe { *((node + 0x10) as *mut u8) = materialized; *((node + 0x11) as *mut u8) = slot; }
    };
    let set_view = |r: usize| { w64(view, (image + 0x10000 + 0x0a29_5f50) as u64); w64(view + 8, r as u64);
        unsafe { *((view + 0x10) as *mut u8) = 0x14 }; w64(view + 0x18, 0); };
    let set_spill = |prior: usize| { w64(spill + 0x20, root as u64); w64(spill + 0x28, recipe as u64); w64(spill + 0x30, prior as u64); w64(spill + 0x40, view as u64); };
    let set_recipe = |f: u32, c: u32, s: u32| { w32(recipe, f); w32(recipe + 4, c); w32(recipe + 8, s); };

    unsafe {
        // Typed kind-3 root, 0x40000 x 4 B, deferred slot 3, unmaterialized.
        set_root(0x40000, 4, 3 << 7, 0, 3); set_recipe(0x101, 0x100, 0x2a); set_spill(0); set_view(root);
        assert_eq!(skylinevice_prim_rawview_entry(image, spill), 0, "unclaimed root stays stock");
        w64(spill + 0x20, 1);
        assert_eq!(skylinevice_prim_rawview_entry(image, spill), 0, "unclaimed root is not dereferenced");
        w64(spill + 0x20, root as u64);
        let size = 0x40000u64 * 4;
        let buffer = vk_buffers::OwnedBuffer::allocate(&device, &memory, size,
            vk::BufferUsageFlags::STORAGE_BUFFER, vk::MemoryPropertyFlags::DEVICE_LOCAL).unwrap();
        let handle = buffer.handle();
        let lease: Arc<dyn Send + Sync> = Arc::new(Held(buffer));
        let weak = Arc::downgrade(&lease);
        *BACKING.lock().unwrap() = Some((root, RootBacking { buffer: handle, base: 0, size, generation: 7, lease }));
        register_root_resolver(resolver).unwrap();
        register_root_resolver(resolver).unwrap();
        assert_eq!(skylinevice_prim_rawview_entry(image, spill), 4, "late view admitted");
        assert_eq!(skylinevice_prim_rawview_late(image, spill), 1);
        let v = acquire(image, view).unwrap().unwrap();
        let align = props.limits.min_storage_buffer_offset_alignment;
        assert_eq!(v.buffer, handle);
        assert_eq!(v.shape.offset, 0x404);
        assert_eq!(v.offset, 0x404 / align * align);
        assert_eq!(v.offset + u64::from(v.shader_offset), 0x404);
        assert_eq!(v.range, 0x400 + u64::from(v.shader_offset));
        assert!(matches!(v.shape.class, ViewClass::Typed { engine_format: 0x2a, format: vk::Format::R32_UINT, stride: 4 }));
        assert_eq!(skylinevice_prim_rawview_status(image, view), 1);
        // Guest descriptor slot is never written; a non-null slot is a mixed owner.
        w64(view + 0x18, 0x1234); assert_eq!(skylinevice_prim_rawview_status(image, view), 2); w64(view + 0x18, 0);
        // Frame lease survives retirement until the fence.
        let queue = device.get_device_queue(family, 0);
        let mut frames = startup_frame_commands::FrameCommands::new(&device, queue, family).unwrap();
        let frame = frames.begin(0).unwrap().unwrap().key();
        v.retain_for_recording(&mut frames, frame).unwrap();
        let submitted = frames.submit(frame, vk::SubmitInfo::default()).unwrap();
        drop(v);
        // Prior reuse: stock reuses the record; the old native range ends at entry.
        set_spill(view); set_recipe(0, u32::MAX, 0x2a);
        assert_eq!(skylinevice_prim_rawview_entry(image, spill), 4);
        assert!(acquire(image, view).unwrap().is_none());
        set_recipe(0, 0x40000, 0x2a); // stock clamp result
        assert_eq!(skylinevice_prim_rawview_late(image, spill), 1);
        assert_eq!(acquire(image, view).unwrap().unwrap().range, size);
        assert_eq!(skylinevice_prim_rawview_retire(image, view), 1);
        assert_eq!(skylinevice_prim_rawview_retire(image, view), 0);
        // Range beyond the backing takes the stock failure result.
        set_spill(0); set_root(0x80000, 4, 3 << 7, 0, 3); set_recipe(0, 0x80000, 0x2a);
        assert_eq!(skylinevice_prim_rawview_late(image, spill), 3);
        // Raw byte kind 0x27: whole-root byte range, offset first*4*width.
        set_root(0x100, 4, 0x27 << 7, 0, 3); set_recipe(4, 1, 0);
        assert_eq!(skylinevice_prim_rawview_late(image, spill), 1);
        let raw = acquire(image, view).unwrap().unwrap();
        assert_eq!((raw.shape.offset, raw.shape.range, raw.shape.class), (64, 0x400, ViewClass::Raw));
        // Replaced backing generation: the view is no longer resolvable here.
        BACKING.lock().unwrap().as_mut().unwrap().1.generation = 8;
        assert!(acquire(image, view).unwrap().is_none());
        assert_eq!(skylinevice_prim_rawview_retire(image, view), 1);
        // Stock allocates the immediate record and clamps before the native cut.
        set_root(0x100, 4, (3 << 7) | 4, 0, 3);
        set_recipe(3, 0x200, 0x2a);
        assert_eq!(skylinevice_prim_rawview_entry(image, spill), 0);
        set_recipe(3, 0xfd, 0x2a); // the exact post-stock-clamp input at 0135DC79
        assert_eq!(skylinevice_prim_rawview_immediate(image, view, root, recipe), 1);
        let immediate = acquire(image, view).unwrap().unwrap();
        assert_eq!((immediate.backing_generation, immediate.shape.offset, immediate.shape.range), (8, 12, 0x3f4));
        assert_eq!(immediate.buffer, handle);
        assert_eq!(*(view.wrapping_add(0x18) as *const u64), 0);
        assert_eq!(skylinevice_prim_rawview_retire(image, view), 1);
        drop(immediate);
        set_recipe(0, 0, 0x2a);
        assert_eq!(skylinevice_prim_rawview_immediate(image, view, root, recipe), 3);
        assert!(acquire(image, view).unwrap().is_none());
        set_root(0x100, 4, 3 << 7, 1, 3);
        assert_eq!(skylinevice_prim_rawview_entry(image, spill), 2);
        set_root(0x100, 4, 3 << 7, 0, 0xff);
        assert_eq!(skylinevice_prim_rawview_entry(image, spill), 0);
        assert_eq!(skylinevice_prim_rawview_retire(image, view), 0);
        // 02996A72 -> 025D3512 -> 0135DC79: cascade classifier's lane 0.
        // Test against a distinct 4-byte root so a too-wide view cannot pass.
        let cascade = vk_buffers::OwnedBuffer::allocate(&device, &memory, 4,
            vk::BufferUsageFlags::STORAGE_BUFFER, vk::MemoryPropertyFlags::DEVICE_LOCAL).unwrap();
        let cascade_buffer = cascade.handle();
        set_root(1, 4, (0x29 << 7) | 0x16, 0, 0xff);
        w64(root + 0x30, 0); // stock-owned backing sets root flag bit 2
        set_recipe(0, 1, 0); // stock clamp of {0, u32::MAX, 0} on a count-1 root
        *BACKING.lock().unwrap() = Some((root, RootBacking { buffer: cascade_buffer, base: 0,
            size: 4, generation: 9, lease: Arc::new(Held(cascade)) }));
        assert_eq!(skylinevice_prim_rawview_entry(image, spill), 0, "stock CPU immediate path");
        assert_eq!(skylinevice_prim_rawview_immediate(image, view, root, recipe), 1);
        let cascade_view = acquire(image, view).unwrap().unwrap();
        assert_eq!(cascade_view.shape.class, ViewClass::Typed {
            engine_format: 0x29, format: vk::Format::R32_SFLOAT, stride: 4,
        });
        let descriptor = cascade_view.descriptor();
        assert_eq!((descriptor.buffer, descriptor.offset, descriptor.range), (cascade_buffer, 0, 4));
        assert_eq!(*(view.wrapping_add(0x18) as *const u64), 0);
        assert_eq!(skylinevice_prim_rawview_retire(image, view), 1);
        drop(cascade_view);
        set_recipe(0, 2, 0); // exercise the real backing-size failure path
        assert_eq!(skylinevice_prim_rawview_immediate(image, view, root, recipe), 3);
        assert!(acquire(image, view).unwrap().is_none());
        assert_eq!(*(view.wrapping_add(0x18) as *const u64), 0);
        *BACKING.lock().unwrap() = None;
        assert_eq!(skylinevice_prim_rawview_immediate(image, view, root, recipe), 0);
        // Null root keeps the stock assertion.
        w64(spill + 0x20, 0); assert_eq!(skylinevice_prim_rawview_entry(image, spill), 0);
        drop(raw);
        *BACKING.lock().unwrap() = None;
        assert!(weak.upgrade().is_some(), "submitted frame retains the backing");
        assert!(frames.wait_complete(submitted, 10_000_000_000).unwrap());
        assert!(weak.upgrade().is_none(), "backing released after the fence");
        drop(frames);
        *vk_device::GPU.lock().unwrap() = None;
        device.destroy_device(None);
        inst.destroy_instance(None);
    }
    println!("late typed/raw views, aligned storage range, prior reuse, failure, generation, mixed stops, fence lease");
}
'''


def run_rust(out):
    src = _SV_ROOT / 'crates/skylinevice-arena-host/src'
    deps = ROOT / 'target/arena-host/release/deps'
    text = (FIXTURE.replace('@ALLOC@', json.dumps((_SV_ROOT / 'crates/sv-vkcore/src/vk_buffers.rs').as_posix()))
            .replace('@FRAME@', json.dumps((src.parents[1] / 'sv-frame/src/startup_frame_commands.rs').as_posix()))
            .replace('@OWNER@', json.dumps((src / 'prim/startup_prim_rawview.rs').as_posix()))
            .replace('@FORMATS@', json.dumps((_SV_ROOT / 'crates/sv-vkcore/src/vk_formats.rs').as_posix())))
    source, binary = out / 'fixture.rs', out / 'fixture.exe'
    source.write_text(text, encoding='utf-8')
    subprocess.run(['rustc', '--edition=2024', '--test', str(source), '-o', str(binary),
                    '-L', f'dependency={deps}',
                    '--extern', f'ash={deps / "libash-1a73d902eb6b27d5.rlib"}',
                    '--extern', f'anyhow={deps / "libanyhow-f75d33db06c286de.rlib"}'], check=True)
    subprocess.run([str(binary), '--nocapture', '--test-threads=1'], check=True, timeout=120,
                   env={**os.environ, 'VK_LOADER_LAYERS_DISABLE': '~implicit~'})


def main():
    global ROOT
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--artifact-root', type=Path, default=_SV_ROOT,
                        help='checkout containing the local ELF, PE stages and pinned rlibs')
    parser.add_argument('--out', type=Path)
    parser.add_argument('--vulkan', action='store_true')
    args = parser.parse_args()
    ROOT = args.artifact_root.resolve()
    args.out = args.out or ROOT / 'target/wk-prim-rawview'
    args.out.mkdir(parents=True, exist_ok=True)
    check_windows()
    exercise_thunks()
    if args.vulkan:
        run_rust(args.out)


if __name__ == '__main__':
    main()
