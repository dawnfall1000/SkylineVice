"""Checked row 180 raw buffer constructors, ownership guards and retirement.

The first three roots copy 0x20 bytes from the same title seed into separate
backings. The last root is 0xc0 bytes with no source; allocation alone does
not authorize any stock reader or establish its first GPU writer.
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
    "prepare": b"skylinevice_prepare_row180_tiled_raw_buffer",
    "alias": b"skylinevice_publish_row180_tiled_raw_buffer_alias",
    "retire": b"skylinevice_retire_row180_tiled_raw_buffer",
    "status": b"skylinevice_row180_tiled_raw_buffer_status",
}
EXPORTS = tuple(_SYMBOLS.values())

_SEED = 0x09C851A0
_SEED_BYTES = "0000000001000000010000000000000000000000000000000000000000000000"

# ELF caller VAs, exact calls, alias cell, count in dwords. Index is the
# order of the original producers (the second is conditional at 041FE739).
_PAIRS = (
    (0x041FE676, "e855723dfe", 0x041FE6AB, "e890f415fd", 0x0B9AADB0, 8),  # root B9AADB8
    (0x041FE7C6, "e805713dfe", 0x041FE7EC, "e84ff315fd", 0x0B9AADE0, 8),  # root B9AADD8
    (0x041FE84A, "e881703dfe", 0x041FE873, "e8c8f215fd", 0x0B9AADC0, 8),  # root B9AADC8
    (0x041FF960, "e86b5f3dfe", 0x041FF988, "e8b3e115fd", 0x0B9AADF0, 48),  # root B9AADE8
)

# Alias then root, at each part's load before its existing null branch.
# Retire exactly that part and replay the load even on the native arm.
_TEARDOWN = (
    (0x063D10BC, "488b1ded9c5d05", "31c04889051c9b5d054889050d9b5d054885db7452", 0, 0),
    (0x063D112A, "488b3d879c5d05", "4885ff7410", 0, 1),
    (0x063D12B4, "488b1d259b5d05", "4885db7452", 1, 0),
    (0x063D1312, "488b3dbf9a5d05", "4885ff7410", 1, 1),
    (0x063D132E, "488b1d8b9a5d05", "4885db7452", 2, 0),
    (0x063D138C, "488b3d359a5d05", "4885ff7410", 2, 1),
    (0x063D193B, "488b1dae945d05", "31c0488905cd935d05488905b6935d054885db7452", 3, 0),
    (0x063D19A9, "488b3d38945d05", "4885ff7410", 3, 1),
)

# Direct legacy readers and republishes: some tolerate null but skipping
# their operation is not a native implementation. Guard native/tombstone
# ownership before observing the guest cell, including the undefined root.
_READS = (
    (0x0091BBD9, "488b15e8f1080b", 2),
    (0x0091C253, "488b356eeb080b", 2),
    (0x0091C4BF, "488b1522e9080b", 3),
    (0x0091C678, "488b3569e7080b", 3),
    (0x02D47CC5, "488b0df430c608", 2),
    (0x02D47D0C, "488b0dad30c608", 2),
    (0x02D47D5C, "488b058d30c608", 3),
    (0x02D47DA3, "488b054630c608", 3),
    (0x02F9192A, "488b358794a108", 0),
)

# These LEA/CMOV sequences feed indirect cell loads. The selector is the
# original low byte: zero chooses pair 0, nonzero pair 1. Guard only the
# selected pair. At 02D47B89 the prior mode-two hook owns a different load;
# neither patch nor byte-check that adjacent window.
_SELECTED = (
    (0x02D47B82, "488d155732c608", "4584f6"),  # r14b -> alias (load 02D47B9E)
    (0x02F90F3A, "488d05779ea108", "4584ed"),  # r13b -> root (load 02F90F61)
)

# Pin the original producer setup, branch, publications, stock failure and
# lifetime edges. These are check-only windows, separate from the detours.
_ANCHORS = (
    (_SEED, _SEED_BYTES),
    (0x0135E49C, "cd414531e4e949fdffff"),  # live stock alias assertion
    (0x025D5B8C, "488b304885f60f84e5feffff488b50084c89efe89c1c9906e9d4feffff"),  # stock copy
    (0x025D5BB0, "4889dfe8e8f0dcfd31dbe93bffffffcd41e934ffffff"),
    (0x0252C748, "e8b307cd01"),
    (0x041FCF5E, "e99d000000"),
    (0x041FE5D8, "c5fc1005c06ba805"),
    (0x041FE61B, "c5fc1183c0000000c5f857c085c089430c488d83c0000000410f94c7"
                 "48890148c7410820000000c5f811411048c7411d000000004883ec0831c0"
                 "bf08000000be04000000ba0100000041b8900000004531c9ff3545c77a07506a27"),
    (0x041FE67B, "4883c420488b152ac77a074c8d6b6048b900000000ffffffff4889c7"
                 "4889051ac77a074c89ee49894d0031c941894d08"),
    (0x041FE6B0, "44896304450fafe644893349be00000000ffffffff4b8dbcff46004f00488905dcc67a07"),
    (0x041FE72E, "837b0c004889054fc67a070f84c8000000"),
    (0x041FE799, "4883ec08488d8b90000000bf08000000be04000000ba0100000041b8900000004531c9ff3516c67a0741576a27"),
    (0x041FE7CB, "4883c420488b150ac67a07488d73604889c74d897500488905f0c57a0745897d08"),
    (0x041FE7F1, "c5fa100587c6a705488905e0c57a07b802000000eb0dc5fa1005cdbaa705b80100000048894328c5fa114308"),
    (0x041FE81D, "4883ec08488d8b90000000be0400000041b8900000004531c9bf08000000ba01000000ff3582c57a0741576a27"),
    (0x041FE84F, "4883c420488b1566c57a074c8d6b604889c748890560c57a074c89ee4d89750045897d08"),
    (0x041FE878, "48890541c57a07"),
    (0x041FF893, "e99d000000"),
    (0x041FF935, "4883ec084531ffbf30000000be04000000ba0100000031c941b8900000004531c9ff358cb47a0741576a27"),
    (0x041FF965, "4883c420488b1580b47a074c8d73604889c74889056ab47a074c89f64d892645897e08"),
    (0x041FF98D, "4889055cb47a07"),
    (0x02D47B7B, "4584f6480f44ca"),
    (0x02D47B93, "488d051632c608480f44d04c8b2a"),
    (0x02F90F41, "488d0d909ea1084584ed488d3d469ea108480f44c8488d052b9ea108480f44f8488b11"),
    (0x063D111F, "48c705869c5d0500000000"),
    (0x063D1136, "e835468cfa48c705729c5d0500000000"),
    (0x063D1307, "48c705ce9a5d0500000000"),
    (0x063D131E, "e84d448cfa48c705aa9a5d0500000000"),
    (0x063D1381, "48c705349a5d0500000000"),
    (0x063D1398, "e8d3438cfa48c705209a5d0500000000"),
    (0x063D199E, "48c70547945d0500000000"),
    (0x063D19B5, "e8b63d8cfa48c70523945d0500000000"),
    (0x063D2857, "e8c4dfffff"),
)


def install_row180_tiled_raw_buffers(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_bytes):
    """Append byte-checked detours using the SysV image/index ownership APIs."""
    base = scene_code_rva + len(scene_code)
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 tiled raw buffer bytes at ELF {site:#010x}")

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def invoke(t, index, name):
        t.image()
        if index is not None:
            t.emit(b"\xbe" + struct.pack("<I", index))
        t.call(name)

    def require_equal(t, comparisons):
        for compare in comparisons:
            t.emit(compare)
            t.rel("0f85", "stock_if_unowned")

    def finish_constructor(t, site, index):
        t.emit("83f801")
        t.rel("0f82", "stock_if_unowned")
        t.rel("0f87", "reject")
        t.restore()
        t.emit("b800000000")  # The stock publication stores a null guest shell.
        t.resume()
        t.at("stock_if_unowned")
        invoke(t, index, "status")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        # Reconstruct the original return word, not a call from the thunk:
        # all three original stack arguments remain in their exact slots.
        stock = _StockCall(t.base + len(t.code))
        stock.stock_call(site, t.original)
        t.emit(stock.code)
        fragment.extend(t.finish())

    def retire(t, index, part, *, required=False):
        t.emit(b"\xba" + struct.pack("<I", part))
        invoke(t, index, "retire")
        t.emit("83f801")
        t.rel("0f85" if required else "0f87", "reject")

    def finish_reader(t, index):
        invoke(t, index, "status")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(3, len(t.original))
        fragment.extend(t.finish())

    for site, original in _ANCHORS:
        check(site, original)

    for index, (root, root_bytes, alias, alias_bytes, alias_cell, count) in enumerate(_PAIRS):
        t = begin(root, root_bytes)
        # At a JMP detour the stock return word has not yet been pushed.
        # _SAVE's spill pointer +0xd0 is the pre-CALL RSP; the three qwords
        # are the 0x27 format, zero secondary format and old root shell.
        t.emit("4c8b9c2400020000")
        require_equal(t, (f"83ff{count:02x}", "83fe04", "83fa01", "4181f890000000", "4585c9",
                          "4983bbd000000027", "4983bbd800000000", "4983bbe000000000"))
        t.rel("4c8d1d", _pe(alias_cell))
        require_equal(t, ("49833b00",))
        if index == 3:
            require_equal(t, ("4885c9",))  # null descriptor, no seed
        else:
            # Verify local descriptor and data pointers before dereferencing.
            # Check live seed too: the descriptor is initialized once and
            # reused across the optional and final seeded calls.
            t.emit("4c8d9b90000000")
            require_equal(t, ("4c39d9",))
            t.emit("4c8d9bc0000000")
            require_equal(t, ("4c3919", "4883790820", "4883791000", "4883791800",
                              "41833b00", "41837b0401", "49837b0801",
                              "49837b1000", "49837b1800"))

        # The stock constructor replaces its incoming old shell inline, not
        # at a wrapper null test. On native recreation release alias then
        # root here, after the recipe checks and only on this taken arm.
        invoke(t, index, "status")
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.rel("0f82", "prepare")
        retire(t, index, 0, required=True)
        retire(t, index, 1, required=True)
        t.at("prepare")
        t.emit("4c8b9c2400020000418b5320")  # EDX = saved live EDI (dword count).
        # The SysV export consumes the original copy descriptor, not its payload.
        t.emit("498b4b38")  # RCX = saved source (frame+0x90 or null).
        invoke(t, index, "prepare")
        finish_constructor(t, root, index)

        t = begin(alias, alias_bytes)
        t.emit("4c8d5b60")
        require_equal(t, ("4885ff", "4885d2", "4c39de", "833e00", "837e04ff", "837e0800"))
        invoke(t, index, "alias")
        finish_constructor(t, alias, index)

    for site, original, following, index, part in _TEARDOWN:
        check(site + len(bytes.fromhex(original)), following)
        t = begin(site, original)
        retire(t, index, part)
        t.restore()
        t.replay(3, len(t.original))
        fragment.extend(t.finish())

    for site, original, index in _READS:
        finish_reader(begin(site, original), index)

    for site, original, selector_test in _SELECTED:
        t = begin(site, original)
        t.emit("31f6" + selector_test + "400f95c6")  # ESI = (stock selector != 0).
        finish_reader(t, None)

    # Complete all byte/branch checks before changing either output.
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
