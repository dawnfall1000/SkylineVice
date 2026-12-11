#!/usr/bin/env python3
"""S4 MD-1..MD-4 mechanical-lift pattern table (GPU-free, read-only on the ELF).

Scans the disassembly of the MIXED model drivers and classifies every call site
and every renderer-context access into the S4 pattern ids:

  P1  post-draw wait/rollover bracket     call RolloverRendererCommandContext 011F7180
                                          (+ WaitRendererWorkerSemaphoreOnce 011F7020)
  P2  inline class-0/3 bind store         store to [ctx + 0x40 + 8*slot] / [ctx + 0x5540 + ...]
                                          (also counts `+0xE780` pool clears)
  P3  UpdateCameraConstantBinding         call 0196D630
  P4  weak-cell call                      call 0x0
  P5  renderer call -> native op          calls in RENDERER_CALLS
  P6  TLS cell access                     fs:[0]-relative loads/stores kept as title memory
  P7  ctx+0x12110 context id read         [reg + 0x12110]
  G   game-core callee (stays a stock ELF call)

Output: crates/skylinevice-arena-host/src/prim/native_geometry/lift_table.rs
(`(site_va, driver, pattern, callee)` rows + per-driver census consts).

Usage: python -I tools/census/md_lift_patterns.py [ELF] [OUT]
"""
from __future__ import annotations

import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ELF = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
OUT = Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / "crates/skylinevice-arena-host/src/prim/native_geometry/lift_table.rs"

# (entry, end, id) from the pseudo-C headers.
DRIVERS = [
    (0x002E88C0, 0x002EB080, "MD1"),
    (0x002FE400, 0x002FFFE8, "MD2"),
    (0x00309B60, 0x0031264A, "MD3A"),
    (0x00316860, 0x0031CB36, "MD3B"),
    (0x0031E420, 0x00322D74, "MD4"),
]

# RolloverRendererCommandContext, WaitRendererWorkerSemaphoreOnce and the inlined
# sceKernelWaitSema of the same bracket.
ROLLOVER = {0x011F7180, 0x011F7020, 0x08F675F0}
CAMERA = {0x0196D630}
RENDERER_CALLS = {
    0x00312A10: "PrepareGeometryMeshletDispatch",
    0x0009B250: "RunRetailPassDrawIndirectAndDispatch_9B250",
    0x00301320: "RunRetailItemPassDrawIndirectAndDispatch_301320",
    0x00313920: "DrawModelGeometryRanges",
    0x002E2040: "DrawGeometryItemVisibilityIndirect",
    0x002DD270: "DrawVisibilityBufferScheduledPart",
    0x002D7A50: "DrawDrawableModelPartsByLod",
    0x002EBB00: "ApplyEffectTechniqueBindingsToContext",
    0x00090520: "PublishTransientConstants",
    0x002EC5A0: "PublishGeometryConstants_2EC5A0",
    0x001537B0: "WriteComputeScalarArguments",
    0x0006E830: "RendererDrawAuto",
    0x0008DF30: "RendererDrawIndexed",
    0x00300190: "EmitRetailInstancedIndexedDraw",
    0x000115B0: "EmitRetailDrawIndirect_115B0",
    0x00920B80: "RecordScheduledItemComputeDispatch",
    # 002EB080 keeps title CPU camera stores; internal bc-camera cut owns its renderer half (G).
    0x084E1F50: "sub_84E1F50",
    0x084E2C40: "sub_84E2C40",
    0x0023F890: "RecordResourceAccessBookkeeping",
    0x038B01D0: "sub_38B01D0",
    0x038B0000: "sub_38B0000",
    0x02601860: "sub_2601860",
    0x040094A0: "FrameConstants_40094A0",
}

CALL = re.compile(r"^\s*([0-9a-f]+):\s+call\s+0x([0-9a-f]+)")
CTX_STORE = re.compile(r"^\s*([0-9a-f]+):\s+mov\s+qword ptr \[r\w+ \+ 8\*r\w+ \+ 0x(40|5540)\],")
POOL = re.compile(r"^\s*([0-9a-f]+):\s+mov\s+qword ptr \[r\w+ \+ 8\*r\w+ \+ 0xe780\], 0x0")
CTXID = re.compile(r"^\s*([0-9a-f]+):\s+.*\[r\w+ \+ 0x12110\]")
TLS = re.compile(r"^\s*([0-9a-f]+):\s+mov\s+\w+, qword ptr fs:\[0x0\]")


def console_imports() -> set[int]:
    """PLT stubs of libSceAgc* from the exported IDA comments (P5: replaced by a native op)."""
    comments = Path("D:/SkylineVice/_decomp-text/ps5-retail/comments.tsv")
    out = set()
    for line in comments.read_text(encoding="utf-8", errors="replace").splitlines():
        m = re.match(r"^([0-9A-F]{8})\tfunc_rpt\tplt (\S+?)/", line)
        if m and m[2].startswith("libSceAgc"):
            out.add(int(m[1], 16))
    return out


CONSOLE = console_imports()


def disasm(start: int, end: int) -> list[str]:
    out = subprocess.run(
        ["llvm-objdump", "-d", "-M", "intel", "--no-show-raw-insn",
         f"--start-address={start:#x}", f"--stop-address={end:#x}", str(ELF)],
        check=True, capture_output=True, text=True).stdout
    return out.splitlines()


def classify(start: int, end: int, name: str):
    rows = []
    for line in disasm(start, end):
        if m := CALL.match(line):
            site, target = int(m[1], 16), int(m[2], 16)
            if target in ROLLOVER:
                rows.append((site, name, "P1", target))
            elif target in CAMERA:
                rows.append((site, name, "P3", target))
            elif target == 0:
                rows.append((site, name, "P4", 0))
            elif target in RENDERER_CALLS or target in CONSOLE:
                rows.append((site, name, "P5", target))
            else:
                rows.append((site, name, "G", target))
        elif m := CTX_STORE.match(line):
            rows.append((int(m[1], 16), name, "P2", 0))
        elif m := POOL.match(line):
            rows.append((int(m[1], 16), name, "P2", 0xE780))
        elif m := CTXID.match(line):
            rows.append((int(m[1], 16), name, "P7", 0))
        elif m := TLS.match(line):
            rows.append((int(m[1], 16), name, "P6", 0))
    return rows


def main() -> None:
    rows = []
    for start, end, name in DRIVERS:
        rows += classify(start, end, name)
    census = Counter((r[1], r[2]) for r in rows)
    lines = [
        "// @generated by tools/census/md_lift_patterns.py from the retail ELF; do not edit.",
        "//! S4 MD-1..MD-4 mechanical-lift pattern table: one row per classified site.",
        "",
        "use super::{Driver, Pattern};",
        "",
        "/// `(site VA, driver, pattern, call target or 0)`.",
        f"pub(crate) static LIFT_SITES: [(u32, Driver, Pattern, u32); {len(rows)}] = [",
    ]
    for site, name, pat, target in rows:
        lines.append(f"    (0x{site:08X}, Driver::{name}, Pattern::{pat}, 0x{target:08X}),")
    lines.append("];")
    lines.append("")
    lines.append("/// Per-driver census `(driver, pattern, count)` at generation time.")
    keys = sorted(census)
    lines.append(f"pub(crate) static LIFT_CENSUS: [(Driver, Pattern, u32); {len(keys)}] = [")
    for name, pat in keys:
        lines.append(f"    (Driver::{name}, Pattern::{pat}, {census[(name, pat)]}),")
    lines.append("];")
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    for key in keys:
        print(*key, census[key])


if __name__ == "__main__":
    main()
