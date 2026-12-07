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


from installers.symbols import sym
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
    (sym("Row180TiledBuffersPairsAnchor1"), "e81c873dfe", sym("Row180TiledBuffersPairsSite2"), "e8540916fd"),  # D6FF2F8/B9AAB00
    (sym("Row180TiledBuffersPairsAnchor3"), "e89e863dfe", sym("Row180TiledBuffersPairsSite4"), "e8e00816fd"),  # BF6DD40/B9AAB08
    (sym("Row180TiledBuffersPairsAnchor5"), "e82a863dfe", sym("Row180TiledBuffersPairsSite6"), "e8720816fd"),  # BF03170/B9AAB10
    (sym("Row180TiledBuffersPairsAnchor7"), "e8fd5c3dfe", sym("Row180TiledBuffersPairsSite8"), "e842df15fd"),  # D6FF318/B9AAED0
)

# Stock recreation tests only pairs 0, 1, and 3 in the wrapper; retire at
# their tests so the native null cells still take the original null branches.
# Pair 2 is replaced inline; retire alias then root before its count setup.
_RECREATE = (
    (sym("Row180TiledBuffersRecreateAnchor9"), "48833dea23500900", "7553", 0),
    (sym("Row180TiledBuffersRecreateAnchor10"), "48833d280ed70700", "7573", 1),
    (sym("Row180TiledBuffersRecreateAnchor11"), "48833df623500900", "0f8592000000", 3),
    (sym("Row180TiledBuffersRecreateAnchor12"), "8b05df647106", "0faf05dc6471068d0c408d3c88", 2),
)

# Stock teardown already branches around null shells. Retire each part at
# its own load and replay that load so even the null-arm flags remain stock.
_TEARDOWN = (
    (sym("Row180TiledBuffersTeardownAnchor13"), "488b1dd2a25d05", "4885db7452", 0, 0),
    (sym("Row180TiledBuffersTeardownAnchor14"), "488b3d6cea3207", "4885ff7410", 0, 1),
    (sym("Row180TiledBuffersTeardownAnchor15"), "488b1d60a25d05", "4885db7452", 1, 0),
    (sym("Row180TiledBuffersTeardownAnchor16"), "488b3d3ad4b905", "4885ff7410", 1, 1),
    (sym("Row180TiledBuffersTeardownAnchor17"), "488b1d99a05d05", "31c048890500a15d0548890579e832074885db7452", 2, 0),
    (sym("Row180TiledBuffersTeardownAnchor18"), "488b3d8b26b305", "4885ff7410", 2, 1),
    (sym("Row180TiledBuffersTeardownAnchor19"), "488b1d28925d05", "4885db7452", 3, 0),
    (sym("Row180TiledBuffersTeardownAnchor20"), "488b3d12d63207", "4885ff7410", 3, 1),
)

# Legacy consumers require the guest shell. Trap before they observe the
# native null slot; do not pretend descriptor bind, read or use succeeded.
_READS = (
    (sym("Row180TiledBuffersReadsAnchor21"), "488b0532fa4d0d", (0,)),
    (sym("Row180TiledBuffersReadsAnchor22"), "488b052bf54d0d", (3,)),
    (sym("Row180TiledBuffersReadsAnchor23"), "488b05417e4d0d", (3,)),
    (sym("Row180TiledBuffersReadsAnchor24"), "488b05ba684d0d", (3,)),
    (sym("Row180TiledBuffersReadsAnchor25"), "488b05b444640b", (1,)),
    (sym("Row180TiledBuffersReadsAnchor26"), "488b05b340dd0c", (3,)),
    (sym("Row180TiledBuffersReadsAnchor27"), "488b053e3add0c", (3,)),
    (sym("Row180TiledBuffersReadsAnchor28"), "488b05872fdd0c", (3,)),
    (sym("Row180TiledBuffersReadsAnchor29"), "488b05cb0f0b0c", (0,)),
    (sym("Row180TiledBuffersReadsAnchor30"), "488b052165e70b", (3,)),
    (sym("Row180TiledBuffersReadsAnchor31"), "488b054d543b0b", (0,)),
    (sym("Row180TiledBuffersReadsAnchor32"), "488b059474ca08", (2,)),
    (sym("Row180TiledBuffersReadsAnchor33"), "488b05a0ea050a", (3,)),
    (sym("Row180TiledBuffersReadsAnchor34"), "488b058b25050a", (3,)),
    (sym("Row180TiledBuffersReadsAnchor35"), "488b05c30e050a", (3,)),
    (sym("Row180TiledBuffersReadsAnchor36"), "488b0d62ee040a", (3,)),
    (sym("Row180TiledBuffersReadsAnchor37"), "488b05b13a040a", (3,)),
    (sym("Row180TiledBuffersReadsAnchor38"), "488b058733040a", (3,)),
    (sym("Row180TiledBuffersReadsAnchor39"), "488b050641ca05", (1,)),
    (sym("Row180TiledBuffersReadsAnchor40"), "488b0526564307", (0,)),
    # Fallback fence when the mask publication and all eight native range
    # arms are not installed as a batch.
    (sym("PrepareRetailDeferredTiledRuntimeAliases"), "488b0d8f216b05", (0, 1, 2)),
    (sym("Row180TiledBuffersReadsAnchor42"), "488b055cfa3d07", (3,)),
    (sym("Row180TiledBuffersReadsAnchor43"), "488b0517903c07", (3,)),
    (sym("Row180TiledBuffersReadsAnchor44"), "488b05907c5d05", (3,)),
    (sym("Row180TiledBuffersReadsAnchor45"), "488b05497c5d05", (3,)),
    (sym("Row180TiledBuffersReadsAnchor46"), "488b051ea2ad05", (2,)),
    (sym("Row180TiledBuffersReadsAnchor47"), "488b057a7c2807", (3,)),
    (sym("Row180TiledBuffersReadsAnchor48"), "488b05160a2707", (3,)),
    (sym("Row180TiledBuffersReadsAnchor49"), "488b0549e1ad05", (1,)),
    (sym("Row180TiledBuffersReadsAnchor50"), "488b056ae32607", (3,)),
    (sym("Row180TiledBuffersReadsAnchor51"), "488b0535e12607", (3,)),
    (sym("Row180TiledBuffersReadsAnchor52"), "488b0529d32607", (3,)),
)


# Pin the fills, original continuations, guest publications, and the stock
# failure paths. These windows are checked only; none is replaced wholesale.
_ANCHORS = (
    (sym("AssertRetailSlotChildDescriptorPoolCapacity"), "cd414531e4e931fdffff"),  # Stock descriptor capacity assertion.
    (sym("Row180HairGlobalBuffersAnchorsAnchor77"), "4889dfe8e8f0dcfd31dbe93bffffffcd41"),
    (sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41e933fbffff"),  # Stock null root at the alias constructor.
    (sym("Row180PostdrainAnchorsAnchor32"), "e8b307cd01"),  # Owner's call to recreation wrapper.
    (sym("Row180PostdrainAnchorsAnchor33"), "e99d000000"),  # Recreation wrapper's tail into the producer.
    (sym("Row180TiledBuffersAnchorsAnchor58"), "e8c4dfffff"),  # Owner's call to teardown.
    (sym("Row180TiledBuffersAnchorsAnchor59"), "69f8a00100004883ec0841bd2a000000b8ff0000004531ff"
                 "be04000000ba0100000031c941b8880000004531c9ff354c215009415550"),
    (sym("Row180TiledBuffersAnchorsAnchor60"), "4883c420488b1541d97a074c8db39000000049bc00000000ffffffff"
                 "4889c74889051e2150094c89f64d892645897e084531ff"),
    (sym("Row180TiledBuffersAnchorsAnchor61"), "4889050dd97a078b05536571060faf055065710669f8a00100004883ec08"
                 "be04000000ba0100000031c941b8880000004531c9ff351b0bd7074155b8ff00000050"),
    (sym("Row180TiledBuffersAnchorsAnchor62"), "4883c420488b15cbd87a074d892645897e084c8db3900000004889c7"
                 "488905eb0ad7074531ff4c89f6"),
    (sym("Row180TiledBuffersAnchorsAnchor63"), "488905a1d87a07"),
    (sym("Row180TiledBuffersAnchorsAnchor64"), "8d0c408d3c884883ec08be04000000ba0100000031c941b888000000"
                 "4531c9ff35d75ed0074155b8ff00000050"),
    (sym("Row180TiledBuffersAnchorsAnchor65"), "4883c420488b155fd87a07488db3900000004889c74d8926"
                 "488905ab5ed00745897e08"),
    (sym("Row180TiledBuffersAnchorsAnchor66"), "0fb73d776471060fb73574647106488b158dd87a07488d4b604c8d83c0000000"
                 "c5f857c048890517d87a07"),
    (sym("Row180TiledBuffersAnchorsAnchor67"), "4883ec084d89e641bc01000000be0400000041b888000000bf00dc0500"
                 "ba0100000031c94531c9ff3551f74f096a2a68ff000000"),
    (sym("Row180TiledBuffersAnchorsAnchor68"), "4883c420488b15f2b27a07488db3900000004889c7"
                 "48890529f74f094c8936c7460800000000"),
    (sym("Row180TiledBuffersAnchorsAnchor69"), "4c8b6b18488905c7b27a07"),
    (sym("Row180TiledBuffersAnchorsAnchor70"), "488b0579216b05"),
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
