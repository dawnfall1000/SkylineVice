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


from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall

EXPORTS = (b"skylinevice_row181_terrain_copy", b"skylinevice_dispatch_texture_compression")
# r53-g5: 0354CEE6 is the per-frame BA20 compression call (three page sources per frame inside
# UpdateTerrainVirtualTextureState); it shares the register convention rdi=job rsi=src edx=mip rcx=override.
# r393: 02BB7577 (CallRunTextureCompressionMipComputeJob_DecorationList) is inside
# ProcessRetailDecorationSceneLists, behind its native entry cut; no longer patched.
COMPRESSION = ((sym("CallTextureCompressionMipZeroForTerrainWarmup"), "e8a5070000"), (sym("Row181TerrainCopyCompressionAnchor4"), "e8f58d1f00"))
WARMUP = ((sym("Row181TerrainConsumersAnchorsAnchor23"), "e8da51b2fc"), (sym("Row181TerrainCopyWarmupAnchor6"), "e8574cb2fc"))
FRAME = (sym("CopyTerrainAtlasJobRegionsCall"), "e8c2d7d1fc")
WINDOWS = WARMUP + (FRAME,)
ANCHORS = (
    (sym("Row181TerrainCopyAnchorsAnchor7"), "0fb742383d080100000f8258010000"),  # nonempty page-loop gate
    (sym("Row181TerrainConsumersAnchorsAnchor22"), "0fb64858488b44c818488b0d6d63c208"),  # atlas/BC0 identity
    (sym("Row181TerrainCopyAnchorsAnchor9"), "48c7458401000000"),
    (sym("Row181TerrainCopyAnchorsAnchor10"), "c6872421010001"),
    (sym("Row181TerrainCopyAnchorsAnchor11"), "0fb64858488b44c818488b0df35dc208"),
    (sym("Row181TerrainCopyAnchorsAnchor12"), "c6872421010001"),
    (sym("Row181TerrainConsumersAnchorsAnchor24"), "00000000000000000000000042000000"),
    (sym("Row181TerrainComputeSetupAnchorsAnchor28"), "0fb7055e1de2084885c0742e488b0d0c15e208"),  # BA60 semantic
    (sym("Row181TerrainCopyAnchorsAnchor15"), "48898cd7c0390000"),
    (sym("ReadRetailDeferredRendererOpCountBeforeCopy"), "8b9f90e60100"),
    (sym("Row181TerrainCopyAnchorsAnchor17"), "4d63be980100004d85ff"),   # selected job batch nonempty
    (sym("Row181TerrainCopyAnchorsAnchor18"), "4c8b1d12eae108"),         # source atlas shell cell
    (sym("Row181TerrainCopyAnchorsAnchor19"), "498b84c158190100"),       # selected destination backing
    (sym("Row181TerrainCopyAnchorsAnchor20"), "4983c510"),               # next 16-byte request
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
