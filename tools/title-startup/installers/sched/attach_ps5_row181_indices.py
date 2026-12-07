"""Byte-checked row 181 authored index uploads and ownership edges.

SysV exports (all statuses and scalar arguments are u32):
  prepare(image, root, source, count, stride, byte_len): 0 = stock,
      1 = native published, 2 = allocation/upload failed, no publication.
      Source is borrowed only for this call; copy it before returning.
  object(image, root) -> u64: after prepare == 1, the live root's CPU index
      object (r39-f1). The bridge returns it in RAX so the title's own store
      (02C170FC / 02C17180) puts it in the slot; 0 traps.
  status(image, root): 0 = replay the reader (no native root, or the slot
      holds the live root's CPU object, resolved by the native 00300190
      entry); nonzero fences the reader (retired root / foreign slot).
  retire(image, root): 0 = stock, 1 = native (including already retired),
      other = refuse. Classify and retire as one operation. Keep native
      ownership recognizable to status after retirement, and defer physical
      destruction until last GPU use. Log the actual native root handle on
      prepare/retire using the root selector below to correlate edges.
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
    "prepare": b"skylinevice_prepare_row181_indices",
    "object": b"skylinevice_row181_index_object",
    "status": b"skylinevice_row181_indices_status",
    "retire": b"skylinevice_retire_row181_indices",
}
EXPORTS = tuple(_SYMBOLS.values())

ROOT_36 = 0  # ELF shell/count 0x0BE45C58/0x0BE45C60, 72 bytes.
ROOT_42 = 1  # ELF shell/count 0x0B3EFC88/0x0B3EFC90, 84 bytes.
_SLOTS = (sym("g_Row181IndexRoot36"), sym("g_Row181IndexRoot42"))
_PRODUCERS = (
    (sym("Row181IndicesProducersAnchor3"), "e85cfcffff", ROOT_36, 36, 72),
    (sym("Row181IndicesProducersAnchor4"), "e8e2fbffff", ROOT_42, 42, 84),
)
_READS = (
    (sym("Row181IndicesReadsAnchor5"), "488b059f10a205", ROOT_36),  # Cache/bind the shell.
    (sym("Row181IndicesReadsAnchor6"), "4c8d3dbcb8b405", ROOT_36),  # Pass slot to three legacy draws.
    (sym("Row181IndicesReadsAnchor7"), "4c8d0d6f580f05", ROOT_42),  # Pass slot to fourth legacy draw.
)
_RETIRE = (
    (sym("Row181IndicesRetireAnchor8"), "488b3dc66d4a05", "b06d4a05", sym("Row181IndicesRetireAnchor10"), ROOT_36),
    (sym("Row181IndicesRetireAnchor10"), "488b3dd90da504", "c30da504", sym("Row181IndicesRetireSite11"), ROOT_42),
)


def install_row181_indices(scene_code, scene_code_rva, export_iat_rva,
                           app_retarget, read_bytes):
    """Append thunks after validating all retail anchors (ELF VA + 0x10000)."""
    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 181 indices bytes at ELF {site:#010x}")

    # The stock initializer builds both tight payloads on its stack before
    # each hook; keep those stores, the post-call count stores, and the next
    # producer untouched. Check these instructions, not the title payload.
    check(sym("Row181IndicesRow181IndicesAnchor12"), "c5fc10053d6007074c8d9424a000000048b90500050007000600"
                      "488d5c2418bf24000000be0200000041b8020000004531ff31d2"
                      "4531c9498b0648898424f0000000c4c17c1102c5fc100536be0607"
                      "4c891348c7430848000000c4c17c11422049894a404889d9"
                      "c5f857c0c5f81143104c897b1d")
    check(sym("Row181IndicesRow181IndicesAnchor13"), "c5fc10058488070748890555eb2209488d442440488d4c2418"
                      "bf2a000000be0200000041b802000000c70539eb220924000000"
                      "31d24531c948890348c7430854000000c5fc1100c5fc10059d7e0707"
                      "c5fc114020c5f810050092ea06c5f8114040c5f857c0c5f8114310"
                      "c74050020006004c897b1d")
    check(sym("Row181IndicesRow181IndicesAnchor14"), "488d3d8bc68008be0400000041b801000000488905018b7d08"
                      "c705ff8a7d082a00000031d231c9e8361b0000")
    # Flag 2 steers to the first allocator below; child's false result invokes
    # the stock destructor and returns null. A failed native upload has no
    # guest shell to destroy and uses the same caller null-result continuation.
    check(sym("Row181IndicesRow181IndicesAnchor15"), "f6c3020f85ac000000")
    check(sym("Row181IndicesRow181IndicesAnchor16"), "e8bd929bfd4989c74885c0741a")
    check(sym("PrimMiscPrimMiscAnchor46"), "e8dd83000084c0750c498b074c89ffff50084531ff4c89f8")
    check(sym("Row181IndicesRow181IndicesAnchor18"), "493987c8240100740f498987c8240100")
    check(sym("Row181IndicesRow181IndicesAnchor19"), "4d89f96a01e8c7290000")
    check(sym("Row181IndicesRow181IndicesAnchor20"), "4c89f741b8030000006a04e857290000")

    base = scene_code_rva + len(scene_code)
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def begin(site, original, root):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        thunk = _Thunk(address, _pe(site), original, iats)
        return thunk

    def root_argument(thunk, root):
        thunk.image()
        thunk.emit("31f6" if root == ROOT_36 else "be01000000")

    def load_shell(thunk, root):
        thunk.rel("488b05", _pe(_SLOTS[root]))
        thunk.emit("4885c0")

    for site, original, root, count, size in _PRODUCERS:
        thunk = begin(site, original, root)
        load_shell(thunk, root)
        thunk.rel("0f85", "stock")  # Do not take over a published stock shell.
        for compare in (f"83ff{count:02x}", "83fe02", "85d2", "4183f802", "4585c9",
                        "4885c9", f"48837908{size:02x}"):
            thunk.emit(compare)
            thunk.rel("0f85" if compare != "4885c9" else "0f84", "stock")
        thunk.emit("488b114885d2")  # Original RCX is {pointer, byte_len, ...}.
        thunk.rel("0f84", "stock")
        thunk.emit("448b490889f94189f0")  # R9D = len, ECX = count, R8D = stride.
        root_argument(thunk, root)
        thunk.call("prepare")
        thunk.emit("83f801")
        thunk.rel("0f82", "stock")
        thunk.rel("0f84", "native")
        thunk.emit("83f802")
        thunk.rel("0f87", "reject")
        thunk.restore()
        # Status 2: stock-null failure. The caller stores null; its count
        # and all following setup still execute. MOV preserves saved flags.
        thunk.emit("b800000000")
        thunk.resume()
        # Status 1: hand back the CPU index object (no Vulkan handle, null
        # console address) in RAX, as the stock shell; the title stores it.
        thunk.at("native")
        root_argument(thunk, root)
        thunk.call("object")
        thunk.emit("4885c0")
        thunk.rel("0f84", "reject")
        thunk.keep_result()
        thunk.restore()
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        call = _StockCall(thunk.base + len(thunk.code))
        call.stock_call(site, thunk.original)
        thunk.emit(call.code)
        fragment.extend(thunk.finish())

    for site, original, root in _READS:
        thunk = begin(site, original, root)
        root_argument(thunk, root)
        thunk.call("status")
        thunk.emit("85c0")
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(3, len(thunk.original))
        fragment.extend(thunk.finish())

    for site, original, clear_disp, after, root in _RETIRE:
        check(site + 7, "4885ff7411488b07ff500848c705" + clear_disp + "00000000")
        thunk = begin(site, original, root)
        root_argument(thunk, root)
        thunk.call("retire")
        thunk.emit("83f801")
        thunk.rel("0f82", "stock")
        thunk.rel("0f87", "reject")
        load_shell(thunk, root)
        thunk.rel("0f85", "reject")  # Never hide a conflicting stock owner.
        thunk.restore()
        thunk.emit("bf000000004885ff")  # Same RDI and flags as stock null arm.
        thunk.resume(after)
        thunk.at("stock")
        thunk.restore()
        thunk.replay(3, len(thunk.original))
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
