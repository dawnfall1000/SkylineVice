"""Exhaustive per-selector obligations and conservative compute diagnostic joins."""
import csv
import json
import re
from collections import Counter, defaultdict


# Preserve every CS token, including diagnostics we cannot decode. Stage number
# alone does not establish a member, effect, pass or resource identity.
_CS = re.compile(r"\bCS([0-9]+)\b")
_DECODER = json.JSONDecoder()


def details(body):
    """Decode only a complete pair. Never promote a partial list to success."""
    if "errors=" not in body or "resolved=" not in body:
        return "unparsed", []
    try:
        errors, end = _DECODER.raw_decode(body.split("errors=", 1)[1])
        tail = body.split("errors=", 1)[1][end:].lstrip()
        if not tail.startswith("resolved="):
            raise ValueError
        resolved, _ = _DECODER.raw_decode(tail[len("resolved="):])
        if not all(isinstance(v, list) and all(isinstance(x, str) and x for x in v)
                   for v in (errors, resolved)):
            raise ValueError
    except ValueError:
        return "malformed", []
    return "parsed", [("error", x) for x in errors] + [("resolved", x) for x in resolved]


def mentions(logs):
    for log in logs:
        with log.open(encoding="utf-8", errors="replace") as stream:
            for n, line in enumerate(stream, 1):
                matches = list(_CS.finditer(line))
                for i, m in enumerate(matches):
                    end = matches[i+1].start() if i+1 < len(matches) else len(line)
                    body = line[m.end():end].split("SkylineVice ", 1)[0]
                    state, entries = details(body)
                    yield (log.name, n, m.start()), "5-" + m[1], state, entries, body.strip()[:240]


def bind(records, entries):
    by_origin = defaultdict(list)
    for r in records:
        if r["status"] == "binding":
            by_origin[r["origin"]].append(r["index"])
    slots = defaultdict(list)
    for status, text in entries:
        origin = text.split(maxsplit=1)[0] if text.strip() else ""
        indices = by_origin.get(origin, [])
        if len(indices) == 1:
            slots[indices[0]].append((status, text))
    return slots


def audit(root, catalogs, rows, logs):
    counts = Counter()
    candidates = defaultdict(list)
    expected = {}
    for member, (_, passes) in catalogs.items():
        for p in passes.values():
            key = member, p["effect"], p["pass"]
            expected[key] = p
            for stage in p["stages"].split(","):
                if stage.startswith("5-"):
                    candidates[stage].append((member, p["effect_id"], p["pass"]))
    # Retain evidence even when a stage is absent or used in several selectors.
    observed = defaultdict(list)
    with (root / "compute_mentions.tsv").open("w", encoding="utf-8", newline="") as stream:
        out = csv.writer(stream, delimiter="\t", lineterminator="\n")
        out.writerow("log line offset stage candidates state outcome detail".split())
        for loc, stage, state, entries, excerpt in mentions(logs):
            counts["mentions"] += 1
            counts[state] += 1
            ids = candidates[stage]
            if len(ids) != 1:
                counts["ambiguous" if ids else "absent"] += 1
            elif state == "parsed":
                observed[(*ids[0], stage)].append((loc, entries))
            for status, text in entries or [("-", excerpt)]:
                out.writerow([*loc, stage, len(ids), state, status, text])

    with (root / "descriptor_obligations.tsv").open("w", encoding="utf-8", newline="") as stream:
        out = csv.writer(stream, delimiter="\t", lineterminator="\n")
        out.writerow("member effect_id pass stage index kind origin writable dynamic first_pc obligation log line offset outcome detail".split())
        for member in catalogs:
            from itertools import groupby
            def key(r):
                return member, r["effect_id"], r["pass"], r["stage"]
            for selector, group in groupby(rows(root / member / "bindings.tsv"), key):
                records = list(group)
                hits = [(loc, bind(records, entries)) for loc, entries in observed.get(selector, [])]
                for r in records:
                    obligation = r["status"]
                    if obligation == "binding":
                        counts["descriptors"] += 1
                        obligation = ("static_sampler" if r["kind"].startswith("Sampler { static_words: Some(")
                                      else "write" if r["writable"] == "true" else "read")
                    counts[obligation] += 1
                    prefix = [*selector, *(r[k] for k in ("index", "kind", "origin", "writable", "dynamic", "first_pc")), obligation]
                    if not hits:
                        out.writerow([*prefix, "-", "-", "-", "unknown", "-"])
                    for loc, slots in hits:
                        matches = slots.get(r["index"], [])
                        outcome, detail = (matches[0] if len(matches) == 1 else
                                           ("ambiguous" if matches else "unknown", "-"))
                        counts["candidate_" + outcome] += 1
                        out.writerow([*prefix, *loc, outcome, detail])
    # Require exact identity, including stage order. Equal row counts alone can
    # hide duplicated selectors and lost variants. Keep all routes independent.
    for name in ("coverage", "pass_evidence", "binding_coverage"):
        pending = expected.copy()
        for row in rows(root / (name + ".tsv")):
            key = row["member"], row["effect"], row["pass"]
            p = pending.pop(key, None)
            if p is None or any(row[k] != p[k] for k in
                                ("variation", "stages", "technique" if name == "coverage" else "technique_id")):
                raise ValueError(f"{name}: unexpected, duplicate or changed selector {key}")
            if name == "pass_evidence":
                for field in ("current_prewarm", "current_draw", "submit", "completion", "consumer", "retirement"):
                    if not row[field]:
                        raise ValueError(f"empty {field} for {key}")
                    counts[field + "_unknown"] += int(row[field] == "unknown")
        if pending:
            raise ValueError(f"{name}: missing selector {next(iter(pending))}")
    counts["passes"] = len(expected)
    return dict(counts)
