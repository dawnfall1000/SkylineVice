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


def reviewed_routes(directory):
    routes = {}
    for path in sorted(directory.glob("*.tsv")):
        with path.open(encoding="utf-8-sig", newline="") as src:
            reader = csv.reader(src, delimiter="\t")
            if next(reader, None) != "caller call_site callee disposition reason".split():
                raise ValueError(f"{path}: unexpected route schema")
            for caller, site, target, disposition, reason in reader:
                key = caller, site, target
                if key in routes or not reason.strip() or disposition not in {
                    "native", "partial", "refused", "omitted", "untouched"
                }:
                    raise ValueError(f"{path}: invalid or duplicate review {key}")
                routes[key] = disposition, reason
    return routes


def apply_reviews(rows, reviews, inventory):
    # A newly installed PE cut can remove a reviewed site from the output.
    # The reviewed triple must still exist in the original inventory.
    stale = reviews.keys() - {tuple(edge[:3]) for edge in inventory}
    if stale:
        raise ValueError(f"unknown reviewed edges: {sorted(stale)}")
    for row in rows:
        if row[6] in {"group-only", "unlisted"}:
            if row[:3] not in reviews:
                raise ValueError(f"missing dispatcher review {row[:3]}")
            yield (*row[:6], *reviews[row[:3]])
        else:
            yield row


def write_dispatch(path, repo, edges):
    plans = {0x0369E590: mv_sites(repo), 0x03837D00: post_sites(repo)}
    reviews = reviewed_routes(repo / "docs/engine/boundary-coverage/live-anykyty/routes")
    rows = list(apply_reviews(classify(edges, plans), reviews, edges))
    with path.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow("caller call_site callee kind seq group disposition reason".split())
        writer.writerows(rows)
    return dict(Counter((row[0], row[6]) for row in rows))
