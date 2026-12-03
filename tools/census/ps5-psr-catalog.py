"""Verify the embedded PSR registration table and emit shader metadata only."""

import argparse
import csv
import hashlib
import mmap
import struct
from pathlib import Path


EXPECTED_ELF = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
REGISTRATIONS = 0x09F11370
NAME_OFFSETS = 0x09EC73C0
COUNT = 515
PROGRAM_HEADER = struct.Struct("<IIQQQQQQ")
RELOCATION = struct.Struct("<QQq")


def catalog(data):
    if hashlib.sha256(data).hexdigest() != EXPECTED_ELF:
        raise ValueError("unexpected PS5 retail ELF")
    phoff, = struct.unpack_from("<Q", data, 32)
    phsize, phcount = struct.unpack_from("<HH", data, 54)
    if phsize != PROGRAM_HEADER.size:
        raise ValueError("unexpected program-header size")
    headers = list(PROGRAM_HEADER.iter_unpack(data[phoff:phoff + phsize * phcount]))

    def offset(address, size):
        for kind, _, file, va, _, file_size, _, _ in headers:
            if kind == 1 and va <= address and address + size <= va + file_size:
                return file + address - va
        raise ValueError(f"{address:#x}+{size:#x} is outside the ELF load segments")

    _, _, file, _, _, size, _, _ = next(h for h in headers if h[0] == 2)
    dynamic = dict(struct.iter_unpack("<QQ", data[file:file + size]))
    start = offset(dynamic[7], dynamic[8])
    relocations = {}
    for pos in range(start, start + dynamic[8], RELOCATION.size):
        address, info, target = RELOCATION.unpack_from(data, pos)
        if REGISTRATIONS <= address < REGISTRATIONS + COUNT * 24:
            if info != 8 or address in relocations:
                raise ValueError(f"unexpected relocation at {address:#x}")
            relocations[address] = target
    if len(relocations) != 2 * COUNT:
        raise ValueError("registration relocations do not cover the expected table")

    for index in range(COUNT):
        address = REGISTRATIONS + index * 24
        register_id, header_slot, code_slot = struct.unpack_from("<QQQ", data, offset(address, 24))
        if register_id != index or header_slot or code_slot:
            raise ValueError(f"invalid registration at index {index}")
        displacement, = struct.unpack_from("<i", data, offset(NAME_OFFSETS + 4 * index, 4))
        name_offset = offset(NAME_OFFSETS + displacement, 1)
        name_end = data.find(b"\0", name_offset, name_offset + 160)
        if name_end < 0:
            raise ValueError(f"unterminated program name at registration {index}")
        name = data[name_offset:name_end].decode("ascii")
        if not name.startswith("psr_"):
            raise ValueError(f"unexpected PSR program name {name!r}")

        header_va = relocations[address + 8]
        code_va = relocations[address + 16]
        header = offset(header_va, 0x60)
        if data[header:header + 8] != b"1234\x18\x00\x00\x00":
            raise ValueError(f"invalid AGC header at {header_va:#x}")
        header_size, code_size = struct.unpack_from("<II", data, header + 0x40)
        if header_size < 0x60 or not code_size or code_size % 4 or code_va % 256:
            raise ValueError(f"invalid program extent at registration {index}")
        offset(header_va, header_size)
        code = offset(code_va, code_size)
        yield {
            "id": index,
            "name": name,
            "stage_id": data[header + 0x5A],
            "header_elf_va": hex(header_va),
            "code_elf_va": hex(code_va),
            "code_size": code_size,
            "code_sha256": hashlib.sha256(data[code:code + code_size]).hexdigest(),
        }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("elf", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.elf.open("rb") as stream, mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as data:
        rows = list(catalog(data))
    with args.output.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
