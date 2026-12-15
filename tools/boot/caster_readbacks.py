"""Summarize caster indirect copies and post-render markers in device-loss logs.

Last means highest readback registration index and then highest copied row.
This ordering does not establish draw completion or identify a faulting draw.
"""
import argparse
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
import re


PREFIX = "SkylineVice GPU device lost: "
CASTER = re.compile(r"readback #(\d+) caster indirect rows\b.*? frame (\d+): (.*?) \| (.*)")
MARKER = re.compile(r"caster completion marker #\d+ frame (\d+) reached=(true|false)\b")
ROW = re.compile(r"(?:^|\s)(\d+):\[(\d+),\s*(\d+),\s*(\d+)\](?=\s|$)")
STAGES = re.compile(r"\bstages=\[([^\]]*)\]")


@dataclass
class Frame:
    copied: int = 0
    maximum: tuple | None = None
    last: tuple | None = None
    groups: tuple | None = None
    stages: str = "unknown"
    reached: int = 0
    unreached: int = 0

    def observe(self, index, row, xyz, packets):
        # A partial sentinel triplet is not a usable indirect command either.
        if xyz[1] == 0xD1EC7000 or max(xyz) >= 0xFFFFFFFF:
            return
        self.copied += 1
        self.maximum = tuple(map(max, self.maximum or xyz, xyz))
        if self.last is None or (index, row) > self.last:
            self.last = index, row
            self.groups = xyz
            # The logger omits pending rows but retains every packet description.
            stage = STAGES.search(packets[row]) if row < len(packets) else None
            self.stages = stage.group(1) if stage else "unknown"


def summarize(lines):
    frames = defaultdict(Frame)
    for line in lines:
        if PREFIX not in line:
            continue
        message = line.partition(PREFIX)[2]
        if match := MARKER.match(message):
            frame = frames[int(match[1])]
            if match[2] == "true":
                frame.reached += 1
            else:
                frame.unreached += 1
        elif match := CASTER.match(message):
            frame = frames[int(match[2])]
            packets = match[4].split("; ")
            for entry in ROW.finditer(match[3]):
                row, x, y, z = map(int, entry.groups())
                frame.observe(int(match[1]), row, (x, y, z), packets)
    return frames


def report(lines):
    for number, frame in sorted(summarize(lines).items()):
        last = "none" if frame.last is None else f"#{frame.last[0]} row={frame.last[1]}"
        yield (f"frame={number} copied_indirect_rows={frame.copied} "
               f"last_registered_copy={last} stages=[{frame.stages}] "
               f"groups={frame.groups} max_xyz={frame.maximum} "
               f"markers_reached={frame.reached} markers_unreached={frame.unreached}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs="+", type=Path)
    for path in parser.parse_args().logs:
        try:
            with path.open(encoding="utf-8", errors="replace") as stream:
                summaries = list(report(stream))
        except OSError as exc:
            parser.error(str(exc))
        for line in summaries or ["no caster indirect readbacks or completion markers"]:
            print(path, line)


if __name__ == "__main__":
    main()
