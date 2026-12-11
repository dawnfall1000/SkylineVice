"""r409: BeginRenderPhaseJob 011F6070 and EndRenderPhaseJob 011F61E0 are entry cuts to the shared native pair.

Checks on the combined attach of the baseline PE (independent ELF literals):
1. The ELF entry bytes of both functions and every rel32 call/jump to them (all callers, whole
   executable segments) are stock ELF bytes; the caller windows are not patched by the attach
   (the call sites and their return continuation are byte-identical to the baseline PE).
2. Each entry holds ``jmp thunk`` + nop padding; the thunk is ``lea rcx|rdi,[PE base]; jmp [IAT slot]``
   of the matching export; every other byte of both bodies equals the baseline PE.

usage: py -3.12 tools/title-startup/tests/sched/test_ps5_render_phase_cuts.py [--stock-pe PE] [--elf ELF]
"""

import argparse
import os
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup/tests/post"))
from test_ps5_decoration_scene_lists_cut import elf_bytes, import_slot, pe_bytes  # noqa: E402

PE_DELTA = 0x10000
ENTRY_BYTES = bytes.fromhex("554889e54157")
BEGIN, BEGIN_END = 0x011F6070, 0x011F61B3
END, END_END = 0x011F61E0, 0x011F6F5B
CUTS = (
    (BEGIN, BEGIN_END, b"skylinevice_begin_render_phase_job", bytes.fromhex("488d0d")),
    (END, END_END, b"skylinevice_end_render_phase_job", bytes.fromhex("488d3d")),
)
MIN_CALLERS = {BEGIN: 33, END: 58}


def exec_segments(elf):
    phoff, = struct.unpack_from("<Q", elf, 0x20)
    ent, num = struct.unpack_from("<HH", elf, 0x36)
    out = []
    for i in range(num):
        t, flags, off, v, _, fs, _, _ = struct.unpack_from("<IIQQQQQQ", elf, phoff + ent * i)
        if t == 1 and flags & 1:
            out.append((v, elf[off:off + fs]))
    return out


def callers(segments, target):
    """VAs of every `call/jmp rel32` to `target`."""
    found = []
    for base, blob in segments:
        for m in re.finditer(b"[\xe8\xe9]", blob):
            p = m.start()
            if p + 5 <= len(blob) and base + p + 5 + struct.unpack_from("<i", blob, p + 1)[0] == target:
                found.append(base + p)
    return found


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--stock-pe", type=Path,
                    default=Path(os.environ.get("SKYLINEVICE_BASELINE_PE", "D:/SkylineVice/target/ps5-boot-current/retail.exe")))
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    args = ap.parse_args()
    elf, stock = args.elf.read_bytes(), args.stock_pe.read_bytes()
    segments = exec_segments(elf)
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "attached.exe"
        subprocess.run([sys.executable, str(ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"),
                        str(args.stock_pe), str(out)], check=True, cwd=ROOT)
        staged = out.read_bytes()
    for entry, end, export, lea in CUTS:
        assert elf_bytes(elf, entry, len(ENTRY_BYTES)) == ENTRY_BYTES, f"ELF entry {entry:#x}"
        assert pe_bytes(stock, entry + PE_DELTA, len(ENTRY_BYTES)) == ENTRY_BYTES, f"baseline entry {entry:#x}"
        sites = callers(segments, entry)
        assert len(sites) >= MIN_CALLERS[entry], f"{entry:#x}: only {len(sites)} callers"
        for site in sites:
            assert pe_bytes(staged, site + PE_DELTA, 5) == pe_bytes(stock, site + PE_DELTA, 5), f"caller {site:#x} patched"
        head = pe_bytes(staged, entry + PE_DELTA, len(ENTRY_BYTES))
        assert head[0] == 0xE9 and head[5:] == b"\x90" * (len(ENTRY_BYTES) - 5), head.hex()
        thunk = entry + PE_DELTA + 5 + struct.unpack_from("<i", head, 1)[0]
        body = pe_bytes(staged, thunk, 13)
        assert body[:3] == lea and thunk + 7 + struct.unpack_from("<i", body, 3)[0] == 0, "lea of the PE base"
        assert body[7:9] == b"\xff\x25", "tail jump through the IAT"
        slot = thunk + 13 + struct.unpack_from("<i", body, 9)[0]
        assert slot == import_slot(staged, export), f"IAT slot {slot:#x} for {export!r}"
        lo = entry + len(ENTRY_BYTES)
        got, want = pe_bytes(staged, lo + PE_DELTA, end - lo), pe_bytes(stock, lo + PE_DELTA, end - lo)
        patched = [lo + i for i, (a, b) in enumerate(zip(got, want)) if a != b]
        assert not patched, f"patched inside {entry:#x}: " + " ".join(f"{va:08X}" for va in patched[:16])
        print(f"{entry:08X} entry cut -> {export.decode()}; {len(sites)} callers stock; body {end - lo:#x} bytes stock")


if __name__ == "__main__":
    main()
