"""Census P4 byte anchors for row 180 blocks 064D7DD3..064D8299; no patches.

Every anchor is the original retail ELF bytes at an engine site the P4 census
classified (see target/handoff-census-p4.md). The installer verifies them in the
patched-image reader and then returns: it installs no window, so it cannot
overlap the r17 PE audit and it competes with no owner. Wire it from the arena
installer after install_row180_intern_alt with one call if the anchors should
gate a build.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _pe

EXPORTS = ()
ANCHORS = {
    sym("Row180P4CensusAnchorsSite1"): "e8188da5fc",
    sym("Row180P4CensusAnchorsSite2"): "e803d7a5fc",
    sym("Row180PhG4CallerAnchorsAnchor85"): "e86ea2a5fc",
    sym("Row180PhG4CallerAnchorsAnchor84"): "e8b93639fd",
    sym("Row180P4CensusAnchorsSite5"): "e82453f5ff",
    sym("Row180P4CensusAnchorsSite6"): "e8c28f4cfc",
    sym("Row180P4CensusAnchorsSite7"): "ff10",
    sym("Row180NamedScopesRow180NamedScopesSite76"): "e8c4e6a5fc",
    sym("Row180PhG2AnchorsAnchor126"): "e885bea5fc",
    sym("Row180NamedScopesRow180NamedScopesSite74"): "e810f14bfc",
    sym("Row180P4CensusAnchorsSite11"): "e801bda5fc",
    sym("Row180PhG5AnchorsAnchor339"): "e8354efffa",
    sym("Row180P4CensusAnchorsSite13"): "e80018d5fc",
    sym("Row180Next3CascadeshadowsProcessing"): "e8cd93a100",
    sym("LoadRetailCascadedShadowRasterEffect"): "e85791a100",
    sym("Row180Next3FlagsZeroSite4"): "e8c875a100",
    sym("Row180P4CensusAnchorsSite17"): "e82c70a100",
    sym("Row180NextInstanceCulling"): "e8d920fb00",
    sym("Row180P4CensusAnchorsSite19"): "e81a80fa00",
    sym("Row180P4CensusAnchorsSite20"): "0fb790f80c0000",
    sym("Row180P4CensusAnchorsSite21"): "e8a97659fe",
    sym("Row180P4CensusAnchorsSite22"): "e8647659fe",
    sym("CreateCascadeSeededVertexRoot"): "e8e707cfff",
    sym("Row180PhG5AnchorsAnchor345"): "e8e9c8c3ff",
    sym("Row180P4CensusAnchorsSite25"): "e8c6c6a0fd",
    sym("Row180P4CensusAnchorsSite26"): "e84fef35fe",
    sym("Row180P4CensusAnchorsSite27"): "e8e5070000",
    sym("Row180P4CensusAnchorsSite28"): "e82cb5c9fe",
    sym("Row180P4CensusAnchorsSite29"): "e8eda4c9fe",
    sym("Row180NamedScopesRow180NamedScopesSite68"): "e899240000",
    sym("Row180NamedScopesRow180NamedScopesSite69"): "e960240000",
    sym("Row180PhG2AnchorsAnchor127"): "e8ccebceff",
    sym("Row180P4CensusAnchorsSite33"): "488905068b4a09",
    sym("Row180P4CensusAnchorsSite34"): "e8d882c9fe",
    sym("Row180P4CensusAnchorsSite35"): "e8b882c9fe",
    sym("ResumeRetailAfterTypedDisplayDescriptorCall"): "e87e47effe",
    sym("Row180P4CensusAnchorsSite37"): "0f8425030000",
    sym("AssertRetailSlotChildDescriptorPoolCapacity"): "cd41",
    sym("PrimTextureviewAnchorsAnchor9"): "cd41",
    sym("Row180P4CensusAnchorsSite40"): "807b1001",
    sym("Row180P4CensusAnchorsSite41"): "4c89ff",
    sym("Row180P4CensusAnchorsSite42"): "cd41",
    sym("Row180NamedScopesFull"): "cd41",
    sym("Row180P4CensusAnchorsSite44"): "cd41",
}
# All anchors are stock in the r17 PE audit. 02F31FDF (owned color-table guard,
# original 488b90700c0000) is deliberately absent: its window is patched.
STOCK_ONLY = frozenset(ANCHORS)


def install_row180_p4_census(scene_code, scene_rva, export_iat_rva,
                             retarget, read_bytes, *, enable=False):
    """Verify P4 anchors. `enable` is accepted for installer symmetry; nothing is patched."""
    for va, hex_original in ANCHORS.items():
        expected = bytes.fromhex(hex_original)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f"Unexpected P4 census bytes at ELF {va:#010x}")
