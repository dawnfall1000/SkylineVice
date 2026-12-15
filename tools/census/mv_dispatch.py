"""Static MainView row dispatch when selected. No execution or completion inference."""
import csv
import re
from collections import Counter

if __package__:
    from . import mainview_sites
else:
    import mainview_sites


# Native registration observed in live3o's "pass groups registered" line.
# Recheck native_mainview/registry.rs and the geometry and lighting factories
# on registration changes. A group can cover only a subset of its rows.
GROUPS = frozenset({"MV-05", "MV-06", "MV-07", "MV-08", "MV-09", "MV-15", "MV-16"})


def dispatch(sites, plan):
    arms = re.findall(r'^\s*\((\d+),\s*"([^"]+)"\)\s*=>\s*T0Op::(\w+)', plan, re.M)
    ops = {(int(seq), name): op for seq, name, op in arms}
    if not ops or len(ops) != len(arms) or len(arms) != plan.count("=> T0Op::"):
        raise ValueError("review native_mainview/plan.rs T0 arms")
    moved = Counter(map(int, re.findall(r'Moved\s*\{\s*seq:\s*(\d+)', plan)))
    counts = Counter()
    matched = set()
    result = {}
    for seq, _, site, target, name, group, placement, *_ in sites:
        key = (seq, name)
        op = ops.get(key)
        counts[seq] += 1
        if op:
            matched.add(key)
        if seq in moved:
            if not op:
                raise ValueError(f"moved MainView row {seq} lacks a matching T0 operation")
            status, reason = "registered", f"plan.rs MOVED T0Op::{op} at host row under camera gate"
        elif placement != "MainLine":
            status, reason = "untouched", f"plan.rs Step::NotMainLine ({placement})"
        elif op == "DefaultStateStackCamera":
            status, reason = "omitted", "job.rs DefaultStateStackCamera logs and skips unresolved stack camera"
        elif op:
            owner = "job.rs phase boundary" if op in {"Begin", "End"} else "plan.rs Step::T0"
            status, reason = "registered", f"{owner} T0Op::{op}"
        elif group in GROUPS:
            status, reason = "group-only", f"live3o registry.rs {group} Step::Group, row ownership unresolved"
        else:
            status, reason = "omitted", f"plan.rs Step::Unowned, job.rs skips {group} row when selected"
        result[int(site, 16), int(target, 16)] = seq, group, status, reason
    if ops.keys() - matched:
        raise ValueError(f"unmatched MainView T0 arms {sorted(ops.keys() - matched)}")
    if any(counts[seq] != n for seq, n in moved.items()):
        raise ValueError("MainView MOVED multiplicity mismatch")
    return result


def mv_sites(repo):
    table, rust, elf = mainview_sites.sources(repo)
    with table.open(encoding="utf-8", newline="") as stream:
        rows = list(csv.DictReader(stream, delimiter="\t"))
    plan = rust.with_name("plan.rs").read_text(encoding="utf-8")
    with elf.open("rb") as stream:
        sites = mainview_sites.reconcile(rows, rust.read_text(encoding="utf-8"), stream)
        return dispatch(sites, plan)
