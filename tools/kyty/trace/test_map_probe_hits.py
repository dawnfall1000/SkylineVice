import io
import json
from pathlib import Path
import tempfile
import unittest

if __package__:
    from . import map_probe_hits as hits
else:
    import map_probe_hits as hits


class MapProbeHits(unittest.TestCase):
    def setUp(self):
        root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.index = root / "index.tsv"
        self.spec = root / "map-0000.txt"
        self.events = root / "probes.jsonl"
        self.log = root / "boot.log.err"
        self.index.write_text(
            "id\tva\tkind\tfile\n"
            "a\t000000AB\tfunction\tmap-0000.txt\n"
            "alias\t000000AB\tsite\tmap-0000.txt\n"
            "b\t00000100\tfunction\tmap-0000.txt\n"
            "c\t00000200\tsite\tmap-0000.txt\n"
            "d\t00000300\tsite\tmap-0000.txt\n"
            "e\t00000400\tsite\tmap-0001.txt\n"
            "f\t00000500\tdata\tnot-executable\n", encoding="utf-8")
        self.spec.write_text("".join(
            f"map_{va:08X} main:{va:08X} limit=1 when=always chain {hits.REGISTERS}\n"
            for va in [0xAB, 0x100, 0x200, 0x300]), encoding="ascii")
        self.log.write_text(
            "[kyty] svtrace probe map_000000AB: installed (near jmp rel32 (5 bytes))\n"
            "svtrace probe map_000000AB: removed (original bytes restored)\n"
            "svtrace probe map_00000100: refused (not resolved)\n"
            "svtrace probe map_00000200: installed (near jmp rel32 (5 bytes))\n"
            "svtrace probe map_00000300_extra: refused (other)\n", encoding="utf-8")
        self.event = {"k": "probe", "name": "map_000000AB", "hit": 1,
                      "at": {"m": 0, "va": "000000AB"}, "vals": {"rdi": 987654321}}

    def read(self, *events):
        self.events.write_text("".join(json.dumps(e) + "\n" for e in events), encoding="utf-8")
        return hits.report(self.index, self.spec, self.events, self.log)

    def test_separate_observation_from_installation_and_preserve_aliases(self):
        rows = self.read(self.event, {"name": "other"}, {"name": "map_000000AB_extra"},
                         self.event | {"name": "map_00000300", "at": {"m": 0, "va": "00000300"}})
        out = io.StringIO()
        hits.write_report(rows, out)
        self.assertEqual(out.getvalue(),
                         "id\tva\tinstallation\tobserved\n"
                         "a\t000000AB\tinstalled\t1\n"
                         "alias\t000000AB\tinstalled\t1\n"
                         "b\t00000100\trefused\t0\n"
                         "c\t00000200\tinstalled\t0\n"
                         "d\t00000300\tunreported\t1\n")

    def test_empty_capture(self):
        rows = self.read()
        self.assertEqual(len(rows), 5)
        self.assertTrue(all(row[-1] == 0 for row in rows))

    def test_jsonl_status_and_markers_are_not_hits(self):
        status = {"k": "probe.status", "name": "map_00000300", "status": "installed"}
        rows = self.read({"k": "mark", "text": "start"}, status, status | {"status": "removed"})
        self.assertEqual(rows[-1], ("d", "00000300", "installed", 0))
        with self.assertRaisesRegex(ValueError, "Conflicting"):
            self.read(status | {"name": "map_00000100"})
        with self.assertRaisesRegex(ValueError, "Refused"):
            self.read(self.event | {"name": "map_00000300", "at": {"m": 0, "va": "00000300"}},
                      status | {"status": "refused"})

    def test_conflicting_reports_and_events(self):
        with self.assertRaisesRegex(ValueError, "Refused"):
            self.read(self.event | {"name": "map_00000100", "at": {"m": 0, "va": "00000100"}})
        with self.assertRaisesRegex(ValueError, "repeated"):
            self.read(self.event, self.event)
        with self.log.open("a", encoding="utf-8") as stream:
            stream.write("svtrace probe map_000000AB: refused (unresolved)\n")
        with self.assertRaisesRegex(ValueError, "Conflicting"):
            self.read()

    def test_malformed_events(self):
        for change in [{"k": "draw"}, {"at": None}, {"at": {"m": 1, "va": "000000AB"}},
                       {"at": {"m": False, "va": "000000AB"}}, {"at": {"m": 0, "va": "00000100"}},
                       {"at": {"m": 0}}, {"hit": 2}, {"hit": True}, {"name": None}]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.read(self.event | change)

    def test_spec_mismatch(self):
        original = self.spec.read_text(encoding="ascii")
        for changed in [original.replace("main:000000AB", "main:00000100"),
                        original.replace("limit=1", "limit=2"), original + original, ""]:
            self.spec.write_text(changed, encoding="ascii")
            with self.assertRaisesRegex(ValueError, "plan"):
                self.read()


if __name__ == "__main__":
    unittest.main()
