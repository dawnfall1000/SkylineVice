#!/usr/bin/env python3
"""Read-only PS5 AGC boundary check and embedded toolkit catalog. No detours."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
import csv
import hashlib
import mmap
import struct
from collections import Counter
from contextlib import ExitStack
from pathlib import Path

from capstone import CS_ARCH_X86, CS_MODE_64, Cs
from capstone.x86 import X86_INS_LEA, X86_INS_MOV, X86_OP_MEM, X86_OP_REG, X86_REG_RIP

ROOT = _SV_ROOT
SINKS = {
    0x08F68EE0: ("sceAgcCreateShader", 68),
    0x08F68EA0: ("sceAgcDriverRegisterResource", 62),
    0x08F68F60: ("sceAgcCbSetShRegisterRangeDirect", 37),
    0x08F690E0: ("sceAgcDcbSetCxRegistersIndirect", 33),
    0x08F690A0: ("sceAgcDcbJump", 17),
    0x08F68DC0: ("sceAgcJumpPatchSetTarget_0300", 16),
}
ENTRY_WINDOWS = (
    0x1340, 0x227E0, 0x6E830, 0x8DF30, 0x90520, 0xB44E0, 0x129BB0,
    0x1399A0, 0x1945B0, 0x26A900, 0x11F7180, 0x19889D0, 0x1989580,
    0x1A1FFA0, 0x31DD2E0, 0x85058A0, 0x850EF30, 0x850FEF0, 0x8510CB0,
    0x8511CA0, 0x8512C90, 0x851E830, 0x8547EE0,
)


def check(ok, message):
    if not ok:
        raise ValueError(message)


def read_elf(data):
    check(data[:6] == b"\x7fELF\x02\x01", "not ELF64 little-endian")
    phoff, = struct.unpack_from("<Q", data, 32)
    width, count = struct.unpack_from("<HH", data, 54)
    ranges = []
    for i in range(count):
        kind, _, off, va, _, size = struct.unpack_from("<IIQQQQ", data, phoff + width * i)
        if kind == 1:
            ranges.append((va, size, off))
    return ranges


def read_pe(data):
    check(data[:2] == b"MZ", "not MZ")
    start, = struct.unpack_from("<I", data, 0x3C)
    check(data[start:start + 4] == b"PE\0\0", "not PE")
    count, = struct.unpack_from("<H", data, start + 6)
    opt, = struct.unpack_from("<H", data, start + 20)
    ranges = []
    for i in range(count):
        _, va, size, off = struct.unpack_from("<IIII", data, start + 24 + opt + i * 40 + 8)
        ranges.append((va - 0x10000, size, off))
    return ranges


def at(data, ranges, va, size):
    for base, length, off in ranges:
        if base <= va and va + size <= base + length and off:
            start = off + va - base
            check(start + size <= len(data), f"truncated mapping {va:08X}")
            return data[start:start + size]
    raise ValueError(f"not file-backed: {va:08X}+{size:#x}")


def rel32(va, op):
    return va + len(op) + struct.unpack_from("<i", op, len(op) - 4)[0]


def rip_target(insns, reg, opcode):
    for insn in reversed(insns):
        if len(insn.operands) == 2:
            dst, src = insn.operands
            if (dst.type == X86_OP_REG and insn.reg_name(dst.reg) == reg
                    and src.type == X86_OP_MEM and src.mem.base == X86_REG_RIP
                    and insn.id == opcode):
                return insn.address + insn.size + src.mem.disp
    raise ValueError(f"no RIP reference for {reg} at {insns[-1].address:08X}")


def toolkit_catalog(elf, creates, registrations):
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = True
    end = max(registrations) + 5
    insns = list(md.disasm(elf(0x1340, end - 0x1340), 0x1340))
    index = {x.address: i for i, x in enumerate(insns)}
    rows = {}
    for va in sorted(creates):
        i = index[va]
        block = insns[i - 3:i]
        cell, header, code = (rip_target(block, reg, X86_INS_LEA) for reg in ("rdi", "rsi", "rdx"))
        meta = elf(header, 0x5D)
        header_size, size = struct.unpack_from("<II", meta, 0x40)
        check(meta[:8] == b"1234\x18\0\0\0", f"unexpected shader header {header:08X}")
        check(cell not in rows and code % 256 == 0 and size > 0 and size % 4 == 0,
              f"invalid toolkit row at {va:08X}")
        rows[cell] = (va, header, code, header_size, size, meta[0x5A], hashlib.sha256(elf(code, size)).hexdigest())
    result = []
    for va in sorted(registrations):
        i = index[va]
        block = insns[i - 12:i]
        cell = rip_target(block, "rax", X86_INS_MOV)
        name_va = rip_target(block, "r8", X86_INS_LEA)
        raw_name = elf(name_va, 256).partition(b"\0")[0]
        name = raw_name.decode("ascii")
        check(name.startswith("Agc::Toolkit::"), f"unexpected resource name {name!r}")
        create, header, code, header_size, size, stage, digest = rows.pop(cell)
        result.append((name, create, va, cell, header, code, header_size, size, stage, digest))
    check(not rows, "unmatched shader publication")
    return result


def verify(args, stack):
    def mapped(path, parse):
        fd = stack.enter_context(path.open("rb"))
        data = stack.enter_context(mmap.mmap(fd.fileno(), 0, access=mmap.ACCESS_READ))
        ranges = parse(data)
        return data, lambda va, n: at(data, ranges, va, n)

    raw, elf = mapped(args.elf, read_elf)
    check(hashlib.sha256(raw).hexdigest() == "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a",
          "ELF identity mismatch")
    _, baseline = mapped(args.baseline, read_pe)
    stages = [(p, mapped(p, read_pe)[1]) for p in args.stage]
    modified = {p: [] for p, _ in stages}
    with args.boundary.open(encoding="utf-8") as f:
        columns = list(csv.reader(f, delimiter="\t"))
    for va, (name, _) in SINKS.items():
        records = [r for r in columns if len(r) >= 5 and r[3] == f"0x{va:08X}"]
        check(len(records) == 1 and records[0][0] == name, f"boundary row mismatch: {va:08X}")
        op = elf(va, 16)
        check(op[:2] == b"\xff\x25" and op[6] == 0x68 and op[11] == 0xE9
              and rel32(va, op[:6]) + 0x10000 == int(records[0][4], 16), f"not a matching AGC PLT entry: {va:08X}")
        # PE staging can rewrite PLT stubs, so compare baseline to each stage,
        # not to ELF, and separately check the stock CALL/entry windows below.
        for path, stage in stages:
            if stage(va, 16) != baseline(va, 16):
                modified[path].append(va)

    counts = Counter()
    sites = {}
    addresses = {f"{v:08X}": v for v in SINKS}
    with args.census.open(encoding="utf-8") as f:
        for row in csv.DictReader(f, delimiter="\t"):
            sink = addresses.get(row["sink"].partition(" ")[0])
            if sink is None:
                continue
            va = int(row["producer_va"], 16)
            check(va not in sites and row["coverage"] == "uncovered", f"census duplicate/coverage change: {va:08X}")
            op = elf(va, 5)
            check(op[0] in (0xE8, 0xE9) and rel32(va, op) == sink and op.hex() == row["stock_bytes"].lower(),
                  f"census branch/bytes mismatch: {va:08X}")
            check(baseline(va, 5) == op, f"baseline branch differs: {va:08X}")
            for path, stage in stages:
                if stage(va, 5) != op:
                    modified[path].append(va)
            sites[va] = sink
            counts[sink] += 1
    check(counts == {va: n for va, (_, n) in SINKS.items()}, f"census count drift: {counts}")
    for va in ENTRY_WINDOWS:
        op = elf(va, 16)
        check(baseline(va, 16) == op, f"baseline entry differs: {va:08X}")
        for path, stage in stages:
            if stage(va, 16) != op:
                modified[path].append(va)
    for path, changes in modified.items():
        print(f"stage {path}: changed windows " + (", ".join(f"{a:08X}" for a in sorted(changes)) or "none"))
    catalog = toolkit_catalog(elf, [v for v, s in sites.items() if s == 0x08F68EE0 and v < 0x1F5E],
                              [v for v, s in sites.items() if s == 0x08F68EA0])
    check(len(catalog) == 62, "incomplete toolkit catalog")
    if args.catalog:
        with args.catalog.open("w", encoding="utf-8", newline="") as f:
            writer = csv.writer(f, delimiter="\t", lineterminator="\n")
            writer.writerow("name create register cell header code header_size code_size stage code_sha256".split())
            writer.writerows((row[0], *(f"{v:08X}" for v in row[1:9]), row[9]) for row in catalog)
    print(f"verified {len(SINKS)} PLT identities, {len(sites)} census edges, {len(ENTRY_WINDOWS)} candidate entry byte windows, {len(catalog)} toolkit shader rows")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    p.add_argument("--baseline", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    p.add_argument("--boundary", type=Path, default=ROOT / "target/census/boundary.tsv")
    p.add_argument("--census", type=Path, default=ROOT / "target/census/census.tsv")
    p.add_argument("--stage", type=Path, action="append", default=[])
    p.add_argument("--catalog", type=Path, help="write local metadata only; no shader payload bytes")
    with ExitStack() as stack:
        verify(p.parse_args(), stack)
