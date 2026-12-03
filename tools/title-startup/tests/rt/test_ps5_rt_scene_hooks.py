"""Offline retail ELF ABI checks plus Windows x64 stock-replay witness. No title boot."""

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
from pathlib import Path
import struct
import sys

import installers.sched.attach_ps5_row180_gpu_scratch as scratch
from installers.rt.attach_ps5_rt_scene_hooks import ANCHORS, ENTRIES, EXPORTS, PSR_VTABLES, VA_TO_RVA, install_rt_scene_hooks, preflight

ROOT = _SV_ROOT


def elf_tables(elf):
    assert elf[:6] == b"\x7fELF\x02\x01" and struct.unpack_from("<H", elf, 18)[0] == 62
    phoff = struct.unpack_from("<Q", elf, 32)[0]
    entsize, count = struct.unpack_from("<HH", elf, 54)
    headers = [struct.unpack_from("<II6Q", elf, phoff + entsize * n) for n in range(count)]
    loads = [(va, off, size) for kind, _, off, va, _, size, _, _ in headers if kind == 1]
    [(dyn, size)] = [(off, size) for kind, _, off, _, _, size, _, _ in headers if kind == 2]

    def file_offset(va, length):
        for start, off, size in loads:
            if start <= va and va + length <= start + size:
                return off + va - start
        raise ValueError(f"not a file-backed ELF range: {va:#x}+{length:#x}")

    def read(rva, length):
        off = file_offset(rva - VA_TO_RVA, length)
        return elf[off:off + length]

    tags = {}
    for tag, value in struct.iter_unpack("<QQ", elf[dyn:dyn + size]):
        if tag == 0:
            break
        tags[tag] = value
    assert tags[9] == 24 and tags[8] % tags[9] == 0
    start = file_offset(tags[7], tags[8])
    expected = {base + 0x2E8 + 8 * n: target for base, targets in PSR_VTABLES.items()
                for n, target in enumerate(targets)}
    actual = {}
    for address, info, target in struct.iter_unpack("<QQq", elf[start:start + tags[8]]):
        if address in expected:
            assert info == 8 and address not in actual  # R_X86_64_RELATIVE, sym=0
            actual[address] = target
    assert expected == actual, (expected, actual)
    return read


def staged(read, scene_rva, iat, *, with_scratch):
    patches = {}
    code = bytearray()

    def patch(site, original, target, opcode):
        original = bytes.fromhex(original)
        assert read(site, len(original)) == original
        assert all(site + len(original) <= prev or prev + len(data) <= site
                   for prev, data in patches.items()), "overlapping patch"
        patches[site] = opcode + struct.pack("<i", target - site - 5) + b"\x90" * (len(original) - 5)

    assert install_rt_scene_hooks(code, scene_rva, iat.__getitem__, patch, read) == len(ENTRIES)
    assert set(patches) == {va + VA_TO_RVA for va in ENTRIES}
    if with_scratch:
        assert scratch.install_row180_gpu_scratch(code, scene_rva, iat.__getitem__, patch, read) == len(scratch.WINDOWS)
        assert set(patches) == {va + VA_TO_RVA for va in ENTRIES} | {va + VA_TO_RVA for va, _ in scratch.WINDOWS}
    return patches, code


def negative_check(read, corrupt_va, iat):
    def corrupt(rva, length):
        blob = read(rva, length)
        return bytes([blob[0] ^ 1]) + blob[1:] if rva == corrupt_va + VA_TO_RVA else blob

    code, patches = bytearray(), []
    try:
        install_rt_scene_hooks(code, 0x8000000, iat.__getitem__, lambda *p: patches.append(p), corrupt)
    except ValueError:
        assert not code and not patches
    else:
        raise AssertionError(f"corruption accepted at {corrupt_va:#x}")


def witness(read):
    k32 = C.WinDLL("kernel32", use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    k32.FlushInstructionCache.argtypes = [C.c_void_p, C.c_void_p, C.c_size_t]
    k32.GetCurrentProcess.restype = C.c_void_p
    scene, iat, observer, receipt, shim = 0x8000000, 0x8002000, 0x8002100, 0x8002200, 0x8002300
    size = 0x8100000
    base = k32.VirtualAlloc(None, size, 0x3000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())
    try:
        def put(rva, data):
            C.memmove(base + rva, bytes(data), len(data))

        def rel(op, site, target):
            return bytes.fromhex(op) + struct.pack("<i", target - site - len(bytes.fromhex(op)) - 4)

        patches, code = staged(read, scene, {EXPORTS[0]: iat}, with_scratch=False)
        put(scene, code)
        put(iat, struct.pack("<Q", base + observer))
        # Fake SysV observer stores its six arguments and clobbers guest volatile
        # GPRs. The real Rust admission logic is tested separately by cargo/rustc.
        put(observer, rel("488d05", observer, receipt) + bytes.fromhex(
            "48893848897008488950108948184489401c44894820"
            "31ff31f631d231c94531c04531c9b8efbeaddec3"))
        for entry, (original, callers) in ENTRIES.items():
            site = entry + VA_TO_RVA
            put(site, patches[site])
            # Synthetic continuation after the actual replayed prologue: return
            # original arg2 + arg3 + first stack arg, restoring guest nonvolatiles.
            put(site + len(bytes.fromhex(original)), bytes.fromhex(
                "8d040a034510488d65d85b415c415d415e415f5dc3"))
            for call in (*callers, 0x100000):
                point = call + VA_TO_RVA
                put(point - 2, bytes.fromhex("6a6d") + rel("e8", point, site) + bytes.fromhex("4883c408c3"))
                # Win64 callable -> SysV-shaped guest wrapper, preserving RDI.
                setup = bytes.fromhex("57bfefcdab00ba17000000b92c000000")
                put(shim, setup + rel("e8", shim + len(setup), point - 2) + bytes.fromhex("5fc3"))
                assert k32.FlushInstructionCache(k32.GetCurrentProcess(), base, size)
                put(receipt, bytes(36))
                assert C.CFUNCTYPE(C.c_uint32)(base + shim)() == 0x17 + 0x2C + 0x6D
                got = struct.unpack("<QQQIII", C.string_at(base + receipt, 36))
                if call in callers:
                    assert got == (base, base + point + 5, 0xABCDEF, entry, 0x17, 0x2C), got
                else:
                    assert got == (0,) * 6, got
    finally:
        assert k32.VirtualFree(base, 0, 0x8000)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    p.add_argument("--static-only", action="store_true")
    args = p.parse_args()
    with args.elf.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        read = elf_tables(elf)
        preflight(read)
        iats = {name: 0x8002000 + i * 8 for i, name in enumerate(EXPORTS + scratch.EXPORTS)}
        patches, _ = staged(read, 0x8000000, iats, with_scratch=True)
        corruptions = (*ENTRIES, 0x063FB111, 0x063F55BD, 0x063F02D2, 0x04179B08, *ANCHORS)
        for va in corruptions:
            negative_check(read, va, iats)
        print(f"ELF: six RELATIVE vtable slots; {len(patches)} disjoint RT/scratch detours; "
              f"{len(corruptions)} corruptions refused")
        if not args.static_only and sys.platform == "win32":
            witness(read)
            print("Win64 x64: all 22 whitelisted callsites and three unrelated calls replay stock")


if __name__ == "__main__":
    main()
