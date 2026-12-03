"""Row 180 tail B: native CPU declaration of `billboard_nobump` in 03507B50.

Three checked detours (ELF VA; PE RVA = VA + 0x10000):

* 03508417  `call 03948FC0` (RequireRetailRegisteredShaderEffect). Native status
  1 publishes the selector cells and stores a null effect pointer (RAX = 0 is
  stored by the untouched `mov [0BF20EA8], rax`); 0 replays the stock call with
  its original return word; anything else hits a focused UD2.
* 03508477  `call 03949320` (CPU parameter-block builder; reaches the legacy
  binders 00C7DE90/00C7E6E0 and the pool users in 00C81BD0). While the native flag
  is set the call and the stock technique scan are skipped; DL carries the
  selector the stock RSI loop would leave for the store at 035088F2 and control
  rejoins at 035088DE. The CPU object allocation and constructor at
  03508439..03508470 stay.
* 035099F6  `mov rdx, [0BF20EA8]` before the second technique scan. Native: replay
  the `mov [0BF2AF34], ax` at 035099FD, load AL from the published selector and
  rejoin at 03509A30.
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


import struct

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "declare": b"skylinevice_prepare_row180_billboard_declaration",
    "native": b"skylinevice_row180_tailb_native",
}
EXPORTS = tuple(_SYMBOLS.values())

DECLARE = (0x03508417, "e8a40b4400")
PARAMS = (0x03508477, "e8a40e4400")
SECOND = (0x035099F6, "488b15ab74a108")
WINDOWS = (DECLARE, PARAMS, SECOND)

_REJOIN_FIRST = 0x035088DE
_REJOIN_SECOND = 0x03509A30
_SELECTOR_ED1 = 0x0BF20ED1
_SELECTOR_AF48 = 0x0BF2AF48
_WORD_AF34 = 0x0BF2AF34

# Byte-checked context. The scan block and its tail are hashed by length+sha256
# in the test; here only short exact anchors are kept in the installer.
ANCHORS = (
    (0x0350840E, "488d3d2edc750631f6"),                  # lea rdi,name ; xor esi,esi
    (0x0350841C, "488905858aa108"),                      # mov [0BF20EA8], rax
    (0x03508464, "488b353d8aa108"),                      # mov rsi,[0BF20EA8]
    (0x03508470, "48891d398aa108"),                      # mov [0BF20EB0], rbx
    (0x0350847C, "488b0d258aa108"),                      # mov rcx,[0BF20EA8]
    (0x03508483, "0fb781f80c0000"),                      # movzx eax,[rcx+0CF8]
    (0x035088DE, "bfaaa2d2ee"),                          # mov edi, semantic hash
    (0x035088F2, "8815d985a108"),                        # mov [0BF20ED1], dl
    (0x035099FD, "6689053415a208"),                      # mov [0BF2AF34], ax
    (0x03509A04, "b0ff"),                                # mov al,FF
    (0x03509A06, "0fb78af80c0000"),                      # movzx ecx,[rdx+0CF8]
    (0x03509A30, "8b1d4e15a208"),                        # mov ebx,[..]
    (0x03509A36, "88050c15a208"),                        # mov [0BF2AF48], al
)


def install_row180_tailB(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for site, original in (*WINDOWS, *ANCHORS):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 tail B bytes at ELF {site:#010x}")
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def begin(site, original):
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def stock_call(t, site):
        t.at("stock")
        t.restore()
        original = _StockCall(t.base + len(t.code))
        original.stock_call(site, t.original)
        t.emit(original.code)

    # 03508417: native declaration.
    t = begin(*DECLARE)
    t.image()
    t.call("declare")
    t.emit("83f801")
    t.rel("0f82", "stock")
    t.rel("0f87", "reject")
    t.restore()
    t.emit("31c0")  # the original post-call store publishes a null effect
    t.resume()
    stock_call(t, DECLARE[0])
    fragment.extend(t.finish())

    # 03508477: skip the CPU parameter-block builder only after native admission.
    t = begin(*PARAMS)
    t.test_mask("native", 1)
    t.rel("0f84", "stock")
    t.restore()
    t.rel("8a15", _pe(_SELECTOR_ED1))
    t.resume(_REJOIN_FIRST)
    stock_call(t, PARAMS[0])
    fragment.extend(t.finish())

    # 035099F6: second selector scan.
    t = begin(*SECOND)
    t.test_mask("native", 1)
    t.rel("0f84", "stock")
    t.restore()
    t.rel("668905", _pe(_WORD_AF34))  # original 035099FD store
    t.rel("8a05", _pe(_SELECTOR_AF48))
    t.resume(_REJOIN_SECOND)
    t.at("stock")
    t.restore()
    t.replay(3, 7)
    fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
