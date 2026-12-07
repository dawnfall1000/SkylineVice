"""GPU-free byte check for the regular owner retirement cuts (r32-y4).

Usage: py -3.12 -I test_ps5_regular_owner_retire.py <baseline retail.exe> <staged retail.exe>

Checks, on the attached PE only (nothing is executed): both drain sites are `JMP rel32`
into a thunk that (1) copies RDI to RSI, (2) loads the image base into RDI, (3) calls the
`skylinevice_retire_regular_owner` IAT slot, (4) branches on 1/above-1, (5) replays the
original `CALL 039CED00` and (6) rejoins at site + 5. The baseline must hold the stock
bytes (and the ELF `039CED00` prologue / `039CED5A` lock xadd anchors).
"""
import struct
import sys

import capstone

PE_SHIFT = 0x10000
SITES = {0x0113D5CF: "e82c178902", 0x0113D5F1: "e80a178902"}
STOCK_TARGET = 0x039CED00


def sections(data):
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count, = struct.unpack_from("<H", data, pe + 6)
    opt, = struct.unpack_from("<H", data, pe + 20)
    base = pe + 24 + opt
    out = []
    for i in range(count):
        vsz, va, rsz, raw = struct.unpack_from("<IIII", data, base + i * 40 + 8)
        out.append((va, max(vsz, rsz), raw))
    return out


def offset(secs, rva):
    for va, size, raw in secs:
        if va <= rva < va + size:
            return raw + rva - va
    raise KeyError(hex(rva))


def main(baseline, staged):
    base, new = open(baseline, "rb").read(), open(staged, "rb").read()
    bs, ns = sections(base), sections(new)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    for site, stock in SITES.items():
        rva = site + PE_SHIFT
        o = offset(bs, rva)
        assert base[o:o + 5].hex() == stock, f"baseline bytes differ at {site:#x}"
        o = offset(ns, rva)
        assert new[o] == 0xE9, f"site {site:#x} is not a JMP"
        thunk = rva + 5 + struct.unpack_from("<i", new, o + 1)[0]
        t = offset(ns, thunk)
        seen = []
        for ins in md.disasm(new[t:t + 0x700], thunk):
            seen.append((ins.address, ins.mnemonic, ins.op_str))
            if ins.mnemonic == "ud2":
                break
        text = [f"{m} {ops}" for _, m, ops in seen]
        i_rsi = text.index("mov rsi, rdi")
        assert text[i_rsi + 1].startswith("lea rdi, [rip"), "image base not loaded after the argument copy"
        i_call = next(i for i in range(i_rsi, len(text)) if text[i].startswith("call qword ptr [rip"))
        assert text[i_call + 1] == "cmp eax, 1" and text[i_call + 2].startswith("je ") and text[i_call + 3].startswith("ja ")
        stock_call = [(a, m, o_) for a, m, o_ in seen if m == "call" and o_.startswith("0x") and int(o_, 16) == STOCK_TARGET + PE_SHIFT]
        assert len(stock_call) == 1, "stock destructor must be replayed exactly once"
        rejoin = [o_ for a, m, o_ in seen if m == "jmp" and o_.startswith("0x") and int(o_, 16) == site + 5 + PE_SHIFT]
        assert len(rejoin) == 2, f"expected two rejoins (stock replay and native skip) at {site + 5:#x}, got {rejoin}"
        assert seen[-1][1] == "ud2", "reject arm must trap"
        print(f"ok {site:#010x}: thunk {thunk:#x}, {len(seen)} instructions, replay call + native skip rejoin {site + 5:#x}")
    return 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:3]))
