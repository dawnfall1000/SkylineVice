#!/usr/bin/env python3
"""GPU-free static check: roles of the 25 F-table reader clones (r23-p7).

Reads only the original retail ELF (default `_decomp/ps5-retail/eboot.elf`; pass another path as argv[1]).
For each clone window of `attach_ps5_seeded_uniform_guards.SITES` (+ the lowered 0008EB34) it
  * checks the original bytes,
  * finds the enclosing function from the `.eh_frame_hdr` FDE table (not a prologue heuristic),
  * classifies the function by the AGC packet import stubs it calls (the console-boundary operation it emits),
  * asserts the role table below (the evidence for `target/census/p7-f-table-reader-roles.tsv`).
`--write PATH` writes the TSV. Nothing is executed; no title, no GPU.

    py -3.12 tools/title-startup/tests/prim/test_ps5_f_table_roles.py [eboot.elf] [--write out.tsv]
"""

import bisect
import re
import struct
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup"))
from installers.prim.attach_ps5_seeded_uniform_guards import SITES  # noqa: E402

# AGC import stubs (ELF VA -> name), from the menu-x1 boundary table.
STUBS = {
    0x08F68F30: "CbDispatch",
    0x08F68FB0: "AcbCondExec",
    0x08F68FC0: "AcbDispatchIndirect",
    0x08F69090: "DcbCondExec",
    0x08F690D0: "DcbSetShRegistersIndirect",
    0x08F69120: "DcbDispatchIndirect",
    0x08F69130: "DcbDrawIndexAuto",
    0x08F69140: "DcbDrawIndex",
    0x08F69150: "DcbDrawIndirect",
    0x08F69160: "DcbDrawIndexIndirect",
    0x08F69180: "DcbSetBaseIndirectArgs",
}
LOWERED_SITE = 0x0008EB34
LOWERED_BYTES = "4883c2184889d6"

# function start -> (role, entry owner or "-", note)
ROLES = {
    0x0001F280: ("draw-index-auto", "menu_emitters DIRECT_AUTO entry", "clone only reached on stock replay of a declined native draw"),
    0x0006E830: ("draw-auto/quad", "reader_draws OP_DRAW_AUTO entry", "lowered; clone only on replay"),
    0x00074A50: ("draw-rectangle", "menu_emitters RECTANGLE entry", "clone only reached on stock replay"),
    0x0008DF30: ("draw-indexed", "reader_draws OP_DRAW_INDEXED entry", "lowered; guarded by attach_ps5_seeded_uniform"),
    0x000115B0: ("draw-indirect", "-", "SetBaseIndirectArgs+DrawIndirect; args object in rsi"),
    0x00014620: ("draw-indirect", "-", "same shape as 000115B0"),
    0x0006B7D0: ("draw-indirect", "-", "same shape as 000115B0"),
    0x00071980: ("draw-index-indirect", "-", "SetBaseIndirectArgs+DrawIndexIndirect"),
    0x001279C0: ("draw-index-indirect", "-", "same shape as 00071980"),
    0x0012B530: ("draw-indexed-camera", "-", "DrawIndex with camera activation (ActivateCameraForRendererWorker)"),
    0x0009B250: ("pass-runner draw-indirect+dispatch", "-", "3 DrawIndirect, 2 CbDispatch, SetShRegistersIndirect"),
    0x002E2040: ("pass-runner draw-indirect+dispatch", "-", "2 DrawIndirect, 1 CbDispatch"),
    0x00301320: ("pass-runner draw-indirect+dispatch", "-", "2 DrawIndirect, 1 CbDispatch; not 00300190 (instanced index entry)"),
    0x000500F0: ("compute-dispatch", "-", "SetShRegistersIndirect+CbDispatch"),
    0x000AF2A0: ("compute-dispatch", "-", "SetShRegistersIndirect+CbDispatch (+AcbCondExec)"),
    0x000B55E0: ("compute-dispatch", "-", "SetShRegistersIndirect+CbDispatch; copy op 0026A900 x11"),
    0x000F22A0: ("compute-dispatch", "-", "2 CbDispatch, RecordScheduledItemComputeDispatch"),
    0x001236D0: ("compute-dispatch", "-", "SetShRegistersIndirect+CbDispatch"),
    0x0014D220: ("compute-dispatch", "menu_emitters DISPATCH 00920B80 is a callee", "RecordScheduledItemComputeDispatch x7"),
    0x00B76890: ("acb-helper", "-", "AcbCondExec only, no draw/dispatch packet (p3 ACB scope)"),
    0x01208090: ("constant-binding helper", "-", "no AGC packet; SelectRetailFrameRotatingRootBindings / UploadRetailRotatingFrameConstantRows"),
    0x012094F0: ("constant-binding helper", "-", "no AGC packet; small (0x24e)"),
}


def load(path):
    f = Path(path).read_bytes()
    po = struct.unpack_from("<Q", f, 0x20)[0]
    n = struct.unpack_from("<H", f, 0x38)[0]
    loads, eh = [], None
    for i in range(n):
        t, _fl, off, va, _pa, fs, _ms, _al = struct.unpack_from("<IIQQQQQQ", f, po + i * 56)
        if t == 1:
            loads.append((va, fs, off))
        if t == 0x6474E550:
            eh = (va, off)
    return f, loads, eh


def read(f, loads, va, size):
    for v, fs, off in loads:
        if v <= va < v + fs:
            return f[off + va - v : off + va - v + size]
    raise ValueError(f"unmapped {va:#x}")


def functions(f, eh):
    va, off = eh
    ver, _fenc, cenc, tenc = struct.unpack_from("<BBBB", f, off)
    assert (ver, cenc, tenc) == (1, 0x03, 0x3B)
    count = struct.unpack_from("<I", f, off + 8)[0]
    table = sorted(
        (a + va, b + va) for a, b in (struct.unpack_from("<ii", f, off + 12 + 8 * i) for i in range(count))
    )
    return [t[0] for t in table], [t[1] for t in table], va, off


def fde_range(f, loads_eh, fde_va):
    va, off = loads_eh
    o = fde_va - va + off
    initial = struct.unpack_from("<i", f, o + 8)[0] + fde_va + 8
    return initial, struct.unpack_from("<I", f, o + 12)[0]


def agc_calls(f, loads, start, end):
    code = read(f, loads, start, end - start)
    counts = Counter()
    for m in re.finditer(rb"[\xe8\xe9]", code):
        i = m.start()
        if i + 5 > len(code):
            continue
        target = (start + i + 5 + struct.unpack_from("<i", code, i + 1)[0]) & 0xFFFFFFFF
        if target in STUBS:
            counts[STUBS[target]] += 1
    return counts


def main(argv):
    write = None
    args = []
    it = iter(argv)
    for a in it:
        if a == "--write":
            write = next(it)
        else:
            args.append(a)
    elf = args[0] if args else str(ROOT / "_decomp/ps5-retail/eboot.elf")
    f, loads, eh = load(elf)
    starts, fdes, eh_va, eh_off = functions(f, eh)
    rows, bad = [], []
    sites = [(LOWERED_SITE, LOWERED_BYTES, "rdx")] + list(SITES)
    for site, raw, reg in sites:
        if read(f, loads, site, len(raw) // 2) != bytes.fromhex(raw):
            bad.append(f"window bytes differ at {site:#x}")
            continue
        i = bisect.bisect_right(starts, site) - 1
        start, length = fde_range(f, (eh_va, eh_off), fdes[i])
        if not start <= site < start + length:
            bad.append(f"{site:#x} outside its FDE")
            continue
        role = ROLES.get(start)
        if role is None:
            bad.append(f"{site:#x}: function {start:#x} has no role entry")
            continue
        packets = agc_calls(f, loads, start, start + length)
        rows.append((site, reg, start, start + length, role, packets))
    # Role claims that are derivable from the packets must agree with the table.
    for site, _reg, start, _end, (role, _o, _n), packets in rows:
        if "draw-indirect" == role:
            assert packets["DcbDrawIndirect"] >= 1 and packets["DcbSetBaseIndirectArgs"] >= 1, hex(start)
        if "draw-index-indirect" == role:
            assert packets["DcbDrawIndexIndirect"] >= 1, hex(start)
        if role == "draw-index-auto":
            assert packets["DcbDrawIndexAuto"] >= 1 and not packets["DcbDrawIndirect"], hex(start)
        if role == "compute-dispatch":
            assert packets["CbDispatch"] >= 1 and not packets["DcbDrawIndirect"], hex(start)
        if role.startswith("pass-runner"):
            assert packets["DcbDrawIndirect"] >= 1 and packets["CbDispatch"] >= 1, hex(start)
        if role == "constant-binding helper":
            assert not packets, hex(start)
    if bad:
        print("\n".join(bad))
        return 1
    assert len(rows) == 26, len(rows)
    assert len({r[2] for r in rows}) == 22, "22 distinct enclosing functions"
    if write:
        lines = ["site\treg\tfunction\tend\trole\tentry_owner\tagc_packets\tnote"]
        for site, reg, start, end, (role, owner, note), packets in rows:
            lines.append(
                f"{site:08X}\t{reg}\t{start:08X}\t{end:08X}\t{role}\t{owner}\t"
                + ",".join(f"{k}={v}" for k, v in sorted(packets.items()))
                + f"\t{note}"
            )
        Path(write).write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"ok: {len(rows)} reader windows in {len({r[2] for r in rows})} functions classified")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
