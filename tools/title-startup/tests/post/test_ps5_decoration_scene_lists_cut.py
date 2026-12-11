"""r393: ProcessRetailDecorationSceneLists 02BB3BA0 is one entry cut to the native owner.

Checks on the combined attach of the baseline PE (independent ELF literals):
1. The ELF entry bytes (push rbp .. sub rsp,0A08h) and the three stock call sites
   (0113C964, 02BB3B8F, 05308CA5 ``call 02BB3BA0``) match; the callers' lock/gate and unlock
   windows are byte-identical to the baseline after attach.
2. 02BB3BA0 holds ``jmp thunk`` + nop padding; the thunk is exactly
   ``mov rsi,rdi; lea rdi,[image base]; jmp [IAT slot of skylinevice_decoration_scene_lists]``.
3. Every other byte of 02BB3BA0..02BB7C66 equals the baseline PE: the former frontier guards
   (02BB3BCF, 02BB3BE7, 02BB3C82, 02BB3CB4, 02BB3EFA, 02BB3F73, 02BB7901, 02BB793F, 02BB799C),
   the mode bridges (02BB3CD4, 02BB791B) and the in-body sites of other installers
   (02BB6032, 02BB7083, 02BB7418, 02BB7577) are no longer patched.

usage: py -3.12 tools/title-startup/tests/post/test_ps5_decoration_scene_lists_cut.py [--stock-pe PE] [--elf ELF]
"""

import argparse
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
PE_DELTA = 0x10000
ENTRY = 0x02BB3BA0
END = 0x02BB7C66
ENTRY_BYTES = bytes.fromhex("554889e54157415641554154534881ec080a0000")
EXPORT = b"skylinevice_decoration_scene_lists"
# (call site, window start, window end): lock/gate .. unlock of each caller.
CALLERS = (
    (0x0113C964, 0x0113C964, 0x0113C970),
    (0x02BB3B8F, 0x02BB3B70, 0x02BB3B9A),
    (0x05308CA5, 0x05308C80, 0x05308CB1),
)
FORMER = (0x02BB3BCF, 0x02BB3BE7, 0x02BB3C82, 0x02BB3CB4, 0x02BB3CD4, 0x02BB3EFA, 0x02BB3F73,
          0x02BB6032, 0x02BB7083, 0x02BB7418, 0x02BB7577, 0x02BB7901, 0x02BB791B, 0x02BB793F,
          0x02BB799C)


def elf_bytes(data, va, size):
    phoff, = struct.unpack_from("<Q", data, 0x20)
    ent, num = struct.unpack_from("<HH", data, 0x36)
    for i in range(num):
        t, _, off, v, _, fs, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + ent * i)
        if t == 1 and v <= va < v + fs:
            return data[off + va - v:off + va - v + size]
    raise ValueError(hex(va))


def pe_bytes(data, rva, size):
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count, = struct.unpack_from("<H", data, pe + 6)
    first = pe + 24 + struct.unpack_from("<H", data, pe + 20)[0]
    for i in range(count):
        vsize, va, rawsize, raw = struct.unpack_from("<IIII", data, first + 40 * i + 8)
        if va <= rva < va + max(vsize, rawsize):
            return data[raw + rva - va:raw + rva - va + size]
    raise ValueError(hex(rva))


def import_slot(staged, name):
    """IAT RVA of `name` in the arena import (the attach appends one DLL import)."""
    pe = struct.unpack_from("<I", staged, 0x3C)[0]
    magic, = struct.unpack_from("<H", staged, pe + 24)
    assert magic == 0x20B
    imports_rva, _ = struct.unpack_from("<II", staged, pe + 24 + 112 + 8)
    at = imports_rva
    while True:
        lookup, _, _, _, thunks = struct.unpack("<IIIII", pe_bytes(staged, at, 20))
        if lookup == 0 and thunks == 0:
            break
        k = 0
        while True:
            entry, = struct.unpack("<Q", pe_bytes(staged, lookup + 8 * k, 8))
            if entry == 0:
                break
            if not entry >> 63:
                hint_name = pe_bytes(staged, (entry & 0x7FFFFFFF) + 2, len(name) + 1)
                if hint_name == name + b"\0":
                    return thunks + 8 * k
            k += 1
        at += 20
    raise AssertionError(f"{name!r} not imported")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stock-pe", type=Path,
                    default=Path(os.environ.get("SKYLINEVICE_BASELINE_PE", "D:/SkylineVice/target/ps5-boot-current/retail.exe")))
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    args = ap.parse_args()
    elf, stock = args.elf.read_bytes(), args.stock_pe.read_bytes()
    assert elf_bytes(elf, ENTRY, len(ENTRY_BYTES)) == ENTRY_BYTES, "ELF entry"
    for call, _, _ in CALLERS:
        ins = elf_bytes(elf, call, 5)
        assert ins[0] == 0xE8 and call + 5 + struct.unpack_from("<i", ins, 1)[0] == ENTRY, f"ELF call {call:#x}"
    assert pe_bytes(stock, ENTRY + PE_DELTA, len(ENTRY_BYTES)) == ENTRY_BYTES, "baseline entry"
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "attached.exe"
        subprocess.run([sys.executable, str(ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"),
                        str(args.stock_pe), str(out)], check=True, cwd=ROOT)
        staged = out.read_bytes()
    for _, lo, hi in CALLERS:
        assert pe_bytes(staged, lo + PE_DELTA, hi - lo) == pe_bytes(stock, lo + PE_DELTA, hi - lo), f"caller {lo:#x} patched"
    head = pe_bytes(staged, ENTRY + PE_DELTA, len(ENTRY_BYTES))
    assert head[0] == 0xE9 and head[5:] == b"\x90" * (len(ENTRY_BYTES) - 5), head.hex()
    thunk = ENTRY + PE_DELTA + 5 + struct.unpack_from("<i", head, 1)[0]
    body = pe_bytes(staged, thunk, 16)
    assert body[:3] == bytes.fromhex("4889fe"), "rsi = manager"
    assert body[3:6] == bytes.fromhex("488d3d") and thunk + 10 + struct.unpack_from("<i", body, 6)[0] == 0, "rdi = image"
    assert body[10:12] == b"\xff\x25", "tail jump through the IAT"
    slot = thunk + 16 + struct.unpack_from("<i", body, 12)[0]
    assert slot == import_slot(staged, EXPORT), f"IAT slot {slot:#x}"
    lo = ENTRY + len(ENTRY_BYTES)
    got = pe_bytes(staged, lo + PE_DELTA, END - lo)
    want = pe_bytes(stock, lo + PE_DELTA, END - lo)
    patched = [lo + i for i, (a, b) in enumerate(zip(got, want)) if a != b]
    assert not patched, "patched inside 02BB3BA0: " + " ".join(f"{va:08X}" for va in patched[:16])
    for va in FORMER:
        assert va > lo
    print(f"02BB3BA0 entry cut -> skylinevice_decoration_scene_lists; body {END - lo:#x} bytes stock; "
          f"{len(FORMER)} former in-body patches gone; callers stock")


if __name__ == "__main__":
    main()
