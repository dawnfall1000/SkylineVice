"""Exercise the raw-view pool owner (01356D80 / 01357CF0 / 01375960) end to end.

1. Byte preflight of every patch window, anchor, title table and stock body
   against the ELF, the baseline PE and the last staged PE; the installer on
   both PEs; every damaged byte of a window/anchor (and sampled body bytes)
   is rejected before any retarget.
2. The real x64 thunks driven from synthetic callers. The REAL retail bodies of
   01357CF0 and 01375960, the pure leaves MapRetailBufferViewFormat (01342F90)
   and 01364420, and the real title tables run into the real Rust owner, which
   creates real Vulkan buffers on the RTX device and is read back on the GPU.
   The 01356D80 cut and the 002F2734 retire cut run from synthetic frames with
   the exact registers of the cut (the real 01356D80 body needs guest TLS).

Usage: py -3.12 test_ps5_rawview_pool.py [--dll rawview_pool_fixture.dll] [--out DIR]
"""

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
import hashlib
import json
import os
import random
import struct
import subprocess
from pathlib import Path

import installers.prim.attach_ps5_rawview_pool as mod
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.prim.test_ps5_prim_misc import Elf, Image

ROOT = _SV_ROOT
PE = mod._pe
DEPS = Path(os.environ.get('SKYLINEVICE_FIXTURE_DEPS') or ROOT / 'target/arena-host/release/deps')
SRC = ROOT / 'crates/skylinevice-arena-host/src'
STAGES = ('ps5-boot-current',)


# ------------------------------------------------------------------ preflight

def preflight(elf, images):
    checked = 0
    for va, raw in mod.WINDOWS + mod.ANCHORS + mod.TABLES:
        want = bytes.fromhex(raw)
        assert elf.read(va, len(want)) == want, f'ELF differs at {va:#x}'
        for name, image in images.items():
            assert image.read(PE(va), len(want)) == want, f'{name} PE differs at {va:#x}'
        checked += 1
    for lo, hi, digest in mod.BODIES:
        body = elf.read(lo, hi - lo)
        assert hashlib.sha256(body).hexdigest()[:16] == digest, f'body hash {lo:#x}'
        for name, image in images.items():
            assert image.read(PE(lo), hi - lo) == body, f'{name} PE body differs at {lo:#x}'
        checked += 1
    lo, hi, digest = mod.MASKED_BODY
    body = elf.read(lo, hi - lo)
    assert hashlib.sha256(mod.masked_body(body)).hexdigest()[:16] == digest
    for name, image in images.items():
        assert mod.masked_body(image.read(PE(lo), hi - lo)) == mod.masked_body(body), f'{name} PE 01356D80 differs'
    checked += 1
    return checked


def install(read_bytes):
    code, imports, patches = bytearray(), {}, {}

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        patches[rva] = (target, bytes.fromhex(original))

    count = mod.install_rawview_pool(
        code, 0x10100000, lambda name: imports.setdefault(name, 0x10110000 + 8 * len(imports)),
        patch, read_bytes)
    assert count == len(patches) == 5  # w2-10: + 00AC4841 raw-root block
    return code, imports, patches


def check_installer(elf, baseline, stage):
    print(f'preflight: {preflight(elf, {"baseline": baseline, "stage": stage})} windows/anchors/tables/bodies '
          'identical in ELF, baseline PE and staged PE')
    assert len(mod.INT41_SITES) == 18
    for name, image in (('baseline', baseline), ('stage', stage)):
        code, imports, patches = install(image.read)
        assert set(imports) == {n for n in mod.EXPORTS if n != mod.IS_NATIVE}, imports
        assert set(patches) == {PE(va) for va, _ in mod.WINDOWS}
        print(f'installer on {name} PE: {len(patches)} cuts, {len(code)} thunk bytes')
    probes = [(va, range(len(bytes.fromhex(raw)))) for va, raw in mod.WINDOWS + mod.ANCHORS + mod.TABLES]
    probes += [(lo, range(0, hi - lo, 17)) for lo, hi, _ in mod.BODIES + (mod.MASKED_BODY,)]
    damaged_count = 0
    shim = {s + i - mod.MASKED_BODY[0] for s in mod.TLS_SITES for i in range(1, 9)}  # TLS shim payload bytes
    for va, deltas in probes:
        for delta in deltas:
            if va == mod.MASKED_BODY[0] and delta in shim:
                continue  # inside a TLS shim window: only the first byte (stock 64 / jmp e9) is pinned
            def damaged(rva, size, va=va, delta=delta):
                good = baseline.read(rva, size)
                at = PE(va) + delta - rva
                if 0 <= at < size:
                    good = good[:at] + bytes((good[at] ^ 1,)) + good[at + 1:]
                return good
            try:
                install(damaged)
            except ValueError:
                damaged_count += 1
                continue
            raise AssertionError(f'damaged byte accepted at {va:#x}+{delta}')
    print(f'installer rejects {damaged_count} damaged bytes (every window/anchor/table byte, sampled body bytes)')


# ------------------------------------------------------------------ Rust fixture

FIXTURE = r'''
#![cfg(all(windows, target_arch = "x86_64"))]
#![allow(dead_code, unused)]

mod vk_device {
    use anyhow::{Context, Result};
    use ash::{vk, Device, Entry, Instance};
    use std::sync::OnceLock;
    pub(crate) struct Dev { pub(crate) entry: Entry, pub(crate) instance: Instance, pub(crate) physical: vk::PhysicalDevice, pub(crate) device: Device }
    unsafe impl Sync for Dev {}
    unsafe impl Send for Dev {}
    pub(crate) static DEV: OnceLock<Dev> = OnceLock::new();
    pub(crate) fn dev() -> &'static Dev {
        DEV.get_or_init(|| unsafe {
            let entry = Entry::load().expect("vulkan loader");
            let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).expect("instance");
            let physical = instance.enumerate_physical_devices().expect("devices").into_iter()
                .find(|&d| instance.get_physical_device_properties(d).device_name_as_c_str().unwrap().to_string_lossy().contains("RTX 5080"))
                .expect("an RTX 5080");
            let family = instance.get_physical_device_queue_family_properties(physical).iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::TRANSFER)).unwrap() as u32;
            assert_eq!(family, 0);
            let device = instance.create_device(physical, &vk::DeviceCreateInfo::default().queue_create_infos(&[
                vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&[1.0])]), None).expect("device");
            Dev { entry, instance, physical, device }
        })
    }
    pub(crate) fn with_startup_device<T>(work: impl FnOnce(&Instance, vk::PhysicalDevice, &Device) -> Result<T>) -> Result<T> {
        let d = dev();
        work(&d.instance, d.physical, &d.device).context("fixture device")
    }
}

mod startup_reader_chokes {
    use ash::vk;
    use std::sync::Arc;
    pub(crate) type Lease = Arc<dyn Send + Sync>;
    pub(crate) enum NativeBinding {
        Buffer { owner: &'static str, buffer: vk::Buffer, offset: vk::DeviceSize, range: vk::DeviceSize,
                 shader_offset: u32, format: Option<vk::Format>, lease: Lease },
    }
}

#[path = @ATLAS@]
mod startup_font_atlas;
#[path = @FORMATS@]
mod vk_formats;
#[path = @MISC@]
mod startup_prim_misc;
#[path = @OWNER@]
mod startup_rawview_pool;

use ash::vk::{self, Handle};
use std::sync::Mutex;

/// out[0] buffer, [1] offset, [2] range, [3] vk format (0 none), [4] layout (1 structured, 2 raw, 3 typed), [5] generation.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_descriptor(image: usize, aux: usize, out: *mut u64) -> u32 {
    match startup_rawview_pool::live_descriptor(image, aux) {
        Ok(Some(d)) => {
            let layout = match d.layout {
                startup_prim_misc::Layout::Structured => 1,
                startup_prim_misc::Layout::Raw => 2,
                startup_prim_misc::Layout::Typed { .. } => 3,
            };
            let words = [d.buffer.map_or(0, |b| b.as_raw()), d.offset, d.range, d.format.map_or(0, |f| f.as_raw() as u64), layout, d.generation];
            unsafe { std::ptr::copy_nonoverlapping(words.as_ptr(), out, words.len()) };
            1
        }
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_read_back(buffer: u64, offset: u64, len: u64, out: *mut u8) -> u32 {
    let d = vk_device::dev();
    unsafe {
        let dev = &d.device;
        let staging = dev.create_buffer(&vk::BufferCreateInfo::default().size(len).usage(vk::BufferUsageFlags::TRANSFER_DST), None).unwrap();
        let req = dev.get_buffer_memory_requirements(staging);
        let props = d.instance.get_physical_device_memory_properties(d.physical);
        let want = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let index = (0..props.memory_type_count).find(|&i| req.memory_type_bits & (1 << i) != 0 && props.memory_types[i as usize].property_flags.contains(want)).unwrap();
        let memory = dev.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None).unwrap();
        dev.bind_buffer_memory(staging, memory, 0).unwrap();
        let queue = dev.get_device_queue(0, 0);
        let pool = dev.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(0), None).unwrap();
        let cmd = dev.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(1)).unwrap()[0];
        dev.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default()).unwrap();
        dev.cmd_copy_buffer(cmd, vk::Buffer::from_raw(buffer), staging, &[vk::BufferCopy::default().src_offset(offset).size(len)]);
        dev.end_command_buffer(cmd).unwrap();
        let fence = dev.create_fence(&vk::FenceCreateInfo::default(), None).unwrap();
        let cmds = [cmd];
        dev.queue_submit(queue, &[vk::SubmitInfo::default().command_buffers(&cmds)], fence).unwrap();
        dev.wait_for_fences(&[fence], true, u64::MAX).unwrap();
        let mapped = dev.map_memory(memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).unwrap();
        std::ptr::copy_nonoverlapping(mapped.cast::<u8>(), out, len as usize);
        dev.unmap_memory(memory);
        dev.destroy_fence(fence, None);
        dev.destroy_command_pool(pool, None);
        dev.destroy_buffer(staging, None);
        dev.free_memory(memory, None);
    }
    1
}

static LEASES: Mutex<Vec<(usize, usize, startup_reader_chokes::NativeBinding)>> = Mutex::new(Vec::new());

/// Reader-choke resolver; out: [0] buffer, [1] offset, [2] range, [3] shader_offset, [4] format. The lease is held.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_resolve(image: usize, aux: usize, out: *mut u64) -> u32 {
    match startup_rawview_pool::reader_resolver(image, aux) {
        Some(binding) => {
            let startup_reader_chokes::NativeBinding::Buffer { buffer, offset, range, shader_offset, format, .. } = &binding;
            let words = [buffer.as_raw(), *offset, *range, u64::from(*shader_offset), format.map_or(0, |f| f.as_raw() as u64)];
            unsafe { std::ptr::copy_nonoverlapping(words.as_ptr(), out, words.len()) };
            LEASES.lock().unwrap().push((image, aux, binding));
            1
        }
        None => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_drop_leases(image: usize, aux: usize) -> u32 {
    let mut all = LEASES.lock().unwrap();
    let before = all.len();
    all.retain(|(i, a, _)| !(*i == image && *a == aux));
    (before - all.len()) as u32
}

/// Texel view handle of a typed alias (0 when refused).
#[unsafe(no_mangle)]
pub extern "C" fn fixture_texel(image: usize, aux: usize) -> u64 {
    let d = vk_device::dev();
    let gpu = startup_prim_misc::Gpu { instance: &d.instance, physical: d.physical, device: &d.device };
    startup_rawview_pool::texel_view(&gpu, image, aux).ok().flatten().map_or(0, |v| v.as_raw())
}

/// Existing per-callsite owner: bind `aux` through prim_misc first (precedence test).
#[unsafe(no_mangle)]
pub extern "C" fn fixture_misc_bind(image: usize, aux: usize, obj: usize, range: *const u32) -> u32 {
    unsafe { startup_prim_misc::skylinevice_prim_misc_bind_view(image as *const u8, aux as *const u8, obj as *const u8, range) }
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_misc_live(image: usize, aux: usize) -> u32 {
    startup_prim_misc::live_descriptor(image, aux).ok().flatten().map_or(0, |_| 1)
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_refresh(image: usize, obj: usize) -> u32 {
    unsafe { startup_rawview_pool::refresh(image, obj as *const u8) }.map_or(9, |b| u32::from(b))
}

/// [0] minStorageBufferOffsetAlignment, [1] maxStorageBufferRange, [2] nonCoherentAtomSize, [3] maxTexelBufferElements.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_limits(out: *mut u64) {
    let d = vk_device::dev();
    let l = unsafe { d.instance.get_physical_device_properties(d.physical) }.limits;
    let w = [l.min_storage_buffer_offset_alignment, u64::from(l.max_storage_buffer_range), l.non_coherent_atom_size, u64::from(l.max_texel_buffer_elements)];
    unsafe { std::ptr::copy_nonoverlapping(w.as_ptr(), out, 4) };
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_is_native(image: usize, aux: usize) -> u32 {
    startup_rawview_pool::skylinevice_rawview_pool_is_native(image as *const u8, aux as *const u8)
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_live_views(image: usize) -> u32 {
    startup_rawview_pool::with_owner(image, |o| Ok(o.live_views() as u32)).ok().flatten().unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_device_name(out: *mut u8, cap: usize) -> usize {
    let d = vk_device::dev();
    let props = unsafe { d.instance.get_physical_device_properties(d.physical) };
    let name = props.device_name_as_c_str().unwrap().to_bytes();
    let n = name.len().min(cap);
    unsafe { std::ptr::copy_nonoverlapping(name.as_ptr(), out, n) };
    n
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_retire_device() -> u32 {
    let d = vk_device::dev();
    u32::from(startup_rawview_pool::retire_device(&d.device))
}
'''


def build_dll(out):
    out.mkdir(parents=True, exist_ok=True)
    deps = {p: next(DEPS.glob(p)) for p in ('libash-1a73d902eb6b27d5.rlib', 'libanyhow-f75d33db06c286de.rlib')}
    text = (FIXTURE.replace('@ATLAS@', json.dumps((SRC / 'ui/startup_font_atlas.rs').as_posix()))
            .replace('@FORMATS@', json.dumps((ROOT / 'crates/sv-vkcore/src/vk_formats.rs').as_posix()))
            .replace('@MISC@', json.dumps((SRC / 'prim/startup_prim_misc.rs').as_posix()))
            .replace('@OWNER@', json.dumps((SRC / 'prim/startup_rawview_pool.rs').as_posix())))
    source = out / 'rawview_pool_fixture.rs'
    source.write_text(text, encoding='utf-8')
    subprocess.run(['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
                    '--crate-name', 'rawview_pool_fixture', str(source),
                    '--extern', f'ash={deps["libash-1a73d902eb6b27d5.rlib"]}',
                    '--extern', f'anyhow={deps["libanyhow-f75d33db06c286de.rlib"]}',
                    '-L', f'dependency={DEPS}', '--out-dir', str(out)], check=True)
    # The pure-logic unit tests of the owner (whole-root arithmetic, storage range alignment).
    subprocess.run(['rustc', '--edition', '2024', '--test', '-C', 'opt-level=1',
                    '--crate-name', 'rawview_pool_unit', str(source),
                    '--extern', f'ash={deps["libash-1a73d902eb6b27d5.rlib"]}',
                    '--extern', f'anyhow={deps["libanyhow-f75d33db06c286de.rlib"]}',
                    '-L', f'dependency={DEPS}', '-o', str(out / 'rawview_pool_unit.exe')], check=True,
                   env={**os.environ, 'CARGO_MANIFEST_DIR': str(SRC.parent)})  # prim_misc tests read it
    result = subprocess.run([str(out / 'rawview_pool_unit.exe'), 'startup_rawview_pool', '--test-threads=1'],
                            capture_output=True, text=True, check=True)
    print([l for l in result.stdout.splitlines() if l.startswith('test ') or 'test result' in l])
    return out / 'rawview_pool_fixture.dll'


# ------------------------------------------------------------------ guest harness

def run(elf, baseline, stage, dll_path):
    check_installer(elf, baseline, stage)
    code, imports, patches = install(baseline.read)

    dll = C.WinDLL(str(dll_path))
    kernel = C.WinDLL('kernel32', use_last_error=True)
    va_alloc = kernel.VirtualAlloc
    va_alloc.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong)
    va_alloc.restype = C.c_void_p
    base = va_alloc(None, 0x11800000, 0x2000, 0x40)
    assert base, C.WinError(C.get_last_error())

    def commit(rva, size):
        lo, hi = rva & -0x1000, (rva + size + 0xfff) & -0x1000
        assert va_alloc(base + lo, hi - lo, 0x1000, 0x40), C.WinError(C.get_last_error())

    def put(rva, body):
        body = bytes.fromhex(body) if isinstance(body, str) else bytes(body)
        commit(rva, len(body))
        C.memmove(base + rva, body, len(body))

    def mem(rva, fmt='<Q'):
        return struct.unpack(fmt, C.string_at(base + rva, struct.calcsize(fmt)))

    def setq(rva, value):
        put(rva, struct.pack('<Q', value))

    # --- the synthetic image: real retail bodies, tables and thunks ---------------------
    def copy_elf(lo, hi):
        put(PE(lo), elf.read(lo, hi - lo))

    for lo, hi in ((0x01356D80, 0x01357CEC), (0x01357CF0, 0x01358319), (0x01375960, 0x01375ADD),
                   (0x01342F90, 0x01343389), (0x01364420, 0x01364568)):
        copy_elf(lo, hi)
    copy_elf(0x002F2734, 0x002F273D)  # the retire window inside the shared destructor 02F2630
    for va, n in ((0x09D4EA00, 0x800), (0x09EC51A0, 0xB7 * 8), (0x09EC5760, 0x3D * 10), (0x09E8DC40, 0x7F * 4)):
        copy_elf(va, va + n)
    scene, iat_base = 0x10100000, 0x10110000
    canary, heap = 0x10132300, 0x10140000
    commit(PE(0x0E3BEC00), 0x1000)  # legacy pool cells, zero == uninitialised (head == capacity == 0)
    setq(PE(0x0A3E9FA8), base + canary)
    setq(canary, 0x1122334455667788)

    put(scene, code)
    for name, rva in imports.items():
        setq(rva, C.cast(getattr(dll, name.decode()), C.c_void_p).value)
    originals = {}
    for addr, (target, raw) in patches.items():
        originals[addr] = mem(addr, f'<{len(raw)}s')[0]
        assert originals[addr] == raw, f'image differs at {addr:#x}'
        put(addr, b'\xe9' + struct.pack('<i', target - addr - 5) + b'\x90' * (len(raw) - 5))
    ends = sorted(addr for addr, _ in patches.values()) + [scene + len(code)]
    reject = {a: e - 2 for a, e in zip(ends, ends[1:])}  # each thunk ends with `ud2`
    thunk_of = {site: target for site, (target, _) in patches.items()}

    # Continuation stubs for the synthetic frames: record the live registers, return 0xBEEF.
    rec_cell = 0x10132800
    regs = (('rbx', '48891d'), ('rcx', '48890d'), ('r11', '4c891d'), ('r12', '4c8925'),
            ('r13', '4c892d'), ('r14', '4c8935'), ('r15', '4c893d'), ('rbp', '48892d'))

    def record_stub(rva):
        stub = bytearray()
        for i, (_, op) in enumerate(regs):
            stub += bytes.fromhex(op) + struct.pack('<i', rec_cell + 8 * i - (rva + len(stub) + 7))
        stub += bytes.fromhex('b8efbe0000c3')
        put(rva, stub)

    record_stub(PE(0x0135723B))  # cut B served continuation
    put(PE(0x002F273D), 'b8efbe0000c3')  # retire cut continues into the guest destructor tail

    # --- guest-callable runner -----------------------------------------------------------
    entry, rspcell = 0x10133000, 0x10132500
    argregs = ('48bf', '48be', '48ba', '48b9', '49b8', '49b9')
    setq(rspcell, 0)

    def call_sysv(rva, ints=(), preload=''):
        t = _Thunk(entry)
        t.raw('5657535541544155415641574883ec28')
        t.raw('48b8' + struct.pack('<Q', base + rspcell).hex() + '488920')
        t.raw(preload)
        for opcode, word in zip(argregs, ints):
            t.raw(opcode + struct.pack('<Q', word & (2**64 - 1)).hex())
        t.rel('e8', rva)
        epilogue = len(t.code)
        t.raw('48b9' + struct.pack('<Q', base + rspcell).hex() + '488b21')
        t.raw('4883c428415f415e415d415c5d5b5f5ec3')
        put(entry, t.code)
        return base + entry + epilogue

    def movreg(reg, value):
        op = {'rax': '48b8', 'rbx': '48bb', 'rcx': '48b9', 'rbp': '48bd', 'r11': '49bb', 'r12': '49bc',
              'r13': '49bd', 'r14': '49be', 'r15': '49bf'}[reg]
        return op + struct.pack('<Q', value & (2**64 - 1)).hex()

    kinds = {'caught': []}
    trap_ty = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    add_handler, remove_handler = kernel.AddVectoredExceptionHandler, kernel.RemoveVectoredExceptionHandler
    add_handler.argtypes, add_handler.restype = (C.c_ulong, trap_ty), C.c_void_p
    remove_handler.argtypes = (C.c_void_p,)
    expect = {'pc': None, 'landing': 0}

    @trap_ty
    def handler(p):
        record, context = p[:2]
        code_ = C.c_uint32.from_address(record).value
        pc = C.c_uint64.from_address(context + 0xf8)
        if expect['pc'] is None or pc.value != expect['pc'] or code_ not in (0xc0000005, 0xc000001d):
            if code_ in (0xc0000005, 0xc000001d, 0xc0000096):
                print(f'unexpected exception {code_:#x} at base+{pc.value - base:#x} '
                      f'(ELF {pc.value - base - 0x10000:#x}); expected base+{(expect["pc"] or base) - base:#x}; '
                      f'rsp={C.c_uint64.from_address(context + 0x98).value:#x} rsp0={mem(rspcell)[0]:#x} '
                      f'info={C.c_uint64.from_address(record + 0x30).value:#x}', flush=True)
            return 0
        kinds['caught'].append((pc.value, code_))
        C.c_uint64.from_address(context + 0x78).value = 0xdead
        pc.value = expect['landing']
        return -1

    token = add_handler(1, handler)
    assert token

    def invoke(rva, ints=(), preload='', trap=None):
        """Run a guest function; with `trap` the exact faulting PC must be hit."""
        expect['landing'] = call_sysv(rva, ints, preload)
        expect['pc'] = None if trap is None else base + trap
        before = len(kinds['caught'])
        result = C.CFUNCTYPE(C.c_uint64)(base + entry)()
        if trap is None:
            assert len(kinds['caught']) == before, kinds
        else:
            assert result == 0xdead and len(kinds['caught']) == before + 1, (hex(result), kinds)
        expect['pc'] = None
        return result

    image = base
    descriptor = dll.fixture_descriptor
    descriptor.argtypes = (C.c_size_t, C.c_size_t, C.POINTER(C.c_uint64))
    read_back = dll.fixture_read_back
    read_back.argtypes = (C.c_uint64, C.c_uint64, C.c_uint64, C.c_void_p)
    resolve = dll.fixture_resolve
    resolve.argtypes = (C.c_size_t, C.c_size_t, C.POINTER(C.c_uint64))
    dll.fixture_drop_leases.argtypes = (C.c_size_t, C.c_size_t)
    dll.fixture_texel.argtypes = (C.c_size_t, C.c_size_t)
    dll.fixture_texel.restype = C.c_uint64
    dll.fixture_live_views.argtypes = (C.c_size_t,)
    dll.fixture_misc_bind.argtypes = (C.c_size_t, C.c_size_t, C.c_size_t, C.c_void_p)
    dll.fixture_misc_live.argtypes = (C.c_size_t, C.c_size_t)
    dll.fixture_refresh.argtypes = (C.c_size_t, C.c_size_t)
    dll.fixture_limits.argtypes = (C.POINTER(C.c_uint64),)
    is_native = dll.fixture_is_native
    is_native.argtypes = (C.c_size_t, C.c_size_t)

    def describe(aux):
        out = (C.c_uint64 * 6)()
        if not descriptor(image, aux, out):
            return None
        return dict(buffer=out[0], offset=out[1], range=out[2], format=out[3], layout=out[4], generation=out[5])

    def gpu_bytes(d, n=None, at=0):
        n = d['range'] - at if n is None else n
        buf = C.create_string_buffer(n)
        assert read_back(d['buffer'], d['offset'] + at, n, buf) == 1
        return buf.raw

    limits = (C.c_uint64 * 4)()
    dll.fixture_limits(limits)
    name = C.create_string_buffer(256)
    n = dll.fixture_device_name(name, 255)
    print('Vulkan device:', name.raw[:n].decode(), 'limits', [hex(v) for v in limits])
    assert b'RTX 5080' in name.raw[:n]
    min_align, max_range, atom = limits[0], limits[1], limits[2]

    arena = {'cur': heap}

    def scratch(size, fill=None):
        arena['cur'] = (arena['cur'] + 0xff) & ~0xff
        rva = arena['cur']
        arena['cur'] += size
        put(rva, bytes(fill) if fill is not None else b'\0' * size)
        return rva

    A = 0x7000_0000  # relocation source space of the synthetic resource segment

    def root_blob(count, stride, kind, data, *, with_aux=True, cold=True):
        """A serialized root + aux + data in `A` space, rebased by the real 01357CF0 body."""
        r_root, r_aux, r_data, r_tab = scratch(0x80), scratch(0x40), scratch(max(len(data), 0x40)), scratch(0x40)
        if not cold:
            put(r_aux + 0x18, struct.pack('<Q', 0xdeadbeef))
        put(r_data, data)
        put(r_root + 8, struct.pack('<I', count))
        put(r_root + 0xC, struct.pack('<H', stride))
        put(r_root + 0xE, struct.pack('<H', 0))  # no transient-registry record
        put(r_root + 0x10, struct.pack('<H', kind << 7))
        put(r_root + 0x18, struct.pack('<Q', A + 0x1000 if data else 0))
        put(r_root + 0x28, struct.pack('<Q', A + 0x2000 if with_aux else 0))
        # one relocation entry [A, B, size] mapping A+0x1000 -> data and A+0x2000 -> aux
        tab_ent = scratch(0x18 * 2)
        put(r_tab, struct.pack('<BB', 2, 0) + b'\0' * 14)
        put(r_tab + 0x10, struct.pack('<QQQ', A + 0x1000, base + r_data, 0x1000) +
            struct.pack('<QQQ', A + 0x2000, base + r_aux, 0x40))
        cell = scratch(8)
        put(cell, struct.pack('<Q', base + r_tab))
        return dict(root=r_root, aux=r_aux, data=r_data, cell=cell)

    def rearm(blob):
        """Serialized state again (A-space pointers, cold aux), as a re-loaded resource."""
        put(blob['root'] + 0x18, struct.pack('<Q', A + 0x1000))
        put(blob['root'] + 0x28, struct.pack('<Q', A + 0x2000))
        put(blob['aux'], b'\0' * 0x40)

    def place(blob, trap=None):
        return invoke(PE(0x01357CF0), (base + blob['root'], base + blob['cell']), trap=trap)

    cases = 0
    try:
        # ---- P1: raw kind 0x27, 64 x 4 bytes ----------------------------------------------
        data = bytes((i * 7 + 3) & 0xff for i in range(256))
        b1 = root_blob(64, 4, 0x27, data)
        place(b1)
        aux1 = base + b1['aux']
        assert mem(b1['root'] + 0x28) == (aux1,) and mem(b1['root'] + 0x18) == (base + b1['data'],), 'CPU rebase stays stock'
        assert mem(b1['aux'] + 0x18) == (0,), 'descriptor slot stays null'
        assert mem(b1['aux']) == (image + 0x10000 + mod_vtable(),), 'aux vtable published by stock'
        d1 = describe(aux1)
        assert d1 and d1['layout'] == 2 and d1['range'] == 256 and d1['offset'] == 0 and d1['format'] == 0
        assert gpu_bytes(d1) == data, 'GPU readback differs from the engine payload'
        assert is_native(image, aux1) == 1 and is_native(image, aux1 + 0x100) == 0
        print('P1 01357CF0 raw 0x27: native alias, 256 bytes read back on the GPU; aux+0x18 null; rebase stock')
        cases += 1

        # ---- P2: structured kind 0x2C, 16 x 16 ---------------------------------------------
        data2 = bytes((i * 13 + 1) & 0xff for i in range(256))
        b2 = root_blob(16, 16, 0x2c, data2)
        place(b2)
        d2 = describe(base + b2['aux'])
        assert d2 and d2['layout'] == 1 and d2['range'] == 256 and gpu_bytes(d2) == data2
        assert dll.fixture_texel(image, base + b2['aux']) == 0, 'structured alias has no texel view'
        print('P2 structured 0x2C: native alias, readback ok')
        cases += 1

        # ---- P3: typed R32_UINT (kind 0x2A), title tables through the real leaves ----------
        data3 = bytes(range(32))
        b3 = root_blob(8, 4, 0x2a, data3)
        place(b3)
        aux3 = base + b3['aux']
        d3 = describe(aux3)
        assert d3 and d3['layout'] == 3 and d3['format'] == 98 and d3['range'] == 32  # VK_FORMAT_R32_UINT
        assert gpu_bytes(d3) == data3
        texel = dll.fixture_texel(image, aux3)
        assert texel != 0, 'R32_UINT reports UNIFORM_TEXEL_BUFFER on the RTX 5080'
        assert dll.fixture_texel(image, aux3) == texel, 'texel view is cached'
        print('P3 typed R32_UINT: format 98, readback ok, texel view created after the feature query')
        cases += 1

        # ---- reader choke binding: aligned storage range -----------------------------------
        out = (C.c_uint64 * 5)()
        assert resolve(image, aux3, out) == 1
        assert out[0] == d3['buffer'] and out[1] + out[3] == d3['offset'] and out[1] % min_align == 0
        assert out[2] == d3['range'] + out[3] and out[4] == 98
        assert resolve(image, aux1 + 0x100, out) == 0
        # a leased alias refuses retirement (GPU last use is the lease), and returns after the drop
        assert dll.fixture_drop_leases(image, aux3) == 1
        print("P3 reader resolver: offset/range/shader_offset", [hex(int(v)) for v in out[1:4]], '(offset aligned to', min_align, ')')
        cases += 1

        # ---- P4: large raw alias is a storage-buffer range ----------------------------------
        big_n = 4 * 1024 * 1024
        big = random.Random(7).randbytes(big_n * 4)
        b4 = root_blob(big_n, 4, 0x27, big)
        place(b4)
        d4 = describe(base + b4['aux'])
        assert d4 and d4['layout'] == 2 and d4['range'] == len(big) <= max_range
        assert gpu_bytes(d4, 4096, len(big) - 4096) == big[-4096:] and gpu_bytes(d4, 4096) == big[:4096]
        assert dll.fixture_texel(image, base + b4['aux']) == 0, 'raw/large aliases never become texel views'
        print('P4 16 MiB raw alias: storage-buffer range, head/tail readback ok, no texel view')
        cases += 1

        # ---- P5: re-placement replaces the alias; refresh re-copies the CPU data -------------
        old_gen = d1['generation']
        data1b = bytes((i * 3 + 9) & 0xff for i in range(256))
        put(b1['data'], data1b)
        assert dll.fixture_refresh(image, base + b1['root']) == 1
        assert gpu_bytes(describe(aux1)) == data1b, 'refresh re-copies the engine data'
        rearm(b1)
        place(b1)  # the resource is loaded and placed again (stock rewrites the aux record)
        d1b = describe(aux1)
        assert d1b and d1b['generation'] > old_gen and gpu_bytes(d1b) == data1b
        print('P5 re-placement: alias generation replaced, refresh re-copies')
        cases += 1

        # ---- P6: empty root gets no alias ----------------------------------------------------
        b6 = root_blob(0, 16, 0x2c, b'')
        place(b6)
        assert describe(base + b6['aux']) is None and mem(b6['aux'] + 0x18) == (0,)
        print('P6 empty root: no alias, slot null, stock continues')
        cases += 1

        # ---- P7: stock validation failure takes the original INT 41 (01358007) ---------------
        before = dll.fixture_live_views(image)
        b7 = root_blob(8, 4, 0x30, bytes(32))  # engine code 0x30 has no buffer-view route
        place(b7, trap=PE(0x01358007))
        assert describe(base + b7['aux']) is None and dll.fixture_live_views(image) == before
        print('P7 unmapped format: stock failure INT 41 at 01358007, no alias')
        cases += 1

        # ---- P8: precedence and unclaimed callers replay stock --------------------------------
        b8 = root_blob(8, 4, 0x2a, bytes(32), cold=False)  # non-cold slot: not ours
        place(b8, trap=PE(0x0135830F))  # stock pops the empty legacy pool -> its INT 41
        assert describe(base + b8['aux']) is None
        b9 = root_blob(8, 4, 0x27, bytes(32))
        # misc owns this aux first (existing per-callsite arm keeps precedence)
        put(b9['aux'], struct.pack('<Q', image + 0x10000 + mod_vtable()))
        put(b9['aux'] + 8, struct.pack('<Q', base + b9['root']))
        put(b9['aux'] + 0x10, b'\x14')
        put(b9['root'] + 0x18, struct.pack('<Q', base + b9['data']))
        put(b9['root'] + 0x28, struct.pack('<Q', base + b9['aux']))
        rng = (C.c_uint32 * 3)(0, 8, 0)
        assert dll.fixture_misc_bind(image, base + b9['aux'], base + b9['root'], rng) == 1
        assert dll.fixture_misc_live(image, base + b9['aux']) == 1
        rearm(b9)  # the stock fix-up rebases again; the misc alias stays registered
        place(b9, trap=PE(0x0135830F))
        assert describe(base + b9['aux']) is None and dll.fixture_misc_live(image, base + b9['aux']) == 1
        print('P8 non-cold slot and a prim_misc-owned aux replay stock (pool INT 41 at 0135830F)')
        cases += 1

        # ---- P9: native failure -> focused stop (UD2): view larger than the object -----------
        b10 = root_blob(8, 2, 0x2a, bytes(16))  # R32_UINT elements over a 2-byte stride root
        place(b10, trap=reject[thunk_of[PE(0x01357E72)]])
        assert describe(base + b10['aux']) is None
        print('P9 unexpressible view: focused UD2, never fabricated success')
        cases += 1

        # ---- P10: an unmapped CPU data pointer stops focused instead of faulting inside Rust -----
        b11 = root_blob(8, 4, 0x27, bytes(32))
        tab_cell = mem(b11['cell'])[0] - base
        put(tab_cell + 0x18, struct.pack('<Q', base + 0x11400000))  # B of the data entry: reserved, not committed
        place(b11, trap=reject[thunk_of[PE(0x01357E72)]])
        assert describe(base + b11['aux']) is None and mem(b11['aux'] + 0x18) == (0,)
        print('P10 unmapped CPU data: focused UD2 (no access violation inside the owner)')
        cases += 1

        # ---- I1/I2: 01375960 index view, real stock body behind the entry cut -----------------
        def index_obj(count, stride, data, cold=True):
            o, a, dat, rng_ = scratch(0x80), scratch(0x40), scratch(max(len(data), 0x40), data), scratch(16)
            put(o + 8, struct.pack('<I', count))
            put(o + 0xC, struct.pack('<H', stride))
            put(o + 0x18, struct.pack('<Q', base + dat))
            if not cold:
                put(a + 0x18, struct.pack('<Q', 1))
            return o, a, rng_

        idata = bytes((i * 5 + 2) & 0xff for i in range(128))
        o, a, rng_ = index_obj(32, 4, idata)
        put(rng_, struct.pack('<II', 2, 5))
        invoke(PE(0x01375960), (base + a, base + o, base + rng_))
        di = describe(base + a)
        assert di and di['range'] == 20 and di['offset'] == 8 and gpu_bytes(di) == idata[8:28]
        assert mem(a + 0x18) == (0,)
        out = (C.c_uint64 * 5)()
        assert resolve(image, base + a, out) == 1 and out[1] % min_align == 0 and out[3] == di['offset'] % min_align
        assert out[1] + out[3] == di['offset'] and out[2] == di['range'] + out[3]
        assert dll.fixture_drop_leases(image, base + a) == 1
        print('I1 01375960 index (stride 4): native alias offset 8, 20 bytes read back; resolver range',
              [hex(int(v)) for v in out[:4]])
        o2, a2, rng2 = index_obj(16, 2, idata[:32])
        put(rng2, struct.pack('<II', 0, 16))
        invoke(PE(0x01375960), (base + a2, base + o2, base + rng2))
        di2 = describe(base + a2)
        assert di2 and di2['range'] == 32 and gpu_bytes(di2) == idata[:32]
        # range beyond the object: the port cannot express it -> stock body, its pool INT 41
        o3, a3, rng3 = index_obj(4, 4, bytes(16))
        put(rng3, struct.pack('<II', 2, 8))
        invoke(PE(0x01375960), (base + a3, base + o3, base + rng3), trap=PE(0x01375AD4))
        o4, a4, rng4 = index_obj(4, 4, bytes(16), cold=False)
        put(rng4, struct.pack('<II', 0, 4))
        invoke(PE(0x01375960), (base + a4, base + o4, base + rng4), trap=PE(0x01375AD4))
        assert describe(base + a3) is None and describe(base + a4) is None
        print('I2 stride 2 index; out-of-range and non-cold callers replay the stock body (INT 41 at 01375AD4)')
        cases += 2

        # ---- B1..B3: 01356D80 cut from a synthetic frame with the exact registers of the cut ----
        def array_root(count, stride, kind, data, cold=True):
            r, a, dat = scratch(0x80), scratch(0x40), scratch(max(len(data), 0x40), data)
            put(r + 8, struct.pack('<I', count))
            put(r + 0xC, struct.pack('<H', stride))
            put(r + 0xE, b'\0\0')
            put(r + 0x10, struct.pack('<H', kind << 7))
            put(r + 0x18, struct.pack('<Q', base + dat))
            put(r + 0x28, struct.pack('<Q', base + a))
            put(a, struct.pack('<Q', image + 0x10000 + mod_vtable()))
            put(a + 8, struct.pack('<Q', base + r))
            put(a + 0x10, b'\x14')
            if not cold:
                put(a + 0x18, struct.pack('<Q', 1))
            return r, a

        sent = {'rbx': 0x1111, 'r11': 0x2222, 'r12': 0x3333, 'r14': 0x4444, 'r15': 0x5555}
        frame = scratch(0x400)

        def cut_b(r, a, trap=None):
            pre = ''.join(movreg(k, v) for k, v in sent.items()) + movreg('r13', base + r) + movreg('rcx', base + a) \
                + movreg('rbp', base + frame + 0x300)
            put(rec_cell, b'\0' * 64)
            res = invoke(PE(0x0135712D), (), preload=pre, trap=trap)
            return res

        adata = bytes((i * 11 + 5) & 0xff for i in range(128))
        r, a = array_root(16, 8, 0x2a, adata)  # typed kind, but 01356D80 always encodes a raw byte view
        assert cut_b(r, a) == 0xbeef
        got = struct.unpack('<8Q', C.string_at(base + rec_cell, 64))
        want = [sent['rbx'], base + a, sent['r11'], sent['r12'], base + r, sent['r14'], sent['r15']]
        assert list(got[:7]) == want, [hex(x) for x in got]
        da = describe(base + a)
        assert da and da['layout'] == 2 and da['range'] == 128 and gpu_bytes(da) == adata and mem(a + 0x18) == (0,)
        print('B1 01356D80 cut: raw byte alias over count*stride, live registers preserved, continues at 0135723B')
        cases += 1
        r, a = array_root(0, 8, 0x2a, b'')
        assert cut_b(r, a) == 0xbeef and describe(base + a) is None
        r, a = array_root(4, 8, 0x2a, bytes(32), cold=False)
        cut_b(r, a, trap=PE(0x01357C38))  # stock block pops the empty pool -> its INT 41
        assert describe(base + a) is None
        print('B2 empty root: no alias; non-cold aux replays the stock block (INT 41 at 01357C38)')
        cases += 2

        # ---- R1: retire cut in the shared destructor 02F2630 ----------------------------------
        retire_rva = PE(0x002F2734)
        def pre(aux):
            shell_ = scratch(0x40)
            put(shell_ + 0x28, struct.pack('<Q', aux))
            return movreg('r13', aux) + movreg('rbx', base + shell_)
        live = [x for x in (base + b1['aux'], base + b2['aux'], aux3, base + b4['aux'], base + a2) if describe(x)]
        assert len(live) == 5 and dll.fixture_live_views(image) >= 6
        assert dll.fixture_resolve(image, aux1, out) == 1  # a recorder lease on aux1
        invoke(retire_rva, (), preload=pre(aux1), trap=reject[thunk_of[retire_rva]])
        assert describe(aux1) is not None, 'leased alias stays live when retirement is refused'
        assert dll.fixture_drop_leases(image, aux1) == 1
        for x in live:
            sink = scratch(0x40)
            put(sink + 0x28, struct.pack('<Q', x))  # the shell's [rbx+28h] is the aux (replayed stock reads it)
            assert invoke(retire_rva, (), preload=movreg('r13', x) + movreg('rbx', base + sink)) == 0xbeef
            assert describe(x) is None
        foreign_rec = scratch(0x40, b'\x55' * 0x40)
        shell = scratch(0x40)
        put(shell + 0x28, struct.pack('<Q', base + foreign_rec))
        assert invoke(retire_rva, (), preload=movreg('r13', base + foreign_rec) + movreg('rbx', base + shell)) == 0xbeef
        assert dll.fixture_misc_live(image, base + b9['aux']) == 1, 'a foreign alias is untouched by the retire cut'
        print('R1 retire: leased alias refused (UD2), aliases retired, foreign aux replays stock')
        cases += 1

        # device teardown destroys the texel views
        place(root_blob(8, 4, 0x2a, bytes(32)))
        assert dll.fixture_retire_device() == 1 and dll.fixture_retire_device() == 0
        print(f'all {cases} raw-view pool fixture groups passed on:', name.raw[:n].decode())
    finally:
        remove_handler(token)


def mod_vtable():
    return 0x0A398DE0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dll', type=Path, default=None)
    parser.add_argument('--out', type=Path, default=ROOT / 'target/wk-rawviewpool')
    parser.add_argument('--elf', type=Path, default=ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('--baseline', type=Path, default=ROOT / 'target' / STAGES[0] / 'retail.exe')
    parser.add_argument('--stage', type=Path, default=ROOT / 'target' / STAGES[-1] / 'retail.exe')
    args = parser.parse_args()
    os.environ.setdefault('VK_LOADER_LAYERS_DISABLE', '~implicit~')
    dll = args.dll or build_dll(args.out)
    run(Elf(args.elf), Image(args.baseline), Image(args.stage), dll.resolve())


if __name__ == '__main__':
    main()
