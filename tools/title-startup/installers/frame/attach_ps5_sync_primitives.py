"""One owner of 0158DA20. The native arm requires a one-shot engine admission."""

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
"""Native synchronisation owner call sites (round 21 p9, handoff-r21-p9.md).

Each window is the 5-byte `call rel32` into an AGC synchronisation import. The
thunk passes (image, saved-register frame, kind, site VA) to one export,
`skylinevice_sync_site`. Status: 0 replays the stock call, 1 the native owner
handled it (RAX already in the saved frame), anything else the focused UD2.

Install AFTER install_reader_deferred: it byte-checks 00023127.
r22-p4 adds the ACB sites 00253BA5/00253BC0 and the four observed ACB waits.
r23-p3 appends the rest of the ACB stream and the 0634E710 encoder entry
(attach_ps5_acb_sites.py).
Not installed (see handoff): 0318CA69 (already guarded by another installer),
01A1ABCF (a local call, not an import), 000B4911/08BC0FF7 (console-encoded spans stay behind the
command-recorder guard), 00001F76 (owned by row180_drain).
"""

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_sync_site",)

K_ACQUIRE, K_EVENT, K_RELEASE, K_WAIT_REG_MEM, K_WAIT_SAFE = 1, 2, 3, 4, 5
K_STALL, K_SET_ENGINE, K_EOP_ADDRESS, K_EOP_DATA = 6, 7, 8, 9
# r22-p4: async-compute twins; native only once the ACB stream itself is lowered
# (sv_frame::startup_sync_contexts::acb_native), stock replay until then.
K_ACB_EVENT, K_ACB_ACQUIRE, K_ACB_WAIT_REG_MEM = 10, 11, 12

# (ELF VA, stock bytes, kind, ELF VA of the import stub it calls)
SITES = (
    (sym("ReaderDeferredAnchorsAnchor26"), "e8445ff408", K_ACQUIRE, sym("SyncPrimitivesSitesSite10")),
    (sym("SyncPrimitivesSitesAnchor3"), "e8e15af408", K_ACQUIRE, sym("SyncPrimitivesSitesSite10")),
    (sym("SyncPrimitivesSitesAnchor5"), "e81277f308", K_ACQUIRE, sym("SyncPrimitivesSitesSite10")),
    (sym("call_sceAgcDcbAcquireMem_19893ad"), "e8befc5d07", K_ACQUIRE, sym("SyncPrimitivesSitesSite10")),
    (sym("SyncPrimitivesSitesAnchor9"), "e8b4dd5407", K_ACQUIRE, sym("SyncPrimitivesSitesSite10")),
    (sym("call_sceAgcDcbEventWrite_22f50"), "e81b62f408", K_EVENT, sym("SyncPrimitivesSitesSite12")),
    (sym("SyncPrimitivesSitesAnchor13"), "e8d861f408", K_EVENT, sym("SyncPrimitivesSitesSite12")),
    (sym("call_sceAgcCbReleaseMem_22fd5"), "e8665ff408", K_RELEASE, sym("SyncPrimitivesSitesSite16")),
    (sym("SyncPrimitivesSitesAnchor17"), "e8205cf408", K_RELEASE, sym("SyncPrimitivesSitesSite16")),
    (sym("SyncPrimitivesSitesAnchor19"), "e8c23fd108", K_RELEASE, sym("SyncPrimitivesSitesSite16")),
    (sym("call_sceAgcCbReleaseMem_19892a0"), "e89bfc5d07", K_RELEASE, sym("SyncPrimitivesSitesSite16")),
    (sym("SyncPrimitivesSitesAnchor23"), "e81872a400", K_RELEASE, sym("SyncPrimitivesSitesSite16")),
    (sym("SyncPrimitivesSitesAnchor25"), "e86871a400", K_RELEASE, sym("SyncPrimitivesSitesSite16")),
    (sym("call_sceAgcDcbWaitRegMem_22ffd"), "e8de61f408", K_WAIT_REG_MEM, sym("SyncPrimitivesSitesSite28")),
    (sym("SyncPrimitivesSitesAnchor29"), "e8985ef408", K_WAIT_REG_MEM, sym("SyncPrimitivesSitesSite28")),
    (sym("call_sceAgcDcbWaitUntilSafeForRendering_22f2f"), "e8cc62f408", K_WAIT_SAFE, sym("SyncPrimitivesSitesSite32")),
    (sym("SyncPrimitivesSitesAnchor33"), "e8ec51f408", K_STALL, sym("SyncPrimitivesSitesSite34")),
    (sym("SyncPrimitivesSitesAnchor35"), "e84257f408", K_SET_ENGINE, sym("SyncPrimitivesSitesSite36")),
    (sym("SyncPrimitivesSitesAnchor37"), "e80247eb08", K_EOP_ADDRESS, sym("SyncPrimitivesSitesSite38")),
    (sym("SyncPrimitivesSitesAnchor39"), "e80747eb08", K_EOP_DATA, sym("SyncPrimitivesSitesSite40")),
    # r22-p4: ACB sync inside 00253390 (scheduled-compute flush, called from 00B76890).
    (sym("call_sceAgcAcbEventWrite_253ba5"), "e82654d108", K_ACB_EVENT, sym("AcbSitesAcbImportsSite2")),
    (sym("call_sceAgcAcbAcquireMem_253bc0"), "e8db53d108", K_ACB_ACQUIRE, sym("AcbSitesAcbImportsSite3")),
    # r22-p4: ACB waits on the CPU/async-compute job labels (ref 0x1160/0x1161 in the x1 stall).
    (sym("call_sceAgcAcbWaitRegMem_265d2c"), "e8cf32d008", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("call_sceAgcAcbWaitRegMem_24a01ba"), "e8418eac06", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("call_sceAgcAcbWaitRegMem_315f053"), "e8a89fe005", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
    (sym("call_sceAgcAcbWaitRegMem_32366e1"), "e81a29d305", K_ACB_WAIT_REG_MEM, sym("AcbSitesAcbImportsSite4")),
)


def emit_site(base, site, iat):
    elf, original, kind, _ = site
    t = _Thunk(base, _pe(elf), original, {"sync": iat})
    t.emit("488bb42400020000")  # RSI = saved register frame (stack args intact)
    t.image()  # RDI = image
    t.emit("ba" + kind.to_bytes(4, "little").hex())  # EDX = kind
    t.emit("b9" + elf.to_bytes(4, "little").hex())  # ECX = site
    t.call("sync")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f82", "stock")
    t.restore()
    t.resume()  # native: continue after the call, RAX from the saved frame
    t.at("stock")
    t.restore()
    t.replay(1, 5)
    return t.finish()


def install_sync_primitives(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    from installers.frame import attach_ps5_acb_sites as acb  # r23-p3

    acb.check_acb_sites(read_bytes)
    for elf, original, _, _ in SITES:
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected sync call-site bytes at ELF {elf:#x}")
    iat = export_iat_rva(EXPORTS[0])
    for site in SITES:
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_site(base, site, iat))
        app_retarget(_pe(site[0]), site[1], base, b"\xe9")
    # r23-p3: the rest of the ACB stream and the scheduled-dispatch encoder entry.
    for site in acb.ACB_SITES:
        base = scene_code_rva + len(scene_code)
        scene_code.extend(emit_site(base, site, iat))
        app_retarget(_pe(site[0]), site[1], base, b"\xe9")
    base = scene_code_rva + len(scene_code)
    scene_code.extend(acb.emit_encoder_entry(base, iat))
    app_retarget(_pe(acb.ENCODER_ENTRY), acb.ENCODER_PROLOGUE, base, b"\xe9")
