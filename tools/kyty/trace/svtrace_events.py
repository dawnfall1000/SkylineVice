"""Loader for svtrace captures (docs/howto/kyty-trace.md, 'Event schema').

A capture is a directory ``cap-<seq>-flip<n>/`` holding ``events.jsonl`` and
``meta.json``; ``probes.jsonl`` lives next to the captures in the trace root.
Both the Kyty core and the SkylineVice arena emitter write the same envelope:
``seq``, ``t``, ``tid``, ``k`` plus kind-specific fields. Unknown kinds and
fields are kept verbatim (``Event.raw``) so the Kyty-side layers can add data
without breaking the tools.

Guest code addresses appear as ``{"m": <module>, "va": "<hex ELF VA>"}``;
unresolved host addresses as ``{"host": "<hex>"}``; data addresses as hex
strings. ``guest()`` accepts all of those plus ints.
"""

from __future__ import annotations

import json
import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Iterable, Iterator

DRAW_KINDS = ("gpu.draw", "gpu.dispatch")
NATIVE_WORK_KINDS = ("native.draw", "native.clear", "native.dispatch", "native.present")
AGC_WORK_RE = re.compile(r"(Draw|Dispatch|SetFlip|SubmitFlip|SubmitDcb|SubmitAcb)", re.I)


@dataclass(frozen=True)
class GuestAddr:
    """A code address. ``valid`` means ``va`` is an offset in module ``module``."""

    module: int
    va: int
    valid: bool = True

    def __str__(self) -> str:
        if not self.valid:
            return f"host:{self.va:x}"
        return f"{self.va:08X}" if self.module == 0 else f"m{self.module}:{self.va:08X}"


def parse_int(value: Any) -> int | None:
    """Hex string (with or without 0x), decimal int, or None."""
    if value is None or isinstance(value, bool):
        return None
    if isinstance(value, int):
        return value
    if isinstance(value, float):
        return int(value)
    if isinstance(value, str):
        text = value.strip()
        if not text:
            return None
        try:
            return int(text, 16)
        except ValueError:
            return None
    return None


def guest(value: Any) -> GuestAddr | None:
    """Parse any guest-address spelling used in the schema."""
    if value is None:
        return None
    if isinstance(value, GuestAddr):
        return value
    if isinstance(value, dict):
        if "va" in value:
            va = parse_int(value["va"])
            return None if va is None else GuestAddr(int(value.get("m", 0) or 0), va, True)
        if "host" in value:
            host = parse_int(value["host"])
            return None if host is None else GuestAddr(0, host, False)
        return None
    va = parse_int(value)
    return None if va is None else GuestAddr(0, va, True)


def fmt_va(va: int | None) -> str:
    return "-" if va is None else f"{va:08X}"


class Event:
    """One JSONL record; typed accessors over the raw dict."""

    __slots__ = ("raw",)

    def __init__(self, raw: dict):
        self.raw = raw

    # Envelope
    @property
    def seq(self) -> int:
        return int(self.raw.get("seq", 0) or 0)

    @property
    def t(self) -> int | None:
        return self.raw.get("t")

    @property
    def tid(self) -> int | None:
        return self.raw.get("tid")

    @property
    def kind(self) -> str:
        return str(self.raw.get("k", ""))

    def get(self, key: str, default: Any = None) -> Any:
        return self.raw.get(key, default)

    def __getitem__(self, key: str) -> Any:
        return self.raw[key]

    def __contains__(self, key: str) -> bool:
        return key in self.raw

    def __repr__(self) -> str:
        return f"Event({self.raw!r})"

    # Typed helpers
    def num(self, key: str, default: int | None = None) -> int | None:
        value = parse_int(self.raw.get(key))
        return default if value is None else value

    def addr(self, key: str) -> GuestAddr | None:
        return guest(self.raw.get(key))

    @property
    def chain(self) -> list[GuestAddr]:
        out = []
        for item in self.raw.get("chain") or ():
            parsed = guest(item)
            if parsed is not None:
                out.append(parsed)
        return out

    @property
    def scanned(self) -> bool:
        return bool(self.raw.get("scan"))

    @property
    def ret(self) -> GuestAddr | None:
        return guest(self.raw.get("ret"))

    @property
    def site(self) -> GuestAddr | None:
        """Engine site of a native.* event (ELF VA of the hooked instruction)."""
        return guest(self.raw.get("site"))

    @property
    def fn(self) -> str:
        return str(self.raw.get("fn", ""))

    @property
    def is_native(self) -> bool:
        return self.kind.startswith("native.")


@dataclass
class Capture:
    path: Path
    events: list[Event]
    meta: dict = field(default_factory=dict)
    probes: list[Event] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)

    def by_seq(self) -> dict[int, Event]:
        return {e.seq: e for e in self.events}

    def of(self, *kinds: str) -> Iterator[Event]:
        for e in self.events:
            if e.kind in kinds:
                yield e

    def kinds(self) -> dict[str, int]:
        counts: dict[str, int] = {}
        for e in self.events:
            counts[e.kind] = counts.get(e.kind, 0) + 1
        return counts

    def module_name(self, index: int) -> str:
        for m in self.meta.get("modules") or ():
            if int(m.get("index", -1)) == index:
                return str(m.get("name", index))
        return str(index)


def read_jsonl(path: Path, warnings: list[str] | None = None) -> list[Event]:
    events = []
    with open(path, encoding="utf-8", errors="replace") as f:
        for n, line in enumerate(f, 1):
            line = line.strip()
            if not line:
                continue
            try:
                raw = json.loads(line)
            except json.JSONDecodeError as exc:
                # A capture cut by a crash may end with a partial line.
                if warnings is not None:
                    warnings.append(f"{path.name}:{n}: {exc.msg}")
                continue
            if isinstance(raw, dict):
                events.append(Event(raw))
    return events


def resolve_capture_dir(path: str | Path) -> Path:
    """Accept a capture dir, an events.jsonl file, or a trace root (newest capture)."""
    p = Path(path)
    if p.is_file():
        return p.parent
    if (p / "events.jsonl").is_file():
        return p
    caps = find_captures(p)
    if caps:
        return caps[-1]
    raise FileNotFoundError(f"no svtrace capture at {p}")


def find_captures(root: str | Path) -> list[Path]:
    root = Path(root)
    caps = [d for d in root.glob("cap-*") if (d / "events.jsonl").is_file()]

    def key(d: Path):
        m = re.match(r"cap-(\d+)", d.name)
        return (int(m.group(1)) if m else 0, d.name)

    return sorted(caps, key=key)


def load_capture(path: str | Path, probes: str | Path | None = None) -> Capture:
    directory = resolve_capture_dir(path)
    warnings: list[str] = []
    events = read_jsonl(directory / "events.jsonl", warnings)
    events.sort(key=lambda e: e.seq)
    meta: dict = {}
    meta_path = directory / "meta.json"
    if meta_path.is_file():
        try:
            meta = json.loads(meta_path.read_text(encoding="utf-8", errors="replace"))
        except json.JSONDecodeError as exc:
            warnings.append(f"meta.json: {exc.msg}")
    probe_path = Path(probes) if probes else None
    if probe_path is None:
        for candidate in (directory / "probes.jsonl", directory.parent / "probes.jsonl"):
            if candidate.is_file():
                probe_path = candidate
                break
    probe_events = read_jsonl(probe_path, warnings) if probe_path and probe_path.is_file() else []
    # Probes with when=capture land in events.jsonl.
    probe_events += [e for e in events if e.kind == "probe"]
    return Capture(directory, events, meta, probe_events, warnings)


def split_frames(events: Iterable[Event]) -> list[tuple[str, list[Event]]]:
    """Segment by ``frame`` markers. Each marker opens a new segment named
    after its flip index; events before the first marker form ``pre``."""
    frames: list[tuple[str, list[Event]]] = []
    label = "pre"
    current: list[Event] = []
    for e in events:
        if e.kind == "frame":
            if current or label != "pre":
                frames.append((label, current))
            label = f"flip{e.get('flip')}"
            current = []
            continue
        current.append(e)
    if current:
        frames.append((label, current))
    return [(name, evs) for name, evs in frames if evs]


def is_agc_work(e: Event) -> bool:
    return e.kind == "agc.call" and bool(AGC_WORK_RE.search(e.fn))
