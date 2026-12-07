"""Compare two probe logs (same probe spec, stock vs SkylineVice).

  py -3.12 svtrace_probe_diff.py <probes.jsonl A> <probes.jsonl B> [--regs] [--json]

Arguments may be ``probes.jsonl`` files, capture directories (their
``probe`` events) or trace roots. Per probe name: hit counts on both sides and
the first hit index whose ``vals`` (and with ``--regs`` also ``regs``) differ,
naming the key and both values. Exit code 1 when anything differs.
"""

from __future__ import annotations

import argparse
import json
import sys
from collections import OrderedDict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from svtrace_events import Event, read_jsonl, resolve_capture_dir  # noqa: E402


def load_probes(path: str | Path) -> list[Event]:
    p = Path(path)
    if p.is_file():
        events = read_jsonl(p)
    else:
        events = []
        if (p / "probes.jsonl").is_file():
            events += read_jsonl(p / "probes.jsonl")
        try:
            cap = resolve_capture_dir(p)
            events += read_jsonl(cap / "events.jsonl")
        except FileNotFoundError:
            pass
    probes = [e for e in events if e.kind == "probe"]
    probes.sort(key=lambda e: (e.seq, e.get("hit") or 0))
    return probes


def by_name(events: list[Event]) -> "OrderedDict[str, list[Event]]":
    out: "OrderedDict[str, list[Event]]" = OrderedDict()
    for e in events:
        out.setdefault(str(e.get("name")), []).append(e)
    return out


def _values(e: Event, regs: bool) -> dict:
    vals = dict(e.get("vals") or {})
    if regs:
        for k, v in (e.get("regs") or {}).items():
            vals[f"reg.{k}"] = v
    return vals


def diff(a: list[Event], b: list[Event], regs: bool = False) -> dict:
    na, nb = by_name(a), by_name(b)
    names = list(na) + [n for n in nb if n not in na]
    rows = []
    for name in names:
        ha, hb = na.get(name, []), nb.get(name, [])
        row = {"name": name, "hits_a": len(ha), "hits_b": len(hb), "first_diff": None, "status": "same"}
        for i, (x, y) in enumerate(zip(ha, hb)):
            va, vb = _values(x, regs), _values(y, regs)
            for key in list(va) + [k for k in vb if k not in va]:
                if va.get(key, "<missing>") != vb.get(key, "<missing>"):
                    row["first_diff"] = {
                        "index": i, "key": key,
                        "a": va.get(key, "<missing>"), "b": vb.get(key, "<missing>"),
                        "seq_a": x.seq, "seq_b": y.seq,
                        "at_a": x.get("at"), "at_b": y.get("at"),
                    }
                    break
            if row["first_diff"]:
                break
        if row["first_diff"]:
            row["status"] = "value"
        elif len(ha) != len(hb):
            row["status"] = "only-a" if not hb else "only-b" if not ha else "hits"
        rows.append(row)
    return {"probes": rows, "differences": sum(r["status"] != "same" for r in rows)}


def to_markdown(d: dict, a: str, b: str) -> str:
    out = ["# svtrace probe diff", "", f"- A: `{a}`", f"- B: `{b}`",
           f"- probes differing: **{d['differences']}** of {len(d['probes'])}", "",
           "| probe | status | hits A | hits B | first divergence |", "|---|---|---|---|---|"]
    for r in d["probes"]:
        fd = r["first_diff"]
        text = f"hit {fd['index']}: `{fd['key']}` A={fd['a']} B={fd['b']}" if fd else ""
        out.append(f"| {r['name']} | {r['status']} | {r['hits_a']} | {r['hits_b']} | {text} |")
    out.append("")
    return "\n".join(out)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("a")
    ap.add_argument("b")
    ap.add_argument("--regs", action="store_true", help="also compare captured registers")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args(argv)
    d = diff(load_probes(args.a), load_probes(args.b), args.regs)
    if args.json:
        print(json.dumps(d, indent=1))
    else:
        if hasattr(sys.stdout, "reconfigure"):
            sys.stdout.reconfigure(encoding="utf-8")
        print(to_markdown(d, args.a, args.b))
    return 1 if d["differences"] else 0


if __name__ == "__main__":
    sys.exit(main())
