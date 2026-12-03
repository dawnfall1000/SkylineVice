"""Row 180 weathering FXDB declaration (ELF 0252F350, not the mode-two owner).

On admission a frame-local snapshot supplies the four selector bytes and all
classed lookup returns. Keep the original AX stores and interleaved resource
lookups, and never materialize a guest effect object. The first unported seeded
buffer and the later console pass-table reader are explicit native frontiers.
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

import hashlib
import struct

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_prepare_row180_weathering", b"skylinevice_drop_row180_weathering")
DECLARE = (0x0252F389, "e8329c4101")
SECOND = (0x0252F83C, "488b0d7556ec08")
BUFFER = (0x0252F803, "e868fb6e00")
RECIPE = (0x0252F993, "488b051e55ec08")
CALLS = (
    0x0252F3EC, 0x0252F3FF, 0x0252F412, 0x0252F425, 0x0252F438, 0x0252F44B,
    0x0252F45E, 0x0252F471, 0x0252F484, 0x0252F497, 0x0252F4AD, 0x0252F4C3,
    0x0252F4D9, 0x0252F4EF, 0x0252F505, 0x0252F51B, 0x0252F531, 0x0252F547,
    0x0252F55D, 0x0252F573, 0x0252F589, 0x0252F59C, 0x0252F5AF, 0x0252F5F5,
    0x0252F619, 0x0252F64E, 0x0252F672, 0x0252F696, 0x0252F6BA, 0x0252F6CD,
    0x0252F6E0, 0x0252F7A5, 0x0252F8A4, 0x0252F8BA, 0x0252F8D0, 0x0252F8E6,
    0x0252F8F9, 0x0252F90F, 0x0252F925, 0x0252F938, 0x0252FACD, 0x0252FAE0,
)
SEMANTIC = 0x0299ADE0
SEM_WINDOWS = tuple((va, (b'\xe8' + struct.pack('<i', SEMANTIC - va - 5)).hex()) for va in CALLS)
WINDOWS = (DECLARE, SECOND, BUFFER, RECIPE, *SEM_WINDOWS)
ANCHORS = (
    (0x09C59639, '77656174686572696e6700'),
    (0x064D68BD, 'e88e8a05fc'),
)
_BODY = (0x0252F350, 0x0252FC29, 'c598496ab27acc141944cac12194f842fb57dcf36d7b6424bf4ede9e021b62ae')


def install_row180_weathering(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for va, hex_bytes in (*WINDOWS, *ANCHORS):
        expected = bytes.fromhex(hex_bytes)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f'Unexpected row 180 weathering window at ELF {va:#x}')
    lo, hi, digest = _BODY
    if hashlib.sha256(read_bytes(_pe(lo), hi - lo)).hexdigest() != digest:
        raise ValueError(f'Unexpected row 180 weathering body at ELF {lo:#x}')
    iats = dict(zip(('prepare', 'drop'), map(export_iat_rva, EXPORTS), strict=True))
    fragment, patches = bytearray(), []

    def begin(spec, saved=True):
        va, raw = spec
        base = scene_code_rva + len(scene_code) + len(fragment)
        patches.append((_pe(va), raw, base, b'\xe9'))
        t = _Thunk(base, _pe(va), raw, iats)
        if not saved:
            t.code.clear()
        return t

    def stock_call(t, site):
        s = _StockCall(t.base + len(t.code))
        s.stock_call(site, t.original)
        t.emit(s.code)

    t = begin(DECLARE)
    t.emit('4889f24889fe488b4d08')  # RDX=flags, RSI=name, RCX=parent return
    t.image()
    t.call('prepare')
    t.emit('488943704885c0')  # lane-local [rbx+70] = snapshot, including zero on refusal
    t.rel('0f84', 'stock')
    t.restore()
    t.emit('488b43708a10')  # selector 0 in DL
    t.rel('8815', _pe(0x0B3F4EC0))
    t.emit('8a5001')  # selector 1; stock 0252F3E3 stores DL
    t.resume(0x0252F3DC)
    t.at('stock')
    t.restore()
    stock_call(t, DECLARE[0])
    fragment.extend(t.finish())

    t = begin(SECOND, saved=False)
    t.emit('9c48837b7000')  # pushfq; cmp qword [rbx+70],0
    t.rel('0f84', 'stock')
    t.emit('9d')
    t.rel('668905', _pe(0x0B3F55DC))  # replay original state ID publication from AX
    t.emit('4189c6488b43708a5002')   # replay mov r14d,eax; DL=selector 2
    t.rel('8815', _pe(0x0B3F54B8))
    t.emit('8a5003')  # selector 3; stock 0252F89B stores DL
    t.resume(0x0252F894)
    t.at('stock')
    t.emit('9d')
    t.replay(3, 7)
    fragment.extend(t.finish())

    def drop(t):
        t.emit('488b7b7048c7437000000000')  # give up ownership before destroying it
        t.call('drop')

    for spec in (BUFFER, RECIPE):
        t = begin(spec)
        t.emit('48837b7000')
        t.rel('0f84', 'stock')
        drop(t)
        t.rel('e9', 'reject')
        t.at('stock')
        t.restore()
        if spec == BUFFER:
            stock_call(t, spec[0])
        else:
            t.replay(3, 7)
        fragment.extend(t.finish())

    for index, spec in enumerate(SEM_WINDOWS):
        last = index == len(SEM_WINDOWS) - 1
        t = begin(spec, saved=last)
        if not last:
            t.emit('9c50')  # preserve incoming flags and stock RAX until admitted
        t.emit('488b43704885c0')
        t.rel('0f84', 'stock')
        t.emit(b'\x0f\xb7\x40' + bytes([4 + 2 * index]))  # movzx eax,word [rax+id]
        if last:
            t.keep_result()
            drop(t)
            t.restore()
        else:
            t.emit('488d6424089d')  # drop spilled RAX without changing flags
        t.resume()
        t.at('stock')
        if last:
            t.restore()
        else:
            t.emit('589d')
        stock_call(t, spec[0])
        fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
