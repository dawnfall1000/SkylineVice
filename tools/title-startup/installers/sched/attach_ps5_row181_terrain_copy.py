"""Terrain warmup copy: two equivalent stock call paths, one typed recorder."""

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
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall

EXPORTS = (b"skylinevice_row181_terrain_copy", b"skylinevice_dispatch_texture_compression")
# r53-g5: 0354CEE6 is the per-frame BA20 compression call (three page sources per frame inside
# UpdateTerrainVirtualTextureState); it shares the register convention rdi=job rsi=src edx=mip rcx=override.
COMPRESSION = ((0x03745536, "e8a5070000"), (0x02BB7577, "e864e7b800"), (0x0354CEE6, "e8f58d1f00"))
WARMUP = ((0x03745721, "e8da51b2fc"), (0x03745CA4, "e8574cb2fc"))
FRAME = (0x0354D139, "e8c2d7d1fc")
WINDOWS = WARMUP + (FRAME,)
ANCHORS = (
    (0x037455F4, "0fb742383d080100000f8258010000"),  # nonempty page-loop gate
    (0x0374568B, "0fb64858488b44c818488b0d6d63c208"),  # atlas/BC0 identity
    (0x037456F4, "48c7458401000000"),
    (0x0374571A, "c6872421010001"),
    (0x03745C05, "0fb64858488b44c818488b0df35dc208"),
    (0x03745C9D, "c6872421010001"),
    (0x09AB28F0, "00000000000000000000000042000000"),
    (0x0354A541, "0fb7055e1de2084885c0742e488b0d0c15e208"),  # BA60 semantic
    (0x0354A563, "48898cd7c0390000"),
    (0x0026A945, "8b9f90e60100"),
    (0x0354CFE6, "4d63be980100004d85ff"),   # selected job batch nonempty
    (0x0354D007, "4c8b1d12eae108"),         # source atlas shell cell
    (0x0354D0AB, "498b84c158190100"),       # selected destination backing
    (0x0354D13E, "4983c510"),               # next 16-byte request
)


def copy_thunk(base, site, raw, iat):
    t = _Thunk(base, _pe(site), raw, {"copy": iat})
    t.emit("4c8b9c2400020000")             # saved GPR spill
    t.emit("498b5320498b4b284d8b4330")     # rdx=old rdi; rcx=old rsi; r8=old rdx
    t.emit(b"\xbe" + (site + 5).to_bytes(4, "little"))
    t.image()
    t.call("copy")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume()
    t.at("stock")
    t.restore()
    stock = _StockCall(t.base + len(t.code))
    stock.stock_call(site, t.original)  # keeps original return, targets shared COPY entry
    t.emit(stock.code)
    return t.finish()


def compression_thunk(base, site, raw, iat):
    t = _Thunk(base, _pe(site), raw, {"dispatch": iat})
    t.emit("4c8b9c2400020000")  # saved spill; preserve destination/source/mip/override
    t.emit("498b7320498b5328418b4b304d8b4338")
    t.emit(b"\x41\xb9" + (site + 5).to_bytes(4, "little"))
    t.image()
    t.call("dispatch")
    t.emit("4885c0")
    t.rel("0f84", "stock")
    t.emit("4883f802")
    t.rel("0f84", "reject")
    t.rel("0f87", "native")
    t.emit("31c0")   # admitted stock failure
    t.at("native")
    t.keep_result()
    t.restore()
    t.resume()
    t.at("stock")
    t.restore()
    stock = _StockCall(t.base + len(t.code))
    stock.stock_call(site, t.original)
    t.emit(stock.code)
    return t.finish()


def install_row181_terrain_copy(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for va, raw in WINDOWS + ANCHORS + COMPRESSION:
        expected = bytes.fromhex(raw)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f"unexpected terrain page-copy bytes at ELF {va:08x}")
    code, patches = bytearray(), []
    iat = export_iat_rva(EXPORTS[0])
    for va, raw in WINDOWS:
        base = scene_code_rva + len(scene_code) + len(code)
        code.extend(copy_thunk(base, va, raw, iat))
        patches.append((_pe(va), raw, base, b"\xe9"))
    for va, raw in COMPRESSION:
        base = scene_code_rva + len(scene_code) + len(code)
        code.extend(compression_thunk(base, va, raw, export_iat_rva(EXPORTS[1])))
        patches.append((_pe(va), raw, base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
