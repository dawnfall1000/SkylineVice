"""Preflight and integration record for the native SR ray-tracing passes.

This installer emits NO PE patch of its own. The SR frame cut at ELF 06334519 and
the eight SR recipe calls are owned by attach_ps5_row180_sr_tracing.py; the
native tracer is reached from that module's Rust gate
(skylinevice_row180_sr_denoise_upscale_frame_gate) through
startup_rt_trace::skylinevice_rt_trace_admit, a plain Rust call. What this module
adds is a byte-check of every engine recorder entry the tracer replaces, so the
integrator learns immediately when the retail image does not match the analysed
ELF (SHA-256 8864ed04...a679a).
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
from installers.sched.attach_ps5_row188_189 import _pe

EXPORTS = (b'skylinevice_rt_trace_admit',)

# ELF VA -> first 16 bytes of each SR recorder (prologue; evidence in handoff).
RECORDER_WINDOWS = {
    sym("RtTraceRecorderWindowsSite1"): bytes.fromhex('554889e54157415641554154534883ec'),
    sym("RtTraceRecorderWindowsSite2"): bytes.fromhex('554889e5415741564154534883ec104c'),
    sym("RtTraceRecorderWindowsSite3"): bytes.fromhex('554889e54157415641554154534883ec'),
    sym("RtTraceRecorderWindowsSite4"): bytes.fromhex('554889e5415741564154534883ec704c'),
    sym("RtTraceRecorderWindowsSite5"): bytes.fromhex('554889e54157415641554154534883ec'),
    sym("RtTraceRecorderWindowsSite6"): bytes.fromhex('554889e54157415641554154534881ec'),
    sym("RtTraceRecorderWindowsSite7"): bytes.fromhex('554889e54157415641554154534883ec'),
    sym("RtTraceRecorderWindowsSite8"): bytes.fromhex('554889e54157415641554154534881ec'),
}
# SR frame-gate window owned by attach_ps5_row180_sr_tracing.py (read-only here).
GATE_ANCHOR = {sym("Row180SrTracingAnchorsSite4"): bytes.fromhex('488bb0700c0000e8c46264fb')}
WINDOWS = {**RECORDER_WINDOWS, **GATE_ANCHOR}


def install_rt_trace(scene, scene_rva, export, retarget, read):
    """Byte-check only; `scene`, `export` and `retarget` are deliberately unused."""
    for site, raw in WINDOWS.items():
        got = read(_pe(site), len(raw))
        if got != raw:
            raise ValueError(f'Unexpected SR recorder bytes at ELF {site:#010x}: {got.hex()}')
