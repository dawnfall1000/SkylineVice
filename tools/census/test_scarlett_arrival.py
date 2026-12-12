import io
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

import scarlett_arrival as arrival


class ScarlettArrival(unittest.TestCase):
    def test_trace_order_and_unique_keys_with_mixed_routes(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "model.tsv").write_text(
                "effect\tpass\tvariation\tstage\tfragment\tcode_hash\tbindings\tresult\n"
                "a\t20\tNone\t0-1\tSome(2)\t1234\t\tmissing selector for 0-1\n"
                "b\t5\tNone\t0-3\tNone\t1235\t\tmissing selector for 0-3\n"
                "c\t6\tNone\t0-4\tNone\t1236\t\tmissing selector for 0-4\n"
            )
            (root / "proxy.tsv").write_text(
                "effect\tpass\tvertex\tfragment\tcode_hash\tselection\tqueue\tresult\n"
                "c\t6\t4\tNone\t1236\t560\t320\tok\n"
            )
            live, inventory = root / "live.tsv", root / "ps5-pipelines.tsv"
            live.write_text("z\tfalse\tcompute=0\t\n" + "".join(
                f"{key}\tfalse\tmesh=x\tstate\n" for key in "bbaecdfgh"))
            inventory.write_text(
                "key\tstages\tclassification\tps5_stage_sets\tps5_candidates\n"
                "a\tmesh=x\tsingle_pass\tbase:0-1,1-2\n"
                "b\tmesh=x\tshared_stages\tbase:0-3\n"
                "c\tmesh=x\tsingle_pass\tbase:0-4\n"
                "d\tmesh=x\tambiguous_stages\tbase:0-1,1-2|base:0-3\n"
                "e\tmesh=x\tsingle_pass\tbase:0-3\n"
                "f\tmesh=x\tsingle_pass\tbase:0-1\tbase/minimap/drawmeshlets/0@7:0-1\n"
                "g\tmesh=x\tunmatched\t\n"
            )
            output = root / "direct-stages.txt"
            gaps, counts = arrival.arrivals(root, live, inventory, output)
            self.assertEqual(output.read_bytes(), b"0-3\n0-1,1-2\n0-4\n0-1\n")
            self.assertEqual(gaps[-1].effect_pass, "minimap/7")
            with self.assertRaises(FileExistsError):
                arrival.arrivals(root, live, inventory, output)
            self.assertEqual(counts, dict(blocked=3, offline_pass=1, missing_inventory=1,
                                          missing_census=1, ambiguous=1, unmapped=1))
            self.assertEqual([(g.first, g.keys, g.stage) for g in gaps], [
                (2, 2, "base:0-3"), (4, 1, "base:0-1,1-2"), (8, 1, "base:0-1")])
            with redirect_stdout(io.StringIO()) as out:
                arrival.report(gaps, counts, 1)
            self.assertIn("2\t3\t2\tbase:0-3\tb/5\tmodel missing selector for #", out.getvalue())
            self.assertNotIn("a/20", out.getvalue())

            direct = root / "direct.tsv"
            direct.write_text(
                "effect\tpass\tstage\tfragment\tcode_hash\tresult\n"
                "a\t20\t0-1\tSome(2)\t1234\twave failure; single-sample variant: GetLod at 0x120\n"
                "b\t5\t0-3\tNone\t1235\tlowered\n"
                "c\t6\t0-4\tNone\t1236\tlowered\n"
                "unseen\t0\t0-5\tNone\t1237\tlowered\n"
            )
            gaps, counts = arrival.arrivals(root, live, inventory, direct=direct)
            self.assertEqual([(g.first, g.stage) for g in gaps], [(4, "base:0-1,1-2"), (8, "base:0-1")])
            with redirect_stdout(io.StringIO()) as out:
                arrival.report(gaps, counts, 5)
            self.assertIn("Model/proxy checks: sets=1 keys=1", out.getvalue())
            self.assertIn("Direct lowering (bindings untested): sets=2 keys=3", out.getvalue())
            self.assertIn("Any route: sets=2/4 keys=3", out.getvalue())
            self.assertIn("direct GetLod at #", out.getvalue())
            self.assertNotIn("wave failure", out.getvalue())


if __name__ == "__main__":
    unittest.main()
