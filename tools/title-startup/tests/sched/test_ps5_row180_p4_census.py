"""Census P4: anchors match the original ELF and no anchor overlaps an r17 window."""
import csv
import sys
import unittest
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup"))
from installers.sched import attach_ps5_row180_p4_census as p4  # noqa: E402
import struct  # noqa: E402

REPO_MAIN = Path("D:/SkylineVice")
ELF = REPO_MAIN / "_decomp/ps5-retail/eboot.elf"
ELF_SHA = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
WINDOWS = REPO_MAIN / "target/wk-integ-r17/r17-app-windows.tsv"


def elf_reader(data):
    phoff, = struct.unpack_from("<Q", data, 0x20)
    phn, = struct.unpack_from("<H", data, 0x38)
    phs, = struct.unpack_from("<H", data, 0x36)
    segs = []
    for i in range(phn):
        t, _fl, off, va, _pa, fs, _ms, _al = struct.unpack_from("<IIQQQQQQ", data, phoff + i * phs)
        if t == 1:
            segs.append((va, fs, off))

    def read(pe_va, n):
        va = pe_va - 0x10000
        for sva, fs, off in segs:
            if sva <= va < sva + fs:
                return data[off + va - sva: off + va - sva + n]
        raise KeyError(hex(va))
    return read


@unittest.skipUnless(ELF.is_file(), "retail ELF not mounted")
class P4Census(unittest.TestCase):
    def test_anchors_match_original_elf(self):
        import hashlib
        data = ELF.read_bytes()
        self.assertEqual(hashlib.sha256(data).hexdigest(), ELF_SHA)
        p4.install_row180_p4_census([], 0, None, None, elf_reader(data))
        self.assertGreaterEqual(len(p4.ANCHORS), 40)

    def test_mutation_is_refused(self):
        data = bytearray(ELF.read_bytes())
        read = elf_reader(bytes(data))
        for va in (0x064D7E96, 0x01BC9911, 0x014CA5DB):
            bad = lambda pe, n, va=va: (b"\x90" * n) if pe - 0x10000 == va else read(pe, n)
            with self.assertRaises(ValueError):
                p4.install_row180_p4_census([], 0, None, None, bad)

    @unittest.skipUnless(WINDOWS.is_file(), "r17 window audit not present")
    def test_no_overlap_with_r17_windows(self):
        wins = []
        for r in csv.DictReader(WINDOWS.open(), delimiter="\t"):
            a = int(r["pe_rva"], 16)
            wins.append((a, a + int(r["bytes"])))
        for va, hx in p4.ANCHORS.items():
            lo, hi = va + 0x10000, va + 0x10000 + len(hx) // 2
            self.assertFalse([w for w in wins if w[0] < hi and w[1] > lo], hex(va))
        self.assertEqual(p4.EXPORTS, ())


if __name__ == "__main__":
    unittest.main()
