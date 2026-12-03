"""Gate on the four draw-time readers of the served ``shadowSmartBlit`` effect (ELF VAs).

``029A0DF0`` publishes the CPU effect object at ``0BE49930``. Four frame-time readers load it with
one 7-byte ``mov reg, [rip+disp]``:

    02ADF11B  488b0d0ea83609   mov rcx, [0BE49930]   computeDepthCopy bind (+C60/+C68/+C70)
    02ADF9FA  488b152f9f3609   mov rdx, [0BE49930]   blit configuration bind -> 0197A7F0
    0642EE76  488b05b3aaa105   mov rax, [0BE49930]   configuration key (+C68/+C78) -> 025263C0
    06438931  488b05f80fa105   mov rax, [0BE49930]   computeDepthCopy bind+dispatch (ctx vtable)

Each thunk performs the original load itself (stores the effect into the saved destination
register), asks ``skylinevice_shadow_blit_reader(image, effect, site)`` and returns to the next
instruction. 0 (null, foreign effect, any other effect) replays stock; non-zero is the focused UD2
(``_Thunk.finish`` "reject") that reports the resolved FXDB pass. No guest memory is written.
The ``[pass+8]`` test at ``0642EEEE`` needs no thunk: native pass handles carry the marker
(``PassHandle`` in startup_row180_passtables).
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


from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_shadow_blit_reader",)

EFFECT_CELL = 0x0BE49930  # g_shadowSmartBlitEffect

# site -> (original 7 bytes, saved-register offset of the load's destination from _SAVE:
# rax 0x40, rcx 0x38, rdx 0x30)
SITES = {
    0x02ADF11B: ("488b0d0ea83609", 0x38),
    0x02ADF9FA: ("488b152f9f3609", 0x30),
    0x0642EE76: ("488b05b3aaa105", 0x40),
    0x06438931: ("488b05f80fa105", 0x40),
}
# Whole-instruction context: the selector load each reader makes right after the effect load
# (cells 0BE49B90 graphics, 0A918C28 compute: the Rust gate reads them), the stage-record
# dereference of the compute bind that must not run on a native stage, and the pair test.
ANCHORS = (
    (0x02ADF122, "440fb615fe9ae307"),   # movzx r10d,[0A918C28]
    (0x02ADF19C, "488bb9d0000000"),     # mov rdi,[rcx+0D0]  (stage diff)
    (0x02ADF9EC, "8a059ea13609"),       # mov al,[0BE49B90]
    (0x0642EE82, "0fb60d07ada105"),     # movzx ecx,[0BE49B90]
    (0x06438938, "0fb60de9024e04"),     # movzx ecx,[0A918C28]
    (0x0642EEEE, "4883780800740e"),     # cmp qword [rax+8],0 ; je 0642EF03 (PassHandle marker)
)


def install_shadow_blit_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                read_instructions):
    for elf, (raw, _) in SITES.items():
        if read_instructions(_pe(elf), 7) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected shadowSmartBlit reader bytes at ELF {elf:#010x}")
    for elf, raw in ANCHORS:
        if read_instructions(_pe(elf), len(raw) // 2) != bytes.fromhex(raw):
            raise ValueError(f"Unexpected shadowSmartBlit anchor bytes at ELF {elf:#010x}")
    iats = {"gate": export_iat_rva(EXPORTS[0])}
    emitted, patches = bytearray(), []
    for elf, (raw, dest) in SITES.items():
        base = scene_code_rva + len(scene_code) + len(emitted)
        t = _Thunk(base, _pe(elf), raw, iats)
        t.rel("488b35", _pe(EFFECT_CELL))            # rsi = [g_shadowSmartBlitEffect]
        t.emit("4c8b9c2400020000")                   # r11 = spill pointer (_SAVE)
        t.emit("4989b3" + bytes((dest, 0, 0, 0)).hex())  # saved dest register = rsi (the load)
        t.emit("4885f6")                             # test rsi, rsi
        t.rel("0f84", "stock")
        t.image()                                    # rdi = image base
        t.emit("ba" + _le32(elf))                    # edx = site ELF VA
        t.call("gate")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.at("stock")
        t.restore()
        t.resume()
        emitted.extend(t.finish())
        patches.append((_pe(elf), raw, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(emitted)


def _le32(value):
    return value.to_bytes(4, "little").hex()
