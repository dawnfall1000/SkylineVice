"""Read the scanner's resolved ELF symbols; resolve before importing installers."""

import argparse
import csv
import hashlib
import io
import json
import os
import re
from pathlib import Path

CARRIER = Path(__file__).with_name("retail-1.0-symbols.tsv")
CARRIER_SHA256 = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
REPO = CARRIER.parents[3]
DEFAULT_RESOLVED_DIR = REPO / "target/elfmap/resolved"
DEFAULT_PLAN_DIR = REPO / "target/kyty-plan"
SELECTOR = "SKYLINEVICE_ATTACH_SYMBOLS"
SIDECAR = "skylinevice_arena.svsym"
PE_BIAS = 0x10000
# This is an AnyPS5 converter cell in .gtls, not a title ELF symbol.
ANYPS5_TLS_INDEX_RVA = 0x0F621028
NAME = re.compile(r"[A-Za-z_][A-Za-z_0-9.:+@$?<>-]*\Z")
HEX = re.compile(r"(?:0x)?[0-9A-Fa-f]+\Z")


def hex_value(value):
    if type(value) is int:
        return value
    if not isinstance(value, str) or not HEX.fullmatch(value):
        raise ValueError(f"invalid hex value: {value!r}")
    return int(value, 16)


def read_rows(path):
    """Accept sv-elfmap v1 JSON/TSV; list JSON and plain TSV are fixture formats."""
    text = path.read_text(encoding="utf-8-sig")
    if path.suffix.lower() == ".json":
        rows = json.loads(text)
        if isinstance(rows, dict):
            return rows, rows["entries"]
        return {}, rows
    first, _, tail = text.partition("\n")
    if first.startswith("# sv-elfmap resolved v1 "):
        metadata = dict(word.split("=", 1) for word in first.split()[4:])
        text = tail
    else:
        metadata = {}
    return metadata, list(csv.DictReader(io.StringIO(text), delimiter="\t"))


def load(path):
    """Return name -> ELF VA, including reviewed carrier-name aliases by key."""
    path = Path(path)
    metadata, rows = read_rows(path)
    bias = hex_value(metadata.get("pe_bias", PE_BIAS))
    # The installer builders and Kyty plan have a common checked PE layout.
    # A new bias requires an explicit layout migration, not silent truncation.
    if bias != PE_BIAS:
        raise ValueError(f"{path}: unsupported PE bias {bias:#x}, expected {PE_BIAS:#x}")
    symbols, by_key, seen = {}, {}, set()
    for row in rows:
        name = row["name"]
        if not isinstance(name, str) or not NAME.fullmatch(name) or name in seen:
            raise ValueError(f"{path}: invalid or repeated symbol {name!r}")
        seen.add(name)
        key = hex_value(row["key"]) if "key" in row else None
        if key is not None:
            if key in by_key:
                raise ValueError(f"{path}: repeated carrier key {key:08x}")
            by_key[key] = None
        if row.get("status", "ok") != "ok":
            continue
        try:
            va = hex_value(row["va"])
        except ValueError as exc:
            raise ValueError(f"{path}: unresolved symbol {name}: {row['va']!r}") from exc
        if not 0 <= va <= 0xFFFFFFFF - bias:
            raise ValueError(f"{path}: invalid ELF VA for {name}: {va!r}")
        symbols[name] = va
        if key is not None:
            by_key[key] = va
    if not symbols:
        raise ValueError(f"{path}: empty resolved table")
    if by_key and path.resolve() != CARRIER.resolve():
        _, carrier = read_rows(CARRIER)
        for row in carrier:
            name, key = row["name"], hex_value(row.get("key", row["va"]))
            va = by_key.get(key)
            if va is not None:
                if name in seen and symbols.get(name) != va:
                    raise ValueError(f"{path}: {name} conflicts with carrier key {key:08x}")
                symbols[name] = va
    return symbols


def sha256_file(path):
    with Path(path).open("rb") as inp:
        return hashlib.file_digest(inp, "sha256").hexdigest()


def for_elf(elf_sha256, path=None, directory=DEFAULT_RESOLVED_DIR):
    """Select and verify a resolver table against the exact unwrapped eboot."""
    if path is None:
        path = Path(directory) / f"{elf_sha256}.tsv"
        if not path.is_file() and elf_sha256 == CARRIER_SHA256:
            path = CARRIER
    path = Path(path)
    metadata, _ = read_rows(path)
    expected = metadata.get("elf_sha256")
    if expected is None and elf_sha256 == CARRIER_SHA256:
        # The checked-in bootstrap fixture predates the scanner envelope.
        expected = CARRIER_SHA256
    if not isinstance(expected, str) or expected.lower() != elf_sha256:
        raise ValueError(f"{path}: table does not identify eboot SHA-256 {elf_sha256}")
    return path


def select_cli():
    """Select the table before the installer graph binds module constants."""
    parser = argparse.ArgumentParser(add_help=False, allow_abbrev=False)
    parser.add_argument("--symbols", type=Path)
    parser.add_argument("--elf", type=Path)
    parser.add_argument("--symbols-dir", type=Path)
    args, _ = parser.parse_known_args()
    requested = args.symbols or os.environ.get(SELECTOR)
    if args.elf is not None:
        select(for_elf(sha256_file(args.elf), requested, args.symbols_dir or DEFAULT_RESOLVED_DIR))
    elif args.symbols_dir is not None:
        parser.error("--symbols-dir requires --elf")
    elif requested is not None:
        select(requested)


_path = None
_table = None


def select(path):
    global _path, _table
    path = Path(path).resolve()
    if _path is not None and path != _path:
        raise ValueError(f"symbols already bound to {_path}; select {path} in a fresh process")
    if _table is None:
        _table = load(path)
        _path = path


def table():
    if _table is None:
        select(os.environ.get(SELECTOR) or CARRIER)
    assert _table is not None
    return _table


def sym(name):
    try:
        return table()[name]
    except KeyError as exc:
        raise ValueError(f"{_path}: unresolved ELF symbol {name}") from exc


def pe_sym(name):
    return sym(name) + PE_BIAS


def runtime_text(symbols):
    return "SVSYM1\n" + "".join(f"{name}\t{va:08x}\n" for name, va in sorted(symbols.items()))


def write_runtime(path, symbols):
    """Write the sidecar used by both executing bases; PE content stays unchanged."""
    path = Path(path)
    with path.open("w", encoding="ascii", newline="\n") as out:
        out.write(runtime_text(symbols))
