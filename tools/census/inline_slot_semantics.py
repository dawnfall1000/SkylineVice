"""Static evidence for the C0/C3 inline publication preceding a slot-ref call."""
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG, X86_REG_RIP


_TABLE = {0x0092E0D0: 0x40, 0x009308D0: 0x5540}
_PARENT = {}
for _family in ("rax eax ax al ah", "rbx ebx bx bl bh", "rcx ecx cx cl ch",
                "rdx edx dx dl dh", "rsi esi si sil", "rdi edi di dil",
                "rbp ebp bp bpl", "rsp esp sp spl"):
    for _name in _family.split():
        _PARENT[_name] = _family.split()[0]
for _n in range(8, 16):
    for _suffix in ("", "b", "w", "d"):
        _PARENT[f"r{_n}{_suffix}"] = f"r{_n}"


def _reg(ins, reg):
    name = ins.reg_name(reg)
    return _PARENT.get(name, name)


def _indexed(ins, displacement):
    for op in ins.operands:
        if op.type != X86_OP_MEM or op.size != 8:
            continue
        m = op.mem
        if (m.base and m.index and not m.segment and m.scale == 8
                and m.disp == displacement and m.base != m.index):
            return _reg(ins, m.base), _reg(ins, m.index)
    return None


def _dirty(ins, base):
    if ins.mnemonic != "or" or ins.operands[0].type != X86_OP_MEM:
        return False
    m = ins.operands[0].mem
    return (not m.segment and not m.index and m.disp == 0x20
            and _reg(ins, m.base) == base)


def _origin(window, index):
    """Follow just the reaching definition, including a copied slot or shifted index."""
    shifted = False
    for ins, writes in reversed(window):
        if index not in writes:
            continue
        ops = ins.operands
        if (len(ops) != 2 or ops[0].type != X86_OP_REG or ops[0].size < 4
                or _reg(ins, ops[0].reg) != index):
            return None
        src = ops[1]
        if ins.mnemonic == "mov" and src.type == X86_OP_REG:
            index = _reg(ins, src.reg)
        elif ins.mnemonic == "shr" and not shifted and src.type == X86_OP_IMM and src.imm == 2:
            shifted = True
        elif (shifted and ins.mnemonic == "movzx" and src.type == X86_OP_MEM
              and src.size == 2 and src.mem.base == X86_REG_RIP and not src.mem.segment):
            return ins.address + ins.size + src.mem.disp
        else:
            return None
    return None


def semantic(instructions, index, callee):
    """Return original ELF VAs. A structural match alone cannot identify a semantic."""
    unknown = dict(semantic_va=None, compare_site=None, publish_site=None, dirty_site=None)
    if isinstance(callee, str):
        callee = int(callee, 16)
    if callee not in _TABLE or not 0 <= index < len(instructions):
        return unknown
    call = instructions[index]
    if (call.mnemonic != "call" or call.operands[0].type != X86_OP_IMM
            or call.operands[0].imm != callee):
        return unknown

    start = max(0, index - 32)
    for pos in range(index - 1, start - 1, -1):
        if instructions[pos].mnemonic in ("call", "ret", "jmp"):
            start = pos + 1
            break
    window = [(ins, {_reg(ins, r) for r in ins.regs_access()[1]})
              for ins in instructions[start:index]]
    matches = []
    for pos, (cmp, _) in enumerate(window):
        if cmp.mnemonic != "cmp":
            continue
        pair = _indexed(cmp, _TABLE[callee])
        if not pair:
            continue
        base, slot = pair
        publish = None
        for ins, writes in window[pos + 1:]:
            if base in writes or (publish is None and slot in writes):
                break
            if (ins.mnemonic == "mov" and ins.operands[0].type == X86_OP_MEM
                    and _indexed(ins, _TABLE[callee]) == pair):
                if publish is not None:
                    return unknown
                publish = ins.address
            elif publish is not None and _dirty(ins, base):
                matches.append(dict(semantic_va=_origin(window[:pos], slot),
                                    compare_site=cmp.address, publish_site=publish,
                                    dirty_site=ins.address))
    return matches[0] if len(matches) == 1 else unknown
