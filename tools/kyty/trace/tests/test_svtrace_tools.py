"""Tests for tools/kyty/trace (stdlib unittest).

  py -3.12 -m unittest discover -s tools/kyty/trace/tests -v
"""

from __future__ import annotations

import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE))

import proto_trace  # noqa: E402
import svtrace_diff  # noqa: E402
import svtrace_probe_diff  # noqa: E402
import svtrace_report  # noqa: E402
from svtrace_events import GuestAddr, guest, load_capture, split_frames  # noqa: E402
from svtrace_symbolize import Symbolizer, producer_index  # noqa: E402

FIX = HERE / "fixtures"
NAMES = FIX / "names-subset.md"
STAGE = FIX / "stage-subset-app-windows.tsv"


def fixture_symbolizer() -> Symbolizer:
    return Symbolizer(NAMES, None, STAGE)


def write_capture(root: Path, name: str, events: list[dict], meta: dict | None = None, tail: str = "") -> Path:
    d = root / name
    d.mkdir(parents=True)
    with open(d / "events.jsonl", "w", encoding="utf-8") as f:
        for i, ev in enumerate(events, 1):
            ev = {"seq": ev.pop("seq", i), "t": i, "tid": 1, **ev}
            f.write(json.dumps(ev) + "\n")
        f.write(tail)
    (d / "meta.json").write_text(json.dumps(meta or {"mode": "bridge", "modules": []}), encoding="utf-8")
    return d


def g(va: int) -> dict:
    return {"m": 0, "va": f"{va:08X}"}


class EventsTest(unittest.TestCase):
    def test_guest_spellings(self):
        self.assertEqual(guest({"m": 1, "va": "0113D10C"}), GuestAddr(1, 0x113D10C))
        self.assertEqual(guest("0x22ee382"), GuestAddr(0, 0x22EE382))
        self.assertEqual(guest(0x10), GuestAddr(0, 0x10))
        self.assertFalse(guest({"host": "7ff612340000"}).valid)
        self.assertIsNone(guest({"weird": 1}))
        self.assertIsNone(guest(None))

    def test_tolerant_loader(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = write_capture(Path(tmp), "cap-001-flip5", [
                {"k": "frame", "flip": 5, "phase": "begin"},
                {"k": "agc.call", "fn": "AgcDcbDrawIndexAuto", "ret": g(0x6E9C0),
                 "chain": [g(0x6E9C0), {"host": "1234"}, g(0x22EE382)], "future_field": [1, 2]},
                {"k": "gpu.someday", "x": 1},
                {"k": "frame", "flip": 6, "phase": "end"},
                {"k": "native.draw", "site": g(0x1A21276)},
            ], tail='{"seq": 99, "k": "gpu.dr')  # cut line from a crash
            (Path(tmp) / "probes.jsonl").write_text(
                json.dumps({"seq": 1, "k": "probe", "name": "ring", "hit": 1, "vals": {"flags": "42f"}}) + "\n")
            cap = load_capture(tmp)  # trace root -> newest capture
            self.assertEqual(cap.path, d)
            self.assertEqual(len(cap.events), 5)
            self.assertEqual(len(cap.warnings), 1)
            self.assertEqual(len(cap.probes), 1)
            call = next(cap.of("agc.call"))
            self.assertEqual([str(a) for a in call.chain], ["0006E9C0", "host:1234", "022EE382"])
            self.assertEqual(call.get("future_field"), [1, 2])
            self.assertEqual(cap.kinds()["gpu.someday"], 1)
            frames = split_frames(cap.events)
            self.assertEqual([n for n, _ in frames], ["flip5", "flip6"])


class WorldWriteTest(unittest.TestCase):
    def items(self, *events):
        with tempfile.TemporaryDirectory() as tmp:
            path = write_capture(Path(tmp), "cap-001-flip5", list(events))
            return svtrace_report.build_items(load_capture(path), None)

    def test_only_last_sampled_write_is_linked_and_consumed_once(self):
        write = {"k": "native.world_write", "gen": 1444, "route": "sampled",
                 "owner": "job30.pass92", "source_image": 0x1234, "superseded": 1}
        present = {"k": "native.present", "gen": 1444, "route": "sampled",
                   "owner": "world.finish_and_present"}
        items = self.items(
            {**write, "owner": "job30.post", "source_image": 0x9876, "superseded": 0},
            write, present, present,
        )
        self.assertEqual([it["kind"] for it in items], ["present", "present"])
        self.assertEqual(items[0]["world_write"], {"seq": 2, "t": 2, "tid": 1, **write})
        self.assertIsNone(items[1].get("world_write"))

    def test_direct_write_needs_no_sampled_source(self):
        write = {"k": "native.world_write", "gen": 0, "route": "direct", "owner": "job30.post"}
        items = self.items(write, {"k": "native.present", "gen": 0, "route": "direct",
                                  "owner": "world.finish_and_present"})
        self.assertEqual(len(items), 1)
        self.assertEqual(items[0]["world_write"], {"seq": 1, "t": 1, "tid": 1, **write})

    def test_unrelated_or_missing_writes_do_not_supply_present(self):
        write = {"k": "native.world_write", "gen": 10, "route": "direct", "owner": "job30.post"}
        present = {"k": "native.present", "gen": 10, "route": "direct",
                   "owner": "world.finish_and_present"}
        cases = {
            "missing": [present],
            "future": [present, write],
            "another frame": [write, {"k": "frame", "flip": 6, "phase": "begin"}, present],
            "another generation": [write, {**present, "gen": 11}],
            "noninteger generation": [{**write, "gen": "10"}, {**present, "gen": "10"}],
            "another route": [write, {**present, "route": "sampled"}],
            "another owner": [write, {**present, "owner": "regular.finish_and_present"}],
        }
        for name, events in cases.items():
            with self.subTest(name=name):
                items = self.items(*events)
                self.assertEqual([it["kind"] for it in items], ["present"])
                self.assertIsNone(items[0].get("world_write"))


class SymbolizeTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        (root / "names.md").write_text(
            "```text\n0x00001000  OuterFunction\n0x00001100  call_sceAgcDcbDrawIndexAuto_1100\n"
            "0x00002000  EngineProducer\n0x00002010  engine_call_site\n```\n")
        (root / "syms.tsv").write_text(
            "name\tkind\tva\tsize\tstock_bytes\tevidence\n"
            "SomethingAnchorsAnchor3\tsite\t0x00002012\t5\t00\tx\n"
            "SomeTable\ttable\t0x00009000\t8\t00\tx\n")
        (root / "stage.tsv").write_text(
            "pe_rva\tbytes\tstock\ttarget\topcode\tcaller\n00012010\t5\te800000000\t0\te9\tinstall_demo\n")
        self.sym = Symbolizer(root / "names.md", root / "syms.tsv", root / "stage.tsv")

    def tearDown(self):
        self.tmp.cleanup()

    def test_return_address_lookup(self):
        s = self.sym.lookup(0x2015)
        self.assertEqual((s.name, s.offset, s.site), ("engine_call_site", 5, "engine_call_site"))
        self.assertEqual(s.installers, ["install_demo"])
        self.assertEqual(s.text(), "engine_call_site+0x5 [install_demo]")

    def test_exact_lookup_and_anchor_not_preferred(self):
        s = self.sym.lookup(0x2013, ret=False)
        self.assertEqual(s.name, "engine_call_site")  # generated anchor label ignored for naming
        self.assertEqual(self.sym.data(0x9000), "SomeTable")
        far = self.sym.lookup(0x9000)
        self.assertTrue(far.far)

    def test_producer(self):
        self.assertEqual(producer_index([0x1105, 0x2015, 0x1050], self.sym), 1)
        self.assertEqual(producer_index([0x1050, 0x2015], self.sym), 0)  # not a wrapper
        self.assertEqual(producer_index([0x1105, 0x2015], None), 1)
        self.assertIsNone(producer_index([], self.sym))

    def test_cli(self):
        import svtrace_symbolize
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            svtrace_symbolize.main(["--names", str(Path(self.tmp.name) / "names.md"), "--symbols", "none",
                                    "--stage", str(Path(self.tmp.name) / "stage.tsv"), "--chain",
                                    "00001105,00002015"])
        self.assertIn("00002015 engine_call_site+0x5 [install_demo]  <== producer", buf.getvalue())


class MenuFixtureTest(unittest.TestCase):
    """Prototype trace of the stock menu frame (flip 3201..3202)."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        lines = (FIX / "agc-trace-menu-3201.txt").read_text().splitlines()
        cls.cap_dir = proto_trace.convert(lines, Path(cls.tmp.name) / "cap-001-flip3201")
        cls.sym = fixture_symbolizer()
        cls.report = svtrace_report.build_report(load_capture(cls.cap_dir), cls.sym)
        cls.items = [it for fr in cls.report["frames"] for p in fr["passes"] for it in p["items"]]

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def by_producer(self, va: str) -> list[dict]:
        return [it for it in self.items if it.get("producer") == va]

    def test_frame_shape(self):
        self.assertEqual(len(self.report["frames"]), 1)
        counts = self.report["frames"][0]["counts"]
        self.assertEqual(counts["gpu.dispatch"], 1)
        self.assertEqual(counts["gpu.draw"], 17)  # 2 clears + im + 13 Scaleform + composite
        self.assertEqual(counts["gpu.flip"], 1)
        self.assertGreaterEqual(counts["agc.submit"], 1)

    def test_dispatch(self):
        (it,) = [it for it in self.items if it["kind"] == "dispatch"]
        self.assertEqual(it["ret"], "01FEDB32")
        self.assertEqual(it["producer"], "01FEDB32")

    def test_clears(self):
        clears = self.by_producer("022EE382")
        self.assertEqual(len(clears), 2)
        self.assertEqual(clears[0]["chain"][:3], ["0006E9C0", "022EE382", "0198A2CC"])
        self.assertEqual(clears[1]["chain"][:4], ["0006E9C0", "022EE382", "022EDDB3", "0113CCD9"])
        self.assertTrue(all(it["ret"] == "0006E9C0" for it in clears))

    def test_im_triangle(self):
        (it,) = self.by_producer("0113D10C")
        self.assertEqual(it["chain"][:4], ["00074C05", "000905B9", "011ED3D7", "0113D10C"])
        self.assertEqual(it["count"], 3)

    def test_scaleform(self):
        draws = self.by_producer("01A2127B")
        self.assertEqual(len(draws), 13)
        self.assertTrue(all(it["ret"] == "0008E0D2" and it["op"] == "DrawIndex" for it in draws))
        self.assertIn("install_sf_publish", draws[0]["producer_text"])
        self.assertEqual(draws[0]["target"]["w"], 3840)

    def test_composite(self):
        (it,) = self.by_producer("02F5F907")
        self.assertEqual(it["chain"][:4], ["00074C05", "011ED3D7", "02F5F907", "0113D218"])

    def test_flip_and_submit(self):
        (flip,) = [it for it in self.items if it["kind"] == "flip"]
        self.assertEqual(flip["ret"], "08522140")
        submits = [it for it in self.items if it["kind"] == "submit"]
        self.assertTrue(submits and all(it["ret"] == "000B4916" for it in submits))

    def test_markdown_and_producer_table(self):
        md = svtrace_report.to_markdown(self.report)
        self.assertIn("**01A2127B SubmitRetailUiIndexedBatch+0x5 [install_sf_publish]**", md)
        self.assertIn("**02F5F907 RecordRetailRegularCompositeTriangle+0x5**", md)
        rows = {g["producer"]: g for g in self.report["producers"]}
        self.assertEqual(rows["01A2127B"]["total"], 13)
        self.assertEqual(rows["022EE382"]["per_frame_list"], [2])
        json.dumps(self.report, default=str)  # serializable

    def test_diff_against_skylinevice(self):
        sv_events = [{"k": "frame", "flip": 10, "phase": "begin"}]
        tgt = {"id": "1", "w": 3840, "h": 2160, "fmt": 37, "engine_fmt": 10}
        sv_events.append({"k": "native.clear", "site": g(0x22EDE80), "replaces": g(0x22EE37D),
                          "owner": "toolkit.default_clear",
                          "target": tgt, "count": 3, "gen": 1})
        for _ in range(13):
            sv_events.append({"k": "native.draw", "site": g(0x1A21276), "owner": "ui.indexed",
                              "target": tgt, "gen": 1})
        sv_events.append({"k": "native.draw", "site": g(0x113D213), "owner": "ui.composite",
                          "target": dict(tgt, w=1920), "count": 3, "gen": 1})
        sv_events.append({"k": "agc.call", "fn": "AgcCbDispatch", "ret": g(0x1FEDB32),
                          "chain": [g(0x1FEDB32), g(0x11F5391)]})
        sv_events.append({"k": "native.present", "site": g(0x1A1E599), "owner": "present", "gen": 1})
        sv_events.append({"k": "native.draw", "site": g(0x4F6D68), "owner": "bink.ui_quad", "gen": 1})
        sv_events.append({"k": "frame", "flip": 11, "phase": "end"})
        with tempfile.TemporaryDirectory() as tmp:
            sv = write_capture(Path(tmp), "cap-001-flip10", sv_events)
            d = svtrace_diff.diff(load_capture(self.cap_dir), load_capture(sv), self.sym)
            status = {s["producer"]: s for s in d["sites"]}
            self.assertEqual(status["01A2127B"]["status"], "ok")
            self.assertEqual(status["022EE382"]["status"], "differs")  # 2 stock, 1 native
            self.assertIn("count/frame stock 2 vs native 1", status["022EE382"]["problems"][0])
            self.assertEqual(status["02F5F907"]["status"], "differs")  # matched via chain 0113D218
            self.assertIn("extent 3840x2160 vs 1920x2160", " ".join(status["02F5F907"]["problems"]))
            self.assertEqual(status["0113D10C"]["status"], "absent")
            self.assertEqual(status["01FEDB32"]["status"], "no-native")
            self.assertEqual(status["01A1E59E"]["status"], "ok")
            self.assertEqual([e["site"] for e in d["extra"]], ["004F6D68"])
            self.assertEqual(status["022EE382"]["native_sites"], ["022EDE80"])  # matched via replaces
            self.assertEqual(d["differences"], 4)
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                code = svtrace_diff.main([str(self.cap_dir), str(sv), "--names", str(NAMES),
                                          "--symbols", "none", "--stage", str(STAGE)])
            self.assertEqual(code, 1)
            self.assertIn("| absent | 0113D10C DrawRegularUiBlitTriangle+0x5", buf.getvalue())
            # Identical capture: no differences, exit 0.
            same = svtrace_diff.diff(load_capture(self.cap_dir), load_capture(self.cap_dir), self.sym)
            self.assertTrue(all(s["status"] == "no-native" for s in same["sites"]))


class ProbeDiffTest(unittest.TestCase):
    def test_first_divergence(self):
        def probe(seq, name, hit, **vals):
            return {"seq": seq, "k": "probe", "name": name, "at": g(0x513D78), "hit": hit, "vals": vals,
                    "regs": {"rbx": "1000"}}
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp) / "a.jsonl", Path(tmp) / "b.jsonl"
            a.write_text("\n".join(json.dumps(p) for p in [
                probe(1, "ring", 1, flags="42f", count="3"), probe(2, "ring", 2, flags="42f", count="4"),
                probe(3, "other", 1, x="1"), probe(4, "onlya", 1)]) + "\n")
            b.write_text("\n".join(json.dumps(p) for p in [
                probe(1, "ring", 1, flags="42f", count="3"), probe(2, "ring", 2, flags="0", count="4"),
                probe(3, "other", 1, x="1"), probe(4, "other", 2, x="1")]) + "\n")
            d = svtrace_probe_diff.diff(svtrace_probe_diff.load_probes(a), svtrace_probe_diff.load_probes(b))
            rows = {r["name"]: r for r in d["probes"]}
            self.assertEqual(rows["ring"]["first_diff"]["index"], 1)
            self.assertEqual((rows["ring"]["first_diff"]["a"], rows["ring"]["first_diff"]["b"]), ("42f", "0"))
            self.assertEqual(rows["other"]["status"], "hits")
            self.assertEqual(rows["onlya"]["status"], "only-a")
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(svtrace_probe_diff.main([str(a), str(b)]), 1)
                self.assertEqual(svtrace_probe_diff.main([str(a), str(a)]), 0)


class RealRepoDataTest(unittest.TestCase):
    """Uses the full IDA names and installer symbols when present (main checkout)."""

    def test_full_names(self):
        sym = Symbolizer()
        if not sym.names:
            self.skipTest("IDA-Names-PS5-Retail.md not found")
        chain = [0x8E0D2, 0x2ECB97, 0x8E0D2, 0x905B9, 0x1A2127B, 0x5164CB]
        self.assertEqual(producer_index(chain, sym), 4)
        self.assertEqual(sym.lookup(0x22EE382).name, "record_default_clear_triangle")


if __name__ == "__main__":
    unittest.main()
