"""Checked row 180 half/quarter texture and same-backing view producers.

The native prepare owns the root and explicit alias as a single transaction.
Guest slots remain null for native owners. Stock receives its original return
address, arguments and conditional view path whenever the pair is not ours.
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
    "prepare": b"skylinevice_prepare_row180_scaled_target",
    "owners": b"skylinevice_startup_row180_scaled_targets_native",
    "retire": b"skylinevice_retire_row180_scaled_target",
}
EXPORTS = tuple(_SYMBOLS.values())

# ELF VAs: (root CALL, original bytes).
_PAIRS = (
    (0x041FFD6B, "e8d0679cfd"),  # B9AB658 / B9AB660
    (0x041FFF5B, "e8e0659cfd"),  # B9AB668 / B9AB670
)

# The initial load in each teardown pair precedes both stock releases and
# clears. The native retire must drop the alias before releasing the root.
_TEARDOWN = (
    (0x063D1D1B, "488b1d36995d05", 0x0B9AB658),
    (0x063D1D82, "488b1ddf985d05", 0x0B9AB668),
)

# Direct RIP-relative references across the executable PT_LOAD, excluding
# the paired producer/recreation and teardown loads above. These paths bind
# descriptor shells, read dispatch dimensions or forward a view to a pass.
_READS = (
    (0x0325F3B0, "488b05a9c27408", 0),
    (0x0325F485, "488b0dd4c17408", 0),
    (0x0325F60A, "488b0547c07408", 0),
    (0x036A53B7, "488b159a623008", 0),
    (0x0629EFE2, "4c8b2d87c67005", 1),
    (0x063068F2, "488b055f4d6a05", 0),
    (0x063361FC, "488b0d55546705", 0),
    (0x06336260, "488b0501546705", 1),
    (0x063384EB, "488b0d66316705", 0),
    (0x06338545, "488b0d1c316705", 1),
    (0x06338829, "488b0d282e6705", 0),
)

_ROOT_ARGS = ("4c8d83c0000000c5f857c031ff31f64c89f24531c9"
              "664489396689410266c741040100c6410a01c74106011aff00"
              "66c7410b0000c6410d00c4c17811006a006888000000")
_VIEW_PREFIX = "4883c4104989c64885c0746b"
_VIEW_RECIPE = ("c5f8118390000000c783a0000000ff0f000048c783a400000000000000"
                "410fb646134883f837771448b90000100000018000480fa3c1")
_VIEW_ARGS = "498b7e08488db390000000"
_ANCHORS = (
    (0x041FFC44, "4c8b350dba7a07"),
    (0x041FFD21, "488d4b60d1e8" + _ROOT_ARGS),
    (0x041FFD70, _VIEW_PREFIX + "c5f81005dc0e8b05488b15d5b87a07" + _VIEW_RECIPE
     + "0f82e004000083f8760f84d7040000" + _VIEW_ARGS
     + "e8a0999cfd48890579b87a074c89356ab87a07"),
    (0x041FFE2C, "4c8b3535b87a07"),
    (0x041FFF09, "4c8b2598a01e06488d4b60c1e802" + _ROOT_ARGS),
    (0x041FFF60, _VIEW_PREFIX + "c5f81005ec0c8b05488b15f5b67a07" + _VIEW_RECIPE
     + "0f82fc02000083f8760f84f3020000" + _VIEW_ARGS
     + "e8b0979cfd48890599b67a074889e04c8d8390000000c5f857c04c89357cb67a07"),
    # Formats 20, 40, 55 and 0x76 set alias recipe byte +0x18 before
    # entering the same stock view call; format 0x1a does not.
    (0x042002A7, "c683a800000001e91dfbffffc683a800000001e901fdffff"),
    (0x09AB0C60, "02000000000000000f00000000000000"),
    (0x01BC65A8, "4885db0f85d1040000"),
    (0x01BC6A82, "4c8b7b084889d74889ce4c8d5dc0ba01000000b9020000004989c0"
     "4157415241536a00e8661300004883c4204989c64885c00f8537feffffcd41"),
    (0x01BCB387, "cd4131dbe91efbffff"),
    (0x01BC97A8, "4885ff0f84fa030000"),
    (0x01BC9A4A, "4c89f7e85e2000004d89f4e933feffff"),
    (0x063D1D22, "4c8b3537995d054d85f67447"),
    (0x063D1D60, "4c89f7e8489d7ffbbe200000004c89f7e82b2ffdf94885db74084889dfe8cecf5ffd"),
    (0x063D1D89, "4c8b35e0985d0531c0488905c7985d05488905b8985d054d85f67447"),
    (0x063D1DD7, "4c89f7e8d19c7ffbbe200000004c89f7e8b42efdf94885db74084889dfe857cf5ffd"
     "488b1d98c1b90531c048890567985d0548890558985d05"),
)


def install_row180_scaled_targets(scene_code, scene_code_rva, export_iat_rva,
                                  app_retarget, read_bytes):
    """Append checked SysV producer, retirement and legacy-reader detours.

    prepare(image, call_elf, desc, clear, prior_root, usage) returns 0 for
    stock, 1 for native, and 3 for stock-style allocation failure. Other
    results reject. retire(image, root_slot_elf) accepts only 0 or 1. The
    owner mask is a data export, with a bit for each pair.
    """
    base = scene_code_rva + len(scene_code)
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 scaled-target bytes at ELF {site:#010x}")

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def invoke(thunk, argument, key):
        thunk.image()
        thunk.emit(b"\xbe" + struct.pack("<I", argument))
        thunk.call(key)

    def guard(thunk, index):
        thunk.test_mask("owners", 1 << index)
        thunk.rel("0f85", "reject")

    for site, original in _ANCHORS:
        check(site, original)

    for index, (site, original) in enumerate(_PAIRS):
        thunk = begin(site, original)
        # Validate pointers before dereferencing the caller's local recipes.
        # The saved spill pointer lies 0xd0 below the original pre-CALL RSP.
        thunk.emit("4c8b9c2400020000"  # mov r11,[rsp+0x200]
                   "4c8d93c0000000"    # lea r10,[rbx+0xc0]
                   "4d39d0")          # cmp r8,r10
        thunk.rel("0f85", "check_stock")
        thunk.emit("4c8d5360")  # lea r10,[rbx+0x60]
        for compare in ("4885ff", "4885f6", "4c39d1", "4d85c9",
                        "4983bbd800000000"):
            thunk.emit(compare)
            thunk.rel("0f85", "check_stock")
        thunk.emit("4989d24889ca4c89c14d89d0458b8bd0000000")
        # RDX = descriptor, RCX = clear metadata, R8 = prior guest root,
        # R9D = usage from the first stack argument (positive disp32).
        invoke(thunk, site, "prepare")
        thunk.emit("83f801")
        thunk.rel("0f82", "stock")
        thunk.rel("0f84", "native")
        thunk.emit("83f803")
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.emit("b800000000cd41")  # Allocation failed: stock assertion, then null.
        thunk.resume()
        thunk.at("native")
        # The native pair already exists. The original guest null branch
        # publishes a null root and leaves the (already null) alias intact.
        thunk.restore()
        thunk.emit("b800000000")
        thunk.resume()
        thunk.at("check_stock")
        # Do not let a conflicting stock probe use a missing native shell.
        guard(thunk, index)
        thunk.at("stock")
        thunk.restore()
        call = _StockCall(thunk.base + len(thunk.code))
        call.stock_call(site, thunk.original)
        thunk.emit(call.code)
        fragment.extend(thunk.finish())

    for site, original, root_slot in _TEARDOWN:
        thunk = begin(site, original)
        invoke(thunk, root_slot, "retire")
        thunk.emit("83f801")
        thunk.rel("0f87", "reject")
        thunk.restore()
        thunk.replay(3, len(thunk.original))
        fragment.extend(thunk.finish())

    for site, original, index in _READS:
        thunk = begin(site, original)
        guard(thunk, index)
        thunk.restore()
        thunk.replay(3, len(thunk.original))
        fragment.extend(thunk.finish())

    # Check every source window before modifying caller-owned outputs.
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
