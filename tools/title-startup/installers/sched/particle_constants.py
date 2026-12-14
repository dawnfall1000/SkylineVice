"""Expose the retail particle CPU calculation before the wrapper packs its row.

Keep the original function and its callers intact. The native job has no
command wrapper. Only basic blocks from the row calculation are reachable
from this second entry. The 00B7F7D1 wrapper load is the exclusive exit.
"""
from hashlib import sha256
from pathlib import Path
import struct
import capstone

START, END = 0xB7E4E8, 0xB7F7D1
SWITCH, TABLE = 0xB81719, 0x9D42A84
CASES = (0xB8171B, 0xB82880, 0xB7E741, 0xB7E741, 0xB8171B, 0xB82880)
DIGEST = "4352ef07f196409d06c2b05325b71e2d9e83bf523aa402043c4b7505c358e504"


def blocks(read, bias):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    # The PE has already converted FS loads into branches to guest TLS
    # helpers which resume in the old function. Decode the original instead.
    with (Path(__file__).resolve().parents[4] / "_decomp/ps5-retail/eboot.elf").open("rb") as f:
        f.seek(START + 0x4000)
        code = f.read(0xB84790 - START)
        f.seek(TABLE + 0x4000)
        if tuple(TABLE + d for d in struct.unpack("<6i", f.read(24))) != CASES:
            raise ValueError("Unexpected particle orientation switch")
    pending, seen = [START], {}
    while pending:
        addr = pending.pop()
        if addr in seen or addr == END:
            continue
        if not START <= addr < START + len(code):
            raise ValueError(f"Particle row escapes CPU region at {addr:x}")
        at = addr - START
        ins = next(md.disasm(code[at:at+15], addr, 1))
        seen[addr] = ins
        actual = read(bias + addr, ins.size)
        if actual != ins.bytes and not (
            "fs:[0]" in ins.op_str and actual[:1] == b"\xe9" and actual[5:] == b"\x90"*4
        ):
            raise ValueError(f"Changed particle CPU instruction {addr:x}")
        if addr == SWITCH:
            pending.extend(CASES)
        elif ins.mnemonic.startswith("j"):
            pending.append(ins.operands[0].imm)
        if ins.mnemonic != "jmp":
            pending.append(addr + ins.size)
    ordered = dict(sorted(seen.items()))
    if sha256(b"".join(struct.pack("<I", a) + i.bytes for a, i in ordered.items())).hexdigest() != DIGEST:
        raise ValueError("Unexpected particle CPU graph")
    return ordered


def build(read, bias, base):
    # SysV(out, system, emitter, tls, component, selector, camera). Preserve all
    # callee saves. First 360h bytes follow the engine stack layout. Out
    # and TLS live beyond it and survive nested CPU calls.
    code = bytearray.fromhex(
        "55 4889e5 53 4154 4155 4156 4157 4883e4e0 4881ec80030000 "
        "4889bc2468030000 48898c2460030000 "
        "4889542420 4889742428 488b8280000000 4889442468 "
        "4d89c5 4c89cb 4531ff 4c897c2418 "
        # Initialize padding in the row that the engine leaves unwritten.
        "488dbc2480010000 31c0 b930000000 f348ab"
    )
    labels, refs = {}, []
    for va, i in blocks(read, bias).items():
        labels[va] = base + len(code)
        if "fs:[0]" in i.op_str:
            code.extend(bytes.fromhex("488b842460030000" if i.op_str.startswith("rax") else "488b9c2460030000"))
        elif i.disp == -0x20:
            # 03160285..C4 selects this camera. 011E6BF1 normally
            # publishes it at TLS-20h. Native jobs pass it as argument 7.
            if i.op_str not in ("rax, qword ptr [rax - 0x20]", "rax, qword ptr [rbx - 0x20]",
                                "rcx, qword ptr [rax - 0x20]"):
                raise ValueError(f"Unknown camera load at {va:x}")
            code.extend(bytes.fromhex("488b4d10" if i.op_str.startswith("rcx") else "488b4510"))
        elif i.mnemonic.startswith("j") and va != SWITCH:
            # Branches inside the helper are re-encoded as rel32.
            if i.imm_size == 1:
                code.extend(b"\xe9" if i.mnemonic == "jmp" else bytes((15, i.bytes[0]+16)))
            else:
                code.extend(i.bytes[:i.imm_offset])
            refs.append((len(code), i.operands[0].imm))
            code.extend(bytes(4))
        else:
            data = bytearray(i.bytes)
            after = base + len(code) + i.size
            if "rip" in i.op_str:
                target = va + i.size + i.disp
                if target == TABLE:
                    refs.append((len(code)+i.disp_offset, TABLE))
                else:
                    struct.pack_into("<i", data, i.disp_offset, bias+target-after)
            elif i.mnemonic == "call" and i.imm_size:
                struct.pack_into("<i", data, i.imm_offset, bias+i.operands[0].imm-after)
            code.extend(data)
        if va + i.size == END:
            labels[END] = base + len(code)
            # Copy all 384 bytes to the caller before any view reuses them.
            code.extend(bytes.fromhex(
                "488bbc2468030000 488db42480010000 b930000000 f348a5 c5f877 "
                "488d65d8 415f 415e 415d 415c 5b 5d c3"
            ))
    labels[TABLE] = base + len(code)
    for target in CASES:
        code.extend(struct.pack("<i", labels[target]-labels[TABLE]))
    for at, target in refs:
        struct.pack_into("<i", code, at, labels[target]-(base+at+4))
    return code
