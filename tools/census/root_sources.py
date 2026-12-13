"""Independently reconstruct the expected renderer roots and direct edge multiset."""
import csv
from collections import Counter, defaultdict

if __package__:
    from .job_coverage import job_entries
else:
    from job_coverage import job_entries


def check_roots(batch, repo, rows):
    sources = defaultdict(set)
    base = repo / "docs/engine/renderer-boundary"
    for r in rows(base / "boundary.tsv"):
        if r["side"] in ("RENDERER", "MIXED"):
            sources[int(r["va"], 16)].add(r["side"])
    edges = Counter()
    for r in rows(base / "boundary_edges.tsv"):
        for role in ("caller", "callee"):
            sources[int(r[role], 16)].add(role)
        edges[r["caller"], r["call_site"], r["callee"], r["kind"]] += 1
    count = edges.total()
    for r in rows(batch / "edges.tsv"):
        key = r["caller"], r["site"], r["target"], r["kind"]
        if edges[key] <= 0:
            raise ValueError(f"unexpected boundary edge {key}")
        edges[key] -= 1
    if edges.total():
        raise ValueError(f"missing {edges.total()} boundary edges")
    for kind, enqueue, body in job_entries(repo):
        sources[enqueue].add(f"enqueue_{kind}")
        sources[body].add(f"job_{kind}")
    bodies = {body for _, _, body in job_entries(repo)}
    for table in ("frontier.tsv", "edges.tsv"):
        for r in rows(batch / table):
            if r["kind"] in ("jmp", "jmp_short") and int(r["target"], 16) in bodies:
                sources[int(r["site"], 16)].add("job_tail_candidate")
    walk = {"stock": Counter(), "staged": Counter()}
    for r in rows(batch / "walk.tsv"):
        walk[r["image"]][int(r["root"], 16)] += 1
    for image, roots in walk.items():
        if sources.keys() != roots.keys():
            raise ValueError(f"{image} root mismatch {sorted(sources.keys() ^ roots.keys())[:5]}")
    unknown = set()
    for r in rows(batch / "archive/jobs.tsv"):
        if int(r["reports"]):
            address = int(r["job_fn"], 16)
            if address not in sources:
                unknown.add(address)
            sources[address].add("observed_job")
    with (batch / "archive/root_sources.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow("root sources stock_rows staged_rows status".split())
        for address, roles in sorted(sources.items()):
            writer.writerow([f"{address:08X}", ",".join(sorted(roles)), walk["stock"][address],
                             walk["staged"][address], "observed_outside_walk" if address in unknown else "walked"])
    return dict(roots=len(walk["stock"]), edges=count, observed_outside_walk=len(unknown))
