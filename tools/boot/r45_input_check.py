#!/usr/bin/env python3
"""Native sv-input arming check and post-boot summary (round 45, l3). Diagnostic only.

  py -3.12 -I tools/boot/r45_input_check.py pre  <staged retail.exe> [<skylinevice_arena.dll>]
  py -3.12 -I tools/boot/r45_input_check.py post <batch log base, e.g. target/ps5-menu-r43-witness>

``pre`` fails (exit 1) unless every engine pad/user call site listed in
installers/input/attach_ps5_input.py is a retargeted ``E8`` call (not the stock import-stub
call) and the PE imports every sv_input_* export (and the DLL exports them, when given). A stock
libScePad PE would otherwise boot silently with no native input.

``post`` summarises what proved native input reached the title: the owner/bind lines, the
``SV_INPUT_TRACE`` pad calls (needs SV_INPUT_TRACE=1 or SKYLINEVICE_TRACE_WITNESS=1) and the
``SV_INPUT_RECORD`` file (a header alone is not evidence that no reads occurred,
particularly for captures whose recorder drained only on the SDL pump).
"""
from __future__ import annotations

import importlib.util
import re
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ELF = Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
PE_DELTA = 0x10000


def _load_input_installer():
    path = ROOT / "tools/title-startup/installers/input/attach_ps5_input.py"
    spec = importlib.util.spec_from_file_location("attach_ps5_input", path)
    assert spec and spec.loader
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def pre(pe_path: Path, dll_path: Path | None) -> int:
    sys.path.insert(0, str(HERE))
    import r25_witness_gen as g

    inp = _load_input_installer()
    pe = g.Pe(pe_path)
    elf = g.Elf(ELF)
    bad = []
    for site, _stub, owner in inp.SITES:
        stock, now = elf.read(site, 5), pe.read(site + PE_DELTA, 5)
        if now is None or now == stock or now[0] != 0xE8:
            bad.append(f"ELF {site:08X} ({owner}) still stock/unpatched: {None if now is None else now.hex()}")
    blob = pe_path.read_bytes()
    missing = [s.decode() for s in inp.EXPORTS if s not in blob]
    if missing:
        bad.append(f"PE does not import: {missing}")
    if dll_path is not None:
        dll = dll_path.read_bytes()
        lacking = [s.decode() for s in inp.EXPORTS if s not in dll]
        if lacking:
            bad.append(f"arena DLL does not export: {lacking}")
    for line in bad:
        print("INPUT-NOT-ARMED", line)
    print(f"input arming: {len(inp.SITES) - sum('still stock' in b for b in bad)}/{len(inp.SITES)} call sites retargeted, "
          f"{len(inp.EXPORTS)} exports -> {'FAIL' if bad else 'ok'}")
    return 1 if bad else 0


def post(base: Path) -> int:
    err = Path(f"{base}.log.err")
    blob = err.read_bytes() if err.exists() else b""
    encoding = "utf-16-le" if blob.startswith(b"\xff\xfe") or blob[1:2] == b"\x00" else "utf-8-sig"
    text = blob.decode(encoding, errors="replace")
    # stderr from several threads interleaves mid-line; match on the stable prefixes.
    for pat in (r"sv-input owner started[^\n]*", r"sv-input window bound[^\n]*", r"sv-input bound port[^\n]*",
                r"sv-input gamepad removed[^\n]*", r"SV_INPUT_RECORD[^\n]*"):
        for m in re.findall(pat, text):
            print(m)
    traces = re.findall(r"SV_INPUT_TRACE [^\n]*", text)
    print(f"SV_INPUT_TRACE lines: {len(traces)}")
    for tag in ("pump_complete", "gamepad_button", "pad_publish", "scePadReadState"):
        lines = [line for line in traces if line.startswith(f"SV_INPUT_TRACE {tag} ")]
        print(f"{tag}: {len(lines)} trace lines")
        for line in lines[-8:]:
            print("  ", line)
    rec = Path(f"{base}.pad-record.txt")
    if rec.exists():
        rows = rec.read_text().splitlines()
        print(f"pad record: {max(len(rows) - 1, 0)} state rows")
        if len(rows) <= 1:
            print("  header only: no recorded samples; check read and pump traces independently")
        for row in rows[1:9]:
            print("  ", row)
    else:
        print("pad record: absent (SV_INPUT_RECORD not set)")
    reads = [t for t in traces if "scePadReadState" in t and "connected=" in t]
    print("VERDICT:", "title pad reads reached sv-input" if reads else
          "NO title pad read observed (title never reached pad update 0x084123B0 / 0x06F525F0, or tracing off)")
    return 0


if __name__ == "__main__":
    if len(sys.argv) >= 3 and sys.argv[1] == "pre":
        sys.exit(pre(Path(sys.argv[2]), Path(sys.argv[3]) if len(sys.argv) > 3 else None))
    if len(sys.argv) == 3 and sys.argv[1] == "post":
        sys.exit(post(Path(sys.argv[2])))
    print(__doc__)
    sys.exit(2)
