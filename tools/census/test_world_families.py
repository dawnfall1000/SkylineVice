import csv
import tempfile
import unittest
from pathlib import Path

import world_families as reports


class MountedFamilies(unittest.TestCase):
    def test_depth_ranks_names_once_per_boot_without_merging_different_pixels(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "model.tsv").write_text(
                "effect\tpass\tvariation\tstage\tfragment\tcode_hash\tbindings\tresult\n"
                "a\t20\tNone\t0-1\tSome(2)\t1234\t\tplanned\n"
                "b\t20\tNone\t0-1\tSome(2)\t1234\t\tplanned\n"
                "c\t20\tNone\t0-1\tSome(3)\t1234\t\tplanned\n"
                "compute\t0\tSome(0)\t2-5\tNone\t9999\t\tlowered\n"
            )
            (root / "proxy.tsv").write_text(
                "effect\tpass\tvertex\tfragment\tcode_hash\tselection\tqueue\tresult\n"
                "c\t20\t1\tSome(3)\t1234\t560\t320\tok\n"
            )
            log = root / "boot.err"
            log.write_text("observed job65 depth mesh slots: links=2 c pass=0 links=1 c pass=2\n"
                           "unrelated links=1 b pass=0\n")
            reports.summarize(root, [log, log])
            with (root / "families.tsv").open() as src:
                rows = list(csv.DictReader(src, delimiter="\t"))
            self.assertEqual([r["effect_passes"] for r in rows], ["c:20", "a:20 b:20", "c:20"])
            self.assertEqual([r["depth_boots_by_effect"] for r in rows], ["c:1", "", ""])

    def test_stage_and_view_kind_are_distinct(self):
        desc = ("{0} 0:4 SampledImage {{ dim: {1}, arrayed: {2}, ms: false, comp: Float }}"
                " RuntimeSampledImageArray {{ entry_bytes: 32, dim: {1} }}")
        rows = [desc.format("Mesh", "D1", "false"), desc.format("Pixel", "D2", "true"),
                desc.format("Pixel", "D2", "false")]
        self.assertEqual(reports.banks("; ".join(rows)), "Mesh.D1+Pixel.D2+Pixel.D2Array")


if __name__ == "__main__":
    unittest.main()
