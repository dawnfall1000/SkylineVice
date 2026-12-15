"""Synthetic mounted routes and MV-14 reports, independent of title files."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
try:
    import tile_semantics as tiles
finally:
    del sys.path[0]


HEADER = "effect\tvariant\ttile\tbinding\tstage\ttable\tbyte\tclass\tsemantic\tkind\n"
ROUTE = "tiled_lighting_global_glints\t1\t11\t17\t1\tB\t0x11a0\t0\tBC851C9B\tSampledImage { dim: D2 }\n"
DRAW = "t11g3v1@063D4F91/r221/PS6336"
OTHER = "t12g1v1@063D52AB/r102/PS6337"


def omission(draws, dword):
    slot = f"Some(SlotKey {{ stage: 1, table: B, slot: 202, dword: {dword} }})"
    errors = json.dumps([f"17 SAMPLED_IMAGE {slot}: unresolved record at {slot}"])
    return (f"MV-14 row 234 omitted {len(draws)} draws [{' '.join(draws)}] because "
            f"MV-14 incoming bindings {errors} (resolved [])\n")


def end(n):
    return f"MV-14 row 234 groups 3,1,2 recorded {180 - n} indirect draws, omitted {n}\n"


class TileSemanticsTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.routes = Path(temp.name) / "routes.tsv"
        self.log = Path(temp.name) / "report.log.err"
        self.routes.write_text(HEADER + ROUTE, encoding="utf-8")
        self.log.write_text(omission([DRAW], 564) + end(1), encoding="utf-8")

    def test_cli_groups_live_slot_by_hash_and_uses_first_report_only(self):
        wet = ROUTE.replace("global_glints", "wetness").replace("\t11\t", "\t12\t")
        underwater = ROUTE.replace("global_glints", "underwater").replace("0x11a0", "0xf0")
        underwater = underwater.replace("D2", "D3")
        self.routes.write_text(HEADER + ROUTE + wet + underwater, encoding="utf-8")
        other = "t11g2v1@063D55CC/r161/PS6175"
        first = omission([DRAW, OTHER], 564) + omission([other], 30) + end(3)
        self.log.write_text(first + omission([DRAW], 0) + end(1), encoding="utf-8")
        out = StringIO()
        with redirect_stdout(out):
            self.assertEqual(tiles.main([str(self.routes), str(self.log)]), 0)
        result = json.loads(out.getvalue())
        self.assertEqual(result["report"]["missing_occurrences"], 3)
        self.assertEqual(result["groups"], [{
            "table": "B", "slot": 202, "semantic": "BC851C9B", "count": 3,
            "kinds": ["SampledImage { dim: D2 }", "SampledImage { dim: D3 }"],
            "offsets": ["0xf0", "0x11a0"],
        }])

    def test_stale_join_dimensions_fail(self):
        for field, value in enumerate(["tiled_lighting_standard", "0", "12", "18", "0", "D", "0x11a8"]):
            with self.subTest(field=field):
                row = ROUTE.split("\t")
                row[field] = value
                self.routes.write_text(HEADER + "\t".join(row), encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "missing or stale"):
                    tiles.join(self.routes, self.log)

    def test_duplicate_relocated_binding_is_ambiguous_even_if_identical(self):
        for extra in (ROUTE, ROUTE.replace("BC851C9B", "01020304"), ROUTE.replace("0x11a0", "0xf0")):
            with self.subTest(extra=extra):
                self.routes.write_text(HEADER + ROUTE + extra, encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "duplicate route"):
                    tiles.join(self.routes, self.log)

    def test_incomplete_report_is_rejected(self):
        self.log.write_text(omission([DRAW], 564) + end(2), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "incomplete"):
            tiles.join(self.routes, self.log)


if __name__ == "__main__":
    unittest.main()
