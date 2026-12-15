"""Pair SKYLINEVICE_DIAG_RT_RECEIPTS events from one native boot."""

import argparse
import json
import re
from collections import defaultdict
from pathlib import Path


RECEIPT = re.compile(
    r"SkylineVice RT (submitted|retired) scene=(\d+) serial=(\d+) "
    r"frame=FrameGeneration \{ owner: (\d+), epoch: (\d+), slot: (\d+), generation: (\d+) \}"
)


def summarize(lines):
    """Count unique submissions and the frames whose observed scenes all retired."""
    submissions = defaultdict(set)
    matched = {}
    orphaned = set()
    duplicate_submissions = duplicate_retirements = 0
    incomplete = 0
    for number, line in enumerate(lines):
        incomplete += line.count("SkylineVice RT submitted ") + line.count("SkylineVice RT retired ")
        for event in RECEIPT.finditer(line):
            incomplete -= 1
            scene, serial, owner, epoch, slot, generation = map(int, event.groups()[1:])
            frame = owner, epoch, slot, generation
            key = frame, scene, serial
            if event[1] == "submitted":
                if key in submissions[frame]:
                    duplicate_submissions += 1
                submissions[frame].add(key)
            elif key in matched:
                duplicate_retirements += 1
            elif key in submissions.get(frame, ()):
                # An earlier orphan cannot satisfy a later submission.
                matched[key] = number
            elif key in orphaned:
                duplicate_retirements += 1
            else:
                orphaned.add(key)

    # A later submission can extend a frame that looked complete mid-log.
    multi_scene_frames = 0
    last_multi_scene = None
    last_line = -1
    for frame, keys in submissions.items():
        scenes = {scene for _, scene, _ in keys}
        if len(scenes) < 2 or any(key not in matched for key in keys):
            continue
        multi_scene_frames += 1
        completed = max(matched[key] for key in keys)
        if completed > last_line:
            last_line = completed
            owner, epoch, slot, generation = frame
            last_multi_scene = dict(owner=owner, epoch=epoch, slot=slot,
                                    generation=generation, scenes=sorted(scenes))

    submitted = sum(map(len, submissions.values()))
    return {
        "incomplete_records": incomplete,
        "submitted": submitted,
        "retired": len(matched),
        "pending": submitted - len(matched),
        "unmatched_retired": len(orphaned),
        "duplicate_submissions": duplicate_submissions,
        "duplicate_retirements": duplicate_retirements,
        "multi_scene_frames": multi_scene_frames,
        "last_multi_scene": last_multi_scene,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    args = parser.parse_args()
    with args.log.open(encoding="utf-8", errors="replace") as lines:
        print(json.dumps(summarize(lines), indent=2))


if __name__ == "__main__":
    main()
