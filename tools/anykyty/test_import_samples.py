import io
import unittest

if __package__:
    from .import_samples import ARGS, BUILD, SHA, CallSites, engine_ids, executable_segments, join_samples
else:
    from import_samples import ARGS, BUILD, SHA, CallSites, engine_ids, executable_segments, join_samples


SITE = "27 libA.prx func app.exe 0x10107 0x410107\n"
SAMPLE = "libA.prx\tfunc\t0x410107\t27\t0x1\t0x2\t0x3\t0x4\t0x5\t0x6\n"


def decoder(code="90 ff 15 00 00 00 00", functions=None):
    data = bytes.fromhex(code)
    stop = 0x100 + len(data)
    ids = {("function", 0x100): "fn.parent", ("site", 0x101): "site.caller"}
    return CallSites(b"prefix" + data, [(0x100, stop, 6)], functions or [(0x100, stop)], ids)


def rows(sites=SITE, args=SAMPLE):
    stream = io.StringIO("\t".join(ARGS) + "\n" + args)
    return list(join_samples(io.StringIO(sites), stream, decoder()))


class ImportSamplesTests(unittest.TestCase):
    def test_six_byte_call_at_end_and_matching_engine_map_ids(self):
        row, = rows()
        self.assertEqual(row["return_elf"], "0x00000107")
        self.assertEqual(row["site_elf"], "0x00000101")
        self.assertEqual(row["producer_elf"], "0x00000100")
        self.assertEqual((row["site_id"], row["producer_id"]), ("site.caller", "fn.parent"))
        self.assertEqual([row[k] for k in ARGS[3:]], ["27", "0x1", "0x2", "0x3", "0x4", "0x5", "0x6"])

    def test_direct_and_register_calls(self):
        calls = decoder("e8 00 00 00 00 ff d0")
        self.assertEqual(calls.locate(0x105)["site_elf"], "0x00000100")
        self.assertEqual(calls.locate(0x107)["site_elf"], "0x00000105")

    def test_call_looking_tail_inside_movabs_and_middle_of_instruction(self):
        self.assertEqual(decoder("48 b8 00 00 00 e8 00 00 00 00").locate(0x10A),
                         {"status": "no-decoded-call"})
        self.assertEqual(decoder().locate(0x105), {"status": "no-decoded-call"})
        self.assertEqual(decoder().locate(0x100), {"status": "no-owner"})

    def test_ambiguous_function_owner(self):
        calls = decoder(functions=[(0x100, 0x107), (0x101, 0x107)])
        self.assertEqual(calls.locate(0x107), {"status": "ambiguous-owner"})

    def test_join_requires_all_three_keys(self):
        for field, replacement in [("libA", "libB"), ("func", "other"), ("0x410107", "0x420107")]:
            with self.subTest(field=field):
                row, = rows(SITE.replace(field, replacement))
                self.assertEqual(row["status"], "no-matching-site")
                self.assertNotIn("site_id", row)
                self.assertEqual(row["r9"], "0x6")

    def test_other_modules_and_invalid_rvas_have_no_title_attribution(self):
        for site, reason in [(SITE.replace("app.exe", "other.prx"), "other-module"),
                             (SITE.replace("0x10107", "0x107"), "invalid-rva")]:
            row, = rows(site)
            self.assertEqual(row["status"], reason)
            self.assertNotIn("producer_id", row)
            self.assertNotIn("return_elf", row)

    def test_rejects_mixed_duplicate_and_truncated_snapshots(self):
        for site, args in [(SITE, SAMPLE.replace("27", "28")), (SITE + SITE, SAMPLE),
                           (SITE, SAMPLE + SAMPLE), (SITE, SAMPLE[:-5])]:
            with self.assertRaises(ValueError):
                rows(site, args)

    def test_pin_checks(self):
        data = {"builds": [{"id": BUILD, "sha256": SHA}],
                "entries": [{"kind": "site", "id": "site.caller", "addresses": {BUILD: {"va": "0x101"}}}]}
        self.assertEqual(engine_ids(data), {("site", 0x101): "site.caller"})
        data["builds"][0]["sha256"] = None
        with self.assertRaises(ValueError):
            engine_ids(data)
        with self.assertRaises(ValueError):
            executable_segments(b"incorrect")


if __name__ == "__main__":
    unittest.main()
