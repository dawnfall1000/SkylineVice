"""Cold SMH draw-effect map lookups (ELF VAs; PE RVA = VA + 0x10000).

``025242C0`` warms graphics recipe techniques for ``smh_draw_%d`` effects. It looks each effect
up in the stock hash map at ``0E6766B8/C0`` (``025244F0``, ``edi`` = capacity, ``rsi`` = control
bytes, ``edx`` = selector) and dereferences the returned value pointer at ``0252444D`` /
``025244A8``. Only the stock registry initializer ``03947E20`` fills that map, and the cold
native SMH registry (``attach_ps5_row180_smh``) replaces that call, so the map stays empty and
the lookup returns null.

Each of the two warm-only call sites asks ``skylinevice_row180_smh_draw_entry(capacity)``. A
non-zero answer is the cold entry (null effect, selector ``0xFF``), which stock already treats as
"nothing to warm" at ``02524450`` / ``025244AB``. Zero (native owner inactive or map populated)
replays the original ``call 025244F0``. The three unguarded lookups in the kind 0/3 arm
(``0252431E`` and the ``mov rsi,[rax]`` at ``02524347``) are intentionally not touched: they need
a real effect.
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

from installers.symbols import sym
from installers.sched.attach_ps5_row180_hair_recipes import _original_call
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b'skylinevice_row180_smh_draw_entry',)
LOOKUP = sym("Row180SmhDrawEntryLookup")
SITES = (
    (sym("Row180SmhDrawEntrySitesAnchor2"), 'e8a3000000'),   # call 025244F0, key = ebx (selector 2/4/8/16), result deref at 0252444D
    (sym("Row180SmhDrawEntrySitesAnchor3"), 'e848000000'),   # call 025244F0, key = ebx|1, result deref at 025244A8
)
ANCHORS = (
    (sym("Row180SmhDrawEntryAnchorsAnchor4"), '8b3d7922150c'),   # mov edi,[0E6766B8]  (capacity)
    (sym("Row180SmhDrawEntryAnchorsAnchor5"), '488b357a22150c'),                   # mov rsi,[0E6766C0]  (control bytes)
    (sym("Row180SmhDrawEntryAnchorsAnchor6"), '8b3d2122150c'),
    (sym("Row180SmhDrawEntryAnchorsAnchor7"), '488b352222150c'),
    (LOOKUP, '85ff0f84a9000000'),                      # test edi,edi; je 025245A1
)


def validate(read):
    for va, raw in (*SITES, *ANCHORS):
        expected = bytes.fromhex(raw)
        if read(_pe(va), len(expected)) != expected:
            raise ValueError(f'SMH draw entry original bytes differ at ELF {va:08X}')
    for va, raw in SITES:
        if va + 5 + int.from_bytes(bytes.fromhex(raw)[1:], 'little', signed=True) != LOOKUP:
            raise ValueError(f'ELF {va:08X} is not a call to {LOOKUP:08X}')


def build(scene_code_rva, iats, scene_len=0):
    fragment, patches = bytearray(), []
    for va, raw in SITES:
        base = scene_code_rva + scene_len + len(fragment)
        patches.append((_pe(va), raw, base, b'\xe9'))
        t = _Thunk(base, _pe(va), raw, iats)
        # EDI (capacity) is still the live-in of the original call.
        t.call('entry')
        t.emit('4885c0')
        t.rel('0f84', 'stock')
        t.keep_result()
        t.restore()
        t.resume()                       # RAX = cold entry; continues at site + 5
        t.at('stock')
        t.restore()
        _original_call(t, LOOKUP)        # return word = site + 5, all live-ins intact
        fragment.extend(t.finish())
    return fragment, patches


def install_row180_smh_draw_entry(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    validate(read_bytes)
    iats = {'entry': export_iat_rva(EXPORTS[0])}
    fragment, patches = build(scene_code_rva, iats, len(scene_code))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
