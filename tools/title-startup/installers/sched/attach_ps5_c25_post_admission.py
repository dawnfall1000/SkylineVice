"""Regular post-admission owner cut at ELF 000B561C (RunRetailRegularPostAdmissionOwner).

`0113C930 -> 000B55E0` runs after every successful regular frame begin. Once
the row 180 C25 initializer (064D2A90) publishes both enable bytes
(0C62B9EE at 064D896D, 0C59FDE0 at 064D8421) the function leaves its cold
cookie-only return and enters the per-frame C25 owner at 000B561C. This
detour replaces the former generic UD2 guard at that instruction
("enabled regular deferred-work producer" in attach_ps5_arena.py) with
`skylinevice_c25_post_admission(image)`:

  1 -> the native owner served the frame (zero active emitter arm: native
       constant upload into the G5 root 0C59FE30 when the stock flags request
       it); resume at the cookie epilogue 000B83A8, the common exit.
  anything else -> focused UD2 (active emitter simulation, stock roots,
       pending deferred work, missing recording).

There is no stock continuation: the stock arms record console bookkeeping,
packets and DMA. Install after attach_ps5_row180_ph_g5 (its reader detours sit
inside this function, after the cut) and after the vehicle-effects guard at
000B563F; the arena's generic guard list must not contain 000C561C.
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

_SYMBOLS = {"post": b"skylinevice_c25_post_admission"}
EXPORTS = tuple(_SYMBOLS.values())

SITE = sym("EnterRetailC25FrameOwnerWhenEnabled")
ORIGINAL = "486305c919600e"  # movsxd rax, dword [rip -> 0E6B6FEC] (bank index)
EPILOGUE = sym("C25PostAdmissionEpilogue")  # mov rax,[r14]; cmp rax,[rbp-30h]; jne 000B8909; ...; ret

# Check-only windows (retail bytes). They pin the frame the thunk resumes into:
# r14 = cookie pointer and [rbp-30h] = cookie, both enable tests branch to the
# same epilogue, and the sole caller is the regular callback.
_ANCHORS = (
    (sym("RunRetailRegularPostAdmissionOwner"), "554889e54157415641554154534881ec88150000"),
    (sym("C25PostAdmissionAnchorsAnchor4"), "4c8b35ad49330a498b06488945d0"),
    (sym("C25PostAdmissionAnchorsAnchor5"), "803de563570c010f85992d0000"),  # [0C62B9EE] != 1 -> 000B83A8
    (sym("C25PostAdmissionAnchorsAnchor6"), "803dcaa74e0c010f858c2d0000"),  # [0C59FDE0] != 1 -> 000B83A8
    (sym("C25PostAdmissionAnchorsAnchor7"), "488d0da6a74e0c4869c01cf9010083bc088400000000"),  # row 0C59FDD0, +84h
    (sym("TestRetailC25ConstantUploadFlags"), "803d3e37570c01"),  # [0C62B9EC] == 1
    (sym("C25PostAdmissionAnchorsAnchor9"), "c6051937570c00803d1337570c01"),  # clear EC, test ED
    (sym("C25PostAdmissionAnchorsAnchor10"), "c605ff36570c00"),  # clear ED
    (sym("C25PostAdmissionAnchorsAnchor11"), "488b05f67a4e0c"),  # CPU block [0C59FE48]
    (sym("C25PostAdmissionAnchorsAnchor12"), "48c7421044000000"),  # 0x44 bytes
    (sym("DispatchRetailRegularPostAdmissionWork"), "e858251b00"),  # -> 0026A900 RendererCopyRegion
    (EPILOGUE, "498b06483b45d00f8554050000"),
    (sym("RunRetailRegularPostAdmissionWork"), "e8ab8cf7fe"),  # regular callback -> 000B55E0
)


def install_c25_post_admission(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append the byte-checked 000B561C detour. Returns the number of patches."""
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected C25 post-admission bytes at ELF {site:#010x}")

    for site, original in _ANCHORS:
        check(site, original)
    check(SITE, ORIGINAL)

    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(SITE), ORIGINAL, iats)
    t.image()
    t.call("post")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.rel("e9", _pe(EPILOGUE))
    fragment = t.finish()

    app_retarget(_pe(SITE), ORIGINAL, base, b"\xe9")
    scene_code.extend(fragment)
    return 1
