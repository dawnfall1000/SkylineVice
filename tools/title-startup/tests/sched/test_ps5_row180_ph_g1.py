"""Verify post-hair G1 bytes against ELF and both PEs; run the native Vulkan owner."""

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
import json
import mmap
import os
from pathlib import Path
import struct
import subprocess

import installers.sched.attach_ps5_row180_ph_g1 as g1
from installers.sched.attach_ps5_row180_ph_g1_readers import _C23
g1._C23 = _C23

REPO = _SV_ROOT
SCENE = 0x20000000


def pe_reader(blob):
    start = struct.unpack_from("<I", blob, 0x3c)[0]
    count = struct.unpack_from("<H", blob, start + 6)[0]
    optional = struct.unpack_from("<H", blob, start + 20)[0]
    sections = [struct.unpack_from("<IIII", blob, start + 24 + optional + i * 40 + 8)
                for i in range(count)]

    def read(rva, size):
        for _, sec, raw_size, raw in sections:
            if sec <= rva and rva + size <= sec + raw_size:
                offset = raw + rva - sec
                return blob[offset:offset + size]
        raise ValueError(f"unmapped PE RVA {rva:08X}")

    return read


def elf_reader(blob):
    start = struct.unpack_from("<Q", blob, 32)[0]
    entsize, count = struct.unpack_from("<HH", blob, 54)
    loads = [struct.unpack_from("<IIQQQQQQ", blob, start + i * entsize)
             for i in range(count)]

    def read(rva, size):
        va = rva - 0x10000
        for tag, _, off, base, _, length, _, _ in loads:
            if tag == 1 and base <= va and va + size <= base + length:
                offset = off + va - base
                return blob[offset:offset + size]
        raise ValueError(f"unmapped ELF VA {va:08X}")

    return read


def preflight(out):
    files = (REPO / "_decomp/ps5-retail/eboot.elf",
             REPO / "target/ps5-boot-current/retail.exe",
             REPO / "target/ps5-boot-current/retail.exe")
    iat = lambda name: 0x30000000 + 8 * g1.EXPORTS.index(name)
    built, built23 = [], []
    for path, factory in zip(files, (elf_reader, pe_reader, pe_reader), strict=True):
        with path.open("rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as blob:
            read = factory(blob)
            result = g1._build(SCENE, iat, read, ("C01",))
            built.append(result)
            both = g1._build(SCENE, iat, read, ("C01", "C23"))
            built23.append(both)
            staged23 = []
            scene23 = bytearray()
            assert g1.install_row180_ph_g1(scene23, SCENE, iat, lambda *p: staged23.append(p),
                read, groups=("C01", "C23")) == len(both[0])
            assert (staged23, scene23) == both
            scene, staged_patches = bytearray(), []
            assert g1.install_row180_ph_g1(scene, SCENE, iat, lambda *_: None, read) == 0
            assert not scene
            assert g1.install_row180_ph_g1(scene, SCENE, iat,
                lambda *p: staged_patches.append(p), read, groups=("C01",)) == len(result[0])
            assert (staged_patches, scene) == result
            for group in ("C05",):
                try:
                    g1.install_row180_ph_g1(scene, SCENE, iat, lambda *_: None, read, groups=(group,))
                except ValueError as exc:
                    assert "missing native readers" in str(exc)
                else:
                    raise AssertionError(f"unsafe activation of {group}")
            print(f"{path.name} ({path.parent.name}): verified {len(result[0])} windows")
            if factory is not elf_reader:
                for site in (result[0][0][0], g1._pe(0x0628A9E0), g1._pe(0x000515E7)):
                    patched, frag = [], bytearray()
                    def corrupt(rva, n):
                        original = read(rva, n)
                        if rva <= site < rva + n:
                            i = site - rva
                            return original[:i] + bytes((original[i] ^ 0xff,)) + original[i+1:]
                        return original
                    try:
                        g1.install_row180_ph_g1(frag, SCENE, iat, lambda *p: patched.append(p),
                            corrupt, groups=("C01",))
                    except ValueError as exc:
                        assert "Unexpected" in str(exc)
                    else:
                        raise AssertionError("corrupt producer, replay or cache window accepted")
                    assert not frag and not patched
    assert built[0] == built[1] == built[2]
    assert built23[0] == built23[1] == built23[2]
    check_c23(built23[0], out)
    patches, code = built[0]
    ranges = sorted((rva - 0x10000, rva - 0x10000 + len(bytes.fromhex(stock)))
                    for rva, stock, _, _ in patches)
    assert len(patches) == 43
    assert all(left[1] <= right[0] for left, right in zip(ranges, ranges[1:]))
    assert all(op == b"\xe9" and SCENE <= entry < SCENE + len(code)
               for _, _, entry, op in patches)
    (out / "fixture-thunks.bin").write_bytes(code)
    (out / "patch-windows.json").write_text(json.dumps([
        dict(elf_start=f"{start:08X}", elf_end_exclusive=f"{end:08X}")
        for start, end in ranges], indent=2) + "\n")
    print(f"{len(code)} emitted bytes, no overlaps, corrupt bytes and missing readers refused", flush=True)
    execute_x64(patches, code, iat)
    execute_c23(*built23[0], iat)


C23_SITES = (0x0023CC3F, 0x0023CCD6, 0x0092545B, 0x009254CC, 0x0092557B, 0x009255E5,
             0x06405B51, 0x06405B80)


def check_c23(result, out):
    """C23 adds 20 disjoint windows: 4 producer, 4 teardown, 4 nonempty guards, 8 readers."""
    patches, code = result
    ranges = sorted((rva - 0x10000, rva - 0x10000 + len(bytes.fromhex(stock)))
                    for rva, stock, _, _ in patches)
    assert len(patches) == 43 + 20, len(patches)
    assert all(left[1] <= right[0] for left, right in zip(ranges, ranges[1:]))
    sites = {rva - 0x10000 for rva, *_ in patches}
    assert set(C23_SITES) <= sites
    for site in (0x064D812B, 0x064D815E, 0x064D8197, 0x064D81BB, 0x064E8764, 0x064E87B7,
                 0x064E8806, 0x064E8812, 0x06F6F859, 0x06F6F8DA, 0x06F6FDF4, 0x06F6FE75):
        assert site in sites, hex(site)
    (out / "fixture-thunks-c23.bin").write_bytes(code)
    (out / "patch-windows-c23.json").write_text(json.dumps([
        dict(elf_start=f"{a:08X}", elf_end_exclusive=f"{b:08X}") for a, b in ranges],
        indent=2) + "\n")
    print(f"C23: {len(patches)} windows ({len(code)} emitted bytes), no overlaps", flush=True)


def execute_c23(patches, code, iat):
    """Run the eight C23 reader thunks (not the title) with a stub owner."""
    import ctypes as c

    k = c.WinDLL("kernel32", use_last_error=True)
    k.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_uint32, c.c_uint32]
    k.VirtualAlloc.restype = c.c_void_p
    k.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_uint32]
    k.VirtualFree.restype = c.c_int
    image = k.VirtualAlloc(None, 0x30001000, 0x2000, 4)
    assert image
    entry, bridge = 0x10000, 0x10200
    addr = lambda rva: struct.pack("<Q", image + rva)

    def put(rva, data):
        page = rva & ~4095
        assert k.VirtualAlloc(image + page, rva - page + len(data), 0x1000, 0x40)
        c.memmove(image + rva, bytes(data), len(data))

    def jump(rva, dest):
        return b"\xe9" + struct.pack("<i", dest - rva - 5)

    table = {site: (g1._C23[site][2], g1._C23[site][3]) for site in C23_SITES}
    try:
        put(SCENE, code)
        read_stub = bridge + 0x80 * g1.EXPORTS.index(g1._SYMBOLS["read_c23"])
        put(iat(g1._SYMBOLS["read_c23"]), addr(read_stub))
        invoke = c.WINFUNCTYPE(c.c_uint64)(image + entry)
        abi = b"\x48\xb8" + addr(0)
        for site, (kind, resume) in table.items():
            for patch_rva, stock, dest, _ in patches:
                if patch_rva == g1._pe(site):
                    window = len(bytes.fromhex(stock))
                    put(patch_rva, jump(patch_rva, dest).ljust(window, b"\x90"))
                    break
            else:
                raise AssertionError(hex(site))
            cell = 0x0D6634B0 if g1._C23[site][0] == 3 else 0x0D6634B8
            put(g1._pe(cell), struct.pack("<Q", 0xFEEDFACE))
            after = g1._pe(site) + 7
            reg = (bytes.fromhex(g1._C23[site][1])[2] >> 3) & 7   # destination of the stock load
            put(after, bytes((0x48, 0x89, 0xC0 | (reg << 3), 0xC3)))  # stock: rax = loaded value
            if resume is not None:
                put(g1._pe(resume), bytes.fromhex("b877000000c3"))  # native continuation
            tls = 0x20000
            put(tls, b"\x00" * 0x1000)
            put(tls - 0x28, struct.pack("<Q", 0x4321))
            put(tls - 0x3F0, struct.pack("<Q", 0x4321))
            registers = {
                "access": b"",
                "bind_tls28": b"\x48\xb9" + addr(tls) + b"\xb8\x55\x66\x00\x00",
                "bind_tls3f0": b"\x48\xb9" + addr(tls + 0x3F0 - 0x3F0 + 0x0) + b"\xb8\x55\x66\x00\x00",
                "bind_rbx": b"\x48\xbb\x21\x43\x00\x00\x00\x00\x00\x00\xb8\x55\x66\x00\x00",
                "enumerate": b"",
            }[kind]
            if kind == "bind_tls3f0":
                registers = b"\x48\xb9" + addr(tls + 0x3F0 - 0x3F0 + 0) + b"\xb8\x55\x66\x00\x00"
            compares = ["4839c7", f"81fe{struct.pack('<I', site).hex()}"]
            if kind.startswith("bind"):
                compares += ["4881fa21430000", "4881f955660000"]
            enumerate_setup = b""
            if kind == "enumerate":
                # rbx -> {recorder, callback}
                put(0x21000, struct.pack("<QQ", 0x1111, 0x2222))
                enumerate_setup = b"\x48\xbb" + addr(0x21000)
                compares += ["4881fa22220000", "4881f911110000"]
            for status, expect_native in ((1, True), (0, False)):
                stub = bytearray(abi)
                for compare in compares:
                    stub += bytes.fromhex(compare + "7406b8ff000000c3")
                put(read_stub, bytes(stub) + b"\xb8" + struct.pack("<I", status) + b"\xc3")
                payload = enumerate_setup + registers
                put(entry, payload + jump(entry + len(payload), g1._pe(site)))
                got = invoke()
                low = got & 0xFFFFFFFF
                if expect_native:
                    expected = 0x77 if resume is not None else 0
                else:
                    expected = 0xFEEDFACE
                assert low == expected, (hex(site), kind, status, hex(low))
    finally:
        assert k.VirtualFree(image, 0, 0x8000)
    print("actual x64: eight C23 reader thunks, native continuation and stock replay", flush=True)


def execute_x64(patches, code, iat):
    """Exercise C01's emitted code (not the title) with stock-shaped arguments."""
    import ctypes as c

    k = c.WinDLL("kernel32", use_last_error=True)
    k.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_uint32, c.c_uint32]
    k.VirtualAlloc.restype = c.c_void_p
    k.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_uint32]
    k.VirtualFree.restype = c.c_int
    image = k.VirtualAlloc(None, 0x30001000, 0x2000, 4)
    assert image
    entry = 0x10000
    bridge = 0x10200
    stock_root = g1._pe(0x025D58D0)
    stock_alias = g1._pe(0x0135DB40)
    publish = g1._pe(0x0628A9D7)
    bind = g1._pe(0x0012367D)
    forward_cell = g1._pe(0x0BF032D8)
    flag_cell = g1._pe(0x0BF032F7)
    addr = lambda rva: struct.pack("<Q", image + rva)

    def put(rva, data):
        page = rva & ~4095
        assert k.VirtualAlloc(image + page, rva - page + len(data), 0x1000, 0x40)
        c.memmove(image + rva, bytes(data), len(data))

    def jump(rva, dest):
        return b"\xe9" + struct.pack("<i", dest - rva - 5)

    def checks(prologue, compares, result):
        stub = bytearray(prologue)
        for compare in compares:
            stub.extend(bytes.fromhex(compare + "7406b8ff000000c3"))
        return stub + b"\xb8" + struct.pack("<I", result) + b"\xc3"

    try:
        put(SCENE, code)
        for site, original, dest, _ in patches:
            put(site, jump(site, dest).ljust(len(bytes.fromhex(original)), b"\x90"))
        for n, name in enumerate(g1.EXPORTS):
            put(iat(name), addr(bridge + 0x80 * n))
        invoke = c.WINFUNCTYPE(c.c_uint)(image + entry)
        abi = b"\x48\xb8" + addr(0)

        def run(site, payload):
            put(entry, payload + jump(entry + len(payload), site))
            return invoke()

        def frame(outer):
            return (bytes.fromhex("57565548b8") + addr(outer) + bytes.fromhex("50554889e548b8")
                    + addr(g1._pe(0x025CE419)) + bytes.fromhex("50554889e5"))

        epilogue = bytes.fromhex("4889ec5d4883c4085d4883c4085d5e5fc3")
        root_args = bytes.fromhex("bf1ab80a00be04000000ba0100000031c941b8880000004531c9"
                                  "6a006a006a006a27")
        alias_args = bytes.fromhex("4883ec40488d75c431ff31d2c70600000000"
                                   "c74604ffffffffc7460800000000")
        for index, (root_elf, _, alias_elf, *_) in enumerate(g1._PAIRS[:2]):
            root, alias = g1._pe(root_elf), g1._pe(alias_elf)
            put(root + 5, epilogue)
            put(alias + 5, epilogue)
            put(stock_root, checks(b"\x48\xb8" + addr(root + 5),
                ("48390424", "48837c240827", "48837c241000", "48837c241800"), 42))
            put(stock_alias, checks(b"\x48\xb8" + addr(alias + 5),
                ("48390424", "4885ff", "4885d2", "833e00", "837e04ff", "837e0800"), 71))
            exact = frame(g1._pe(0x064D3DBE))
            for op, site, args, expected in (
                (0, root, root_args, (42, 0, 0)), (1, alias, alias_args, (71, 0, 71)),
            ):
                for status, value in zip((0, 1, 3), expected, strict=True):
                    put(bridge + 0x80 * op, checks(abi, ("4839c7", f"83fe{index:02x}"), status))
                    assert run(site, exact + args) == value, (index, op, status)
            put(bridge, checks(abi, ("4839c7", f"83fe{index:02x}"), 1))
            put(bridge + 0x80 * 3, checks(abi, ("4839c7", f"83fe{index:02x}"), 0))
            assert run(root, frame(g1._pe(0x064D3DBF)) + root_args) == 42

        # Publication preserves entry CMP flags and the stock byte clear, with
        # the qword left null for native, and normal pointer for stock.
        read_stub = bridge + 0x80 * g1.EXPORTS.index(g1._SYMBOLS["read"])
        from installers.sched.attach_ps5_row180_ph_g1_readers import _WINDOWS
        pub_bytes = bytes.fromhex(_WINDOWS[0x0628A9D7][1])
        put(publish + 5, pub_bytes[5:] + bytes.fromhex("0f95c00fb6c0c3"))
        table = g1._pe(0x0E63D8C0)
        shell = 0x104f0
        put(table + 0x70, addr(shell))
        put(shell + 0x28, struct.pack("<Q", 0x1234567887654321))
        args = bytes.fromhex("b80100000048b9") + addr(table) + bytes.fromhex("83f802")
        for status, expected in ((1, 0), (0, 0x1234567887654321)):
            put(read_stub, checks(abi, ("4839c7", "81fed7a92806", "83fa01", "4885c9", "4d85c0"), status))
            put(forward_cell, bytes(8))
            put(flag_cell, b"\x02")
            assert run(publish, args) == 1
            assert c.c_ubyte.from_address(image + flag_cell).value == 0
            assert c.c_uint64.from_address(image + forward_cell).value == expected

        # A reachable empty-frame semantic bind must record the native alias,
        # not invoke the legacy vcall with a null descriptor.
        put(read_stub, checks(abi, ("4839c7", "81fe7d361200", "83fa01", "81f911223344", "4181f855660000"), 1))
        put(bind + 5, b"\xcc" * 9)
        put(bind + 14, bytes.fromhex("5e5fc3"))
        assert run(bind, bytes.fromhex("5756b801000000bf11223344be55660000")) == 1
    finally:
        assert k.VirtualFree(image, 0, 0x8000)
    print("actual x64: both C01 pairs, exact return/stack, foreign ancestry, failure, flagged publish, empty bind", flush=True)


FIXTURE = r'''
#![allow(dead_code)]
#[path = @ALLOC@]
mod startup_font_atlas;
#[path = @OWNER@]
mod owner;
#[path = @FRAME@]
mod startup_frame_commands;
mod renderer_memory {
    use super::*;
    pub(crate) fn with_startup_row180_ph_g1<T>(work: impl FnOnce(&Instance, vk::PhysicalDevice,
        &Device, &mut PhG1Buffers) -> anyhow::Result<T>) -> anyhow::Result<Option<T>> {
        let mut ctx = GPU.lock().unwrap();
        let Some((i, p, d, b)) = ctx.as_mut() else { return Ok(None); };
        work(i, *p, d, b).map(Some)
    }
}
use ash::{vk, Entry, Device, Instance};
use owner::*;
use std::{ffi::CStr, sync::Mutex};
static GPU: Mutex<Option<(Instance, vk::PhysicalDevice, Device, PhG1Buffers)>> = Mutex::new(None);

#[test]
fn real_device_production_retirement_and_stock_fallback() {
    let entry = unsafe { Entry::load().unwrap() };
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
    let inst = unsafe { entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).unwrap() };
    let phys = unsafe { inst.enumerate_physical_devices().unwrap() }.into_iter().find(|&p|
        unsafe { inst.get_physical_device_properties(p).device_type == vk::PhysicalDeviceType::DISCRETE_GPU }).unwrap();
    let info = unsafe { inst.get_physical_device_properties(phys) };
    println!("Vulkan device: {}", unsafe { CStr::from_ptr(info.device_name.as_ptr()) }.to_string_lossy());
    let queue = unsafe { inst.get_physical_device_queue_family_properties(phys) }.iter().position(|q|
        q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::COMPUTE)).unwrap() as u32;
    let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(queue).queue_priorities(&[1.0])];
    let device = unsafe { inst.create_device(phys, &vk::DeviceCreateInfo::default().queue_create_infos(&queues), None).unwrap() };
    *GPU.lock().unwrap() = Some((inst, phys, device, PhG1Buffers::default()));

    // Reserve PE coordinates; initialize only decoys/markers, not the resources.
    let mut guest = vec![0u8; 0x0E650000];
    let image = guest.as_ptr() as usize;
    let shapes = [(0x0E63D928, 0x0E63D938, 0x2AE068), (0x0E63D930, 0x0E63D940, 0x2AE068),
                  (0x0BDB05D8, 0x0BDB05E0, 0x100000), (0x0D6634B0, 0x0D6634C0, 0x600000),
                  (0x0D6634B8, 0x0D6634C8, 0x180400)];
    let mut held = Vec::new();
    for (index, (root, alias, range)) in shapes.into_iter().enumerate() {
        let n = index as u32;
        unsafe {
            guest[root + 0x10000] = 77;
            assert_eq!(skylinevice_prepare_row180_ph_g1(image, n), 0);
            guest[root + 0x10000] = 0;
            guest[root] = 77; // raw ELF coordinate must not participate.
            assert_eq!(skylinevice_status_row180_ph_g1(image, n), 0);
            assert_eq!(skylinevice_prepare_row180_ph_g1(image, n), 1);
            assert!(acquire(image, alias).unwrap().is_none());
            assert_eq!(skylinevice_publish_row180_ph_g1(image, n), 1);
            let root_lease = acquire(image, root).unwrap().unwrap();
            let lease = acquire(image, alias).unwrap().unwrap();
            assert_eq!(root_lease.descriptor().buffer, lease.descriptor().buffer);
            assert_ne!(lease.descriptor().buffer, vk::Buffer::null());
            assert_eq!(lease.descriptor().offset, 0);
            assert_eq!(lease.descriptor().range, range);
            assert_eq!(lease.generation(), index as u64 + 1);
            guest[alias + 0x10000] = 77;
            assert_eq!(skylinevice_status_row180_ph_g1(image, n), 2);
            guest[alias + 0x10000] = 0;
            assert_eq!(skylinevice_retire_row180_ph_g1(image, n, 1), 2);
            assert_eq!(skylinevice_retire_row180_ph_g1(image, n, 0), 1);
            assert_eq!(skylinevice_retire_row180_ph_g1(image, n, 1), 1);
            assert_eq!(skylinevice_status_row180_ph_g1(image, n), 1);
            assert!(acquire(image, root).unwrap().is_none());
            assert!(acquire(image, alias).unwrap().is_none());
            held.push(lease);
        }
    }
    // C23: readers record against the live root, stay stock for cold cells and
    // refuse once retired (except the null-safe access arm).
    unsafe {
        for lane in [3u32, 4] {
            assert_eq!(skylinevice_prepare_row180_ph_g1(image, lane), 1);
            assert_eq!(skylinevice_publish_row180_ph_g1(image, lane), 1);
        }
        let read = skylinevice_read_c23_row180_ph_g1;
        assert_eq!(read(image, 0x0023CC3F, 0, 0), 1);
        assert_eq!(read(image, 0x0092545B, 0x1234, 0x6655), 1);
        assert_eq!(read(image, 0x0092557B, 0x5678, 0x6655), 1);
        assert_eq!(read(image, 0x009255E5, 0x5678, 0x6656), 1);
        assert_eq!(read(image, 0x06405B80, 0xCA11, 0xC7C7), 1);
        assert_eq!(read(image, 0x0092545B, 0x1234, 0), 2); // unbound semantic never reaches the arm
        assert_eq!(read(image, 0x00123456, 0, 0), 2);
        let (access, a) = acquire_c23_read(image, 0x0023CC3F, 0).unwrap().unwrap();
        assert_eq!(access.operation, C23Operation::Access { mode: 0x81 });
        assert_eq!((access.pair, access.count, access.stride, access.range), (3, 0x60000, 16, 0x600000));
        let (bind, b) = acquire_c23_read(image, 0x0092545B, 0x1234).unwrap().unwrap();
        assert_eq!(bind.operation, C23Operation::SemanticBind { semantic: 0x6655 });
        let (enumeration, e) = acquire_c23_read(image, 0x06405B80, 0).unwrap().unwrap();
        assert_eq!(enumeration.operation,
                   C23Operation::StateEnumeration { recorder: 0xC7C7, callback: 0xCA11 });
        assert_eq!((enumeration.pair, enumeration.range), (4, 0x180400));
        assert_ne!(a.descriptor().buffer, e.descriptor().buffer);
        assert_eq!(b.descriptor().buffer, a.descriptor().buffer);
        assert_eq!(access.hits, 1);
        assert_eq!(read(image, 0x0023CC3F, 0, 0), 1);
        assert_eq!(acquire_c23_read(image, 0x0023CC3F, 0).unwrap().unwrap().0.hits, 2);
        for context in 0x10000..0x10000 + 513 {
            assert_eq!(read(image, 0x0092545B, context, 0x6655), 1);
        }
        let (large_batch, lease) = acquire_c23_read(image, 0x0092545B, 0x10200).unwrap().unwrap();
        assert_eq!(large_batch.operation, C23Operation::SemanticBind { semantic: 0x6655 });
        drop(lease);
        guest[0x0D6634B0 + 0x10000] = 77;
        assert_eq!(read(image, 0x0023CC3F, 0, 0), 2); // mixed ownership refuses
        guest[0x0D6634B0 + 0x10000] = 0;
        for lane in [3u32, 4] {
            assert_eq!(skylinevice_retire_row180_ph_g1(image, lane, 0), 1);
            assert_eq!(skylinevice_retire_row180_ph_g1(image, lane, 1), 1);
        }
        assert!(acquire_c23_read(image, 0x0023CC3F, 0).unwrap().is_none());
        assert_eq!(read(image, 0x0023CC3F, 0, 0), 0); // null-safe arm replays stock
        assert_eq!(read(image, 0x0092545B, 0x1234, 0x6655), 2); // others would dereference null
        drop((a, b, e));
        println!("C23 reader records, generation retirement and refusals");
    }
    // Rebuild both C01 lanes; the forwarded selection is its own snapshot,
    // not an alias for the mutable current lane or the explicit alias binding.
    unsafe {
        for lane in 0..2 {
            assert_eq!(skylinevice_prepare_row180_ph_g1(image, lane), 1);
            assert_eq!(skylinevice_publish_row180_ph_g1(image, lane), 1);
        }
        let read = skylinevice_read_row180_ph_g1;
        assert_eq!(read(image, 0x0628A9D7, 1, 0, 0), 1);
        assert_eq!(read(image, 0x000515A4, 0, 0, 0), 1);
        assert_eq!(read(image, 0x00053F9F, 1, 0, 0), 1);
        assert_eq!(read(image, 0x000515E7, 3, 0x1234, 0x303), 1);
        assert_eq!(read(image, 0x00051623, 3, 0x1234, 0x309), 1);
        assert_eq!(read(image, 0x0012367D, 0, 0x4321, 0x505), 1);
        assert_eq!(read(image, 0x0012367D, 2, 0x4321, 0x505), 2);
        assert_eq!(read(image, 0x00127413, 2, 0x4567, 0), 1);
        assert_eq!(read(image, 0x032340C8, 1, 0, 0), 1); // real-work guard status
        let (cur, a) = acquire_c01_read(image, 0x000515E7, 0x1234).unwrap().unwrap();
        let (prev, b) = acquire_c01_read(image, 0x00051623, 0x1234).unwrap().unwrap();
        let (fwd, c) = acquire_c01_read(image, 0x00127413, 0x4567).unwrap().unwrap();
        let (alias, d) = acquire_c01_read(image, 0x0012367D, 0x4321).unwrap().unwrap();
        assert_eq!((cur.lane, prev.lane, fwd.lane, alias.lane), (0, 1, 1, 0));
        assert_eq!((cur.count, cur.stride, cur.range), (0xAB81A, 4, 0x2AE068));
        assert_eq!(cur.operation, C01Operation::Semantic(0x303));
        assert_eq!(prev.operation, C01Operation::Semantic(0x309));
        assert_eq!(fwd.operation, C01Operation::State { recorder: 0x00123540, mode: 1, flag: true });
        assert!(alias.explicit_alias && !cur.explicit_alias);
        assert_eq!(a.descriptor().buffer, d.descriptor().buffer);
        assert_eq!(b.descriptor().buffer, c.descriptor().buffer);
        assert_ne!(a.descriptor().buffer, b.descriptor().buffer);
        for context in 0x10000..0x10000 + 2049 {
            assert_eq!(read(image, 0x0012367D, 0, context, 0x505), 1);
        }
        let (large_batch, lease) = acquire_c01_read(image, 0x0012367D, 0x10800).unwrap().unwrap();
        assert_eq!(large_batch.operation, C01Operation::Semantic(0x505));
        assert!(large_batch.explicit_alias);
        drop(lease);
        let device = GPU.lock().unwrap().as_ref().unwrap().2.clone();
        let vk_queue = device.get_device_queue(queue, 0);
        let mut frames = startup_frame_commands::FrameCommands::new(&device, vk_queue, queue).unwrap();
        let frame = frames.begin(0).unwrap().unwrap().key();
        let weak = std::sync::Arc::downgrade(&c);
        c.retain_for_recording(&mut frames, frame).unwrap();
        let submitted = frames.submit(frame, vk::SubmitInfo::default()).unwrap();
        drop((a, b, c, d));
        assert_eq!(guest[0x0BF032D8 + 0x10000], 0);
        guest[0x0BF032D8 + 0x10000] = 1;
        assert_eq!(read(image, 0x00127413, 2, 0x4567, 0), 2);
        guest[0x0BF032D8 + 0x10000] = 0;
        for lane in 0..2 {
            assert_eq!(skylinevice_retire_row180_ph_g1(image, lane, 0), 1);
            assert_eq!(skylinevice_retire_row180_ph_g1(image, lane, 1), 1);
        }
        assert!(acquire_c01_read(image, 0x00127413, 0x4567).unwrap().is_none());
        assert_eq!(read(image, 0x00127413, 2, 0x4567, 0), 2);
        assert!(weak.upgrade().is_some());
        assert!(frames.wait_complete(submitted, 10_000_000_000).unwrap());
        assert!(weak.upgrade().is_none());
        println!("C01 both generations, current/previous and forwarded bindings, metadata, null cells and fence retirement");
    }
    let old = held[2].descriptor().buffer;
    unsafe {
        assert_eq!(skylinevice_prepare_row180_ph_g1(image, 2), 1);
        assert_eq!(skylinevice_publish_row180_ph_g1(image, 2), 1);
        let first = acquire(image, shapes[2].1).unwrap().unwrap();
        assert_ne!(old, first.descriptor().buffer);
        assert_eq!(skylinevice_prepare_row180_ph_g1(image, 2), 1);
        assert_eq!(skylinevice_publish_row180_ph_g1(image, 2), 1);
        let second = acquire(image, shapes[2].1).unwrap().unwrap();
        assert!(second.generation() > first.generation());
        assert_ne!(first.descriptor().buffer, second.descriptor().buffer);
    }
    drop(held);
    unsafe {
        let ctx = GPU.lock().unwrap();
        let device = ctx.as_ref().unwrap().2.clone();
        drop(ctx);
        let vk_queue = device.get_device_queue(queue, 0);
        let mut frames = startup_frame_commands::FrameCommands::new(&device, vk_queue, queue).unwrap();
        let frame = frames.begin(0).unwrap().unwrap().key();
        let lease = acquire(image, shapes[2].1).unwrap().unwrap();
        let weak = std::sync::Arc::downgrade(&lease);
        lease.retain_for_recording(&mut frames, frame).unwrap();
        drop(lease);
        let submitted = frames.submit(frame, vk::SubmitInfo::default()).unwrap();
        assert_eq!(skylinevice_retire_row180_ph_g1(image, 2, 0), 1);
        assert_eq!(skylinevice_retire_row180_ph_g1(image, 2, 1), 1);
        assert!(weak.upgrade().is_some());
        assert!(frames.wait_complete(submitted, 10_000_000_000).unwrap());
        assert!(weak.upgrade().is_none());
    }
    let (inst, _, device, mut bank) = GPU.lock().unwrap().take().unwrap();
    bank.clear();
    unsafe { device.destroy_device(None); inst.destroy_instance(None); }
    unsafe { assert_eq!(skylinevice_prepare_row180_ph_g1(image, 0), 3); }
}
'''


def run_vulkan(out):
    src = REPO / "crates/skylinevice-arena-host/src"
    deps = REPO / "target/arena-host/release/deps"
    fixture = out / "fixture.rs"
    binary = out / "fixture.exe"
    text = FIXTURE.replace("@ALLOC@", json.dumps((src / "ui/startup_font_atlas.rs").as_posix()))
    text = text.replace("@OWNER@", json.dumps((src / "sched/startup_row180_ph_g1.rs").as_posix()))
    text = text.replace("@FRAME@", json.dumps((src.parents[1] / "sv-frame/src/startup_frame_commands.rs").as_posix()))
    fixture.write_text(text, encoding="utf-8")
    subprocess.run(["rustc", "--edition=2024", "--test", str(fixture), "-o", str(binary),
                    "-L", f"dependency={deps}", "--extern", f"ash={deps / 'libash-1a73d902eb6b27d5.rlib'}",
                    "--extern", f"anyhow={deps / 'libanyhow-f75d33db06c286de.rlib'}"], check=True)
    subprocess.run([str(binary), "--nocapture"], timeout=60, check=True,
                   env={**os.environ, "VK_LOADER_LAYERS_DISABLE": "~implicit~"})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=REPO / "target/wk-ph-g1b")
    parser.add_argument("--vulkan", action="store_true")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    preflight(args.out)
    if args.vulkan:
        run_vulkan(args.out)


if __name__ == "__main__":
    main()
