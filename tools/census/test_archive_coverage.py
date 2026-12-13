"""Synthetic negative cases for the archive audit. No dump required."""
import hashlib
import struct
import tempfile
import unittest
from pathlib import Path

if __package__:
    from . import isa_coverage as isa
    from . import archive_coverage as audit, archive_raw as raw
else:
    import isa_coverage as isa
    import archive_coverage as audit
    import archive_raw as raw


class Coverage(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.catalog = dict(effects=1, stages={
            "0-2": ("v", 1, 200, 200), "1-3": ("p", 2, 400, 200),
            "5-6": ("unused", 3, 600, 200)},
            passes={(0, 0): ("surface", 0, "draw", 0, "0-2,1-3", 1100)})
        self.stage = self.root / "stages.tsv"
        self.stage.write_text(
            "stage\tname\tkey\twrapper_start\twrapper_len\tstate\tcode_hash\n"
            "0-2\tv\t1\t200\t200\tready\t1234567890abcdef\n"
            "1-3\tp\t2\t400\t200\tready\t1234567890abcdef\n"
            "5-6\tunused\t3\t600\t200\tretail_skip\t-\n")
        (self.root / "effects.count").write_text("1")
        self.passes = self.root / "passes.tsv"
        self.passes.write_text(
            "effect_id\teffect\ttechnique_id\ttechnique\tvariation\tpass\tstages\trecord\tkind\tprimary\tfragment\n"
            "0\tsurface\t0\tdraw\t0\t0\t0-2,1-3\t1100\tfast_launch\trefused X\tpixel lowered\n")
        self.model = self.root / "model.tsv"
        self.model.write_text("effect\tpass\tstage\tfragment\tcode_hash\tresult\n"
                              "surface\t0\t0-2\tSome(3)\t1234567890abcdef\tno selector\n")
        (self.root / "proxy.tsv").write_text(self.model.read_text().replace("stage","vertex").replace("0-2","2"))

    def verify(self):
        return audit.verify_member(self.root, self.catalog)

    def test_markerless_archive_changes(self):
        data = b"head\0\0body\0end"
        members = {"main": (6, 4)}
        opaque = {"prefix": (0, 4, hashlib.sha256(b"head").hexdigest()),
                  "suffix": (11, 3, hashlib.sha256(b"end").hexdigest())}
        parts = raw.partition_archive(data, members, opaque)
        self.assertEqual([p["length"] for p in parts], [4, 2, 4, 1, 3])
        for changed in (data[:-1], data + b"\0", data.replace(b"\0", b"x"),
                        data.replace(b"head", b"else"), data[:-1] + b"!"):
            with self.assertRaises(ValueError):
                raw.partition_archive(changed, members, opaque)
        with self.assertRaises(ValueError):
            raw.partition_archive(data, {"main": (3, 7)}, opaque)

    def test_exact_decode_partition(self):
        row = dict(member="main", stage="5-1", sha256="abc", status="claimed", detail="",
                   instructions="2", reachable_bytes="8", code_span="12", blocks="1", unreached_ranges="8:12", unclaimed_sites="")
        index = {("main","5-1"): dict(sha256="abc", length="16")}
        self.assertEqual(len(isa.reconcile(index, [row])), 1)
        for records in ([], [row,row], [dict(row, member="init")], [dict(row, sha256="bad")],
                        [dict(row, status="unclaimed")], [dict(row, reachable_bytes="16")],
                        [dict(row, code_span="17")], [dict(row, status="unsupported")]):
            with self.assertRaises(ValueError):
                isa.reconcile(index, records)

    def test_full_arrival_order(self):
        inventory = self.root / "ps5-pipelines.tsv"
        live = self.root / "live.tsv"
        inventory.write_text("key\tstages\tclassification\tps5_stage_sets\n"
                             "a\tcompute=x\tambiguous_stages\tinit:5-1|base:5-1\n"
                             "b\tcompute=y\tshared_stages\tbase:5-1\n"
                             "c\tclear\tembedded_clear\t\n")
        live.write_text("a\ttrue\tcompute=x\t\n"*2+"b\ttrue\tcompute=y\t\n")
        targets = {"init:5-1":[1], "base:5-1":[2,3]}
        def run():
            return isa.handouts(self.root, self.root / "out.tsv", targets)
        first, stats = run()
        self.assertEqual(first, {"base:5-1":3})
        self.assertEqual((stats["keys"],stats["observed"],stats["requests"]), (3,2,3))
        order = (self.root / "request_order.tsv").read_text().splitlines()
        self.assertEqual(len(order), 4)
        self.assertTrue(order[2].startswith("2\ta\t2\tambiguous_stages"))
        del targets["init:5-1"]
        with self.assertRaisesRegex(ValueError, "invalid stage mapping"):
            run()
        live.write_text("b\ttrue\tcompute=x\t\n")
        with self.assertRaisesRegex(ValueError, "mismatched handout"):
            run()
        inventory.write_text(inventory.read_text()+"b\tcompute=y\tshared_stages\tbase:5-1\n")
        with self.assertRaisesRegex(ValueError, "duplicate"):
            run()

    def test_preserve_opcode_and_multiple_missing_handlers(self):
        self.assertEqual(isa.reasons(dict(status="unclaimed", detail="op1*2@0xf,op2*4@0xab")),
                         ["op1","op2"])
        self.assertEqual(isa.reasons(dict(status="cfg_error", detail="at 0x4: MIMG opcode 0x2a")),
                         ["MIMG opcode 0x2a"])

    def test_refusals_and_unused_programs_survive(self):
        stages, passes, summary = self.verify()
        self.assertEqual(summary["unreferenced"], 1)
        self.assertEqual(summary["generic_primary_lowered"], 0)
        self.assertEqual(audit.routes(self.root, stages, passes)[("surface", 0)]["model"], "no selector")

    def test_dropped_unused_stage(self):
        self.stage.write_text(self.stage.read_text().split("5-6")[0])
        with self.assertRaisesRegex(ValueError, "missing stages"):
            self.verify()

    def test_equal_counts_wrong_identity(self):
        self.passes.write_text(self.passes.read_text().replace("0-2,1-3", "0-2"))
        with self.assertRaisesRegex(ValueError, "wrong or duplicate"):
            self.verify()

    def test_duplicate_pass(self):
        self.passes.write_text(self.passes.read_text()+self.passes.read_text().splitlines()[-1]+"\n")
        with self.assertRaisesRegex(ValueError, "duplicate"):
            self.verify()

    def test_no_model_candidate(self):
        self.model.write_text(self.model.read_text().splitlines()[0]+"\n")
        with self.assertRaisesRegex(ValueError, "untested"):
            audit.routes(self.root, *self.verify()[:2])

    def test_wrong_fragment(self):
        self.model.write_text(self.model.read_text().replace("Some(3)", "Some(4)"))
        with self.assertRaisesRegex(ValueError, "wrong model"):
            audit.routes(self.root, *self.verify()[:2])

    def test_stitched_draws_and_refusals(self):
        log = self.root / "boot.err"
        log.write_text("native model phase 0 refused: a pass 0: unsupported"
                       "SkylineVice native model phase 2 refused: b pass 1: missing")
        hits = audit.observations([log], {("a", 0): {}, ("b", 1): {}}, {})
        self.assertEqual(set(hits), {("a", 0), ("b", 1)})
        self.assertFalse(any(audit.single_event_lines(hits, {}).values()))

    def test_direct_and_indirect_draws_share_one_physical_line(self):
        stages, passes, _ = self.verify()
        log = self.root / "boot.err"
        log.write_text("".join("observed model mesh " + route +
                               " recorded: effect=surface pass=0 stage=StageId { family: 0, ordinal: 2 }"
                               for route in ("direct", "indirect")))
        self.assertEqual(len(audit.observations([log], passes, stages)["surface", 0]), 2)

    def test_stale_recording(self):
        stages, passes, _ = self.verify()
        log = self.root / "boot.err"
        log.write_text("observed model mesh indirect recorded: effect=surface pass=0 stage=StageId { family: 0, ordinal: 4 }\n")
        with self.assertRaisesRegex(ValueError, "stale stage"):
            audit.observations([log], passes, stages)

    def test_proxy_variants_and_refusal(self):
        stages, passes, _ = self.verify()
        log = self.root / "boot.err"
        log.write_text("".join(
            f'native-proxy-{route}-draw: {route} mesh list recorded graph=Some(x) effect=Some("surface") '
            'pass=Some(0) stage=Some((0, 2, 1234567890abcdef))\n'
            for route in ("cleared", "private", "primary"))
            + "native model phase 0 refused: reason: surface pass 0: unsupported\n")
        events = audit.observations([log], passes, stages)
        self.assertEqual([x[0] for x in events["surface",0]], ["proxy_recorded"]*3+["model_refused"])

    def test_mesh_failure_keeps_bound_identity_after_material_selection(self):
        log = self.root / "phase2.log"
        log.write_text('native model phase 2 refused: missing [model mesh effect=Some("surface") pass=Some(0) count=1]\n')
        hits = audit.observations([log], {("surface", 0): {}}, {})
        self.assertEqual(hits["surface", 0], [("model_refused", "phase2.log", 1)])
        log.write_text(log.read_text().replace("Some(0)", "Some(8)"))
        with self.assertRaisesRegex(ValueError, "unknown live pass"):
            audit.observations([log], {("surface", 0): {}}, {})

    def test_adapter_cannot_reclassify_fast_launch(self):
        stages, passes, _ = self.verify()
        base = raw.MEMBERS["main"][0]
        data = bytearray(base + 512)
        header = base + 216
        stages["0-2"]["code_start"] = "372"
        struct.pack_into("<Q", data, header+40, 24)
        struct.pack_into("<II", data, header+72, 0x2d5, 0x82030)
        self.assertEqual(audit.check_launch_modes("main", data, stages, passes)["fast_launch"], 1)
        passes["surface", 0]["kind"] = "other_ngg"
        with self.assertRaisesRegex(ValueError, "disagrees"):
            audit.check_launch_modes("main", data, stages, passes)
        struct.pack_into("<I", data, header+76, 0xDEAD)
        with self.assertRaisesRegex(ValueError, "review new VGT"):
            audit.check_launch_modes("main", data, stages, passes)

    def test_stale_isa_with_matching_range(self):
        data = bytearray(raw.MEMBERS["main"][0] + 20)
        struct.pack_into("<II4s", data, len(data)-12, 0, 4, b"abcd")
        row = dict(state="ready", wrapper_start=0, code_start=16, code_len=4,
                   code_hash="fc179f83ee0724dd")
        audit.code_index(self.root, "main", data, {"0-1": row})
        data[-1] ^= 1
        with self.assertRaisesRegex(ValueError, "stale ISA"):
            audit.code_index(self.root, "main", data, {"0-1": row})

    def test_missing_primary_probe(self):
        self.passes.write_text(self.passes.read_text().replace("refused X", "-"))
        with self.assertRaisesRegex(ValueError, "unclassified"):
            self.verify()

    def test_unlisted_wrapper(self):
        with self.assertRaisesRegex(ValueError, "unaccounted"):
            raw._check_markers(raw.PROGRAM*2, raw.PROGRAM, [0])

    def test_truncated_member_cannot_read_neighbor(self):
        with self.assertRaisesRegex(ValueError, "exceeds member"):
            raw._member(b"SGD5"+bytes(64), 0, 12)


if __name__ == "__main__":
    unittest.main()
