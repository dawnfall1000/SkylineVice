"""Weathering2 preflight and detached bridge emitter.

The production installer intentionally keeps both incumbent frontiers. The
preview thunks are executable only in the synthetic ABI fixture; do not stage
them into a runnable title until every weathering reader has been lowered or
excluded. In particular a CPU PassReadiness is not a retail pass pointer.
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
import hashlib

from installers.sched.attach_ps5_row180_weathering import (
    ANCHORS as PRIOR_ANCHORS, BUFFER, RECIPE, WINDOWS, _BODY, _StockCall,
    _Thunk, _pe, EXPORTS as PRIOR_EXPORTS, install_row180_weathering,
)

BRIDGES = (b'skylinevice_row180_weathering2_seed', b'skylinevice_row180_weathering2_recipes')
EXPORTS = PRIOR_EXPORTS + BRIDGES
ANCHORS = (
    (sym("Row180Weathering2AnchorsAnchor1"), '488b1dbb5c0a0a'), (sym("Row180Weathering2AnchorsAnchor2"), '488b1dbd5a0a0a'),
    (sym("Row180Weathering2AnchorsAnchor3"), '488b05b5712908'), (sym("Row180Weathering2AnchorsAnchor4"), '488b055c9f0b05'),
    (sym("Row180Weathering2AnchorsAnchor5"), '488b05cf8e0b05'), (sym("Row180Weathering2AnchorsAnchor6"), '488b3dcc8a0b05'),
    (sym("Row180Weathering2AnchorsAnchor7"), '488b05c9850b05'), (sym("Row180Weathering2AnchorsAnchor8"), '488b0517750b05'),
    (sym("Row180Weathering2AnchorsAnchor9"), '488d0deb750b05'), (sym("Row180Weathering2AnchorsAnchor10"), 'e88d23fdfc'),
)


def validate(read):
    for va, hex_bytes in (*WINDOWS, *PRIOR_ANCHORS, *ANCHORS):
        expected = bytes.fromhex(hex_bytes)
        if read(_pe(va), len(expected)) != expected:
            raise ValueError(f'Weathering2 original bytes differ at ELF {va:08X}')
    lo, hi, digest = _BODY
    if hashlib.sha256(read(_pe(lo), hi - lo)).hexdigest() != digest:
        raise ValueError(f'Weathering2 body mismatch at ELF {lo:08X}')


def install_row180_weathering2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Use in place of (never in addition to) install_row180_weathering."""
    validate(read_bytes)
    install_row180_weathering(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes)


def preview_thunk(spec, base, iat):
    """Offline ABI fixture only; not called by install_row180_weathering2."""
    if spec not in (BUFFER, RECIPE):
        raise ValueError('invalid Weathering2 preview cut')
    t = _Thunk(base, _pe(spec[0]), spec[1], {'native': iat})
    t.emit('488b73704885f6')  # RSI = incumbent lane-local snapshot
    t.rel('0f84', 'stock')
    t.emit('488b9424000200004889e9' if spec == BUFFER else '4889da4889e9')
    # Seed: RDX=spill, RCX=RBP. Recipe: RDX=RBX, RCX=RBP.
    t.image()
    t.call('native')
    t.emit('83f801')
    t.rel('0f84', 'native')
    if spec == BUFFER:
        t.emit('83f803')
        t.rel('0f84', 'false')
    t.rel('e9', 'reject')
    if spec == BUFFER:
        t.at('false')
        t.emit('31c0')
        t.keep_result(low_byte=True)
        t.restore()
        t.resume()
    t.at('native')
    if spec == BUFFER:
        t.keep_result(low_byte=True)
    t.restore()
    if spec == RECIPE:
        t.emit('41bf00000000')  # R15D=0 for stock tail scalar writes
        t.resume(sym("Row180Weathering2PreviewThunkSite11"))
    else:
        t.resume()
    t.at('stock')
    t.restore()
    if spec == BUFFER:
        s = _StockCall(t.base + len(t.code))
        s.stock_call(spec[0], t.original)
        t.emit(s.code)
    else:
        t.replay(3, 7)
    return t.finish()
