"""PR4 preflight at the already-owned RendererCopyRegion entry.

Install in place of (not alongside) install_reader_draws. The same three
thunks and IAT are emitted: PR4 is dispatched inside the Rust copy reader.
The two console-input T# helpers are anchors, not claimable entry points.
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

from installers.symbols import sym
from installers.prim.attach_ps5_reader_draws import EXPORTS, WINDOWS, install_reader_draws

ANCHORS = WINDOWS + (
    (sym("ReadRetailDeferredRendererOpCountBeforeCopy"), '8b9f90e60100'),          # pending deferred operations
    (sym("Row180PhG2InlineAnchor113"), '833a01488b4e08'),        # kind == CPU, destination object
    (sym("UploadOwnerAnchorsAnchor3"), '440fb7690c8b56208b5e2c8b46248b7630'),  # image rows
    (sym("MenuWitnessR63SeededCopyStockBranch"), '8b87402601004c8b7210488b9f28260100'),  # cursor and size
    (sym("UploadOwnerAnchorsAnchor5"), '418b742438e82ab82c08'),  # subresource -> storage base
    (sym("ReaderDrawsAnchorsAnchor26"), '4903442410'),            # add destination byte offset
    (sym("call_sceAgcDcbDmaData_26af83"), 'e828e1cf08'),            # DMA
    (sym("UploadOwnerAnchorsAnchor8"), '554889e541574156'),      # console descriptor input
    (sym("UploadOwnerAnchorsAnchor9"), '554889e541574156'),      # console color-target input
)


def preflight(read_bytes):
    for va, text in ANCHORS:
        expected = bytes.fromhex(text)
        if read_bytes(va + 0x10000, len(expected)) != expected:
            raise ValueError(f'Unexpected PR4 bytes at ELF {va:#010x}')


def install_upload_owner(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    # Earlier row 180 PH G2 owns the interior 0026AA1C window. It remains a
    # baseline/ELF anchor only, not a byte check after that installer ran.
    return install_reader_draws(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes)
