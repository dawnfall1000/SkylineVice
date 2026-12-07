#!/usr/bin/env python3
"""r52-u7: focused witness profile for regular scheduler rows 181..220 (does not launch retail).

One call-site witness at the scheduler worker's row-callback call (ELF 08ABEFBD, `call [r13+0x50]`)
records, for every row the worker executes, the callback entry (ELF VA), the row state dword
[r13+0xF0] and the callback's AL result at the return. Row order, which of the 181..220 callbacks run
before the menu frame, and a false return (not counted retirement) are decided by these lines.
Use instead of the broad r25 profile (same IDs/registers):
  py -3.12 -I tools/boot/r52_u7_witness.py --elf <eboot.elf> --pe <staged retail.exe> --out <x.cdb> --manifest <x.tsv>
"""
from __future__ import annotations
import argparse
import sys
from pathlib import Path

import sys as _symbols_sys
_symbols_sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))
from installers.symbols import sym as _symbol

sys.path.insert(0, str(Path(__file__).resolve().parent))
from r25_witness_gen import Emitter, Elf, Pe, W, d, decode, q

ROW_CALL = _symbol("WitnessR52U7WitnessRowCall1")


def witnesses():
    return [W("u7", ROW_CALL, "sched_row_callback", "call", budget=250, post_budget=250,
              fields=[q("callback_rva", "poi(@r13+0x50)-retail"), d("row_state", "dwo(@r13+0xf0)"),
                      q("row", "@r13"), q("worker", "@rbx")],
              post_fields=[d("al", "@al")],
              expect="call qword ptr [r13 + 0x50]",
              note="rows 181..220 callback RVAs = ELF + 0x10000; row list in target/handoff-r52-u7.md")]


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--elf", type=Path, required=True)
    ap.add_argument("--pe", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--manifest", type=Path, required=True)
    args = ap.parse_args()
    elf, pe = Elf(args.elf), Pe(args.pe)
    em = Emitter(elf, pe)
    for w in witnesses():
        ins = decode(elf, w.site)
        if ins is None or w.expect not in (ins.mnemonic + " " + ins.op_str):
            ap.error(f"ELF {w.site:08X}: unexpected instruction (expected {w.expect})")
        em.add(w)
    if em.errors:
        ap.error("; ".join(em.errors))
    cols = "pkg site_elf tag bp_elf bp_rva bp_id role budget generation_status counter fields note".split()
    args.manifest.write_text("\n".join("\t".join(r) for r in [cols] + em.manifest) + "\n", encoding="utf-8")
    args.out.write_text("\n".join(em.lines + [".echo R25W_WITNESS_ARMED"]) + "\n", encoding="ascii")
    print(f"wrote {len(em.manifest)} u7 witness rows")


if __name__ == "__main__":
    main()
