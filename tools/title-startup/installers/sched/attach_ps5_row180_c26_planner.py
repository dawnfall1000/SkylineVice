"""Offline-checked C26 planner follow-up: slice-table loops and LUT `+D8` setters.

Never arms the owner by default. Cut list (ELF VAs; PE RVA = VA + 0x10000):

* `06476991` / `06476DE9`: first dereference of a slice-table entry in the two loops of 06476730.
  Native slice (null guest entry) rejoins the loop increment (`064769DC` / `06476E4D`), the stock
  untracked arm; stock replays the original instructions.
* `0164F7FB` / `016534E6` / `06427617`: `mov rax,[LUT]` through `call [rax+0D8h]` (34 bytes). Native
  records `(image, ctx=RBX, slot word) -> LUT token` and skips the setter; stock replays all 34 bytes.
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

EXPORTS = (b"skylinevice_row180_c26p_slice", b"skylinevice_row180_c26p_settexture")
_KEYS = {"slice": EXPORTS[0], "settexture": EXPORTS[1]}

LUT = sym("Row180C26PlannerLut")
SLOT_WORD = sym("Row180C26PlannerSlotWord")  # the word every LUT setter loads into ESI
# (site, stock window, native rejoin, stock-null arm target or None)
SLICE_LOOPS = (
    (sym("Row180C26PlannerSliceLoopsAnchor6"), "488b0cc8488b51084885d2", sym("Row180C26PlannerAnchorsAnchor18"), sym("Row180C26PlannerAnchorsAnchor18")),
    (sym("Row180C26PlannerSliceLoopsAnchor9"), "488b0cc8488b5108", sym("Row180C26PlannerAnchorsAnchor20"), None),
)
# The loop A window also swallows the stock `jz 064769DC` (rel8 0x3E); it is checked and re-encoded.
SLICE_LOOP_A_TAIL = "743e"
SET_TEXTURE = (sym("Row180C26GuardsAnchor26"), sym("Row180C26GuardsAnchor27"), sym("Row180C26GuardsAnchor35"))
SET_TEXTURE_TAIL = "4889df488b4008488b5028488b03ff90d8000000"
SET_TEXTURE_WINDOW = 34

# Guards of the base C26 installer whose reads these cuts replace. The four slice-record guards
# are plain table-base loads; the dereferences they fed are cut above, and 064769D5/06476E3F are
# reloads after the stock record call, which the native arm skips.
REPLACED_GUARDS = frozenset(
    (sym("Row180C26GuardsAnchor49"), sym("Row180C26GuardsAnchor50"), sym("Row180C26GuardsAnchor53"), sym("Row180C26GuardsAnchor54"), *SET_TEXTURE)
)

# Check-only anchors: loop increments (native rejoin targets), the table-base loads, the stock
# record calls the loops skip, and the setter continuations.
ANCHORS = (
    (sym("Row180C26GuardsAnchor49"), "488b05"),  # mov rax,[BEFBC48]
    (sym("Row180C26PlannerAnchorsAnchor16"), "0fb77212"),  # stock fallthrough: backing id of a tracked slice
    (sym("Row180C26PlannerAnchorsAnchor17"), "4489e1"),
    (sym("Row180C26PlannerAnchorsAnchor18"), "49ffc449ffcd"),
    (sym("Row180C26GuardsAnchor53"), "488b05"),
    (sym("Row180C26PlannerAnchorsAnchor20"), "49ffc449ffcf"),
    (sym("Row180C26PlannerAnchorsAnchor21"), "e8348fdcf9"),
    (sym("Row180C26PlannerAnchorsSite22"), "e8"),
    (sym("Row180C26PlannerAnchorsAnchor23"), "488b05"),
    (sym("Row180C26PlannerAnchorsAnchor24"), "488b05"),
    (sym("Row180C26PlannerAnchorsAnchor25"), "488b05"),
)


def _cell(read_bytes, site, offset, end):
    raw = read_bytes(_pe(site) + offset, 4)
    return (site + end + struct.unpack("<i", raw)[0]) & 0xFFFFFFFF


def install_row180_c26_planner(scene_code, scene_rva, export_iat_rva, app_retarget, read_bytes, *, enable=False):
    """Append checked thunks. Returns the number of patched windows (0 when disabled)."""
    if not enable:
        return 0
    iat = {key: export_iat_rva(symbol) for key, symbol in _KEYS.items()}
    patches, code = [], bytearray()

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected C26 planner follow-up bytes at ELF {site:08X}")

    def begin(site, original):
        check(site, original)
        entry = scene_rva + len(scene_code) + len(code)
        patches.append((_pe(site), original, entry, b"\xe9"))
        return _Thunk(entry, _pe(site), original, iat)

    for site, original in ANCHORS:
        check(site, original)

    for site, window, rejoin, stock_null in SLICE_LOOPS:
        if stock_null is not None:
            # rel8 0x3E from 0647699E: the exact stock null target (checked in begin() below).
            assert sym("Row180C26PlannerAnchorsAnchor16") + 0x3E == stock_null
        else:
            check(site + len(bytes.fromhex(window)), "440fb74210")  # first use of the backing
        t = begin(site, window + (SLICE_LOOP_A_TAIL if stock_null is not None else ""))
        # SysV (image, site, index = ECX, table = RAX). ECX is read before RCX is overwritten.
        t.emit("89ca")  # mov edx,ecx
        t.emit("4889c1")  # mov rcx,rax
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.image()
        t.call("slice")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.resume(rejoin)
        t.at("stock")
        t.restore()
        t.emit(window)
        if stock_null is not None:
            t.rel("0f84", _pe(stock_null))
        t.resume()
        code.extend(t.finish())

    for site in SET_TEXTURE:
        head = read_bytes(_pe(site), 14)
        if head[:3] != bytes.fromhex("488b05") or head[7:10] != bytes.fromhex("0fb735"):
            raise ValueError(f"Unexpected C26 planner follow-up bytes at ELF {site:08X}")
        if _cell(read_bytes, site, 3, 7) != LUT or _cell(read_bytes, site, 10, 14) != SLOT_WORD:
            raise ValueError(f"C26 LUT setter {site:08X} no longer reads the LUT and slot word")
        original = head.hex() + SET_TEXTURE_TAIL
        check(site, original)
        assert len(bytes.fromhex(original)) == SET_TEXTURE_WINDOW
        word = SLOT_WORD
        t = begin(site, original)
        t.rel("0fb715", _pe(word))  # movzx edx,word [slot word]
        t.emit("4889d9")  # mov rcx,rbx (interface object)
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.image()
        t.call("settexture")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f85", "reject")
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        t.rel("488b05", _pe(LUT))
        t.rel("0fb735", _pe(word))
        t.emit(SET_TEXTURE_TAIL)
        t.resume()
        code.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
