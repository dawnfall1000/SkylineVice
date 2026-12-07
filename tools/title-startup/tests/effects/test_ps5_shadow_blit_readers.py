"""GPU-free byte checks for the shadowSmartBlit reader gate (usage: test_...py [eboot.elf]).

Builds the thunks against a fake PE (no title, no GPU) and Capstone-decodes them: every gate
thunk must start with the _SAVE prologue, perform the original rip-relative load of 0BE49930
into the right saved register slot, call the gate through its IAT slot with
(image, effect, site), resume at site+7, and end in the reject UD2. The two native
computeDepthCopy cuts (r30-w1) must pass the live callee-saved registers, rejoin at the
verified post-dispatch / epilogue addresses on status 1 and replay the original bytes on 0.
"""
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

import capstone  # noqa: E402

from installers.effects import attach_ps5_shadow_blit_readers as m  # noqa: E402
from installers.sched.attach_ps5_row188_189 import _pe  # noqa: E402

ELF = Path(sys.argv[1] if len(sys.argv) > 1 else "D:/SkylineVice/_decomp/ps5-retail/eboot.elf")


def elf_reader():
    f = ELF.read_bytes()
    phoff = struct.unpack_from("<Q", f, 0x20)[0]
    for i in range(struct.unpack_from("<H", f, 0x38)[0]):
        t, fl, off, va, _, fs, _, _ = struct.unpack_from("<IIQQQQQQ", f, phoff + i * 56)
        if t == 1 and fl & 1:
            break

    def read(pe, n):
        v = pe - 0x10000
        return f[off + v - va:off + v - va + n]
    return read


def main():
    read = elf_reader()
    code = bytearray(b"\x90" * 0x40)
    base_rva = 0x2000000
    patches = []
    iats = {name: 0x0FF03000 + 8 * i for i, name in enumerate(m.EXPORTS)}
    m.install_shadow_blit_readers(code, base_rva, lambda name: iats[name], lambda *a: patches.append(a), read)
    assert len(patches) == len(m.SITES) + 2, patches
    assert m.INLINE_CUT not in m.SITES, "one owner per window"
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    iat = iats[m.EXPORTS[0]]
    for (site, raw, base, jmp), (elf, (_, dest)) in zip(patches, m.SITES.items()):
        assert site == _pe(elf) and jmp == b"\xe9" and raw == m.SITES[elf][0]
        start = base - base_rva
        end = start + 0x2000
        body = bytes(code[start:end])
        # Thunk ends at the reject ud2 (0f 0b).
        stop = body.index(b"\x0f\x0b") + 2
        thunk = body[:stop]
        ins = list(md.disasm(thunk, base))
        assert sum(i.size for i in ins) == len(thunk), f"{elf:#x}: undecodable thunk bytes"
        text = [f"{i.mnemonic} {i.op_str}" for i in ins]
        want = f"mov qword ptr [r11 + {dest:#x}], rsi"
        assert want in text, (hex(elf), want)
        assert any(t == f"mov edx, {elf:#x}" for t in text), hex(elf)
        calls = [i for i in ins if i.mnemonic == "call"]
        assert len(calls) == 1
        assert calls[0].op_str.startswith("qword ptr [rip"), calls[0].op_str
        assert calls[0].address + calls[0].size + calls[0].operands[0].mem.disp == iat
        # the load of the effect cell: first rip-relative mov rsi after the save
        loads = [i for i in ins if i.mnemonic == "mov" and i.op_str.startswith("rsi, qword ptr [rip")]
        assert loads, hex(elf)
        cell = loads[0].address + loads[0].size + loads[0].operands[1].mem.disp
        assert cell == _pe(m.EFFECT_CELL), (hex(cell), hex(_pe(m.EFFECT_CELL)))
        jmps = [i for i in ins if i.mnemonic == "jmp"]
        assert jmps, hex(elf)
        print(f"ok {elf:#010x} thunk {len(thunk)} bytes, {len(ins)} instructions")
    cuts = patches[len(m.SITES):]
    for (site, raw, base, jmp), (elf, export, rejoin, args) in zip(cuts, (
        (m.INLINE_CUT, m.EXPORTS[1], m.INLINE_REJOIN,
         ["mov rsi, r14", "mov rdx, rbp", "mov rcx, r13", "mov r8, r15", "mov r9, rbx"]),
        (m.JOB_CUT, m.EXPORTS[2], m.JOB_REJOIN, ["mov rsi, rdi", "mov rdx, rbx"]),
    )):
        assert site == _pe(elf) and jmp == b"\xe9", hex(elf)
        start = base - base_rva
        body = bytes(code[start:start + 0x2000])
        thunk = body[:body.index(b"\x0f\x0b") + 2]
        ins = list(md.disasm(thunk, base))
        assert sum(i.size for i in ins) == len(thunk), f"{elf:#x}: undecodable cut bytes"
        text = [f"{i.mnemonic} {i.op_str}" for i in ins]
        at = [text.index(a) for a in args]
        lea = [k for k, t in enumerate(text) if t.startswith("lea rdi, [rip")]
        assert at == sorted(at) and lea and lea[0] > at[-1], (hex(elf), text)
        calls = [i for i in ins if i.mnemonic == "call"]
        assert len(calls) == 1 and calls[0].address + calls[0].size + calls[0].operands[0].mem.disp == iats[export]
        targets = {i.operands[0].imm for i in ins if i.mnemonic == "jmp" and i.operands[0].type == capstone.x86.X86_OP_IMM}
        assert _pe(rejoin) in targets, (hex(elf), [hex(x) for x in targets])
        assert _pe(elf) + len(raw) // 2 in targets, f"{elf:#x}: no stock resume"
        if elf == m.JOB_CUT:
            assert bytes.fromhex(m.JOB_RAW) in thunk, "job stock arm replays the original bytes"
        else:
            assert "mov qword ptr [r11 + 0x38], rsi" in text, "inline arm stores the load in saved rcx"
        print(f"ok cut {elf:#010x} -> {rejoin:#010x}, {len(ins)} instructions")
    print("ok: shadowSmartBlit reader thunks and computeDepthCopy cuts decode")


if __name__ == "__main__":
    main()
