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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_hair_recipes import _original_call

EXPORTS = (b"skylinevice_row180_p2_c11_cont",)
SITE = 0x0386980E
CUT = "e86dff35fe"  # CALL 01BC9780, continuation 03869813 stores RAX to 0BF1FB20
DEPTH_SITE = 0x03869ADA
DEPTH_CUT = "e8710736fe"  # CALL 01BCA250, continuation 03869ADF stores RAX to 0BF1FB68
CUTS = {SITE: (CUT, 0x01BC9780, True), DEPTH_SITE: (DEPTH_CUT, 0x01BCA250, False)}
# Context that proves the call site (all byte-checked in ELF, baseline and r17 PE).
ANCHORS = {
    0x038697C6: "4883c420c5f810058e432406",  # after the G4 keyed call 038697C1 (its window is G4's)
    0x038697E3: "488905f6626b0848894dc4c5",  # root store 0BF1FAE0
    0x038697D2: "488b1547636b0848b9000000",  # RDX = prior [0BF1FB20]
    0x038697FA: "4885c00f84ae040000488b78",  # null root -> INT41 at 03869CB1
    0x03869803: "488b78084c8d75b04c89f6e8",  # RDI = [root+8], RSI = request
    0x03869826: "488905f3626b08",  # store of the stock alias (cell 0BF1FB20)
    0x03869510: "554889e5",
    0x064D69D0: "e83b2b39fd",
    0x09AADB60: "02000000000000000100000000000000",  # request words (2,0,1,0)
    # Depth cut context: G4 keyed call 03869AA4 (its window is G4's) is followed by
    # the request build, the prior load and the RDI load from the root wrapper.
    0x03869AA9: "4883c420",
    0x03869AAD: "41bfff0f0000",  # r15d = 0xFFF
    0x03869AB3: "4d892e",  # request qword 0
    0x03869AB6: "48890583606b08",  # root store 0BF1FB40
    0x03869ABD: "488b15a4606b08",  # RDX = prior [0BF1FB68]
    0x03869AC4: "4c89f6",  # RSI = request
    0x03869AC7: "45897e08",  # request +8 = 0xFFF (layer count)
    0x03869ACB: "6641c7460c0001",  # request +0xC..0xD = 0x0100
    0x03869AD2: "4588660e",  # request +0xE = 1
    0x03869AD6: "488b7808",  # RDI = [root+8]
}
# Whole-ELF rip-relative scan (see test): the alias cell has exactly four
# references, none an operational reader.
ALIAS_REFS = (0x038697D2, 0x03869826, 0x064E066B, 0x064E06EB)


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
        t.rel('488d05', _pe(0x064D69D5))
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
