#!/usr/bin/env python3
"""Title-side audio import boundary: every call site of the audio libraries.

Static only. Joins the verified library call sites with the function list and
module map, and with the Kyty status of each import, into one TSV. Also prints
the constant parameter blocks the title passes when it creates its AudioOut2
context and ports.

Inputs (all under the main tree, most of them git-ignored build products):
  evidence/ps5-library-sites.tsv            call sites per import (tools/census/ps5-library-sites.py)
  target/rmap/modules/dump/funcs.tsv        function ranges
  target/rmap/modules/ranges.tsv            module map
  target/wk-r71-kytybound/boundary.tsv      Kyty status per import at the pinned revision
  _decomp-text/ps5-retail/names.tsv         canonical names
  _decomp/ps5-retail/eboot.elf              retail ELF (parameter blocks only)

Usage: py -3.12 -I tools/census/audio_boundary.py <main tree> <names.tsv> <out.tsv>
"""
import bisect
import csv
import struct
import sys
from pathlib import Path

LIBS = ("sceAudio", "sceAjm", "sceAcm", "sceVoice", "sceAvPlayer")


def main() -> int:
    root, names_path, out_path = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])

    funcs = []
    for line in (root / "target/rmap/modules/dump/funcs.tsv").read_text(encoding="utf8").splitlines():
        part = line.split("\t")
        try:
            funcs.append((int(part[0], 16), int(part[1], 16), part[4]))
        except (ValueError, IndexError):
            continue
    funcs.sort()
    starts = [f[0] for f in funcs]

    names = {}
    for line in names_path.read_text(encoding="utf8").splitlines()[1:]:
        part = line.split("\t")
        try:
            names[int(part[0], 16)] = part[1]
        except (ValueError, IndexError):
            continue

    ranges = []
    for line in (root / "target/rmap/modules/ranges.tsv").read_text(encoding="utf8").splitlines()[1:]:
        part = line.split("\t")
        ranges.append((int(part[0], 16), int(part[1], 16), part[2]))
    range_starts = [r[0] for r in ranges]

    def function(va):
        i = bisect.bisect_right(starts, va) - 1
        if i < 0 or not funcs[i][0] <= va < funcs[i][1]:
            return None, ""
        return funcs[i][0], names.get(funcs[i][0], funcs[i][2])

    def module(va):
        i = bisect.bisect_right(range_starts, va) - 1
        return ranges[i][2] if i >= 0 and ranges[i][0] <= va < ranges[i][1] else "?"

    kyty = {}
    with (root / "target/wk-r71-kytybound/boundary.tsv").open(encoding="utf8") as handle:
        for row in csv.DictReader(handle, delimiter="\t"):
            kyty[row["name"]] = row

    sites, plt, library, nid = {}, {}, {}, {}
    with (root / "evidence/ps5-library-sites.tsv").open(encoding="utf8") as handle:
        for row in csv.DictReader(handle, delimiter="\t"):
            name = row["verified_name"]
            if not any(key in name for key in LIBS):
                continue
            library[name], nid[name] = row["library"], row["nid"]
            sites.setdefault(name, [])
            if row["kind"] in ("call", "tail_jump"):
                sites[name].append((int(row["elf_va"], 16), row["kind"]))
            elif row["kind"] == "plt":
                plt[name] = int(row["elf_va"], 16)

    count = 0
    with out_path.open("w", newline="", encoding="utf8") as handle:
        out = csv.writer(handle, delimiter="\t", lineterminator="\n")
        out.writerow(["library", "import", "nid", "plt", "site", "kind", "function", "function_name",
                      "module", "kyty_status", "kyty_impl"])
        for name in sorted(library, key=lambda n: (library[n], n)):
            status = kyty.get(name, {})
            base = [library[name], name, nid[name], f"{plt.get(name, 0):08X}"]
            tail = [status.get("kyty_status", "?"), status.get("kyty_file", "")]
            if not sites[name]:
                out.writerow(base + ["", "none", "", "", ""] + tail)
                continue
            for va, kind in sorted(sites[name]):
                start, fname = function(va)
                out.writerow(base + [f"{va:08X}", kind, f"{start:08X}" if start is not None else "",
                                     fname, module(va)] + tail)
                count += 1
    print(f"{len(library)} imports, {count} call sites -> {out_path}")

    elf = (root / "_decomp/ps5-retail/eboot.elf").read_bytes()
    phoff, = struct.unpack_from("<Q", elf, 0x20)
    phentsize, phnum = struct.unpack_from("<HH", elf, 0x36)
    loads = []
    for i in range(phnum):
        kind, _, off, va, _, filesz, _, _ = struct.unpack_from("<IIQQQQQQ", elf, phoff + i * phentsize)
        if kind == 1:
            loads.append((va, off, filesz))

    def read(va, size):
        for seg_va, off, filesz in loads:
            if seg_va <= va < seg_va + filesz:
                return elf[off + va - seg_va: off + va - seg_va + size]
        raise ValueError(f"{va:08X} is not file backed")

    print("context param bytes 09C7DFA8 (max_ports, max_object_ports, guarantee_object_ports, queue_depth):",
          list(struct.unpack("4b", read(0x09C7DFA8, 4))))
    for label, va in (("bed port 09C93D78 (4 words widened to dwords)", 0x09C93D78),):
        print(label, [hex(v) for v in struct.unpack("<4H", read(va, 8))])
    for label, va in (("vibration port 09AAFA60", 0x09AAFA60), ("pad speaker port 09AB2DC0", 0x09AB2DC0)):
        port_type, pad, data_format, freq, flags = struct.unpack("<HHIII", read(va, 16))
        print(f"{label}: port_type={port_type:#x} data_format={data_format:#x} freq={freq} flags={flags:#x}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
