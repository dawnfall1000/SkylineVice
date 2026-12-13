"""Rank exact reflection refusals across mounted FXDB members, independent of boot order."""
import csv
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path

if __package__:
    from .binding_coverage import contracts
else:
    from binding_coverage import contracts


@dataclass
class Impact:
    references: int = 0
    passes: set = field(default_factory=set)
    stages: set = field(default_factory=set)
    techniques: set = field(default_factory=set)
    sample: tuple = ()

    def add(self, member, p, stage):
        self.references += 1
        self.passes.add((member, p["effect_id"], p["pass"]))
        self.stages.add((member, stage))
        self.techniques.add((member, p["effect_id"], p["technique_id"]))
        selection = (member, p["effect_id"], p["effect"], p["pass"], p["technique_id"],
                     p["technique"], p["variation"], stage)
        if not self.sample or selection < self.sample:
            self.sample = selection

    def counts(self):
        return len(self.passes), len(self.stages), len(self.techniques), self.references


class Refusals:
    """Consume each pass only when contracts has verified all of its ordered stage rows."""

    def __init__(self, passes, groups, total):
        self.passes = passes
        self.groups = groups
        self.total = total
        self.pending = []

    def records(self, stream):
        reader = csv.DictReader(stream, delimiter="\t", quoting=csv.QUOTE_NONE)
        fields = "effect_id pass stage status index kind writable origin dynamic first_pc detail".split()
        if reader.fieldnames != fields:
            raise ValueError(f"{stream.name}: invalid bindings header")
        for row in reader:
            if None in row or None in row.values():
                raise ValueError(f"{stream.name}:{reader.line_num}: malformed binding row")
            if row["status"] == "refused":
                self.pending.append((row["stage"], row["detail"]))
            yield row

    def writerow(self, summary):
        member, effect_id, effect, ordinal = summary[:4]
        p = self.passes.get((effect, int(ordinal)))
        if not p or p["effect_id"] != effect_id or p["pass"] != ordinal:
            raise ValueError(f"{member}: inconsistent catalog selection {effect_id}/{ordinal}")
        for stage, detail in self.pending:
            self.groups[detail].add(member, p, stage)
            self.total.add(member, p, stage)
        self.pending.clear()


def write_refusals(root: Path, catalogs):
    path = root / "refusal_impact.tsv"
    path.unlink(missing_ok=True)
    groups = defaultdict(Impact)
    total = Impact()
    for member, (stages, passes) in catalogs.items():
        seen = set()
        for p in passes.values():
            identity = p["effect_id"], p["pass"]
            if identity in seen or (p["stages"] != "-" and
                                    any(s not in stages for s in p["stages"].split(","))):
                raise ValueError(f"{member}: duplicate selection or unknown stage at {identity}")
            seen.add(identity)
        sink = Refusals(passes, groups, total)
        with (root / member / "bindings.tsv").open(encoding="utf-8", newline="") as src:
            contracts(member, passes, stages, sink.records(src), sink)

    with path.open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE,
                            quotechar=None)
        writer.writerow("passes stages techniques references member effect_id effect pass technique_id technique variation stage detail".split())
        for detail, impact in sorted(groups.items(), key=lambda item: (-len(item[1].passes), item[0])):
            writer.writerow([*impact.counts(), *impact.sample, detail])
    return dict(diagnostics=len(groups), references=total.references, passes=len(total.passes),
                stages=len(total.stages), techniques=len(total.techniques))
