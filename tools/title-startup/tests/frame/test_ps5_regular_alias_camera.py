"""GPU-free byte check for the r54-q1 alternate post-clear camera thunk.

Usage: py -3.12 -I test_ps5_regular_alias_camera.py <baseline retail.exe> <staged retail.exe>

Checks, on the attached PE only (nothing is executed):
* baseline ``0114CCEE`` holds the stock ``call 00146AE0`` (PE) and staged holds a
  ``JMP rel32`` into a thunk (no UD2 stamp);
* the thunk passes RDX = stock RDI, ECX = stock ESI, RSI = title TLS block
  (gs:[58h] + TLS index + 1340h), RDI = image base, calls one IAT slot, traps on
  AL = 0, and on success replays ``call 00146AE0`` then ``jmp 0114CCF3``;
* the selected-camera call ``0114D1EE`` stays the stock ``call 00146AE0``.
"""
import struct
import sys

import capstone

PE_SHIFT = 0x10000
SITE = 0x0113CCEE + PE_SHIFT
HELPER = 0x00136AE0 + PE_SHIFT
REJOIN = 0x0113CCF3 + PE_SHIFT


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
    o = offset(bs, SITE)
    assert base[o:o + 5].hex() == "e8ed9dfffe", "baseline 0113CCEE is not the stock helper call"
    o = offset(ns, SITE)
    assert new[o] == 0xE9, f"staged 0113CCEE is {new[o:o + 5].hex()}, not a JMP"
    thunk = SITE + 5 + struct.unpack_from("<i", new, o + 1)[0]
    t = offset(ns, thunk)
    seen = []
    for ins in md.disasm(new[t:t + 0x600], thunk):
        seen.append(ins)
        if ins.mnemonic == "ud2":
            break
    text = [f"{i.mnemonic} {i.op_str}" for i in seen]
    i_call = next(i for i, x in enumerate(text) if x.startswith("call qword ptr [rip"))
    pre = text[:i_call]
    for needed in ("mov rdx, rdi", "mov ecx, esi", "mov rax, qword ptr gs:[0x58]",
                   "mov rsi, qword ptr [rax + r8*8]", "add rsi, 0x1340"):
        assert needed in pre, f"thunk argument {needed!r} missing: {pre}"
    assert any(x.startswith("lea rdi, [rip") for x in pre), "image base not loaded"
    assert any(x.startswith("mov r8d, dword ptr [rip") for x in pre), "TLS index not loaded"
    assert text[i_call + 1] == "test al, al" and text[i_call + 2].startswith("je "), text[i_call:i_call + 3]
    calls = [(i.address, i.op_str) for i in seen if i.mnemonic == "call" and i.op_str.startswith("0x")]
    if calls:  # relocated `call helper; jmp rejoin`
        assert int(calls[-1][1], 16) == HELPER, f"stock helper not replayed: {calls}"
        after = next(i for i in seen if i.address > calls[-1][0])
        assert after.mnemonic == "jmp" and int(after.op_str, 16) == REJOIN, f"rejoin is {after}"
    else:  # r46-m1 return_words: jmp stub; push original return word 0113CCF3; jmp helper
        jumps = [i for i in seen if i.mnemonic == "jmp" and i.op_str.startswith("0x")]
        stub = int(jumps[0].op_str, 16)
        s = offset(ns, stub)
        body = list(md.disasm(new[s:s + 0x20], stub))[:4]
        assert body[0].mnemonic == "push" and body[2].mnemonic == "xchg", body
        word = body[1].address + body[1].size + struct.unpack_from("<i", new, s + 1 + 3)[0]
        assert word == REJOIN, f"return word {word:#x}"
        assert body[3].mnemonic == "jmp" and int(body[3].op_str, 16) == HELPER, body[3]
        assert int(jumps[1].op_str, 16) == REJOIN, "fallback rejoin after the stub"
    assert seen[-1].mnemonic == "ud2", "reject arm must trap"
    o = offset(ns, 0x0113D1EE + PE_SHIFT)
    assert new[o:o + 5].hex() == "e8ed98fffe", "selected camera call 0113D1EE changed"
    print(f"ok 0x0113ccee: thunk {thunk:#x}, {len(seen)} instructions, rejoin {REJOIN - PE_SHIFT:#x}")
    return 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:3]))
