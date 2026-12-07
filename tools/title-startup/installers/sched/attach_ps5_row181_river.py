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
    # CPU-view sites (op 4): the 062C5FB0 calls that create the tiles, the grid memset block
    # that consumes the view, and the 039992A0 record fill.
    0x386f574: 'e8376aa502',                    # call 062C5FB0 (grid, format 0x29)
    0x386f5db: 'e8d069a502',                    # call 062C5FB0 (grid, format 0x10)
    0x386f6dd: '488b3d7c956f08',                # mov rdi,[BF68C60] (first memset target)
    0x386f6ee: 'e83d816f05',                    # call memset 08F67830
    0x386fb0f: '488b4dd0',                      # mov rcx,[rbp-30h] (S3 base)
    0x386fdf5: '488b4dd0',                      # mov rcx,[rbp-30h] (S9 base)
    0x3999415: '498b46084c897310',              # mov rax,[r14+8]; mov [rbx+10h],r14
}
# op 4: the eleven stock CPU-view derivations `data = [[cell]+8]+0x18; [slot] = data`
# (site, stock bytes, setup RDX=cell / RCX=slot). Status 1 = native view written into the slot
# (resume after the window), 0 = replay stock, else UD2.
CPU_VIEWS = (
    (0x386F5AC, '498b06488b4008488b401849894610', '4c89f2' '498d4e10'),
    (0x386F639, '498b86a0000000488b4008488b4018498986b0000000', '498d96a0000000' '498d8eb0000000'),
    (0x386FB13, '488b8138020000488b4008488b401848898148020000', '488d9138020000' '488d8948020000'),
    (0x386FB8B, '4b8b842750020000488b4008488b40184b89842760020000',
     '4b8d942750020000' '4b8d8c2760020000'),
    (0x386FC14, '488b03488b4008488b401848894310', '4889da' '488d4b10'),
    (0x386FC7F, '4b8b442618488b4008488b40184b89442628', '4b8d542618' '4b8d4c2628'),
    (0x386FD00, '4b8b442638488b4008488b40184b89442648', '4b8d542638' '4b8d4c2648'),
    (0x386FD72, '4b8b442650488b4008488b40184b89442660', '4b8d542650' '4b8d4c2660'),
    (0x386FDF9, '488b8160040000488b4008488b401848898170040000', '488d9160040000' '488d8970040000'),
    (0x386FE71, '4b8b842778040000488b4008488b40184b89842788040000',
     '4b8d942778040000' '4b8d8c2788040000'),
    (0x3999473, '488b401848894318', '4889da' '488d4b18'),
)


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
    for site, h, setup in CPU_VIEWS:
        check(site, h)
        at = base + len(fragment)
        t = _Thunk(at, _pe(site), h, iats)
        t.image()                                   # RDI = image base
        t.emit(setup)                               # RDX = cell, RCX = slot (from live registers)
        t.emit(b'\xbe' + struct.pack('<I', 4))      # ESI = op 4
        t.call('op')
        t.emit('83f801')
        t.rel('0f84', 'handled')                    # 1 = native CPU view published
        t.emit('85c0')
        t.rel('0f85', 'reject')
        t.restore()
        t.replay()                                  # 0 = stock derivation
        t.at('handled')
        t.restore()
        t.resume()
        fragment.extend(t.finish())
        pending.append((_pe(site), h, at, b'\xe9'))
    for p in pending:
        app_retarget(*p)
    scene_code.extend(fragment)
