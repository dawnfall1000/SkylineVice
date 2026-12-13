"""Verify every FXDB selection independently of route success and runtime visibility."""
import csv
from collections import Counter


def contracts(member, passes, stages, records, output):
    """Stream ordered Rust rows against the independently reconciled raw selectors."""
    rows = iter(records)
    counts = Counter()
    for p in passes.values():
        effect, ordinal = p["effect_id"], p["pass"]
        refs = [] if p["stages"] == "-" else p["stages"].split(",")
        stats = Counter()
        for stage in refs:
            key = member, effect, ordinal, stage
            def take():
                row = next(rows, None)
                if not row or (row["effect_id"], row["pass"], row["stage"]) != key[1:]:
                    raise ValueError(f"{key}: missing or misordered reflection")
                return row
            r = take()
            status = r["status"]
            stats[status] += 1
            if status in ("empty", "refused"):
                if (any(r[k] != "-" for k in "index kind writable origin dynamic first_pc".split())
                        or not r["detail"].strip() or (r["detail"] == "-") != (status == "empty")):
                    raise ValueError(f"{key}: malformed {status} reflection")
                continue
            if status != "binding" or not r["detail"].isdecimal() or int(r["detail"]) < 1:
                raise ValueError(f"{key}: invalid binding count or status")
            total = int(r["detail"])
            for index in range(total):
                if index:
                    r = take()
                if (r["status"] != "binding" or r["index"] != str(index)
                        or r["detail"] != str(total)
                        or any(r[k] in ("", "-") for k in ("kind", "origin"))
                        or any(r[k] not in ("true", "false") for k in ("writable", "dynamic"))
                        or not r["first_pc"].isdecimal()
                        or int(r["first_pc"]) >= int(stages[stage]["code_len"])):
                    raise ValueError(f"{key}: invalid descriptor {index}")
                stats["descriptors"] += 1
                stats["writable"] += int(r["writable"] == "true")
                stats["dynamic"] += int(r["dynamic"] == "true")
        stats["passes"] = 1
        stats["references"] = len(refs)
        stats["incomplete_passes"] = int(not refs or bool(stats["refused"]))
        counts.update(stats)
        output.writerow([member, effect, p["effect"], ordinal, p["technique_id"], p["variation"],
                         p["stages"], stats["binding"], stats["empty"], stats["refused"],
                         stats["descriptors"], stats["writable"], stats["dynamic"],
                         "incomplete" if stats["incomplete_passes"] else "reflected",
                         "unknown" if stats["descriptors"] or stats["incomplete_passes"] else "no_descriptors"])
    if next(rows, None) is not None:
        raise ValueError(f"{member}: extra reflection rows")
    return counts


def audit_bindings(root, catalogs, rows):
    with (root / "binding_coverage.tsv").open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow("member effect_id effect pass technique_id variation stages bound_refs empty_refs refused_refs descriptors writable dynamic reflection native_ownership".split())
        return {member: contracts(member, passes, stages, rows(root / member / "bindings.tsv"), writer)
                for member, (stages, passes) in catalogs.items()}
