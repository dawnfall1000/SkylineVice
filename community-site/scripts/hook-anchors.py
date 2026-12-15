"""Publish exact installed PS5 detours for the same PE pair as the renderer census."""

import argparse
import csv
import hashlib
import json
import struct
from pathlib import Path


NAMES = Path(__file__).resolve().parents[2] / "_decomp-text/ps5-retail/names.tsv"
RVA_SHIFT = 0x10000
IMAGE_SCN_MEM_EXECUTE = 0x20000000
BRANCH = {0xE8: "call", 0xE9: "jump"}


def executable_sections(image):
    """Map section name and RVA to file-backed executable bytes only."""
    pe, = struct.unpack_from("<I", image, 0x3C)
    if image[:2] != b"MZ" or image[pe:pe + 4] != b"PE\0\0":
        raise ValueError("Invalid PE signature")
    count, optional_size = struct.unpack_from("<H12xH", image, pe + 6)
    table = pe + 24 + optional_size
    sections = {}
    for index in range(count):
        name, size, rva, raw_size, offset, flags = struct.unpack_from(
            "<8sIIII12xI", image, table + index * 40
        )
        if not flags & IMAGE_SCN_MEM_EXECUTE or not raw_size:
            continue
        if offset + raw_size > len(image):
            raise ValueError(f"Truncated PE section {name!r}")
        length = min(size or raw_size, raw_size)
        sections[name.rstrip(b"\0"), rva] = memoryview(image)[offset:offset + length]
    return sections


def sites(extra):
    with NAMES.open(encoding="utf-8-sig", newline="") as stream:
        labels = {int(row["va"], 16): row["kind"] for row in csv.DictReader(stream, delimiter="\t")}
    if extra is not None:
        raw = extra if extra.lstrip().startswith("[") else Path(extra).read_text(encoding="utf-8-sig")
        values = json.loads(raw)
        if not isinstance(values, list) or any(type(va) is not int or not 0 <= va <= 0xFFFFFFFF - RVA_SHIFT for va in values):
            raise ValueError("Additional sites must be a JSON array of integer ELF VAs")
        for va in values:
            labels.setdefault(va, "code")
    return sorted(va for va, kind in labels.items() if kind in {"code", "function"})


def installed_hooks(baseline, staged, addresses):
    stock = executable_sections(baseline)
    stage = executable_sections(staged)
    text = [(rva, rva + len(data)) for (name, rva), data in stage.items() if name == b".svtext"]
    sources = [(rva, data, stage[name, rva]) for (name, rva), data in stock.items()
               if name.startswith(b".elf") and (name, rva) in stage]
    if not sources or not text:
        raise ValueError("Expected matching executable .elf sections and staged executable .svtext")
    for va in addresses:
        site = va + RVA_SHIFT
        for start, old, new in sources:
            pos = site - start
            if pos < 0 or pos + 5 > min(len(old), len(new)):
                continue
            kind = BRANCH.get(new[pos])
            if kind and old[pos:pos + 5] != new[pos:pos + 5]:
                displacement, = struct.unpack_from("<i", new, pos + 1)
                target = site + 5 + displacement
                if any(lo <= target < hi for lo, hi in text):
                    yield {"va": va, "target": target, "kind": kind}
            break


def renderer_sites(edges):
    # The cut can be at either function entry or at the call instruction.
    field = {"caller-entry-cut": "caller", "callee-entry-cut": "target", "site-arm": "site"}
    return {int(row[field[row["status"]]], 16) for row in edges if row["status"] in field}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline_pe", type=Path)
    parser.add_argument("staged_pe", type=Path)
    parser.add_argument("coverage_dir", type=Path)
    parser.add_argument("output_json", type=Path)
    parser.add_argument("additional_vas", nargs="?", help="JSON array or path to a JSON array of curated ELF VAs")
    args = parser.parse_args()
    receipt = json.loads((args.coverage_dir / "boundary.json").read_text(encoding="utf-8"))
    baseline = args.baseline_pe.read_bytes()
    staged = args.staged_pe.read_bytes()
    result = {}
    for key, image in (("baseline_sha256", baseline), ("staged_sha256", staged)):
        digest = hashlib.sha256(image).hexdigest()
        if receipt.get(key) != digest:
            raise ValueError(f"{key} does not match boundary.json")
        result[key] = digest
    with (args.coverage_dir / "edges.tsv").open(encoding="utf-8-sig", newline="") as stream:
        cuts = renderer_sites(csv.DictReader(stream, delimiter="\t"))
    addresses = sorted(cuts.union(sites(args.additional_vas)))
    result["hooks"] = list(installed_hooks(baseline, staged, addresses))
    missing = cuts.difference(h["va"] for h in result["hooks"])
    if missing:
        raise ValueError(f"Unverified renderer cuts: {sorted(missing)}")
    args.output_json.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
