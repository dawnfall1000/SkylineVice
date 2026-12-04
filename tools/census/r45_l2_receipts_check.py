"""GPU-free assertions for the next-witness producer receipts (no title launch)."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2] / 'crates/skylinevice-arena-host/src'


def main():
    presets = (ROOT / 'effects/startup_presets.rs').read_text(encoding='utf-8')
    terrain = (ROOT / 'sched/startup_row181_terrain_compute.rs').read_text(encoding='utf-8')
    # The observed CDB rows are at entry / the full-catalog return respectively.
    # Neither carries the outcome of the actual owner. Check the source routes
    # emit the additional evidence after their respective ownership decisions.
    assert '"sps1_preset_result"' in presets, 'SPS1 bridge disposition not witnessed'
    assert presets.index('.unwrap_or(2);') < presets.index('"sps1_preset_result"')
    assert 'sample(counter, 8)' in presets
    assert '"terrain_prebuild_bank"' in terrain, 'terrain pipeline bank publication not witnessed'
    assert terrain.index('*slot = Some(bank);') < terrain.index('"terrain_prebuild_bank"')
    assert 'clear_variants={clear_count}' in terrain
    assert 'storage_image={}' in terrain
    print('producer receipt placement and bounded SPS1 sampling: OK (source-only)')


if __name__ == '__main__':
    main()
