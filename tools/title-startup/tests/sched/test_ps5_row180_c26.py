"""Row-180 C26 fixtures: byte preflight against the ELF and both PEs, executed x64 thunks.

    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_c26.py            # preflight + x64 thunks
    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_c26.py --cargo    # + real Vulkan tests in the isolated target dir

The x64 fixture drives the emitted thunks with a stub native owner; it is not a title run.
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
import json
import mmap
import os
from pathlib import Path
import struct
import subprocess
import sys

import installers.sched.attach_ps5_row180_c26 as c26
from tests.sched.test_ps5_row180_ph_g1 import elf_reader, pe_reader

REPO = Path(os.environ.get("SKYLINEVICE_FIXTURE_REPO", _SV_ROOT))
SCENE = 0x20000000
PE = 0x10000


def iat(name):
    return 0x30000000 + 8 * c26.EXPORTS.index(name)


def preflight(out):
    files = (REPO / "_decomp/ps5-retail/eboot.elf",
             REPO / "target/ps5-boot-current/retail.exe",
             REPO / "target/ps5-boot-native-menu-graph-g345/retail.exe")
    built = []
    for path, factory in zip(files, (elf_reader, pe_reader, pe_reader), strict=True):
        with path.open("rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as blob:
            read = factory(blob)
            result = c26._build(SCENE, iat, read)
            built.append(result)
            staged, scene = [], bytearray()
            assert c26.install_row180_c26(scene, SCENE, iat, lambda *p: staged.append(p), read) == len(result[0])
            assert (staged, scene) == result
            assert c26.install_row180_c26(bytearray(), SCENE, iat, lambda *_: None, read, enable=False) == 0
            print(f"{path.name} ({path.parent.name}): verified {len(result[0])} windows", flush=True)
            if factory is not elf_reader:
                for site in (c26.PLAN[0], c26.SLICE[0] + 20, c26.RETIRE[1][0], 0x03868800,
                             c26.GUARDS[0][0], c26.GUARDS[-2][0], c26.SKIP_READERS[0][0],
                             c26.SKIP_READERS[0][0] + 7 + 5, c26.LUT_CONTEXT[0] + 9, c26.PRESENCE[0],
                             0x03864704 + 0x20, 0x03864778):
                    frag, patched = bytearray(), []

                    def corrupt(rva, n, site=site):
                        original = read(rva, n)
                        if rva <= site + PE < rva + n:
                            i = site + PE - rva
                            return original[:i] + bytes((original[i] ^ 0xFF,)) + original[i + 1:]
                        return original

                    try:
                        c26.install_row180_c26(frag, SCENE, iat, lambda *p: patched.append(p), corrupt)
                    except ValueError as error:
                        assert "Unexpected" in str(error)
                    else:
                        raise AssertionError(f"corrupt byte at {site:08X} accepted")
                    assert not frag and not patched
    assert built[0] == built[1] == built[2]
    patches, code = built[0]
    from installers.sched import attach_ps5_row180_c26_planner as plan, attach_ps5_row180_c26_readers3 as third
    omitted = (plan.REPLACED_GUARDS | third.REPLACED_GUARDS | c26.COALESCED_GUARDS
               | {site for site, *_ in c26.PREPARE_CALLS}
               | {site for site, *_ in c26.BINDS} | {site for site, *_ in c26.SCALARS})
    expected = ({c26.PLAN[0], c26.SLICE[0], c26.LUT_CONTEXT[0], c26.PRESENCE[0]}
                | {s for s, *_ in c26.RETIRE + c26.SKIP_READERS + c26.BINDS}
                | {s for s, *_ in c26.GUARDS} - omitted
                | {s for _, s, *_ in c26.SCALARS}
                | {s for _, _, s, *_ in c26.PREPARE_CALLS})
    assert {rva - PE for rva, *_ in patches} == expected
    assert len(patches) == len(expected)
    ranges = sorted((rva - PE, rva - PE + len(bytes.fromhex(stock))) for rva, stock, _, _ in patches)
    assert all(a[1] <= b[0] for a, b in zip(ranges, ranges[1:])), "overlapping windows"
    assert all(op == b"\xe9" and SCENE <= entry < SCENE + len(code) for _, _, entry, op in patches)
    out.mkdir(parents=True, exist_ok=True)
    (out / "c26-thunks.bin").write_bytes(code)
    (out / "c26-patch-windows.json").write_text(json.dumps(
        [dict(elf_start=f"{a:08X}", elf_end_exclusive=f"{b:08X}") for a, b in ranges], indent=2) + "\n")
    print(f"{len(patches)} windows, {len(code)} emitted bytes, no overlaps; corruption refused", flush=True)
    constants(files[0])
    execute(patches, code)


def constants(elf):
    """The 16-byte request constants and the keyed-failure layout the Rust owner compiles in."""
    with elf.open("rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as blob:
        read = elf_reader(blob)
        get = lambda va: struct.unpack("<4I", read(va + PE, 16))
        assert get(0x09AB2320) == (0, 0, 0, 0x3F800000)
        assert get(0x09AB0C60) == (2, 0, 15, 0)
        for n, va in enumerate((0x09AADB60, 0x09ABF590, 0x09AB8510, 0x09AC28C0, 0x09AAA7E0, 0x09AAC220)):
            assert get(va) == (2, 0, 1, n), hex(va)
    print("request constants verified", flush=True)


def execute(patches, code):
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
    by_site = {rva - PE: (stock, dest) for rva, stock, dest, _ in patches}

    def put(rva, data):
        page = rva & ~4095
        assert k.VirtualAlloc(image + page, rva - page + len(data), 0x1000, 0x40)
        c.memmove(image + rva, bytes(data), len(data))

    def jump(rva, dest):
        return b"\xe9" + struct.pack("<i", dest - rva - 5)

    def install(site):
        stock, dest = by_site[site]
        n = len(bytes.fromhex(stock))
        put(site + PE, jump(site + PE, dest).ljust(n, b"\x90"))
        return n

    def stub(name, compares, status):
        abi = b"\x48\xb8" + addr(0)
        body = bytearray(abi)
        for compare in compares:
            body += bytes.fromhex(compare + "7406b8ff000000c3")
        put(bridge + 0x80 * c26.EXPORTS.index(name), bytes(body) + b"\x48\xb8" + struct.pack("<Q", status) + b"\xc3")

    try:
        put(SCENE, code)
        for n, name in enumerate(c26.EXPORTS):
            put(iat(name), addr(bridge + 0x80 * n))
        invoke = c.WINFUNCTYPE(c.c_uint64)(image + entry)

        def run(payload, site):
            put(entry, payload + jump(entry + len(payload), site + PE))
            return invoke() & 0xFFFFFFFFFFFFFFFF

        # --- planner: exact stock call (return word, args) vs native skip -----------------
        plan_site, plan_end = c26.PLAN[0], c26.PLAN[0] + 5
        install(plan_site)
        put(plan_end + PE, bytes.fromhex("5dc3"))            # continuation: pop rbp; ret
        put(0x03864800 + PE, bytes.fromhex("8d0437c3"))      # stock body: eax = rdi + rsi
        payload = (bytes.fromhex("55") + bytes.fromhex("48bd") + struct.pack("<Q", 0x4242)
                   + bytes.fromhex("bf07000000be00010000") + bytes.fromhex("48b8") + struct.pack("<Q", 0x5555))
        compares = ["4839c7", "4881fe42420000", "83fa07", "81f900010000"]
        for status, expected in ((0, 0x107), (1, 0x5555)):
            stub(c26._SYMBOLS["plan"], compares, status)
            assert run(payload, plan_site) == expected, (status, expected)
        # exact stock return word: the callee sees [rsp] == site+5
        callee = bytes.fromhex("488b0424") + bytes.fromhex("48ba") + addr(plan_end + PE) \
            + bytes.fromhex("4829d0" "4889c2" "31c0" "4885d2" "0f94c0" "c3")
        put(0x03864800 + PE, callee)  # eax = ([rsp] == image + site + 5)
        stub(c26._SYMBOLS["plan"], compares, 0)
        assert run(payload, plan_site) == 1, "stock call must keep the original return word"
        print("actual x64: planner thunk, exact stock return word, native skip", flush=True)

        # --- slice window ----------------------------------------------------------------
        slice_site = c26.SLICE[0]
        window = install(slice_site)
        assert window == 33
        put(slice_site + window + PE, bytes.fromhex("5dc3"))  # pop rbp ; ret
        put(0x038647F3 + PE, bytes.fromhex("b8ad0b00005dc3"))  # stock assertion arm marker
        cell = c26.SLICE_ROOT_CELL + PE
        table = 0x40000
        put(table, b"\x00" * 64)
        payload = (bytes.fromhex("55" "48bd") + struct.pack("<Q", 0x4242) + bytes.fromhex("48b8") + struct.pack("<Q", 0x5555)
                   + bytes.fromhex("48b9") + addr(table))
        stub(c26._SYMBOLS["slice"], ["4839c7", "4881fe42420000"], 1)
        assert run(payload, slice_site) == 0, "native stores a null view"
        stub(c26._SYMBOLS["slice"], ["4839c7"], 0)
        put(cell, b"\x00" * 8)
        assert run(payload.replace(struct.pack("<Q", 0x5555), struct.pack("<Q", 0)), slice_site) & 0xFFFF == 0x0BAD, \
            "stock null root reaches the title's assertion arm"
        root = 0x40100
        put(root + 8, struct.pack("<Q", 0x40200))
        put(0x40200 + 8, struct.pack("<Q", 0x777))
        put(cell, struct.pack("<Q", image + root))
        # Stock arm: rdi = [rsi+8] (non-null) must reach the construct-view callee.
        put(c26.CONSTRUCT_VIEW + PE, bytes.fromhex("85ff" "7406" "b899000000c3" "b8bb000000c3"))
        stub(c26._SYMBOLS["slice"], ["4839c7"], 0)
        got = run(payload.replace(struct.pack("<Q", 0x5555), struct.pack("<Q", 0)), slice_site) & 0xFFFF
        assert got == 0x99, hex(got)
        print("actual x64: slice window native null view, stock replay, relocated assertion jump", flush=True)

        # --- retire entries -----------------------------------------------------------------
        for site, _ in c26.RETIRE:
            n = install(site)
            put(site + n + PE, bytes.fromhex("4889f8c3"))   # mov rax, rdi ; ret
            cell = struct.unpack_from("<i", bytes.fromhex(by_site[site][0]), 3)[0] + site + n
            put(cell + PE, struct.pack("<Q", 0xFEED))
            for status in (0, 1):
                stub(c26._SYMBOLS["retire"], ["4839c7"], status)
                assert run(b"", site) == 0xFEED, (hex(site), status)
        print("actual x64: both retire entries replay the stock load", flush=True)


        # --- lowered readers: stock replay, or the stock untracked arm for a native owner ------
        lower_name = c26._SYMBOLS["lower"]
        marker = lambda value, extra=b"": b"\xb8" + struct.pack("<I", value) + extra + b"\xc3"
        obj = 0x40300

        def lower_stub(site, cell, status):
            stub(lower_name, ["4839c7", f"81fe{struct.pack('<I', site).hex()}",
                              f"81fa{struct.pack('<I', cell).hex()}"], status)

        for site, original, tail, skip, cell in c26.SKIP_READERS + (
                (c26.LUT_CONTEXT[0], c26.LUT_CONTEXT[1], c26.LUT_CONTEXT[2], c26.LUT_CONTEXT[3], c26.LUT_CONTEXT[4]),):
            n = install(site)
            assert n == len(bytes.fromhex(original))
            tail_raw = bytes.fromhex(tail)
            put(site + n + PE, tail_raw + marker(0x22))     # stock: non-null backing, record call arm
            put(skip + PE, marker(0x11, b"") if site != c26.LUT_CONTEXT[0] else b"\x4c\x89\xf0\xc3")
            context = site == c26.LUT_CONTEXT[0]
            put(0x40400 - 0x28, struct.pack("<Q", 0x1234))   # [tls - 0x28]: the renderer context
            put(cell + PE, struct.pack("<Q", image + obj))
            for backing, label in ((0x40500, "non-null"), (0, "null")):
                put(obj + 8, struct.pack("<Q", image + backing if backing else 0))
                put(backing + 8 if backing else 0x40580, b"\x00" * 8)
                payload = bytes.fromhex("48b8") + addr(0x40400)  # rax = TLS-like base (LUT_CONTEXT uses it)
                lower_stub(site, cell, 0)
                want = 0x22 if backing else (0x1234 if context else 0x11)
                got = run(payload, site) & 0xFFFFFFFF
                assert got == want, (hex(site), label, hex(got))
            lower_stub(site, cell, 1)
            put(cell + PE, b"\x00" * 8)
            got = run(bytes.fromhex("48b8") + addr(0x40400), site) & 0xFFFFFFFF
            assert got == (0x1234 if context else 0x11), (hex(site), hex(got))
            lower_stub(site, cell, 2)
            try:
                run(bytes.fromhex("48b8") + addr(0x40400), site)
            except OSError as error:
                assert error.winerror & 0xFFFFFFFF == 0xC000001D, error  # focused UD2 stop
            else:
                raise AssertionError(f"status 2 at {site:08X} must stop")
        print(f"actual x64: {len(c26.SKIP_READERS) + 1} lowered bookkeeping readers: stock replay, native untracked arm", flush=True)

        # presence test of the face depth array: stock compare vs native-owned (ZF clear)
        site, original, cell = c26.PRESENCE
        n = install(site)
        put(site + n + PE, bytes.fromhex("0f84") + struct.pack("<i", 0x06475E43 + PE - (site + n + PE + 6))
            + marker(0x22))
        put(0x06475E43 + PE, marker(0x11))
        lower_stub(site, cell, 0)
        put(cell + PE, b"\x00" * 8)
        assert run(b"", site) & 0xFFFFFFFF == 0x11, "stock compare of a null cell takes the jz"
        put(cell + PE, struct.pack("<Q", 0x77))
        assert run(b"", site) & 0xFFFFFFFF == 0x22, "stock compare of a non-null cell falls through"
        lower_stub(site, cell, 1)
        put(cell + PE, b"\x00" * 8)
        assert run(b"", site) & 0xFFFFFFFF == 0x22, "native-owned depth array reads as present"
        print("actual x64: presence test replays stock and reads native-owned as present", flush=True)

        # Data readers: execute stock guest reads and native register/vector results.
        backing = 0x40600
        put(obj + 8, addr(backing))
        put(backing + 0x38, struct.pack("<HHHBB", 123, 75, 96, 2, 0x0A))
        mov = lambda opcode, rva: bytes.fromhex(opcode) + addr(rva)
        for logical, site, _, rejoin in c26.SCALARS:
            install(site)
            if logical == 0x01979187:
                payload, post, stock, native = mov("48b8", obj), "", 123, 128
                put(0x01979B99 + PE, marker(0xBAD))
            elif logical == 0x03C574C2:
                payload = mov("49ba", obj) + bytes.fromhex("c5f9efc0")
                post, stock, native = "c5f97ec0", 0x0A000000, 0x2F000000
            elif logical == 0x064768B1:
                payload = b"\x53" + mov("48b8", obj) + mov("48b9", 0x40400)
                post, stock, native = "5b", 16, 13
            else:
                payload, post, stock, native = mov("48b8", obj), "c5f97ec0", 0x004B007B, 0x00310095
            put(rejoin + PE, bytes.fromhex(post + "c3"))
            compares = ["4839c7", "81fe" + struct.pack("<I", logical).hex()]
            for status, value in ((0, stock), (0x100000000 | (0x2F if logical == 0x03C574C2 else native), native)):
                stub(c26._SYMBOLS["scalar"], compares, status)
                assert run(payload, site) == value, (hex(site), hex(status), hex(value))
            if logical == 0x01979187:
                stub(c26._SYMBOLS["scalar"], compares, 0)
                put(obj + 8, b"\x00" * 8)
                assert run(payload, site) == 0xBAD
                put(obj + 8, addr(backing))
            stub(c26._SYMBOLS["scalar"], compares, 1)
            try:
                run(payload, site)
            except OSError as error:
                assert error.winerror & 0xFFFFFFFF == 0xC000001D
            else:
                raise AssertionError(f"missing scalar UD2 at {site:08X}")

        for site, rejoin, read_result in c26.BINDS:
            install(site)
            raw = bytes.fromhex(by_site[site][0])
            cell = 0 if site == 0x06476AAA else site + 7 + struct.unpack_from("<i", raw, 3)[0]
            payload, cleanup, index = b"", "", 0
            if site == 0x06476AAA:
                payload, cleanup = bytes.fromhex("4154b921000000") + mov("48b8", backing), "415c"
            elif site == 0x00930A36:
                payload, cleanup = bytes.fromhex("4154"), "415c"
            elif site == 0x062FE0A7:
                payload = bytes.fromhex("41544155b81c000000") + mov("48b9", 0x40400)
                cleanup = "415d415c"
            elif site == 0x06476B40:
                payload, cleanup = bytes.fromhex("415641be03000000b910000000"), "415e"
                index = 19
            put(rejoin + PE, bytes.fromhex(read_result + cleanup + "c3"))
            token, old = 0x1234ABCDEF789000, 0x23456789
            if site == 0x06476AAA:
                put(backing + 0x28, struct.pack("<Q", old))
            elif site == 0x062FE0A7:
                put(cell + PE, addr(obj))
                put(backing + 0x28, struct.pack("<Q", old))
            elif site == 0x06476B40:
                put(cell + PE, addr(table))
                put(table + index * 8, struct.pack("<Q", old))
            else:
                put(cell + PE, struct.pack("<Q", old))
            compares = ["4839c7", "81fe" + struct.pack("<I", site).hex(), "83fa" + f"{index:02x}"]
            for status, value in ((0, old), (token, token)):
                stub(c26._SYMBOLS["binding"], compares, status)
                assert run(payload, site) == value, (hex(site), hex(status))
            if site in (0x00930A36, 0x0120CCA5):
                fallback_cell = site + 19 + struct.unpack_from("<i", raw, 15)[0]
                put(fallback_cell + PE, addr(obj))
                put(obj + 0x28, struct.pack("<Q", 0xDFA))
                put(cell + PE, b"\0" * 8)
                stub(c26._SYMBOLS["binding"], compares, 0)
                assert run(payload, site) == 0xDFA, hex(site)
        print(f"actual x64: {len(c26.SCALARS)} scalar and {len(c26.BINDS)} bind data readers", flush=True)

        # --- reader guards: stock replay for every register-load form ------------------------
        tested = 0
        for site, original, disp in c26.GUARDS:
            if by_site.get(site, (None,))[0] != original or any(site == cut for cut, *_ in c26.BINDS):
                continue
            raw = bytes.fromhex(original)
            if raw[0] not in (0x48, 0x4C) or raw[1] != 0x8B:
                continue
            reg = ((raw[0] & 4) << 1) | ((raw[2] >> 3) & 7)
            install(site)
            end = site + len(raw)
            cell = end + struct.unpack_from("<i", raw, disp)[0]
            cell_va = cell
            put(cell + PE, struct.pack("<Q", 0x1000 + tested))
            rex = 0x48 | (4 if reg >= 8 else 0)
            put(end + PE, bytes((rex, 0x89, 0xC0 | ((reg & 7) << 3), 0xC3)))  # mov rax, reg ; ret
            stub(c26._SYMBOLS["guard"], ["4839c7", f"81fe{struct.pack('<I', site).hex()}",
                                         f"81fa{struct.pack('<I', cell_va).hex()}"], 0)
            assert run(b"", site) == 0x1000 + tested, hex(site)
            tested += 1
        print(f"actual x64: {tested} guarded register loads replay stock when no native bank exists", flush=True)

        # Preparation guard must reach the exact stock callee with the original
        # return address, and must trap before the callee on a native claim.
        put(0x01987B40 + PE, bytes.fromhex("488b0424c3"))
        for _, _, site, _, cell in c26.PREPARE_CALLS:
            n = install(site)
            put(site + n + PE, b"\xc3")
            args = ["4839c7", f"81fe{struct.pack('<I', site).hex()}",
                    f"81fa{struct.pack('<I', cell).hex()}"]
            stub(c26._SYMBOLS["guard"], args, 0)
            assert run(b"", site) == image + site + PE + n
            stub(c26._SYMBOLS["guard"], args, 2)
            try:
                run(b"", site)
            except OSError as error:
                assert error.winerror & 0xFFFFFFFF == 0xC000001D, error
            else:
                raise AssertionError(f"preparation guard {site:08X} failed closed")
        print("actual x64: three preparation CALLs replay exact return word or stop before the consumer", flush=True)
    finally:
        assert k.VirtualFree(image, 0, 0x8000)


def frame_offsets():
    """Decode the ELF bytes of the 038645A0 slice loop and prove the RBP offsets the Rust window reads."""
    import re
    import capstone

    with (REPO / "_decomp/ps5-retail/eboot.elf").open("rb") as file, \
            mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as blob:
        read = elf_reader(blob)
        code = read(0x03864704 + PE, 0x03864794 - 0x03864704)
        prologue = read(0x038645A0 + PE, 0x20)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = False
    lines = {i.address: f"{i.mnemonic} {i.op_str}" for i in md.disasm(code, 0x03864704)}
    # push rbp; mov rbp,rsp; five pushes; sub rsp,0x48: locals start at rbp-0x30 (cookie at -0x30).
    assert prologue.startswith(bytes.fromhex("554889e54157415641554154534883ec48"))
    want = {
        0x0386470E: "mov dword ptr [rbp - 0x50], 0",      # running layer base, +6 per probe
        0x03864726: "mov dword ptr [rbp - 0x4c], 2",      # request selector
        0x0386472F: "mov qword ptr [rbp - 0x68], rdx",    # probes left (16 per level)
        0x03864737: "mov qword ptr [rbp - 0x58], rax",    # slice-table index
        0x0386473B: "mov dword ptr [rbp - 0x40], esi",    # first layer = base
        0x0386473E: "mov dword ptr [rbp - 0x48], r14d",   # first mip = level
        0x03864742: "mov dword ptr [rbp - 0x44], 1",      # mip count
        0x03864749: "mov dword ptr [rbp - 0x3c], 6",      # layer count
        0x03864768: "lea rsi, [rbp - 0x4c]",              # request pointer handed to 01BC9780
        0x0386477C: "add dword ptr [rbp - 0x50], 6",
        0x03864780: "dec qword ptr [rbp - 0x60]",
    }
    for address, text in want.items():
        got = lines.get(address)
        assert got == text, f"{address:08X}: {got!r} != {text!r}"
    # the Rust window reads exactly these offsets
    source = (REPO / "crates/skylinevice-arena-host/src/sched/startup_row180_c26.rs").read_text(encoding="utf8")
    offsets = dict(index=0x58, base=0x50, selector=0x4C, level=0x48, mips=0x44, layers=0x3C)
    assert offsets == {k: v for k, v in c26.FRAME.items()}
    for name, off in (("index", 0x58), ("base", 0x50), ("selector", 0x4C), ("level", 0x48),
                      ("mips", 0x44), ("layers", 0x3C)):
        assert re.search(rf"0x{off:02X}\b", source), f"Rust window does not read rbp-0x{off:X}"
    print("RBP frame offsets of the slice window re-validated from the ELF bytes", flush=True)


def run_cargo():
    import shutil
    import tempfile

    source = REPO / "crates/skylinevice-arena-host"
    scratch = Path(os.environ["LOCALAPPDATA"]) / "hermes/cache/scratch"
    with tempfile.TemporaryDirectory(prefix="c26rd2-build-", dir=scratch) as name:
        tree = Path(name)
        shutil.copytree(source / "src", tree / "src")
        shutil.copy2(_SV_ROOT / "Cargo.lock", tree / "Cargo.lock")
        manifest = (source / "Cargo.toml").read_text().replace("../../native-streaming", (REPO / "crates/skylinevice-native-streaming").as_posix())
        manifest = manifest.replace("../../render-capture", (REPO / "crates/skylinevice-render-capture").as_posix())
        (tree / "Cargo.toml").write_text(manifest)
        chokes = tree / "src/prim/startup_reader_chokes.rs"
        text = chokes.read_text()
        anchor = "    if let Some(binding) = owners::probe(image, record, field)? {"
        glue = ("    if let Some(binding) = crate::startup_row180_c26::resolve_reader_token(image, record)? {\n"
                "        return Ok(Probe::Native(binding));\n"
                "    }\n")
        assert text.count(anchor) == 1
        if glue not in text:
            chokes.write_text(text.replace(anchor, glue + anchor))
        common = ["--locked", "--release", "--manifest-path", str(tree / "Cargo.toml"),
                  "--target-dir", str(REPO / "target/wk-c26rd2")]
        env = {**os.environ, "VK_LOADER_LAYERS_DISABLE": "~implicit~",
               "CARGO_BUILD_JOBS": "2", "CMAKE_BUILD_PARALLEL_LEVEL": "1"}
        subprocess.run(["cargo", "test", *common, "--lib", "startup_row180_c26", "--",
                        "--include-ignored", "--nocapture"], cwd=REPO, check=True, timeout=1800, env=env)
        subprocess.run(["cargo", "build", *common], cwd=REPO, check=True, timeout=1800, env=env)


def witness_preflight():
    import csv
    import re

    witness = REPO / "target/census/c26-witness.cdb"
    lines = [line for line in witness.read_text().splitlines() if line.startswith("bp ")]
    sites = {}
    for line in lines:
        m = re.search(r"^bp (?:/1 )?retail\+0x([0-9A-F]{8}).*\bva=([0-9A-F]{8})\b", line)
        assert m and line.endswith('gc"'), line
        rva, site = (int(value, 16) for value in m.groups())
        assert rva == site + PE and site not in sites
        assert all(field in line for field in ("@$tid", "@rcx", "@rdx", "@rdi", "by(retail+0x0BEE56EC)"))
        sites[site] = line
    with (REPO / "target/wk-c23c26/c26-reader-classification.tsv").open(newline="") as ledger:
        lut = {int(row["site_elf_va"], 16) for row in csv.DictReader(ledger, delimiter="\t") if row["cell"] == "0D6FF3F8"}
    setters = {0x0164F817, 0x01653502, 0x06427633}
    expected = lut | setters | {0x03864862, 0x064720FB, 0x03864662, 0x03863E50, 0x064D8988,
                      0x0647261D, 0x06472622, 0x02D73FC0, 0x064729A0,
                      0x019886AF, 0x0113C923, 0x01A21276}
    assert sites.keys() == expected
    with (REPO / "_decomp/ps5-retail/eboot.elf").open("rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as blob:
        read = elf_reader(blob)
        for site in lut | {0x03864862, 0x064720FB}:
            raw = read(site + PE, 7)
            assert raw[:2] in (b"\x48\x8b", b"\x4c\x8b") and raw[2] & 0xC7 == 5
            assert site + 7 + struct.unpack_from("<i", raw, 3)[0] == 0x0D6FF3F8
        for site in setters:
            assert read(site + PE, 6) == bytes.fromhex("ff90d8000000")
        for site, callee in ((0x03864662, 0x03864800), (0x064D8988, 0x03863E50), (0x0647261D, 0x038645A0)):
            raw = read(site + PE, 5)
            assert raw[0] == 0xE8 and site + 5 + struct.unpack_from("<i", raw, 1)[0] == callee
    print(f"witness preflight: {len(sites)} unique translated breakpoints; {len(lut)} operational LUT reads")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=REPO / "target/wk-c26rd2")
    parser.add_argument("--cargo", action="store_true")
    args = parser.parse_args()
    witness_preflight()
    frame_offsets()
    preflight(args.out)
    if args.cargo:
        run_cargo()


if __name__ == "__main__":
    sys.path.insert(0, str(_SV_START))
    main()
