"""Symbolize PS5 retail ELF VAs for svtrace captures.

Names come from ``IDA-Names-PS5-Retail.md`` (lines ``0x<VA>  <name>``) and
``tools/title-startup/installers/retail-1.0-symbols.tsv`` (columns ``name``,
``kind``, ``va``/``address``, ...). Many names are call-site labels rather
than function entries, so a return address is looked up at ``ret - 1``: the
nearest label then names the call instruction and the result reads
``label+0x5``. ``site`` is set when a label sits exactly on the call
instruction (2..7 bytes before the return address).

Installer marks come from a stage table ``target/stage/cycles/<label>/
*-app-windows.tsv`` (``pe_rva``, ``bytes``, ``stock``, ``target``, ``opcode``,
``caller``; ELF VA = pe_rva - 0x10000): an address is marked with every
installer whose patch window covers it (for a return address: the call
instruction before it).

CLI:
  py -3.12 svtrace_symbolize.py 01A2127B 0x022EE382 ...      (return addresses)
  py -3.12 svtrace_symbolize.py --exact 022EE37D             (instruction VAs)
  py -3.12 svtrace_symbolize.py --stage r78g --json < vas.txt
"""

from __future__ import annotations

import argparse
import bisect
import csv
import json
import os
import re
import sys
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Iterable, Sequence

PE_BIAS = 0x10000
FAR_OFFSET = 0x4000  # beyond this the nearest name is probably not the function

# Frames that sit between the AGC import wrapper and the engine producer and
# carry no engine meaning of their own (generic renderer layers, stack-scan
# noise). Matched against the symbolized name.
WRAPPER_RE = re.compile(r"^(call_sce|Renderer(Draw|Dispatch))")
PASS_THROUGH_RE = re.compile(
    r"^(call_sce|call_memcpy|call_memset|Renderer(Draw|Dispatch)|BindImTechniqueVariation$"
    r"|resolve_pointers_for_alternate_context_bindings$|f_table_slot_descriptor_read)"
)
GENERIC_LABEL_RE = re.compile(r"^(call_|sub_|loc_|j_|nullsub)|(Anchor|Site)\d+$")


def repo_roots() -> list[Path]:
    """This checkout, plus the main checkout when running from a git worktree
    (``target/`` is untracked and usually only exists there)."""
    roots = []
    env = os.environ.get("SKYLINEVICE_ROOT")
    if env:
        roots.append(Path(env))
    here = Path(__file__).resolve().parents[3]
    roots.append(here)
    dotgit = here / ".git"
    if dotgit.is_file():
        text = dotgit.read_text(encoding="utf-8", errors="replace").strip()
        if text.startswith("gitdir:"):
            gitdir = Path(text[7:].strip())
            # <main>/.git/worktrees/<name>
            if gitdir.parent.name == "worktrees":
                roots.append(gitdir.parent.parent.parent)
    out = []
    for r in roots:
        if r not in out:
            out.append(r)
    return out


def find_file(relative: str) -> Path | None:
    for root in repo_roots():
        p = root / relative
        if p.exists():
            return p
    return None


def latest_stage_table(label: str | None = None) -> Path | None:
    if label:
        p = Path(label)
        if p.is_file():
            return p
        for root in repo_roots():
            hits = sorted((root / "target/stage/cycles" / label).glob("*-app-windows.tsv"))
            if hits:
                return hits[0]
        return None
    best: Path | None = None
    for root in repo_roots():
        for p in (root / "target/stage/cycles").glob("*/*-app-windows.tsv"):
            if best is None or p.stat().st_mtime > best.stat().st_mtime:
                best = p
    return best


@dataclass(frozen=True)
class Patch:
    va: int
    size: int
    caller: str
    opcode: str = ""
    target: str = ""


@dataclass
class Sym:
    va: int
    name: str | None = None
    offset: int = 0
    site: str | None = None  # label exactly on the instruction (or call before a return)
    installers: list[str] = field(default_factory=list)
    far: bool = False

    def text(self) -> str:
        if self.name is None:
            base = f"{self.va:08X}"
        else:
            base = f"{self.name}+0x{self.offset:X}" if self.offset else self.name
            if self.far:
                base += "?"
        if self.installers:
            base += " [" + ",".join(self.installers) + "]"
        return base

    def short(self) -> str:
        return f"{self.va:08X} {self.text()}"

    def as_dict(self) -> dict:
        d = asdict(self)
        d["va"] = f"{self.va:08X}"
        d["text"] = self.text()
        return d


class Symbolizer:
    def __init__(
        self,
        names_md: str | Path | None = "auto",
        symbols_tsv: str | Path | None = "auto",
        stage_tsv: str | Path | None = "auto",
        pass_through: re.Pattern | None = None,
    ):
        self.names: dict[int, list[str]] = {}  # IDA canonical names (primary)
        self.labels: dict[int, list[str]] = {}  # installer symbol TSV code names (secondary)
        self.data_names: dict[int, list[str]] = {}
        self.patches: list[Patch] = []
        self.sources: list[str] = []
        self.pass_through = pass_through or PASS_THROUGH_RE
        if names_md == "auto":
            names_md = find_file("IDA-Names-PS5-Retail.md")
        if symbols_tsv == "auto":
            symbols_tsv = find_file("tools/title-startup/installers/retail-1.0-symbols.tsv")
        if stage_tsv == "auto":
            stage_tsv = latest_stage_table()
        if names_md:
            self.load_names_md(names_md)
        if symbols_tsv:
            self.load_symbols_tsv(symbols_tsv)
        if stage_tsv:
            self.load_stage(stage_tsv)
        self._keys = sorted(self.names)
        self._label_keys = sorted(self.labels)

    @property
    def loaded(self) -> bool:
        return bool(self.names or self.labels)

    # ---- loading -----------------------------------------------------------------
    def _add(self, table: dict[int, list[str]], va: int, name: str) -> None:
        names = table.setdefault(va, [])
        if name not in names:
            names.append(name)

    def load_names_md(self, path: str | Path) -> None:
        line_re = re.compile(r"^\s*0x([0-9A-Fa-f]+)\s+(\S+)")
        with open(path, encoding="utf-8", errors="replace") as f:
            for line in f:
                m = line_re.match(line)
                if m:
                    self._add(self.names, int(m.group(1), 16), m.group(2))
        self.sources.append(str(path))
        self._keys = sorted(self.names)

    def load_symbols_tsv(self, path: str | Path) -> None:
        with open(path, encoding="utf-8", errors="replace", newline="") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                name = (row.get("name") or "").strip()
                raw = (row.get("va") or row.get("address") or "").strip()
                if not name or not raw:
                    continue
                try:
                    va = int(raw, 16)
                except ValueError:
                    continue
                kind = (row.get("kind") or "site").strip()
                self._add(self.data_names if kind in ("global", "table") else self.labels, va, name)
        self.sources.append(str(path))
        self._label_keys = sorted(self.labels)

    def load_stage(self, path: str | Path) -> None:
        with open(path, encoding="utf-8", errors="replace", newline="") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                try:
                    va = int(row["pe_rva"], 16) - PE_BIAS
                    size = int(row.get("bytes") or "1")
                except (KeyError, ValueError):
                    continue
                self.patches.append(
                    Patch(va, max(size, 1), (row.get("caller") or "?").strip(),
                          (row.get("opcode") or "").strip(), (row.get("target") or "").strip())
                )
        self.patches.sort(key=lambda p: p.va)
        self._patch_keys = [p.va for p in self.patches]
        self.sources.append(str(path))

    # ---- queries -----------------------------------------------------------------
    def nearest(self, va: int) -> tuple[int, str] | None:
        """Nearest IDA name at or below ``va``; the installer TSV is used only
        when it is closer and its name is not a generated anchor label."""
        best = None
        i = bisect.bisect_right(self._keys, va) - 1
        if i >= 0:
            at = self._keys[i]
            best = (at, self.names[at][0])
        j = bisect.bisect_right(self._label_keys, va) - 1
        if j >= 0:
            at = self._label_keys[j]
            name = self.labels[at][0]
            if best is None or (at > best[0] and not GENERIC_LABEL_RE.search(name)):
                best = (at, name)
        return best

    def labels_at(self, start: int, end: int) -> list[str]:
        """All names (both sources) on addresses in [start, end)."""
        out = []
        for keys, table in ((self._keys, self.names), (self._label_keys, self.labels)):
            i = bisect.bisect_left(keys, start)
            while i < len(keys) and keys[i] < end:
                out += [n for n in table[keys[i]] if n not in out]
                i += 1
        return out

    def patches_over(self, start: int, end: int) -> list[Patch]:
        """Patch windows intersecting [start, end)."""
        if not self.patches:
            return []
        out = []
        i = bisect.bisect_right(self._patch_keys, end - 1) - 1
        while i >= 0:
            p = self.patches[i]
            if p.va + p.size > start:
                out.append(p)
            elif p.va + 0x100 < start:  # windows are short
                break
            i -= 1
        return sorted(out, key=lambda p: p.va)

    def lookup(self, va: int, ret: bool = True) -> Sym:
        """``ret``: ``va`` is a return address (chain entry); else an instruction VA."""
        probe = va - 1 if ret else va
        sym = Sym(va)
        hit = self.nearest(probe)
        if hit is not None:
            at, name = hit
            sym.name, sym.offset = name, va - at
            sym.far = va - at > FAR_OFFSET
        here = self.labels_at(va - 7, va - 1) if ret else self.labels_at(va, va + 1)
        if here:
            # Prefer a descriptive label over a generated anchor.
            sym.site = next((n for n in here if not GENERIC_LABEL_RE.search(n)), here[0])
        window = (va - 5, va) if ret else (va, va + 1)
        sym.installers = sorted({p.caller for p in self.patches_over(*window)})
        return sym

    def data(self, va: int) -> str | None:
        names = self.data_names.get(va)
        return names[0] if names else None

    # ---- producer selection ------------------------------------------------------
    def is_pass_through(self, sym: Sym) -> bool:
        return sym.name is not None and bool(self.pass_through.search(sym.name))

    def is_wrapper(self, sym: Sym) -> bool:
        return sym.name is not None and bool(WRAPPER_RE.search(sym.name))

    def is_engine_site(self, sym: Sym) -> bool:
        if sym.installers:
            return True
        return sym.site is not None and not GENERIC_LABEL_RE.search(sym.site)

    def producer_index(self, chain: Sequence[int]) -> int | None:
        return producer_index(chain, self)


def producer_index(chain: Sequence[int], sym: Symbolizer | None = None) -> int | None:
    """Index in ``chain`` (return addresses, innermost first) of the engine
    producer: the first frame above the AGC import wrapper.

    chain[0] returns from the import call. When it lies in a recognised
    wrapper (``call_sce*`` label, ``Renderer*``), frames above it are walked,
    skipping the wrapper's own function, generic renderer layers and stack
    scan noise (``PASS_THROUGH_RE``); among the first three remaining frames a
    named engine call site (or an installer-patched one) wins, else the first
    remaining frame. Without names, chain[1] is used when present.
    """
    if not chain:
        return None
    if sym is None or not sym.loaded:
        return 1 if len(chain) > 1 else 0
    first = sym.lookup(chain[0])
    if not sym.is_wrapper(first):
        return 0
    candidates = []
    for i in range(1, len(chain)):
        s = sym.lookup(chain[i])
        if chain[i] == chain[0] or (s.name is not None and s.name == first.name and not s.far):
            continue
        if sym.is_pass_through(s):
            continue
        candidates.append((i, s))
    if not candidates:
        return 0
    for i, s in candidates[:3]:
        if sym.is_engine_site(s):
            return i
    return candidates[0][0]


def _src(value):
    """CLI source: unset -> auto-discover, 'none' -> disabled, else a path."""
    if not value:
        return "auto"
    return None if value.lower() in ("none", "-") else value


def parse_vas(tokens: Iterable[str]) -> list[int]:
    out = []
    for tok in tokens:
        for part in re.split(r"[\s,<\-]+", tok.strip()):
            if not part:
                continue
            try:
                out.append(int(part, 16))
            except ValueError:
                pass
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("va", nargs="*", help="hex ELF VAs (stdin when omitted)")
    ap.add_argument("--exact", action="store_true", help="VAs are instruction addresses, not return addresses")
    ap.add_argument("--names", help="IDA names markdown (default: repo IDA-Names-PS5-Retail.md)")
    ap.add_argument("--symbols", help="symbols TSV (default: retail-1.0-symbols.tsv)")
    ap.add_argument("--stage", help="stage label (target/stage/cycles/<label>) or *-app-windows.tsv; default newest")
    ap.add_argument("--no-stage", action="store_true")
    ap.add_argument("--chain", action="store_true", help="treat the VAs as one chain and mark the producer")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args(argv)
    stage = None if args.no_stage else latest_stage_table(args.stage)
    if args.stage and stage is None and not args.no_stage:
        print(f"stage table not found: {args.stage}", file=sys.stderr)
        return 2
    sym = Symbolizer(_src(args.names), _src(args.symbols), stage)
    vas = parse_vas(args.va if args.va else sys.stdin.read().split())
    syms = [sym.lookup(v, ret=not args.exact) for v in vas]
    producer = producer_index(vas, sym) if args.chain else None
    if args.json:
        out = [dict(s.as_dict(), producer=(i == producer)) for i, s in enumerate(syms)]
        print(json.dumps({"sources": sym.sources, "symbols": out}, indent=1))
    else:
        for i, s in enumerate(syms):
            mark = "  <== producer" if i == producer else ""
            print(f"{s.short()}{mark}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
