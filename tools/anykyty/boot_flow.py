"""Export an ordered, argument-free view of one stock Kyty graphics boot."""
import json
import re
import sys
from pathlib import Path

if __package__:
    from .import_samples import BUILD, SHA, CallSites
else:
    from import_samples import BUILD, SHA, CallSites


def snapshot(rows, resolve):
    threads, returns, stacks = {}, {}, {}
    frames, paths, events = [], [], []
    first = previous = None
    for row in rows:
        seq, stamp = row["seq"], row["t"]
        if any(type(n) is not int or not 0 <= n < 2**53 for n in (seq, stamp, row["tid"])):
            raise ValueError("Invalid trace index, clock or thread")
        if first is None:
            first, previous = seq, stamp
        if seq != first + len(events) // 2 or stamp < previous:
            raise ValueError("Expected contiguous calls and a monotonic trace clock")
        if row["k"] not in ("agc.call", "shader.create", "res.register") or not re.fullmatch(
            r"sce(?:Agc|VideoOut)[A-Za-z0-9_]+", row["fn"]
        ):
            raise ValueError("Unsupported graphics call")
        chain = row["chain"]
        if not chain or row["ret"] != chain[0]:
            raise ValueError("Return address disagrees with captured stack")
        indices = []
        for frame in reversed(chain):
            addr = frame["va"]
            if frame["m"] != 0 or not re.fullmatch("[0-9A-Fa-f]{8}", addr):
                raise ValueError("Expected a title-relative address")
            va = addr.upper()
            if va not in returns:
                loc = resolve(int(va, 16))
                site = owner = None
                if loc["status"] == "decoded-call":
                    site, owner = (f"{int(loc[key], 16):08X}" for key in ("site_elf", "producer_elf"))
                returns[va] = len(frames)
                frames.append([va, site, owner])
            indices.append(returns[va])
        lane = threads.setdefault(row["tid"], len(threads))
        path = (lane, row["fn"], tuple(indices))
        if path not in stacks:
            stacks[path] = len(paths)
            paths.append([lane, row["fn"], indices])
        events.extend([stamp - previous, stacks[path]])
        previous = stamp
    if first is None:
        raise ValueError("Empty trace")
    return dict(build=BUILD, sha256=SHA, first=first, frames=frames, paths=paths, events=events)


if __name__ == "__main__":
    source, output = map(Path, sys.argv[1:])
    with source.open("rb") as stream:
        data = snapshot(map(json.loads, stream), CallSites.retail().locate)
    print(len(data["events"]) // 2, "calls,", len(data["paths"]), "paths,",
          sum(bool(f[1]) for f in data["frames"]), "decoded of", len(data["frames"]), "frames")
    output.write_bytes((json.dumps(data, separators=(",", ":")) + "\n").encode())
