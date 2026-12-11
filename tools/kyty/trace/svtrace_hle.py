"""Read svtrace hle dumps (``<svtrace dir>/hle-<seq>.json``, channel ``hle``).

Prints, per thread, the HLE imports it is inside right now (outermost first), with
threads ordered by their oldest in-flight call, then the last K events of the
chosen thread(s), and optionally the most-called imports.

Guest return addresses are symbolised through ``_decomp-text/ps5-retail/names.tsv``
(``va  name  kind``; ELF VA = host address - main module base from the dump's
``modules``) as ``name+0xoff`` of the nearest label at or below ``ret - 1``.
Kyty function names are mapped to SCE names by NID through
``target/wk-r71-kytybound/boundary.tsv`` when present.

  py -3 tools/kyty/trace/svtrace_hle.py target/svtrace/sv            # newest hle-*.json
  py -3 tools/kyty/trace/svtrace_hle.py target/svtrace/sv/hle-3.json --thread 12 --last 60
  py -3 tools/kyty/trace/svtrace_hle.py DIR --thread all --last 10 --top 25
  py -3 tools/kyty/trace/svtrace_hle.py DIR --json                   # machine-readable summary

``--thread`` takes a kyty thread id, an OS tid, a dump index (``#3``) or a
substring of the thread name; ``all`` selects every thread.
"""

from __future__ import annotations

import argparse
import bisect
import csv
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
NAME_ROOTS = [REPO, Path("D:/SkylineVice")]


def find(relative: str) -> Path | None:
    for root in NAME_ROOTS:
        p = root / relative
        if p.exists():
            return p
    return None


class Names:
    def __init__(self, path: Path | None):
        self.vas: list[int] = []
        self.names: list[str] = []
        if path is None:
            return
        rows = []
        with open(path, encoding="utf-8", errors="replace", newline="") as f:
            reader = csv.reader(f, delimiter="\t")
            for row in reader:
                if len(row) < 2 or row[0] == "va":
                    continue
                try:
                    rows.append((int(row[0], 16), row[1]))
                except ValueError:
                    continue
        rows.sort()
        self.vas = [r[0] for r in rows]
        self.names = [r[1] for r in rows]

    def lookup(self, va: int, ret: bool = True) -> str | None:
        if not self.vas:
            return None
        probe = va - 1 if ret else va
        i = bisect.bisect_right(self.vas, probe) - 1
        if i < 0:
            return None
        off = va - self.vas[i]
        if off > 0x100000:
            return None
        return f"{self.names[i]}+{off:#x}" if off else self.names[i]


def load_nids(path: Path | None) -> dict[str, str]:
    out: dict[str, str] = {}
    if path is None:
        return out
    with open(path, encoding="utf-8", errors="replace", newline="") as f:
        for row in csv.DictReader(f, delimiter="\t"):
            nid, name = row.get("nid"), row.get("name")
            if nid and name:
                out.setdefault(nid, name)
    return out


class Dump:
    def __init__(self, path: Path, names: Names, nids: dict[str, str]):
        self.path = path
        self.data = json.loads(path.read_text(encoding="utf-8"))
        self.names = names
        self.imports = {imp["id"]: imp for imp in self.data.get("imports", [])}
        self.nids = nids
        self.main_base = None
        self.modules = []
        for m in self.data.get("modules", []):
            base, size = int(m["base"], 16), int(m["size"], 16)
            self.modules.append((base, size, m.get("name", "?"), m.get("main", False)))
            if m.get("main"):
                self.main_base = base

    def import_name(self, ident: int, fallback: str = "?") -> str:
        imp = self.imports.get(ident)
        if imp is None:
            return fallback
        sce = self.nids.get(imp.get("nid", ""))
        return f"{imp['name']} ({sce})" if sce else imp["name"]

    def where(self, hex_addr: str) -> str:
        addr = int(hex_addr, 16)
        if addr == int(self.data.get("exit_stub", "0"), 16):
            return f"{addr:#x} (hle exit stub)"
        for base, size, name, main in self.modules:
            if base <= addr < base + size:
                va = addr - base
                if main:
                    sym = self.names.lookup(va)
                    return f"{va:08X}" + (f" {sym}" if sym else "")
                return f"{name}+{va:#x}"
        return f"{addr:#x}"

    def threads(self):
        return self.data.get("threads", [])


def thread_label(t: dict) -> str:
    name = t.get("name") or "?"
    return f"#{t['index']} kyty={t['kyty_tid']} tid={t['os_tid']} '{name}'"


def select(dump: Dump, spec: str | None) -> list[dict]:
    if spec is None:
        return []
    threads = dump.threads()
    if spec == "all":
        return threads
    out = []
    for t in threads:
        if spec.startswith("#") and spec[1:].isdigit() and t["index"] == int(spec[1:]):
            out.append(t)
        elif spec.isdigit() and (t["kyty_tid"] == int(spec) or t["os_tid"] == int(spec)):
            out.append(t)
        elif not spec.isdigit() and spec.lower() in (t.get("name") or "").lower():
            out.append(t)
    return out


def summary(dump: Dump) -> dict:
    rows = []
    for t in dump.threads():
        frames = [
            {
                "name": dump.import_name(f["id"], f.get("name", "?")),
                "age_ms": f["age_ms"],
                "args": f["args"],
                "ret": dump.where(f["ret"]),
            }
            for f in t.get("in_flight", [])
        ]
        rows.append({"thread": thread_label(t), "events_total": t["events_total"], "in_flight": frames})
    return {"file": str(dump.path), "reason": dump.data.get("reason"), "threads": rows}


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("dump", help="hle-<seq>.json or an svtrace directory (newest hle dump)")
    ap.add_argument("--thread", help="kyty tid, OS tid, #index, name substring or 'all'")
    ap.add_argument("--last", type=int, default=40, help="events per selected thread (default 40)")
    ap.add_argument("--top", type=int, default=0, help="print the N most-called imports")
    ap.add_argument("--idle", action="store_true", help="also list threads with nothing in flight")
    ap.add_argument("--names", help="names.tsv (default _decomp-text/ps5-retail/names.tsv)")
    ap.add_argument("--nids", help="NID table with nid/name columns (default target/wk-r71-kytybound/boundary.tsv)")
    ap.add_argument("--json", action="store_true", help="print the in-flight summary as JSON")
    args = ap.parse_args(argv)

    path = Path(args.dump)
    if path.is_dir():
        dumps = sorted(path.glob("hle-*.json"), key=lambda p: p.stat().st_mtime)
        if not dumps:
            print(f"no hle-*.json in {path}", file=sys.stderr)
            return 1
        path = dumps[-1]
    names = Names(Path(args.names) if args.names else find("_decomp-text/ps5-retail/names.tsv"))
    nids = load_nids(Path(args.nids) if args.nids else find("target/wk-r71-kytybound/boundary.tsv"))
    dump = Dump(path, names, nids)

    if args.json:
        print(json.dumps(summary(dump), indent=1))
        return 0

    d = dump.data
    print(f"{path}  reason={d.get('reason')!r} flip={d.get('flip')} threads={len(dump.threads())} "
          f"imports={len(dump.imports)} tsc/ms={d.get('tsc_per_ms')}")

    def oldest_age(t: dict) -> float:
        frames = t.get("in_flight", [])
        return max((f["age_ms"] for f in frames), default=-1.0)

    print("\n== in-flight HLE imports per thread (threads by oldest call; frames outermost first) ==")
    for t in sorted(dump.threads(), key=oldest_age, reverse=True):
        frames = t.get("in_flight", [])
        if not frames and not args.idle:
            continue
        extra = []
        if t.get("overflows"):
            extra.append(f"overflows={t['overflows']}")
        if t.get("foreign_exits"):
            extra.append(f"foreign_exits={t['foreign_exits']}")
        print(f"{thread_label(t)} events={t['events_total']} depth={t['depth']} {' '.join(extra)}".rstrip())
        if not frames:
            events = t.get("events", [])
            if events:
                last = events[-1]
                print(f"    idle; last {last['k']} {dump.import_name(last['id'], last['name'])} "
                      f"{last['age_ms']:.1f} ms ago")
            continue
        for depth, f in enumerate(frames):
            print(f"    [{depth}] {dump.import_name(f['id'], f.get('name', '?'))}  age={f['age_ms']:.1f} ms  "
                  f"args=({', '.join(f['args'])})  from {dump.where(f['ret'])}")

    for t in select(dump, args.thread):
        events = t.get("events", [])[-args.last:] if args.last > 0 else []
        print(f"\n== last {len(events)} events of {thread_label(t)} (oldest first) ==")
        for e in events:
            name = dump.import_name(e["id"], e.get("name", "?"))
            indent = "  " * min(e.get("d", 0), 16)
            if e["k"] == "exit":
                print(f"  {e['age_ms']:10.3f} ms ago {indent}<- {name} rax={e['rax']} "
                      f"({e['dur_ms']:.3f} ms)")
            else:
                mark = "->" if e["k"] == "enter" else "-> (no exit capture)"
                print(f"  {e['age_ms']:10.3f} ms ago {indent}{mark} {name}({', '.join(e['args'])}) "
                      f"from {dump.where(e['ret'])}")
    if args.thread and not select(dump, args.thread):
        print(f"\nno thread matches {args.thread!r}", file=sys.stderr)

    if args.top:
        print(f"\n== top {args.top} imports by calls ==")
        for imp in sorted(d.get("imports", []), key=lambda i: i["calls"], reverse=True)[: args.top]:
            print(f"  {imp['calls']:>12}  {dump.import_name(imp['id'])}  nid={imp['nid']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
