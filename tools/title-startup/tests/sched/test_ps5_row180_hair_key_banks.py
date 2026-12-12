"""Hair B2 offline preflight and real Vulkan bridge fixture; never runs retail."""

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
import mmap
import os
from pathlib import Path
import struct
import subprocess

import installers.sched.attach_ps5_row180_hair_key_banks as hooks

ROOT = _SV_ROOT
OUT = ROOT / "target/wk-hairB2"


def pe_read(path):
    with path.open("rb") as fd, mmap.mmap(fd.fileno(), 0, access=mmap.ACCESS_READ) as pe:
        nt, = struct.unpack_from("<I", pe, 0x3C)
        assert pe[nt:nt+4] == b"PE\0\0"
        n, = struct.unpack_from("<H", pe, nt + 6)
        opt, = struct.unpack_from("<H", pe, nt + 20)
        secs = [struct.unpack_from("<4I", pe, nt+24+opt+40*i+8) for i in range(n)]

        def read(rva, size):
            for _, start, raw_size, file_offset in secs:
                if start <= rva and rva + size <= start + raw_size:
                    offset = file_offset + rva - start
                    return pe[offset:offset+size]
            raise AssertionError(f"not backed by PE file: {rva:#x}")

        return generate(read)


def generate(read, corrupt=None):
    code = bytearray()
    patch = []
    iats = {name: 0xE08 + i*8 for i, name in enumerate(hooks.EXPORTS)}
    def read_stock(rva, size):
        data = read(rva, size)
        return b"\xcc" + data[1:] if rva == corrupt else data
    hooks.install_row180_hair_key_banks(code, 0x2000, iats.__getitem__,
                                      lambda *args: patch.append(args), read_stock)
    assert len(patch) == len(hooks.SPECS)
    for (rva, old, target, opcode), (next_rva, _, _, _) in zip(sorted(patch), sorted(patch)[1:]):
        assert rva + len(bytes.fromhex(old)) <= next_rva
        assert opcode == b"\xe9" and 0x2000 <= target < 0x2000 + len(code)
    return code, patch, iats


def elf_read(path):
    with path.open("rb") as fd, mmap.mmap(fd.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        assert elf[:6] == b"\x7fELF\x02\x01"
        assert hashlib.sha256(elf).hexdigest() == "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
        phoff, = struct.unpack_from("<Q", elf, 0x20)
        size, count = struct.unpack_from("<HH", elf, 0x36)
        loads = [struct.unpack_from("<II6Q", elf, phoff + size*i) for i in range(count)]

        def read(rva, length):
            va = rva - hooks._pe(0)
            for kind, flags, offset, start, _, filesz, _, _ in loads:
                if kind == 1 and flags & 1 and start <= va and va + length <= start + filesz:
                    p = offset + va - start
                    return elf[p:p+length]
            raise AssertionError(f"not backed by an executable ELF segment: {va:#x}")

        return generate(read)


def preflight(paths):
    stock = {hooks._pe(a): bytes.fromhex(b) for a,b,*_ in (*hooks.SPECS, *hooks.WITNESSES)}
    for rva in stock:
        try:
            generate(lambda at, n: stock[at][:n], corrupt=rva)
        except ValueError as exc:
            assert f"{rva:#x}" in str(exc)
        else:
            raise AssertionError(f"failed to detect corrupted witness {rva:#x}")
    elf = ROOT / "_decomp/ps5-retail/eboot.elf"
    baseline = elf_read(elf)
    lines = []
    for path in [elf, *paths]:
        if path != elf:
            assert pe_read(path) == baseline
        code, windows, _ = baseline
        line = f"{path}: {len(windows)} patch sites + {len(hooks.WITNESSES)} stock witnesses; thunk SHA256 {hashlib.sha256(code).hexdigest()}"
        print(line)
        lines.append(line)
    for addr, original, target, _ in baseline[1]:
        lines.append(f"PE {addr:08X}: {original} -> thunk fixture RVA {target:08X}")
    (OUT / "preflight.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    (OUT / "hair-key-bank-thunks.bin").write_bytes(baseline[0])
    return baseline


def execute_thunks(code, patches, iats):
    """Use sparse Windows pages; SysV stub asserts live-ins after real thunk entry."""
    k32 = C.WinDLL("kernel32", use_last_error=True)
    alloc = k32.VirtualAlloc
    alloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    alloc.restype = C.c_void_p
    free = k32.VirtualFree
    free.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    base = alloc(None, 0x0E700000, 0x2000, 0x01)
    assert base
    pages = set()
    def write(rva, data):
        for p in range(rva & -0x1000, (rva+len(data)+0xFFF) & -0x1000, 0x1000):
            if p not in pages:
                assert alloc(base + p, 0x1000, 0x1000, 0x40) == base + p
                pages.add(p)
        C.memmove(base + rva, bytes(data), len(data))
    def rel(op, site, target):
        return bytes.fromhex(op) + struct.pack("<i", target - site - len(bytes.fromhex(op)) - 4)
    def imm(op, val):
        return bytes.fromhex(op) + struct.pack("<Q", val)
    try:
        write(0x2000, code)
        site, old, thunk, _ = patches[0]
        write(site, rel("e9", site, thunk))
        for rva in iats.values():
            write(rva, struct.pack("<Q", base+0x5000))
        # Win64 wrapper: save RBX/RDI/RSI, synthesize RBP+8, plant distinct
        # SysV descriptors and stack arguments, and enter the actual patch.
        frame = C.create_string_buffer(16)
        struct.pack_into("<Q", frame, 8, 0x1223344556677889)
        wrapper = bytes.fromhex("535756554889e5") + imm("48b8", C.addressof(frame))
        # Temporarily install the synthetic RBP frame; first continuation
        # restores the real RBP with pop instead of leave.
        published = C.c_uint64()
        write(site+5, bytes.fromhex("4883c4104889035d5e5f5bc3"))
        wrapper += bytes.fromhex("4889c5") + imm("48bb", C.addressof(published)) + imm("48be", 0xABC1234567)
        wrapper += imm("48b8", 0xFEDCBA9876) + bytes.fromhex("50") + imm("48b8", 0x22446688) + bytes.fromhex("50")
        wrapper += rel("e9", 0x1000+len(wrapper), site)
        write(0x1000, wrapper)
        fn = C.WINFUNCTYPE(C.c_uint64)(base+0x1000)
        out = (C.c_uint64 * 8)()
        stub = imm("49ba", C.addressof(out)) + bytes.fromhex("49893a498972084989521049894a184d8942204d894a28")
        write(0x5000, stub + imm("48b8", 0xA1000) + b"\xc3")
        assert fn() == published.value == 0xA1000
        assert list(out)[:6] == [base, hooks.CREATE[0], C.addressof(published), 0x1223344556677889, 0xABC1234567, 0xFEDCBA9876]
        # Factory failure feeds zero into the same stock continuation.
        write(0x5000, bytes.fromhex("31c0c3"))
        assert fn() == published.value == 0
        # Unrelated ancestry must enter the stock helper with exact return
        # word and both original stack args, not a trampoline return.
        write(0x5000, bytes.fromhex("b801000000c3"))
        probe = imm("49ba", C.addressof(out)) + bytes.fromhex(
            "488b0424498902488b44240849894208488b4424104989421049897218")
        write(hooks._pe(0x01BCBCD0), probe + imm("48b8", 0xB2000) + b"\xc3")
        assert fn() == 0xB2000
        assert list(out)[:4] == [base+site+5, 0x22446688, 0xFEDCBA9876, 0xABC1234567]
        # Mapper true/false changes AL only, and the stock replay preserves RDI.
        msite, _, mt, _ = patches[2]
        write(msite, rel("e9", msite, mt) + bytes.fromhex("5fc3"))
        mw = b"\x57" + imm("48bf", 0xAABBCCDD) + imm("48b8", 0x9966)
        write(0x1000, mw + rel("e9", 0x1000+len(mw), msite))
        for result in (0, 1, 3):
            write(0x5000, stub + imm("48b8", result) + b"\xc3")
            write(hooks._pe(0x0133D230), bytes.fromhex("4889f8c3"))
            assert fn() == (0xAABBCCDD if result == 3 else 0x9900+result)
            assert list(out)[:3] == [base, hooks.MAP[0], 0xAABBCCDD]
        # Stock close replays all three RIP stores; native route skips them.
        csite, close_bytes, ct, _ = patches[-1]
        write(csite, rel("e9", csite, ct) + b"\x90"*(len(bytes.fromhex(close_bytes))-5) + b"\xc3")
        write(0x1000, bytes.fromhex("31c0") + rel("e9", 0x1002, csite))
        maps = [hooks._pe(owner+0x18) for owner in (0x0E676418, 0x0E676480, 0x0E6764E8)]
        for addr in maps:
            write(addr, b"\xab"*8)
        write(0x5000, bytes.fromhex("b801000000c3"))
        fn()
        assert all(C.c_uint64.from_address(base+addr).value == 0xabababababababab for addr in maps)
        write(0x5000, bytes.fromhex("31c0c3"))
        fn()
        assert all(C.c_uint64.from_address(base+addr).value == 0 for addr in maps)
        # A recorded copy preserves the input registers and skips the stock helper.
        # Status zero still calls stock, even at the same site.
        write(hooks._pe(0x0026A660), imm("48b8", 0xD3000) + b"\xc3")
        for idx, elf in enumerate(hooks.COPY):
            copy, _, cp, _ = patches[5 + idx]
            assert copy == hooks._pe(elf)
            write(copy, rel("e9", copy, cp) + b"\x5f\xc3")
            wrapper = b"\x57" + imm("48bf", 0x1017597430) + imm("48b8", 0xAA55)
            write(0x1000, wrapper + rel("e9", 0x1000 + len(wrapper), copy))
            for status, expected in ((1, 0xAA55), (0, 0xD3000)):
                write(0x5000, stub + imm("48b8", status) + b"\xc3")
                assert fn() == expected
                assert list(out)[:3] == [base, elf, 0x1017597430]
        # Exercise the actual UD2 with a scoped handler. The guard has no
        # guest unwind metadata, so resume only the exact expected address.
        copy, _, cp, _ = patches[5]
        write(copy, rel("e9", copy, cp) + b"\xc3")
        write(0x1000, rel("e9", 0x1000, copy))
        next_thunk = patches[6][2]
        assert code[next_thunk-0x2000-2:next_thunk-0x2000] == b"\x0f\x0b"
        trap = base + next_thunk - 2
        seen = []

        class ExceptionPointers(C.Structure):
            _fields_ = [("record", C.c_void_p), ("context", C.c_void_p)]

        handler_type = C.WINFUNCTYPE(C.c_long, C.POINTER(ExceptionPointers))
        @handler_type
        def handler(exc):
            e = exc.contents
            code = C.c_uint32.from_address(e.record).value
            address = C.c_uint64.from_address(e.record + 16).value
            if code != 0xc000001d or address != trap:
                return 0
            seen.append(address)
            C.c_uint64.from_address(e.context + 248).value = base + copy + 5
            return -1

        add = k32.AddVectoredExceptionHandler
        add.argtypes = [C.c_ulong, handler_type]
        add.restype = C.c_void_p
        remove = k32.RemoveVectoredExceptionHandler
        remove.argtypes = [C.c_void_p]
        handle = add(1, handler)
        assert handle
        try:
            write(0x5000, bytes.fromhex("b802000000c3"))
            fn()
            assert seen == [trap]
        finally:
            assert remove(handle)
        write(0x5000, bytes.fromhex("31c0c3"))
        write(hooks._pe(0x0026A660), imm("48b8", 0xD3000) + b"\xc3")
        assert fn() == 0xD3000
    finally:
        assert free(base, 0, 0x8000)
    print("Windows thunk fixture passed: create/NULL/stock, map true/false/stock, close native/stock, copy native/UD2/stock")


def rust_fixture():
    # Build with the real symbol resolver, recording service, and Vulkan dependencies.
    env = dict(os.environ, VK_LOADER_LAYERS_DISABLE="~implicit~")
    subprocess.run(["cargo", "test", "--locked", "-p", "skylinevice-arena-host", "--lib",
                    "hair_key_bank_upload_vulkan", "--", "--ignored", "--nocapture"],
                   cwd=ROOT, env=env, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preflight-only", action="store_true")
    parser.add_argument("--skip-vulkan", action="store_true", help="run the preflight and x64 routes without the Cargo Vulkan fixture")
    parser.add_argument("--pe", type=Path, action="append")
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    images = args.pe or [ROOT / f"target/{stage}/retail.exe" for stage in (
        "ps5-boot-current",)]
    result = preflight(images)
    if not args.preflight_only:
        execute_thunks(*result)
        if not args.skip_vulkan:
            rust_fixture()


if __name__ == "__main__":
    main()
