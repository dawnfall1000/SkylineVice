"""Reader pipeline provider (startup_reader_pipelines.rs, target/handoff-reader-pipelines.md).

ELF VAs; PE RVA = VA + 0x10000. This package patches NO code bytes and adds no
export: the provider plugs into the lowered reader draws (attach_ps5_reader_draws
owns the three entry windows). The installer is the preflight the provider's
hard-coded engine reads depend on:

* every state/viewport/scissor/stream/interner/pass-selection site the provider
  reads is byte-checked against the original ELF text (so a changed build or an
  installer that rewrote one of them is refused before any boot);
* the three reader-draw entries must already be retargeted (`jmp rel32`), so the
  provider is installed after install_reader_draws, never before it.

Call `install_reader_pipelines(read_bytes)` after `install_reader_draws(...)`.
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
from installers.prim.attach_ps5_reader_draws import ENTRIES

PE_SHIFT = 0x10000
# (ELF VA, original bytes) the provider decodes: 011DE090 / 01A23A3B pass selection, 01A239E2 HAL effect
# cache, 0012A3F1 scissor, 0012A7E8 viewport, 00129BB0 state flush (override record + ids), 0012A083
# write mask, 0012A0D5 blend constants, 0012A336/0012A343 stream 0, 0012AD51 primitive, 000FC3E9 transient
# vertex allocator, interner store sites for the colour / depth-stencil / raster tables.
ANCHORS = (
    (sym("ResolveRetailTechniquePassAndRecipe"), "4c8b87680c000089d0ba0f0900004c8b8f780c0000c4c268f70480488b96d821010001c8498b0cc14839ca7567488b97700c0000488d0440"),
    (sym("SelectRetailUiMaterialLinkedPass"), "410fb65708488bb8680c0000498b8d18130000be0f0900004c8b80780c0000c4e248f71497488b89a09b0000488bb9d8210100498b34d04839f7756b488b80700c0000"),
    (sym("ReaderPipelinesAnchorsAnchor3"), "498b8730120000"),
    (sym("ConsumeRetailPendingDrawScissor"), "418b810c220100c5fa6f0590b8aa0a41038104220100498b9100220100c4e279581de11bb509"),
    (sym("ConsumeRetailPendingDrawViewport"), "c4c17b1081e8210100c4c17b1089f0210100c4c17a1091fc210100c4c17a10a1f8210100"),
    (sym("ReaderPipelinesAnchorsAnchor6"), "488b87e02101004885c0"),
    (sym("ReaderPipelinesAnchorsAnchor7"), "498d89d0210100498d9128220100498db11e220100498d811c220100498bb9d8210100488b09"),
    (sym("ReaderPipelinesAnchorsAnchor8"), "488d701a"),
    (sym("ReaderPipelinesAnchorsAnchor9"), "4883c01c"),
    (sym("ReadIndependentRetailRectangleContextColorState"), "498b8110220100"),
    (sym("ReaderPipelinesAnchorsAnchor11"), "c4c1781081c0210100"),
    (sym("ReadRetailImContextStreamOwnerForFetch"), "498bbcd1b0220100"),
    (sym("ReadRetailImContextStreamOffsetAndStride"), "498bb4d1c82301004989f04189f249c1e8204c0347188b7f0841c1e2104181e20000ff3f"),
    (sym("ReaderPipelinesAnchorsAnchor14"), "418a812d220100"),
    (sym("ReaderPipelinesAnchorsAnchor15"), "4c89b34025010044898b6c25010044898368250100b800f0ffff"),
    (sym("ReaderPipelinesAnchorsAnchor16"), "8b4b40c1e0064a8d04a041898c0552180000c5fc1003c5fc104b20c4c17c118c0532180000c4c17c11840512180000"),
    (sym("ReaderPipelinesAnchorsAnchor17"), "4b8d0476488b4b1049898cc4ca0c0000c5f81003c4c1781184c4ba0c0000"),
    (sym("ReaderPipelinesAnchorsAnchor18"), "c5f81007c1e004c4a1781184106c030000")
)


def verify_anchors(read_bytes):
    """The provider's engine reads must still be the original ELF text. Returns the anchor count."""
    for va, original in ANCHORS:
        expected = bytes.fromhex(original)
        if read_bytes(va + PE_SHIFT, len(expected)) != expected:
            raise ValueError(f"Unexpected reader-pipeline engine bytes at ELF {va:#010x}")
    return len(ANCHORS)


def verify_entries_retargeted(read_bytes):
    for entry in ENTRIES:
        if read_bytes(entry + PE_SHIFT, 1) != b"\xe9":
            raise ValueError(
                f"reader-draw entry {entry:#010x} is not retargeted; install_reader_draws must run first"
            )


def install_reader_pipelines(read_bytes):
    """Byte-check only (no code, no export). Returns the number of verified anchors."""
    count = verify_anchors(read_bytes)
    verify_entries_retargeted(read_bytes)
    return count
