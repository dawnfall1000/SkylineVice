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
from attach_ps5_row188_189 import _pe

EXPORTS = (b'skylinevice_rt_trace_admit',)

# ELF VA -> first 16 bytes of each SR recorder (prologue; evidence in handoff).
RECORDER_WINDOWS = {
    0x0632D750: bytes.fromhex('554889e54157415641554154534883ec'),
    0x0632EAF0: bytes.fromhex('554889e5415741564154534883ec104c'),
    0x0632F110: bytes.fromhex('554889e54157415641554154534883ec'),
    0x06332F60: bytes.fromhex('554889e5415741564154534883ec704c'),
    0x06335980: bytes.fromhex('554889e54157415641554154534883ec'),
    0x063374A0: bytes.fromhex('554889e54157415641554154534881ec'),
    0x00921860: bytes.fromhex('554889e54157415641554154534883ec'),
    0x06333430: bytes.fromhex('554889e54157415641554154534881ec'),
}
# SR frame-gate window owned by attach_ps5_row180_sr_tracing.py (read-only here).
GATE_ANCHOR = {0x06334520: bytes.fromhex('488bb0700c0000e8c46264fb')}
WINDOWS = {**RECORDER_WINDOWS, **GATE_ANCHOR}


def install_rt_trace(scene, scene_rva, export, retarget, read):
    """Byte-check only; `scene`, `export` and `retarget` are deliberately unused."""
    for site, raw in WINDOWS.items():
        got = read(_pe(site), len(raw))
        if got != raw:
            raise ValueError(f'Unexpected SR recorder bytes at ELF {site:#010x}: {got.hex()}')
