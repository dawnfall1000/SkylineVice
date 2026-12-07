"""P2: two checked C11 continuation cuts (ELF 0386980E, 03869ADA).

* ``0386980E``: ``CALL 01BC9780`` after the G4 keyed root ``038697C1`` (format 22, root
  cell 0BF1FAE0). The native owner skips the stock alias (cell 0BF1FB20 stays null, no
  reader exists, stock teardown takes its null arm).
* ``03869ADA``: ``CALL 01BCA250`` on the G4 depth root ``03869AA4`` (format 14, root cell
  0BF1FB40). The stock shell is kept (cell 0BF1FB68 has a reader); the owner only
  normalizes the ``0xFFF`` layer count of the stack request to 1 and the original call
  is replayed.

Anything else replays the original call byte for byte. Default ``enable=False``:
IAT-absent when off.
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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_hair_recipes import _original_call

EXPORTS = (b"skylinevice_row180_p2_c11_cont",)
SITE = sym("Row180P2C11ContSite")
CUT = "e86dff35fe"  # CALL 01BC9780, continuation 03869813 stores RAX to 0BF1FB20
DEPTH_SITE = sym("Row180P2C11ContDepthSite")
DEPTH_CUT = "e8710736fe"  # CALL 01BCA250, continuation 03869ADF stores RAX to 0BF1FB68
CUTS = {SITE: (CUT, sym("ConstructTextureViewOfExistingBacking"), True), DEPTH_SITE: (DEPTH_CUT, sym("PrimTexfamilyEntriesSite4"), False)}
# Context that proves the call site (all byte-checked in ELF, baseline and r17 PE).
ANCHORS = {
    sym("Row180P2C11ContAnchorsSite3"): "4883c420c5f810058e432406",  # after the G4 keyed call 038697C1 (its window is G4's)
    sym("Row180P2C11ContAnchorsSite4"): "488905f6626b0848894dc4c5",  # root store 0BF1FAE0
    sym("Row180P2C11ContAliasRefsSite22"): "488b1547636b0848b9000000",  # RDX = prior [0BF1FB20]
    sym("Row180P2C11ContAnchorsSite6"): "4885c00f84ae040000488b78",  # null root -> INT41 at 03869CB1
    sym("Row180P2C11ContAnchorsSite7"): "488b78084c8d75b04c89f6e8",  # RDI = [root+8], RSI = request
    sym("Row180P2C11ContAliasRefsSite23"): "488905f3626b08",  # store of the stock alias (cell 0BF1FB20)
    sym("Row180P2C11ContAnchorsSite9"): "554889e5",
    sym("Row180NestedSubsurfaceThirdAnchorsAnchor11"): "e83b2b39fd",
    sym("Row180P2C11ContAnchorsTable11"): "02000000000000000100000000000000",  # request words (2,0,1,0)
    # Depth cut context: G4 keyed call 03869AA4 (its window is G4's) is followed by
    # the request build, the prior load and the RDI load from the root wrapper.
    sym("Row180P2C11ContAnchorsSite12"): "4883c420",
    sym("Row180P2C11ContAnchorsSite13"): "41bfff0f0000",  # r15d = 0xFFF
    sym("Row180P2C11ContAnchorsSite14"): "4d892e",  # request qword 0
    sym("Row180P2C11ContAnchorsSite15"): "48890583606b08",  # root store 0BF1FB40
    sym("Row180P2C11ContAnchorsSite16"): "488b15a4606b08",  # RDX = prior [0BF1FB68]
    sym("Row180P2C11ContAnchorsSite17"): "4c89f6",  # RSI = request
    sym("Row180P2C11ContAnchorsSite18"): "45897e08",  # request +8 = 0xFFF (layer count)
    sym("Row180P2C11ContAnchorsSite19"): "6641c7460c0001",  # request +0xC..0xD = 0x0100
    sym("Row180P2C11ContAnchorsSite20"): "4588660e",  # request +0xE = 1
    sym("Row180P2C11ContAnchorsSite21"): "488b7808",  # RDI = [root+8]
}
# Whole-ELF rip-relative scan (see test): the alias cell has exactly four
# references, none an operational reader.
ALIAS_REFS = (sym("Row180P2C11ContAliasRefsSite22"), sym("Row180P2C11ContAliasRefsSite23"), sym("Row180P2C11ContAliasRefsSite24"), sym("Row180P2C11ContAliasRefsSite25"))


def install_row180_p2_c11_cont(scene_code, scene_rva, export_iat_rva,
                               retarget, read_bytes, *, enable=False):
    for va, hex_original in (ANCHORS | {va: c[0] for va, c in CUTS.items()}).items():
        expected = bytes.fromhex(hex_original)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f"Unexpected P2 C11 continuation bytes at ELF {va:#010x}")
    if not enable:
        return
    code, patches = bytearray(), []
    for va, (original, call, may_skip) in CUTS.items():
        dst = scene_rva + len(scene_code) + len(code)
        t = _Thunk(dst, _pe(va), original, {'owner': export_iat_rva(EXPORTS[0])})
        t.rel('488d05', _pe(sym("Row180NestedSubsurfaceThirdSite6")))
        t.emit('48394508')  # exact original caller of 03869510
        t.rel('0f85', 'stock')
        t.emit('4989d04889f14889fa')  # R8=old RDX, RCX=old RSI, RDX=old RDI
        t.emit(b'\xbe' + va.to_bytes(4, 'little'))
        t.image()
        t.call('owner')
        if may_skip:
            t.emit('83f801')
            t.rel('0f82', 'stock')
            t.rel('0f87', 'reject')
            t.emit('31c0')
            t.keep_result()
            t.restore()
            t.resume()  # original store of the now-null guest alias
        else:
            t.emit('83f802')  # 0 = stock replay (request already normalized), 2 = reject
            t.rel('0f84', 'reject')
        t.at('stock')
        t.restore()
        _original_call(t, call)
        code.extend(t.finish())
        patches.append((_pe(va), original, dst, b'\xe9'))
    for patch in patches:
        retarget(*patch)
    scene_code.extend(code)
