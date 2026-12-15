"""Compare two boundary_coverage.py edges.tsv snapshots of the same inventory."""

import argparse
import re
from collections import Counter
from pathlib import Path


ADDRESS = re.compile(r"[0-9A-Fa-f]{8,16}")
STATUSES = {
    "UNCOVERED", "caller-entry-cut", "caller-block-cut", "callee-entry-cut", "site-arm",
    "callee-covered-inside", "callee-stock-ok", "callee-stock-guard",
}


def _read(path: Path):
    edges = {}
    with path.open(encoding="utf-8-sig") as src:
        if src.readline().rstrip("\n") != "caller\tsite\ttarget\tkind\tstatus":
            raise ValueError(f"{path}: invalid header")
        for n, line in enumerate(src, 2):
            fields = line.rstrip("\n").split("\t")
            if len(fields) != 5:
                raise ValueError(f"{path}:{n}: expected five fields")
            if not all(ADDRESS.fullmatch(value) for value in fields[:3]):
                raise ValueError(f"{path}:{n}: invalid address")
            caller, site, target = (int(value, 16) for value in fields[:3])
            kind, status = fields[3:]
            if kind not in {"call", "jmp"}:
                raise ValueError(f"{path}:{n}: invalid kind {kind!r}")
            if status not in STATUSES:
                raise ValueError(f"{path}:{n}: invalid status {status!r}")
            if site in edges:
                raise ValueError(f"{path}:{n}: duplicate site {site:08X}")
            edges[site] = (caller, target, kind), status
    if not edges:
        raise ValueError(f"{path}: empty inventory")
    return edges


def compare(before: Path, after: Path, top: int = 10) -> str:
    """Group changed classifications by target, preserving covered-to-covered changes."""
    if top < 0:
        raise ValueError("--top must be nonnegative")
    old, new = _read(before), _read(after)
    if missing := old.keys() - new.keys():
        raise ValueError(f"{after}: missing site {min(missing):08X}")
    if added := new.keys() - old.keys():
        raise ValueError(f"{after}: added site {min(added):08X}")

    changes = Counter()
    remaining = Counter()
    total = len(old)
    previous = current = 0
    for site, (identity, prior) in old.items():
        new_identity, status = new[site]
        if new_identity != identity:
            raise ValueError(f"{after}: changed edge identity at {site:08X}")
        target = identity[1]
        previous += prior != "UNCOVERED"
        current += status != "UNCOVERED"
        if prior != status:
            changes[target, prior, status] += 1
        elif status == "UNCOVERED":
            remaining[target] += 1

    delta = current - previous
    lines = [
        f"before {previous}/{total} ({previous / total:.2%}) uncovered={total - previous}",
        f"after {current}/{total} ({current / total:.2%}) uncovered={total - current}",
        f"delta {delta:+d} ({100 * delta / total:+.2f} pp)",
    ]
    for (target, prior, status), count in sorted(changes.items()):
        lines.append(f"transition {target:08X} {prior} -> {status} count={count}")
    for target in sorted(remaining, key=lambda t: (-remaining[t], t))[:top]:
        lines.append(f"still-uncovered {target:08X} count={remaining[target]}")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--top", type=int, default=10,
                        help="targets with the most sites uncovered in both snapshots")
    args = parser.parse_args(argv)
    try:
        print(compare(args.before, args.after, args.top))
    except (OSError, ValueError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
