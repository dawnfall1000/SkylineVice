"""Reconcile every original main-view call with the grouped native plan."""
import csv
import re
from collections import Counter
import capstone

# S5 MainViewRenderPhase_ExecuteJob, end exclusive (padding begins at 036C0559).
START, END = 0x0369E590, 0x036C0559

ROW = re.compile(
    r'MvRow \{ seq: (\d+), first_call_va: 0x([0-9A-F]+), last_call_va: 0x([0-9A-F]+), '
    r'callee: "([^"]+)", repeat: (\d+), range: (None|Some\(\d+\)), '
    r'pass: PassId\("([^"]+)"\), placement: Placement::(\w+),'
)


def sources(repo):
    return (repo / "docs/engine/native-renderer-spec/S5/passlist_mainview_0369E590.tsv",
            repo / "crates/skylinevice-arena-host/src/sched/native_mainview/passlist.rs",
            repo / "_decomp/ps5-retail/eboot.elf")


def decode_transfers(elf, end=END):
    """Linear inventory, including cold blocks. Reachability is a separate question."""
    elf.seek(START + 0x4000)
    code = elf.read(end - START)
    if len(code) != end - START or not code:
        raise ValueError("truncated main-view body")
    decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    decoder.detail = True
    cursor = START
    for inst in decoder.disasm(code, START):
        if inst.address != cursor:
            raise ValueError(f"gap in main-view body at {cursor:08X}")
        cursor += inst.size
        call = inst.group(capstone.CS_GRP_CALL)
        if not call and not inst.group(capstone.CS_GRP_JUMP):
            continue
        operand = inst.operands[0]
        if operand.type == capstone.CS_OP_IMM:
            if not call and START <= operand.imm < end:
                continue
            kind = "direct_call" if call else "external_jump"
            target = f"{operand.imm:08X}"
        else:
            kind = "indirect_call" if call else "indirect_jump"
            target = inst.op_str
        yield f"{inst.address:08X}", target, kind
    if cursor != end:
        raise ValueError(f"incomplete main-view instruction at {cursor:08X}")


def cross_check(transfers, sites):
    pending = {s[2]: (s[3], s[0]) for s in sites}
    for pc, target, kind in transfers:
        row = "unlisted"
        if pc in pending:
            expected, row = pending.pop(pc)
            if kind != "direct_call" or target != expected:
                raise ValueError(f"main-view transfer mismatch at {pc}")
        yield pc, target, kind, row, "unknown"
    if pending:
        raise ValueError(f"main-view row outside decoded calls at {min(pending)}")


# Rows the native plan files in execution order away from their VA position, with the command
# range they run in (K1: the MV-15 horizon prelude 036BAC12, reached from 036B7B66 between seq
# 251 and 252 while range 81 is current; the S5 scan assigned range 82 by VA position).
REHOMED_RANGE = {seq: "81" for seq in range(276, 284)}


def reconcile(rows, rust, elf):
    """Rows are joined by S5 seq: the native plan is in execution order, not VA order."""
    native = {int(f[0]): f for f in ROW.findall(rust)}
    if not rows or len(native) != len(rows):
        raise ValueError(f"main-view plan rows {len(native)} vs {len(rows)}")
    decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    seen = set()
    for seq, row in enumerate(rows, 1):
        fields = native.get(seq)
        if fields is None:
            raise ValueError(f"main-view row {seq} missing from the native plan")
        index, start, end, name, count, block, group, placement = fields
        original = tuple(row[k] for k in ("seq", "first_call_va", "last_call_va", "callee", "repeat", "cmd_range"))
        expected = original[:5] + (REHOMED_RANGE.get(seq, original[5]),)
        if expected != (index, start, end, name, count, block.removeprefix("Some(").removesuffix(")")) or int(index) != seq:
            raise ValueError(f"main-view row mismatch {seq}")
        a, b = int(start, 16), int(end, 16)
        if not START <= a <= b <= END - 5:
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
                   group, placement, REHOMED_RANGE.get(seq, row["cmd_range"]), "unknown")


def audit(root, repo):
    table, plan, elf = sources(repo)
    with table.open(encoding="utf-8", newline="") as stream:
        rows = list(csv.DictReader(stream, delimiter="\t"))
    with elf.open("rb") as stream:
        transfers = list(decode_transfers(stream))
        sites = list(reconcile(rows, plan.read_text(encoding="utf-8"), stream))
    inventory = list(cross_check(transfers, sites))
    kinds = Counter(t[2] for t in inventory)
    with (root / "mainview_transfers.tsv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow("site target kind row execution".split())
        writer.writerows(inventory)
    with (root / "mainview_sites.tsv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow("row occurrence site target callee group placement cmd_range execution".split())
        writer.writerows(sites)
    return dict(rows=len(rows), calls=len(sites), groups=dict(Counter(s[5] for s in sites)),
                transfers=dict(direct_calls=kinds["direct_call"], indirect_calls=kinds["indirect_call"],
                               exits=kinds["external_jump"] + kinds["indirect_jump"],
                               listed=len(sites), unlisted=len(inventory) - len(sites)),
                execution_verified=False)
