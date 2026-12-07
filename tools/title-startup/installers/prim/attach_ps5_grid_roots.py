"""Destroy hook for natively published 025D58D0 grid roots (``startup_prim_grid_roots``).

The producer itself is the shared typed-grid entry thunk at 025D58D0
(``attach_ps5_prim_typedgrid``; result 3 returns the new record in RAX). This
installer only adds the retirement edge: the root's default destroy
``002F0BE0`` (typed-grid vtable slot 1) calls the export first, which drops
the registry lease of an exact native root and always returns 0 so the stock
destructor continues unchanged. The same export is reached from the shared
base release ``0330C590`` through the seeded-uniform op 1 for a native root
passed as ``prior`` into a stock constructor.
"""

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_grid_root_retire",)
DESTROY = sym("DestroyRetailTypedGridRootDefault")
PROLOGUE = "554889e541574156"  # push rbp; mov rbp,rsp; push r15; push r14


def retire_thunk(base, iat):
    t = _Thunk(base, _pe(DESTROY), PROLOGUE, {"retire": iat})
    t.emit("4889fe")  # RSI = destroyed record (guest RDI) before the image base lands in RDI
    t.image()
    t.call("retire")
    t.restore()
    t.replay()
    return t.finish()


def install_grid_roots(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    expected = bytes.fromhex(PROLOGUE)
    if read_bytes(_pe(DESTROY), len(expected)) != expected:
        raise ValueError(f"Unexpected grid root destroy bytes at ELF {DESTROY:#010x}")
    base = scene_code_rva + len(scene_code)
    scene_code.extend(retire_thunk(base, export_iat_rva(EXPORTS[0])))
    app_retarget(_pe(DESTROY), PROLOGUE, base, b"\xe9")
    return 1
