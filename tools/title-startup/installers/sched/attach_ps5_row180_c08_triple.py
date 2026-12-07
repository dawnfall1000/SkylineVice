"""Row-180 C08 dynamic typed-buffer triple (`0B3F4630`): native root records and raw views (ELF VAs).

Evidence: target/handoff-row180-c08-triple.md, re-derived by test_ps5_row180_c08_triple.py.
Owner: arena-host/src/startup_row180_c08_triple.rs (export `skylinevice_row180_c08_triple_publish`).

Two thunks, everything else is check-only:

* PUBLISH at `0632950E` (the `ja 06326425` after `cmp [0B3F4638],1FFFh`, the join where the builder's creation path
  and the already-built path meet; 6-byte window outside the `row180_tail` anchor `063294F8..06329509`). The thunk
  loads the shell from `[0B3F4630]` (stored at `063294CA` before the C08 `call 025D3360`). G5 admitted the three roots, so
  the freshly built stock shell holds null roots/views; the owner publishes three engine-allocated root records and three
  raw views (stock `0135DB40`, claimed through the root resolver) and returns 0 (skipped: stock continues, e.g. the
  already-built path or G5 declined), 1 (published) or 2 (stop: focused `ud2`). Flags (saved/restored by the thunk) reach
  the replayed `ja`, which is re-emitted position-independent; execution continues exactly as stock.
* LOCK GUARD at `0325DF12` (`call 133CA50` in 3256CB0): the stock lock tail-jumps into `0133D230`, which dereferences the
  selected root at `0133D256` *before* the later `0325DF1F` read. With any of the three roots null (G5 declined or its
  native allocation failed, i.e. the original null-root failure) it takes a focused `ud2` instead of the AV inside the
  shared mapper; otherwise the stock call is replayed. The guard window is disjoint from the `attach_ps5_row180_c08_readers`
  guards (`0325DF1F`, `063324DF`), which stay as the second line.

Install AFTER `install_row180_ph_g5` and `install_row180_c08_readers`.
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

_PUBLISH = b"skylinevice_row180_c08_triple_publish"
EXPORTS = (_PUBLISH,)

# (ELF VA, stock bytes)
PUBLISH_SITE = (sym("Row180C08TriplePublishSiteAnchor3"), "0f8711cfffff")  # ja 06326425 (flags of the preceding cmp are preserved)
LOCK_SITE = (sym("Row180C08TripleLockSiteAnchor4"), "e839eb0dfe")
LOCK_TARGET = sym("LockRetailDynamicRingSlotForCpu")
SHELL_CELL = sym("Row180C08TripleShellCell")
CHECKS = (
    (sym("Row180C08TripleChecksAnchor8"), "4889055fb10c05"),  # mov [0B3F4630],rax: the shell global is stored before the call
    (sym("Row180C08ReadersTripleCallAnchor22"), "e8639e2afc4883c4204d89e6813d2ab10c"),  # call 025D3360 ; add rsp,20h ; mov r14,r12 ; cmp [0B3F4638],... (row180_tail anchor, stays stock)
    (sym("Row180C08TripleChecksAnchor10"), "813d2ab10c05ff1f0000"),  # cmp dword [0B3F4638],1FFFh (flags for the replayed ja)
    (sym("Row180C08TripleChecksAnchor11"), "84c00f843a100000"),  # test al,al ; je 0325EF59 (lock failure path, unchanged)
    (sym("Row180C08ReadersGuardsAnchor26"), None),  # owned by attach_ps5_row180_c08_readers (guard JMP or stock bytes)
)
TRIPLE_CUTS = {
    sym("Row189ResourcesRoot"): "e8a5240000",
    sym("Row189ResourcesRoot2"): "e873240000",
    sym("Row189ResourcesRoot3"): "e848240000",
}


def _check(read_instructions, elf, raw, what):
    expected = bytes.fromhex(raw)
    if read_instructions(_pe(elf), len(expected)) != expected:
        raise ValueError(f"Unexpected C08 triple {what} bytes at ELF {elf:#010x}")


def publish_thunk(base, iat):
    elf, original = PUBLISH_SITE
    t = _Thunk(base, _pe(elf), original, {"publish": iat})
    t.rel("488b35", _pe(SHELL_CELL))  # rsi = [0B3F4630] (the shell stored at 063294CA)
    t.image()  # rdi = image base
    t.call("publish")
    t.emit("83f801")  # status > 1: stop
    t.rel("0f87", "reject")
    t.restore()
    t.replay(2, 6)  # `ja` re-emitted relative to the thunk, rejoin at site+6 on fallthrough
    return t.finish()


def lock_thunk(base):
    elf, original = LOCK_SITE
    t = _Thunk(base, _pe(elf), original, {})
    # r14 = shell (3256CB0 holds [0B3F4630] there): the lock reads [shell+rdx*8] for slots 0..2.
    t.emit("49833e00")  # cmp qword [r14],0
    t.rel("0f84", "reject")
    t.emit("49837e0800")  # cmp qword [r14+8],0
    t.rel("0f84", "reject")
    t.emit("49837e1000")  # cmp qword [r14+10h],0
    t.rel("0f84", "reject")
    t.restore()
    t.rel("e8", _pe(LOCK_TARGET))  # the stock call, the callee returns to the thunk
    t.resume()
    return t.finish()


def install_row180_c08_triple(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for elf, raw in (PUBLISH_SITE, LOCK_SITE) + tuple(c for c in CHECKS if c[1]):
        _check(read_instructions, elf, raw, "window")
    for elf, raw in TRIPLE_CUTS.items():
        got = read_instructions(_pe(elf), 5)
        # stock call, or the 5-byte JMP that G5 / row 189 replaced it with
        if got != bytes.fromhex(raw) and got[:1] != b"\xe9":
            raise ValueError(f"Unexpected C08 triple cut bytes at ELF {elf:#010x}")
    guard = read_instructions(_pe(sym("Row180C08ReadersGuardsAnchor26")), 7)
    if guard != bytes.fromhex("498b060fb7480c") and guard[:1] != b"\xe9":
        raise ValueError("Unexpected C08 triple read window at ELF 0x0325DF1F")
    iat = export_iat_rva(_PUBLISH)
    code, patches = bytearray(), []
    for (elf, original), build in ((PUBLISH_SITE, lambda b: publish_thunk(b, iat)), (LOCK_SITE, lock_thunk)):
        base = scene_code_rva + len(scene_code) + len(code)
        code.extend(build(base))
        patches.append((_pe(elf), original, base, b"\xe9"))
    sites = sorted((s, len(bytes.fromhex(o))) for s, o, *_ in patches)
    for (a, size), (b, _) in zip(sites, sites[1:]):
        if a + size > b:
            raise ValueError("Overlapping C08 triple detours")
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
