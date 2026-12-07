"""Diff a stock Kyty capture against a SkylineVice (bridge) capture by engine site.

  py -3.12 svtrace_diff.py <stock capture> <skylinevice capture> [-o PREFIX] [--json]

Stock work items (``gpu.draw|dispatch|flip``, or ``agc.call`` work when the
capture has no GPU layer) are grouped by producer site (first frame above the
AGC import wrapper). SkylineVice items are matched to a stock group when:

  * a ``native.*`` event's ``replaces`` (ELF VA of the stock call the owner
    supersedes, for hooks placed elsewhere, e.g. at a function entry) is the
    producer's call instruction;
  * a ``native.*`` event's ``site`` (ELF VA of the hooked instruction) is the
    producer's call instruction (``ret - 7 <= site <= ret``) or any frame of
    the stock chain above the wrapper (the arena may hook a caller); exact
    producer matches win over chain matches;
  * an ``agc.call``/``gpu.*`` item in the SkylineVice run (work still reaching
    the console layer) has the same producer;
  * a ``native.skip`` event (owner entered, declined, replayed stock) names a
    matching site.

Status per stock site:
  ``absent``     nothing in the SkylineVice run reaches the site;
  ``no-native``  reached (base AGC call or native.skip) but no native.* work;
  ``differs``    per-frame count, target extent/format or vertex count differ;
  ``ok``.
SkylineVice-only native sites are listed as ``extra`` (informational).
Exit code 1 when any site is absent, no-native or differs; 0 otherwise.

Formats are compared only when the native event carries ``target.engine_fmt``
(the engine/AGC format code); Vulkan ``fmt`` values are shown, not compared.
"""

from __future__ import annotations

import argparse
import json
import sys
from collections import OrderedDict
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

from svtrace_events import guest, load_capture  # noqa: E402
from svtrace_report import add_symbol_args, build_items, describe, frame_names, make_symbolizer  # noqa: E402
from svtrace_symbolize import Symbolizer  # noqa: E402

CALL_SLACK = 7  # longest x86 call encoding before a return address


def _site_matches(site: int, ret: int) -> bool:
    return ret - CALL_SLACK <= site <= ret


def _frames_of(items: list[dict], frames: list[str]) -> int:
    work = {it["frame"] for it in items}
    named = [f for f in frames if f != "pre" and f in work] or [f for f in frames if f in work]
    return max(1, len(named))


def _extent(t: dict | None) -> tuple | None:
    if not t or not t.get("w"):
        return None
    return (int(t["w"]), int(t["h"]))


def _engine_fmt(t: dict | None, native: bool) -> Any:
    if not t:
        return None
    if native:
        return t.get("engine_fmt")
    return t.get("fmt")


def _count(it: dict) -> int | None:
    c = it.get("count")
    return c if isinstance(c, int) else None


def diff(stock_cap, sv_cap, sym: Symbolizer | None) -> dict:
    stock_items = [it for it in build_items(stock_cap, sym) if it["kind"] != "submit"]
    sv_items = build_items(sv_cap, sym)
    stock_frames = _frames_of(stock_items, frame_names(stock_cap))
    sv_frames = _frames_of(sv_items, frame_names(sv_cap))

    groups: "OrderedDict[int | None, dict]" = OrderedDict()
    for it in stock_items:
        g = groups.setdefault(it["producer"], {
            "producer": it["producer"],
            "stock": [],
            "native": [],
            "base": [],
            "skips": [],
            "chain_sites": set(),
        })
        g["stock"].append(it)
        p = it["producer_index"] or 0
        g["chain_sites"].update(it["chain"][p:])

    def find_group(site: int, exact_only: bool = False):
        for g in groups.values():
            if g["producer"] is not None and _site_matches(site, g["producer"]):
                return g
        if exact_only:
            return None
        for g in groups.values():
            if any(_site_matches(site, va) for va in g["chain_sites"]):
                return g
        return None

    extras: "OrderedDict[int | None, list]" = OrderedDict()
    for it in sv_items:
        if it["source"] == "native":
            site = it.get("site")
            g = find_group(it["replaces"], exact_only=True) if it.get("replaces") is not None else None
            if g is None and site is not None:
                g = find_group(site)
            if g is None:
                extras.setdefault(site, []).append(it)
            else:
                g["native"].append(it)
        elif it["kind"] != "submit" and it["producer"] is not None:
            g = find_group(it["producer"], exact_only=True)
            if g is not None:
                g["base"].append(it)
    for e in sv_cap.of("native.skip"):
        site = guest(e.get("site"))
        replaces = guest(e.get("replaces"))
        g = find_group(replaces.va, exact_only=True) if replaces else None
        if g is None and site:
            g = find_group(site.va)
        if g is not None:
            g["skips"].append({"seq": e.seq, "site": site.va, "reason": e.get("reason")})

    sites = []
    failing = 0
    for g in groups.values():
        stock, native = g["stock"], g["native"]
        s_pf = round(len(stock) / stock_frames, 2)
        n_pf = round(len(native) / sv_frames, 2)
        problems: list[str] = []
        if not native:
            status = "no-native" if (g["base"] or g["skips"]) else "absent"
        else:
            if s_pf != n_pf:
                problems.append(f"count/frame stock {s_pf:g} vs native {n_pf:g}")
            for i, (a, b) in enumerate(zip(stock, native)):
                ea, eb = _extent(a["target"]), _extent(b["target"])
                if ea and eb and ea != eb:
                    problems.append(f"item {i}: extent {ea[0]}x{ea[1]} vs {eb[0]}x{eb[1]}")
                fa, fb = _engine_fmt(a["target"], False), _engine_fmt(b["target"], True)
                if fa is not None and fb is not None and fa != fb:
                    problems.append(f"item {i}: format {fa} vs {fb}")
                ca, cb = _count(a), _count(b)
                if ca is not None and cb is not None and ca != cb:
                    problems.append(f"item {i}: count {ca} vs {cb}")
                if len(problems) >= 8:
                    problems.append("...")
                    break
            status = "differs" if problems else "ok"
        if status != "ok":
            failing += 1
        first = stock[0]
        sites.append({
            "producer": f"{g['producer']:08X}" if g["producer"] is not None else None,
            "producer_text": describe(sym, g["producer"]),
            "status": status,
            "kinds": sorted({it["kind"] for it in stock}),
            "stock_total": len(stock),
            "stock_per_frame": s_pf,
            "native_total": len(native),
            "native_per_frame": n_pf,
            "native_owners": sorted({str(it["op"]) for it in native}),
            "native_sites": sorted({f"{it['site']:08X}" for it in native if it.get("site") is not None}),
            "base_calls": len(g["base"]),
            "skips": len(g["skips"]),
            "first_stock_seq": first["seq"],
            "stock_targets": sorted({it["target_key"] for it in stock}),
            "native_targets": sorted({it["target_key"] for it in native}),
            "problems": problems,
        })
    extra = [{
        "site": f"{site:08X}" if site is not None else None,
        "site_text": describe(sym, site, "native"),
        "total": len(its),
        "per_frame": round(len(its) / sv_frames, 2),
        "owners": sorted({str(it["op"]) for it in its}),
        "kinds": sorted({it["kind"] for it in its}),
    } for site, its in extras.items()]
    return {
        "stock": str(stock_cap.path),
        "skylinevice": str(sv_cap.path),
        "stock_frames": stock_frames,
        "skylinevice_frames": sv_frames,
        "sites": sites,
        "extra": extra,
        "differences": failing,
    }


def to_markdown(d: dict) -> str:
    out = [
        "# svtrace diff",
        "",
        f"- stock: `{d['stock']}` ({d['stock_frames']} frames)",
        f"- skylinevice: `{d['skylinevice']}` ({d['skylinevice_frames']} frames)",
        f"- sites with differences: **{d['differences']}** of {len(d['sites'])}",
        "",
        "| status | producer site | kinds | stock/frame | native/frame | native owners | base calls | notes |",
        "|---|---|---|---|---|---|---|---|",
    ]
    order = {"absent": 0, "no-native": 1, "differs": 2, "ok": 3}
    for s in sorted(d["sites"], key=lambda s: (order[s["status"]], s["first_stock_seq"])):
        notes = "; ".join(s["problems"])
        if s["skips"]:
            notes = (notes + "; " if notes else "") + f"{s['skips']} native.skip"
        out.append(
            f"| {s['status']} | {s['producer_text']} | {','.join(s['kinds'])} | {s['stock_per_frame']:g} | "
            f"{s['native_per_frame']:g} | {', '.join(s['native_owners'])} | {s['base_calls']} | {notes} |"
        )
    if d["extra"]:
        out += ["", "## SkylineVice-only native sites (informational)", "",
                "| site | kinds | per frame | owners |", "|---|---|---|---|"]
        for e in d["extra"]:
            out.append(f"| {e['site_text']} | {','.join(e['kinds'])} | {e['per_frame']:g} | {', '.join(e['owners'])} |")
    out.append("")
    return "\n".join(out)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("stock")
    ap.add_argument("skylinevice")
    ap.add_argument("-o", "--out", help="write PREFIX.md and PREFIX.json")
    ap.add_argument("--json", action="store_true")
    add_symbol_args(ap)
    args = ap.parse_args(argv)
    sym = make_symbolizer(args)
    d = diff(load_capture(args.stock), load_capture(args.skylinevice), sym)
    md = to_markdown(d)
    if args.out:
        Path(args.out + ".md").write_text(md, encoding="utf-8")
        Path(args.out + ".json").write_text(json.dumps(d, indent=1), encoding="utf-8")
        print(f"wrote {args.out}.md and {args.out}.json ({d['differences']} differing sites)")
    elif args.json:
        print(json.dumps(d, indent=1))
    else:
        if hasattr(sys.stdout, "reconfigure"):
            sys.stdout.reconfigure(encoding="utf-8")
        print(md)
    return 1 if d["differences"] else 0


if __name__ == "__main__":
    sys.exit(main())
