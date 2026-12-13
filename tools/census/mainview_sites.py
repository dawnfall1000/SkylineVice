"""Reconcile every original main-view call with the grouped native plan."""
import csv
import re
from collections import Counter
import capstone

ROW = re.compile(
    r'MvRow \{ seq: (\d+), first_call_va: 0x([0-9A-F]+), last_call_va: 0x([0-9A-F]+), '
    r'callee: "([^"]+)", repeat: (\d+), range: (None|Some\(\d+\)), '
    r'pass: PassId\("([^"]+)"\), placement: Placement::(\w+),'
)


def sources(repo):
    return (repo / "docs/engine/native-renderer-spec/S5/passlist_mainview_0369E590.tsv",
            repo / "crates/skylinevice-arena-host/src/sched/native_mainview/passlist.rs",
            repo / "_decomp/ps5-retail/eboot.elf")


def reconcile(rows, rust, elf):
    native = ROW.findall(rust)
    if not rows or len(native) != len(rows):
        raise ValueError(f"main-view plan rows {len(native)} vs {len(rows)}")
    decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    seen = set()
    for seq, (row, fields) in enumerate(zip(rows, native), 1):
        index, start, end, name, count, block, group, placement = fields
        original = tuple(row[k] for k in ("seq", "first_call_va", "last_call_va", "callee", "repeat", "cmd_range"))
        if original != (index, start, end, name, count, block.removeprefix("Some(").removesuffix(")")) or int(index) != seq:
            raise ValueError(f"main-view row mismatch {seq}")
        a, b = int(start, 16), int(end, 16)
        if not 0x0369E590 <= a <= b < 0x03700000:
            raise ValueError(f"invalid main-view call range {seq}")
        # Retail executable segment file offset is VA + 4000h.
        elf.seek(a + 0x4000)
        code = elf.read(b + 5 - a)
        calls = [(pc, arg) for pc, size, op, arg in decoder.disasm_lite(code, a)
                 if size == 5 and op == "call" and arg.startswith("0x")]
        if not calls or calls[0][0] != a:
            raise ValueError(f"missing original call {seq}")
        target = calls[0][1]
        sites = [pc for pc, arg in calls if arg == target]
        if len(sites) != int(count) or sites[-1] != b:
            raise ValueError(f"main-view call multiplicity mismatch {seq}")
        for occurrence, pc in enumerate(sites, 1):
            if pc in seen:
                raise ValueError(f"duplicate main-view call {pc:08X}")
            seen.add(pc)
            yield (seq, occurrence, f"{pc:08X}", f"{int(target, 16):08X}", name,
                   group, placement, row["cmd_range"], "unknown")


def audit(root, repo):
    table, plan, elf = sources(repo)
    with table.open(encoding="utf-8", newline="") as stream:
        rows = list(csv.DictReader(stream, delimiter="\t"))
    with elf.open("rb") as stream:
        sites = list(reconcile(rows, plan.read_text(encoding="utf-8"), stream))
    with (root / "mainview_sites.tsv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow("row occurrence site target callee group placement cmd_range execution".split())
        writer.writerows(sites)
    return dict(rows=len(rows), calls=len(sites), groups=dict(Counter(s[5] for s in sites)),
                execution_verified=False)
