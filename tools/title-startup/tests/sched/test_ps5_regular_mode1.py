"""GPU-free byte check for the selected-primary regular tail (r33-z1).

Usage: py -3.12 -I test_ps5_regular_mode1.py <baseline retail.exe> <staged retail.exe>

Checks, on the attached PE only (nothing is executed):
* 0113D77B, 0113D4B7, 0113D1FC are `JMP rel32` into thunks that load the image base,
  call an IAT slot and trap on refusal; their continuations are 0113D782, 0113CF44
  (after `mov r13b,[rbp-91h]`) and 0113D218 / 0113D201 (RBX nonzero).
* 0114D77D / 0114D4BE are no longer UD2 guard stamps.
* the 0113CB41 bridge loads the selected color from `[rbp-0A0h]`, not RBX.
The baseline must hold the stock bytes.
"""
import struct
import sys

import capstone

PE_SHIFT = 0x10000
SITES = {
    0x0113D77B: ("31ffe83ecc3605", [0x0113D782]),
    0x0113D4B7: ("b90100000031f6e87de80a00", [0x0113CF44]),
    0x0113D1FC: ("4885db7417", [0x0113D218, 0x0113D201]),
}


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


def follow(md, new, ns, rva):
    o = offset(ns, rva)
    assert new[o] == 0xE9, f"site {rva:#x} is not a JMP"
    thunk = rva + 5 + struct.unpack_from("<i", new, o + 1)[0]
    t = offset(ns, thunk)
    seen = []
    for ins in md.disasm(new[t:t + 0x900], thunk):
        seen.append((ins.address, ins.mnemonic, ins.op_str))
        if ins.mnemonic == "ud2":
            break
    return thunk, seen


def main(baseline, staged):
    base, new = open(baseline, "rb").read(), open(staged, "rb").read()
    bs, ns = sections(base), sections(new)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    for site, (stock, rejoins) in SITES.items():
        rva = site + PE_SHIFT
        o = offset(bs, rva)
        assert base[o:o + len(stock) // 2].hex() == stock, f"baseline bytes differ at {site:#x}"
        thunk, seen = follow(md, new, ns, rva)
        text = [f"{m} {ops}" for _, m, ops in seen]
        assert any(t.startswith("lea rdi, [rip") for t in text), f"{site:#x}: image base not loaded"
        assert any(t.startswith("call qword ptr [rip") for t in text), f"{site:#x}: no IAT call"
        jumps = [int(o_, 16) for _, m, o_ in seen if m == "jmp" and o_.startswith("0x")]
        for target in rejoins:
            assert target + PE_SHIFT in jumps, f"{site:#x}: missing rejoin {target:#x} in {[hex(j) for j in jumps]}"
        assert seen[-1][1] == "ud2", f"{site:#x}: reject arm must trap"
        if site == 0x0113D4B7:
            i = text.index("mov ecx, 3")
            assert "mov rsi, r13" in text[:i] and "mov rdx, r14" in text[:i], "colorless rebind arguments"
            assert "mov r13b, byte ptr [rbp - 0x91]" in text, "phase-2 continuation register"
        if site == 0x0113D1FC:
            assert text[text.index("test rbx, rbx") + 1].startswith("jne "), "RBX split"
        print(f"ok {site:#010x}: thunk {thunk:#x}, {len(seen)} instructions")
    for guard in (0x0113D77D, 0x0113D4BE):
        o = offset(ns, guard + PE_SHIFT)
        assert new[o:o + 2] != b"\x0f\x0b", f"stale UD2 guard at {guard:#x}"
    thunk, seen = follow(md, new, ns, 0x0113CB41 + PE_SHIFT)
    text = [f"{m} {ops}" for _, m, ops in seen]
    assert text[0] == "mov rsi, qword ptr [rbp - 0xa0]" and text[1] == "mov rdx, r14", text[:3]
    print(f"ok 0x0113cb41: selected color from [rbp-0xa0], thunk {thunk:#x}")
    return 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:3]))
