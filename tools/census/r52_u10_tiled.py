"""CPU-only verification of the u10 cut and deferred_tiled r49 receipts.

Usage: py -3.12 -B tools/census/r52_u10_tiled.py D:/SkylineVice
Requires capstone. Does not stage or launch a PE, run a shader, or open a device.
"""

import argparse
import bisect
import csv
import mmap
import struct
import sys
from pathlib import Path

import capstone as cs

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))
from installers.post.attach_ps5_deferred_tiled_bounds import (  # noqa: E402
    ANCHORS, EXPORTS, FIRST_RANGE_REJOIN, REJOIN, SITE, SITES, STOCK, install_tiled_screen_bounds,
)


def pe_read(image):
    p = struct.unpack_from("<I", image, 0x3C)[0]
    assert image[p:p + 4] == b"PE\0\0"
    count, size = struct.unpack_from("<H12xH", image, p + 6)
    sections = []
    for i in range(count):
        _, va, n, pos = struct.unpack_from("<4I", image, p + 24 + size + 8 + 40 * i)
        if n:
            sections.append((va, va + n, pos))
    sections.sort()
    starts = [s[0] for s in sections]

    def read(rva, n):
        i = bisect.bisect_right(starts, rva) - 1
        va, end, pos = sections[i]
        assert i >= 0 and va <= rva <= rva + n <= end, hex(rva)
        return image[pos + rva - va:pos + rva - va + n]

    return read


def elf_read(image):
    p = struct.unpack_from("<Q", image, 0x20)[0]
    stride, count = struct.unpack_from("<HH", image, 0x36)
    segments = []
    for i in range(count):
        kind, _, pos, va, _, n = struct.unpack_from("<II4Q", image, p + stride * i)
        if kind == 1:
            segments.append((va, va + n, pos))

    def read(va, n):
        for start, end, pos in segments:
            if start <= va <= va + n <= end:
                return image[pos + va - start:pos + va - start + n]
        raise ValueError(f"not original file-backed ELF address: {va:#x}")

    return read


def verify_cut(root):
    pe = root / "target/ps5-boot-current/retail.exe"
    elf = root / "_decomp/ps5-retail/eboot.elf"
    with pe.open("rb") as p, elf.open("rb") as e, \
            mmap.mmap(p.fileno(), 0, access=mmap.ACCESS_READ) as pmap, \
            mmap.mmap(e.fileno(), 0, access=mmap.ACCESS_READ) as emap:
        read_elf = elf_read(emap)
        # The staged PE carries the armed cuts; check the installer against ELF bytes.
        read = lambda rva, n: read_elf(rva - 0x10000, n)  # noqa: E731
        assert pe_read(pmap)(REJOIN + 0x10000, 7) == read_elf(REJOIN, 7)
        for va, hexdata in ((SITE, STOCK), *ANCHORS):
            expected = bytes.fromhex(hexdata)
            assert read_elf(va, len(expected)) == expected, hex(va)
        buf, patches = bytearray(), []
        base, iat = 0x1000_1000, 0x0F9F_1000
        iats = {name: iat + 8 * i for i, name in enumerate(EXPORTS)}

        install_tiled_screen_bounds(buf, base, iats.__getitem__, lambda *a: patches.append(a), read)
        assert not buf and not patches
        install_tiled_screen_bounds(buf, base, iats.__getitem__, lambda *a: patches.append(a), read, enable=True)
        assert [p[0] - 0x10000 for p in patches] == list(SITES)
        disasm = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
        disasm.detail = True
        ins = list(disasm.disasm(buf, base))
        assert sum(i.size for i in ins) == len(buf)
        assert sum(i.mnemonic == "ud2" for i in ins) == len(SITES)
        jumps = {i.operands[0].imm - 0x10000 for i in ins if i.mnemonic == "jmp"}
        assert {REJOIN, FIRST_RANGE_REJOIN, SITE + len(bytes.fromhex(STOCK))} <= jumps
        calls = sorted(i.address + i.size + i.operands[0].mem.disp for i in ins if i.mnemonic == "call")
        assert calls == sorted(iats[n] for n in (EXPORTS[1], EXPORTS[2], EXPORTS[0], EXPORTS[2]))
        # Stock replay must load the same CPU effect global, not the thunk's RIP-relative neighbour.
        load, = [i for i in ins if i.mnemonic == "mov" and i.op_str.startswith("rax, qword ptr [rip")]
        assert load.address + load.size + load.operands[1].mem.disp == 0x0B3EFA88 + 0x10000
        print(f"cut: {len(ANCHORS) + 4} ELF windows; {len(SITES)} cuts; {len(buf)} thunk bytes")
        return read_elf(0x062FCD80, 8).hex()


def report(root):
    target = root / "target"
    with (target / "wk-r39-f1/shader/dt-inventory2.tsv").open(encoding="utf-8-sig", newline="") as f:
        links = list(csv.DictReader(f, delimiter="\t"))
    r49 = target / "shader-cache/r49"
    with (r49 / "lower-report.tsv").open(encoding="utf-8-sig", newline="") as f:
        stages = {r["key"]: r for r in csv.DictReader(f, delimiter="\t") if r["effect"] == "deferred_tiled"}
    assert len(links) == 33 and set(stages) == {r["key"] for r in links}
    passed = {k for k, s in stages.items() if s["lower"] == s["spv_check"] == s["spirv_val"] == "pass"}
    assert len(passed) == 23 and {int(stages[k]["ordinal"]) for k in set(stages) - passed} == {283, 284, 285, 286}
    assert [int(r["variation"]) for r in links if r["family"] == "1" and r["ordinal"] == "344"] == [1, 3, 5, 7]
    for key in passed:
        stage = stages[key]
        path, = list((r49 / "spv").glob(f"40000-*-{key}.spv"))
        assert path.stat().st_size == int(stage["spv_bytes"])
    cs278 = stages["e8ff34e145bf156d"]
    assert cs278["workgroup"] == "64x1x1" and cs278["reflection"] == "push=3d; in=0; out=0; descriptors=[0:0:StorageBuffer:USER[0]+0x0]"
    ps344 = stages["3b13f2b44c82868d"]
    assert "0:14:StorageImage" in ps344["reflection"] and "AtomicImageR32Uint" in ps344["reflection"]
    for key, offset, expected_size in (("8b52aa2a966373fa", 0, 20), ("3b13f2b44c82868d", 20, 56), ("e8ff34e145bf156d", 0, 12)):
        f, = list((r49 / "spv").glob(f"40000-*-{key}.spv"))
        data = f.read_bytes()
        words = struct.unpack(f"<{len(data) // 4}I", data)
        ptrs, variables, member_offsets, sets = {}, [], {}, []
        structs, arrays, constants = {}, {}, {}
        i = 5
        while i < len(words):
            end = i + (words[i] >> 16)
            assert i < end <= len(words)
            op, operands = words[i] & 0xFFFF, words[i + 1:end]
            if op == 32 and operands[1] == 9:  # OpTypePointer PushConstant
                ptrs[operands[0]] = operands[2]
            if op == 59 and operands[2] == 9:  # OpVariable PushConstant
                variables.append(operands[0])
            if op == 72 and operands[2] == 35:  # OpMemberDecorate Offset
                member_offsets.setdefault(operands[0], []).append(operands[3])
            if op == 71 and operands[1] == 34:  # OpDecorate DescriptorSet
                sets.append(operands[2])
            if op == 28:  # OpTypeArray
                arrays[operands[0]] = operands[2]
            if op == 30:  # OpTypeStruct
                structs[operands[0]] = operands[1:]
            if op == 43 and len(operands) == 3:  # OpConstant
                constants[operands[1]] = operands[2]
            i = end
        ptr, = variables
        assert sets and not any(sets)
        offsets = member_offsets[ptrs[ptr]]
        member, = structs[ptrs[ptr]]
        assert offsets == [0] and 4 * constants[arrays[member]] == expected_size
        assert offset + expected_size <= 128
    print(f"FXDB: {len(links)} pass/stage links, {len(stages)} stages, {len(passed)} validator receipts; PS 1-344 linked to all four conservative variations")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("root", type=Path)
    root = cli.parse_args().root
    verify_cut(root)
    report(root)
