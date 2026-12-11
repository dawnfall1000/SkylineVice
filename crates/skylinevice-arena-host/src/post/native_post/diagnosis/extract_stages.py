"""Extract local post shader analysis inputs. No title/GPU execution.
Run from the coherent worktree; outputs must be private ignored target files.
"""
import argparse
import sys
from pathlib import Path

p = argparse.ArgumentParser()
p.add_argument('archive', type=Path)
p.add_argument('out', type=Path)
a = p.parse_args()
root = Path.cwd().resolve()
assert a.out.resolve().is_relative_to(root / 'target'), 'private output only'
sys.path[:0] = [str(root / 'tools'), str(root / 'tools/shader'), str(root / 'tools/census')]
from extract_inventory import extract_inventory
extract_inventory(a.archive, a.out, [], all_effects=tuple(s.lower() for s in (
    'postfx', 'postfx_lut', 'avgLuminanceCompute', 'BlurFilters',
    'TemporalAA', 'LocalExposure', 'BilateralGrid', 'postfx_aces', 'im',
    'EntityMask', 'postfx_footage', 'TAA2', 'TAA2U',
)))
