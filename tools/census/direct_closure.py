"""Transitive x64 direct control flow. Share decoded sites across all registered roots."""
import gzip
from collections import Counter


def scan(code, start, roots):
    from iced_x86 import Decoder, FlowControl as fc, OpKind
    decoder = Decoder(64, code)
    visited = bytearray(len(code))
    outside = set()
    todo = sorted(roots, reverse=True)
    while todo:
        ip = todo.pop()
        offset = ip - start
        if not 0 <= offset < len(code):
            if ip not in outside:
                outside.add(ip)
                yield ip, "outside", None
            continue
        decoder.position = offset
        decoder.ip = ip
        while True:
            pos = decoder.position
            if pos == len(code):
                todo.append(decoder.ip)
                break
            if visited[pos]:
                break
            visited[pos] = 1
            ins = decoder.decode()
            flow = ins.flow_control
            if ins.is_invalid:
                yield ins.ip, "invalid", None
                break
            if flow == fc.NEXT:
                continue
            if flow in (fc.CALL, fc.CONDITIONAL_BRANCH, fc.UNCONDITIONAL_BRANCH):
                if ins.op0_kind == OpKind.NEAR_BRANCH64:
                    kind = "call" if flow == fc.CALL else "conditional" if flow == fc.CONDITIONAL_BRANCH else "jump"
                    todo.append(ins.near_branch_target)
                    yield ins.ip, kind, ins.near_branch_target
                else:
                    yield ins.ip, "special", None
                if flow == fc.UNCONDITIONAL_BRANCH:
                    break
            elif flow == fc.INDIRECT_CALL:
                yield ins.ip, "indirect_call", None
            else:
                kind = "return" if flow == fc.RETURN else "indirect_jump" if flow == fc.INDIRECT_BRANCH else "special"
                yield ins.ip, kind, None
                break


def write_graph(path, images, roots):
    """Keep terminal and unresolved sites too. No depth, function or time cutoff."""
    counts = {}
    with path.open("wb") as raw, gzip.GzipFile(filename="", fileobj=raw, mode="wb", compresslevel=1, mtime=0) as out:
        out.write(b"image\tsite\tkind\ttarget\n")
        for label, code, start in images:
            totals = Counter()
            for site, kind, target in scan(code, start, roots):
                dst = "-" if target is None else f"{target:08X}"
                out.write(f"{label}\t{site:08X}\t{kind}\t{dst}\n".encode("ascii"))
                totals[kind] += 1
            counts[label] = dict(totals)
    return counts
