"""Row 181 river/water tile owner (publish + upload lowering + alias-bind guards).

Five checked windows, none inside 062C5FB0 or a shared texture entry, none inside a window of
attach_ps5_row181_rest.py:
  04192787 (10) after each `call 062C5FB0` of the 32-iteration river loop: publish tile
           (status 0 replays `mov rax,[rbx]; add r13,290h`, nonzero -> UD2).
  069A0199 (8)  teardown loop head: retire tile r14 (alias then root) before stock CPU teardown.
  0135512E (10) `mov rdx,[rax+18h]; mov rax,[rdi]; call [rax+30h]` = CPU->console tile copy
           (03CF2A40): status 1 = captured natively (stock call skipped, resume at 01355138),
           0 = replay stock, else UD2.
  0021D0A8 (7, RIP-relative) / 013556F9 (8): loads of the alias slot [table+0x280] that feed the
           console bind vcalls: status 0 replays, nonzero (native river tiles exist) -> UD2.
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

EXPORTS = (b'skylinevice_row181_river',)
# (site, stock bytes, operation, rip displacement offset or None)
WINDOWS = (
    (0x4192787, '488b034981c590020000', 0, None),
    (0x69A0199, '488b9c0880020000', 1, None),
    (0x135512e, '488b5018488b07ff5030', 2, None),
    (0x21d0a8, '488b05f9d5cf0b', 3, 3),
    (0x13556f9, '4a8bb43880020000', 3, None),
)
# Neighbouring instructions that must be stock for the windows to mean what they claim.
ANCHORS = {
    0x419275c: '4889dfbe32000000ba40000000b94000000041b901000000488983a8fdffff4531c044892424e829381302',
    0x4192791: '488b4008488943104981fd00520000',
    0x41926f9: 'e8620d30fd',                    # call 01493460 (owner A398EF0)
    0x419271c: 'ff5040',                        # call [rax+40h] -> 03CF2A30
    0x69a018b: '488b0516a557054969ce90020000',  # table load, imul rcx,r14,290h
    0x1355125: '488d1452488b74d108',            # lea rdx,[rdx+rdx*2]; mov rsi,[rcx+rdx*8+8] (CPU source)
    0x1355138: '488b0d6955bc0a',                # resume point after the skipped call
    0x13550e5: '488bbde86ffeff',
    0x62c60c4: 'e8c7455afd',                    # call 0386A690 (CreateKeyedRenderTargetAndView)
    0x62c6102: 'e8793690fb',                    # call 01BC9780 (ConstructTextureViewOfExistingBacking)
}


def install_row181_river(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    base = scene_code_rva + len(scene_code)
    fragment = bytearray()
    pending = []
    iats = {'op': export_iat_rva(EXPORTS[0])}

    def check(site, h):
        want = bytes.fromhex(h)
        if read_bytes(_pe(site), len(want)) != want:
            raise ValueError(f'row181 river unexpected bytes at ELF {site:08x}')

    for site, h in ANCHORS.items():
        check(site, h)
    for site, h, op, rip in WINDOWS:
        check(site, h)
        at = base + len(fragment)
        t = _Thunk(at, _pe(site), h, iats)
        t.image()                                   # RDI = image base
        if op == 0:
            t.emit('4889da4c89e9')                  # RDX=RBX cell, RCX=R13 offset
        elif op == 1:
            t.emit('4c89f2')                        # RDX=R14 tile ordinal
        elif op == 2:
            t.emit('4889f14889c2')                  # RCX=RSI CPU source, RDX=RAX backing
        else:
            t.emit('31d231c9')                      # guard: no arguments
        t.emit(b'\xbe' + struct.pack('<I', op))     # ESI = operation
        t.call('op')
        if op == 2:
            t.emit('83f801')
            t.rel('0f84', 'handled')                # 1 = handled natively
            t.emit('85c0')
            t.rel('0f85', 'reject')
            t.restore()
            t.replay()
            t.at('handled')
            t.restore()
            t.resume()                              # skip the stock call
        else:
            t.emit('85c0')
            t.rel('0f85', 'reject')                 # any nonzero status -> UD2
            t.restore()
            if rip is not None:
                t.replay(rip, len(bytes.fromhex(h)))
            else:
                t.replay()
        fragment.extend(t.finish())
        pending.append((_pe(site), h, at, b'\xe9'))
    for p in pending:
        app_retarget(*p)
    scene_code.extend(fragment)
