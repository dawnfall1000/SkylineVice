"""Select normal local world boots in an explicitly bounded observation period."""
from pathlib import Path


def window(first, last):
    first, last = first.resolve(), last.resolve()
    if first.parent != last.parent or not all(p.match("ps5-kyty-world*.log.err") for p in (first, last)):
        raise ValueError("expected world boot endpoints from one directory")
    low, high = first.stat().st_mtime_ns, last.stat().st_mtime_ns
    if low > high:
        raise ValueError("reversed boot window")
    middle = []
    for path in first.parent.glob("ps5-kyty-world*.log.err"):
        if path in (first, last):
            continue
        stamp = path.stat().st_mtime_ns
        if low <= stamp <= high:
            middle.append((stamp, path))
    if first == last:
        if middle:
            raise ValueError("ambiguous single boot window")
        return [first]
    return [first, *(p for _, p in sorted(middle)), last]


def check_window(logs):
    if not logs:
        raise ValueError("missing world boot logs")
    paths = [Path(p).resolve() for p in logs]
    expected = window(paths[0], paths[-1])
    if paths != expected:
        missing = [p.name for p in expected if p not in paths]
        raise ValueError(f"incomplete or reordered world boot window, missing={missing}")
    return len(paths)
