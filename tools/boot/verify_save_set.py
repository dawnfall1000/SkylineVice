"""Check an installed Kyty save set against what the retail title and Kyty will accept.

The title's own code loads the save; nothing here feeds the game. This tool answers, without a
boot, the questions a boot can only answer by failing:

1. Does every container pass the title's header reader (ELF 084047F0: magic, kind, per-kind
   revision table 09E60828, zero bytes, header hash)?
2. Does every directory satisfy Kyty's libSaveData (param.bin 1328 bytes, blocks.bin, memory.dat)?
3. What list will the title's boot enumeration (ELF 084057E0) build, and in which order?

The save files are untrusted input: every read is bounded, nothing from them is executed or used
as a path, and a malformed file produces a named error instead of an exception.

usage: verify_save_set.py [save root] [--user 1000] [--fix-mtimes] [--json]
       save root = <kyty run>/_SaveData/<TITLE_ID>; default from SKYLINEVICE_SAVE_ROOT or the
       nearest target/kyty-run/_SaveData/PPSA38500 above this file.
exit:  0 = no errors, 1 = errors found, 2 = save root missing.
"""
from __future__ import annotations

import argparse
import datetime
import json
import os
import struct
import sys
from dataclasses import asdict, dataclass, field
from pathlib import Path

HEADER_SIZE = 0x170                       # 368: the title reads exactly this much (084057E0)
MAGIC = b"ASAV"
# ELF 09E60828: required header revision (+0x0C) for kind 1..10 (+0x08).
KIND_REVISION = (3, 1, 1, 1, 1, 1, 1, 1, 2, 1)
KIND_NAME = {1: "story save", 2: "profile settings", 3: "player profile"}
HASH_SEED = 0x4BF672ED                    # mov edx, 4BF672EDh at 08404C28
MAX_CONTAINER = 64 * 1024 * 1024          # refuse to read more than this from one file
PARAM_SIZE = 1328                         # Kyty SaveDataParam
BLOCKS_MIN, BLOCKS_MAX = 48, 16384        # Kyty SAVE_DATA_BLOCKS_MIN/MAX
MEMORY_MAX = 32 * 1024 * 1024             # Kyty SAVE_DATA_MEMORY_MAX_SIZE
TITLE_MEMORY_SIZE = 0x200000              # size the title passes to SetupSaveDataMemory2
AUTOSAVE_SLOT = "SARC0015"                # name the title gives the memory save (084057E0)
DIR_PREFIX = "SAVEDATA"
DIR_CHARS = set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-.@")
# Fields the title's header reader copies but whose meaning is not established.
UNINTERPRETED = ("+0x10 (0x180 in story saves)", "+0x18 (near the stored size)",
                 "+0x1c (equals the file size in kinds 2 and 3)", "+0x154 (also SaveDataParam.user_param)",
                 "+0x158 float (20.79 / 75.24 in the user's saves)", "+0x164 float")
# Inferred from the user's five files, not from title code: +0x15c is the slot number
# (0, 1, 15 for SARC0000, SARC0001, SARC0015) and +0x168 is the stored length of the container.


class SaveFormatError(Exception):
    """A container or metadata file the title or Kyty would reject."""


@dataclass
class AsavHeader:
    version: int
    kind: int
    revision: int
    field_10: int
    field_14: int
    field_18: int
    field_1c: int
    timestamp: int
    display_name: str
    slot_name: str
    user_param: int
    float_158: float
    slot_index: int
    stored_hash: int
    float_164: float
    stored_size: int
    file_size: int

    @property
    def kind_name(self) -> str:
        return KIND_NAME.get(self.kind, f"kind {self.kind} (not seen before)")

    @property
    def time_utc(self) -> str:
        return utc(self.timestamp)


def utc(seconds: int) -> str:
    try:
        return datetime.datetime.fromtimestamp(seconds, datetime.timezone.utc).strftime("%Y-%m-%d %H:%M:%S")
    except (OverflowError, OSError, ValueError):
        return f"invalid({seconds})"


def header_hash(header: bytes) -> int:
    """Jenkins one-at-a-time over the 368 header bytes (as signed chars) with +0x160 zeroed."""
    data = header[:0x160] + b"\0\0\0\0" + header[0x164:HEADER_SIZE]
    h = HASH_SEED
    for byte in data:
        h = (h + (byte - 256 if byte >= 128 else byte)) & 0xFFFFFFFF
        h = (h * 1025) & 0xFFFFFFFF
        h ^= h >> 6
    h = (h * 9) & 0xFFFFFFFF
    h ^= h >> 11
    return (h * 32769) & 0xFFFFFFFF


def parse_header(data: bytes, file_size: int | None = None) -> AsavHeader:
    """Apply the checks of the title's reader 084047F0, in its order."""
    if len(data) < HEADER_SIZE:
        raise SaveFormatError(f"truncated: {len(data)} bytes, header needs {HEADER_SIZE}")
    head = data[:HEADER_SIZE]
    if head[:4] != MAGIC:
        raise SaveFormatError(f"bad magic {head[:4]!r}, expected {MAGIC!r}")
    version, kind, revision, f10, f14, f18, f1c = struct.unpack_from("<7I", head, 4)
    if not 1 <= kind <= len(KIND_REVISION):
        raise SaveFormatError(f"kind {kind} outside 1..{len(KIND_REVISION)}")
    if revision != KIND_REVISION[kind - 1]:
        raise SaveFormatError(f"kind {kind} needs revision {KIND_REVISION[kind - 1]}, file has {revision}")
    (timestamp,) = struct.unpack_from("<Q", head, 0x20)
    name_raw = head[0x28:0x128]
    try:
        display_name = name_raw.decode("utf-16-le").split("\0")[0]
    except UnicodeDecodeError as error:
        raise SaveFormatError(f"display name is not UTF-16: {error}") from None
    slot_raw = head[0x128:0x153].split(b"\0")[0]
    if not all(0x20 <= c < 0x7F for c in slot_raw):
        raise SaveFormatError("slot name holds non-printable bytes")
    if head[0x153] != 0:
        raise SaveFormatError("byte +0x153 is not zero")
    user_param, float_158, slot_index, stored_hash, float_164, stored_size = struct.unpack_from("<IfIIfI", head, 0x154)
    if head[0x16C:0x170] != b"\0\0\0\0":
        raise SaveFormatError("bytes +0x16C..+0x16F are not zero")
    computed = header_hash(head)
    if computed != stored_hash:
        raise SaveFormatError(f"header hash mismatch: stored {stored_hash:08x}, computed {computed:08x}")
    size = len(data) if file_size is None else file_size
    if f14 != HEADER_SIZE:
        raise SaveFormatError(f"header size field is {f14:#x}, expected {HEADER_SIZE:#x}")
    if stored_size < HEADER_SIZE or stored_size > size:
        raise SaveFormatError(f"truncated: header records {stored_size} stored bytes, file has {size}")
    return AsavHeader(version, kind, revision, f10, f14, f18, f1c, timestamp, display_name,
                      slot_raw.decode("ascii"), user_param, float_158, slot_index, stored_hash,
                      float_164, stored_size, size)


def read_bounded(path: Path, limit: int) -> bytes:
    try:
        size = path.stat().st_size
    except OSError as error:
        raise SaveFormatError(f"{path.name}: {error.strerror or error}") from None
    if size > limit:
        raise SaveFormatError(f"{path.name}: {size} bytes exceeds the {limit} byte limit")
    try:
        with path.open("rb") as handle:
            return handle.read(limit)
    except OSError as error:
        raise SaveFormatError(f"{path.name}: {error.strerror or error}") from None


def load_container(path: Path) -> AsavHeader:
    """Read one container file; only the header is interpreted, the body is never decoded."""
    path = Path(path)
    try:
        size = path.stat().st_size
    except OSError as error:
        raise SaveFormatError(f"{path.name}: {error.strerror or error}") from None
    try:
        with path.open("rb") as handle:
            head = handle.read(HEADER_SIZE)
    except OSError as error:
        raise SaveFormatError(f"{path.name}: {error.strerror or error}") from None
    try:
        return parse_header(head, size)
    except SaveFormatError as error:
        raise SaveFormatError(f"{path.name}: {error}") from None


@dataclass
class KytyParam:
    title: str
    sub_title: str
    detail: str
    user_param: int
    mtime: int


def load_param(path: Path) -> KytyParam:
    data = read_bounded(path, PARAM_SIZE + 1)
    if len(data) != PARAM_SIZE:
        raise SaveFormatError(f"{path.name}: {len(data)} bytes, Kyty requires exactly {PARAM_SIZE}")
    title, sub, detail, user_param, _pad, mtime, _res = struct.unpack("<128s128s1024sIiq32s", data)
    text = lambda raw: raw.split(b"\0")[0].decode("utf-8", "replace")
    return KytyParam(text(title), text(sub), text(detail), user_param, mtime)


def newest_host_mtime(directory: Path) -> int:
    """Kyty newest_save_time(): newest regular file below the directory, whole seconds."""
    newest = 0
    for base, _dirs, files in os.walk(directory):
        for name in files:
            try:
                newest = max(newest, int(os.stat(os.path.join(base, name)).st_mtime_ns // 1_000_000_000))
            except OSError:
                pass
    return newest


@dataclass
class Entry:
    """One 312-byte record of the title's save list (084057E0)."""
    slot: str
    name: str
    timestamp: int            # what the title sorts by
    real_timestamp: int       # the container's own timestamp
    user_param: int
    source: str


@dataclass
class Report:
    root: str
    user: int
    containers: dict = field(default_factory=dict)
    entries: list = field(default_factory=list)
    errors: list = field(default_factory=list)
    warnings: list = field(default_factory=list)
    notes: list = field(default_factory=list)
    unsupported: list = field(default_factory=list)

    @property
    def ok(self) -> bool:
        return not self.errors


def check_memory_save(root: Path, user: int, report: Report) -> None:
    directory = root / "sce_sdmemory" / str(user)
    data_path = directory / "memory.dat"
    if not data_path.is_file():
        report.warnings.append(f"no autosave: {data_path} is missing (the title then writes an empty one)")
        return
    size = data_path.stat().st_size
    if size == 0 or size > MEMORY_MAX:
        report.errors.append(f"memory.dat: size {size} is outside 1..{MEMORY_MAX}; Kyty returns BROKEN")
        return
    if size != TITLE_MEMORY_SIZE:
        report.warnings.append(f"memory.dat: {size} bytes, the title sets up {TITLE_MEMORY_SIZE}")
    try:
        load_param(directory / "param.bin")
    except SaveFormatError as error:
        report.errors.append(f"autosave: {error}; SetupSaveDataMemory2 fails and the title zeroes the autosave header")
        return
    try:
        header = load_container(data_path)
    except SaveFormatError as error:
        report.errors.append(f"autosave: {error}; the title treats the autosave as absent and overwrites its header")
        return
    report.containers["sce_sdmemory"] = header
    if header.revision != 3 or header.timestamp == 0:
        report.errors.append("autosave: header is valid but not a story save (revision 3, nonzero time)")
        return
    report.entries.append(Entry(AUTOSAVE_SLOT, header.display_name, header.timestamp, header.timestamp,
                                header.user_param, "sce_sdmemory header"))


def check_directory(directory: Path, report: Report) -> None:
    name = directory.name
    if not set(name) <= DIR_CHARS:
        report.errors.append(f"{name}: directory name has characters Kyty rejects")
        return
    if not (directory / "sce_sys" / "param.bin").is_file():
        report.warnings.append(f"{name}: no sce_sys/param.bin, Kyty's directory search skips it")
        return
    try:
        param = load_param(directory / "sce_sys" / "param.bin")
    except SaveFormatError as error:
        report.errors.append(f"{name}: {error}; the whole directory search returns BROKEN")
        return
    blocks = b""
    try:
        blocks = read_bounded(directory / "sce_sys" / "blocks.bin", 9)
    except SaveFormatError as error:
        report.errors.append(f"{name}: {error}")
    if blocks:
        if len(blocks) != 8 or not BLOCKS_MIN <= struct.unpack("<Q", blocks)[0] <= BLOCKS_MAX:
            report.errors.append(f"{name}: blocks.bin is not a u64 in {BLOCKS_MIN}..{BLOCKS_MAX}")
    inner = name[len(DIR_PREFIX):]
    header = None
    container = directory / inner
    if container.is_file():
        try:
            header = load_container(container)
            report.containers[name] = header
        except SaveFormatError as error:
            report.errors.append(f"{name}: {error}")
    else:
        report.errors.append(f"{name}: container file {inner} is missing")
    if not name.startswith(DIR_PREFIX + "SARC"):
        if header is None or header.kind == 1:
            report.unsupported.append(f"{name}: not a story slot directory; not part of the story save list")
        return
    if inner == AUTOSAVE_SLOT:
        report.notes.append(f"{name}: skipped by the title (the autosave lives in save-data memory)")
        return
    host_time = newest_host_mtime(directory)
    real_time = header.timestamp if header else 0
    report.entries.append(Entry(inner, param.sub_title, host_time, real_time, param.user_param,
                                "param.bin + host file time"))
    if header:
        if header.kind != 1:
            report.errors.append(f"{name}: container is {header.kind_name}, expected a story save")
        if header.slot_name != inner:
            report.warnings.append(f"{name}: container names itself {header.slot_name!r}")
        if header.display_name != param.sub_title:
            report.warnings.append(f"{name}: list shows {param.sub_title!r}, container says {header.display_name!r}")
        if header.user_param != param.user_param:
            report.warnings.append(f"{name}: param.bin user_param {param.user_param:#x} differs from header {header.user_param:#x}")


def order_entries(report: Report) -> None:
    """The title sorts with qsort and 'a < b ? 1 : -1': newest first, ties in no defined order."""
    shown = sorted(report.entries, key=lambda e: -e.timestamp)
    real = sorted(report.entries, key=lambda e: -e.real_timestamp)
    report.entries = shown
    seen = {}
    for entry in shown:
        seen.setdefault(entry.timestamp, []).append(entry.slot)
    for stamp, slots in seen.items():
        if len(slots) > 1:
            report.errors.append(f"slots {', '.join(slots)} share time {utc(stamp)}: their order in the title's list is undefined")
    if [e.slot for e in shown] != [e.slot for e in real] and not any(len(s) > 1 for s in seen.values()):
        report.errors.append("the title's list order differs from the saves' own times: "
                             f"listed {[e.slot for e in shown]}, real {[e.slot for e in real]}")
    for entry in shown:
        if entry.real_timestamp and entry.timestamp != entry.real_timestamp:
            report.warnings.append(f"{entry.slot}: the title is told {utc(entry.timestamp)} (host file time), "
                                   f"the save was written {utc(entry.real_timestamp)}; --fix-mtimes aligns them")


def fix_mtimes(root: Path, report: Report) -> list:
    """Give every file of a slot directory the container's own time (what Kyty reports as mtime)."""
    changed = []
    for name, header in report.containers.items():
        directory = root / name
        if name == "sce_sdmemory" or not directory.is_dir() or header.timestamp <= 0:
            continue
        for base, _dirs, files in os.walk(directory):
            for file_name in files:
                os.utime(os.path.join(base, file_name), (header.timestamp, header.timestamp))
        changed.append(f"{name} -> {header.time_utc}")
    return changed


def load_save_set(root, user: int = 1000) -> Report:
    """Validate the whole set and predict the title's save list. Never raises on bad save data."""
    root = Path(root)
    report = Report(str(root), user)
    if not root.is_dir():
        report.errors.append(f"save root {root} does not exist")
        return report
    check_memory_save(root, user, report)
    for directory in sorted(p for p in root.iterdir() if p.is_dir()):
        if directory.name.startswith("sce_sdmemory"):
            if directory.name != "sce_sdmemory":
                report.unsupported.append(f"{directory.name}: extra save-data memory slot, not read at boot")
            continue
        if not directory.name.startswith(DIR_PREFIX):
            report.unsupported.append(f"{directory.name}: does not match the title's search pattern {DIR_PREFIX}%")
            continue
        check_directory(directory, report)
    order_entries(report)
    for name, header in report.containers.items():
        if header.kind not in KIND_NAME:
            report.unsupported.append(f"{name}: {header.kind_name}")
        if header.kind == 1:
            report.unsupported.append(
                f"{name}: body ({header.stored_size - HEADER_SIZE} bytes after the header) is opaque to this tool; "
                "only the title decodes it")
    report.notes.append("header fields copied by the title but not interpreted here: " + ", ".join(UNINTERPRETED))
    return report


def render(report: Report) -> str:
    lines = [f"save root: {report.root} (user {report.user})", "", "containers:"]
    for name, h in report.containers.items():
        lines.append(f"  {name}: ASAV v{h.version} {h.kind_name} rev {h.revision}, {h.file_size} bytes, "
                     f"written {h.time_utc} UTC, name {h.display_name!r}, slot {h.slot_name!r}, hash {h.stored_hash:08x} ok")
        lines.append(f"      +10={h.field_10:#x} +14={h.field_14:#x} +18={h.field_18:#x} +1c={h.field_1c:#x} "
                     f"+154={h.user_param:#010x} +158={h.float_158:.4f} slot index {h.slot_index} "
                     f"+164={h.float_164:.4f} stored size {h.stored_size}")
    lines += ["", "story save list as the title will build it (newest first):"]
    for index, e in enumerate(report.entries):
        lines.append(f"  {index}: {e.slot} {e.name!r} time {utc(e.timestamp)} UTC ({e.source})")
    if not report.entries:
        lines.append("  (empty: the title starts without any story save)")
    for label, items in (("errors", report.errors), ("warnings", report.warnings),
                         ("unsupported / not interpreted", report.unsupported), ("notes", report.notes)):
        if items:
            lines += ["", f"{label}:"] + [f"  - {item}" for item in items]
    lines += ["", "result: " + ("OK" if report.ok else f"{len(report.errors)} error(s)")]
    return "\n".join(lines)


def default_root() -> Path | None:
    env = os.environ.get("SKYLINEVICE_SAVE_ROOT")
    if env:
        return Path(env)
    for parent in Path(__file__).resolve().parents:
        candidate = parent / "target" / "kyty-run" / "_SaveData" / "PPSA38500"
        if candidate.is_dir():
            return candidate
    return None


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("root", nargs="?", type=Path)
    parser.add_argument("--user", type=int, default=1000)
    parser.add_argument("--fix-mtimes", action="store_true",
                        help="set each slot directory's file times to its container's own time")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    root = args.root or default_root()
    if root is None or not root.is_dir():
        print(f"save root not found: {root}", file=sys.stderr)
        return 2
    report = load_save_set(root, args.user)
    if args.fix_mtimes:
        changed = fix_mtimes(root, report)
        report = load_save_set(root, args.user)
        report.notes.append("file times set: " + ("; ".join(changed) if changed else "nothing to change"))
    if args.json:
        payload = asdict(report)
        payload["ok"] = report.ok
        print(json.dumps(payload, indent=1, default=str))
    else:
        print(render(report))
    return 0 if report.ok else 1


if __name__ == "__main__":
    sys.exit(main())