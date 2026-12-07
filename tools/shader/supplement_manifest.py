"""Compatibility CLI for a water-only (or named-effect) inventory subset.

  py -3.12 -B tools/shader/supplement_manifest.py <shaders.rpf> <out dir> [effect,effect]

Full inventories already include both water effects via extract_inventory.py.
Keep extracted blobs under ignored target/.
"""
import argparse
from pathlib import Path

import sys as _dump_sys
_dump_sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from dump_path import shader_argument

from extract_inventory import WATER_EFFECTS, extract_inventory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive', nargs='?', type=Path)
    parser.add_argument('out', nargs='?', type=Path, default=Path('target/shader-cache/supplement/in'))
    parser.add_argument('effects', nargs='?', default=','.join(WATER_EFFECTS))
    args = parser.parse_args()
    args.archive = shader_argument(parser, args.archive)
    extract_inventory(args.archive, args.out, all_effects=tuple(args.effects.lower().split(',')))


if __name__ == '__main__':
    main()
