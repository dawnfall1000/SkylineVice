"""Retail row 180 double-buffer producers, unlowered reads, and owner teardown.

Host calls use SysV (RDI = mapped PE image, ESI = u32 bank, EAX = u32
status). 0 replays stock, 1 means native ownership, 2 (or an unexpected
value) refuses. The retire export must classify and retire atomically and
must not touch stock resources; repeated retirement must be harmless.
Status must not return 0 for a retired native bank: its guest slot still
has no stock shell, so an unlowered reader must remain fenced.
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
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as StockCall

_SYMBOLS = {
    "prepare": b"skylinevice_prepare_row180_descriptor_bank",
    "retire": b"skylinevice_retire_row180_descriptor_bank",
    "status": b"skylinevice_row180_descriptor_bank_status",
}
EXPORTS = tuple(_SYMBOLS.values())

# Dynamic count is the engine value loaded into EBX at 0x025315CA:
# u32 at ELF 0x0B9A49E4 (PE RVA 0x0B9B49E4), plus 0x14.
_DYNAMIC = 0  # ELF 0x0B423758, stride 0x10.
_FIXED = 1    # ELF 0x0D6FF2F0, stride 0x200, count 0x180.

# ELF sites, before any stock unwrap. The dynamic map's null branch would
# otherwise silently skip the update, so guard its selection as well as the
# map call. Do not synthesize a count, successful map, or bind result.
_READS = (
    (0x06F6DF39, "488b0518584b04", _DYNAMIC, 3),  # Child count.
    (0x06F6F65C, "488b1df5404b04", _DYNAMIC, 3),  # Map selection.
    (0x06F6F6B5, "e846ef3cfa",     _DYNAMIC, 1),  # Map.
    (0x06F6F72C, "4c8b3525404b04", _DYNAMIC, 3),  # Post-map child use.
    (0x00932A35, "4c8b351c0daf0a", _DYNAMIC, 3),  # Bind.
    (0x062F7494, "e8677104fb",     _FIXED,   1),  # Map.
    (0x0021F882, "4c8b3567fa4d0d", _FIXED,   3),  # Selected child/bind.
    (0x00929810, "488b1dd95add0c", _FIXED,   3),  # Bind.
    (0x0164DFF4, "488b1df5120b0c", _FIXED,   3),  # Bind.
    (0x02349E2F, "488b1dba543b0b", _FIXED,   3),  # Bind.
    (0x062C9D15, "4c8b35d4554307", _FIXED,   3),  # Selected child/bind.
    (0x062F7AB3, "4c8b3536784007", _FIXED,   3),  # Selected child post-map.
    (0x062F856F, "4c8b3d7a6d4007", _FIXED,   3),  # Selected child.
    (0x0648FB7B, "488b1d6ef72607", _FIXED,   3),  # Bind.
)


def install_row180_descriptor_banks(scene_code, scene_code_rva, export_iat_rva,
                                    app_retarget, read_bytes):
    """Append byte-checked bridge thunks; export and wire with EXPORTS."""
    base = scene_code_rva + len(scene_code)
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 descriptor bank bytes at ELF {site:#010x}")

    def begin(site, original, kind, operation):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        thunk = _Thunk(address, _pe(site), original, iats)
        thunk.image()
        thunk.emit("be01000000" if kind == _FIXED else "31f6")
        thunk.call(operation)
        return thunk

    def stock_or_native(thunk):
        thunk.emit("83f801")  # unsigned: 0 stock, 1 native, all others refuse
        thunk.rel("0f82", "stock")
        thunk.rel("0f87", "reject")
        thunk.restore()

    def stock_replay(thunk, disp_offset):
        thunk.at("stock")
        thunk.restore()
        if thunk.original[0] == 0xe8:
            call = StockCall(thunk.base + len(thunk.code))
            call.stock_call(thunk.site - _pe(0), thunk.original)
            thunk.emit(call.code)
        else:
            thunk.replay(disp_offset, len(thunk.original))
        fragment.extend(thunk.finish())

    # Dynamic: all CPU work through the third semantic store remains stock.
    # The skipped shell constructor is a tail call; its caller ignores RAX.
    dynamic_epilogue = "4883c4085b415e415f5d"
    check(0x025315CA, "8b1d14344709")
    check(0x02531856, "bf40000000668905f21eef08")
    check(0x02531867, "83c314c5f857c0c5fc1100c5fc114020488905da1eef08"
                      "4889c731f6b9100000004531c04531c989da"
                      + dynamic_epilogue + "e9f1e64101")
    check(0x0252FDD6, "e88517000031c0")
    thunk = begin(0x02531862, "e8999eb3fd", _DYNAMIC, "prepare")
    stock_or_native(thunk)
    thunk.emit(dynamic_epilogue + "c3")  # Returns to original caller at 0x0252FDDB.
    stock_replay(thunk, 1)

    # Fixed: cut before allocation/publication, not at the constructor call.
    # The next independent producer consumes the stock zero in R13D.
    fixed_zero_r13 = "4531ed"
    check(0x0252C047, "bf40000000")
    check(0x0252C051, "4889c7ba80010000b900020000c5f857c0c5fc1100"
                      "c5fc1140204889057e321d0b" + fixed_zero_r13
                      + "31f64531c04531c9e80e3f4201")
    check(0x0252C082, "4883ec08b82d000000")
    thunk = begin(0x0252C04C, "e8aff6b3fd", _FIXED, "prepare")
    stock_or_native(thunk)
    thunk.emit(fixed_zero_r13)
    thunk.resume(0x0252C082)
    stock_replay(thunk, 1)

    # Dynamic owner: skip the child/free/slot-clear sequence, but keep the
    # shared CPU staging count/reset and all following owners' work.
    check(0x064DD860, "4d85f67460")
    check(0x064DD8BA, "48c705935ef40400000000c70515714c0500000000")
    thunk = begin(0x064DD859, "4c8b35f85ef404", _DYNAMIC, "retire")
    stock_or_native(thunk)
    thunk.resume(0x064DD8C5)
    stock_replay(thunk, 3)

    # Fixed owner: replay its unrelated CPU reset on the native arm, then
    # follow the stock null-shell continuation without entering its frees.
    check(0x063D286F, "4c8d353a8b0004c5f857c0c5fc1105fe855d05"
                      "c5fc1105de855d054c8935cf855d054885db0f85c7020000")
    # The next owner at 0x063D289A has its own mode-two buffer hook;
    # rejoin its entry whether the integrator has installed that hook or not.
    check(0x063D2BB6, "48c7052fc7320700000000e9d4fcffff")
    thunk = begin(0x063D2868, "488b1d81ca3207", _FIXED, "retire")
    stock_or_native(thunk)
    thunk.rel("4c8d35", _pe(0x0A3DB3B0))
    thunk.emit("c5f857c0")
    thunk.rel("c5fc1105", _pe(0x0B9AAE80))
    thunk.rel("c5fc1105", _pe(0x0B9AAE68))
    thunk.rel("4c8935", _pe(0x0B9AAE60))
    thunk.resume(0x063D289A)
    stock_replay(thunk, 3)

    for site, original, kind, disp_offset in _READS:
        thunk = begin(site, original, kind, "status")
        thunk.emit("85c0")
        thunk.rel("0f85", "reject")
        stock_replay(thunk, disp_offset)

    # Validate all originals before making any changes to the caller's image.
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
