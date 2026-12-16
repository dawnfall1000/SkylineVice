"""GPU-free checks for reviewed boundary coverage rules; no title execution."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
import struct
import tempfile
import unittest
from unittest.mock import Mock, patch

SPEC = importlib.util.spec_from_file_location("boundary_coverage", Path(__file__).with_name("boundary_coverage.py"))
assert SPEC is not None and SPEC.loader is not None
bc = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = bc
SPEC.loader.exec_module(bc)


class RuleTests(unittest.TestCase):
    def rule(self, classification="covered-inside", sites=(0x10, 0x20), spans=()):
        return bc.CoverageRule(classification, "reviewed", "census row", sites, spans)

    def readers(self, stage):
        original = {0x10: b"abcde", 0x20: b"12345"}
        return (lambda rva, n: original.get(rva - bc.SHIFT, b"")[:n],
                lambda rva, n: stage.get(rva - bc.SHIFT, b"")[:n])

    def test_all_arms_required(self):
        rb, rs = self.readers({0x10: b"\xe9abcd", 0x20: b"12345"})
        self.assertIsNone(bc.rule_status(self.rule(), rb, rs))
        rb, rs = self.readers({0x10: b"\xe9abcd", 0x20: b"\xe9wxyz"})
        self.assertEqual(bc.rule_status(self.rule(), rb, rs), "callee-covered-inside")

    def test_trap_missing_or_nonjump_does_not_cover(self):
        for bad in (b"\x0f\x0bxxx", b"\xccxxxx", b"\xe9", b"", b"98765"):
            with self.subTest(bad=bad):
                rb, rs = self.readers({0x10: b"\xe9abcd", 0x20: bad})
                self.assertIsNone(bc.rule_status(self.rule(), rb, rs))

    def test_unchanged_converter_jump_does_not_cover(self):
        same = lambda rva, n: b"\xe9abcd"[:n]
        self.assertIsNone(bc.rule_status(self.rule(sites=(0x10,)), same, same))
        retargeted = lambda rva, n: b"\xe9wxyz"[:n]
        self.assertIsNone(bc.rule_status(self.rule(sites=(0x10,)), same, retargeted))

    def test_stock_guard_requires_exact_bytes_in_both_images(self):
        rule = self.rule("stock-guard", (), ((0x10, b"abcde"),))
        rb, rs = self.readers({0x10: b"abcde"})
        self.assertEqual(bc.rule_status(rule, rb, rs), "callee-stock-guard")
        rb, rs = self.readers({0x10: b"abcdX"})
        self.assertIsNone(bc.rule_status(rule, rb, rs))
        missing = lambda rva, n: b""
        self.assertIsNone(bc.rule_status(rule, missing, rs))

    def test_phase_jobs_require_every_reviewed_guard_span(self):
        rules = bc.load_rules(bc.ROOT / "docs/engine/boundary-coverage/covered.tsv")
        for entry, count in ((0x0260EEA0, 27), (0x02611150, 17), (0x02611960, 202)):
            rule = rules[entry]
            original = dict(rule.stock_spans)
            self.assertEqual(len(original), count)
            staged = original.copy()
            _, rb = self.readers(original)
            _, rs = self.readers(staged)
            self.assertEqual(bc.rule_status(rule, rb, rs), "callee-stock-guard")
            for site, data in original.items():
                with self.subTest(entry=hex(entry), site=hex(site)):
                    staged[site] = bytes([data[0] ^ 1]) + data[1:]
                    self.assertIsNone(bc.rule_status(rule, rb, rs))
                    self.assertIsNone(bc.rule_status(rule, rs, rb))
                    staged[site] = data

    def test_stock_ok_and_pending(self):
        rb, rs = self.readers({})
        self.assertEqual(bc.rule_status(self.rule("stock-ok", ()), rb, rs), "callee-stock-ok")
        self.assertIsNone(bc.rule_status(self.rule("pending", ()), rb, rs))

    def digest_rule(self, length, digest):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "covered.tsv"
            path.write_text(
                "callee\tclass\treason\tevidence_site\tpatched_sites\tstock_spans\n"
                "002CDFE0\tstock-ok\treviewed\trow\t\t"
                f"002CDFE0:sha256:{length}:{digest};002CE17F:ab\n",
                encoding="utf-8",
            )
            return bc.load_rules(path)[0x002CDFE0]

    def test_stock_ok_requires_digest_and_exact_bytes_in_both_images(self):
        image = {0x002CDFE0: b"abcd", 0x002CE17F: b"\xab"}
        rule = self.digest_rule(4, hashlib.sha256(b"abcd").hexdigest())
        _, good = self.readers(image)
        self.assertEqual(bc.rule_status(rule, good, good), "callee-stock-ok")
        for site, data in ((0x002CDFE0, b"abcX"), (0x002CDFE0, b"abc"),
                           (0x002CE17F, b"\xac"), (0x002CE17F, b"")):
            with self.subTest(site=hex(site), data=data):
                _, bad = self.readers({**image, site: data})
                self.assertIsNone(bc.rule_status(rule, good, bad))
                self.assertIsNone(bc.rule_status(rule, bad, good))
                self.assertIsNone(bc.rule_status(rule, bad, bad))

        # Matching the hash of a short read cannot prove the declared span.
        short_rule = self.digest_rule(4, hashlib.sha256(b"abc").hexdigest())
        _, short = self.readers({**image, 0x002CDFE0: b"abc"})
        self.assertIsNone(bc.rule_status(short_rule, short, short))

    def test_stock_digest_rejects_bad_length_or_hash(self):
        digest = hashlib.sha256(b"abcd").hexdigest()
        for length, value in ((0, digest), (1048577, digest), (4, digest[:-1]),
                              (4, digest + "0"), (4, "g" + digest[1:]), (4, digest.upper())):
            with self.subTest(length=length, digest=value), self.assertRaises(ValueError):
                self.digest_rule(length, value)

    def test_manifest_validation(self):
        header = "callee\tclass\treason\tevidence_site\tpatched_sites\tstock_spans\n"
        for row in (
            "00000010\tcovered-inside\treviewed\trow\t\t\n",
            "00000010\tstock-guard\treviewed\trow\t\t\n",
            "0000001Z\tstock-ok\treviewed\trow\t\t\n",
            "00000010\twrong\treviewed\trow\t\t\n",
            "00000010\tstock-ok\t\trow\t\t\n",
            "00000010\tstock-ok\treviewed\trow\t\t00000010:abc\n",
            "00000010\tstock-ok\treviewed\trow\t\t\n" * 2,
        ):
            with self.subTest(row=row), tempfile.TemporaryDirectory() as tmp:
                path = Path(tmp) / "covered.tsv"
                path.write_text(header + row, encoding="utf-8")
                with self.assertRaises(ValueError):
                    bc.load_rules(path)

    def test_classed_dictionary_guard_and_every_worker_call_are_pinned(self):
        entry = 0x012DE4A0
        rule = bc.load_rules(bc.ROOT / "docs/engine/boundary-coverage/covered.tsv")[entry]
        self.assertEqual(rule.classification, "stock-guard")
        (start, guard), (end, ret) = rule.stock_spans
        self.assertEqual((start, guard[:5], ret), (entry, bytes.fromhex("4885ff0f84"), b"\xc3"))
        self.assertEqual(start + len(guard) + int.from_bytes(guard[5:], "little", signed=True), end)
        body, *calls = rule.stock_hashes
        self.assertEqual(body[:2], (start, end - start + 1))
        snapshot = json.loads((bc.ROOT / "community-site/data/renderer.json").read_bytes())
        sites = {int(site, 16) for site, caller, target, kind, _ in snapshot["groups"]["binds"]
                 if caller == "03837D00" and target == "012DE4A0" and kind == "call"}
        self.assertEqual(len(sites), 34)
        self.assertEqual({at + size - 5 for at, size, _ in calls}, sites)

    def test_checked_in_manifest_is_conservative(self):
        rules = bc.load_rules(bc.ROOT / "docs/engine/boundary-coverage/covered.tsv")
        for callee in (0x011DE090, 0x0633D990):
            self.assertEqual(rules[callee].classification, "pending")
        self.assertIn(0x01BCBD6D, rules[0x01BCBCD0].patched_sites)
        self.assertIn(0x040D425A, rules[0x040D4180].patched_sites)
        for rule in rules.values():
            if rule.classification == "stock-guard":
                self.assertTrue(rule.stock_spans)


class EntryTests(unittest.TestCase):
    def test_only_reviewed_whole_entries_exclude_body(self):
        rb = lambda rva, n: b"abcde"[:n]
        rs = lambda rva, n: b"\xe9abcd"[:n] if rva == 0x10 + bc.SHIFT else rb(rva, n)
        for scope in ("observer", "partial", "whole", None):
            cuts = {} if scope is None else {0x10: bc.EntryCut(scope, b"abcde")}
            with self.subTest(scope=scope):
                self.assertEqual(bc.edge_status(0x10, 0x20, 0x30, rb, rs, cuts, {}, set()),
                                 "caller-entry-cut" if scope == "whole" else "UNCOVERED")
                self.assertEqual(bc.edge_status(0x30, 0x20, 0x10, rb, rs, cuts, {}, set()),
                                 "callee-entry-cut" if scope == "whole" else "UNCOVERED")

    def test_frontier_includes_backward_jump_and_ignores_truncation(self):
        code = b"\xe8" + struct.pack("<i", 11) + b"\xe9" + struct.pack("<i", -10) + b"\xe8"
        self.assertEqual(list(bc.candidate_sites(code, 32, {32, 48})),
                         [(32, 48, "call"), (37, 32, "jmp")])

    def test_frontier_rejects_another_known_target_at_reviewed_site(self):
        code = b"\xe8" + struct.pack("<i", 11)
        section = (b".elf0", bc.SHIFT + 32, len(code), 0, len(code))
        with tempfile.TemporaryDirectory() as tmp, patch.object(bc, "ROOT", Path(tmp)), \
                patch.object(bc, "sections", return_value=[section]):
            path = Path(tmp) / "docs/engine/renderer-boundary/boundary.tsv"
            path.parent.mkdir(parents=True)
            path.write_text("va\tside\n30\tRENDERER\n", encoding="utf-8")
            output = Path(tmp) / "frontier.tsv"
            edge = dict(call_site="20", callee="31")
            with self.assertRaisesRegex(ValueError, "00000020 targets 00000030, expected 00000031"):
                bc.frontier(code, [edge], Mock(), output)
            edge["callee"] = "30"
            self.assertEqual(bc.frontier(code, [edge], Mock(return_value=code), output)["additional_candidates"], 0)
            with self.assertRaisesRegex(ValueError, "unreadable staged branch"):
                bc.frontier(code, [edge], Mock(return_value=code[:-1]), output)

    def test_signed_short_and_near_candidates(self):
        for kind, opcodes in (("jmp_short", [0xeb]), ("jcc_short", range(0x70, 0x80)),
                              ("loop", range(0xe0, 0xe3)), ("jrcxz", [0xe3])):
            for opcode in opcodes:
                with self.subTest(opcode=opcode):
                    code = bytes([opcode, 0x80])
                    self.assertEqual(list(bc.candidate_sites(code, 256, {130})), [(256, 130, kind)])
                    self.assertEqual(list(bc.candidate_sites(code[:1], 256, {130})), [])
        for opcode in range(0x80, 0x90):
            code = bytes([0x0f, opcode]) + struct.pack("<i", -262)
            self.assertEqual(list(bc.candidate_sites(code, 256, {0})), [(256, 0, "jcc_near")])
            self.assertEqual(list(bc.candidate_sites(code[:-1], 256, {0})), [])
        self.assertEqual(list(bc.candidate_sites(b"\x0f\x90\0\0\0\0", 0, {6})), [])

    def test_branch_candidates_overlap_and_survive_truncated_rel32(self):
        code = b"\x0f\x84\xeb\x00\x00\x00"
        self.assertEqual(list(bc.candidate_sites(code, 0, {241, 4})),
                         [(0, 241, "jcc_near"), (2, 4, "jmp_short")])
        self.assertEqual(list(bc.candidate_sites(b"\xe8\x70\xfd", 32, {32})),
                         [(33, 32, "jcc_short")])

    def test_frontier_compares_exact_branch_width_without_granting_coverage(self):
        code = b"\x75\xfe\x0f\x85\xf8\xff\xff\xff"
        staged = code[:-1] + b"\x00"
        section = (b".elf0", bc.SHIFT + 32, len(code), 0, len(code))
        with tempfile.TemporaryDirectory() as tmp, patch.object(bc, "ROOT", Path(tmp)), \
                patch.object(bc, "sections", return_value=[section]):
            path = Path(tmp) / "docs/engine/renderer-boundary/boundary.tsv"
            path.parent.mkdir(parents=True)
            path.write_text("va\tside\n20\tMIXED\n", encoding="utf-8")
            output = Path(tmp) / "frontier.tsv"
            def read(at, n):
                offset = at - section[1]
                return staged[offset:offset+n]
            result = bc.frontier(code, [], read, output)
            self.assertEqual(result["additional_candidates"], 2)
            self.assertEqual(result["branch_candidates"]["jcc_short"], 1)
            self.assertEqual(result["branch_candidates"]["jcc_near"], 1)
            self.assertEqual(output.read_text(encoding="utf-8").splitlines()[1:], [
                "00000020\t00000020\tjcc_short\t0\tcandidate",
                "00000022\t00000020\tjcc_near\t1\tcandidate",
            ])
            for limit in (1, 7):
                staged = code[:limit]
                with self.assertRaisesRegex(ValueError, "unreadable staged branch"):
                    bc.frontier(code, [], read, output)

    def test_boundary_receipt_hashes_closed_reports_and_publishes_atomically(self):
        with tempfile.TemporaryDirectory() as tmp:
            report = Path(tmp)
            receipt = report / "boundary.json"
            tables = {"addresses.tsv": b"section\n", "edges.tsv": b"caller\tsite\r\n", "frontier.tsv": b"site\ttarget\n"}
            for name, data in tables.items():
                (report / name).write_bytes(data)
            with patch.object(Path, "replace", side_effect=OSError("interrupted")):
                with self.assertRaisesRegex(OSError, "interrupted"):
                    bc.publish_receipt(report, {"targets": 1})
            self.assertEqual({p.name for p in report.iterdir()}, set(tables))
            bc.publish_receipt(report, {"targets": 1})
            result = json.loads(receipt.read_text(encoding="utf-8"))
            self.assertEqual(result["targets"], 1)
            self.assertEqual(result["report_sha256"],
                             {name: hashlib.sha256(data).hexdigest() for name, data in tables.items()})

    def test_materialized_targets_remain_candidates(self):
        code = b"\x4c\x8d\x0d"+struct.pack("<i", -0x17)+b"\x90"
        preferred = 0x140000000
        data = code+struct.pack("<QQ",preferred+bc.SHIFT+0x20,0x20)
        self.assertEqual(list(bc.address_candidates(data,0x30,{0x20},preferred,True)),
                         [(0,0x20,"rip_lea",7),(8,0x20,"preferred_pointer",8),(16,0x20,"elf_word",8)])
        self.assertEqual(list(bc.address_candidates(code,0x30,{0x20},preferred,False)),[])
        self.assertEqual(list(bc.address_candidates(code[:-1],0x30,{0x10},preferred,True)),[])

    def test_stock_edge_identity_and_duplicate(self):
        edge = dict(call_site="20", callee="30", kind="call")
        rb = lambda r, n: b"\xe8" + struct.pack("<i", 11)
        bc.validate_edges([edge], rb)
        for group in ([edge, edge], [dict(edge, kind="jmp")], [dict(edge, callee="31")]):
            with self.assertRaises(ValueError):
                bc.validate_edges(group, rb)

    def test_only_mapped_branch_gets_site_credit(self):
        rb = lambda r, n: b"\xe8" + struct.pack("<i", 11)
        for op, section, expected in [(0x90, b".svtext", "UNCOVERED"),
                                      (0xe9, b".data", "UNCOVERED"),
                                      (0xe9, b".svtext", "site-arm")]:
            rs = lambda r, n: (bytes([op]) + struct.pack("<i", 15))[:n]
            self.assertEqual(bc.edge_status(16, 32, 48, rb, rs, {}, {}, lambda _: section), expected)

    def test_probe_at_site_is_not_a_site_arm(self):
        rb = lambda r, n: b"abcde"[:n]
        rs = lambda r, n: b"\xe9abcd"[:n]
        cuts = {0x10: bc.EntryCut("observer", b"abcde")}
        self.assertEqual(bc.edge_status(0x10, 0x10, 0x20, rb, rs, cuts, {}, set()), "UNCOVERED")

    def test_whole_entry_requires_verified_stock_and_jump(self):
        cuts = {0x10: bc.EntryCut("whole", b"abcde")}
        rb = lambda rva, n: b"abcde"[:n]
        for staged in (b"abcde", b"\x0f\x0bxxx", b"\xe9", b""):
            self.assertFalse(bc.whole_entry_installed(0x10, cuts, rb, lambda r, n: staged))
        self.assertFalse(bc.whole_entry_installed(0x10, cuts, lambda r, n: b"wrong",
                                                lambda r, n: b"\xe9abcd"))

    def test_resource_access_requires_both_owners(self):
        image = bytearray(256)
        def read(at, n):
            return bytes(image[at:at+n])
        def jump(at, dest):
            image[at:at+5] = b"\xe9" + struct.pack("<i", dest - at - 5)
        jump(0, 32)
        self.assertFalse(bc.resource_access_chain(0, read))
        block = bytes.fromhex("57565251415041514883ec084c8d0d") + struct.pack("<i", -51)
        block += bytes.fromhex("ff15000000004883c4084885d20f84050000004883c430c341594158595a5e5f")
        image[32:32+len(block)] = block
        jump(32+len(block), 128)
        self.assertFalse(bc.resource_access_chain(0, read))
        access = bytes.fromhex("488d3d") + struct.pack("<i", -135)
        access += bytes.fromhex("4883ec08ff15000000004883c40885c07501c30f0b")
        image[128:128+len(access)] = access
        self.assertTrue(bc.resource_access_chain(0, read))
        jump(32+len(block), 6)  # observer rejoins the stock body
        self.assertFalse(bc.resource_access_chain(0, read))

    def test_known_probe_and_partial_manifest(self):
        cuts = bc.load_entry_cuts(bc.ROOT / "docs/engine/boundary-coverage/entry-cuts.tsv")
        self.assertEqual(cuts[0x05309A50].scope, "observer")
        self.assertEqual(cuts[0x05308C40].scope, "partial")
        self.assertEqual(cuts[0x011EBD40].scope, "whole")


from boundary_coverage import SHIFT, inside_console_storage_cut, reader  # noqa: E402


class BoundaryCoverageTests(unittest.TestCase):
    def setUp(self):
        self.site = 0x002F2164 + SHIFT
        self.rejoin = 0x002F2196 + SHIFT
        self.thunk = 0x100A0000
        self.window = bytes.fromhex("4889f0482b0522cc0c0e")
        self.join = bytes.fromhex("4889dfe892040000")

    def reljmp(self, at, target):
        return b"\xe9" + struct.pack("<i", target - at - 5)

    def proof(self, *, callee=0x002F20C0, stock=True, staged=True, rejoin=True, section=b".svtext"):
        jump = self.reljmp(self.site, self.thunk) + b"\x90" * 5
        base = {self.site: self.window if stock else b"\x00" * 10, self.rejoin: self.join}
        stage = {self.site: jump if staged else self.window, self.rejoin: self.join if rejoin else b"", self.thunk: b"\x55"}
        return inside_console_storage_cut(
            callee, lambda at, n: base.get(at, b"")[:n],
            lambda at, n: stage.get(at, b"")[:n], Mock(return_value=section),
        )

    def test_requires_exact_stock_window_and_staged_svtext_detour(self):
        self.assertTrue(self.proof())
        for case in ({"stock": False}, {"staged": False}, {"rejoin": False}, {"section": b".elf0"}):
            with self.subTest(case=case):
                self.assertFalse(self.proof(**case))

    def test_camera_storage_requires_release_detour_and_unwind(self):
        self.site = 0x0330C5BA + SHIFT
        self.rejoin = 0x0330C5EE + SHIFT
        self.window = bytes.fromhex("4889f0482b05cc270b0b")
        self.join = bytes.fromhex("4883c4085b5de93760fefc")
        callee = 0x0330C590
        self.assertTrue(self.proof(callee=callee))
        for case in ({"stock": False}, {"staged": False}, {"rejoin": False}, {"section": b".elf0"}):
            with self.subTest(case=case):
                self.assertFalse(self.proof(callee=callee, **case))
        rule = bc.load_rules(bc.ROOT / "docs/engine/boundary-coverage/covered.tsv")[callee]
        self.assertEqual(rule.patched_sites, (0x0330C5BA, 0x002F2630))
        self.assertEqual(rule.stock_spans[0][0], 0x0330C597)

    def test_grid_storage_requires_both_observers_cut_gate_and_rejoin(self):
        callee = 0x002F0BE0
        rule = bc.load_rules(bc.ROOT / "docs/engine/boundary-coverage/covered.tsv")[callee]
        cuts = {
            callee: bytes.fromhex("554889e541574156"),
            0x002F0C1C: bytes.fromhex("4889f0482b056ae10c0e"),
            0x002F2630: bytes.fromhex("554889e54157"),
        }
        gate = bytes.fromhex("488b77184885f6743b0fb74b10f6c1047432")
        self.assertEqual(rule.patched_sites, tuple(cuts))
        self.assertEqual(rule.stock_spans, ((0x002F0C0A, gate),))
        base = {va + SHIFT: data for va, data in cuts.items()}
        base[0x002F0C0A + SHIFT] = gate
        base[0x002F0C4E + SHIFT] = bytes.fromhex("4889dfe8da190000")
        stage = base.copy()
        targets = {}
        for i, (va, data) in enumerate(cuts.items()):
            at = va + SHIFT
            target = self.thunk + i * 0x100
            targets[at] = target
            stage[at] = self.reljmp(at, target) + b"\x90" * (len(data) - 5)
            stage[target] = b"\x55"

        def covered(stock=base, patched=stage, outside=None):
            def rb(at, n):
                return stock.get(at, b"")[:n]

            def rs(at, n):
                return patched.get(at, b"")[:n]

            def section_at(at):
                return b".svtext" if at in targets.values() and at != outside else b".elf0"

            return (bc.rule_status(rule, rb, rs) == "callee-covered-inside"
                    and inside_console_storage_cut(callee, rb, rs, section_at))

        self.assertTrue(covered())
        for site, target in targets.items():
            with self.subTest(site=hex(site - SHIFT)):
                self.assertFalse(covered(patched={**stage, site: base[site]}))
                self.assertFalse(covered(patched={**stage, site: stage[site][:-1] + b"\xcc"}))
                self.assertFalse(covered(patched={**stage, target: b""}))
                self.assertFalse(covered(outside=target))
        for site, data in base.items():
            with self.subTest(stock=hex(site - SHIFT)):
                damaged = data[:-1] + bytes([data[-1] ^ 1])
                self.assertFalse(covered(stock={**base, site: damaged}))
                if site not in targets:
                    self.assertFalse(covered(patched={**stage, site: damaged}))

    def test_file_backed_read_cannot_cross_raw_section_end(self):
        pe = bytearray(256)
        struct.pack_into("<I", pe, 0x3C, 64)
        struct.pack_into("<H", pe, 70, 1)
        struct.pack_into("<8sIIII", pe, 88, b".elf0", 12, 0x1000, 4, 192)
        pe[192:200] = b"ABCDjunk"
        read = reader(pe)
        self.assertEqual(read(0x1000, 4), b"ABCD")
        self.assertEqual(read(0x1003, 2), b"")
        self.assertEqual(read(0x1004, 1), b"")


class Walk(unittest.TestCase):
    def trace(self, code, roots=(0x100,)):
        from iced_x86 import Decoder
        return list(bc.walk_root(Decoder(64, code), 0x100, 0x100+len(code), 0x100, set(roots)))

    def test_both_arms_indirect_call_and_tail(self):
        seen = self.trace(bytes.fromhex("7503 ffd0 c3 ff6028"))
        self.assertEqual([(site, kind) for site, kind, _, _ in seen],
                         [(0x100, "conditional"), (0x102, "indirect_call"),
                          (0x104, "return"), (0x105, "indirect_jump")])

    def test_alternate_entry_even_when_displacement_decodes(self):
        def read(code):
            return lambda va, n: code[va-bc.SHIFT:va-bc.SHIFT+n]
        stock = read(bytes.fromhex("488b11488b0fc3"))
        staged = read(bytes.fromhex("e90000909090c3"))
        transfers = [(0, 100, i) for i in (0, 3, 5)]
        self.assertEqual(list(bc.interior_targets(stock, staged, transfers)),
                         [(0, 100, 3, 0, "e900009090")])
        self.assertFalse(list(bc.interior_targets(staged, staged, transfers)))

    def test_unknowns_and_cycles(self):
        for code, kind in [("ebfe", "jump"), ("0f", "invalid"), ("eb30", "outside"),
                           ("0f0b", "special"), ("e8ffffff00 c3", "unexpanded_call")]:
            self.assertIn(kind, [r[1] for r in self.trace(bytes.fromhex(code))])
        self.assertEqual(self.trace(b"\x90\xc3", (0x100,0x101))[0][1], "sibling")


if __name__ == "__main__":
    unittest.main()
