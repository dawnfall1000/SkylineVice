"""Export the attached retail PE as a KytyPS5 attach plan (``.svkp``).

The attachment (``attach_ps5_arena.py``) patches the AnyPS5-converted PE. Under
KytyPS5 the title is the original ELF mapped by Kyty's runtime linker at
``base_vaddr`` and only Kyty's own in-place ``fs:`` rewrites differ from the ELF
bytes. This tool turns the attachment into a load-base-independent plan that
``tools/kyty/bridge/sv_kyty_bridge.cpp`` applies to the mapped image:

* invariant: ``pe_base = kyty base_vaddr - 0x10000`` (PE RVA = ELF VA + 0x10000),
  so every RIP-relative reference in ``.svtext``/``.svboot`` and every RVA the
  arena DLL derives from ``lea r,[pe_base]`` stays identical;
* ``.svboot`` and ``.svtext`` are copied verbatim to ``pe_base + rva``;
* the ``skylinevice_arena.dll`` import table is bound by name at runtime;
* the AnyPS5 static-TLS idiom in ``.svtext`` and checked text writes (``mov rax,gs:[58h]`` /
  ``mov ecx,[_tls_index]`` / ``mov R,[rax+rcx*8]``) is lowered to Kyty's TCB slot
  (``mov R,gs:[tcb] ; lea R,[R-1340h]``) with a runtime fixup for the slot offset;
* every text byte the attachment changed becomes a checked write: the expected
  bytes are the ELF bytes after Kyty's ``PatchGuestCode`` rewrite (the runtime
  gs offset bytes are masked), never the relinker's ``.gtcode`` trampolines.
  A relinker trampoline the attachment destroyed is written over its whole
  original instruction span; a partially edited one is refused.

The tool fails closed on anything it cannot express. Usage::

    py -3 tools/kyty/export_kyty_plan.py --accept-unmapped 100d7454 \
        _decomp/ps5-retail/eboot.elf target/ps5-boot-current/retail.exe \
        target/wk-integ-r62/retail.exe target/kyty-plan/retail.svkp
"""

import argparse
import hashlib
import json
import re
import struct
import sys
from pathlib import Path
from typing import NoReturn

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))
from installers import symbols

PE_BIAS = symbols.PE_BIAS
TLS_INDEX_RVA = symbols.ANYPS5_TLS_INDEX_RVA
TLS_BLOCK = 0x1340          # PT_TLS memsz aligned to p_align (Kyty tls.image_size; AnyPS5 TCB bias); checked vs the ELF
ARENA_DLL = "skylinevice_arena.dll"
MAGIC = b"SVKP"
VERSION = 3                 # v3: TLS fixups may also land in checked text writes
# Kinds of byte in a checked write's mask.
EXACT, GS_OFFSET = 0, 1


def fail(message) -> NoReturn:
    raise SystemExit(f"export_kyty_plan: {message}")


def fnv1a64(data, h=0xCBF29CE484222325):
    for b in data:
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


class Pe:
    def __init__(self, data):
        self.data = data
        pe, = struct.unpack_from("<I", data, 0x3C)
        header = pe + 24
        count, = struct.unpack_from("<H", data, pe + 6)
        optional, = struct.unpack_from("<H", data, pe + 20)
        self.image_base, = struct.unpack_from("<Q", data, header + 24)
        self.sections = []
        for i in range(count):
            o = header + optional + 40 * i
            name = data[o:o + 8].rstrip(b"\0").decode()
            vsize, va, raw_size, raw = struct.unpack_from("<IIII", data, o + 8)
            flags, = struct.unpack_from("<I", data, o + 36)
            self.sections.append((name, va, vsize, raw_size, raw, flags))
        self.imports = struct.unpack_from("<II", data, header + 112 + 8)

    def section(self, name):
        return next(s for s in self.sections if s[0] == name)

    def section_of(self, rva):
        for s in self.sections:
            if s[1] <= rva < s[1] + max(s[2], s[3]):
                return s[0]
        return None

    def read(self, rva, size) -> bytes:
        for name, va, vsize, raw_size, raw, _ in self.sections:
            if va <= rva and rva + size <= va + raw_size:
                return self.data[raw + rva - va:raw + rva - va + size]
        fail(f"no file-backed PE bytes at RVA {rva:#x}+{size:#x}")

    def cstr(self, rva):
        out = bytearray()
        while True:
            b = self.read(rva + len(out), 1)[0]
            if b == 0:
                return bytes(out)
            out.append(b)


def elf_layout(elf):
    if elf[:4] != b"\x7fELF":
        fail("input is not an ELF (unwrap the SELF first)")
    phoff, = struct.unpack_from("<Q", elf, 0x20)
    phentsize, phnum = struct.unpack_from("<HH", elf, 0x36)
    loads = []
    for i in range(phnum):
        p_type, p_flags, off, va, _pa, filesz, memsz, align = struct.unpack_from("<IIQQQQQQ", elf, phoff + phentsize * i)
        if p_type == 1 and filesz:
            loads.append((p_flags, off, va, filesz, memsz))
    identity = elf[:0x40] + elf[phoff:phoff + phentsize * phnum]
    return loads, fnv1a64(identity)


def elf_tls_block(elf):
    """Kyty's tls.image_size: PT_TLS memsz aligned up to its p_align (GetAlignedSize)."""
    phoff, = struct.unpack_from("<Q", elf, 0x20)
    phentsize, phnum = struct.unpack_from("<HH", elf, 0x36)
    for i in range(phnum):
        p_type, _f, _o, _va, _pa, _fs, memsz, align = struct.unpack_from("<IIQQQQQQ", elf, phoff + phentsize * i)
        if p_type == 7:
            align = max(align, 1)
            return (memsz + align - 1) // align * align
    fail("ELF has no PT_TLS")


def kyty_patch_guest_code(text):
    """Mirror Loader::RuntimeLinker::PatchGuestCode (KytyPS5 d3e3251) on a text copy.

    Returns (kyty bytes with a zero gs offset, mask) where mask marks the
    runtime gs offset bytes (TcbGsOffset() = 0x1480 + 8 * TlsAlloc slot).
    """
    out = bytearray(text)
    mask = bytearray(len(text))
    size = len(out)
    if size >= 12:
        pattern = bytes.fromhex("64c7042528000000")
        at = out.find(pattern)
        while at != -1 and at <= size - 12:
            if at + 16 < size and out[at + 12:at + 17] == bytes.fromhex("cd45900f0b"):
                out[at:at + 2] = b"\x5d\xc3"
                out[at + 2:at + 17] = b"\x90" * 15
            else:
                out[at:at + 12] = b"\x90" * 12
            at = out.find(pattern, at + 1)
    at = out.find(b"\x64")
    while at != -1 and at + 9 <= size:
        if ((out[at + 1] & 0xFB) == 0x48 and out[at + 2] == 0x8B and (out[at + 3] & 0xC7) == 0x04
                and out[at + 4] == 0x25 and out[at + 5:at + 9] == b"\0\0\0\0"):
            out[at] = 0x65
            for k in range(5, 9):
                mask[at + k] = GS_OFFSET
            at = out.find(b"\x64", at + 9)
        else:
            at = out.find(b"\x64", at + 1)
    return out, mask


def diff_positions(a, b):
    import numpy as np
    x = np.frombuffer(a, dtype=np.uint8)
    y = np.frombuffer(b, dtype=np.uint8)
    return np.nonzero(x != y)[0]


def group(positions, gap=0):
    runs = []
    for p in positions:
        p = int(p)
        if runs and p <= runs[-1][1] + gap:
            runs[-1][1] = p + 1
        else:
            runs.append([p, p + 1])
    return runs


def relinker_spans(elf_text, stock_text, pe, text_va):
    """Relinker trampolines: ``E9 rel32 -> .gtcode`` + NOP padding replacing whole ELF instructions."""
    from iced_x86 import Decoder
    spans = []
    changed = diff_positions(elf_text, stock_text)
    for start, end in group(changed, gap=8):
        t = start
        while t < end:
            if stock_text[t] == 0xE9:
                rel, = struct.unpack_from("<i", stock_text, t + 1)
                target = text_va + PE_BIAS + t + 5 + rel
                if pe.section_of(target) == ".gtcode" and stock_text[t] != elf_text[t]:
                    nops = 0
                    while stock_text[t + 5 + nops] == 0x90:
                        nops += 1
                    # End on an ELF instruction boundary inside the NOP padding.
                    window = elf_text[t:t + 5 + nops + 15]
                    b = t
                    for ins in Decoder(64, window, ip=t):
                        if ins.ip + ins.len > t + 5 + nops:
                            break
                        b = ins.ip + ins.len
                    if b < t + 5:
                        fail(f"relinker trampoline at ELF {text_va + t:#x} does not cover an ELF instruction")
                    spans.append((t, b))
                    t = b
                    continue
            t += 1
    return spans


def arena_imports(pe):
    # Import descriptors live in .svboot; bind only the arena DLL at runtime.
    imp_rva, imp_size = pe.imports
    if pe.section_of(imp_rva) != ".svboot":
        fail("import directory is not in .svboot")
    imports = []
    for k in range(0, imp_size - 20, 20):
        ilt, _, _, name_rva, iat = struct.unpack_from("<IIIII", pe.read(imp_rva + k, 20))
        if name_rva == 0:
            break
        dll = pe.cstr(name_rva).decode()
        if dll.lower() != ARENA_DLL:
            continue
        n = 0
        while True:
            entry, = struct.unpack("<Q", pe.read(ilt + 8 * n, 8))
            if entry == 0:
                break
            if entry >> 63:
                fail("ordinal imports from the arena DLL are not supported")
            imports.append((iat + 8 * n, pe.cstr(entry + 2).decode()))
            n += 1
    if not imports:
        fail("attached PE does not import the arena DLL")
    for iat_rva, _ in imports:
        if pe.section_of(iat_rva) != ".svboot":
            fail(f"arena IAT slot {iat_rva:#x} is outside .svboot")

    return imports


def svtext_literals(pe, code, base, imports):
    """Return (terminal instruction, data start, data end) offsets in .svtext.

    Only exclude a guard name if its PLT detour leads to the exact emitted
    thunk, including both IAT slots, LEA RCX, stock GOT jump and NUL suffix.
    Unknown or modified patterns remain subject to normal decoding.
    """
    from installers.frame import attach_ps5_render_state_imports as state

    ranges = []
    iats = {}
    for rva, name in imports:
        iats.setdefault(name.encode(), rva)  # installer uses names.index()
    if state.EXPORT_BOUNDS in iats and state.EXPORT_REFUSE in iats:
        for index, row in enumerate(state.load_table()):
            if row["owner"] != "guard":
                continue
            plt = row["plt_va"] + PE_BIAS
            detour = pe.read(plt, 6)
            if detour[0] != 0xe9 or detour[5] != 0x90:
                continue
            entry = plt + 5 + struct.unpack_from("<i", detour, 1)[0]
            offset = entry - base
            if not 0 <= offset < len(code):
                continue
            expected = state.emit_thunk(entry, row, index, iats)
            if code.startswith(expected, offset):
                end = offset + len(expected)
                start = end - len(row["name"]) - 1
                ranges.append((start - 6, start, end))

    # attach_ps5_row252_placement: UD2, short jump back to UD2, literal R252.
    for match in re.finditer(bytes.fromhex("0f0bebfc") + b"R252", code):
        ranges.append((match.start() + 2, match.start() + 4, match.end()))
    return sorted(ranges)


def decode_code(code, base, literals=()):
    """Decode instruction spans at their original RVAs without editing the bytes."""
    from iced_x86 import Decoder
    cursor = 0
    for terminal, start, end in literals:
        if terminal < cursor:
            fail(f"overlapping .svtext literal at RVA {base + start:#x}")
        previous = last = None
        for ins in Decoder(64, code[cursor:start], ip=base + cursor):
            previous, last = last, ins
            yield ins
        if last is None or last.ip != base + terminal or last.is_invalid:
            fail(f"misaligned .svtext literal at RVA {base + start:#x}")
        if start - terminal == 2 and (previous is None or previous.ip != base + terminal - 2):
            fail(f"misaligned R252 UD2 at RVA {base + terminal - 2:#x}")
        cursor = end
    yield from Decoder(64, code[cursor:], ip=base + cursor)


def lower_tls_idioms(svtext, sv_rva, *, first_only=False, literals=()):
    """Rewrite AnyPS5 TLS reads into Kyty TCB reads; return fixup RVAs."""
    from iced_x86 import InstructionInfoFactory, Register, RegisterExt, OpAccess, Mnemonic, OpKind
    code = bytearray(svtext)
    ins_list = list(decode_code(bytes(code), sv_rva, literals))
    index_refs = [i for i, ins in enumerate(ins_list)
                  if ins.is_ip_rel_memory_operand and ins.ip_rel_memory_address == TLS_INDEX_RVA]
    info = InstructionInfoFactory()
    fixups = []
    sites = []
    unresolved = []
    full = RegisterExt.full_register

    def array_load(ins):  # mov A64, gs:[58h]
        if (ins.mnemonic == Mnemonic.MOV and ins.op0_kind == OpKind.REGISTER and ins.op1_kind == OpKind.MEMORY
                and ins.memory_segment == Register.GS and ins.memory_base == Register.NONE
                and ins.memory_index == Register.NONE and ins.memory_displacement == 0x58
                and RegisterExt.is_gpr64(ins.op0_register)):
            return ins.op0_register
        return None

    def index_load(ins):  # mov I32, [_tls_index]
        if (ins.mnemonic == Mnemonic.MOV and ins.op0_kind == OpKind.REGISTER and RegisterExt.is_gpr32(ins.op0_register)
                and ins.is_ip_rel_memory_operand and ins.ip_rel_memory_address == TLS_INDEX_RVA):
            return full(ins.op0_register)
        return None

    def slot_load(ins, array, index):  # mov R64, [A + I*8]
        return (ins.mnemonic == Mnemonic.MOV and ins.op0_kind == OpKind.REGISTER and RegisterExt.is_gpr64(ins.op0_register)
                and ins.op1_kind == OpKind.MEMORY and ins.memory_base == array and ins.memory_index == index
                and ins.memory_index_scale == 8 and ins.memory_displacement == 0
                and ins.memory_segment == Register.DS)

    for i in index_refs:
        lo = array = index = None
        for j in (i - 1, i):
            trio = ins_list[j:j + 3]
            if len(trio) != 3:
                continue
            a = array_load(trio[0]) or array_load(trio[1])
            x = index_load(trio[0]) or index_load(trio[1])
            if a and x and a != x and slot_load(trio[2], a, x):
                lo, array, index = j, a, x
                break
        if lo is None:
            fail(f".svtext TLS index use at {ins_list[i].ip:#x} is not the gs:[58h]/[_tls_index]/[A+I*8] idiom")
        trio = ins_list[lo:lo + 3]
        start, end = trio[0].ip, trio[2].ip + trio[2].len
        dest = trio[2].op0_register
        # The idiom leaves A = TEB TLS array and I = index. Kyty has no such array;
        # refuse if anything reads them before overwriting them in straight-line code.
        clobbered = {array, index} - {dest}
        for nxt in ins_list[lo + 3:lo + 40]:
            used = info.info(nxt)
            reads = {full(r.register) for r in used.used_registers()
                     if r.access in (OpAccess.READ, OpAccess.READ_WRITE, OpAccess.COND_READ, OpAccess.READ_COND_WRITE)}
            # 32-bit writes zero-extend, so any full-width or 32-bit write kills the value.
            writes = {full(r.register) for r in used.used_registers()
                      if r.access == OpAccess.WRITE
                      and (RegisterExt.is_gpr64(r.register) or RegisterExt.is_gpr32(r.register))}
            if reads & clobbered:
                fail(f".svtext TLS idiom at {start:#x}: {sorted(map(str, reads & clobbered))} read at {nxt.ip:#x}")
            clobbered -= writes
            if not clobbered or nxt.flow_control != 0:  # FlowControl.NEXT == 0
                if clobbered and nxt.flow_control != 0:
                    sites_note = f"clobber of {sorted(map(str, clobbered))} reaches {nxt.ip:#x} ({nxt})"
                    unresolved.append((start, sites_note))
                break
        if end - start < 16:
            fail(f".svtext TLS idiom at {start:#x} is too short to lower")
        reg = dest - Register.RAX  # 0..15 for 64-bit GPRs
        if not 0 <= reg < 16:
            fail(f".svtext TLS idiom at {start:#x} loads a non-64-bit register")
        rex = 0x48 | (0x04 if reg >= 8 else 0)
        modrm_mem = 0x04 | ((reg & 7) << 3)            # mov r64, [disp32] via SIB, no base
        mov = bytes([0x65, rex, 0x8B, modrm_mem, 0x25]) + b"\0\0\0\0"
        rexb = 0x48 | (0x05 if reg >= 8 else 0)        # REX.W + R + B
        modrm_lea = 0x80 | ((reg & 7) << 3) | (reg & 7)
        lea = bytes([rexb, 0x8D, modrm_lea]) + (b"\x24" if (reg & 7) == 4 else b"") + struct.pack("<i", -TLS_BLOCK)
        new = (mov + lea).ljust(end - start, b"\x90")
        if len(new) > end - start:
            fail(f".svtext TLS idiom at {start:#x} cannot hold its lowering")
        code[start - sv_rva:end - sv_rva] = new
        fixups.append(start + 5)
        sites.append({"rva": f"{start:#x}", "len": end - start, "dest": str(dest)})
        if first_only:
            break
    return bytes(code), fixups, sites, unresolved


# Second AnyPS5 TLS shape emitted by installer thunks (attach_ps5_arena.py qr effect;
# the row-180 SMH frame selector that also used it is gone): the TLS index comes from the image's own
# PE32+ TLS directory, with rdi = image base:
#   mov eax,[rdi+3Ch] / mov eax,[rdi+rax+0D0h] / test eax,eax / jz reject
#   mov rax,[rdi+rax+10h] / mov eax,[rax] / mov r10,gs:[58h] / test r10,r10 / jz reject
#   mov rax,[r10+rax*8] / test rax,rax / jz reject           -> rax = AnyPS5 TLS block
# Under Kyty the PE headers are not mapped and there is no TEB TLS array, so the
# whole 56-byte span becomes rax = gs:[tcb] - TLS_BLOCK; the reject branches cannot
# fire with a live TCB. r10 holds the TEB array afterwards; the span is refused if
# anything reads r10 before writing it.
_PE_TLS_DIRECTORY = re.compile(
    rb"\x8b\x47\x3c\x8b\x84\x07\xd0\x00\x00\x00\x85\xc0\x0f\x84....\x48\x8b\x44\x07\x10\x8b\x00"
    rb"\x65\x4c\x8b\x14\x25\x58\x00\x00\x00\x4d\x85\xd2\x0f\x84....\x49\x8b\x04\xc2\x48\x85\xc0"
    rb"\x0f\x84....", re.S)


def lower_pe_tls_directory(code, base_rva):
    from iced_x86 import Decoder, InstructionInfoFactory, Register, RegisterExt, OpAccess
    code = bytearray(code)
    info = InstructionInfoFactory()
    fixups, sites = [], []
    for match in list(_PE_TLS_DIRECTORY.finditer(bytes(code))):
        start, end = match.start(), match.end()
        for nxt in Decoder(64, bytes(code[end:end + 160]), ip=base_rva + end):
            used = info.info(nxt)
            regs = {(RegisterExt.full_register(r.register), r.access) for r in used.used_registers()}
            if any(reg == Register.R10 and acc in (OpAccess.READ, OpAccess.READ_WRITE, OpAccess.COND_READ,
                                                     OpAccess.READ_COND_WRITE) for reg, acc in regs):
                fail(f"PE-TLS-directory idiom at {base_rva + start:#x}: r10 read at {nxt.ip:#x}")
            if any(reg == Register.R10 and acc == OpAccess.WRITE for reg, acc in regs) or nxt.flow_control != 0:
                break
        mov = b"\x65\x48\x8b\x04\x25\x00\x00\x00\x00"                  # mov rax, gs:[tcb]
        lea = b"\x48\x8d\x80" + struct.pack("<i", -TLS_BLOCK)         # lea rax, [rax-TLS_BLOCK]
        rest = (end - start) - len(mov) - len(lea)
        jmp = b"\xeb" + bytes([rest - 2])                              # skip the dead tail
        code[start:end] = mov + lea + jmp + b"\xcc" * (rest - 2)
        fixups.append(base_rva + start + 5)
        sites.append({"rva": f"{base_rva + start:#x}", "len": end - start, "dest": "RAX", "shape": "pe-tls-directory"})
    return bytes(code), fixups, sites


# Inline installer caves are not a linear instruction stream: seed the decode
# at the exact 9-byte GS TLS-array load, only where attachment changed bytes.
_INLINE_TLS_ARRAY = re.compile(rb"\x65[\x48\x4c]\x8b[\x04\x0c\x14\x1c\x24\x2c\x34\x3c]\x25\x58\x00\x00\x00")


def inline_tls_lowerings(att_text, stock_text, text_rva):
    for match in _INLINE_TLS_ARRAY.finditer(att_text):
        start = match.start()
        # The array and index loads may commute; the RIP-relative index load
        # is six bytes (legacy reg) or seven (REX). Require the exact target.
        for lo in (start, start - 6, start - 7):
            if lo < 0:
                continue
            ix = start + 9 if lo == start else lo
            disp = ix + (3 if start - lo == 7 else 2)
            if disp + 4 > len(att_text):
                continue
            if text_rva + disp + 4 + struct.unpack_from("<i", att_text, disp)[0] == TLS_INDEX_RVA:
                end = max(match.end(), disp + 4)
                if att_text[lo:end] != stock_text[lo:end]:
                    break
        else:
            if att_text[start:match.end()] != stock_text[start:match.end()]:
                fail(f"changed TLS array load at RVA {text_rva + start:#x} has no adjacent AnyPS5 TLS index")
            continue
        # Decode sufficient lookahead for the same register-liveness checks as .svtext.
        lowered, fixups, sites, unresolved = lower_tls_idioms(
            att_text[lo:lo + 630], text_rva + lo, first_only=True)
        if len(fixups) != 1 or fixups[0] != text_rva + lo + 5:
            fail(f"cannot lower inline TLS idiom at RVA {text_rva + lo:#x}")
        yield lo, lowered[:sites[0]["len"]], fixups[0], sites[0], unresolved


def build_plan(elf, stock, attached, accept_unmapped=()):
    pe_stock, pe = Pe(stock), Pe(attached)
    loads, identity = elf_layout(elf)
    if pe.image_base != pe_stock.image_base:
        fail("stock and attached PE disagree on the image base")
    text = [l for l in loads if l[0] & 1]
    if len(text) != 1:
        fail("expected exactly one executable PT_LOAD")
    _, t_off, t_va, t_filesz, t_memsz = text[0]
    for flags, off, va, filesz, _ in loads:
        if flags & 1 or flags == 0:
            continue  # text is handled below; flags 0 is the next-gen NoAccess segment
        s = pe_stock.read(va + PE_BIAS, filesz)
        a = pe.read(va + PE_BIAS, filesz)
        if len(diff_positions(s, a)):
            fail(f"attachment writes non-text segment at ELF {va:#x}; not expressible yet")

    elf_text = elf[t_off:t_off + t_filesz]
    stock_text = pe_stock.read(t_va + PE_BIAS, t_filesz)
    att_text = pe.read(t_va + PE_BIAS, t_filesz)
    kyty_text, gs_mask = kyty_patch_guest_code(elf_text + bytes(t_memsz - t_filesz))
    kyty_text, gs_mask = kyty_text[:t_filesz], gs_mask[:t_filesz]

    write = bytearray(t_filesz)                       # 1 = position written
    for p in diff_positions(stock_text, att_text):
        write[int(p)] = 1

    spans = relinker_spans(elf_text, stock_text, pe, t_va)
    destroyed, refused = 0, []
    for s, e in spans:
        touched = any(write[s:e])
        if not touched:
            continue
        # The attachment replaced the trampoline (often by retargeting the same E9
        # to .svtext). Anything that still enters .gtcode cannot run under Kyty.
        rel = att_text[s + 1:s + 5]
        if att_text[s] == 0xE9 and pe.section_of(t_va + PE_BIAS + s + 5 + struct.unpack("<i", rel)[0]) == ".gtcode":
            refused.append((t_va + s, t_va + e, "edits a live relinker trampoline that still jumps into .gtcode"))
            continue
        for k in range(s, e):
            write[k] = 1
        destroyed += 1
    if refused:
        for lo, hi, why in refused:
            print(f"refused ELF {lo:08x}..{hi:08x}: {why}", file=sys.stderr)
        fail(f"{len(refused)} relinker-entangled sites need a Kyty-form installer edit")

    # Apply each lowering as a full checked span, even where an encoded byte
    # coincidentally matched stock and did not enter the original diff.
    inline = list(inline_tls_lowerings(att_text, stock_text, t_va + PE_BIAS))
    replacement = bytearray(att_text)
    for start, lowered, _, _, _ in inline:
        end = start + len(lowered)
        replacement[start:end] = lowered
        write[start:end] = bytes([1]) * len(lowered)

    # Written bytes must not keep relinker leftovers or branch into relinker-only code.
    writes = []
    for s, e in group(_positions(write)):
        new = replacement[s:e]
        expected = kyty_text[s:e]
        mask = gs_mask[s:e]
        # A runtime gs offset may only be replaced together with its instruction.
        first, last = s, e - 1
        if gs_mask[first] and gs_mask[first - 1]:
            fail(f"write at ELF {t_va + s:#x} starts inside a Kyty gs operand")
        if gs_mask[last] and last + 1 < t_filesz and gs_mask[last + 1]:
            fail(f"write at ELF {t_va + s:#x} ends inside a Kyty gs operand")
        writes.append((t_va + s, bytes(expected), bytes(mask), bytes(new)))

    # Branches from .svtext must land on ELF instruction starts, never inside a
    # relinker trampoline's padding, and never in relinker-only sections.
    from iced_x86 import OpKind
    imports = arena_imports(pe)
    sv = pe.section(".svtext")
    svb = attached[sv[4]:sv[4] + sv[2]]
    span_inside = {}
    for s, e in spans:
        for k in range(s + 1, e):
            span_inside[k] = (s, e)
    bad, accepted = [], []
    literals = svtext_literals(pe, svb, sv[1], imports)
    for ins in decode_code(svb, sv[1], literals):
        targets = []
        if ins.op_count and ins.op0_kind == OpKind.NEAR_BRANCH64:
            targets.append(("branch", ins.near_branch_target))
        if ins.is_ip_rel_memory_operand:
            targets.append(("memory", ins.ip_rel_memory_address))
        for kind, t in targets:
            sec = pe.section_of(t)
            if t == 0 or sec in (".svtext", ".svboot") or (sec or "").startswith(".elf"):
                if kind == "branch" and sec == ".elf0" and (t - PE_BIAS - t_va) in span_inside:
                    bad.append(f"{ins.ip:#x} branches into relinker trampoline padding at ELF {t - PE_BIAS:#x}")
                continue
            if t == TLS_INDEX_RVA:
                continue  # lowered below
            if sec is None and ins.ip in accept_unmapped:
                accepted.append(f"{ins.ip:#x} {kind} -> unmapped {t:#x}")
                continue
            bad.append(f"{ins.ip:#x} {kind} reference into {sec} ({t:#x})")
    if bad:
        print("\n".join(bad[:50]), file=sys.stderr)
        fail(f"{len(bad)} .svtext references are AnyPS5-relinker specific")

    svtext, tls_fixups, tls_sites, tls_unresolved = lower_tls_idioms(svb, sv[1], literals=literals)
    svtext, dir_fixups, dir_sites = lower_pe_tls_directory(svtext, sv[1])
    tls_fixups += dir_fixups
    tls_sites += dir_sites
    if _PE_TLS_DIRECTORY.search(bytes(att_text)):
        fail("PE-TLS-directory idiom in ELF text caves is not lowered yet")
    # Every remaining TEB TLS-array load in .svtext would read Windows' TEB under Kyty.
    leftover = [sv[1] + m.start() for m in _INLINE_TLS_ARRAY.finditer(svtext)]
    if leftover:
        fail(f".svtext still loads gs:[58h] at {', '.join(hex(r) for r in leftover[:8])}")
    for _, _, fixup, site, unresolved in inline:
        tls_fixups.append(fixup)
        tls_sites.append({**site, "section": "inline text"})
        tls_unresolved.extend(unresolved)
    svboot_sec = pe.section(".svboot")
    svboot = attached[svboot_sec[4]:svboot_sec[4] + svboot_sec[2]]

    sections = [
        (svboot_sec[1], svboot_sec[2], 0x3, svboot),    # ReadWrite
        (sv[1], sv[2], 0x5, svtext),                   # ExecuteRead
    ]
    summary = {
        "elf_identity_fnv1a64": f"{identity:016x}",
        "pe_bias": PE_BIAS,
        "plan_version": VERSION,
        "tls_block": f"{TLS_BLOCK:#x}",
        "stock_pe_sha256": hashlib.sha256(stock).hexdigest(),
        "attached_pe_sha256": hashlib.sha256(attached).hexdigest(),
        "sections": [{"rva": f"{r:#x}", "size": f"{n:#x}", "prot": p} for r, n, p, _ in sections],
        "map_end_elf_offset": f"{max(r + n for r, n, _, _ in sections) - PE_BIAS:#x}",
        "arena_imports": len(imports),
        "tls_fixups": len(tls_fixups),
        "inline_tls_fixups": len(inline),
        "tls_sites": tls_sites,
        "tls_clobbers_live_across_branch": [f"{a:#x}: {n}" for a, n in tls_unresolved],
        "text_writes": len(writes),
        "text_bytes": sum(len(w[3]) for w in writes),
        "relinker_spans_replaced": destroyed,
        "masked_gs_bytes": sum(sum(w[2]) for w in writes),
        "accepted_unmapped_references": accepted,
    }
    out = bytearray()
    tls_block = elf_tls_block(elf)
    if tls_block != TLS_BLOCK:
        fail(f"PT_TLS block {tls_block:#x} != the {TLS_BLOCK:#x} the .svtext lowering assumes")
    out += MAGIC + struct.pack("<IQQI", VERSION, identity, PE_BIAS, tls_block)
    out += struct.pack("<I", len(sections))
    for rva, vsize, prot, data in sections:
        out += struct.pack("<IIII", rva, vsize, prot, len(data)) + data
    name = ARENA_DLL.encode()
    out += struct.pack("<H", len(name)) + name + struct.pack("<I", len(imports))
    for iat_rva, sym in imports:
        s = sym.encode()
        out += struct.pack("<IH", iat_rva, len(s)) + s
    out += struct.pack("<I", len(tls_fixups)) + b"".join(struct.pack("<I", r) for r in tls_fixups)
    out += struct.pack("<I", len(writes))
    for va, expected, mask, new in writes:
        out += struct.pack("<QI", va, len(new)) + expected + mask + new
    out += struct.pack("<Q", fnv1a64(bytes(out)))
    return bytes(out), summary


def _positions(write):
    import numpy as np
    return np.nonzero(np.frombuffer(bytes(write), dtype=np.uint8))[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("elf", type=Path, help="stock retail ELF (unwrapped eboot)")
    parser.add_argument("stock_pe", type=Path, help="stock AnyPS5 conversion the attachment started from")
    parser.add_argument("attached_pe", type=Path, help="attach_ps5_arena.py output")
    parser.add_argument("output", nargs="?", type=Path, help="plan file (.svkp); defaults to <out-dir>/<eboot SHA-256>.svkp")
    parser.add_argument("--out-dir", type=Path, default=symbols.DEFAULT_PLAN_DIR, help="directory for SHA-256-keyed plan and companions")
    parser.add_argument("--symbols", type=Path, help="resolved ELF symbols used to attach the PE")
    parser.add_argument("--symbols-dir", type=Path, default=symbols.DEFAULT_RESOLVED_DIR, help="directory of SHA-256-keyed resolved tables")
    parser.add_argument("--accept-unmapped", action="append", default=[], metavar="SVTEXT_RVA",
                        help="keep a known .svtext reference to an unmapped RVA (an installer defect that "
                             "faults identically under AnyPS5); repeatable, hex")
    args = parser.parse_args()
    elf = args.elf.read_bytes()
    elf_sha256 = hashlib.sha256(elf).hexdigest()
    table_path = symbols.for_elf(elf_sha256, args.symbols, args.symbols_dir)
    resolved = symbols.load(table_path)
    attach_sidecar = args.attached_pe.with_name(symbols.SIDECAR)
    text = symbols.runtime_text(resolved)
    if not attach_sidecar.is_file() or attach_sidecar.read_text(encoding="ascii") != text:
        fail(f"{attach_sidecar} does not match {table_path}; reattach with that symbol table")
    accept = {int(v, 16) for v in args.accept_unmapped}
    plan, summary = build_plan(elf, args.stock_pe.read_bytes(), args.attached_pe.read_bytes(),
                               accept_unmapped=accept)
    output = args.output or args.out_dir / f"{elf_sha256}.svkp"
    output.parent.mkdir(parents=True, exist_ok=True)
    symbols.write_runtime(output.with_suffix(".svsym"), resolved)
    summary["elf_sha256"] = elf_sha256
    summary["symbols_sha256"] = hashlib.sha256(text.encode("ascii")).hexdigest()
    output.write_bytes(plan)
    output.with_suffix(".json").write_text(json.dumps(summary, indent=1))
    print(json.dumps({k: v for k, v in summary.items() if k != "tls_sites"}, indent=1))


if __name__ == "__main__":
    main()
