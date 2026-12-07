"""Compatibility CLI for a water-only (or named-effect) inventory subset.

  py -3.12 -B tools/shader/supplement_manifest.py <shaders.rpf> <out dir> [effect,effect]

Full inventories already include both water effects via extract_inventory.py.
Keep extracted blobs under ignored target/.
"""
import argparse
from pathlib import Path

from extract_inventory import WATER_EFFECTS, extract_inventory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive', nargs='?', type=Path, default=Path('G:/GTAVIPS5/shaders.rpf'))
    parser.add_argument('out', nargs='?', type=Path, default=Path('target/shader-cache/supplement/in'))
    parser.add_argument('effects', nargs='?', default=','.join(WATER_EFFECTS))
    args = parser.parse_args()
    extract_inventory(args.archive, args.out, all_effects=tuple(args.effects.lower().split(',')))


if __name__ == '__main__':
    main()
