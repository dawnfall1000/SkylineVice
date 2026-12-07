"""Native miss for the direct effect-set probe ``025D00E0`` (ELF VAs).

``025D00E0`` looks a registry key (``EDI``) up in the effect-name set ``E3F2000`` (the same set
``RequireRetailRegisteredShaderEffect 03948FC0`` probes) and returns ``[E67DAC0] + offset``.
It has seven direct callers and every miss leaves through one tail::

    025D01A1  31 c0        xor eax, eax
    025D01A3  c3           ret
    025D01A4  cc cc ...    int3 padding up to 025D01B0 (no branch targets)

The native FXDB path never fills ``E3F2000``, so on PC every probe misses. The effect-registry
miss owner only sees ``03948FC0`` callers. r21-menu1 stopped on the first unserved direct caller:
row 180 ``064D7E29`` -> shadowSmartBlit init ``029A0DF0`` -> ``025D00E0(0x8DB442BB)`` = null ->
``movzx r14d, word [rbx+0xCF8]`` AV at ``029A0E44``.

One detour on the shared miss tail. EDI is untouched by ``025D00E0``, so the thunk still has the
key, and the return word is at the original ``RSP``. When the key is non-zero and
``RetailFxdbCompletionReady (E3F2030) == 1`` it calls
``skylinevice_effect_registry_probe_miss(image, key, return_word)``. The Rust owner admits only
enrolled caller return words with their exact stock key (shadowSmartBlit ``029A0E27``,
fallen_snow ``0299F2A3``) and answers with the CPU effect object of the effect-registry owner
(``+C38..+CF8`` tables, console slots null). A zero answer, an unenrolled caller (including the
per-site arms that call ``025D00E0`` from their own thunks) or a not-ready FXDB runs the original
``xor eax, eax; ret``. No guest memory is written.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_effect_registry_probe_miss",)

READY = sym("RetailFxdbCompletionReady")  # RetailFxdbCompletionReady
MISS = sym("EffectProbeMiss")
MISS_STOCK = "31c0c3cccc"  # xor eax,eax ; ret ; int3 int3

# Whole-instruction context of the probe and the enrolled call sites.
ANCHORS = (
    (sym("LookupPublishedEffectByKey"), "85ff0f84b9000000"),          # test edi,edi ; je 025D01A1
    (sym("EffectProbeAnchorsAnchor4"), "8b05121fe20b"),              # mov eax,[E3F2000]
    (sym("EffectProbeAnchorsAnchor5"), "740a"),                      # je 025D01A1
    (sym("EffectProbeAnchorsAnchor6"), "89c048030520d90a0c"),        # hit: mov eax,eax ; add rax,[E67DAC0]
    (sym("EffectProbeAnchorsSite7"), "c3"),
    (sym("EffectProbeAnchorsAnchor8"), "cccccccccccccccccc"),        # rest of the padding
    (sym("EffectProbeAnchorsAnchor9"), "bfbb42b48d"),                # mov edi, 8DB442BB  (shadowSmartBlit)
    (sym("EffectProbeAnchorsAnchor10"), "e8b9f2c2ff"),                # call 025D00E0 -> returns to 029A0E27
    (sym("EffectProbeAnchorsAnchor11"), "440fb7b3f80c0000"),          # movzx r14d, word [rbx+0xCF8]
    (sym("EffectProbeAnchorsAnchor12"), "bf6ec17bb4"),                # mov edi, B47BC16E  (fallen_snow)
    (sym("EffectProbeAnchorsAnchor13"), "e83d0ec3ff"),                # call 025D00E0 -> returns to 0299F2A3
    (sym("EffectProbeAnchorsAnchor14"), "0fb788f80c0000"),            # movzx ecx, word [rax+0xCF8]
)
WINDOWS = ((MISS, MISS_STOCK),) + ANCHORS


def install_effect_probe(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Checked detour on the shared miss tail; zero from the Rust owner keeps the stock null."""
    for elf, stock in WINDOWS:
        raw = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected effect probe bytes at ELF {elf:#010x}")
    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(MISS), MISS_STOCK, {"probe": export_iat_rva(EXPORTS[0])})
    t.emit("85ff")                  # test edi, edi (the stock key)
    t.rel("0f84", "stock")
    t.rel("488d05", _pe(READY))     # lea rax, [RetailFxdbCompletionReady]
    t.emit("803801")                # cmp byte [rax], 1
    t.rel("0f85", "stock")
    t.emit("89fe")                  # esi = key
    t.emit("4c8b9c2400020000")      # r11 = spill pointer (_SAVE)
    t.emit("498b93d0000000")        # rdx = [r11+0xD0] = guest return word
    t.image()                       # rdi = image base
    t.call("probe")
    t.emit("4885c0")
    t.rel("0f84", "stock")          # 0: stock null
    t.keep_result()                 # saved RAX = CPU effect object
    t.restore()
    t.emit("c3")                    # ret to the enrolled caller with RAX = effect
    t.at("stock")
    t.restore()
    t.emit("31c0c3")                # original miss: xor eax, eax ; ret
    scene_code.extend(t.finish())
    app_retarget(_pe(MISS), MISS_STOCK, base, b"\xe9")
