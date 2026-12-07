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

from installers.sched.attach_ps5_row188_189 import _pe

EXPORTS = ()
ANCHORS = {
    0x064D7DD3: "e8188da5fc",
    0x064D7DD8: "e803d7a5fc",
    0x064D7DDD: "e86ea2a5fc",
    0x064D7DE2: "e8b93639fd",
    0x064D7DE7: "e82453f5ff",
    0x064D7E29: "e8c28f4cfc",
    0x064D7E96: "ff10",
    0x064D7EE7: "e8c4e6a5fc",
    0x064D7EF6: "e885bea5fc",
    0x064D7EFB: "e810f14bfc",
    0x064D7F0A: "e801bda5fc",
    0x064D7FC6: "e8354efffa",
    0x064D7FCB: "e80018d5fc",
    0x02F2FBEE: "e8cd93a100",
    0x02F2FE64: "e85791a100",
    0x02F319F3: "e8c875a100",
    0x02F31F8F: "e82c70a100",
    0x02996EE2: "e8d920fb00",
    0x029A0E11: "e81a80fa00",
    0x02F31FB2: "0fb790f80c0000",
    0x02F322E2: "e8a97659fe",
    0x02F32327: "e8647659fe",
    0x02F2EB84: "e8e707cfff",
    0x02996A72: "e8e9c8c3ff",
    0x041BC625: "e8c6c6a0fd",
    0x0386B53C: "e84fef35fe",
    0x01BC8F96: "e8e5070000",
    0x02F2E24F: "e82cb5c9fe",
    0x02F2F28E: "e8eda4c9fe",
    0x02F36922: "e899240000",
    0x02F3695B: "e960240000",
    0x02F3401F: "e8ccebceff",
    0x029A0E1B: "488905068b4a09",
    0x02F2F0B3: "e8d882c9fe",
    0x02F2F0D3: "e8b882c9fe",
    0x025D5AED: "e87e47effe",
    0x014CA2B0: "0f8425030000",
    0x014CA5DB: "cd41",
    0x01BC9BAB: "cd41",
    0x01BC9911: "807b1001",
    0x01BC9AC7: "4c89ff",
    0x0386B561: "cd41",
    0x02F38EEC: "cd41",
    0x041BC638: "cd41",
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
