"""Offline checks of verify_save_set: synthetic sets always, the user's installed set when present.

run: py -3.12 -B -m unittest tools/boot/test_verify_save_set.py   (from the repo root, or
     py -3.12 -B -m unittest test_verify_save_set from tools/boot). No title, GPU or window.
"""

import contextlib
import io
import os
from pathlib import Path
import struct
import tempfile
import unittest

import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))

import verify_save_set as vss


def container(kind=1, revision=3, stamp=1_796_595_923, name="Blood Sweat and Gear", slot="SARC0001",
              slot_index=1, body=b"\x7b" * 64):
    head = bytearray(vss.HEADER_SIZE)
    head[:4] = vss.MAGIC
    struct.pack_into("<7I", head, 4, 1, kind, revision, 0x180 if kind == 1 else 0, vss.HEADER_SIZE,
                     len(body), len(body))
    struct.pack_into("<Q", head, 0x20, stamp)
    encoded = name.encode("utf-16-le")
    head[0x28:0x28 + len(encoded)] = encoded
    head[0x128:0x128 + len(slot)] = slot.encode()
    struct.pack_into("<IfIIfI", head, 0x154, 0x9B808200, 75.24, slot_index, 0, 0.0,
                     vss.HEADER_SIZE + len(body))
    struct.pack_into("<I", head, 0x160, vss.header_hash(bytes(head)))
    return bytes(head) + body


def param(sub_title, user_param=0x9B808200):
    return struct.pack("<128s128s1024sIiq32s", b"GTA VI", sub_title.encode(), b"", user_param, 0, 0, b"")


def make_set(root: Path, slots=None, autosave=True):
    slots = slots if slots is not None else {
        "SARC0000": ("Recalibration", 1_795_304_802), "SARC0001": ("Blood Sweat and Gear", 1_796_595_923)}
    for slot, (name, stamp) in slots.items():
        directory = root / ("SAVEDATA" + slot)
        (directory / "sce_sys").mkdir(parents=True)
        (directory / slot).write_bytes(container(stamp=stamp, name=name, slot=slot, slot_index=int(slot[4:])))
        (directory / "sce_sys" / "param.bin").write_bytes(param(name))
        (directory / "sce_sys" / "blocks.bin").write_bytes(struct.pack("<Q", 96))
    if autosave:
        memory = root / "sce_sdmemory" / "1000"
        memory.mkdir(parents=True)
        data = container(stamp=1_796_595_917, name="(Autosave) Blood Sweat and Gear", slot="SARC0015", slot_index=15)
        (memory / "memory.dat").write_bytes(data.ljust(4096, b"\0"))
        (memory / "param.bin").write_bytes(param("(Autosave) Blood Sweat and Gear"))
    return root


class HeaderTests(unittest.TestCase):
    def test_valid_header_round_trips(self):
        header = vss.parse_header(container())
        self.assertEqual((header.kind, header.revision, header.slot_name, header.slot_index), (1, 3, "SARC0001", 1))
        self.assertEqual(header.display_name, "Blood Sweat and Gear")
        self.assertEqual(header.time_utc, "2026-12-06 22:25:23")

    def test_rejections_name_the_cause(self):
        good = container()
        cases = {
            "truncated": good[:100],
            "bad magic": b"JSAV" + good[4:],
            "kind 11": good[:8] + struct.pack("<I", 11) + good[12:],
            "needs revision 3": good[:12] + struct.pack("<I", 1) + good[16:],
            "hash mismatch": good[:0x30] + b"X" + good[0x31:],
            "+0x153": good[:0x153] + b"\x01" + good[0x154:],
            "+0x16C": good[:0x16E] + b"\x01" + good[0x16F:],
        }
        for expected, data in cases.items():
            with self.subTest(expected), self.assertRaises(vss.SaveFormatError) as caught:
                vss.parse_header(data)
            self.assertIn(expected, str(caught.exception))

    def test_body_shorter_than_recorded_is_truncated(self):
        with self.assertRaises(vss.SaveFormatError) as caught:
            vss.parse_header(container()[:-10])
        self.assertIn("truncated", str(caught.exception))

    def test_random_bytes_never_escape_as_other_exceptions(self):
        for seed in range(64):
            blob = bytes((seed * 131 + i * 17) & 0xFF for i in range(seed * 13))
            with self.assertRaises(vss.SaveFormatError):
                vss.parse_header(vss.MAGIC + blob)

    def test_hash_reads_bytes_as_signed(self):
        # 084047F0 uses movsx; a display name with bytes >= 0x80 separates the two readings.
        vss.parse_header(container(name="Caf\u00e9 \u2013 \u30c6\u30b9\u30c8"))


class SetTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name) / "PPSA38500"
        self.addCleanup(self.tmp.cleanup)

    def test_install_time_hides_the_real_order_and_fix_restores_it(self):
        make_set(self.root)
        same = 1_796_728_400
        for path in self.root.rglob("*"):
            if path.is_file():
                os.utime(path, (same, same))
        report = vss.load_save_set(self.root)
        self.assertFalse(report.ok)
        self.assertTrue(any("order in the title's list is undefined" in e for e in report.errors))
        vss.fix_mtimes(self.root, report)
        report = vss.load_save_set(self.root)
        self.assertTrue(report.ok, report.errors)
        self.assertEqual([e.slot for e in report.entries], ["SARC0001", "SARC0015", "SARC0000"])
        self.assertEqual(report.entries[0].name, "Blood Sweat and Gear")

    def test_broken_metadata_is_reported_not_raised(self):
        make_set(self.root)
        vss.fix_mtimes(self.root, vss.load_save_set(self.root))
        (self.root / "SAVEDATASARC0001" / "sce_sys" / "param.bin").write_bytes(b"short")
        (self.root / "SAVEDATASARC0000" / "sce_sys" / "blocks.bin").write_bytes(struct.pack("<Q", 3))
        (self.root / "sce_sdmemory" / "1000" / "memory.dat").write_bytes(b"\0" * 4096)
        (self.root / "notasave").mkdir()
        report = vss.load_save_set(self.root)
        text = "\n".join(report.errors)
        self.assertIn("Kyty requires exactly 1328", text)
        self.assertIn("blocks.bin is not a u64", text)
        self.assertIn("overwrites its header", text)
        self.assertTrue(any("notasave" in item for item in report.unsupported))

    def test_missing_root_and_cli_exit_codes(self):
        self.assertFalse(vss.load_save_set(self.root / "absent").ok)
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(vss.main([str(self.root / "absent")]), 2)
        make_set(self.root)
        with contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(vss.main([str(self.root), "--fix-mtimes"]), 0)
        self.assertIn("result: OK", out.getvalue())


@unittest.skipUnless(vss.default_root(), "the user's save set is not installed on this machine")
class InstalledSetTests(unittest.TestCase):
    """The user's own set: every container passes the title's header reader."""

    def test_user_set_loads(self):
        report = vss.load_save_set(vss.default_root())
        self.assertEqual(report.errors, [])
        self.assertEqual(len(report.containers), 5)
        story = [h for h in report.containers.values() if h.kind == 1]
        self.assertEqual(len(story), 3)
        # The installed set is live: a title boot may update the autosave after the original
        # import. Validate its current newest entry rather than pinning the first import's order.
        self.assertEqual(report.entries[0].real_timestamp, max(e.real_timestamp for e in report.entries))
        self.assertIn("Blood Sweat and Gear", {e.name.removeprefix("(Autosave) ") for e in report.entries})
        self.assertEqual({e.slot for e in report.entries}, {"SARC0000", "SARC0001", "SARC0015"})


if __name__ == "__main__":
    unittest.main()
