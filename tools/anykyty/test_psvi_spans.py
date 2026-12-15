import csv
import io
from pathlib import Path
import tempfile
import unittest

if __package__:
    from .psvi_spans import INPUT, OUTPUT, CallSites, decode_spans, report
else:
    from psvi_spans import INPUT, OUTPUT, CallSites, decode_spans, report


HEADER = "seq\tkind\tthread\tqueue\taddress\tdwords\treturn_rva\n"
ROW = "1\tsubmit\t123\t0\t0xAC00\t128\t0x10107\n"
TRACE = HEADER + ROW + "2\trelease\t555\t0\t0xAC00\t6\t0x10107\n"
SPANS = "[anypsvi] spans forwarded=2 incomplete=0\n"
SHUTDOWN = "[anypsvi] shutdown enqueued=34 processed=34 dropped=0 depth=0 frames=5 releases=1 unmatched=0\n"


def resolver():
    body = bytes.fromhex("90 ff 15 00 00 00 00")
    return CallSites(body, [(0x100, 0x107, 0)], [(0x100, 0x107)],
                     {("site", 0x101): "site.caller", ("function", 0x100): "fn.parent"})


class SpanTests(unittest.TestCase):
    def test_receipts_allow_other_events_and_unrelated_binary_log_text(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "run.log"
            log.write_bytes(b"other \xff\n[anypsvi] sample enqueued=12\n" + (SHUTDOWN + SPANS).encode())
            out, summary = io.StringIO(), io.StringIO()
            report(io.StringIO(TRACE), resolver(), out, summary, log=log)
            self.assertEqual(len(out.getvalue().splitlines()), 3)
            self.assertIn("release\t0\t0x00000101\tdecoded-call\t1", summary.getvalue())

    def test_unverified_trace_emits_nothing(self):
        good = SPANS + SHUTDOWN
        bad = ["", SPANS, SHUTDOWN, good + SPANS, good + SHUTDOWN,
               good.replace("forwarded=2", "forwarded=1"), good.replace("releases=1", "releases=0"),
               good.replace("depth=0", "depth=1"), good.replace("processed=34", "processed=33"),
               good.replace("incomplete=0", "incomplete=1"), good.replace("dropped=0", "dropped=1"),
               good.replace("frames=5", ""), good.replace("depth=0", "depth=0 depth=0"),
               good.replace("processed=34", "processed=-34"), SPANS + "[anypsvi] shutdown counters unavailable\n"]
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "run.log"
            for content in bad:
                with self.subTest(content=content):
                    log.write_text(content, encoding="utf-8")
                    out, summary = io.StringIO(), io.StringIO()
                    with self.assertRaises(ValueError):
                        report(io.StringIO(TRACE), resolver(), out, summary, log=log)
                    self.assertEqual((out.getvalue(), summary.getvalue()), ("", ""))

    def test_preserves_order_fields_and_summarizes_by_site_kind_queue(self):
        events = (ROW + ROW.replace("1\t", "2\t", 1) +
                  "3\trelease\t555\t0\t0xAC00\t6\t0x10107\n"
                  "4\tsubmit\t555\t32\t0x100000000\t48\t0x10107\n"
                  "5\tsubmit\t555\t87\t0xBC00\t48\t0x0\n")
        out, summary = io.StringIO(), io.StringIO()
        report(io.StringIO(HEADER + events), resolver(), out, summary)
        reader = csv.DictReader(io.StringIO(out.getvalue()), delimiter="\t")
        rows = list(reader)
        self.assertEqual(reader.fieldnames, OUTPUT)
        self.assertEqual(["\t".join(row[k] for k in INPUT) for row in rows], events.splitlines())
        self.assertEqual([rows[0][k] for k in OUTPUT[len(INPUT):]],
                         ["0x00000107", "0x00000101", "0x00000100", "site.caller", "fn.parent", "decoded-call"])
        self.assertEqual(rows[-1]["producer_elf"], "")
        self.assertIn("submit\t0\t0x00000101\tdecoded-call\t2\n", summary.getvalue())
        self.assertIn("submit\t32\t0x00000101\tdecoded-call\t1\n", summary.getvalue())
        self.assertIn("release\t0\t0x00000101\tdecoded-call\t1\n", summary.getvalue())
        self.assertIn("submit\t87\t\tunknown-origin\t1\n", summary.getvalue())

    def test_no_guess_for_unresolved_origins(self):
        for rva, status in [("0", "unknown-origin"), ("0x0", "unknown-origin"),
                            ("0x107", "invalid-rva"), ("0x10105", "no-decoded-call"),
                            ("0x10109", "no-owner")]:
            with self.subTest(rva=rva):
                row, = decode_spans(io.StringIO(HEADER + ROW.replace("0x10107", rva)), resolver())
                self.assertEqual(row["status"], status)
                self.assertNotIn("site_elf", row)
                self.assertNotIn("producer_elf", row)

    def test_bad_header_sequence_and_width(self):
        for text in ["", HEADER.replace("queue", "Queue"), HEADER + "\n", HEADER + ROW + ROW,
                     HEADER + ROW.replace("1\t", "2\t", 1), HEADER + ROW.rstrip() + "\textra\n",
                     HEADER + ROW.rsplit("\t", 1)[0]]:
            with self.subTest(text=text), self.assertRaises(ValueError):
                list(decode_spans(io.StringIO(text), resolver()))

    def test_rejects_bad_event_fields(self):
        for index, value in [(0, "+1"), (1, "flip"), (1, "release"), (2, "0x33"), (2, "4294967296"),
                             (3, "31"), (3, "88"), (4, "ac00"), (4, "0x10000000000000000"),
                             (5, "-1"), (5, "0"), (5, "4_8"), (6, "0x100000000"), (6, "10107")]:
            with self.subTest(index=index, value=value), self.assertRaises(ValueError):
                fields = ROW.rstrip().split("\t")
                fields[index] = value
                list(decode_spans(io.StringIO(HEADER + "\t".join(fields)), resolver()))
        with self.assertRaises(ValueError):
            list(decode_spans(io.StringIO(HEADER + "1\trelease\t99\t32\t0xC0\t6\t0x0\n"), resolver()))


if __name__ == "__main__":
    unittest.main()
