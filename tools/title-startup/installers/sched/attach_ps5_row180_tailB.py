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


from installers.symbols import sym

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "declare": b"skylinevice_prepare_row180_billboard_declaration",
    "native": b"skylinevice_row180_tailb_native",
    "initialize": b"skylinevice_initialize_row180_billboard_roots",
}
EXPORTS = tuple(_SYMBOLS.values())

DECLARE = (sym("Row180TailBDeclareAnchor6"), "e8a40b4400")
PARAMS = (sym("Row180TailBParamsAnchor7"), "e8a40e4400")
SECOND = (sym("Row180TailBSecondAnchor8"), "488b15ab74a108")
WINDOWS = (DECLARE, PARAMS, SECOND)

_REJOIN_FIRST = sym("Row180TailBRejoinFirst")
_REJOIN_SECOND = sym("Row180TailBRejoinSecond")
_SELECTOR_ED1 = sym("Row180TailBSelectorEd1")
_SELECTOR_AF48 = sym("Row180TailBSelectorAf48")
_WORD_AF34 = sym("Row180TailBWordAf34")

# Byte-checked context. The scan block and its tail are hashed by length+sha256
# in the test; here only short exact anchors are kept in the installer.
ANCHORS = (
    (sym("Row180TailBAnchorsAnchor9"), "488d3d2edc750631f6"),                  # lea rdi,name ; xor esi,esi
    (sym("Row180TailBAnchorsAnchor10"), "488905858aa108"),                      # mov [0BF20EA8], rax
    (sym("Row180TailBAnchorsAnchor11"), "488b353d8aa108"),                      # mov rsi,[0BF20EA8]
    (sym("Row180TailBAnchorsAnchor12"), "48891d398aa108"),                      # mov [0BF20EB0], rbx
    (sym("Row180TailBAnchorsAnchor13"), "488b0d258aa108"),                      # mov rcx,[0BF20EA8]
    (sym("Row180TailBAnchorsAnchor14"), "0fb781f80c0000"),                      # movzx eax,[rcx+0CF8]
    (sym("Row180TailBRejoinFirst"), "bfaaa2d2ee"),                          # mov edi, semantic hash
    (sym("Row180TailBAnchorsAnchor16"), "8815d985a108"),                        # mov [0BF20ED1], dl
    (sym("Row180TailBAnchorsAnchor17"), "6689053415a208"),                      # mov [0BF2AF34], ax
    (sym("Row180TailBAnchorsAnchor18"), "b0ff"),                                # mov al,FF
    (sym("Row180TailBAnchorsAnchor19"), "0fb78af80c0000"),                      # movzx ecx,[rdx+0CF8]
    (sym("Row180TailBRejoinSecond"), "8b1d4e15a208"),                        # mov ebx,[..]
    (sym("Row180TailBAnchorsAnchor21"), "88050c15a208"),                        # mov [0BF2AF48], al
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
    # Fresh 035099DE triple. Restore the original AX before 035099FD.
    t.image()
    t.call("initialize")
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
