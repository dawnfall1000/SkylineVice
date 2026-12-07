"""Detached enrollment of four C11 aliases; no competing primitive entry cut."""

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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.sched.attach_ps5_row180_hair_recipes import _original_call

EXPORTS = (b"skylinevice_row180_post_weather_c11_alias",)
CUTS = {
    sym("Row180PostWeatherCutsSite1"): "e8a80136fe",  # explicit mutable SRGB -> UNORM
    sym("Row180PostWeatherCutsSite2"): "e8c60036fe",  # 01BC9700: exact default request
    sym("Row180PostWeatherCutsSite3"): "e8660036fe",
    sym("Row180PostWeatherCutsSite4"): "e8060036fe",
}
# Reads are already inside the 0x3D access procedure; teardown has loaded the
# matching root to R14, but has not entered either stock destructor.
READS = {
    sym("LoadFirstC11AliasForTrackedAccess"): "4c8b2dce73a105",
    sym("Row180PostWeatherReadsSite6"): "4c8b25cf73a105",
    sym("Row180PostWeatherReadsSite7"): "4c8b05d073a105",
    sym("Row180PostWeatherReadsSite8"): "4c8b0dd173a105",
}
RETIRES = {
    sym("Row180PostWeatherRetiresSite9"): "4c8b3d64f6a305",
    sym("Row180PostWeatherRetiresSite10"): "4c8b3dfbf5a305",
    sym("Row180PostWeatherRetiresSite11"): "4c8b3d8cf5a305",
    sym("Row180PostWeatherRetiresSite12"): "4c8b3d1df5a305",
}
ANCHORS = {
    sym("Row180PostWeatherAnchorsSite13"): "4889dfe89325d0fa",
    sym("Row180PostWeatherAnchorsSite14"): "4d85ed7442",
    sym("Row180PostWeatherAnchorsSite15"): "4d85e47445",
    sym("Row180PostWeatherAnchorsSite16"): "4d85c07442",
    sym("Row180PostWeatherAnchorsSite17"): "4d85c97442",
    sym("Row180PostWeatherAnchorsSite18"): "4c8b352bf6a305",
    sym("Row180PostWeatherAnchorsSite19"): "4c8b35c2f5a305",
    sym("Row180PostWeatherAnchorsSite20"): "4c8b3553f5a305",
    sym("Row180PostWeatherAnchorsSite21"): "4c8b35e4f4a305",
    sym("Row180NestedSubsurfaceThirdAnchorsAnchor11"): "e83b2b39fd",
    sym("Row180P2C11ContAnchorsSite9"): "554889e5",
    sym("Row180PostWeatherAnchorsSite24"): "4889050e656b08", sym("Row180PostWeatherAnchorsSite25"): "48890512656b08",
    sym("Row180PostWeatherAnchorsSite26"): "488905c7646b08", sym("Row180PostWeatherAnchorsSite27"): "4c893571646b08",
    sym("Row180PostWeatherAnchorsSite28"): "4889056f646b08", sym("Row180PostWeatherAnchorsSite29"): "4c893519646b08",
    sym("Row180PostWeatherAnchorsSite30"): "48890517646b08", sym("Row180PostWeatherAnchorsSite31"): "4c8935c1636b08",
    sym("PrimTextureviewAnchorsAnchor12"): "488b7f08488d75d0e81e000000",
    sym("PrimaryCompanionViewRequestSeed"): "02000000000000000f00000000000000",
}


def install_row180_post_weather(scene_code, scene_rva, export_iat_rva,
                                 retarget, read_bytes, *, enable=False):
    """The producer, access and pre-root retire cuts arm as one unit."""
    for va, hex_original in (ANCHORS | CUTS | READS | RETIRES).items():
        expected = bytes.fromhex(hex_original)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f"Unexpected post-weather C11 bytes at ELF {va:#010x}")
    if not enable:
        return
    code, patches = bytearray(), []
    for va, original in CUTS.items():
        dst = scene_rva + len(scene_code) + len(code)
        t = _Thunk(dst, _pe(va), original, {'alias': export_iat_rva(EXPORTS[0])})
        t.rel('488d05', _pe(sym("Row180NestedSubsurfaceThirdSite6")))
        t.emit('48394508')  # exact original caller of 03869510
        t.rel('0f85', 'stock')
        t.emit('4989d04889f14889fa')  # R8=old RDX, RCX=old RSI, RDX=old RDI
        t.emit(b'\xbe' + va.to_bytes(4, 'little'))
        t.image()
        t.call('alias')
        t.emit('83f801')
        t.rel('0f82', 'stock')
        t.rel('0f87', 'reject')
        t.emit('31c0')
        t.keep_result()
        t.restore()
        t.resume()  # original store of the now-null guest alias
        t.at('stock')
        t.restore()
        _original_call(t, sym("ConstructTextureViewOfExistingBacking") if va == sym("Row180PostWeatherCutsSite1") else sym("ConstructDefaultAliasOfViewBacking"))
        code.extend(t.finish())
        patches.append((_pe(va), original, dst, b'\xe9'))
    for va, original in (READS | RETIRES).items():
        dst = scene_rva + len(scene_code) + len(code)
        t = _Thunk(dst, _pe(va), original, {'alias': export_iat_rva(EXPORTS[0])})
        t.emit('4c89f2' if va in RETIRES else '31d2')  # root (R14) at teardown
        t.emit('31c94531c0')
        t.emit(b'\xbe' + va.to_bytes(4, 'little'))
        t.image()
        t.call('alias')
        t.emit('83f801')
        t.rel('0f87', 'reject')
        # Stock gets the actual guest cell. Native has verified it is null;
        # its stock successors skip console hazards and alias destruction.
        t.restore()
        t.replay(3, 7)
        code.extend(t.finish())
        patches.append((_pe(va), original, dst, b'\xe9'))
    for patch in patches:
        retarget(*patch)
    scene_code.extend(code)
