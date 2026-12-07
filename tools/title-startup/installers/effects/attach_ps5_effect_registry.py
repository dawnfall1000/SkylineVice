"""General native owner for the effect-name registry miss (ELF VAs).

``RequireRetailRegisteredShaderEffect`` (``03948FC0``, 197 direct callers) probes the
effect-name set ``E3F2000`` (key = ``EBX`` = FXDB name hash).  On a miss with
``RetailFxdbCompletionReady (E3F2030) == 1`` it formats "You must register '%s'" and
executes ``INT 41h`` at ``039491FE``.  The native FXDB path never fills that set.

One checked detour at the first instruction after the ready check::

    039491DA  mov r14, rdi ; lea rcx, [rbp-130h]        (10 bytes, no rip-relative)

The thunk calls ``skylinevice_effect_registry_lookup(image, name=RDI, flags=RSI,
key=EBX, guest_return=[RBP+8])``.  A non-zero result is the CPU effect object; the
thunk returns it exactly the way the stock load-on-miss route does: ``RAX`` = object
and a jump to ``03949243`` (stock TLS scope unwind -> ``0394919B`` epilogue).  Zero
replays the 10 original bytes and resumes at ``039491E4`` (original assertion).

It sits behind everything else: per-callsite arms patch the callers and never get here,
the entry arm (``attach_ps5_row180_next``) returns before the probe, and a stock registry
hit returns before this branch.  It patches no byte any other installer byte-checks, so
install order only matters relative to the TLS rewrite that already owns ``03949243``
(the jump target stays whatever is patched there).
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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_effect_registry_lookup",)

SITE = (sym("EffectRegistrySiteAnchor2"), "4989fe" "488d8dd0feffff")  # mov r14,rdi ; lea rcx,[rbp-130h]
UNWIND = sym("EffectRegistryUnwind")  # stock epilogue after the load-on-miss store (RAX = effect)

# Whole-instruction context proving the branch this site belongs to.
ANCHORS = (
    (sym("EffectRegistryAnchorsAnchor3"), "803d588eaa0a01" "752c"),  # cmp [RetailFxdbCompletionReady],1 ; jnz 03949206
    (sym("EffectRegistryAnchorsAnchor4"), "488d05ac133106"),         # lea rax,[aYouMustRegiste]
    (sym("RequireRetailRegisteredShaderEffect"), None),                      # entry may already be a JMP (row180_next); not checked
)
CHECKED = tuple(a for a in ANCHORS if a[1] is not None)


def install_effect_registry(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Checked miss-branch detour; zero from the Rust owner replays the stock assertion."""
    for elf, stock in (SITE, *CHECKED):
        raw = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected effect registry bytes at ELF {elf:#010x}")
    elf, stock = SITE
    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(elf), stock, {"lookup": export_iat_rva(EXPORTS[0])})
    # Guest registers are still live here (RDI=name, RSI=flags, EBX=key, RBP=frame).
    t.emit("4c8b4508")  # mov r8,[rbp+8]   guest return word
    t.emit("89d9")      # mov ecx,ebx      stock registry key
    t.emit("4889f2")    # mov rdx,rsi      flags
    t.emit("4889fe")    # mov rsi,rdi      name
    t.image()           # rdi = image base
    t.call("lookup")
    t.emit("4885c0")
    t.rel("0f84", "stock")  # 0: replay the original assertion path
    t.keep_result()         # saved RAX = CPU effect object
    t.restore()
    t.rel("e9", _pe(UNWIND))
    t.at("stock")
    t.restore()
    t.replay()              # the 10 original bytes, then 039491E4
    code = t.finish()
    app_retarget(_pe(elf), stock, base, b"\xe9")
    scene_code.extend(code)
