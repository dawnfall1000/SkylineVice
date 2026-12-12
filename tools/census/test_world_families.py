import csv
import io
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

import world_families as reports


class MountedFamilies(unittest.TestCase):
    def test_offline_overlap_counts_stages_once_and_keeps_state_variants(self):
        pairs = reports.offline_pairs([
            ("model", "0-1", "Some(2)", "h", "D2", "planned"),
            ("model", "0-1", "Some(2)", "h", "D1", "planned"),
            ("model", "0-3", "None", "i", "-", "failed"),
            ("proxy", "0-1", "Some(2)", "h", "560/320", "ok"),
            ("proxy", "0-1", "None", "h", "560/320", "ok"),
            ("proxy", "0-2", "None", "j", "560/320", "failed"),
        ])
        self.assertEqual(pairs["model"], {"base:0-1,1-2"})
        self.assertEqual(pairs["union"], {"base:0-1,1-2", "base:0-1"})
        with tempfile.TemporaryDirectory() as temp:
            inventory = Path(temp) / "ps5-pipelines.tsv"
            inventory.write_text(
                "key\tdraw_observed\tstages\tclassification\tps5_stage_sets\n"
                "a\t1\tmesh=x,pixel=y\tsingle_pass\tbase:0-1,1-2\n"
                "b\t0\tmesh=x,pixel=y\tshared_stages\tbase:0-1,1-2\n"
                "c\t0\tmesh=x\tsingle_pass\tbase:0-1\n"
                "d\t0\tmesh=z\tambiguous_stages\tbase:0-1|base:0-3\n"
                "e\t\tmesh=w\tsingle_pass\tinit:0-1\n"
                "f\t1\tvertex=x\tsingle_pass\tbase:0-1\n"
                "g\t0\tmesh=v\tsingle_pass\tbase:0-3\n"
            )
            with redirect_stdout(io.StringIO()) as output:
                reports.scarlett_coverage(inventory, pairs)
            summary = output.getvalue()
            self.assertIn("4 mesh hashes, 5 stage combinations, 6 pipeline keys, 1 draw keys, 1 keys without draw data", summary)
            self.assertIn("3 stage sets, 4 keys, 1 ambiguous keys excluded, 1 other keys excluded", summary)
            self.assertIn("model offline overlap: 1 PS5 stage sets, 2 Scarlett pipeline keys", summary)
            self.assertIn("union offline overlap: 2 PS5 stage sets, 3 Scarlett pipeline keys", summary)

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
