"""Detached enrollment of four C11 aliases; no competing primitive entry cut."""

from attach_ps5_row188_189 import _Thunk, _pe
from attach_ps5_row180_hair_recipes import _original_call

EXPORTS = (b"skylinevice_row180_post_weather_c11_alias",)
CUTS = {
    0x038695D3: "e8a80136fe",  # explicit mutable SRGB -> UNORM
    0x03869635: "e8c60036fe",  # 01BC9700: exact default request
    0x03869695: "e8660036fe",
    0x038696F5: "e8060036fe",
}
ANCHORS = {
    0x064D69D0: "e83b2b39fd",
    0x03869510: "554889e5",
    0x038695AB: "4889050e656b08", 0x038695E7: "48890512656b08",
    0x0386963A: "488905c7646b08", 0x03869650: "4c893571646b08",
    0x0386969A: "4889056f646b08", 0x038696B0: "4c893519646b08",
    0x038696FA: "48890517646b08", 0x03869710: "4c8935c1636b08",
    0x01BC9755: "488b7f08488d75d0e81e000000",
    0x09AB0C60: "02000000000000000f00000000000000",
}


def install_row180_post_weather(scene_code, scene_rva, export_iat_rva,
                                 retarget, read_bytes, *, enable=False):
    """Leave disabled until both placement/readers and retirement use the native aliases."""
    for va, hex_original in (ANCHORS | CUTS).items():
        expected = bytes.fromhex(hex_original)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f"Unexpected post-weather C11 bytes at ELF {va:#010x}")
    if not enable:
        return
    code, patches = bytearray(), []
    for va, original in CUTS.items():
        dst = scene_rva + len(scene_code) + len(code)
        t = _Thunk(dst, _pe(va), original, {'alias': export_iat_rva(EXPORTS[0])})
        t.rel('488d05', _pe(0x064D69D5))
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
        _original_call(t, 0x01BC9780 if va == 0x038695D3 else 0x01BC9700)
        code.extend(t.finish())
        patches.append((_pe(va), original, dst, b'\xe9'))
    for patch in patches:
        retarget(*patch)
    scene_code.extend(code)
