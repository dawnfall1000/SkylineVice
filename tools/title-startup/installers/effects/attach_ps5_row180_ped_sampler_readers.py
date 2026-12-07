"""Guard the converged ped sampler ticket reads in the stock material packers."""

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
from installers.prim.attach_ps5_txd_views import _move


EXPORTS = (b"skylinevice_check_startup_ped_sampler_field",)

# All windows contain complete, relocation-free instructions. Stock material
# flags and selection remain before the cut, including the default sampler.
_READS = (
    (sym("load_selected_sampler_id_from_cpu_address"), "8b00488b8c24d0010000", "rax"),
    (sym("Row180PedSamplerReadersReadsAnchor2"), "8b00488b4c2418", "rax"),
    (sym("Row180PedSamplerReadersReadsAnchor3"), "8b00488b4c2418", "rax"),
    (sym("Row180PedSamplerReadersReadsAnchor4"), "8b09488b542418", "rcx"),
    (sym("Row180PedSamplerReadersReadsAnchor5"), "8b08488b9424d0010000", "rax"),
    (sym("Row180PedSamplerReadersReadsAnchor6"), "8b00488b8c2440010000", "rax"),
    (sym("Row180PedSamplerReadersReadsAnchor7"), "8b00488b4c2410", "rax"),
    (sym("Row180PedSamplerReadersReadsAnchor8"), "8b00488b4c2410", "rax"),
    (sym("Row180PedSamplerReadersReadsAnchor9"), "8b00488b4c2410", "rax"),
    (sym("Row180PedSamplerReadersReadsAnchor10"), "8b0089041a", "rax"),
)


def install_row180_ped_sampler_readers(
    scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes
):
    """Emit the sampler field denial at exactly the selected stock use."""
    fragments = bytearray()
    patches = []
    check_iat = export_iat_rva(EXPORTS[0])
    for elf, stock, address in _READS:
        site = _pe(elf)
        original = bytes.fromhex(stock)
        if read_bytes(site, len(original)) != original:
            raise ValueError(f"unexpected ped sampler reader bytes at PE RVA {site:08x}")

        base = scene_code_rva + len(scene_code) + len(fragments)
        thunk = _Thunk(base, site, stock, {"check": check_iat})
        thunk.emit(_move("rsi", address))
        thunk.image()
        thunk.call("check")
        thunk.emit("85c0")
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay()
        fragments.extend(thunk.finish())
        patches.append((site, stock, base))

    for site, stock, base in patches:
        app_retarget(site, stock, base, b"\xe9")
    scene_code.extend(fragments)
