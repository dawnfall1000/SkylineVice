"""Reconcile the direct control-flow inventories from direct_closure.write_graph."""
import gzip
import re
from collections import Counter
from pathlib import Path
from tempfile import NamedTemporaryFile


DIRECT = {"call", "conditional", "jump"}
UNRESOLVED = {"outside", "invalid", "special", "indirect_call", "indirect_jump"}
KINDS = {kind: kind for kind in DIRECT | UNRESOLVED | {"return"}}
ADDRESS = re.compile(r"(?:[0-9A-F]{8}|[1-9A-F][0-9A-F]{8,15})")
MISSING = ("-", "-")


def _read(path, expected):
    images = {"stock": {}, "staged": {}}
    if not isinstance(expected, dict) or expected.keys() != images.keys():
        raise ValueError("direct closure requires stock and staged counts")
    for label, totals in expected.items():
        if (not isinstance(totals, dict) or not totals
                or any(k not in KINDS or type(v) is not int or v <= 0 for k, v in totals.items())):
            raise ValueError(f"invalid direct closure counts for {label}")
    counts = {label: Counter() for label in images}
    with gzip.open(path, "rt", encoding="ascii") as src:
        if src.readline() != "image\tsite\tkind\ttarget\n":
            raise ValueError("invalid direct closure header")
        for n, line in enumerate(src, 2):
            fields = line.rstrip("\n").split("\t")
            if len(fields) != 4:
                raise ValueError(f"direct closure row {n}: expected four fields")
            label, site, kind, target = fields
            if label not in images or kind not in KINDS or not ADDRESS.fullmatch(site):
                raise ValueError(f"direct closure row {n}: invalid image, kind or site")
            if not (ADDRESS.fullmatch(target) if kind in DIRECT else target == "-"):
                raise ValueError(f"direct closure row {n}: invalid {kind} target {target!r}")
            address = int(site, 16)
            if address in images[label]:
                raise ValueError(f"direct closure row {n}: duplicate {label} site {site}")
            images[label][address] = (KINDS[kind], target)
            counts[label][kind] += 1
    for label, totals in counts.items():
        if dict(totals) != expected[label]:
            raise ValueError(f"direct closure {label} counts disagree: {dict(totals)} vs {expected[label]}")
    return images


def _status(stock, staged):
    # Reachability can change without altering the instruction. A site absent
    # from the staged walk is never evidence that its operation was served.
    if stock == MISSING:
        return "staged_only"
    if staged == MISSING:
        return "stock_only"
    if stock[0] in UNRESOLVED:
        return "persistent_unresolved" if staged[0] in UNRESOLVED else "was_unresolved"
    if staged[0] in UNRESOLVED:
        return "became_unresolved"
    return "changed" if stock != staged else None


def write_delta(batch: Path, expected: dict) -> dict:
    """Write all differing sites plus every unresolved site in either walk."""
    images = _read(batch / "direct_closure.tsv.gz", expected)
    stock, staged = images["stock"], images["staged"]
    sites = sorted(stock.keys() | staged.keys())
    statuses = Counter()
    changed = 0
    report = batch / "archive" / "closure_delta.tsv"
    report.parent.mkdir(parents=True, exist_ok=True)
    tmp = NamedTemporaryFile("w", dir=report.parent, encoding="ascii", newline="", delete=False)
    try:
        with tmp:
            tmp.write("site\tstock_kind\tstock_target\tstaged_kind\tstaged_target\tstatus\n")
            for site in sites:
                before, after = stock.get(site, MISSING), staged.get(site, MISSING)
                status = _status(before, after)
                if status is None:
                    continue
                changed += before != after
                statuses[status] += 1
                tmp.write("\t".join((f"{site:08X}", *before, *after, status)) + "\n")
        Path(tmp.name).replace(report)
    finally:
        Path(tmp.name).unlink(missing_ok=True)
    return {
        "union_sites": len(sites),
        "changed_sites": changed,
        "rows": statuses.total(),
        "unresolved": {label: sum(totals.get(k, 0) for k in UNRESOLVED) for label, totals in expected.items()},
        "statuses": dict(statuses),
    }
