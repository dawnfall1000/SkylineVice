"""Inline registry probes of the effect-name set ``E3F2000`` (ELF VAs).

r45-l1: a whole-ELF scan of RIP-relative readers of ``E3F2000``/``E3F2008`` finds five
constant-key inline probes; all five are enrolled here (``which`` 0..4).  The other
readers are the registry itself (``039490C1``), the probe ``025D00E0`` (own owner),
the published-effect walks (``0252A58E``, ``0252C970``), the set builder (``03D0B40B..``)
and the loader (``064D46E9``, ``084E4E9E``, ``085490F4``, ``0854A5D0``); none of those
take a literal key.

Water simulation init ``041CC950`` (``0650CC2D -> 041CC8A0 -> 041CC90B``)::

    041CC999..041CCA19  key F26C5B5A 'ShallowWaterSim'  -> rdx = [E67DAC0] + offset | 0
    041CCA1B  mov [0B1775F8], rdx       ; then 041CCA24 movzx ecx, word [rdx+0CF8]
    041CD043..041CD0C7  key 9BE32E94 'WaterSimMgr'      -> rcx = [E67DAC0] + offset | 0
    041CD0C9  mov [r13+446980], rcx     ; then 041CD0D0 movzx edx, word [rcx+0CF8]

Shot trajectory ``03C63306..03C63388`` key 671A1765 'ShotTrajectory' ->
``03C6338A mov [0D51B710], rcx`` then ``03C63391 movzx eax, word [rcx+0CF8]``.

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
register. On a ready native miss, zero traps at the two water producers: their
next stock instructions unconditionally dereference the effect. All other zero
results replay stock. The stores are the only instructions replaced; no guest
memory is written by the thunks. Do not install together with the diagnostic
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


from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_effect_params_inline_lookup",)

READY = sym("RetailFxdbCompletionReady")  # RetailFxdbCompletionReady

# (site, stock bytes, `which` argument, register tested/replaced, saved-slot opcode,
#  RIP-relative store?)  _SAVE slots from the spill pointer: rdx +0x30, rcx +0x38, rax +0x40.
PROBES = (
    (sym("EffectParamsProbesAnchor2"), "488915514a0a05", 0, "4885d2", "49894330", True),   # mov [0B422E10], rdx
    (sym("EffectParamsProbesAnchor3"), "488905d2490a05", 1, "4885c0", "49894340", True),   # mov [0B422E18], rax
    (sym("WaterSim_StoreShallowWaterSimEffect"), "488915d6abfa06", 2, "4885d2", "49894330", True),   # mov [0B1775F8], rdx
    (sym("WaterSim_StoreWaterSimMgrEffect"), "49898d80694400", 3, "4885c9", "49894338", False),  # mov [r13+446980], rcx
    (sym("ShotTrajectory_StoreEffect"), "48890d7f838b09", 4, "4885c9", "49894338", True),   # mov [0D51B710], rcx
)

# Whole-instruction context: both probes, the merge points, the literal and the call.
ANCHORS = (
    (sym("EffectParamsAnchorsAnchor7"), "8b0dc83c0708"),   # mov ecx, [E3F2000]
    (sym("EffectParamsAnchorsAnchor8"), "31d2"),           # xor edx, edx   (trailmap miss)
    (sym("EffectParamsAnchorsAnchor9"), "85c9"),           # test ecx, ecx
    (sym("EffectParamsAnchorsAnchor10"), "31c0"),           # xor eax, eax   (trailmapCompute miss)
    (sym("EffectParamsAnchorsAnchor11"), "488d3d53578d03"),  # lea rdi, ['trailmaprender']
    (sym("EffectParamsAnchorsAnchor12"), "e8e5a95cfd"),     # call 03948E30
    (sym("EffectParamsAnchorsAnchor13"), "4889055f8ca606"),  # mov [0CDE70B8], rax   (wrapper)
    (sym("EffectParamsAnchorsAnchor14"), "48833d65acfa0600"),  # cmp qword [0B1775F8], 0 (cached ShallowWaterSim)
    (sym("EffectParamsAnchorsAnchor15"), "8b056156220a"),   # mov eax, [E3F2000]
    (sym("EffectParamsAnchorsAnchor16"), "4181f85a5b6cf2"),  # cmp r8d, F26C5B5A
    (sym("EffectParamsAnchorsAnchor17"), "31d2"),           # xor edx, edx   (ShallowWaterSim miss)
    (sym("EffectParamsAnchorsAnchor18"), "0fb78af80c0000"), # unconditional [rdx+CF8] after merge
    (sym("EffectParamsAnchorsAnchor19"), "e9ffedffff"),     # jmp 041CCA1B   (hit merge)
    (sym("EffectParamsAnchorsAnchor20"), "8b05b74f220a"),   # mov eax, [E3F2000]
    (sym("EffectParamsAnchorsAnchor21"), "81ff942ee39b"),   # cmp edi, 9BE32E94
    (sym("EffectParamsAnchorsAnchor22"), "31c9"),           # xor ecx, ecx   (WaterSimMgr miss)
    (sym("EffectParamsAnchorsAnchor23"), "0fb791f80c0000"), # unconditional [rcx+CF8] after merge
    (sym("EffectParamsAnchorsAnchor24"), "8b05f4ec780a"),   # mov eax, [E3F2000]
    (sym("EffectParamsAnchorsAnchor25"), "81ff65171a67"),   # cmp edi, 671A1765
    (sym("EffectParamsAnchorsAnchor26"), "31c9"),           # xor ecx, ecx   (ShotTrajectory miss)
)
WINDOWS = tuple((site, stock) for site, stock, *_ in PROBES) + ANCHORS


def install_effect_params(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Checked merge-point detours; refuse a ready native water miss before the store."""
    for elf, stock in WINDOWS:
        raw = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected effect params bytes at ELF {elf:#010x}")
    lookup = export_iat_rva(EXPORTS[0])
    fragment = bytearray()
    patches = []
    for site, stock, which, test, saved, rip in PROBES:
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
        t.rel("0f84", "reject" if which in (2, 3) else "stock")
        t.emit("4c8b9c2400020000" + saved)  # mov r11,[rsp+200h] ; mov [r11+slot], rax
        replay = {"disp_offset": 3, "rip_end": 7} if rip else {}
        t.restore()
        t.replay(**replay)
        t.at("stock")
        t.restore()
        t.replay(**replay)
        fragment.extend(t.finish())
        patches.append((_pe(site), stock, base))
    for site, stock, base in patches:
        app_retarget(site, stock, base, b"\xe9")
    scene_code.extend(fragment)
