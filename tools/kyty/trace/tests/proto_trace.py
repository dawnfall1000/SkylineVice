"""Convert the prototype tracer's text log (``target/agc-trace-menu.txt``,
``third_party/KytyPS5/src/common/svTrace.h`` at 4e76b94) into an svtrace
capture directory, for tests.

Old line format:
  F <flip> [begin]                                  frame boundary
  C <tid> <fn> ret=<va> chain=<va,...>              AGC import call
  A <tid> <cb addr> <dw>                            dwords the last call wrote
  P <addr> <hdr>                                    executed PM4 packet
  G <op> rt0=<addr> <W-1>x<H-1> fmt=.. mask=.. z=.. ps=.. vs=.. cs=.. n=..

The prototype printed the raw CB_COLOR0 extent fields (width - 1, height -
1); the converter writes real extents. A ``G`` line is attributed to the call
whose command range contains the last executed packet, which is what the GPU
layer's ``call`` field carries. ``AgcDriverSubmit*`` becomes ``agc.submit``; the
first executed packet of an ``AgcDcbSetFlip`` range becomes ``gpu.flip``.
"""

from __future__ import annotations

import bisect
import json
from pathlib import Path


def _g(va: str) -> dict:
    return {"m": 0, "va": f"{int(va, 16):08X}"}


def convert(lines, out_dir: Path) -> Path:
    out_dir.mkdir(parents=True, exist_ok=True)
    events: list[dict] = []
    seq = 0
    ranges: list[tuple[int, int, int]] = []  # (start, end, call seq), sorted by start
    calls: dict[int, dict] = {}
    last_call: dict | None = None
    last_packet_call = 0
    flipped: set[int] = set()
    first_flip = None
    t = 0

    def emit(ev: dict) -> dict:
        nonlocal seq, t
        seq += 1
        t += 1000
        ev = {"seq": seq, "t": t, **ev}
        events.append(ev)
        return ev

    def call_for(addr: int) -> int:
        i = bisect.bisect_right([r[0] for r in ranges], addr) - 1
        if i >= 0 and addr < ranges[i][1]:
            return ranges[i][2]
        return 0

    for raw in lines:
        parts = raw.strip().split()
        if not parts:
            continue
        tag = parts[0]
        if tag == "F":
            flip = int(parts[1])
            phase = "begin" if first_flip is None else "end"
            first_flip = flip if first_flip is None else first_flip
            emit({"k": "frame", "flip": flip, "phase": phase})
        elif tag == "C":
            tid, fn = int(parts[1], 16), parts[2]
            fields = dict(p.split("=", 1) for p in parts[3:] if "=" in p)
            chain = [_g(v) for v in fields.get("chain", "").split(",") if v]
            kind = "agc.submit" if fn.startswith("AgcDriverSubmit") else "agc.call"
            ev = emit({"tid": tid, "k": kind, "fn": fn, "ret": _g(fields["ret"]), "chain": chain})
            calls[ev["seq"]] = ev
            last_call = ev
        elif tag == "A" and last_call is not None:
            addr, dw = int(parts[2], 16), int(parts[3])
            last_call.setdefault("cb", f"{addr:x}")
            last_call["dw"] = last_call.get("dw", 0) + dw
            ranges.append((addr, addr + 4 * dw, last_call["seq"]))
            ranges.sort()
        elif tag == "P":
            addr, hdr = int(parts[1], 16), int(parts[2], 16)
            call = call_for(addr)
            last_packet_call = call
            ev = {"k": "gpu.packet", "addr": f"{addr:x}", "hdr": f"{hdr:x}", "op": f"{(hdr >> 8) & 0xff:02x}"}
            if call:
                ev["call"] = call
            emit(ev)
            fn = calls.get(call, {}).get("fn", "")
            if call and "SetFlip" in fn and call not in flipped:
                flipped.add(call)
                emit({"k": "gpu.flip", "call": call, "op": fn})
        elif tag == "G":
            op = parts[1]
            fields = dict(p.split("=", 1) for p in parts[2:] if "=" in p)
            extent = next((p for p in parts[2:] if "x" in p and "=" not in p), "0x0")
            w, h = (int(v) for v in extent.split("x"))
            rt_addr = int(fields.get("rt0", "0"), 16)
            ev: dict = {"k": "gpu.dispatch" if "Dispatch" in op else "gpu.draw", "op": op}
            if last_packet_call:
                ev["call"] = last_packet_call
            if "Dispatch" in op:
                ev["groups"] = int(fields.get("n", "0"))
                ev["shaders"] = {"cs": fields.get("cs", "0")}
            else:
                ev["count"] = int(fields.get("n", "0"))
                ev["rt"] = [{"addr": f"{rt_addr:x}", "w": w + 1, "h": h + 1,
                             "fmt": int(fields.get("fmt", "0")), "mask": fields.get("mask", "0")}]
                z = int(fields.get("z", "0"), 16)
                if z:
                    ev["depth"] = {"addr": f"{z:x}"}
                ev["shaders"] = {"vs": fields.get("vs", "0"), "ps": fields.get("ps", "0")}
            emit(ev)
    with open(out_dir / "events.jsonl", "w", encoding="utf-8") as f:
        for ev in events:
            f.write(json.dumps(ev, separators=(",", ":")) + "\n")
    meta = {"flip": first_flip, "frames": 1, "channels": 3, "mode": "stock",
            "modules": [{"index": 0, "name": "eboot.bin", "base": "0", "size": "0", "main": True}],
            "source": "converted prototype trace"}
    (out_dir / "meta.json").write_text(json.dumps(meta), encoding="utf-8")
    return out_dir
