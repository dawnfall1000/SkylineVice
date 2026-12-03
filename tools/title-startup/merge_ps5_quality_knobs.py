"""Merge the PS5 knob recoveries into the table the quality-knob module embeds.

Inputs : target/census/ps5-knobs-a.tsv, ps5-knobs-b.tsv (same schema: knob, ps5_member_offset, type,
         console_default, apply_function_elf_va, engine_state_elf_va, readers, confidence, evidence).
Output : crates/skylinevice-arena-host/src/quality/startup_quality_knobs_ps5.tsv

Rules: a knob present in both inputs must agree on offset and type (else the merge fails); only the
`verified` confidence is admitted by the Rust module; `inferred` rows are carried for display.
Offsets are COLLECTION-relative (rage__fwSystemSettingsCollection, size 0x290; graphics +0x10,
advancedGraphics +0x90, video +0x1D0, AI +0x220, audio +0x240, population +0x260, physics +0x278).

Usage: py -3.12 merge_ps5_quality_knobs.py [--check]
"""

import csv
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CENSUS = ROOT / "target/census"
OUT = ROOT / "crates/skylinevice-arena-host/src/quality/startup_quality_knobs_ps5.tsv"
COLUMNS = [
    "knob", "ps5_member_offset", "type", "console_default", "apply_function_elf_va",
    "engine_state_elf_va", "readers", "confidence", "evidence",
]


def load(path):
    with open(path, encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle, delimiter="\t")
        missing = [c for c in COLUMNS if c not in (reader.fieldnames or [])]
        if missing:
            raise SystemExit(f"{path}: missing columns {missing}")
        return list(reader)


def merge():
    merged = {}
    for name in ("ps5-knobs-a.tsv", "ps5-knobs-b.tsv"):
        path = CENSUS / name
        if not path.exists():
            continue
        for row in load(path):
            key = row["knob"]
            old = merged.get(key)
            if old and (old["ps5_member_offset"], old["type"]) != (row["ps5_member_offset"], row["type"]):
                raise SystemExit(f"{key}: offset/type disagree between inputs: {old['ps5_member_offset']}/{old['type']} vs {row['ps5_member_offset']}/{row['type']}")
            if old and old["confidence"] == "verified" and row["confidence"] != "verified":
                continue
            merged[key] = row
    return merged


def render(merged):
    lines = ["\t".join(COLUMNS)]
    for key in sorted(merged, key=lambda k: (merged[k]["knob"].split(".")[0], int(merged[k]["ps5_member_offset"] or "0", 0))):
        row = merged[key]
        lines.append("\t".join((row[c] or "").replace("\t", " ").replace("\n", " ") for c in COLUMNS))
    return "\n".join(lines) + "\n"


def main():
    text = render(merge())
    if "--check" in sys.argv:
        ok = OUT.exists() and OUT.read_text(encoding="utf-8") == text
        print("up to date" if ok else "STALE")
        sys.exit(0 if ok else 1)
    OUT.write_text(text, encoding="utf-8", newline="\n")
    print(f"wrote {OUT} ({text.count(chr(10)) - 1} rows)")


if __name__ == "__main__":
    main()
