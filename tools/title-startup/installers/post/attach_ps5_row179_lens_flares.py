"""Byte-checked row-179 lens-flare attachment."""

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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_PE = 0x10000
_GRAPHICS = b"skylinevice_prepare_startup_lens_flares"
_COMPUTE = b"skylinevice_prepare_startup_lens_flares_compute"
_WARMUP = b"skylinevice_publish_startup_lens_flares"
_RETIRE = b"skylinevice_retire_startup_lens_flares"
_GRAPHICS_NATIVE = b"skylinevice_startup_lens_flares_native"
_COMPUTE_NATIVE = b"skylinevice_startup_lens_flares_compute_native"
EXPORTS = (_GRAPHICS, _COMPUTE, _WARMUP, _RETIRE, _GRAPHICS_NATIVE, _COMPUTE_NATIVE)


def install_row179_lens_flares(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    """Append relocatable startup call-site bridges for the native owners."""
    iat = {name: export_iat_rva(name) for name in EXPORTS}

    def install(elf, stock, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        emit(thunk, bytes.fromhex(stock))
        app_retarget(elf + _PE, stock, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def replay(elf, thunk, original, *, rip=None):
        if original[0] == 0xE8:
            thunk.stock_call(elf, original)
        else:
            end = elf + _PE + len(original)
            if rip is not None:
                emit_rip(thunk, original, rip, end + struct.unpack_from("<i", original, rip)[0])
            else:
                thunk.code.extend(original)
            thunk.rel("e9", end)

    def emit_rip(thunk, original, offset, target):
        instruction = len(thunk.code)
        thunk.code.extend(original)
        struct.pack_into("<i", thunk.code, instruction + offset,
                         target - thunk.base - len(thunk.code))

    def status_cut(elf, stock, symbol, rejoin, *, arguments="", scoped=False,
                   live_out=None):
        def emit(thunk, original):
            thunk.code.extend(_SAVE)
            thunk.raw(arguments)
            thunk.rel("488d3d", 0)
            thunk.rel("ff15", iat[symbol])
            thunk.raw("83f801")
            native = thunk.branch("0f84")
            thunk.raw("85c074020f0b")
            thunk.code.extend(_RESTORE)
            replay(elf, thunk, original)
            thunk.bind([native])
            thunk.code.extend(_RESTORE)
            if scoped:
                thunk.rel("e8", sym("ArenaAttachSite1238") + _PE)
                thunk.raw("ff88000c0000")  # Balance the original work scope.
            if live_out is not None:
                live_out(thunk)
            thunk.rel("e9", rejoin + _PE)

        install(elf, stock, emit)

    status_cut(sym("RequireRetailLensFlaresEffect"), "e87bed69fd", _GRAPHICS, sym("Row179LensFlaresRow179LensFlaresSite2"), scoped=True,
               live_out=lambda thunk: thunk.rel("668b05", sym("Row179LensFlaresRow179LensFlaresGlobal18")))
    # 062AA35D remains the real stock call into the nested compute setup.
    status_cut(sym("Row179LensFlaresRow179LensFlaresAnchor3"), "e89a42fb00", _COMPUTE, sym("Row179LensFlaresRow179LensFlaresSite4"), scoped=True)
    # 025228C0 still invokes the sweep callback with its actual receiver.
    status_cut(sym("Row179LensFlaresRow179LensFlaresAnchor5"), "488b43080fb64b10", _WARMUP, sym("Row179LensFlaresRow179LensFlaresSite6"),
               arguments="4889de4489e24489f1",
               live_out=lambda thunk: thunk.rel("488b0d", sym("Row179SweepCanary")))

    def retire(thunk, original):
        thunk.code.extend(_SAVE)
        thunk.rel("488d3d", 0)
        thunk.rel("ff15", iat[_RETIRE])
        thunk.raw("83f80176020f0b")
        thunk.code.extend(_RESTORE)
        replay(sym("Row179LensFlaresRow179LensFlaresAnchor7"), thunk, original, rip=3)

    install(sym("Row179LensFlaresRow179LensFlaresAnchor7"), "48833dbbb2a50500", retire)

    def format_header(thunk, original):
        thunk.raw("488d6424809c50")
        thunk.rel("488b05", iat[_GRAPHICS_NATIVE])
        thunk.raw("803800")
        stock = [thunk.branch("0f84")]
        thunk.rel("488d05", sym("Row179LensFlaresFormatHeaderGlobal12"))
        thunk.raw("4839c3")
        stock.append(thunk.branch("0f85"))
        # Native recipes still require the real first target's stock header.
        thunk.raw("4885c975020f0b")
        thunk.raw("488b81880000004885c075020f0b")
        thunk.raw("4883380075020f0b")
        thunk.bind(stock)
        thunk.raw("589d488da42480000000")
        replay(sym("Row179LensFlaresRow179LensFlaresAnchor8"), thunk, original)

    install(sym("Row179LensFlaresRow179LensFlaresAnchor8"), "488b8188000000", format_header)

    def guard(elf, stock, owner, *, rip=None, phase=False):
        def emit(thunk, original):
            thunk.raw("488d6424809c50")  # Preserve the red zone, flags and RAX.
            thunk.rel("488b05", iat[owner])
            thunk.raw("803800")
            allow = [thunk.branch("0f84")]
            if phase:
                end = elf + _PE + len(original)
                emit_rip(thunk, original, rip, end + struct.unpack_from("<i", original, rip)[0])
                allow.append(thunk.branch("0f85"))
            thunk.raw("0f0b")
            thunk.bind(allow)
            thunk.raw("589d488da42480000000")
            replay(elf, thunk, original, rip=rip)

        install(elf, stock, emit)

    guard(sym("Row179LensFlaresRow179LensFlaresAnchor9"), "554889e54157", _GRAPHICS_NATIVE)
    for elf, stock in (
        (sym("Row179LensFlaresRow179LensFlaresAnchor14"), "488b3d523fc605"),
        (sym("Row179LensFlaresRow179LensFlaresAnchor15"), "488b3dbe36c605"),
        (sym("Row179LensFlaresRow179LensFlaresAnchor16"), "488b3d3300c605"),
        (sym("Row179LensFlaresRow179LensFlaresAnchor17"), "488b3db5f9c505"),
    ):
        guard(elf, stock, _GRAPHICS_NATIVE, rip=3)
    guard(sym("Row179LensFlaresRow179LensFlaresAnchor10"), "833db342120502", _COMPUTE_NATIVE, rip=2, phase=True)
