#!/usr/bin/env python3
"""Emit the retail base AGC → engine join keys after checking the ELF tables.

AGC log values are decimal. Keep one row per engine selector, even when
multiple selectors produce the same AGC format and component route. This
index does not classify resource roles or option/depth-plane overrides.
"""

import argparse
import csv
import mmap
import struct
import sys


def elf_reader(data):
    if data[:6] != b"\x7fELF\x02\x01" or struct.unpack_from("<H", data, 18)[0] != 62:
        raise ValueError("expected a little-endian x86-64 ELF")
    phoff = struct.unpack_from("<Q", data, 32)[0]
    stride, count = struct.unpack_from("<HH", data, 54)
    loads = []
    for i in range(count):
        kind, _, offset, va, _, size, _, _ = struct.unpack_from(
            "<II6Q", data, phoff + stride * i
        )
        if kind == 1:
            loads.append((va, size, offset))

    def read(va, size):
        for start, length, offset in loads:
            if start <= va and va + size <= start + length:
                at = offset + va - start
                return data[at : at + size]
        raise ValueError(f"not a file-backed ELF address: {va:#x}")

    return read


def join_rows(read, census):
    seen = set()
    results = []
    for row in census:
        if row["type"] != "engine-format":
            continue
        code = int(row["code"], 16)
        if code in seen:
            raise ValueError(f"duplicate selector {code:#x}")
        seen.add(code)
        if code < 2:  # no base-table entries for these selectors
            continue
        address = 0x09E8DF00 + 8 * (code - 2)
        agc, route = struct.unpack("<II", read(address, 8))
        expected = tuple(int(word, 16) for word in row["base_agc_route"].split("/"))
        if (agc, route) != expected or address != int(row["base_entry"], 16):
            raise ValueError(f"base table mismatch for selector {code:#x}")
        if not agc:  # holes and stride-only selectors are not join keys
            if row["class"] == "base+view":
                raise ValueError(f"unexpected image selector {code:#x}")
            continue
        if row["class"] != "base+view":
            raise ValueError(f"unexpected non-image selector {code:#x}")
        sampled_address, sampled_pair = row["sampled_switch_case_agc_route"].split(":")
        switch_table = 0x09D4ED38
        displacement = struct.unpack("<i", read(switch_table + 4 * (code - 2), 4))[0]
        if (sampled_pair != row["base_agc_route"]
                or int(sampled_address, 16) != switch_table + displacement):
            raise ValueError(f"sampled switch differs for selector {code:#x}")
        descriptor, layout = row["layout_class_and_layout_record"].split(";")
        descriptor_va, classes = descriptor.split(":")
        layout_va, layout_bytes = layout.split(":")
        expected_classes = tuple(map(int, classes.split("/")))
        actual_classes = struct.unpack("<II", read(0x09EC51A0 + 8 * agc, 8))
        if (int(descriptor_va, 16) != 0x09EC51A0 + 8 * agc
                or actual_classes != expected_classes
                or int(layout_va, 16) != 0x09EC5760 + 10 * actual_classes[0]
                or read(int(layout_va, 16), 10) != bytes.fromhex(layout_bytes)):
            raise ValueError(f"AGC descriptor/layout mismatch for selector {code:#x}")
        stride_bits = struct.unpack("<I", read(0x09E8DC40 + 4 * (code - 1), 4))[0]
        if stride_bits != int(row["stride_bits"]):
            raise ValueError(f"stride mismatch for selector {code:#x}")
        fmt = row["vulkan_base_or_role"].split()[0].rstrip(";")
        results.append((agc, f"0x{agc:02X}", f"0x{code:02X}", f"0x{route:03X}",
                        f"0x{address:08X}", f"0x{int(sampled_address, 16):08X}", stride_bits, fmt))
    if seen != set(range(128)):
        raise ValueError("expected all 128 row252 engine selectors")
    return sorted(results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("elf", help="path to retail eboot.elf")
    parser.add_argument("census", help="path to row252-formats.tsv")
    args = parser.parse_args()
    with open(args.elf, "rb") as elf, open(args.census, encoding="utf-8-sig", newline="") as census:
        with mmap.mmap(elf.fileno(), 0, access=mmap.ACCESS_READ) as data:
            rows = join_rows(elf_reader(data), csv.DictReader(census, delimiter="\t"))
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerow(("agc_format_decimal", "agc_format_hex", "engine_format_hex", "agc_route_hex",
                     "base_entry_elf_va", "sampled_case_elf_va", "engine_stride_bits", "vk_sampled_format"))
    writer.writerows(rows)


if __name__ == "__main__":
    main()
