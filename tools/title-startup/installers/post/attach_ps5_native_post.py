"""Entry cut of RenderFrameWithTemporalReconstruction 03837D00 (spec S5 FD-POST).

The prologue `push rbp; mov rbp,rsp; push r15` (6 bytes) is replaced by a
thunk calling `skylinevice_native_post_frame(image, view, return_address)`
(crates/skylinevice-arena-host/src/post/native_post/entry.rs):

  0 -> stock: replay the 6 displaced bytes and continue at 03837D06
       (default; SKYLINEVICE_NATIVE_POST unset/0/observe, and every caller
       the native owner does not claim);
  1 -> the native post chain served the call: return to the caller
       (03837D00 returns void; the three callers ignore rax);
  2 -> named refusal already logged: focused UD2.

`edi` = view (-1 main view from RenderRetailRegularCallback @0113D6E1,
secondary view index from 011F5B30 @011F5D78, UI composite view from
02DA4F70 @02DA50E4). The return address is read from the caller's stack at
entry ([r11+0xD0] after _SAVE: 0x80 red zone + 10 pushes).

Install order: after every installer that byte-checks or patches bytes in the
03837D00 prologue (none at the time of writing; the 129 cut sites of
03837D00 are inside the body and stay installed for the stock path).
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

_SYMBOLS = {"post": b"skylinevice_native_post_frame"}
EXPORTS = tuple(_SYMBOLS.values())

ENTRY = 0x03837D00  # RenderFrameWithTemporalReconstruction (ELF VA)
ORIGINAL = "554889e54157"  # push rbp; mov rbp,rsp; push r15
RESUME = ENTRY + 6

# Check-only windows (retail bytes, llvm-objdump of the ELF).
_ANCHORS = (
    (ENTRY + 6, "41564155415453"),  # push r14; push r13; push r12; push rbx
    (0x0113D6E1, "e81aa66f02"),  # RenderRetailRegularCallback -> 03837D00 (edi = -1)
    (0x011F5D78, "e8831f6402"),  # RunRetailSecondaryTemporalReconstruction -> 03837D00
    (0x02DA50E4, "e8172ca900"),  # RecordRetailOrderedUiCompositePass_Phase30Job -> 03837D00
    (0x02AFC290, "554889e5415653"),  # QueryTemporalReconstructionCapabilityFlags (called natively)
)


def install_native_post(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append the byte-checked 03837D00 entry thunk. Returns the number of patches."""
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected native post bytes at ELF {site:#010x}")

    for site, original in _ANCHORS:
        check(site, original)
    check(ENTRY, ORIGINAL)

    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(ENTRY), ORIGINAL, iats)
    t.emit("89fe")  # mov esi, edi            (view)
    t.emit("498b93d0000000")  # mov rdx, [r11+0xD0]  (caller return address)
    t.image()  # lea rdi, [image base]
    t.call("post")
    t.emit("83f801")  # cmp eax, 1
    t.rel("0f87", "reject")  # 2.. -> focused UD2
    t.rel("0f82", "stock")  # 0 -> stock body
    t.restore()
    t.emit("c3")  # 1 -> native chain served the call: return to the caller
    t.at("stock")
    t.restore()
    t.replay()  # displaced prologue, jmp 03837D06
    fragment = t.finish()

    app_retarget(_pe(ENTRY), ORIGINAL, base, b"\xe9")
    scene_code.extend(fragment)
    return 1
