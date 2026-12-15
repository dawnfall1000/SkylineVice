"""Ordered frame report for one svtrace capture (Markdown + JSON).

  py -3.12 svtrace_report.py <capture dir | events.jsonl | trace root> [-o PREFIX] [--json]

Work items, in capture order:
  * ``gpu.draw`` / ``gpu.dispatch`` / ``gpu.flip`` (what the GPU executed), each
    attributed to the ``agc.call`` named by its ``call`` seq;
  * ``agc.call`` draw/dispatch/flip/submit calls no GPU event refers to (an
    AGC-only capture, or bridge mode where the GPU layer is absent);
  * ``native.draw|clear|dispatch|present`` from the SkylineVice arena.

Items are grouped per frame (``frame`` markers) into passes: consecutive items
sharing a colour target. Each item shows its engine chain, symbolized, with the
producer (first frame above the AGC import wrapper, see
``svtrace_symbolize.producer_index``) highlighted. A per-producer table follows.
"""

from __future__ import annotations

import argparse
import json
import sys
from collections import OrderedDict
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

from svtrace_events import (  # noqa: E402
    Capture,
    Event,
    guest,
    is_agc_work,
    load_capture,
    parse_int,
    split_frames,
)
from svtrace_symbolize import Symbolizer, _src, latest_stage_table, producer_index  # noqa: E402


def _hex(v: Any) -> str | None:
    n = parse_int(v) if not isinstance(v, int) else v
    return None if n is None else f"{n:x}"


def _agc_kind(fn: str) -> str:
    low = fn.lower()
    if "dispatch" in low:
        return "dispatch"
    if "draw" in low:
        return "draw"
    if "flip" in low:
        return "flip"
    return "submit"


def _target_of(e: Event) -> dict | None:
    """Colour target 0 identity from ``rt[]`` (GPU) or ``target`` (native)."""
    t = e.get("target")
    if isinstance(t, dict):
        out = {k: t[k] for k in ("id", "addr", "w", "h", "fmt", "engine_fmt", "mask") if k in t}
        return out or None
    rts = e.get("rt")
    if isinstance(rts, list) and rts and isinstance(rts[0], dict):
        r = rts[0]
        out = {k: r[k] for k in ("addr", "w", "h", "fmt", "mask", "mip", "slice") if k in r}
        if parse_int(out.get("addr")) in (0, None) and not out.get("w"):
            return None
        return out
    return None


def target_key(t: dict | None) -> str:
    if not t:
        return "(no colour target)"
    ident = t.get("id") or t.get("addr")
    parts = []
    if ident is not None:
        parts.append(f"@{_hex(ident) or ident}")
    if t.get("w") or t.get("h"):
        parts.append(f"{t.get('w')}x{t.get('h')}")
    fmt = t.get("engine_fmt", t.get("fmt"))
    if fmt is not None:
        parts.append(f"fmt={fmt}")
    return " ".join(parts) or "(target)"


def _shaders(e: Event) -> dict[str, str]:
    sh = e.get("shaders")
    out: dict[str, str] = {}
    if isinstance(sh, dict):
        for stage, v in sh.items():
            if isinstance(v, dict):
                text = v.get("hash") or _hex(v.get("addr")) or v.get("id")
            else:
                text = _hex(v) if isinstance(v, (int, str)) and parse_int(v) is not None else v
            if text not in (None, "", "0"):
                out[stage] = str(text)
    if e.get("pipeline") is not None:
        out.setdefault("pipeline", str(e.get("pipeline")))
    return out


def _textures(e: Event) -> list[str]:
    out = []
    for t in e.get("tex") or ():
        if not isinstance(t, dict):
            continue
        name = f"{t.get('stage', '?')}{t.get('slot', '')}:{_hex(t.get('addr')) or '?'}"
        if t.get("w"):
            name += f" {t.get('w')}x{t.get('h')}"
        if t.get("fmt") is not None:
            name += f" fmt={t.get('fmt')}"
        out.append(name)
    return out


def build_items(cap: Capture, sym: Symbolizer | None) -> list[dict]:
    by_seq = cap.by_seq()
    referenced: set[int] = set()
    for e in cap.events:
        call_seq = e.num("call") if e.kind.startswith("gpu.") else None
        if call_seq:
            referenced.add(call_seq)
    # With the GPU layer present, a draw/dispatch/flip call no GPU event refers
    # to was recorded but not executed inside this capture (the CPU records
    # ahead of the GPU); it is counted, not listed.
    has_gpu = any(e.kind in ("gpu.draw", "gpu.dispatch") for e in cap.events)
    cap.meta.setdefault("_unexecuted_agc", 0)
    items: list[dict] = []
    frames = split_frames(cap.events)
    for frame_name, events in frames:
        # A handoff is metadata about an existing draw. Only the last accepted
        # write can supply a presented world image, and only in this frame.
        writes: dict[int, Event] = {}
        for e in events:
            k = e.kind
            if k == "native.world_write":
                if type(e.get("gen")) is int:
                    writes[e.get("gen")] = e
                continue
            item: dict[str, Any] | None = None
            call: Event | None = None
            if k in ("gpu.draw", "gpu.dispatch", "gpu.flip"):
                call = by_seq.get(e.num("call") or -1)
                item = {
                    "source": "gpu",
                    "kind": k.split(".", 1)[1],
                    "op": e.get("op") or k,
                    "call": call.seq if call else None,
                    "fn": call.fn if call else None,
                    "ret": call.ret if call else None,
                    "chain": call.chain if call else e.chain,
                }
            elif (is_agc_work(e) or e.kind == "agc.submit") and e.seq not in referenced:
                kind = "submit" if e.kind == "agc.submit" else _agc_kind(e.fn)
                if has_gpu and kind != "submit":
                    cap.meta["_unexecuted_agc"] += 1
                    continue
                item = {
                    "source": "agc",
                    "kind": kind,
                    "op": e.fn,
                    "call": e.seq,
                    "fn": e.fn,
                    "ret": e.ret,
                    "chain": e.chain,
                }
            elif k.startswith("native.") and k != "native.skip":
                site = e.site
                chain = e.chain or ([site] if site else [])
                item = {
                    "source": "native",
                    "kind": k.split(".", 1)[1],
                    "op": e.get("owner") or k,
                    "call": None,
                    "fn": None,
                    "ret": None,
                    "chain": chain,
                    "site": site.va if site else None,
                    "replaces": guest(e.get("replaces")).va if guest(e.get("replaces")) else None,
                    "gen": e.get("gen"),
                }
            if item is None:
                continue
            chain_vas = [g.va for g in item["chain"] if g.valid]
            if item["source"] == "native":
                pidx = 0 if item.get("site") is not None else None
                if pidx is not None and chain_vas and chain_vas[0] != item["site"]:
                    chain_vas = [item["site"]] + chain_vas
                if k == "native.present" and e.get("owner") == "world.finish_and_present":
                    gen = e.get("gen")
                    write = writes.pop(gen, None) if type(gen) is int else None
                    if (write is not None and write.seq < e.seq
                            and e.get("route") in ("sampled", "direct")
                            and write.get("route") == e.get("route")):
                        item["world_write"] = dict(write.raw)
            else:
                pidx = producer_index(chain_vas, sym)
            item.update(
                seq=e.seq,
                frame=frame_name,
                chain=chain_vas,
                ret=item["ret"].va if item.get("ret") is not None else None,
                producer_index=pidx,
                producer=chain_vas[pidx] if pidx is not None and chain_vas else None,
                scan=bool(e.get("scan")) or bool(item["call"] and by_seq.get(item["call"]) and by_seq[item["call"]].scanned),
                count=e.num("count") if isinstance(e.get("count"), int) else e.get("count"),
                instances=e.get("instances"),
                groups=e.get("groups"),
                target=_target_of(e),
                depth=e.get("depth"),
                shaders=_shaders(e),
                textures=_textures(e),
            )
            item["target_key"] = target_key(item["target"]) if item["kind"] not in ("flip", "submit", "present") else "(present)"
            items.append(item)
    return items


def frame_names(cap: Capture) -> list[str]:
    return [name for name, _ in split_frames(cap.events)]


def summarize(items: list[dict], frames: list[str], sym: Symbolizer | None) -> list[dict]:
    work_frames = [f for f in frames if f != "pre"] or frames
    groups: "OrderedDict[tuple, dict]" = OrderedDict()
    for it in items:
        key = (it["source"], it["producer"])
        g: dict[str, Any] | None = groups.get(key)
        if g is None:
            g = groups[key] = {
                "source": it["source"],
                "producer": it["producer"],
                "producer_text": describe(sym, it["producer"], it["source"]),
                "kinds": OrderedDict(),
                "ops": OrderedDict(),
                "total": 0,
                "per_frame": OrderedDict((f, 0) for f in work_frames),
                "targets": [],
                "shaders": [],
                "counts": [],
                "first_seq": it["seq"],
            }
        g["total"] += 1
        g["kinds"][it["kind"]] = g["kinds"].get(it["kind"], 0) + 1
        g["ops"][it["op"]] = g["ops"].get(it["op"], 0) + 1
        g["per_frame"][it["frame"]] = g["per_frame"].get(it["frame"], 0) + 1
        if it["target_key"] not in g["targets"]:
            g["targets"].append(it["target_key"])
        sh = ",".join(f"{k}={v}" for k, v in it["shaders"].items())
        if sh and sh not in g["shaders"]:
            g["shaders"].append(sh)
        if it["count"] is not None:
            g["counts"].append(it["count"])
    out = []
    for g in groups.values():
        pf = [v for v in g["per_frame"].values()]
        g["per_frame_list"] = pf
        g["kinds"] = dict(g["kinds"])
        g["ops"] = dict(g["ops"])
        g["per_frame"] = dict(g["per_frame"])
        out.append(g)
    return out


def describe(sym: Symbolizer | None, va: int | None, source: str = "gpu") -> str:
    if va is None:
        return "(unattributed)"
    if sym is None:
        return f"{va:08X}"
    # Native sites are instruction VAs; chain entries are return addresses.
    return sym.lookup(va, ret=(source != "native")).short()


def chain_text(sym: Symbolizer | None, it: dict, limit: int = 8) -> str:
    parts = []
    for i, va in enumerate(it["chain"][:limit]):
        native_site = it["source"] == "native" and i == 0
        text = sym.lookup(va, ret=not native_site).short() if sym else f"{va:08X}"
        if i == it["producer_index"]:
            text = f"**{text}**"
        parts.append(text)
    if len(it["chain"]) > limit:
        parts.append(f"... (+{len(it['chain']) - limit})")
    return " <- ".join(parts) if parts else "(no chain)"


def passes_of(items: list[dict]) -> list[dict]:
    passes: list[dict] = []
    for it in items:
        if passes and passes[-1]["target"] == it["target_key"]:
            passes[-1]["items"].append(it)
        else:
            passes.append({"target": it["target_key"], "items": [it]})
    return passes


def _jsonable_item(it: dict, sym: Symbolizer | None) -> dict:
    d = dict(it)
    d["chain"] = [f"{va:08X}" for va in it["chain"]]
    d["chain_sym"] = [describe(sym, va, "native" if (it["source"] == "native" and i == 0) else "gpu")
                      for i, va in enumerate(it["chain"])]
    for key in ("producer", "ret", "site", "replaces"):
        if d.get(key) is not None:
            d[key] = f"{d[key]:08X}"
    d["producer_text"] = describe(sym, it["producer"], it["source"])
    return d


def build_report(cap: Capture, sym: Symbolizer | None) -> dict:
    items = build_items(cap, sym)
    frames = frame_names(cap)
    report_frames = []
    for name in frames:
        fitems = [it for it in items if it["frame"] == name]
        if not fitems:
            continue
        counts: dict[str, int] = {}
        for it in fitems:
            counts[f"{it['source']}.{it['kind']}"] = counts.get(f"{it['source']}.{it['kind']}", 0) + 1
        report_frames.append({
            "name": name,
            "counts": counts,
            "passes": [
                {"target": p["target"], "items": [_jsonable_item(it, sym) for it in p["items"]]}
                for p in passes_of(fitems)
            ],
        })
    producers = summarize(items, frames, sym)
    for g in producers:
        if g["producer"] is not None:
            g["producer"] = f"{g['producer']:08X}"
    return {
        "capture": str(cap.path),
        "meta": cap.meta,
        "kinds": cap.kinds(),
        "unexecuted_agc": cap.meta.pop("_unexecuted_agc", 0),
        "warnings": cap.warnings,
        "symbols": sym.sources if sym else [],
        "frames": report_frames,
        "producers": producers,
    }


def to_markdown(report: dict) -> str:
    out = [f"# svtrace report: `{report['capture']}`", ""]
    meta = report.get("meta") or {}
    if meta:
        brief = {k: meta[k] for k in ("mode", "flip", "frames", "channels", "title", "kyty") if k in meta}
        out += [f"meta: `{json.dumps(brief)}`", ""]
    out += ["events: " + ", ".join(f"{k}={v}" for k, v in sorted(report["kinds"].items())), ""]
    if report.get("unexecuted_agc"):
        out += [f"agc draw/dispatch/flip calls recorded but not executed in this capture: "
                f"{report['unexecuted_agc']}", ""]
    for w in report.get("warnings") or ():
        out.append(f"> warning: {w}")
    for fr in report["frames"]:
        out += [f"## Frame {fr['name']}", ""]
        out.append("counts: " + ", ".join(f"{k}={v}" for k, v in fr["counts"].items()))
        out.append("")
        for pi, p in enumerate(fr["passes"]):
            out += [f"### Pass {pi}: {p['target']} ({len(p['items'])} items)", ""]
            for it in p["items"]:
                head = f"- `#{it['seq']}` {it['source']}.{it['kind']} `{it['op']}`"
                if write := it.get("world_write"):
                    head += f" via #{write['seq']} `{write.get('owner')}` ({write['route']})"
                    if isinstance(write.get("source_image"), int):
                        head += f" source={write['source_image']:#x}"
                    if isinstance(write.get("destination"), int):
                        head += f" destination={write['destination']:#x}"
                if it.get("count") is not None:
                    head += f" n={it['count']}"
                if it.get("instances") not in (None, 1):
                    head += f" inst={it['instances']}"
                if it.get("groups"):
                    head += f" groups={it['groups']}"
                if it.get("call"):
                    head += f" call=#{it['call']} {it.get('fn') or ''} ret={it.get('ret') or '-'}"
                if it.get("gen") is not None:
                    head += f" gen={it['gen']}"
                if it.get("scan"):
                    head += " (scanned chain)"
                out.append(head)
                chain = []
                for i, s in enumerate(it["chain_sym"][:8]):
                    chain.append(f"**{s}**" if i == it["producer_index"] else s)
                if len(it["chain_sym"]) > 8:
                    chain.append(f"... (+{len(it['chain_sym']) - 8})")
                out.append("  - chain: " + (" <- ".join(chain) if chain else "(none)"))
                if it["shaders"]:
                    out.append("  - shaders: " + ", ".join(f"{k}={v}" for k, v in it["shaders"].items()))
                if it["textures"]:
                    out.append("  - textures: " + "; ".join(it["textures"]))
                if it.get("depth"):
                    out.append(f"  - depth: `{json.dumps(it['depth'])}`")
            out.append("")
    out += ["## Producers", "",
            "| producer site | source | kinds | total | per frame | targets | shaders |",
            "|---|---|---|---|---|---|---|"]
    for g in report["producers"]:
        kinds = ", ".join(f"{k}={v}" for k, v in g["kinds"].items())
        out.append(
            f"| {g['producer_text']} | {g['source']} | {kinds} | {g['total']} | "
            f"{'/'.join(str(v) for v in g['per_frame_list'])} | {'; '.join(g['targets'])} | "
            f"{'; '.join(g['shaders'][:4])}{' ...' if len(g['shaders']) > 4 else ''} |"
        )
    out.append("")
    return "\n".join(out)


def make_symbolizer(args) -> Symbolizer | None:
    if getattr(args, "no_symbols", False):
        return None
    stage = None if args.no_stage else latest_stage_table(args.stage)
    return Symbolizer(_src(args.names), _src(args.symbols), stage)


def add_symbol_args(ap: argparse.ArgumentParser) -> None:
    ap.add_argument("--names", help="IDA names markdown")
    ap.add_argument("--symbols", help="symbols TSV")
    ap.add_argument("--stage", help="stage label or *-app-windows.tsv (default: newest)")
    ap.add_argument("--no-stage", action="store_true")
    ap.add_argument("--no-symbols", action="store_true")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("capture")
    ap.add_argument("-o", "--out", help="write PREFIX.md and PREFIX.json")
    ap.add_argument("--json", action="store_true", help="print JSON instead of Markdown")
    add_symbol_args(ap)
    args = ap.parse_args(argv)
    cap = load_capture(args.capture)
    report = build_report(cap, make_symbolizer(args))
    md = to_markdown(report)
    if args.out:
        Path(args.out + ".md").write_text(md, encoding="utf-8")
        Path(args.out + ".json").write_text(json.dumps(report, indent=1, default=str), encoding="utf-8")
        print(f"wrote {args.out}.md and {args.out}.json")
    elif args.json:
        print(json.dumps(report, indent=1, default=str))
    else:
        if hasattr(sys.stdout, "reconfigure"):
            sys.stdout.reconfigure(encoding="utf-8")
        print(md)
    return 0


if __name__ == "__main__":
    sys.exit(main())
