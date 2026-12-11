"""Prepare a private Kyty run directory for the retail title to load one chosen ASAV save.

This is NOT a story-save decoder or a world constructor. The unchanged ASAV body is read by
stock title code via libSceSaveData. Only one story entry is exposed, so the existing Continue
flow cannot choose a newer, unrelated slot. Player/settings profiles are copied, not invented.
The original save tree is never changed. The sandbox is retained after process exit (including
failure), so the title's autosaves and diagnostic evidence survive shutdown.

Use run-kyty.ps1 -SaveGame <file-or-installed-slot> for a normal launch, or run this headless:
  py -3.12 -B tools/boot/prepare_save_launch.py --save-game <ASAV> --run-dir <existing-Kyty-run>
Output is a JSON manifest; success means PREPARED, not that the title decoded or rendered it.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import sys
import tempfile

import verify_save_set as saves

TITLE = "PPSA38500"
USER = 1000  # Kyty configured primary user, also used by native input; never invent another ID.
PROFILES = (("Player", 3), ("SettingsProfileSettings", 2))


class LaunchError(Exception):
    """Actionable pre-launch failure; no title process has been started."""


def resolve_container(path: Path) -> Path:
    path = path.expanduser().resolve()
    if not path.exists():
        raise LaunchError(f"save path not found: {path}; pass an ASAV file or an installed SAVEDATASARCxxxx slot directory")
    if path.is_dir():
        if re.fullmatch(r"SAVEDATASARC[0-9]{4}", path.name):
            path = path / path.name[len(saves.DIR_PREFIX):]
        else:
            raise LaunchError(f"{path}: choose a specific ASAV file (SARCxxxx or memory.dat), not a whole save set; "
                              "install decrypted chives.dat exports with install-decrypted-save.py first")
    if not path.is_file():
        raise LaunchError(f"save container not found: {path}")
    return path


def read_story(source: Path) -> tuple[bytes, saves.AsavHeader]:
    try:
        data = saves.read_bounded(source, saves.MAX_CONTAINER)
        header = saves.parse_header(data)
    except saves.SaveFormatError as error:
        raise LaunchError(f"cannot prepare {source}: {error}; use the original ASAV container, not decoded JSAV or an encrypted sdimg") from error
    if header.kind != 1:
        raise LaunchError(f"{source}: expected a story save (kind 1), got {header.kind_name}")
    if not re.fullmatch(r"SARC[0-9]{4}", header.slot_name):
        raise LaunchError(f"{source}: unsupported story slot name {header.slot_name!r}; expected SARCxxxx")
    # Supported slot IDs follow the installed set; slot 15 is the title's SaveDataMemory2
    # entry, never SAVEDATASARC0015 (which its enumeration explicitly skips).
    if not 0 <= header.slot_index <= 15 or header.slot_name != f"SARC{header.slot_index:04d}":
        raise LaunchError(f"{source}: slot name {header.slot_name!r} and index {header.slot_index} do not identify a title slot 0..15")
    if not 0 < header.timestamp <= 253402300799:
        raise LaunchError(f"{source}: save timestamp {header.timestamp} cannot be represented in Kyty metadata (valid nonzero UTC time through year 9999 required)")
    if header.stored_size <= saves.HEADER_SIZE:
        raise LaunchError(f"{source}: story body is empty; provide the complete ASAV container")
    if header.slot_index == 15 and len(data) > saves.TITLE_MEMORY_SIZE:
        raise LaunchError(f"{source}: autosave exceeds the title's {saves.TITLE_MEMORY_SIZE}-byte save-data memory")
    return data, header


def validate_profiles(root: Path) -> None:
    for slot, kind in PROFILES:
        directory = root / (saves.DIR_PREFIX + slot)
        report = saves.Report(str(root), USER)
        saves.check_directory(directory, report)
        if report.errors or saves.DIR_PREFIX + slot not in report.containers:
            reason = "; ".join(report.errors + report.warnings)
            raise LaunchError(f"missing or invalid {slot} profile in {directory}: {reason}; "
                              "point -RunDir at the Kyty run directory containing the user's installed Player and SettingsProfileSettings saves")
        header = report.containers[saves.DIR_PREFIX + slot]
        if header.kind != kind or header.slot_name != slot:
            raise LaunchError(f"{directory}: expected {slot} profile kind {kind}, got {header.kind_name} named {header.slot_name!r}")


def build_param(header: saves.AsavHeader, title: str) -> bytes:
    # Kyty SaveDataParam, same ABI as install-decrypted-save.py; no title-private fields added.
    # Keep UTF-8 fields NUL-terminated even when a display name is longer than the fixed field.
    def text(value: str, capacity: int) -> bytes:
        return value.encode("utf-8")[:capacity - 1].decode("utf-8", "ignore").encode("utf-8")
    return struct.pack("<128s128s1024sIiq32s", text(title, 128), text(header.display_name, 128),
                       b"", header.user_param, 0, header.timestamp, b"")


def prepare_launch(save_game: Path | str, run_dir: Path | str,
                   output_parent: Path | str | None = None) -> dict:
    source = resolve_container(Path(save_game))
    data, header = read_story(source)
    run_dir = Path(run_dir).expanduser().resolve()
    source_root = run_dir / "_SaveData" / TITLE
    validate_profiles(source_root)
    profile_param = saves.load_param(source_root / "SAVEDATAPlayer" / "sce_sys" / "param.bin")
    # Unique directory, never reuse or remove a previous session or touch the source set.
    parent = Path(output_parent).expanduser().resolve() if output_parent is not None else run_dir / "save-launches"
    if parent.is_relative_to(source_root):
        raise LaunchError(f"output parent {parent} is inside the source save tree; choose a separate directory to keep the original set untouched")
    sandbox = None
    try:
        parent.mkdir(parents=True, exist_ok=True)
        sandbox = Path(tempfile.mkdtemp(prefix="save-", dir=parent))
        root = sandbox / "_SaveData" / TITLE
        root.mkdir(parents=True)
        for slot, _kind in PROFILES:
            name = saves.DIR_PREFIX + slot
            shutil.copytree(source_root / name, root / name)
        param = build_param(header, profile_param.title)
        if header.slot_index == 15:
            destination = root / "sce_sdmemory" / str(USER)
            destination.mkdir(parents=True)
            installed = destination / "memory.dat"
            installed.write_bytes(data.ljust(saves.TITLE_MEMORY_SIZE, b"\0"))
            (destination / "param.bin").write_bytes(param)
        else:
            destination = root / (saves.DIR_PREFIX + header.slot_name)
            (destination / "sce_sys").mkdir(parents=True)
            installed = destination / header.slot_name
            installed.write_bytes(data)
            (destination / "sce_sys" / "param.bin").write_bytes(param)
            blocks = max(96, (len(data) + 32767) // 32768)
            (destination / "sce_sys" / "blocks.bin").write_bytes(struct.pack("<Q", blocks))
            for path in destination.rglob("*"):
                if path.is_file():
                    os.utime(path, (header.timestamp, header.timestamp))
        report = saves.load_save_set(root, USER)
        if not report.ok or [entry.slot for entry in report.entries] != [header.slot_name]:
            raise LaunchError("staged save failed preflight: " + "; ".join(report.errors or ["selected story entry missing or ambiguous"]))
        # Save body + header remain byte-identical; only autosave memory padding may be added.
        with installed.open("rb") as handle:
            if handle.read(len(data)) != data:
                raise LaunchError("staged save differs from selected container; launch cancelled")
        manifest_path = sandbox / "save-launch.json"
        manifest = {
            "schema": 1,
            "state": "prepared",
            "source": str(source),
            "source_run_dir": str(run_dir),
            "run_dir": str(sandbox),
            "save_root": str(root),
            "manifest": str(manifest_path),
            "selected_slot": header.slot_name,
            "display_name": header.display_name,
            "user": USER,
            "container_sha256": hashlib.sha256(data).hexdigest(),
            "container_bytes": len(data),
            "loader": "retail title via libSceSaveData; body not decoded by launcher",
            "world_owner": "retail title; render-job/camera/streaming engine records",
            "warnings": report.warnings,
        }
        manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        return manifest
    except (OSError, OverflowError, saves.SaveFormatError, LaunchError) as error:
        if sandbox is not None:
            try:
                shutil.rmtree(sandbox)
            except OSError as cleanup_error:
                raise LaunchError(f"save launch preparation failed: {error}; could not remove unpublished sandbox {sandbox}: {cleanup_error}; original save set was not modified") from error
        raise LaunchError(f"save launch preparation failed: {error}; original save set was not modified") from error


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--save-game", type=Path, default=os.environ.get("SKYLINEVICE_SAVE_GAME") or None,
                        help="ASAV file or installed story slot; defaults to SKYLINEVICE_SAVE_GAME")
    parser.add_argument("--run-dir", type=Path, required=True,
                        help="existing Kyty run directory with the user's profiles; original saves never changed")
    parser.add_argument("--output-parent", type=Path,
                        help="parent of unique private sessions; default <run-dir>/save-launches")
    args = parser.parse_args(argv)
    if args.save_game is None:
        parser.error("pass --save-game or set SKYLINEVICE_SAVE_GAME")
    try:
        result = prepare_launch(args.save_game, args.run_dir, args.output_parent)
    except (LaunchError, OSError, saves.SaveFormatError) as error:
        print(f"save launch: {error}", file=sys.stderr)
        return 2
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
