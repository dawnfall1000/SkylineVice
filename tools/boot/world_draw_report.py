"""Summarize normal boot evidence without treating recording as GPU completion."""
import re
import sys
from pathlib import Path


PAIR = re.compile(r'effect=Some\("([^"]+)"\).*?pass=Some\((\d+)\)')
MODEL = re.compile(r"model mesh (?:indirect|direct) recorded: effect=(\S+) pass=(\d+)")
ROW = re.compile(r"model geometry snapshot: (\w+) slot=(\d+) row=(\d+) .*?bytes: (\d+), stride: (\d+)")
SLOTS = re.compile(
    r"mesh draw assembly missing \(table, slot, stage, field\) "
    r"(\[[^\]]*\]) resolved (\[[^\]]*\]) table A roots "
    r'(\[(?:[^\]"]|"(?:[^"\\]|\\.)*")*\])'
)


def report(lines):
    proxies, models, rows, failures = set(), set(), set(), set()
    for number, line in enumerate(lines, 1):
        if "mesh list recorded graph=" in line and (pair := PAIR.search(line)):
            proxies.add(pair.groups())
        if match := MODEL.search(line):
            models.add("/".join(match.groups()))
        if match := ROW.search(line):
            semantic, slot, row, size, stride = match.groups()
            rows.add(f"A{slot}=row{row}/{semantic}({size}B,stride={stride})")
        # A long material dump can push the actual slot report past the
        # 700-character excerpt in boot-only.sh. Read the original line.
        if match := SLOTS.search(line):
            pair = PAIR.search(line)
            label = "/".join(pair.groups()) if pair else "mesh"
            missing, resolved, roots = match.groups()
            entry = f"{label} missing={missing} resolved={resolved} roots={roots}"
        elif "observed native-material-bind-skip:" in line:
            entry = line.split("observed native-material-bind-skip:", 1)[1].strip()
        else:
            continue
        if entry not in failures:
            failures.add(entry)
            yield f"line {number} {entry}"
    if proxies or models or rows:
        yield " ".join([f"Recorded effect/pass pairs  proxy={len(proxies)} model={len(models)}", *sorted(models)])
        if rows:
            yield "Geometry snapshots  " + " ".join(sorted(rows))


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        path = Path(arg)
        with path.open(encoding="utf-8", errors="replace") as log:
            for entry in report(log):
                print(path.name, entry)
