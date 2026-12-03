"""Planner inline registry probes for ``trailmap`` / ``trailmapCompute`` (ELF VAs).

``0637DDB0`` (the trail-map planner, ``<- 064D740A``) probes the effect-name set ``E3F2000``
twice *inline* (no call into ``RequireRetailRegisteredShaderEffect 03948FC0``)::

    0637E332..0637E3B8   key A0062D75 'trailmap'         -> rdx = [E67DAC0] + offset | 0
    0637E3B8  mov [0B422E10], rdx                         ; trailmap render-family cell
    0637E3BF..0637E438   key CF1931CA 'trailmapCompute'  -> rax = [E67DAC0] + offset | 0
    0637E43F  mov [0B422E18], rax                         ; trailmapCompute cell

The native FXDB path never fills ``E3F2000`` and a 32-bit relative offset could not hold a
host object anyway, so both probes miss and publish null; ``0637E459`` then dereferences
``trailmap+0xCF8`` unconditionally (``[0B422E10]`` is ``r14``).  The effect-registry miss
owner cannot see these probes.

Two checked detours at the merge points (the stores themselves, 7 bytes each)::

    0637E3B8  48 89 15 <d32>     mov [rip+d32], rdx
    0637E43F  48 89 05 <d32>     mov [rip+d32], rax

Each thunk replays the stock store untouched when the probe hit (register non-zero) or when
``RetailFxdbCompletionReady (E3F2030) != 1``.  Otherwise it calls
``skylinevice_effect_params_inline_lookup(image, which)``; a non-zero result (the CPU effect
object ``retain_effect`` builds, with ``effect+0`` populated) replaces the null in the stored
register, zero replays the stock null.  The stores are the only instructions replaced; no
guest memory is written by the thunks.  Do not install together with the diagnostic
``attach_ps5_survey_r14_1b`` (its window byte-checks ``0637E43F``).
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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_effect_params_inline_lookup",)

READY = 0x0E3F2030  # RetailFxdbCompletionReady

# (site, stock bytes, `which` argument, register tested/replaced, saved-slot opcode)
PROBES = (
    (0x0637E3B8, "488915514a0a05", 0, "4885d2", "49894330"),  # mov [0B422E10], rdx
    (0x0637E43F, "488905d2490a05", 1, "4885c0", "49894340"),  # mov [0B422E18], rax
)

# Whole-instruction context: both probes, the merge points, the literal and the call.
ANCHORS = (
    (0x0637E332, "8b0dc83c0708"),   # mov ecx, [E3F2000]
    (0x0637E3B6, "31d2"),           # xor edx, edx   (trailmap miss)
    (0x0637E3BF, "85c9"),           # test ecx, ecx
    (0x0637E436, "31c0"),           # xor eax, eax   (trailmapCompute miss)
    (0x0637E438, "488d3d53578d03"),  # lea rdi, ['trailmaprender']
    (0x0637E446, "e8e5a95cfd"),     # call 03948E30
    (0x0637E452, "4889055f8ca606"),  # mov [0CDE70B8], rax   (wrapper)
)
WINDOWS = tuple((site, stock) for site, stock, *_ in PROBES) + ANCHORS


def install_effect_params(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Checked merge-point detours; zero from the Rust owner replays the stock store."""
    for elf, stock in WINDOWS:
        raw = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected effect params bytes at ELF {elf:#010x}")
    lookup = export_iat_rva(EXPORTS[0])
    fragment = bytearray()
    patches = []
    for site, stock, which, test, saved in PROBES:
        base = scene_code_rva + len(scene_code) + len(fragment)
        t = _Thunk(base, _pe(site), stock, {"lookup": lookup})
        t.emit(test)            # test rdx,rdx | test rax,rax  (stock probe hit?)
        t.rel("0f85", "stock")  # non-zero: the stock registry owns the answer
        t.rel("488d05", _pe(READY))  # lea rax,[RetailFxdbCompletionReady]
        t.emit("803801")        # cmp byte [rax], 1
        t.rel("0f85", "stock")  # FXDB completion not ready: the stock null stands
        t.image()               # rdi = image base
        t.emit("be" + which.to_bytes(4, "little").hex())  # mov esi, which
        t.call("lookup")
        t.emit("4885c0")
        t.rel("0f84", "stock")  # 0: stock null
        t.emit("4c8b9c2400020000" + saved)  # mov r11,[rsp+200h] ; mov [r11+slot], rax
        t.restore()
        t.replay(disp_offset=3, rip_end=7)
        t.at("stock")
        t.restore()
        t.replay(disp_offset=3, rip_end=7)
        fragment.extend(t.finish())
        patches.append((_pe(site), stock, base))
    for site, stock, base in patches:
        app_retarget(site, stock, base, b"\xe9")
    scene_code.extend(fragment)
