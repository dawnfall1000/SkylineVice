#!/usr/bin/env python3
"""Reconcile g14's menu tree, ELF/current attach, and r25 witness receipts.

Uses only existing logs and bytes; it does not run the title or fixtures.
Invoke with the SkylineVice root and a fresh PE attached from this branch.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
from collections import Counter, defaultdict
from pathlib import Path
import runpy
import struct

Elf = runpy.run_path(str(Path(__file__).resolve().parents[1] / "boot" / "r25_witness_parse.py"))["Elf"]

MESHLET = {
    0x02994039, 0x0299406B, 0x029940CD, 0x029940F1, 0x02994150, 0x02994174,
    0x029941E3, 0x029942B8, 0x02994310, 0x0299436E, 0x029943C6, 0x0299441E,
}
A9_AA = {0x040C3C27, 0x040C3CDC, 0x040C3D91, 0x040C3E46, 0x040C3EEF}
TAA_PAIRS = {0x029A23FB, 0x029A24B8, 0x029A250F, 0x029A256A, 0x029A25EE, 0x029A2642}


def read_tsv(path):
    with path.open(encoding="utf-8-sig", newline="") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


def pe_reader(path):
    b = path.read_bytes()
    pe, = struct.unpack_from("<I", b, 0x3c)
    assert b[pe:pe + 4] == b"PE\0\0"
    count, = struct.unpack_from("<H", b, pe + 6)
    optional, = struct.unpack_from("<H", b, pe + 20)
    sections = []
    for i in range(count):
        _, rva, size, offset = struct.unpack_from("<IIII", b, pe + 24 + optional + i * 40 + 8)
        sections.append((rva, size, offset))

    def read(va, length):
        rva = va + 0x10000
        for base, size, offset in sections:
            if base <= rva and rva + length <= base + size:
                start = offset + rva - base
                return b[start:start + length]
        raise ValueError(f"missing PE bytes at ELF {va:08X}")

    return read


def load_log(path):
    data = path.read_bytes()
    encoding = "utf-16-le" if data[:2] == b"\xff\xfe" or data[1:2] == b"\0" else "utf-8"
    return list(enumerate(data.decode(encoding, errors="replace").splitlines(), 1))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("attached_pe", type=Path)
    args = parser.parse_args()
    t = args.root / "target"
    census = t / "census"
    elf = Elf(args.root / "_decomp/ps5-retail/eboot.elf")
    attached = pe_reader(args.attached_pe)
    log = load_log(t / "ps5-menu-r25-witness.log")
    native_log = load_log(t / "ps5-menu-r25-witness.log.err")
    witnesses = defaultdict(list)
    for line, text in log:
        if text.startswith("R25W pkg=g14 site="):
            witnesses[int(text.split()[2].removeprefix("site="), 16)].append((line, text))

    def receipts(*snippets):
        lines = [next(i for i, text in native_log if snippet in text) for snippet in snippets]
        return ".log.err:" + ",".join(map(str, lines))

    def promote(row, kind, owner, condition, evidence, note):
        row.update(kind=kind, owner=owner, condition=condition, observed_or_static="observed",
                   fix_status="closed", note=note)
        row["stock_evidence"] += "; r25-witness" + evidence

    def verify_jump(site):
        assert attached(site, 1) == b"\xe9" and elf.read(site, 1) != b"\xe9", f"expected cut {site:08X}"

    meshlet_receipt = receipts("retained 4 startup meshlet GPU buffers", "retained 9 startup meshlet GPU buffers")
    aa_receipt = receipts("retained A9–AA transient 0C–12")
    turbulent_receipt = receipts("TurbulentDisplace CPU recipes, lookup buffer present=true")
    for cut in (0x02994009, 0x029940A3, 0x02994126, 0x02994196, 0x02994262,
                0x040C3EF8, 0x03945CEB, 0x0847EC62, 0x014C9BB4):
        verify_jump(cut)
    claims = witnesses[0x0847EC62]
    rejoins = witnesses[0x0847ECCB]
    assert len(claims) == len(rejoins) == 4
    for (_, claim), (_, rejoin) in zip(claims, rejoins, strict=True):
        cin = dict(f.split("=", 1) for f in claim.split()[1:])
        cout = dict(f.split("=", 1) for f in rejoin.split()[1:])
        assert cin["tid"] == cout["tid"] and cin["hit"] == cout["hit"] and cin["qAAF1C00"] == cout["ptr"]
    slab_lines = f".log:{claims[0][0]}–{rejoins[-1][0]}"

    rows = read_tsv(census / "r24-gates-g14.tsv")
    old_sites = {int(r["site_elf"], 16) for r in rows}
    paths = defaultdict(list)
    stock_functions = set()
    for path in read_tsv(census / "menu-path-tree.tsv"):
        va = int(path["producer_va"], 16)
        if va in old_sites:
            paths[va].append(path)
            stock_functions.update(path[key].upper() for key in ("sample_site", "root", "producer_va"))
    indirect = [edge for edge in read_tsv(census / "menu-x1-indirect.tsv")
                if edge["site"].upper() in stock_functions or edge["target"].upper() in stock_functions]
    for row in rows:
        va = int(row["site_elf"], 16)
        row["pkg"] = "s4"
        path_rows = [p for p in paths.get(va, ()) if row["root"].split("@")[-1] == p["root"]]
        if path_rows:
            chain = path_rows[0]["chain_id"]
            row["note"] += f" Stock tree: {len(path_rows)} matching paths; first {chain}."
        for edge in indirect:
            if row["root"].split("@")[-1] == edge["target"]:
                row["note"] += (f" Stock indirect {edge['site']} -> {edge['target']} ({edge['kind']}, "
                                f"sample {edge['first_sample']}); no exact edge inferred from a containing-function hit.")
        hit = witnesses.get(va, ())
        if hit:
            row["stock_evidence"] += "; r25-witness.log:" + ",".join(str(i) for i, _ in hit)
        stock = elf.read(va, 5)
        assert stock is not None, f"missing ELF bytes {va:08X}"
        patch = attached(va, 5)
        if stock[0] == 0xe8:
            target = va + 5 + struct.unpack_from("<i", stock, 1)[0]
            row["note"] += f" ELF CALL -> {target:08X} (return {va + 5:08X})."
            if row["fix_status"] == "open" and target == 0x0135DB40:
                row.update(function="ConstructRetailBufferRawView",
                           owner="prim/startup_prim_rawview.rs / attach_ps5_prim_rawview.py",
                           condition="native raw/range view requires identified backing and valid range; stock branch remains")
            elif row["fix_status"] == "open" and target == 0x01BC9780:
                row.update(function="ConstructTextureViewOfExistingBacking",
                           owner="prim/startup_prim_textureview.rs / startup_prim_textureview_late.rs",
                           condition="backing must resolve to a native root or placed generation; otherwise stock")
        row["note"] += f" ELF/current PE: {stock.hex()}/{patch.hex()}."
        if va in MESHLET:
            promote(row, "native", "effects/startup_meshlet_resources.rs:194 / attach_ps5_arena.py:2827",
                    "preceding checked meshlet group cut bypasses the legacy root/view call for the native declaration",
                    meshlet_receipt, row["note"] + " Ordered native 4 then 9; zero RAX at witnessed rejoins is deliberate; retired at 06F66BEA, leases retained by consumers.")
        elif va in A9_AA:
            promote(row, "native", "post/startup_transient_a9_aa.rs:157 / attach_ps5_transient_transition.py:132",
                    "mode-zero stock CPU shells followed by seven-image native bank publication at 040C3EF8",
                    aa_receipt, row["note"] + " Five stock non-null results are CPU view shells, not the Vulkan handles. Bank registration/retirement own backing generations; draw guard at 03857754 is separate.")
        elif va == 0x03945CEB:
            promote(row, "native", "effects/startup_turbulent_displace.rs:160 / attach_ps5_arena.py:3548",
                    "native declaration and checked 0x300-by-4 initializer; native success explicitly rejoins with RAX zero",
                    turbulent_receipt, row["note"] + " 03945CF4 writes the null legacy buffer; native recipe receipt independently proves the native lookup buffer was present.")
        elif va == 0x0847ECFF:
            promote(row, "guarded", "sv-core/src/startup_heap_slab.rs:118 / attach_ps5_heap_slab.py",
                    "failure arm retained; the four witnessed fixed mappings each succeed and rejoin 0847ECCB",
                    slab_lines, row["note"] + " Closure is only for the witnessed four claims. Do not remove the INT41/zero return on mapping failure.")
        elif va == 0x014C9BB4:
            row["note"] += " One witness saw AL=1 but did not identify parent [RBP+8] or aux+18; do not generalize to every stock root."
        elif va in TAA_PAIRS or va == 0x029A22F8:
            row["note"] += " Witness TAA owner status, outer return at [RBP+8], descriptor bytes and paired publication. AL/zero RAX alone does not distinguish native status from stock failure."
        elif va == 0x0386A926:
            row["note"] += " Witness 0386A690's outer return and tag/registered target (not just non-null stock-shaped view); several stock callers share this instruction."
        elif va == 0x0184DDFE:
            row["condition"] = "r25-c6 admits fresh tag-0 only with seed=0/len=0 and nonzero cfg+10/span+18"
            row["note"] += " Witness RCX cfg+0..+28, descriptor, lease/generation, status, and 0184DE42 consumption; both fixed and dynamic frame texture arms."
        if not hit and row["fix_status"] == "open":
            row["note"] += " No corresponding executed g14 marker in r25-witness; absence before the row-180 stop is not proof of unreachability."

    bink_line, bink = witnesses[0x03718DEC][0]
    assert "b0=0000000000000000" in bink and elf.read(0x03718DEC, 12).hex() == "498b8eb00000004885c9746d"
    rows.append(dict(pkg="s4", root="03718DEC", site_elf="03718DEC", function="CheckDecodedBinkPlaneSource",
                     kind="stock-safe", owner="original ELF 03718DEC/03718DF6",
                     condition="observed source [R14+B0] is null; JE 03718E65 skips plane copy on this invocation",
                     stock_evidence=f"original ELF bytes + r25-witness.log:{bink_line}", observed_or_static="observed", fix_status="closed",
                     note="The cold-path witness does not authorize either producer or the nonnull writer/consumer path. Capture plane index, bytes/pitch, write/ready generation and GPU-retire before decoder reuse."))
    assert set(witnesses) - old_sites == {0x03718DEC}
    assert len({(row["root"], row["site_elf"], row["function"]) for row in rows}) == len(rows)
    with (census / "r26-gates-s4.tsv").open("w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=rows[0].keys(), delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(sorted(rows, key=lambda r: (r["site_elf"], r["root"], r["function"])))

    proposals = {
        0x03718DEC: ("CheckDecodedBinkPlaneSource", f"[r14+B0] tested and JE 03718E65 avoids copy when null; r25-witness.log:{bink_line} sampled null only."),
        0x000B4528: ("ProjectReservedCompletionNodeSlot", "Only on nonempty ctx+28; shifts (node+50 - legacy base) by 5. Existing projection hook does not prove a native submission or fence."),
        0x00C83EEB: ("ReadAlternateStreamingMaterialSlot", "00C83EE6 keeps stock. First read extracts a 12-bit index from [r12] before table stride 38h; producer/read/retire still open."),
    }
    queue = dict(package="r26-s4", database="_decomp/ps5-retail/retail.i64", elf_sha256=hashlib.sha256(elf.b).hexdigest(),
                 mapping="PE RVA = ELF VA + 0x10000", applied=False,
                 entries=[dict(elf_va=f"0x{va:08X}", name=name, expected_elf_head_hex=elf.read(va, 8).hex(), evidence=evidence)
                          for va, (name, evidence) in proposals.items()])
    (t / "ida-queue-r26-s4.json").write_text(json.dumps(queue, indent=2) + "\n", encoding="utf-8")
    print(dict(Counter((r["kind"], r["fix_status"]) for r in rows)), "rows", len(rows),
          "unique ELF sites", len({r["site_elf"] for r in rows}))


if __name__ == "__main__":
    main()
