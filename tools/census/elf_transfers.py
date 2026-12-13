"""Compare original executable control flow to both converted images at identical roots."""
import gzip
import hashlib
from collections import Counter

if __package__:
    from . import closure_delta, direct_closure
else:
    import closure_delta, direct_closure

RETAIL = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"


def compare(code, start, roots, images, out):
    if not roots:
        raise ValueError("empty ELF root set")
    original = {}
    counts = Counter()
    for pc, kind, dst in direct_closure.scan(code, start, roots):
        original[pc] = (kind, "-" if dst is None else f"{dst:08X}")
        counts[kind] += 1
    if counts.total() != len(original):
        raise ValueError("duplicate ELF transfer")
    stock, staged = images["stock"], images["staged"]
    statuses = Counter()
    out.write(b"site\telf_kind\telf_target\tstock_kind\tstock_target\tstaged_kind\tstaged_target\tstatus\n")
    for pc in sorted(original.keys() | stock.keys() | staged.keys()):
        a, b, c = (table.get(pc, closure_delta.MISSING) for table in (original, stock, staged))
        if a == closure_delta.MISSING:
            status = "outside_elf_walk"
        elif b == c == closure_delta.MISSING:
            status = "elf_only"
        elif a != b:
            status = "conversion_difference"
        elif a != c:
            status = "stage_difference"
        elif a[0] in closure_delta.UNRESOLVED:
            status = "unresolved"
        else:
            status = "same"
        statuses[status] += 1
        out.write(("\t".join((f"{pc:08X}", *a, *b, *c, status)) + "\n").encode("ascii"))
    return dict(roots=len(roots), kinds=dict(counts), statuses=dict(statuses),
                union_sites=statuses.total(), execution_verified=False)


def audit(batch, elf, totals, rows):
    data = elf.read_bytes()
    if hashlib.sha256(data).hexdigest() != RETAIL:
        raise ValueError("unknown PS5 retail ELF layout")
    # Pinned retail PT_LOAD PF_X, VA 0. No data or zero-fill past p_filesz.
    roots = {int(r["root"], 16) for r in rows(batch / "archive/root_sources.tsv")
             if r["status"] == "walked"}
    images = closure_delta._read(batch / "direct_closure.tsv.gz", totals)
    path = batch / "archive/elf_transfers.tsv.gz"
    with path.open("wb") as stream, gzip.GzipFile(
            filename="", fileobj=stream, mode="wb", compresslevel=1, mtime=0) as out:
        return compare(data[0x4000:0x4000 + 150377180], 0, roots, images, out)
