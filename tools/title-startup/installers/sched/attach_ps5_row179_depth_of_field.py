"""Original DepthOfField initialization, native resources, and render guards."""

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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE

_PE = 0x10000
_PREPARE = b"skylinevice_prepare_startup_depth_of_field"
_ALLOCATE = b"skylinevice_allocate_startup_depth_of_field"
_QUAD = b"skylinevice_create_startup_depth_of_field_quad"
_RETIRE = b"skylinevice_retire_startup_depth_of_field"
_ACTIVE = b"skylinevice_startup_depth_of_field_native"
EXPORTS = (_PREPARE, _ALLOCATE, _QUAD, _RETIRE, _ACTIVE)


def install_row179_depth_of_field(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Append stock-byte-checked DepthOfField detours after the stock Autofocus call."""
    iat = {name: export_iat_rva(name) for name in EXPORTS}

    def install(site, opcode, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        emit(thunk, bytes.fromhex(opcode))
        app_retarget(site + _PE, opcode, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def reflection(thunk, before):
        thunk.code.extend(_SAVE)
        thunk.rel("488d05", 0x025CFF66 + _PE)
        thunk.raw("48394508")  # caller of 025CFFB0
        stock = [thunk.branch("0f85")]
        thunk.raw("4c8b5500")  # caller's frame pointer
        thunk.rel("488d05", 0x040253BB + _PE)
        thunk.raw("49394208")  # caller of 025CFF10
        stock.append(thunk.branch("0f85"))
        thunk.rel("e8", 0x08547E90 + _PE)  # actual final/final_aco policy
        thunk.raw("0fb6d04889de")  # EDX=policy, RSI=RBX subobject
        thunk.rel("488d3d", 0)
        thunk.rel("ff15", iat[_PREPARE])
        thunk.raw("85c0")
        stock.append(thunk.branch("0f84"))
        thunk.raw("83f801")
        true = thunk.branch("0f84")
        thunk.raw("83f803")
        false = thunk.branch("0f84")
        thunk.raw("83f804")
        missing = thunk.branch("0f84")
        thunk.raw("0f0b")
        thunk.bind([true])
        thunk.code.extend(_RESTORE)
        thunk.raw("41bc01000000b801000000")
        thunk.rel("e9", 0x025CFFFF + _PE)
        thunk.bind([false])
        thunk.code.extend(_RESTORE)
        thunk.raw("41bc0100000031c0")
        thunk.rel("e9", 0x025CFFFF + _PE)
        thunk.bind([missing])
        thunk.code.extend(_RESTORE)
        thunk.raw("4531e431c0")
        thunk.rel("e9", 0x025CFFFF + _PE)
        thunk.bind(stock)
        thunk.code.extend(_RESTORE)
        thunk.stock_call(0x025CFFE8, before)

    install(0x025CFFE8, "e8f3000000", reflection)

    def resource(site, opcode, symbol, arguments, site_opcode):
        def emit(thunk, before):
            thunk.code.extend(_SAVE)
            thunk.raw(arguments)
            thunk.raw(site_opcode)
            thunk.code.extend(struct.pack("<I", site))
            thunk.rel("488d3d", 0)
            thunk.rel("ff15", iat[symbol])
            thunk.raw("85c0")
            stock = thunk.branch("0f84")
            thunk.raw("83f801")
            true = thunk.branch("0f84")
            thunk.raw("83f803")
            false = thunk.branch("0f84")
            if site == 0x025D0022:
                thunk.raw("83f8057502cd41")
            thunk.raw("0f0b")
            for label, eax in ((true, "b801000000"), (false, "31c0")):
                thunk.bind([label])
                thunk.code.extend(_RESTORE)
                thunk.raw(eax)
                thunk.rel("e9", site + _PE + 5)
            thunk.bind([stock])
            thunk.code.extend(_RESTORE)
            thunk.stock_call(site, before)

        install(site, opcode, emit)

    # Move width/height to ECX/R8D before replacing RDI/RSI.
    resource(0x025D000B, "e8a0010000", _ALLOCATE, "89f94189f04889d6", "ba")
    resource(0x025D0016, "e8a5530000", _ALLOCATE, "4889fe31c94531c0", "ba")
    resource(0x025D0022, "e8c96b5fff", _ALLOCATE, "4889fe31c94531c0", "ba")
    # RDX=original shell, RCX=original source descriptor, RSI=quad.
    resource(0x02C20D55, "e816e6ffff", _QUAD, "4889fa4c89c14889de", "41b8")
    resource(0x02C20DE6, "e885e5ffff", _QUAD, "4889fa4c89c14889de", "41b8")

    def retire(thunk, before):
        thunk.code.extend(_SAVE)
        thunk.rel("488d3d", 0)
        thunk.rel("ff15", iat[_RETIRE])
        thunk.raw("85c074020f0b")
        thunk.code.extend(_RESTORE)
        site_end = 0x064B1E47 + _PE
        thunk.rel("488b1d", site_end + struct.unpack("<i", before[3:])[0])
        thunk.rel("e9", site_end)

    install(0x064B1E40, "488b1db1c0ab05", retire)

    def callback_guard(thunk, before):
        thunk.raw("488d6424809c50")
        thunk.rel("488b05", iat[_ACTIVE])
        thunk.raw("80380074020f0b")
        thunk.raw("589d488da42480000000")
        thunk.code.extend(before)
        thunk.rel("e9", 0x062A3EE6 + _PE)

    # 040253C6 publishes this descriptor-binding callback at receiver+0x170.
    install(0x062A3EE0, "554889e54157", callback_guard)

    # The title's resize and draw predicates precede all these callsites.
    # Consumers must acquire the native owner and retain it through the fence.
    for site, opcode in (
        (0x064B0CE0, "e80b2bdfff"),
        (0x03839B74, "e8c7cda602"),
        (0x0383BC5E, "e8ddaca602"),
        (0x0383BD05, "e836aca602"),
        (0x0383BD10, "e89bafa602"),
        (0x0383BD7F, "e87cb0a602"),
        (0x03841072, "e8b92fa602"),
    ):
        def guard(thunk, before):
            thunk.raw("488d6424809c50")
            thunk.rel("488b05", iat[_ACTIVE])
            thunk.raw("80380074020f0b")
            thunk.raw("589d488da42480000000")
            thunk.stock_call(site, before)

        install(site, opcode, guard)
