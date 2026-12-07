"""Transfer the eight SR recipe cuts and the denoise upscale frame gate."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_recipe_effects import RECIPES, INTERN, WINDOWS as OLD_WINDOWS, install_row180_recipe_effects
from installers.sched.attach_ps5_row180_passtables import SR_BIND_INPUT, WINDOWS as TABLE_WINDOWS, install_row180_passtables, passtables_recipe_iat

EXPORTS = (b'skylinevice_row180_sr_recipe', b'skylinevice_row180_sr_denoise_upscale_frame_gate')
WINDOWS = {**{site: OLD_WINDOWS[site] for site in RECIPES}, SR_BIND_INPUT: TABLE_WINDOWS[SR_BIND_INPUT]}
ANCHORS = {
    sym("Row180SrTracingAnchorsSite1"): bytes.fromhex('4d896e086641c7461500046645896612'),
    sym("Row180SrTracingAnchorsSite2"): bytes.fromhex('4d896e170f45c841884e1f'),
    sym("Row180SrTracingAnchorsSite3"): bytes.fromhex('440fb6054b010c054889da4589f14a8b0cf1'),
    sym("Row180SrTracingAnchorsSite4"): bytes.fromhex('488bb0700c0000e8c46264fb'),
}


def install_sr_cuts(scene, scene_rva, export, retarget, read):
    for site, raw in (*WINDOWS.items(), *ANCHORS.items()):
        if read(_pe(site), len(raw)) != raw:
            raise ValueError(f'Unexpected SR denoise recipe bytes at ELF {site:#010x}')
    iats = dict(zip(('recipe', 'frame'), map(export, EXPORTS), strict=True))
    for site, raw in WINDOWS.items():
        rva = scene_rva + len(scene)
        t = _Thunk(rva, _pe(site), raw.hex(), iats)
        if site == SR_BIND_INPUT:
            # Native frame identity is from the stock call setup. The original
            # guest RCX/config and RAX/effect are diagnostic/discriminator only.
            t.emit('4989ca4c89c94489c24989c04d89d14889de')
            t.image()
            t.call('frame')
            t.emit('85c0')
            t.rel('0f85', 'reject')
            t.restore()
            t.replay()
            op = b'\xe9'
        else:
            # RDI/key -> RSI, RSI/effect -> RDX; original exact CALL return
            # word is at saved stack +0xd0. Preserve stock stack by tail JMP.
            t.emit('4889f24889fe4c8b9c2400020000498b8bd0000000')
            t.image()
            t.call('recipe')
            t.emit('85c0')
            t.rel('0f84', 'stock')
            t.emit('83f801')
            t.rel('0f85', 'reject')
            t.emit('31c0')
            t.keep_result()
            t.restore()
            t.emit('c3')
            t.at('stock')
            t.restore()
            t.rel('e9', _pe(INTERN))
            op = b'\xe8'
        fragment = t.finish()
        retarget(_pe(site), raw.hex(), rva, op)
        scene.extend(fragment)


def install_row180_sr_tracing(scene, scene_rva, export, retarget, read):
    """Use in place of BOTH incumbent calls; never layer over their PE writes."""
    old_recipes = []

    def recipe_write(site, original, target, op):
        if site in map(_pe, RECIPES):
            old_recipes.append((site, target))
        else:
            retarget(site, original, target, op)

    install_row180_recipe_effects(scene, scene_rva, passtables_recipe_iat(export), recipe_write, read)
    if tuple(site for site, _ in old_recipes) != tuple(map(_pe, RECIPES)):
        raise ValueError('Unexpected incumbent SR guard set')
    # Recipe guards are last, consecutively at the tail of this emitted batch.
    del scene[old_recipes[0][1] - scene_rva:]

    def table_write(site, original, target, op):
        if site != _pe(SR_BIND_INPUT):
            retarget(site, original, target, op)

    install_row180_passtables(scene, scene_rva, export, table_write, read)
    install_sr_cuts(scene, scene_rva, export, retarget, read)
