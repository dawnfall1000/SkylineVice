"""Join r49's MIMG 0xe5 stops to local sgaProg bytes and mounted pass links.

Only the first reported instruction per program is proven to be at an instruction
boundary. Additional exact-shape matches are candidates, not CFG or reachability.
Outputs are metadata only; no shader payloads or patched programs are written.
"""

import argparse
import csv
from pathlib import Path
import re
import struct


SHAPE = 0xF1949F05  # Observed Trinity MIMG 0xe5, exactly two NSA dwords.


def read_tsv(path):
    with path.open(encoding="utf-8", newline="") as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def write_tsv(path, rows):
    with path.open("w", encoding="utf-8", newline="") as stream:
        w = csv.DictWriter(stream, fieldnames=list(rows[0]), delimiter="\t", lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


def fnv(data):
    result = 0xcbf29ce484222325
    for byte in data:
        result = ((result ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return f"{result:016x}"


def identity(row, ordinal):
    return int(row["archive_offset"], 16), row["key"], row[ordinal]


def operands(code, pc):
    w0, w1, w2, w3 = struct.unpack_from("<4I", code, pc)
    if w0 != SHAPE or w1 >> 21 or w3 >> 16:
        return None
    a = [w1 & 0xff, *struct.pack("<I", w2), *struct.pack("<H", w3)]
    sr = ((w1 >> 16) & 31) * 4
    d = (w1 >> 8) & 0xff
    return dict(addr0=f"v{a[0]}", addr1=f"v{a[1]}", extent_candidate=f"v{a[2]}",
                addr3=f"v{a[3]}", origin_candidate=f"v[{a[4]}:{a[4]+2}]",
                direction_candidate=f"v[{a[5]}:{a[5]+2}]", node_word=f"v{a[6]}",
                scalar_base=f"s[{sr}:{sr+3}]", data_base=f"v{d}")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("report", "manifest", "inventory", "out"):
        p.add_argument("--" + arg, required=True, type=Path)
    args = p.parse_args()
    all_stages = read_tsv(args.manifest)
    manifest = {identity(r, "ordinal"): r for r in all_stages}
    if len(all_stages) != len(manifest):
        raise ValueError("duplicate manifest identity")
    inventory = read_tsv(args.inventory)
    stages, sites = [], []
    for report in read_tsv(args.report):
        match = re.search(r"decode stopped at (0x[0-9a-f]+): MIMG opcode 0xe5 \(f1949f05\)", report["decode"])
        if match is None:
            if "MIMG opcode 0xe5" in report["decode"]:
                raise ValueError(f"different MIMG 0xe5 shape: {report['decode']}")
            continue
        start = int(match[1], 16)
        entry = manifest[identity(report, "ordinal")]
        if entry["effect"] != report["effect"] or entry["family"] != "5":
            raise ValueError("stage identity disagreement")
        blob = (args.manifest.parent / entry["blob"]).read_bytes()
        hlen, clen = struct.unpack_from("<2I", blob, 8)
        header, code = blob[16:16+hlen], blob[16+hlen:16+hlen+clen]
        if (blob[:8] != b"sgaProg\0" or clen != len(code) or clen != int(entry["code_len"])
                or clen % 4 or fnv(code) != entry["code_fnv"] or struct.unpack_from("<I", header, 0x4c)[0] != 15):
            raise ValueError(f"unexpected target/code identity for {entry['blob']}")
        links = [r for r in inventory if r["key"] == entry["key"] and r["code_fnv"] == entry["code_fnv"]
                 and r["family"] == "5" and r["ordinal"] == entry["ordinal"]]
        workgroups = {r["local"] for r in links}
        if not links or len(workgroups) != 1:
            raise ValueError(f"missing or inconsistent pass links for {entry['blob']}")
        regbase = 0x20 + struct.unpack_from("<Q", header, 0x20)[0]
        regs = dict(struct.unpack_from("<II", header, regbase + 8*i) for i in range(header[0x5c]))
        local = [regs[reg] for reg in (0x207, 0x208, 0x209)]
        if "x".join(map(str, local)) != next(iter(workgroups)) or not all(local):
            raise ValueError(f"workgroup discrepancy: {entry['blob']}")
        shape = dict(member=entry["archive_offset"], key=entry["key"], stage=entry["ordinal"],
                     effect=entry["effect"], program=entry["program"], workgroup=next(iter(workgroups)),
                     code_len=clen, code_fnv=entry["code_fnv"], first_pc=f"{start:#x}")
        if operands(code, start) is None:
            raise ValueError(f"first instruction no longer matches: {entry['blob']}")
        hits = 0
        for pc in range(start, len(code) - 15, 4):
            op = operands(code, pc)
            if op is not None:
                hits += 1
                sites.append(dict(stage=shape["stage"], key=shape["key"], pc=f"{pc:#x}",
                                  boundary="r49-decode-stop" if pc == start else "raw-candidate", **op))
        stages.append(dict(**shape, sites=hits, links=";".join(
            f"{r['effect']}:{r['technique']}:{r['selector']}/{r['variation']} (pass {r['pass']})" for r in links)))
    if len(stages) != 32 or len({(r["member"], r["stage"], r["key"]) for r in stages}) != 32:
        raise ValueError(f"expected 32 distinct r49 stages, got {len(stages)}")
    args.out.mkdir(parents=True, exist_ok=True)
    write_tsv(args.out / "stages.tsv", stages)
    write_tsv(args.out / "sites.tsv", sites)
    lines = ["// Generated by tools/shader/bvh8_inventory.py; no title payloads.", "#[rustfmt::skip]",
             "pub const CATALOG: &[Stage] = &["]
    for r in sorted(stages, key=lambda r: int(r["stage"])):
        local = ", ".join(r["workgroup"].split("x"))
        lines.append(f"    Stage {{ ordinal: {r['stage']}, key: 0x{r['key']}, code_len: {r['code_len']}, "
                     f"code_fnv: 0x{r['code_fnv']}, local: [{local}] }},")
    lines.append("];")
    (args.out / "startup_rt_bvh8_catalog.inc").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(stages)} stage identities; {len(sites)} exact-shape sites ({len(stages)} boundaries, "
          f"{len(sites)-len(stages)} candidates)")


if __name__ == "__main__":
    main()
