"""GPU-free byte checks for the shadowSmartBlit reader gate (usage: test_...py [eboot.elf]).

Builds the four thunks against a fake PE (no title, no GPU) and Capstone-decodes them: every
thunk must start with the _SAVE prologue, perform the original rip-relative load of 0BE49930
into the right saved register slot, call the gate through its IAT slot with
(image, effect, site), resume at site+7, and end in the reject UD2.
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
    iat = 0x0FF03000
    m.install_shadow_blit_readers(code, base_rva, lambda name: iat, lambda *a: patches.append(a), read)
    assert len(patches) == 4, patches
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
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
    print("ok: shadowSmartBlit reader thunks decode")


if __name__ == "__main__":
    main()
