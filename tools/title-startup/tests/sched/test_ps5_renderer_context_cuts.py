"""r415: SwitchRetailLegacyCommandRange 011F5120, ResetCameraAndDefaultConstantBinding 011E0630 and
UpdateCameraConstantBinding 0196D630 are entry cuts to shared native functions.

Checks on the combined attach of the baseline PE (independent ELF literals):
1. The ELF and baseline-PE entry bytes of all three functions are ``push rbp; mov rbp,rsp; push r15``
   (stock, no converter TLS shim in the 6-byte window).
2. Every rel32 call/jump to each entry (ELF scan of the executable segments) is classified:
   byte-identical to the baseline in the staged PE (reaches the entry cut), or retargeted by another
   installer (keeps its arm). The retargeted set is pinned (``RETARGETED``): a change is reported.
3. Each entry holds ``jmp thunk`` + nop padding; the thunk is ``lea <image reg>,[PE base]; jmp [IAT]``
   of the matching export; the register follows the stock arguments (rdx / rdi / rsi).
4. Every other byte of the three bodies equals the baseline PE, except the pinned in-body stamps
   that are now unreachable (``BODY_STAMPS``); the two entries are no longer UD2-stamped.

usage: py -3.12 tools/title-startup/tests/sched/test_ps5_renderer_context_cuts.py [--stock-pe PE] [--elf ELF]
       [--attach-arg ARG ...]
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
RANGE, RANGE_END = 0x011F5120, 0x011F5717
RESET, RESET_END = 0x011E0630, 0x011E1148
UPDATE, UPDATE_END = 0x0196D630, 0x0196DC74
CUTS = (
    (RANGE, RANGE_END, b"skylinevice_switch_retail_legacy_command_range", bytes.fromhex("488d15")),
    (RESET, RESET_END, b"skylinevice_reset_camera_and_default_constant_binding", bytes.fromhex("488d3d")),
    (UPDATE, UPDATE_END, b"skylinevice_update_camera_constant_binding", bytes.fromhex("488d35")),
)
MIN_CALLERS = {RANGE: 170, RESET: 16, UPDATE: 49}
# Call sites other installers retarget (their arms keep precedence), pinned from the r415 attach.
RETARGETED = {
    # RenderRetailRegularCallback range select, UI composite B8/B9, the three finish-mode selects,
    # r436: the alternate-output frame-mode select 05308CE4 (S8 cut K0, attach_ps5_alternate_output.py).
    RANGE: {0x0113C9EA, 0x018E5027, 0x018E58EA, 0x01A1E551, 0x06F65207, 0x06F70AF5, 0x05308CE4},
    RESET: set(),
    UPDATE: set(),
}
# Stamps inside a cut body (unreachable once the entry is cut): VA -> length.
BODY_STAMPS = {
    0x011E0C2F: 7,  # select_zero_camera_constant_record_for_reset (lea rcx, CameraTrailingConstantRecord)
    0x0196D692: 7,  # load_camera_trailing_record_for_context_constants (same record, 0196D630 zero-mask arm)
}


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
    ap.add_argument("--attach-arg", action="append", default=[], help="extra attach_ps5_arena.py flag (repeatable)")
    args = ap.parse_args()
    elf, stock = args.elf.read_bytes(), args.stock_pe.read_bytes()
    segments = exec_segments(elf)
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "attached.exe"
        subprocess.run([sys.executable, str(ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py"),
                        str(args.stock_pe), str(out), *args.attach_arg], check=True, cwd=ROOT)
        staged = out.read_bytes()
    failures = []
    for entry, end, export, lea in CUTS:
        assert elf_bytes(elf, entry, len(ENTRY_BYTES)) == ENTRY_BYTES, f"ELF entry {entry:#x}"
        assert pe_bytes(stock, entry + PE_DELTA, len(ENTRY_BYTES)) == ENTRY_BYTES, f"baseline entry {entry:#x}"
        sites = callers(segments, entry)
        assert len(sites) >= MIN_CALLERS[entry], f"{entry:#x}: only {len(sites)} callers"
        reach, retargeted = [], set()
        for site in sites:
            if pe_bytes(staged, site + PE_DELTA, 5) == pe_bytes(stock, site + PE_DELTA, 5):
                reach.append(site)
            else:
                retargeted.add(site)
        if retargeted != RETARGETED[entry]:
            failures.append(f"{entry:08X}: retargeted callers changed: now {sorted(f'{s:08X}' for s in retargeted)}, "
                            f"pinned {sorted(f'{s:08X}' for s in RETARGETED[entry])}")
        head = pe_bytes(staged, entry + PE_DELTA, len(ENTRY_BYTES))
        assert head[0] == 0xE9 and head[5:] == b"\x90" * (len(ENTRY_BYTES) - 5), head.hex()
        thunk = entry + PE_DELTA + 5 + struct.unpack_from("<i", head, 1)[0]
        body = pe_bytes(staged, thunk, 13)
        assert body[:3] == lea and thunk + 7 + struct.unpack_from("<i", body, 3)[0] == 0, f"{entry:#x}: lea of the PE base"
        assert body[7:9] == b"\xff\x25", "tail jump through the IAT"
        slot = thunk + 13 + struct.unpack_from("<i", body, 9)[0]
        assert slot == import_slot(staged, export), f"IAT slot {slot:#x} for {export!r}"
        lo = entry + len(ENTRY_BYTES)
        got, want = pe_bytes(staged, lo + PE_DELTA, end - lo), pe_bytes(stock, lo + PE_DELTA, end - lo)
        allowed = {va + i for va, n in BODY_STAMPS.items() for i in range(n)}
        patched = [lo + i for i, (a, b) in enumerate(zip(got, want)) if a != b and lo + i not in allowed]
        assert not patched, f"patched inside {entry:#x}: " + " ".join(f"{va:08X}" for va in patched[:16])
        print(f"{entry:08X} entry cut -> {export.decode()}: {len(sites)} rel32 callers, {len(reach)} reach the entry, "
              f"{len(retargeted)} retargeted elsewhere {sorted(f'{s:08X}' for s in retargeted)}; body {end - lo:#x} bytes stock")
    if failures:
        raise SystemExit("\n".join(failures))


if __name__ == "__main__":
    main()
