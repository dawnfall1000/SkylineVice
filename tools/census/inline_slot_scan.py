"""Join uncovered C0/C3 edges to original slot publications and pending writes.

Run from the root with a boundary_coverage.py output directory as argument.
This is evidence for choosing producer cuts. No inferred site grants coverage.
"""
import argparse
import csv
from collections import Counter, defaultdict
from pathlib import Path
import sys

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM

if __package__:
    from .inline_slot_semantics import semantic
else:
    from inline_slot_semantics import semantic

PENDING = {0x0092E0D0: 0x6200, 0x009308D0: 0x7080}


def pending(instructions, index, target):
    """First matching pending word in the immediate straight-line suffix."""
    for ins in instructions[index + 1:index + 7]:
        if ins.mnemonic.startswith(("call", "ret", "j", "loop")):
            break
        if ins.mnemonic != "mov":
            continue
        dest, src = ins.operands
        if dest.type != X86_OP_MEM or dest.size != 2 or src.type != X86_OP_IMM:
            continue
        m = dest.mem
        if m.disp == PENDING[target] and m.base and m.index and m.scale == 2 and not m.segment:
            return ins.address, src.imm
    return None, None


def scan(edges, read):
    groups = defaultdict(dict)
    for row in edges:
        target = int(row["target"], 16)
        if target not in PENDING or row["status"] != "UNCOVERED":
            continue
        caller, site = (int(row[k], 16) for k in ("caller", "site"))
        if site < caller or site in groups[caller]:
            raise ValueError(f"invalid slot-ref site {site:08X}")
        groups[caller][site] = target
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = True
    for caller, sites in sorted(groups.items()):
        code = read(caller, max(sites) - caller + 101)
        instructions = list(md.disasm(code, caller))
        positions = {ins.address: i for i, ins in enumerate(instructions)}
        for site, target in sorted(sites.items()):
            if site not in positions:
                raise ValueError(f"undecoded original instruction {site:08X}")
            index = positions[site]
            ins = instructions[index]
            if (ins.mnemonic != "call" or ins.operands[0].type != X86_OP_IMM
                    or ins.operands[0].imm != target):
                raise ValueError(f"unexpected original slot-ref target at {site:08X}")
            store, value = pending(instructions, index, target)
            yield dict(caller=caller, site=site, target=target,
                       **semantic(instructions, index, target), pending_site=store, pending_value=value)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("batch", type=Path)
    batch = parser.parse_args().batch
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    from tools.zword.retail import ELF, code_bytes

    def read(va, size):
        first, _ = code_bytes(va, 1)
        last, _ = code_bytes(va + size - 1, 1)
        if last != first + size - 1:
            raise ValueError(f"discontinuous ELF range at {va:08X}")
        with ELF.open("rb") as image:
            image.seek(first)
            return image.read(size)

    with (batch / "edges.tsv").open(encoding="utf-8", newline="") as source:
        rows = list(scan(csv.DictReader(source, delimiter="\t"), read))
    fields = ("caller", "site", "target", "semantic_va", "compare_site", "publish_site",
              "dirty_site", "pending_site", "pending_value")
    with (batch / "inline_slots.tsv").open("w", encoding="utf-8", newline="") as dest:
        writer = csv.DictWriter(dest, fieldnames=fields, delimiter="\t", lineterminator="\n")
        writer.writeheader()
        for row in rows:
            writer.writerow({k: "" if v is None else f"{v:08X}" for k, v in row.items()})
    print(len(rows), "edges", Counter(k for row in rows for k, v in row.items() if v is not None))
    print("pending values", Counter(row["pending_value"] for row in rows))


if __name__ == "__main__":
    main()
