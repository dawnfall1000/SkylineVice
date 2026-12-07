"""Local title-data paths. Import from scripts after adding the tools dir to sys.path."""

import argparse
import os
from pathlib import Path


class DumpNotConfigured(ValueError):
    pass


def dump_path(relative):
    if root := os.environ.get("SKYLINEVICE_DUMP"):
        return Path(root) / relative
    raise DumpNotConfigured("set SKYLINEVICE_DUMP to the extracted PS5 dump root")


def shaders_rpf():
    if archive := os.environ.get("SKYLINEVICE_SHADERS_RPF"):
        return Path(archive)
    return dump_path("shaders.rpf")


def shader_argument(parser: argparse.ArgumentParser, override):
    if override is not None:
        return override
    try:
        return shaders_rpf()
    except DumpNotConfigured as exc:
        parser.error(str(exc))


def optional_shaders_rpf():
    try:
        return shaders_rpf()
    except DumpNotConfigured as exc:
        print(f"skipped retail shader fixture: {exc} (or set SKYLINEVICE_SHADERS_RPF)")
        return None
