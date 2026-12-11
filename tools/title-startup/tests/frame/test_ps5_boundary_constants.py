"""GPU-free bc-constants checks: entry windows, thunk ABI, branch and register preservation.

Usage: py -3.12 -B tools/title-startup/tests/frame/test_ps5_boundary_constants.py
       [--elf ELF] [--stock-pe PE] [--staged-pe PE]

Covers the three entry cuts of the constants chunk: 00090C10 (CN-G), 01202760 (CN-D) and the
gated 009210C0 (CN-E). Unicorn has no AVX here: the code hook models the shared VMOVDQU spill/
restore and VZEROUPPER, every other instruction executes.
"""
import argparse
import struct
import sys
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / 'tools/title-startup/installers').is_dir())
sys.path.insert(0, str(ROOT / 'tools/title-startup'))
from installers.frame import attach_ps5_boundary_frame_flush as flush
from installers.prim import attach_ps5_boundary_constant_upload as upload
from installers.ui import attach_ps5_boundary_ui_constants as ui

PE = 0x10000
# Independent literal recipe: (entry ELF VA, six entry bytes, export name).
EXPECTED = {
    'upload': (0x00090C10, '554889e54157', b'skylinevice_boundary_upload_typed_view'),
    'flush': (0x01202760, '554889e54157', b'skylinevice_boundary_flush_frame_constants'),
    'ui': (0x009210C0, '554889e54157', b'skylinevice_boundary_ui_stage_constants'),
}
ARGS = {'rdi': 0, 'rsi': 0x0C36C322, 'rdx': 0x2200, 'rcx': 0x18, 'r8': 4, 'r9': 0}


def elf_reader(blob):
    phoff, = struct.unpack_from('<Q', blob, 32)
    entsize, count = struct.unpack_from('<HH', blob, 54)
    loads = [struct.unpack_from('<IIQQQQ', blob, phoff + entsize * n) for n in range(count)]

    def read(rva, size):
        va = rva - PE
        for kind, _, offset, start, _, filesz in loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return blob[offset + va - start:offset + va - start + size]
        raise ValueError(f'not file-backed: {va:#x}')
    return read


def emulate(code, base, iat, entry, *, rdi, result, ui_context=None):
    """Runs one thunk; returns ('native'|'stock', call args or None, final regs, rsp-before)."""
    from capstone import Cs, CS_ARCH_X86, CS_MODE_64
    from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE
    import unicorn.x86_const as x
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = True
    u = Uc(UC_ARCH_X86, UC_MODE_64)
    image, stack, stub, ret = 0x100000000, 0x300000000, 0x400000000, 0x500000000
    rejoin = image + PE + entry + 6

    def reg(name):
        return getattr(x, 'UC_X86_REG_' + name.upper())

    def map_at(address, size=0x1000):
        u.mem_map(address & ~0xFFF, ((address % 0x1000 + size + 0xFFF) // 0x1000) * 0x1000)
    map_at(image + base, len(code))
    u.mem_write(image + base, bytes(code))
    map_at(image + iat)
    u.mem_write(image + iat, struct.pack('<Q', stub))
    map_at(stack, 0x10000)
    map_at(stub)
    u.mem_write(stub, b'\xc3')
    map_at(ret)
    map_at(rejoin)
    saved = {reg(n): 0x11110000 + k for k, n in enumerate(
        ('rax', 'rbx', 'rcx', 'rdx', 'rsi', 'rdi', 'rbp', 'r8', 'r9', 'r10', 'r11', 'r12', 'r13', 'r14', 'r15'))}
    for name, value in ARGS.items():
        saved[reg(name)] = value
    saved[reg('rdi')] = rdi
    if ui_context is not None:
        # a1 -> +0x1318 owner -> +0x9BA0 context
        a1, owner = 0x600000000, 0x610000000
        map_at(a1, 0x2000)
        map_at(owner, 0xA000)
        u.mem_write(a1 + 0x1318, struct.pack('<Q', owner))
        u.mem_write(owner + 0x9BA0, struct.pack('<Q', ui_context))
        saved[reg('rdi')] = a1
    for r, value in saved.items():
        u.reg_write(r, value)
    sp = stack + 0x8008
    u.reg_write(reg('rsp'), sp)
    u.mem_write(sp, struct.pack('<Q', ret))
    redzone = bytes(range(128))
    u.mem_write(sp - 128, redzone)
    vectors = {reg(f'ymm{n}'): int.from_bytes(bytes([n + 1]) * 32, 'little') for n in range(16)}
    for r, value in vectors.items():
        u.reg_write(r, value)
    calls, end = [], []

    def hook(uc, address, size, _):
        if address in (rejoin, ret):
            end.append(address)
            uc.emu_stop()
            return
        if address == stub:
            calls.append({n: uc.reg_read(reg(n)) for n in ('rdi', 'rsi', 'rdx', 'rcx', 'r8', 'r9', 'rsp')})
            # First stack argument (the 7th, SysV): above the return address.
            calls[-1]['arg7'] = struct.unpack('<Q', bytes(uc.mem_read(calls[-1]['rsp'] + 8, 8)))[0]
            uc.reg_write(reg('rax'), result)
            for n in ('rcx', 'rdx', 'rsi', 'rdi', 'r8', 'r9', 'r10', 'r11'):
                uc.reg_write(reg(n), 0xFEED)
            for r in vectors:
                uc.reg_write(r, 0)
            return
        ins = next(md.disasm(bytes(uc.mem_read(address, 15)), address, count=1))
        if ins.mnemonic == 'vmovdqu':
            dst, src = ins.operands
            mem, vec, store = (dst, src, True) if dst.type == 3 else (src, dst, False)
            addr = uc.reg_read(reg(md.reg_name(mem.mem.base))) + mem.mem.disp
            vr = reg(md.reg_name(vec.reg))
            if store:
                uc.mem_write(addr, uc.reg_read(vr).to_bytes(32, 'little'))
            else:
                uc.reg_write(vr, int.from_bytes(uc.mem_read(addr, 32), 'little'))
            uc.reg_write(reg('rip'), address + ins.size)
        elif ins.mnemonic == 'vzeroupper':
            for r in vectors:
                uc.reg_write(r, uc.reg_read(r) & ((1 << 128) - 1))
            uc.reg_write(reg('rip'), address + ins.size)
    u.hook_add(UC_HOOK_CODE, hook)
    u.emu_start(image + base, 0, count=2000)
    assert len(end) == 1, end
    final = {n: u.reg_read(reg(n)) for n in
             ('rax', 'rbx', 'rcx', 'rdx', 'rsi', 'rdi', 'rbp', 'r8', 'r9', 'r10', 'r11', 'r12', 'r13', 'r14', 'r15', 'rsp')}
    final['mem_rbp'] = struct.unpack('<Q', bytes(u.mem_read(sp - 8, 8)))[0]
    final['mem_r15'] = struct.unpack('<Q', bytes(u.mem_read(sp - 16, 8)))[0]
    final['redzone'] = bytes(u.mem_read(sp - 128, 128)) == redzone if end[0] == ret else None
    final['vectors'] = all(u.reg_read(r) == v for r, v in vectors.items())
    return ('stock' if end[0] == rejoin else 'native'), (calls[0] if calls else None), final, sp, image, saved


def check(name, mod, args):
    entry, original, export = EXPECTED[name]
    assert (mod.ENTRY, mod.ENTRY_BYTES, mod.EXPORT) == (entry, original, export), name
    scene, scene_rva, iat = bytearray(), 0x11000000, 0x12000000
    patches = []
    mod_install = {'upload': upload.install_boundary_constant_upload,
                   'flush': flush.install_boundary_frame_flush,
                   'ui': ui.install_boundary_ui_constants}[name]
    # Install against a PE view that holds the stock entry bytes; zero weak cells.
    def read(rva, size):
        if rva == entry + PE:
            return bytes.fromhex(original)
        return bytes(size)

    def patch(site, expected, target, opcode):
        patches.append((site, expected, target, opcode))
    if name == 'ui':
        assert mod_install(scene, scene_rva, lambda n: iat, patch, read) is None and not patches and not scene
        assert mod.EXPORTS == (), 'gated: no export is registered while ENABLED is False'
        mod.ENABLED = True
        try:
            mod_install(scene, scene_rva, lambda n: iat, patch, read)
        finally:
            mod.ENABLED = False
    else:
        mod_install(scene, scene_rva, lambda n: iat, patch, read)
    assert patches == [(entry + PE, original, scene_rva, b'\xe9')], patches
    code = bytes(scene)
    cases = 0
    ctx = 0x2000_0000
    if name == 'ui':
        native = emulate(code, scene_rva, iat, entry, rdi=0, result=0, ui_context=0)
        stock = emulate(code, scene_rva, iat, entry, rdi=0, result=0, ui_context=0x1234)
    else:
        native = emulate(code, scene_rva, iat, entry, rdi=0, result=args['result'])
        stock = emulate(code, scene_rva, iat, entry, rdi=ctx, result=args['result'])
    where, call, regs, sp, image, saved = native
    import unicorn.x86_const as x
    assert where == 'native' and call is not None, name
    assert call['rsp'] % 16 == 8
    if name == 'ui':
        assert call['rdi'] == 0x600000000, 'a1 stays in rdi'
    else:
        assert call['rdi'] == image, 'the export receives the image base'
    if name == 'upload':
        assert (call['rsi'], call['rdx'], call['rcx'], call['r8'], call['r9']) == (ARGS['rsi'], ARGS['rdx'], ARGS['rcx'], ARGS['r8'], ARGS['r9'])
        # t_38861195: the guest return address is the 7th argument (routing + receipt site).
        assert call['arg7'] == 0x500000000, hex(call['arg7'])
    assert regs['rax'] == args['result'], (name, hex(regs['rax']))
    assert regs['rsp'] == sp + 8 and regs['redzone'] and regs['vectors']
    keep = [n for n in regs if n not in ('rax', 'mem_rbp', 'mem_r15', 'redzone', 'vectors', 'rsp')]
    for n in keep:
        assert regs[n] == saved[getattr(x, 'UC_X86_REG_' + n.upper())], (name, n)
    cases += 1
    where, call, regs, sp, image, saved = stock
    assert where == 'stock' and call is None, name
    assert regs['rsp'] == sp - 16 and regs['rbp'] == sp - 8, 'push rbp; mov rbp,rsp; push r15 replayed'
    assert regs['mem_rbp'] == 0x11110000 + 6 and regs['mem_r15'] == 0x11110000 + 14
    for n in ('rax', 'rbx', 'rcx', 'rdx', 'rsi', 'r8', 'r9', 'r10', 'r11', 'r12', 'r13', 'r14', 'r15'):
        if n == 'r15':
            continue
        assert regs[n] == saved[getattr(x, 'UC_X86_REG_' + n.upper())], (name, n)
    assert regs['vectors']
    cases += 1
    return cases, code


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--elf', default='D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
    p.add_argument('--stock-pe', default='D:/SkylineVice/target/ps5-boot-current/retail.exe')
    p.add_argument('--staged-pe')
    args = p.parse_args()
    import pefile
    from capstone import Cs, CS_ARCH_X86, CS_MODE_64
    stock = pefile.PE(args.stock_pe)
    read = elf_reader(Path(args.elf).read_bytes())
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    cases = 0
    for name, mod, expect in (('upload', upload, {'result': 0}), ('flush', flush, {'result': 3}), ('ui', ui, {'result': 0})):
        entry, original, _ = EXPECTED[name]
        raw = bytes.fromhex(original)
        assert [i.mnemonic for i in md.disasm(raw, entry)] == ['push', 'mov', 'push'] and sum(i.size for i in md.disasm(raw, entry)) == 6
        assert read(entry + PE, 6) == raw, name
        assert stock.get_data(entry + PE, 6) == raw, name
        n, _ = check(name, mod, expect)
        cases += n
    # Weak cells: all four zero in the ELF image and in the stock PE, and the installer refuses a set one.
    for cell in flush.WEAK_CELLS:
        assert read(cell + PE, 8) == bytes(8), hex(cell)
    try:
        flush.check_weak_cells(lambda rva, size: b'\x01' + bytes(size - 1))
        raise AssertionError('a nonzero weak cell must be refused')
    except ValueError:
        pass
    if args.staged_pe:
        staged = pefile.PE(args.staged_pe)
        for name in ('upload', 'flush'):
            entry, original, _ = EXPECTED[name]
            data = staged.get_data(entry + PE, 6)
            assert data[0] == 0xE9 and data[5] == 0x90, name
        data = staged.get_data(EXPECTED['ui'][0] + PE, 6)
        assert data == bytes.fromhex(EXPECTED['ui'][1]), 'CN-E entry stays stock while gated'
    print(f'PASS: 3 entry windows (ELF + stock PE), weak cells zero, {cases} Unicorn native/stock ABI cases (AVX spills modeled)')


if __name__ == '__main__':
    main()
