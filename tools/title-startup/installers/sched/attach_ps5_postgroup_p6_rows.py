"""Observe-only scheduler-row retirement cut (arena-host/src/sched/startup_postgroup_p6_rows.rs).

One site, ELF VA (PE RVA = VA + 0x10000):

* 08ABF0A2  ``lock dec dword [rbx+0B0h]`` in the stock scheduler row worker
            08ABEE10: the counted decrement after RetireRetailStartupSchedulerRow
            (08ABF07C). RBX = scheduler, R13 = row (both callee-saved in the
            worker). Phase-3 rows branch around it at 08ABF098, so only counted
            rows reach the cut. The thunk saves the volatile file, calls
            ``skylinevice_postgroup_p6_row_retire(image, 0x08ABF0A2, R13, RBX)``,
            restores it and replays the locked decrement, so ZF for the following
            ``jz 08ABF100`` (last counted row) is the original one.

Read-only anchors prove the surrounding worker is the stock one; the scheduler
worker has no other cut in the integrated PE. Install anywhere in the chain: no
other installer touches 08ABEE10..08ABF1F4 (checked against r17).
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
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORT = b"skylinevice_postgroup_p6_row_retire"
EXPORTS = (EXPORT,)

SITE = sym("PostgroupP6RowsSite")
WINDOW = "f0ff8bb0000000"  # lock dec dword [rbx+0B0h]; no RIP-relative operand

CUTS = ((SITE, WINDOW),)
# (ELF VA, stock bytes): the worker around the cut.
ANCHORS = (
    (sym("PostgroupP6RowsAnchorsAnchor2"), "554889e54157415641"),            # RunRetailStartupSchedulerRowWorker entry
    (sym("PostgroupP6RowsAnchorsAnchor3"), "4c89ee4883e7f041ff5550"),        # mov rsi,r13; and rdi,-16; call [r13+50h]
    (sym("PostgroupP6RowsAnchorsSite4"), "e8"),                            # call RetireRetailStartupSchedulerRow
    (sym("MenuWitnessStartupRowRetire"), "4180bde0000000037409"),          # cmp byte [r13+0E0h],3; jz 08ABF0AB
    (sym("PostgroupP6RowsAnchorsAnchor6"), "7455"),                          # jz 08ABF100 (last counted row)
    (sym("MenuWitnessStartupGroupPendingZero"), "488b03488d0d"),                  # mov rax,[rbx]; lea rcx,nullsub_1
    (sym("PostgroupP6RowsAnchorsSite8"), "e8"),                            # call sceKernelSetEventFlag
)


def build_row_retire(base, iat, site=None):
    site = _pe(SITE) if site is None else site
    t = _Thunk(base, site, WINDOW, {"retire": iat})
    t.image()                                 # RDI = image
    t.emit(b"\xbe" + struct.pack("<I", SITE))  # ESI = ELF VA of the site
    t.emit("4c89ea")                          # RDX = R13 (row)
    t.emit("4889d9")                          # RCX = RBX (scheduler)
    t.call("retire")
    t.restore()
    t.replay()                                # lock dec dword [rbx+0B0h]; rejoin at jz
    return t.finish()


def install_postgroup_p6_rows(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Append the thunk after verifying every window; returns the cut count."""
    for elf, window in (*CUTS, *ANCHORS):
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected post-group P6 row bytes at ELF {elf:#010x}")
    iat = export_iat_rva(EXPORT)
    base = scene_code_rva + len(scene_code)
    fragment = build_row_retire(base, iat)
    app_retarget(_pe(SITE), WINDOW, base, b"\xe9")
    scene_code.extend(fragment)
    return 1
