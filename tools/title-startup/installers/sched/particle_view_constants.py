"""Job 82 viewport constants from the CPU part of 00820AE0.

08211626 invokes a different producer from the first emitter walk. Keep
its calculations and callbacks up to 00821CA9, before the wrapper access.
The original function and all its callers stay intact.
"""
from hashlib import sha256
from pathlib import Path
import struct

import capstone


START, END = 0x00820AE0, 0x00821CA9
STACK = 0x00820AF1
SWITCH, TABLE = 0x00822D2B, 0x09D42A6C
CASES = (0x822D2D, 0x82396E, 0x820D51, 0x820D51, 0x822D2D, 0x82396E)
DIGEST = "8303ce1ed26d42ed209d41c059511ab975f181d0c118034ba0b8c1d1da556259"


def blocks(read, bias):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    with (Path(__file__).resolve().parents[4] / "_decomp/ps5-retail/eboot.elf").open("rb") as f:
        f.seek(START + 0x4000)
        code = f.read(0x4300)
        f.seek(TABLE + 0x4000)
        table = f.read(24)
    if (tuple(TABLE + d for d in struct.unpack("<6i", table)) != CASES
            or read(bias + TABLE, len(table)) != table):
        raise ValueError("Unexpected particle viewport orientation switch")
    pending, seen = [START], {}
    while pending:
        va = pending.pop()
        if va in seen or va == END:
            continue
        at = va - START
        if not 0 <= at < len(code):
            raise ValueError(f"Particle viewport leaves CPU region at {va:x}")
        ins = next(md.disasm(code[at:at + 15], va, 1))
        seen[va] = ins
        actual = read(bias + va, ins.size)
        # Converted FS loads branch to helpers which return into the
        # original function. Replace the original instructions here.
        if actual != ins.bytes and not (
            "fs:[0]" in ins.op_str and actual[:1] == b"\xe9" and actual[5:] == b"\x90" * 4
        ):
            raise ValueError(f"Changed particle viewport CPU instruction {va:x}")
        if va == SWITCH:
            pending.extend(CASES)
        elif ins.mnemonic.startswith("j"):
            pending.append(ins.operands[0].imm)
        if ins.mnemonic != "jmp":
            pending.append(va + ins.size)
    ordered = dict(sorted(seen.items()))
    digest = sha256(b"".join(struct.pack("<I", va) + i.bytes for va, i in ordered.items()))
    if digest.hexdigest() != DIGEST:
        raise ValueError("Unexpected particle viewport CPU graph")
    return ordered


def build(read, bias, base):
    # SysV(out, system, emitter, tls, [0CDC6AF0] as u32, camera, component).
    # RDI takes the old wrapper slot at +30h. Its copies in R13 have
    # no consumers before END. Keep TLS and camera across nested calls.
    code = bytearray()
    labels, refs = {}, []
    for va, i in blocks(read, bias).items():
        labels[va] = base + len(code)
        if va == STACK:
            code.extend(bytes.fromhex(
                "4881ec40030000 48898c2420030000 4c898c2428030000 "
                # Initialize row padding without changing the engine inputs.
                "4889bc2430030000 488dbc2440010000 31c0 b930000000 f348ab "
                # 08211623 passes the ranked component in RCX. TLS is separate.
                "488bbc2430030000 488b4d10"
            ))
        elif "fs:[0]" in i.op_str:
            code.extend(bytes.fromhex({
                "rax": "488b842420030000",
                "r14": "4c8bb42420030000",
            }[i.op_str.split(",")[0]]))
        elif i.disp == -0x20:
            # The native job provides the active camera explicitly.
            code.extend(bytes.fromhex({
                "rax, qword ptr [rax - 0x20]": "488b842428030000",
                "rax, qword ptr [r14 - 0x20]": "488b842428030000",
                "rcx, qword ptr [rax - 0x20]": "488b8c2428030000",
            }[i.op_str]))
        elif i.mnemonic.startswith("j") and va != SWITCH:
            if i.imm_size == 1:
                code.extend(b"\xe9" if i.mnemonic == "jmp" else bytes((15, i.bytes[0] + 16)))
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
                    refs.append((len(code) + i.disp_offset, TABLE))
                else:
                    struct.pack_into("<i", data, i.disp_offset, bias + target - after)
            elif i.mnemonic == "call" and i.imm_size:
                struct.pack_into("<i", data, i.imm_offset, bias + i.operands[0].imm - after)
            code.extend(data)
        if va + i.size == END:
            labels[END] = base + len(code)
            # 00821D2C/41 pass rsp+140h and 180h to the wrapper copy.
            # This prologue saved R15 first and RBX last.
            code.extend(bytes.fromhex(
                "488b7c2430 488db42440010000 b930000000 f348a5 c5f877 "
                "488d65d8 5b 415c 415d 415e 415f 5d c3"
            ))
    labels[TABLE] = base + len(code)
    for target in CASES:
        code.extend(struct.pack("<i", labels[target] - labels[TABLE]))
    for at, target in refs:
        struct.pack_into("<i", code, at, labels[target] - (base + at + 4))
    return code
