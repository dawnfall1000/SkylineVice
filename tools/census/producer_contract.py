"""Reconcile reviewed stock operations with mounted passes even without a boot."""
import csv
from collections import Counter

# Sites in RunDeferredLightingFramePass. Keep non-shader operations in sequence.
# Pass identities are for the observed world72s selectors, never a selector default.
RIPPLE = (
    ("01985389", "positive", "settings", None),
    ("019858F2", "body+first", "wind", 0),
    ("01985A02", "body+first", "stream1", 1),
    ("01985A41", "body+first", "mips_7fe8", None),
    ("01985A4C", "body+first", "latch", None),
    ("01985D3D", "body", "stream2", 2),
    ("019860A4", "body", "rectangle", 4),
    ("019863F6", "body+third", "stream3", 3),
    ("01986435", "body", "mips_8028", None),
    ("019866BD", "body+tail", "tail_unresolved", None),
)


def inventory(root, catalogs, steps=RIPPLE):
    expected = {}
    for member, (_, passes) in catalogs.items():
        for (effect, ordinal), p in passes.items():
            key = member, p["effect_id"], str(ordinal)
            if key in expected or p["effect"] != effect or p["pass"] != key[2]:
                raise ValueError(f"duplicate or inconsistent producer candidate {key}")
            expected[key] = p
    pending = dict(expected)
    seen = set()
    counts = Counter(mapped=0, unmapped=0, non_pass=0)
    with (root / "producer_contract.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow("site condition operation member effect_id pass technique variation stages status".split())

        def emit(site, condition, op, key, status):
            p = expected.get(key, {})
            writer.writerow([site, condition, op, *(key or ("-", "-", "-")),
                             *(p.get(k, "-") for k in ("technique", "variation", "stages")), status])
            counts[status] += 1

        for site, condition, op, n in steps:
            if site in seen:
                raise ValueError(f"duplicate stock site {site}")
            seen.add(site)
            if n is None:
                emit(site, condition, op, None, "non_pass")
                continue
            key = "main", "42", str(n)
            p = expected.get(key)
            if not p or (p["effect"], p["technique_id"], p["variation"], p["stages"]) != (
                    "deferred_lighting", str(n), "0", f"0-{144+n},1-{295+n}"):
                raise ValueError(f"stale world72s selector at {site}")
            pending.pop(key, None)
            emit(site, condition, op, key, "mapped")
        for key in pending:
            emit("-", "-", "-", key, "unmapped")
    return dict(counts, passes=len(expected), linked=len(expected)-len(pending),
                sites=len(seen), execution_verified=False)


def check_markers(logs, result):
    # Independent byte scan also catches markers dropped by a stricter regex.
    markers = 0
    for path in logs:
        data = path.read_bytes()
        prefix = b"MV-06 legacy frame: ripple"
        markers += data.count(prefix) + data.count(b"ripple first=") - data.count(prefix + b" first=")
    if markers != result["events"]:
        raise ValueError(f"lost ripple markers {markers} vs {result['events']}")
    return dict(result, markers=markers)
