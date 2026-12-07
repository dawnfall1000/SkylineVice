"""Checked row 180 R32_UINT backing/alias producers and lifetime edges.

SysV calls take the mapped PE base in RDI and pair selector in ESI.
Prepare takes the live element count in EDX; retire takes part in EDX
(0 alias, 1 root). 0 replays stock, 1 owns the native resource, and any
other result refuses. Status is ownership, including retired tombstones.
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
    "prepare": b"skylinevice_prepare_row180_tiled_buffer",
    "alias": b"skylinevice_publish_row180_tiled_buffer_alias",
    "retire": b"skylinevice_retire_row180_tiled_buffer",
    "status": b"skylinevice_row180_tiled_buffer_status",
}
EXPORTS = tuple(_SYMBOLS.values())

# ELF VAs. The trailing stock stores publish RAX into the original cells;
# only the native arm returns zero. Stock always gets its original old shell.
_PAIRS = (
    (0x041FD1AF, "e81c873dfe", 0x041FD1E7, "e8540916fd"),  # D6FF2F8/B9AAB00
    (0x041FD22D, "e89e863dfe", 0x041FD25B, "e8e00816fd"),  # BF6DD40/B9AAB08
    (0x041FD2A1, "e82a863dfe", 0x041FD2C9, "e8720816fd"),  # BF03170/B9AAB10
    (0x041FFBCE, "e8fd5c3dfe", 0x041FFBF9, "e842df15fd"),  # D6FF318/B9AAED0
)

# Stock recreation tests only pairs 0, 1, and 3 in the wrapper; retire at
# their tests so the native null cells still take the original null branches.
# Pair 2 is replaced inline; retire alias then root before its count setup.
_RECREATE = (
    (0x041FCF06, "48833dea23500900", "7553", 0),
    (0x041FCF10, "48833d280ed70700", "7573", 1),
    (0x041FCF1A, "48833df623500900", "0f8592000000", 3),
    (0x041FD267, "8b05df647106", "0faf05dc6471068d0c408d3c88", 2),
)

# Stock teardown already branches around null shells. Retire each part at
# its own load and replay that load so even the null-arm flags remain stock.
_TEARDOWN = (
    (0x063D0827, "488b1dd2a25d05", "4885db7452", 0, 0),
    (0x063D0885, "488b3d6cea3207", "4885ff7410", 0, 1),
    (0x063D08A1, "488b1d60a25d05", "4885db7452", 1, 0),
    (0x063D08FF, "488b3d3ad4b905", "4885ff7410", 1, 1),
    (0x063D0A70, "488b1d99a05d05", "31c048890500a15d0548890579e832074885db7452", 2, 0),
    (0x063D0ADE, "488b3d8b26b305", "4885ff7410", 2, 1),
    (0x063D1CA1, "488b1d28925d05", "4885db7452", 3, 0),
    (0x063D1CFF, "488b3d12d63207", "4885ff7410", 3, 1),
)

# Legacy consumers require the guest shell. Trap before they observe the
# native null slot; do not pretend descriptor bind, read or use succeeded.
_READS = (
    (0x0021F8BF, "488b0532fa4d0d", (0,)),
    (0x0021FDE6, "488b052bf54d0d", (3,)),
    (0x002274D0, "488b05417e4d0d", (3,)),
    (0x00228A57, "488b05ba684d0d", (3,)),
    (0x00929885, "488b05b444640b", (1,)),
    (0x0092B25E, "488b05b340dd0c", (3,)),
    (0x0092B8D3, "488b053e3add0c", (3,)),
    (0x0092C38A, "488b05872fdd0c", (3,)),
    (0x0164E326, "488b05cb0f0b0c", (0,)),
    (0x01888DF0, "488b052165e70b", (3,)),
    (0x02349EA4, "488b054d543b0b", (0,)),
    (0x0325BCD5, "488b059474ca08", (2,)),
    (0x036A0871, "488b05a0ea050a", (3,)),
    (0x036ACD86, "488b058b25050a", (3,)),
    (0x036AE44E, "488b05c30e050a", (3,)),
    (0x036B04AF, "488b0d62ee040a", (3,)),
    (0x036BB860, "488b05b13a040a", (3,)),
    (0x036BBF8A, "488b058733040a", (3,)),
    (0x062C9C33, "488b050641ca05", (1,)),
    (0x062C9CCB, "488b0526564307", (0,)),
    # Fallback fence when the mask publication and all eight native range
    # arms are not installed as a batch.
    (0x062F8972, "488b0d8f216b05", (0, 1, 2)),
    (0x0631F8B5, "488b055cfa3d07", (3,)),
    (0x063362FA, "488b0517903c07", (3,)),
    (0x063D3239, "488b05907c5d05", (3,)),
    (0x063D3280, "488b05497c5d05", (3,)),
    (0x06428F4B, "488b051ea2ad05", (2,)),
    (0x06477697, "488b057a7c2807", (3,)),
    (0x0648E8FB, "488b05160a2707", (3,)),
    (0x0648FBF0, "488b0549e1ad05", (1,)),
    (0x06490FA7, "488b056ae32607", (3,)),
    (0x064911DC, "488b0535e12607", (3,)),
    (0x06491FE8, "488b0529d32607", (3,)),
)


# Pin the fills, original continuations, guest publications, and the stock
# failure paths. These windows are checked only; none is replaced wholesale.
_ANCHORS = (
    (0x014CA5DB, "cd414531e4e931fdffff"),  # Stock descriptor capacity assertion.
    (0x025D5BB0, "4889dfe8e8f0dcfd31dbe93bffffffcd41"),
    (0x0135E038, "cd41e933fbffff"),  # Stock null root at the alias constructor.
    (0x0252C748, "e8b307cd01"),  # Owner's call to recreation wrapper.
    (0x041FCF5E, "e99d000000"),  # Recreation wrapper's tail into the producer.
    (0x063D2857, "e8c4dfffff"),  # Owner's call to teardown.
    (0x041FD179, "69f8a00100004883ec0841bd2a000000b8ff0000004531ff"
                 "be04000000ba0100000031c941b8880000004531c9ff354c215009415550"),
    (0x041FD1B4, "4883c420488b1541d97a074c8db39000000049bc00000000ffffffff"
                 "4889c74889051e2150094c89f64d892645897e084531ff"),
    (0x041FD1EC, "4889050dd97a078b05536571060faf055065710669f8a00100004883ec08"
                 "be04000000ba0100000031c941b8880000004531c9ff351b0bd7074155b8ff00000050"),
    (0x041FD232, "4883c420488b15cbd87a074d892645897e084c8db3900000004889c7"
                 "488905eb0ad7074531ff4c89f6"),
    (0x041FD260, "488905a1d87a07"),
    (0x041FD274, "8d0c408d3c884883ec08be04000000ba0100000031c941b888000000"
                 "4531c9ff35d75ed0074155b8ff00000050"),
    (0x041FD2A6, "4883c420488b155fd87a07488db3900000004889c74d8926"
                 "488905ab5ed00745897e08"),
    (0x041FD2CE, "0fb73d776471060fb73574647106488b158dd87a07488d4b604c8d83c0000000"
                 "c5f857c048890517d87a07"),
    (0x041FFB9A, "4883ec084d89e641bc01000000be0400000041b888000000bf00dc0500"
                 "ba0100000031c94531c9ff3551f74f096a2a68ff000000"),
    (0x041FFBD3, "4883c420488b15f2b27a07488db3900000004889c7"
                 "48890529f74f094c8936c7460800000000"),
    (0x041FFBFE, "4c8b6b18488905c7b27a07"),
    (0x062F8980, "488b0579216b05"),
)


def install_row180_tiled_buffers(scene_code, scene_code_rva, export_iat_rva,
                                 app_retarget, read_bytes, *, exclude=()):
    """Append the checked producer, runtime guard, and retirement thunks."""
    base = scene_code_rva + len(scene_code)
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 tiled buffer bytes at ELF {site:#010x}")

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def invoke(thunk, index, name):
        thunk.image()
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        thunk.call(name)

    def stock_call(thunk, site):
        thunk.at("stock")
        thunk.restore()
        # Push the image-relative original return and tail-transfer. A CALL
        # from this thunk would change the return address; pushing two would
        # shift the constructor's three eight-byte stack arguments.
        call = _StockCall(thunk.base + len(thunk.code))
        call.stock_call(site, thunk.original)
        thunk.emit(call.code)

    def finish_constructor(thunk, site, index):
        thunk.emit("83f801")
        thunk.rel("0f82", "stock")
        thunk.rel("0f87", "reject")
        thunk.restore()
        thunk.emit("b800000000")  # Guest RAX = null, flags unchanged.
        thunk.resume()  # Original five-byte CALL's return/cleanup/publication.
        thunk.at("invalid")
        # A nonmatching recipe may fall back only when no native pair owns
        # the cells. Otherwise the stock constructor would see a false null.
        invoke(thunk, index, "status")
        thunk.emit("85c0")
        thunk.rel("0f85", "reject")
        stock_call(thunk, site)
        fragment.extend(thunk.finish())

    def require_equal(thunk, comparisons):
        for compare in comparisons:
            thunk.emit(compare)
            thunk.rel("0f85", "invalid")

    def retire(thunk, index, part):
        thunk.emit(b"\xba" + struct.pack("<I", part))
        invoke(thunk, index, "retire")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")

    for site, original in _ANCHORS:
        check(site, original)

    for index, (root, root_bytes, alias, alias_bytes) in enumerate(_PAIRS):
        thunk = begin(root, root_bytes)
        # At a JMP detour there is no return word yet. _SAVE's spill pointer
        # is below the 0x80-byte red zone and 10 saved qwords, so +0xd0 is
        # the original pre-CALL RSP and +0xd8 the second stack argument.
        thunk.emit("4c8b9c2400020000")
        require_equal(thunk, ("83fe04", "83fa01", "4885c9", "4181f888000000", "4585c9",
                              "4981bbd0000000ff000000", "4983bbd80000002a"))
        thunk.emit("89fa")  # Copy live EDI before RDI becomes the image base.
        invoke(thunk, index, "prepare")
        finish_constructor(thunk, root, index)

        thunk = begin(alias, alias_bytes)
        # Native RDI/RDX are null, and RSI is the owner's full-range recipe
        # {first = 0, count = -1, stride = 0} in its original local frame.
        # Validate its address before reading it; stock reuse remains untouched.
        thunk.emit("4c8d9b90000000")
        require_equal(thunk, ("4885ff", "4885d2", "4c39de", "833e00", "837e04ff", "837e0800"))
        invoke(thunk, index, "alias")
        finish_constructor(thunk, alias, index)

    for site, original, following, index in _RECREATE:
        check(site + len(bytes.fromhex(original)), following)
        thunk = begin(site, original)
        retire(thunk, index, 0)
        retire(thunk, index, 1)
        thunk.restore()
        thunk.replay(2 if index == 2 else 3, len(thunk.original))
        fragment.extend(thunk.finish())

    for site, original, following, index, part in _TEARDOWN:
        check(site + len(bytes.fromhex(original)), following)
        thunk = begin(site, original)
        retire(thunk, index, part)
        thunk.restore()
        thunk.replay(3, len(thunk.original))
        fragment.extend(thunk.finish())

    for site, original, indices in _READS:
        if site in exclude:
            continue
        thunk = begin(site, original)
        for index in indices:
            invoke(thunk, index, "status")
            thunk.emit("85c0")
            thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(3, len(thunk.original))
        fragment.extend(thunk.finish())

    # Validate all originals before mutating either caller-owned output.
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
