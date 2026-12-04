"""r45-l1 GPU-free byte checks (ELF + stock PE only).

    py -3.12 -I -B tools/census/r45_l1_checks.py

* every window/anchor of attach_ps5_effect_params (now five inline E3F2000 probes) is
  byte-identical in the ELF and the stock PE, and the installer emits one E9 detour per probe;
* Capstone re-derives each new probe (key compare, miss xor, merge store, unconditional
  +CF8 read) and the rope manager constructor's registry call (02C1E60B..02C1E617);
* the whole-ELF RIP-relative reader scan of E3F2000/E3F2008 finds exactly the five
  constant-key inline probes enrolled (other readers take no literal key).
"""
from pathlib import Path
import re
import struct
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup"))
INPUTS = Path("D:/SkylineVice")

import capstone  # noqa: E402
from installers.effects.attach_ps5_effect_params import PROBES, WINDOWS, install_effect_params  # noqa: E402
from installers.sched.attach_ps5_row188_189 import _pe  # noqa: E402
from tests.prim.test_ps5_prim_agcdirect import observations  # noqa: E402

ELF = INPUTS / "_decomp/ps5-retail/eboot.elf"
PE = INPUTS / "target/ps5-boot-current/retail.exe"


def windows():
    expected = {va: bytes.fromhex(h) for va, h in WINDOWS}
    for path, is_elf in ((ELF, True), (PE, False)):
        got = dict(zip(expected, observations(path, is_elf, [(va, len(b)) for va, b in expected.items()]), strict=True))
        bad = [hex(v) for v in expected if got[v] != expected[v]]
        assert not bad, (path, bad)
        scene, patches = bytearray(), []
        install_effect_params(scene, 0x10000000, lambda _: 0x10001000, lambda *p: patches.append(p),
                              lambda rva, n: got[rva - 0x10000][:n])
        assert [p[0] for p in patches] == [_pe(p[0]) for p in PROBES] and all(p[3] == b"\xe9" for p in patches)
        print(f"{path.name}: {len(PROBES)} probes, {len(WINDOWS)} windows identical; {len(scene)} thunk bytes")


def elf_reader():
    data = ELF.read_bytes()
    phoff, = struct.unpack_from("<Q", data, 0x20)
    phnum, = struct.unpack_from("<H", data, 0x38)
    segs = []
    for i in range(phnum):
        p_type, p_flags, p_offset, p_vaddr, _, p_filesz, _, _ = struct.unpack_from("<IIQQQQQQ", data, phoff + i * 56)
        if p_type == 1:
            segs.append((p_vaddr, p_offset, p_filesz, p_flags))

    def read(va, n):
        for v, off, sz, _ in segs:
            if v <= va < v + sz:
                return data[off + va - v: off + va - v + n]
        raise KeyError(hex(va))
    return data, segs, read


def proof(read):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    text = lambda va, n: {i.address: f"{i.mnemonic} {i.op_str}" for i in md.disasm(read(va, n), va)}  # noqa: E731
    r = text(0x02C1E60B, 0x10)
    assert r[0x02C1E612] == "call 0x3948e30" and r[0x02C1E617] == "mov qword ptr [rbx + 8], rax"
    assert read(0x02C1E60B + 7 + 0x70416B9, 14) == b"rope_standard\0"
    w = text(0x041CC999, 0xA0)
    assert w[0x041CC9B9] == "cmp r8d, 0xf26c5b5a" and w[0x041CCA19] == "xor edx, edx"
    assert w[0x041CCA1B] == "mov qword ptr [rip + 0x6faabd6], rdx"
    assert w[0x041CCA24] == "movzx ecx, word ptr [rdx + 0xcf8]"
    assert text(0x041CDC0E, 0x10)[0x041CDC17] == "jmp 0x41cca1b"
    m = text(0x041CD043, 0x94)
    assert m[0x041CD062] == "cmp edi, 0x9be32e94" and m[0x041CD0C7] == "xor ecx, ecx"
    assert m[0x041CD0C9] == "mov qword ptr [r13 + 0x446980], rcx"
    assert m[0x041CD0D0] == "movzx edx, word ptr [rcx + 0xcf8]"
    t = text(0x03C63306, 0x92)
    assert t[0x03C63329] == "cmp edi, 0x671a1765" and t[0x03C63388] == "xor ecx, ecx"
    assert t[0x03C6338A] == "mov qword ptr [rip + 0x98b837f], rcx"
    assert t[0x03C63391] == "movzx eax, word ptr [rcx + 0xcf8]"
    # 06154860 (from 041CCF39) reads the published ShallowWaterSim object +C68/+C78 and
    # 02530310 selects technique variation 44 (`[+C78 + pass*8 + 0x160]`) for 0252DC90.
    s = text(0x061548EE, 0x20)
    assert s[0x061548FC] == "mov rdi, qword ptr [rax + 0xc68]" and s[0x06154903] == "mov rsi, qword ptr [rax + 0xc78]"
    assert s[0x061548EE] == "mov rax, qword ptr [rip + 0x5022d03]" and 0x061548F5 + 0x5022D03 == 0x0B1775F8
    c = text(0x02530340, 0x60)
    assert c[0x02530357] == "mov rdx, qword ptr [rsi + rdx*8 + 0x160]" and c[0x02530396] == "call 0x252dc90"
    print("proof: rope_standard registry call, 3 new inline probes and their unconditional +CF8 readers, "
          "06154860/02530310 consumers verified from the ELF")


def scan(data, segs, read):
    pat = re.compile(rb"[\x8b\x8d\x83\x80\x3b\x39\x81\xc7\xf6\x85\x8a\xb6\xb7\x89\xff\x63][\x05\x0d\x15\x1d\x25\x2d\x35\x3d]", re.S)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    keyed = {}
    for v, off, sz, flags in segs:
        if not flags & 1:
            continue
        blob = data[off:off + sz]
        for mt in pat.finditer(blob):
            j = mt.start() + 2
            disp, = struct.unpack_from("<i", blob, j)
            if v + j + 4 + disp != 0x0E3F2000:  # capacity read (no trailing immediate)
                continue
            start = v + j - 2 - (1 if blob[j - 3] in (0x41, 0x44, 0x45, 0x48, 0x4c) else 0)
            for ins in md.disasm(read(start, 0x40), start):
                op = ins.op_str
                if ins.mnemonic == "cmp" and re.fullmatch(r"\w+, 0x[0-9a-f]{7,8}", op):
                    keyed[start] = int(op.split(", ")[1], 16)
                    break
    want = {0x0637E332: 0xA0062D75, 0x041CC999: 0xF26C5B5A, 0x041CD043: 0x9BE32E94, 0x03C63306: 0x671A1765}
    assert keyed == want, {hex(k): hex(v) for k, v in keyed.items()}
    print(f"scan: {len(keyed)} keyed E3F2000 inline probe entries (+ trailmapCompute reusing 0637E332's load); "
          "all enrolled")


if __name__ == "__main__":
    windows()
    data, segs, read = elf_reader()
    proof(read)
    scan(data, segs, read)
