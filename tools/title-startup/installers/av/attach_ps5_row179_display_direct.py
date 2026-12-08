"""Frame-binding reader fences of the 03FCFED0 direct display bank (cut rework phase 2)."""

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

# Cut rework phase 2: 03FCFED0 runs stock. Its 0386A690 calls reach the keyed owner, which
# publishes the native images under the stock backings, and the teardown 062B4570 runs stock.
# Only the frame-binding reader fences stay (recipe class 4: their stock continuation reaches
# the thread render context); each refuses only while its slot's record has a native image.
_SYMBOLS = {
    "guard": b"skylinevice_guard_display_direct_use",
}
EXPORTS = tuple(_SYMBOLS.values())


def install_row179_display_direct(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    iats = {key: export_iat_rva(name) for key, name in _SYMBOLS.items()}

    def install(elf, stock, symbol, arguments=b"", relocation=None):
        base = scene_code_rva + len(scene_code)
        t = _Thunk(base, _pe(elf), stock, iats)
        t.emit(arguments)
        t.image()
        t.call(symbol)
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(*(relocation or ()))
        code = t.finish()
        app_retarget(_pe(elf), stock, base, b"\xe9")
        scene_code.extend(code)

    def guard(site, stock, slot, relocation):
        arguments = b"\xbe" + struct.pack("<I", slot) + b"\xba" + struct.pack("<I", site)
        install(site, stock, "guard", arguments, relocation)

    # These branches enter stock frame binding. Earlier recipe construction
    # merely consumes logical root dimensions and format.
    for site, stock, slot in (
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor7"), "4c8b05319e620a", sym("Row179DisplayDirectRow179DisplayDirectGlobal8")),
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor9"), "488b157c676d08", sym("Row179DisplayDirectRow179DisplayDirectGlobal10")),
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor11"), "4c8b3df1dd6c08", sym("Row179DisplayDirectRow179DisplayDirectGlobal12")),
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor13"), "488b156c8e6c08", sym("Row179DisplayDirectRow179DisplayDirectGlobal14")),
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor15"), "488b0d9e7a6c08", sym("Row179DisplayDirectRow179DisplayDirectGlobal16")),
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor17"), "488b0501186c08", sym("Row179DisplayDirectRow179DisplayDirectGlobal18")),
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor19"), "488b051af76b08", sym("Row179DisplayDirectRow179DisplayDirectGlobal18")),
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor21"), "488b05918d6b08", sym("Row179DisplayDirectRow179DisplayDirectGlobal22")),
    ):
        guard(site, stock, slot, (3, 7))

    # 062B3420 copies the title arrays first, then filters its five recipe
    # elements by weight and mode. Guard only the selected binding calls.
    for callee, sites, slots in (
        (sym("Row179DisplayDirectRow179DisplayDirectSite23"), (sym("Row179DisplayDirectRow179DisplayDirectSite34"), sym("Row179DisplayDirectRow179DisplayDirectSite35"), sym("Row179DisplayDirectRow179DisplayDirectSite36"), sym("Row179DisplayDirectRow179DisplayDirectSite37")), (sym("Row179DisplayDirectRow179DisplayDirectGlobal29"),) * 4),
        (sym("Row179DisplayDirectRow179DisplayDirectSite24"), (sym("Row179DisplayDirectRow179DisplayDirectSite38"), sym("Row179DisplayDirectRow179DisplayDirectSite39"), sym("Row179DisplayDirectRow179DisplayDirectSite40"), sym("Row179DisplayDirectRow179DisplayDirectSite41"), sym("Row179DisplayDirectRow179DisplayDirectSite42")), (sym("Row179DisplayDirectRow179DisplayDirectGlobal29"),) * 5),
        (sym("Row179DisplayDirectRow179DisplayDirectSite25"), (sym("Row179DisplayDirectRow179DisplayDirectSite43"), sym("Row179DisplayDirectRow179DisplayDirectSite44"), sym("Row179DisplayDirectRow179DisplayDirectSite45"), sym("Row179DisplayDirectRow179DisplayDirectSite46"), sym("Row179DisplayDirectRow179DisplayDirectSite47"),
                      sym("Row179DisplayDirectRow179DisplayDirectSite48"), sym("Row179DisplayDirectRow179DisplayDirectSite49"), sym("Row179DisplayDirectRow179DisplayDirectSite50"), sym("Row179DisplayDirectRow179DisplayDirectSite51")),
         tuple(sym("Row179DisplayDirectRow179DisplayDirectGlobal54") + 8 * level for level in (0, 1, 2, 3, 4, 0, 2, 3, 4))),
    ):
        for site, slot in zip(sites, slots, strict=True):
            stock = b"\xe8" + struct.pack("<i", callee - site - 5)
            guard(site, stock.hex(), slot, (1, 5))

    for site, stock, slot in (
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor26"), "e849789ffc", sym("Row179DisplayDirectRow179DisplayDirectGlobal27")),
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor28"), "e870e7a402", sym("Row179DisplayDirectRow179DisplayDirectGlobal29")),
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor30"), "e8abe7a402", sym("Row179DisplayDirectRow179DisplayDirectGlobal29")),
        (sym("Row179DisplayDirectRow179DisplayDirectAnchor32"), "e8f7e1a402", sym("Row179DisplayDirectRow179DisplayDirectGlobal33")),
    ):
        guard(site, stock, slot, (1, 5))

    # Leave the following call's separately owned TelescopicSight guard in place.
    guard(sym("Row179DisplayDirectRow179DisplayDirectAnchor5"), "31c94531c0", sym("Row179DisplayDirectRow179DisplayDirectGlobal29"), None)
