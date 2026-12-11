"""GPU-free: CacheDcbEventPacketSizes symbol rows match the ELF, and the call is wired in the device stage."""

import csv
from pathlib import Path
import struct
import unittest

ROOT = Path(__file__).resolve().parents[4]
ELF = Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
TSV = ROOT / "tools/title-startup/installers/retail-1.0-symbols.tsv"
POOLS = ROOT / "crates/skylinevice-arena-host/src/abi/startup_legacy_descriptor_pools.rs"
OUTPUT = ROOT / "crates/skylinevice-arena-host/src/startup_output.rs"

# Independent literals.
PROLOGUE = bytes.fromhex("554889e5e847000000bf07000000e83d")
GLOBALS = {
    "DcbEventWriteSizeType7": 0x0E3BECF0,
    "DcbEventWriteSizeType15": 0x0E3BECE8,
    "DcbEventWriteSizeType16": 0x0E3BECEA,
    "DcbStallCommandBufferParserSize": 0x0E3BECEC,
    "DcbAcquireMemPacketSize": 0x0E3F57E2,
    "DcbCondExecPacketSize": 0x0E3F5810,
    "DcbJumpPacketSize": 0x0E3F5812,
    "DcbQueueEndOfPipeActionSize": 0x0E3F5808,
    "DcbRewindPacketSize": 0x0E3F5814,
}


def elf_bytes(data, va, n):
    phoff = struct.unpack_from("<Q", data, 0x20)[0]
    count = struct.unpack_from("<H", data, 0x38)[0]
    for i in range(count):
        t, _, off, v, _, fs, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + i * 56)
        if t == 1 and v <= va and va + n <= v + fs:
            return data[off + va - v: off + va - v + n]
    raise AssertionError(f"{va:#x} not in a loadable segment")


class DcbPacketSizes(unittest.TestCase):
    def rows(self):
        with TSV.open(encoding="utf-8", newline="") as f:
            return {r["name"]: r for r in csv.DictReader(f, delimiter="\t")}

    def test_function_row_matches_elf(self):
        row = self.rows()["CacheDcbEventPacketSizes"]
        self.assertEqual(row["kind"], "function")
        self.assertEqual(int(row["va"], 16), 0x03E47C10)
        self.assertEqual(bytes.fromhex(row["stock_bytes"]), PROLOGUE)
        if ELF.exists():
            self.assertEqual(elf_bytes(ELF.read_bytes(), 0x03E47C10, len(PROLOGUE)), PROLOGUE)

    def test_global_rows(self):
        rows = self.rows()
        for name, va in GLOBALS.items():
            self.assertEqual(int(rows[name]["va"], 16), va, name)
            self.assertEqual(rows[name]["kind"], "global")

    def test_call_wired_after_pools_in_device_stage(self):
        out = OUTPUT.read_text(encoding="utf-8")
        pools = out.index("create_legacy_descriptor_pools(&mut guest)")
        call = out.index("cache_dcb_event_packet_sizes(pe_base)")
        done = out.index("context.ranges_reserved = true")
        self.assertLess(pools, call)
        self.assertLess(call, done)
        self.assertEqual(out.count("cache_dcb_event_packet_sizes("), 1)
        src = POOLS.read_text(encoding="utf-8")
        self.assertIn('sym!("CacheDcbEventPacketSizes")', src)


if __name__ == "__main__":
    unittest.main()
