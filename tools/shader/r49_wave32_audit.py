"""Join r47 refusal identities to blobs and census decoded Wave32 DPP sites (CPU-only)."""
import argparse
import collections
import csv
from pathlib import Path
import re
import struct
import subprocess


def read(path):
    with path.open(encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def write(path, fields, rows):
    with path.open("w", encoding="utf-8", newline="") as f:
        out = csv.DictWriter(f, fieldnames=fields, delimiter="\t", lineterminator="\n")
        out.writeheader()
        out.writerows(rows)


def ident(row):
    return tuple(row[k] for k in ("key", "ordinal", "program", "archive_offset"))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--manifest", type=Path, required=True)
    p.add_argument("--baseline", type=Path, required=True)
    p.add_argument("--disasm", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    baseline = {ident(r): r for r in read(a.baseline) if r["stage"] == "PS"}
    selected, ledger = [], []
    counts = collections.Counter()
    for row in read(a.manifest):
        if row["family"] != "1":
            continue
        prev = baseline[ident(row)]
        if "s_wqm_b32" not in prev["lower"]:
            continue
        for k in ("blob", "vertex_blob"):
            if row[k]:
                row[k] = (a.manifest.parent / row[k]).resolve().as_posix()
        selected.append(row)
        b = Path(row["blob"]).read_bytes()
        header, length = struct.unpack_from("<II", b, 8)
        code_file = a.out / "decode.bin"  # Overwrite only this package's scratch file.
        code_file.write_bytes(b[16 + header:16 + header + length])
        text = subprocess.check_output([a.disasm, code_file], text=True)
        dpp = [(m[1], m[2], int(m[3], 16)) for m in re.finditer(
            r"^\s*\d+\s+([0-9a-f]+)\s+(\S+).*dpp250:([0-9a-f]{8})", text, re.M)]
        ctr = collections.Counter((op, (word >> 8) & 511, word >> 16 & 0xfe, word >> 24)
                                  for _, op, word in dpp)
        counts.update(ctr)
        ledger.append(dict(key=row["key"], ordinal=row["ordinal"], effect=row["effect"],
                           sites=",".join(f"{pc}:{op}:{word:08x}" for pc, op, word in dpp),
                           readlane_sites=",".join(re.findall(r"^\s*\d+\s+([0-9a-f]+)\s+v_readlane_b32", text, re.M)),
                           first_refusal=prev["lower"]))
        (a.out / f"ps-{row['ordinal']}-{row['key']}.txt").write_text(text, encoding="utf-8")
    write(a.out / "wave32.tsv", list(selected[0]), selected)
    write(a.out / "sites.tsv", list(ledger[0]), ledger)
    print(len(selected), "candidate stages,", sum(bool(r['sites']) for r in ledger), "with DPP16")
    for (op, ctrl, flags, mask), n in sorted(counts.items()):
        print(f"{op:<16} ctrl=0x{ctrl:03x} flags=0x{flags:02x} masks=0x{mask:02x} {n}")


if __name__ == "__main__":
    main()
