"""GPU-free bc-camera ELF/PE windows, thunk ABI and branch/rejoin checks.

Usage: py -3.12 -B tools/title-startup/tests/frame/test_ps5_camera_cache_cuts.py
       [--elf ELF] [--stock-pe PE] [--staged-pe PE]
Unicorn does not implement AVX here: the code hook explicitly models only the
shared VMOVDQU spill/restore and VZEROUPPER instructions, all other ops execute.
"""
import argparse
import struct
import sys
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / 'tools/title-startup/installers').is_dir())
sys.path.insert(0, str(ROOT / 'tools/title-startup'))
from installers.frame import attach_ps5_camera_cache_cuts as edge
from installers.prim.attach_ps5_txd_views import _SAVE, _RESTORE

PE = 0x10000
# Independent literal recipe, exclusive ends; do not include converter shims.
EXPECTED = {
    0x002EB38C: ('488d355d500e0e', 0x002EB510, 'rdi'),
    0x0366444C: ('4839b8e0ffffff0f85a7010000', 0x036645E1, 'rdi'),
    0x0198CBE8: ('488d350138a40c', 0x0198CD6A, 'rbx'),
    0x040A7040: ('554889e54157', None, None),
}
SHIMS = {0x002EB383: '64488b0c2500000000', 0x03664443: '64488b042500000000',
         0x03664459: '64488b042500000000', 0x0198CBDF: '64488b0c2500000000'}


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


def emulate(code, scene, iat, cut, active=True):
    from capstone import Cs, CS_ARCH_X86, CS_MODE_64
    from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE
    import unicorn.x86_const as x
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = True
    u = Uc(UC_ARCH_X86, UC_MODE_64)
    image, stack, stub, ret, tls, camera = 0x100000000, 0x300000000, 0x400000000, 0x500000000, 0x600000800, 0x700000000
    def reg(name):
        return getattr(x, 'UC_X86_REG_' + name.upper())
    def map_at(address, size=0x1000):
        u.mem_map(address & ~0xFFF, ((address % 0x1000 + size + 0xFFF) // 0x1000) * 0x1000)
    map_at(image + scene, len(code))
    u.mem_write(image + scene, bytes(code))
    map_at(image + iat)
    u.mem_write(image + iat, struct.pack('<Q', stub))
    map_at(stack, 0x10000)
    map_at(stub)
    u.mem_write(stub, b'\xc3')
    map_at(ret)
    map_at(tls)
    map_at(camera)
    site, _, rejoin, camera_reg = cut
    targets = {image + PE + r for r in (rejoin, 0x03664600) if r is not None}
    for target in targets:
        if target & ~0xFFF not in {t & ~0xFFF for t in targets if t < target}:
            map_at(target)
    saved = {reg(n): 0x11110000 + k for k, n in enumerate(
        ('rax','rbx','rcx','rdx','rsi','rdi','rbp','r8','r9','r10','r11','r12','r13','r14','r15'))}
    saved[reg('rax')] = tls
    saved[reg('rdi')] = camera
    saved[reg('rbx')] = camera if camera_reg == 'rbx' else 0xABCD
    for r, value in saved.items():
        u.reg_write(r, value)
    u.mem_write(tls - 0x20, struct.pack('<Q', camera if active else camera + 16))
    sp = stack + 0x8008
    u.reg_write(reg('rsp'), sp)
    u.mem_write(sp, struct.pack('<Q', ret))
    redzone = bytes(range(128))
    u.mem_write(sp - 128, redzone)
    vectors = {reg(f'ymm{n}'): int.from_bytes(bytes([n + 1]) * 32, 'little') for n in range(16)}
    for r, value in vectors.items():
        u.reg_write(r, value)
    calls, reached = [], []
    # Model vector spills explicitly (Unicorn builds may omit AVX), preserving
    # the actual emitted save/restore memory offsets and every YMM lane.
    def hook(uc, address, size, _):
        if address in targets or address == ret:
            reached.append(address)
            uc.emu_stop()
            return
        if address == stub:
            calls.append(tuple(uc.reg_read(reg(n)) for n in ('rdi','rsi','rdx','rsp')))
            for n in ('rax','rcx','rdx','rsi','rdi','r8','r9','r10','r11'):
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
    u.emu_start(image + scene, 0, count=1000)
    want_target = (image + PE + (0x03664600 if not active and site == 0x0366444C else rejoin)) if rejoin else ret
    assert reached == [want_target], (hex(site), active, reached, hex(want_target))
    expect_call = active or site != 0x0366444C
    assert len(calls) == int(expect_call), (hex(site), calls)
    if calls:
        a, b, c, call_sp = calls[0]
        assert (a, b, c) == (camera if camera_reg else 0, image, site), calls
        assert call_sp % 16 == 8
    assert all(u.reg_read(r) == value for r, value in saved.items()), hex(site)
    assert all(u.reg_read(r) == value for r, value in vectors.items()), hex(site)
    assert u.reg_read(reg('rsp')) == sp + (8 if rejoin is None else 0)
    assert bytes(u.mem_read(sp - 128, 128)) == redzone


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
    assert {s: (w,r,c) for s,w,r,c in edge.CUTS} == EXPECTED
    patches, scene = [], bytearray()
    scene_rva, iat = 0x11000000, 0x12000000
    def patch(site, original, entry, opcode):
        assert read(site, len(original)//2) == bytes.fromhex(original)
        patches.append((site, original, entry, opcode))
    edge.install_camera_cache_cuts(scene, scene_rva, lambda name: iat, patch, read)
    # CPU camera setters must survive mechanical lift classification.
    lift = (ROOT / 'crates/skylinevice-arena-host/src/prim/native_geometry/lift_table.rs').read_text()
    camera_rows = [line for line in lift.splitlines() if ', 0x002EB080)' in line]
    assert camera_rows and all('Pattern::G,' in line for line in camera_rows)
    cases = 0
    for n, cut in enumerate(edge.CUTS):
        site, original, _, _ = cut
        raw = bytes.fromhex(original)
        assert sum(i.size for i in md.disasm(raw, site)) == len(raw)
        assert stock.get_data(site + PE, len(raw)) == raw
        start = patches[n][2] - scene_rva
        end = patches[n+1][2] - scene_rva if n+1 < len(patches) else len(scene)
        code = bytes(scene[start:end])
        assert code.startswith(_SAVE) and _RESTORE in code
        for active in ([True, False] if site == 0x0366444C else [True]):
            emulate(code, scene_rva + start, iat, cut, active)
            cases += 1
    for va, raw in SHIMS.items():
        assert stock.get_data(va + PE, len(raw)//2)[:1] == b'\xe9', f'expected converter shim at {va:08x}'
        assert read(va + PE, len(raw)//2) == bytes.fromhex(raw)
        assert not any(s <= va+PE < s+len(w)//2 for s,w,_,_ in patches)
    if args.staged_pe:
        staged = pefile.PE(args.staged_pe)
        for site, original, _, _ in patches:
            data = staged.get_data(site, len(original)//2)
            assert data[0] == 0xE9
            target = site + 5 + struct.unpack_from('<i', data, 1)[0]
            # Decode/execute bytes from the real attached PE, not just emitter output.
            cut = next(c for c in edge.CUTS if c[0] == site - PE)
            code = staged.get_data(target, len(edge.emit_cut(target, cut, iat)))
            # Real staged IAT differs; recover the single call slot by disassembly.
            call = next(i for i in md.disasm(code, target) if i.mnemonic == 'call')
            call_iat = call.address + call.size + struct.unpack('<i', call.bytes[-4:])[0]
            for active in ([True, False] if cut[0] == 0x0366444C else [True]):
                emulate(code, target, call_iat, cut, active)
                cases += 1
        for va, raw in SHIMS.items():
            assert staged.get_data(va + PE, len(raw)//2) == stock.get_data(va + PE, len(raw)//2)
    print(f'PASS: 4 ELF/PE whole-instruction cuts; 4 converter shims untouched; {cases} Unicorn ABI/branch cases (AVX spills modeled)')


if __name__ == '__main__':
    main()
