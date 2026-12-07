#!/usr/bin/env python3
"""Read-only ELF/PE + saved-log check of regular composition and present.

The audited native receipts do not certify a nonempty menu movie or displayed
pixels. Start-up clears, overlay or mode-15 prepasses are not menu evidence.
The script does not unpack/launch the title, stage a PE or load a GPU driver.
"""

import argparse
import json
import mmap
import re
import struct
from pathlib import Path

import pefile
from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_GRP_JUMP, CS_GRP_RET
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP

PE_DELTA = 0x10000
# ELF instruction heads, not file offsets. These cover the two terminal arms,
# the stock submit and CPU continuation, and the stock post-present order.
PINS = {
    0x0113CA51: "408a355cf1670d",
    0x0113D1F3: "4584ed0f85bc070000",
    0x0113D1FC: "4885db7417",
    0x0113D201: "803da4e8670d00750e488bbd60ffffff31f6",
    0x0113D213: "e8a81ee201",
    0x0113D218: "4584ed0f85b8070000",
    0x0113D221: "e8fa128e00",
    0x0113D9D4: "e8e716e201",
    0x0113DA4D: "e8eeff3b05",
    0x01A1E551: "e8ca6b7dff",
    0x01A1E599: "e852f2ffff",
    0x01A1E59E: "31ff5de9aaf48cfe",
    0x02DE7CD6: "ff5010",
    0x02F5F0C0: "554889e541574156",
    0x08521F70: "554889e5",
    0x08521FD7: "e814efd1f7",
    0x0852213B: "e8d070a400",
    0x08522217: "e8c422b9f7",
    0x0852235D: "e8ae588cfa",
    0x0852239A: "8b05c02fe905",
}


def need(condition, reason):
    if not condition:
        raise ValueError(reason)


def elf_loads(data):
    need(data[:6] == b"\x7fELF\x02\x01", "not a little-endian ELF64")
    off, step, count = (struct.unpack_from(fmt, data, at)[0]
                        for fmt, at in [("<Q", 32), ("<H", 54), ("<H", 56)])
    return [(v, v + size, raw) for p, flags, raw, v, _, size, _, _ in
            (struct.unpack_from("<II6Q", data, off + n * step) for n in range(count))
            if p == 1 and flags & 1]


def check_bytes(elf, baseline, staged):
    pe = pefile.PE(str(staged), fast_load=True)
    stock = pefile.PE(str(baseline), fast_load=True)
    pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]])
    # Match the IAT entry to the arena DLL, not just an indirect call opcode.
    imports = {i.address - pe.OPTIONAL_HEADER.ImageBase: i.name.decode("ascii")
               for dll in pe.DIRECTORY_ENTRY_IMPORT if dll.dll.lower() == b"skylinevice_arena.dll"
               for i in dll.imports if i.name}
    need(imports, "no arena IAT in staged image")
    changed = {0x0113D1FC, 0x0113D213, 0x0113D9D4, 0x0113DA4D,
               0x01A1E551, 0x01A1E599, 0x08521F70}
    with elf.open("rb") as handle, mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ) as data:
        loads = elf_loads(data)
        for site, hexbytes in PINS.items():
            expected = bytes.fromhex(hexbytes)
            offset = next(off + site - start for start, end, off in loads if start <= site < end)
            rva = site + PE_DELTA
            need(data[offset:offset+len(expected)] == expected, f"ELF pin changed at {site:08X}")
            need(stock.get_data(rva, len(expected)) == expected, f"baseline PE pin changed at {site:08X}")
            if site not in changed:
                need(pe.get_data(rva, len(expected)) == expected, f"staged continuation changed at {site:08X}")
    guards = (0x0113D9D4, 0x0113DA4D, 0x08521F70)
    for site in guards:
        need(pe.get_data(site + PE_DELTA, 2) == b"\x0f\x0b", f"expected a focused guard at {site:08X}")

    cs = Cs(CS_ARCH_X86, CS_MODE_64)
    cs.detail = True

    def thunk(site, symbol, rejoins):
        rva = site + PE_DELTA
        b = pe.get_data(rva, 5)
        need(len(b) == 5 and b[0] == 0xE9, f"ELF {site:08X} has no near-jmp detour")
        entry = rva + 5 + struct.unpack_from("<i", b, 1)[0]
        # Follow local branch edges inside a thunk and stop on a rejoin,
        # out-of-thunk stock replay, guard, or return. Don't scan neighbors.
        todo, seen, calls, destinations, traps = [entry], set(), set(), set(), 0
        while todo:
            pc = todo.pop()
            if pc in seen:
                continue
            seen.add(pc)
            if not entry <= pc < entry + 0x340:
                destinations.add(pc)
                continue
            insn = next(cs.disasm(pe.get_data(pc, 15), pc, count=1), None)
            if insn is None:
                raise ValueError(f"undecodable thunk at PE {pc:08X}")
            if insn.mnemonic == "ud2":
                traps += 1
                continue
            if insn.group(CS_GRP_RET):
                continue
            operand = insn.operands[0] if insn.operands else None
            if insn.mnemonic == "call" and operand is not None and operand.type == X86_OP_MEM and operand.mem.base == X86_REG_RIP:
                name = imports.get(pc + insn.size + operand.mem.disp)
                if name is not None:
                    calls.add(name)
            if insn.group(CS_GRP_JUMP):
                if operand is None or operand.type != X86_OP_IMM:
                    raise ValueError(f"unexpected indirect jump in thunk at PE {pc:08X}")
                todo.append(operand.imm)
                if insn.mnemonic == "jmp":
                    continue
            todo.append(pc + insn.size)
        need(calls == {symbol}, f"ELF {site:08X}: expected {symbol}; reached {calls}")
        need({va + PE_DELTA for va in rejoins} <= destinations and traps > 0,
             f"ELF {site:08X}: missing rejoin(s) or focused refusal (destinations {sorted(hex(x) for x in destinations)}, traps {traps})")
        return {"entry_pe_rva": f"{entry:08X}", "arena_import": symbol,
                "rejoins_elf": [f"{v:08X}" for v in rejoins]}

    return {
        "verified_elf_and_baseline_pins": len(PINS),
        "focused_guards_elf": [f"{v:08X}" for v in guards],
        "direct_route": thunk(0x0113D1FC, "skylinevice_record_regular_direct_primary", [0x0113D201, 0x0113D218]),
        "sampled_route": thunk(0x0113D213, "skylinevice_compose_regular_ui", [0x0113D218]),
        "finish_mode": thunk(0x01A1E551, "skylinevice_set_regular_finish_mode", [0x01A1E556]),
        "frame_end": thunk(0x01A1E599, "skylinevice_finish_and_present_regular_frame", [0x01A1E59E]),
    }


KEY = r"FrameGeneration \{ owner: (\d+), epoch: (\d+), slot: (\d+), generation: (\d+) \}"
LOG_PATTERNS = {
    "sampled": re.compile(r"SkylineVice composited regular color (?P<image>0x[\da-f]+) into primary slot (?P<title_slot>\d+) for " + KEY + "$"),
    "direct": re.compile(r"SkylineVice regular tail wrote primary slot (?P<title_slot>\d+) directly for " + KEY + "$"),
    "submit": re.compile(r"SkylineVice primary queue receipt SubmittedFrame\(" + KEY + r"\), acquired image (?P<acquire>\d+) \((?P<image>0x[\da-f]+)\), present Ok\(Presented\)$"),
    "advance": re.compile(r"SkylineVice retained native completion SubmittedFrame\(" + KEY + r"\); advanced title epoch to (?P<next>\d+) and slot to (?P<next_slot>\d+)/(?P<slots>\d+)$"),
    "present": re.compile(r"SkylineVice regular frame " + KEY + r" presented image (?P<acquire>\d+) in output generation (?P<output>\d+): Presented$"),
}


def check_log(path):
    data = path.read_bytes()
    encoding = ("utf-16" if data.startswith((b"\xff\xfe", b"\xfe\xff")) else
                "utf-16-le" if data[1:2] == b"\0" else "utf-8-sig")
    records = {tag: {} for tag in LOG_PATTERNS}
    for row, line in enumerate(data.decode(encoding, errors="replace").splitlines(), 1):
        for tag, pattern in LOG_PATTERNS.items():
            hit = pattern.search(line)
            if hit is None:
                continue
            named = set(pattern.groupindex.values())
            key = tuple(int(hit[i]) for i in range(1, pattern.groups+1) if i not in named)
            need(key not in records[tag], f"duplicate {tag} receipt for recording {key} at line {row}")
            records[tag][key] = (row, hit.groupdict())
    complete = []
    for key in sorted(records["submit"].keys() & records["advance"].keys() & records["present"].keys()):
        routes = [route for route in ("sampled", "direct") if key in records[route]]
        if not routes:
            continue
        need(len(routes) == 1, f"both terminal routes recorded for {key}")
        route = routes[0]
        tags = (route, "submit", "advance", "present")
        lines = [records[tag][key][0] for tag in tags]
        values = {tag: records[tag][key][1] for tag in tags}
        arrive = values["advance"]
        need(lines == sorted(set(lines)), f"out-of-order regular receipt for {key}: {lines}")
        need(int(arrive["next"]) == (key[1] + 1) & 0xFFFFFFFF and
             int(arrive["next_slot"]) == (int(values[route]["title_slot"]) + 1) % int(arrive["slots"]) and
             values["submit"]["acquire"] == values["present"]["acquire"],
             f"inconsistent logical slot / acquired image / successor {key}: {values}")
        complete.append({"key": key, "route": route, "lines": dict(zip(tags, lines)), "values": values})
    need(complete, "no complete terminal write → queue receipt → successor → regular present correlation")
    return {"exact_complete_correlations": len(complete),
            "recognized_log_records": {tag: len(rows) for tag, rows in records.items()},
            "first": complete[0], "last": complete[-1], "proves_visible_menu_contents": False}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for flag in ("elf", "baseline", "stage", "stderr-log"):
        p.add_argument("--" + flag, type=Path, required=True)
    args = p.parse_args()
    result = {"static_chain": check_bytes(args.elf, args.baseline, args.stage),
              "saved_native_receipts": check_log(args.stderr_log)}
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
