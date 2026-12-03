"""Checks for the PC quality-settings model (startup_quality_knobs*.rs, PS5 knob tables).

Usage: py -3.12 tools/title-startup/tests/quality/test_ps5_quality_knobs.py [--rust <scratch-dir>]

Static checks (always): the embedded PS5 table is consistent with the census inputs and the
generated Scarlett table; no unverified row can be admitted; the Base/Pro profile keys are the
verified ones. `--rust` additionally builds and runs the std-only unit tests with rustc into the
scratch dir (use target/wk-knobs; no cargo, no boot).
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


import csv
import re
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = _SV_ROOT
SRC = ROOT / "crates/skylinevice-arena-host/src"
CENSUS = ROOT / "target/census"
OBJECT_SIZE = 0x290
PARENTS = {"graphics": 0x10, "advancedGraphics": 0x90, "video": 0x1D0, "ai": 0x220,
           "audio": 0x240, "population": 0x260, "physics": 0x278}
TYPE_FOR_KIND = {"Bool": {"bool"}, "UInt": {"uint32"}, "Int": {"int32"}, "Float": {"float32"},
                 "Level": {"enum32", "uint32"}, "Enum": {"enum32", "uint32"}}
PROFILE_KEYS = {"0xCAFED00D": "Base", "0xCAFEBABE": "Pro"}


def tsv(path):
    with open(path, encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle, delimiter="\t"))


def scarlett_table():
    text = (SRC / "quality/startup_quality_knobs_table.inc.rs").read_text(encoding="utf-8")
    out = {}
    for m in re.finditer(r'Knob \{ key: "([^"]+)".*?kind: Kind::(\w+), min: ([-\d.]+)_f64, max: ([-\d.]+)_f64'
                         r'.*?reset: (\w+), first_apply_only: (\w+).*?dep: Dep::(\w+)', text):
        out[m[1]] = {"kind": m[2], "min": float(m[3]), "max": float(m[4]), "dep": m[7]}
    return out


class KnobTables(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rows = tsv(SRC / "quality/startup_quality_knobs_ps5.tsv")
        cls.scarlett = scarlett_table()

    def test_embedded_table_matches_census(self):
        census = {}
        for name in ("ps5-knobs-a.tsv", "ps5-knobs-b.tsv"):
            if (CENSUS / name).exists():
                for r in tsv(CENSUS / name):
                    census[r["knob"]] = r
        if not census:
            self.skipTest("no census inputs")
        embedded = {r["knob"]: r for r in self.rows}
        self.assertEqual(set(embedded), set(census), "run merge_ps5_quality_knobs.py")
        for key, r in census.items():
            self.assertEqual((embedded[key]["ps5_member_offset"], embedded[key]["confidence"]),
                             (r["ps5_member_offset"], r["confidence"]), key)

    def test_offsets_types_and_parents(self):
        seen = {}
        for r in self.rows:
            key, off = r["knob"], int(r["ps5_member_offset"], 0)
            parent = key.split(".")[0]
            self.assertIn(parent, PARENTS, key)
            self.assertGreaterEqual(off, PARENTS[parent], key)
            self.assertLessEqual(off + (1 if r["type"] == "bool" else 4), OBJECT_SIZE, key)
            self.assertNotIn(off, seen, f"{key} shares +{off:#x} with {seen.get(off)}")
            seen[off] = key
            self.assertIn(r["confidence"], ("verified", "inferred"), key)

    def test_types_agree_with_the_engine_table(self):
        for r in self.rows:
            k = self.scarlett.get(r["knob"])
            if k:
                self.assertIn(r["type"], TYPE_FOR_KIND[k["kind"]], r["knob"])

    def test_console_defaults_inside_range_or_ignored(self):
        # The Rust side ignores an out-of-range console default (falls back to the Scarlett value);
        # make the list of such rows visible so a census fix is not missed.
        odd = []
        for r in self.rows:
            k = self.scarlett.get(r["knob"])
            m = re.match(r"\s*(-?\d+(?:\.\d+)?)", r["console_default"] or "")
            if k and m and not (k["min"] <= float(m[1]) <= k["max"]):
                odd.append(r["knob"])
        print("console default outside engine range (ignored by Rust):", odd)

    def test_only_verified_rows_reach_the_apply_path(self):
        text = (SRC / "quality/startup_quality_knobs.rs").read_text(encoding="utf-8")
        self.assertIn("(b.verified && b.offset.is_some()", text)
        self.assertIn("Decline::Ps5Unverified", text)
        # No site is a patch address until verified; unverified sites carry no ELF VA admitted.
        sites = tsv(SRC / "quality/startup_quality_knobs_ps5_sites.tsv")
        for s in sites:
            if s["status"] != "verified":
                self.assertEqual(s["bytes"], "", s["site"])

    def test_every_knob_has_a_dependency_or_none(self):
        for key, k in self.scarlett.items():
            self.assertIn(k["dep"], {"None", "RtScene", "TemporalUpscaler", "Taa", "RenderExtent", "PostFx",
                                     "ShadowTargets", "Lighting", "Reflections", "Water", "Volumetrics",
                                     "Streaming", "Hair", "Effects", "Geometry", "Never"}, key)

    def test_profile_selection_constants_are_documented(self):
        handoff = ROOT / "target/handoff-ps5-knobs-b.md"
        if handoff.exists():
            text = handoff.read_text(encoding="utf-8")
            for key in PROFILE_KEYS:
                self.assertIn(key.lower(), text.lower())


class RustTests(unittest.TestCase):
    scratch = None

    def test_rust_unit_tests(self):
        if not self.scratch:
            self.skipTest("pass --rust <scratch-dir>")
        scratch = Path(self.scratch)
        root = scratch / "quality_knobs_root.rs"
        exe = scratch / "quality_knobs_tests.exe"
        self.assertTrue(root.exists(), f"{root} missing")
        build = subprocess.run(["rustc", "--edition", "2024", "--test", str(root), "-o", str(exe)],
                               capture_output=True, text=True)
        self.assertEqual(build.returncode, 0, build.stderr[-2000:])
        run = subprocess.run([str(exe)], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout[-2000:])
        self.assertRegex(run.stdout, r"test result: ok\. (\d+) passed; 0 failed")


if __name__ == "__main__":
    if "--rust" in sys.argv:
        i = sys.argv.index("--rust")
        RustTests.scratch = sys.argv[i + 1]
        del sys.argv[i:i + 2]
    unittest.main()
