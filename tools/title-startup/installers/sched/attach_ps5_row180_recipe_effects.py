"""SR denoising's CPU declaration and scoped startup readers (ELF VAs).

Install after indirect lighting, which verifies the span containing DECLARE.
The existing selector shortcut still wins; only its skipped slot's nine
startup loads borrow the native object. The first attempted native render
configuration intern trips a focused guard rather than running the stock cache.
"""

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

import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (
    b"skylinevice_row180_recipe_effect_declare",
    b"skylinevice_row180_recipe_effect_load",
    b"skylinevice_row180_recipe_effect_guard",
)
ENTRY, INTERN, CELL = 0x03948FC0, 0x0252DC90, 0x0B3F4650
DECLARE = 0x06325562
LOADS = (0x06325A47, 0x06325AF8, 0x06325B67, 0x06325BA0, 0x06325BD9,
         0x06325C12, 0x06325C4B, 0x06325C84, 0x06325CBD)
RECIPES = (0x06325B62, 0x06325B9B, 0x06325BD4, 0x06325C0D,
           0x06325C46, 0x06325C7F, 0x06325CB8, 0x06325CF1)


def _rel32(op, at, target):
    return op + struct.pack('<i', target - at - len(op) - 4)


WINDOWS = {
    DECLARE: _rel32(b'\xe8', DECLARE, ENTRY),
    **{site: _rel32(bytes.fromhex('488b15' if i == 0 else '488b35'), site, CELL)
       for i, site in enumerate(LOADS)},
    **{site: _rel32(b'\xe8', site, INTERN) for site in RECIPES},
}
ANCHORS = {
    0x06325552: bytes.fromhex('488d3d3d30930331f6488905e6f00c05'),
    0x09C58596: b'sr_denoising\0',
    0x0632556E: bytes.fromhex('488905dbf00c05'),
    0x06325A57: bytes.fromhex('0fb78af80c0000'),
    0x06325A6C: bytes.fromhex('813c9651fe49c8'),
    0x06325AED: bytes.fromhex('803d845b680500'),
    0x06325AFF: bytes.fromhex('41bf0f090000'),
    0x0252DCBD: bytes.fromhex('e85e0e0000'),
    0x0252EB2A: bytes.fromhex('4c8b0f488b7708'),
    0x0252EB4F: bytes.fromhex('498b5168'),
}
for index, call in enumerate(RECIPES):
    # Full pass-table dereference immediately preceding the call: variation
    # offsets 0, 8, ..., 56; first pass comes from BEXTR(control=0x090f).
    suffix = bytes.fromhex('488b04c8') if not index else bytes.fromhex('488b44c8') + bytes([index * 8])
    raw = bytes.fromhex('488b96680c0000488b86780c0000c4e200f70c8a') + suffix + bytes.fromhex('498906')
    ANCHORS[call - len(raw)] = raw


def install_row180_recipe_effects(scene_code, scene_code_rva, export_iat_rva,
                                    app_retarget, read_instructions):
    for elf, raw in (*WINDOWS.items(), *ANCHORS.items()):
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f'Unexpected row 180 recipe effect bytes at ELF {elf:#010x}')
    iats = {key: export_iat_rva(name) for key, name in
            zip(('declare', 'load', 'guard'), EXPORTS, strict=True)}
    fragment, patches = bytearray(), []

    def begin(site, opcode):
        base = scene_code_rva + len(scene_code) + len(fragment)
        raw = WINDOWS[site].hex()
        patches.append((_pe(site), raw, base, opcode))
        return _Thunk(base, _pe(site), raw, iats)

    # A CALL at the original callsite keeps the exact guest return word.
    # A stock tail jump leaves it and the original arguments in place.
    t = begin(DECLARE, b'\xe8')
    t.rel('488b05', _pe(CELL))
    t.emit('4885c0')
    t.rel('0f85', 'stock')  # Never take over an already published stock effect.
    t.emit('4c8b9c2400020000498b8bd0000000')  # RCX = guest return
    t.emit('4889f24889fe')                     # RDX=flags, RSI=name
    t.image()
    t.call('declare')
    t.emit('4885c0')
    t.rel('0f84', 'stock')
    t.keep_result()
    t.restore()
    t.emit('c3')
    t.at('stock')
    t.restore()
    t.rel('e9', _pe(ENTRY))
    fragment.extend(t.finish())

    for i, site in enumerate(LOADS):
        t = begin(site, b'\xe9')
        t.rel('488b05', _pe(CELL))
        t.emit('4885c0')
        t.rel('0f85', 'result')  # Existing stock object takes precedence.
        t.image()
        t.call('load')
        t.emit('4883f801')
        t.rel('0f84', 'reject')  # Native selector did run but no valid CPU effect.
        t.at('result')
        # Save result into guest RDX (first load), RSI (all subsequent loads).
        # _RESTORE also restores the CMP flags live over the first RSI load.
        t.emit('4c8b9c2400020000498943' + ('30' if i == 0 else '28'))
        t.restore()
        t.resume()
        fragment.extend(t.finish())

    for site in RECIPES:
        t = begin(site, b'\xe8')
        t.image()  # RSI remains the original effect pointer, identity only.
        t.call('guard')
        t.emit('85c0')
        t.rel('0f85', 'reject')
        t.restore()
        t.rel('e9', _pe(INTERN))
        fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
