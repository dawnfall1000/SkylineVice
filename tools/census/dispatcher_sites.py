"""Static dispatcher overlay for the PE census. Never modifies isolation credit."""
import csv
from collections import Counter

if __package__:
    from .mv_dispatch import mv_sites
    from .post_sites import post_sites
else:
    from mv_dispatch import mv_sites
    from post_sites import post_sites


def classify(edges, plans):
    seen = set()
    for caller, site, target, kind, status in edges:
        plan = plans.get(int(caller, 16))
        if plan is None or status != "UNCOVERED":
            continue
        key = int(site, 16), int(target, 16)
        if key[0] in seen:
            raise ValueError(f"duplicate dispatcher site {site}")
        seen.add(key[0])
        route = plan.get(key)
        if route is None:
            if any(pc == key[0] for pc, _ in plan):
                raise ValueError(f"dispatcher target mismatch {site}")
            route = ("", "", "unlisted", "outside pass list, check inline or shared owner")
        yield caller, site, target, kind, *route


def write_dispatch(path, repo, edges):
    plans = {0x0369E590: mv_sites(repo), 0x03837D00: post_sites(repo)}
    rows = list(classify(edges, plans))
    with path.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow("caller call_site callee kind seq group disposition reason".split())
        writer.writerows(rows)
    return dict(Counter((row[0], row[6]) for row in rows))
