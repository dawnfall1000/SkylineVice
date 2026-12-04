"""Prove effect+0 and exercise the effect-params owner (installer + Rust layout builder).

    py -3.12 tools/title-startup/tests/effects/test_ps5_effect_params.py [--attach] [--cargo] [--diff]

* preflight: the two planner merge-point windows and anchors in the ELF, the baseline PE and
  the staged r21 integration PE; damaged edge bytes are rejected atomically.
* proof: Capstone re-derives (ELF only) that the wrapper constructor ``03949320`` reads
  ``effect+0`` as a header (``+0/+1`` counts, ``+6`` extent, ``+0x18/+0x20/+0x50`` arrays), that
  the stock FXDB completion stores ``[effect] = 0851FE00(new 0x70, effect)`` right after
  ``0851E830`` and that ``0851FE00`` reads only ``+C88/+C70/+CFA/+CFD`` plus the semantic
  registry ``0299ADE0``; the two inline planner probes are re-derived.
* x64 fixture: the planner probes run in-process: a stock probe hit and a not-ready FXDB replay
  the stock store; an owner object replaces the stored register with every other register
  intact; zero replays the planner stock null. The distinct ready-zero water trap branches
  are checked without execution by ``tools/census/r48_o2_water_bytes.py``.
* --diff: differential against the *stock* builder. The ELF bytes of ``0851FE00`` are executed
  under Unicorn (allocator, memcpy and ``0299ADE0`` hooked) on the real inputs of every effect
  of the mounted FXDB (the Rust test dumps them) and compared byte for byte with the Rust layout.
* --attach: scratch copy of attach_ps5_arena.py; full attach must exit 0 and both JMPs are read
  back from the staged PE.
* --cargo: unit tests of the Rust module (own target dir) in the current crate.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
import ctypes as c
import json
import os
import re
import struct
import subprocess

import capstone
from capstone import x86_const as X

from installers.effects.attach_ps5_effect_params import ANCHORS, EXPORTS, PROBES, READY, WINDOWS, install_effect_params
from installers.sched.attach_ps5_row188_189 import _pe
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

# Worktrees can use the mounted retail inputs from the primary checkout.
INPUT_ROOT = _SV_Path(os.environ.get('SKYLINEVICE_FIXTURE_ROOT', ROOT))
OUT = _SV_Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target/wk-effparams'))
SRC = ROOT / 'crates/skylinevice-arena-host/src/effects/startup_effect_params.rs'
ELF = INPUT_ROOT / '_decomp/ps5-retail/eboot.elf'
IMAGES = [('_decomp/ps5-retail/eboot.elf', True),
          ('target/ps5-boot-current/retail.exe', False),
          ('target/wk-integ-r21/retail.exe', False)]  # read-only comparison


def _elf(va, n):
    return observations(ELF, True, [(va, n)])[0]


def _install(read, scene, patches):
    install_effect_params(scene, 0x10000000, lambda _: 0x10001000, lambda *p: patches.append(p), read)


def preflight():
    expected = {va: bytes.fromhex(h) for va, h in WINDOWS}
    for path, is_elf in IMAGES:
        full = INPUT_ROOT / path
        assert full.is_file(), path
        got = dict(zip(expected, observations(full, is_elf, [(va, len(b)) for va, b in expected.items()]),
                       strict=True))
        if 'wk-integ-' in path:
            # The staged integration PE already carries this owner: every differing window must be
            # exactly the installed `jmp rel32` + 2 nops over a probe site, never anything else.
            probe_rva = {_pe(p[0]) - 0x10000 for p in PROBES}
            for va, want in expected.items():
                if got[va] != want:
                    assert got[va][0] == 0xE9 and got[va][5:7] == b'\x90\x90' and len(got[va]) == len(want) \
                        and va in probe_rva, (path, hex(va), got[va].hex())
                    got[va] = want  # installed form accepted; compare the rest as stock
        assert got == expected, (path, [hex(v) for v in expected if got[v] != expected[v]])
        scene, patches = bytearray(), []
        _install(lambda rva, n: got[rva - 0x10000][:n], scene, patches)
        assert [p[0] for p in patches] == [_pe(p[0]) for p in PROBES] and all(p[3] == b'\xe9' for p in patches)
        print(f'{path}: {len(PROBES)} probe sites + {len(ANCHORS)} anchors identical; {len(scene)} thunk bytes')
    for bad, original in expected.items():
        for byte in {0, len(original) - 1}:
            damaged = bytearray(original)
            damaged[byte] ^= 1
            data = {**expected, bad: bytes(damaged)}
            scene, patches = bytearray(), []
            try:
                _install(lambda rva, n: data[rva - 0x10000][:n], scene, patches)
            except ValueError:
                assert not scene and not patches
            else:
                raise AssertionError(f'accepted damaged byte at {bad:#x}+{byte}')
    print(f'{2 * len(expected)} damaged edge bytes all rejected atomically')


def proof():
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    text = lambda va, n: {i.address: f'{i.mnemonic} {i.op_str}' for i in md.disasm(_elf(va, n), va)}  # noqa: E731
    # Wrapper constructor 03949320: effect stored at wrapper+0, effect+0 -> header, header+6 extent.
    w = text(0x03949320, 0x120)
    assert w[0x03949331] == 'mov qword ptr [rdi], rsi' and w[0x03949343] == 'mov rdx, qword ptr [rsi]'
    assert w[0x0394934D] == 'movzx ecx, word ptr [rdx + 6]'            # header+6: parameter backing extent
    assert w[0x039493C3] == 'movzx eax, byte ptr [rdi]'                # header+0 count
    assert w[0x039493EE] == 'cmp byte ptr [rdi + 1], 0'                # header+1
    assert w[0x039493D9] == 'mov rsi, qword ptr [rdi + 0x18]'          # header+0x18 per-group lengths
    assert w[0x03949418] == 'mov rdx, qword ptr [rdi + 0x20]'          # header+0x20 group declarations
    assert w[0x03949426] == 'mov r14, qword ptr [rdx + rcx*8]'
    # Stock FXDB completion: allocate 0x70, 0851FE00(new, effect), [effect] = new (08549359..08549373).
    c0 = text(0x0854933C, 0x40)
    assert c0[0x0854933C] == 'mov esi, 0x70' and c0[0x08549359] == 'call 0x851fe00', c0
    assert c0[0x08549373] == 'mov qword ptr [r12], r14'
    pre = text(0x0854926F, 8)
    assert pre[0x0854926F] == 'call 0x851e830'                         # DeserializeFxdbEffect fills +C38..+CFD
    # The builder: reads only +C88/+C70/+CFA/+CFD of the effect and calls the semantic lookup.
    b = text(0x0851FE00, 0xDFA)
    effect_reads = sorted({m.group(1) for s_ in b.values() for m in [re.search(r'\[(?:rsi|rax|rcx|rdx|r10) \+ (0xc[89a-f][0-9a-f])\]', s_)] if m})
    assert set(effect_reads) <= {'0xc88', '0xc70', '0xcfa', '0xcfd', '0xcf8'}, effect_reads
    assert b[0x0851FE34] == 'mov rcx, qword ptr [rsi + 0xc88]' and b[0x0851FFAC] == 'movzx ecx, word ptr [rax + 0xcfa]'
    assert b[0x0851FFC3] == 'mov rcx, qword ptr [rax + 0xc70]' and b[0x0851FFCA] == 'mov dl, byte ptr [rax + 0xcfd]'
    calls = {s for s in b.values() if s.startswith('call ')}
    assert {'call 0x299ade0', 'call 0x8f67840'} <= calls
    # Stock deserializer: +C70 pass rows, lists right behind them, +C78 right behind the lists,
    # +C88 primary table, +C98 parameters, +CFD = side-record count word >> 24.
    d = text(0x0851EE90, 0x1D0)
    assert d[0x0851EED9] == 'mov qword ptr [r12 + 0xc70], r15' and d[0x0851EF2C] == 'mov qword ptr [r12 + 0xc78], rax'
    assert d[0x0851EFB7] == 'mov qword ptr [r12 + 0xc88], r15' and d[0x0851EFE7] == 'mov qword ptr [r12 + 0xc98], r14'
    assert d[0x0851F049] == 'mov byte ptr [r12 + 0xcfd], al' and d[0x0851F03B] == 'shr eax, 0x18'
    assert d[0x0851EEE5] == 'lea r13, [r15 + rdx]'                      # lists start at rows + 24 * passes
    assert d[0x0851EF27] == 'lea rax, [r13 + rax*4]'                    # +C78 = lists + 4 * count
    # Inline planner probes (not calls): E3F2000 probe, merge-point stores into 0B422E10/0B422E18.
    p = text(0x0637E332, 0x140)
    assert p[0x0637E3B8] == 'mov qword ptr [rip + 0x50a4a51], rdx' and p[0x0637E43F] == 'mov qword ptr [rip + 0x50a49d2], rax'
    assert 0x0637E3B8 + 7 + 0x50A4A51 == 0x0B422E10 and 0x0637E43F + 7 + 0x50A49D2 == 0x0B422E18
    assert p[0x0637E351] == 'cmp edi, 0xa0062d75' and p[0x0637E3D1] == 'cmp edi, 0xcf1931ca'
    assert p[0x0637E459] == 'movzx ebx, word ptr [r14 + 0xcf8]'          # unconditional trailmap+CF8 read
    assert 0x0637E332 + 6 + 0x8073CC8 == 0x0E3F2000
    # r45-l1 inline probes: water simulation init and shot trajectory (same E3F2000 set).
    w = text(0x041CC999, 0xA0)
    assert w[0x041CC9B9] == 'cmp r8d, 0xf26c5b5a' and w[0x041CCA19] == 'xor edx, edx'
    assert w[0x041CCA1B] == 'mov qword ptr [rip + 0x6faabd6], rdx'
    assert w[0x041CCA24] == 'movzx ecx, word ptr [rdx + 0xcf8]'           # unconditional +CF8 read
    assert text(0x041CDC0E, 0x10)[0x041CDC17] == 'jmp 0x41cca1b'            # hit merge
    m = text(0x041CD043, 0x94)
    assert m[0x041CD062] == 'cmp edi, 0x9be32e94' and m[0x041CD0C7] == 'xor ecx, ecx'
    assert m[0x041CD0C9] == 'mov qword ptr [r13 + 0x446980], rcx'
    assert m[0x041CD0D0] == 'movzx edx, word ptr [rcx + 0xcf8]'
    t = text(0x03C63306, 0x92)
    assert t[0x03C63329] == 'cmp edi, 0x671a1765' and t[0x03C63388] == 'xor ecx, ecx'
    assert t[0x03C6338A] == 'mov qword ptr [rip + 0x98b837f], rcx'
    assert t[0x03C63391] == 'movzx eax, word ptr [rcx + 0xcf8]'
    assert 0x041CC999 + 6 + 0xA225661 == 0x0E3F2000 and 0x041CD043 + 6 + 0xA224FB7 == 0x0E3F2000
    assert 0x03C63306 + 6 + 0xA78ECF4 == 0x0E3F2000
    print('proof: wrapper header reads, FXDB completion store, builder inputs, deserializer layout and the '
          'two inline probes verified from the ELF')


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    image = k32.VirtualAlloc(None, 0x0F000000, 0x2000, 0x04)
    assert image

    def emit(rva, data, prot=0x40):
        assert k32.VirtualAlloc(image + rva, len(data), 0x1000, prot)
        c.memmove(image + rva, bytes(data), len(data))

    scene_rva, iat_rva, mock_rva, cell_rva, drv_rva, ready_rva = (
        0x0EE00000, 0x0EE10000, 0x0EE20000, 0x0EE30000, 0x0EE40000, _pe(READY))
    scene, patches = bytearray(), []
    installed = {va: bytes.fromhex(h) for va, h in WINDOWS}
    install_effect_params(scene, scene_rva, lambda name: iat_rva, lambda *p: patches.append(p),
                          lambda rva, n: installed[rva - 0x10000][:n])
    assert len(patches) == len(PROBES)
    emit(scene_rva, scene)
    emit(iat_rva, struct.pack('<Q', image + mock_rva), 0x04)
    emit(cell_rva, b'\0' * 256, 0x04)
    emit(ready_rva & ~0xFFF, b'\0' * 0x1000, 0x04)
    # Mock SysV bridge: record rdi, rsi at cell[0..1]; return cell[5].
    emit(mock_rva, b'\x48\xb8' + struct.pack('<Q', image + cell_rva)
         + bytes.fromhex('488938' '48897008' '488b4028' 'c3'))
    # Stock store targets (rip-relative cells of the original 7-byte stores).
    cells = {0x0B422E10: image + _pe(0x0B422E10), 0x0B422E18: image + _pe(0x0B422E18)}
    for va in cells:
        emit(_pe(va) & ~0xFFF, b'\0' * 0x1000, 0x04)
    pad = {}
    for (site, stock, which, test, *_), patch in zip(PROBES, patches):
        assert patch[0] == _pe(site) and len(bytes.fromhex(stock)) == 7
        # Detour jump + the continuation `ret`: the stock code after the store returns to the driver.
        emit(_pe(site), b'\xe9' + struct.pack('<i', patch[2] - patch[0] - 5) + b'\x90\x90' + b'\xc3')
        pad[site] = patch
    # Win64 driver(rcx -> {site, rax, rdx, rsi_marker, rdi_marker}): load guest regs, run the site.
    driver = (bytes.fromhex('53' '55' '57' '56' '4883ec28' '4889cb' '488b4308' '488b5310' '488b7b20' '488b7318'
                            '4531c0' '4531c9' '41ba7e7e7e7e' '41bb5a5a5a5a')
              + bytes.fromhex('488b0b') + bytes.fromhex('ffd1')
              + bytes.fromhex('4889432848895330' '4883c428' '5e' '5f' '5d' '5b' 'c3'))
    emit(drv_rva, driver)
    args = c.create_string_buffer(64)

    def run(site, rax, rdx, ready, bridge):
        c.memset(image + cell_rva, 0, 256)
        for va in cells:
            c.memset(cells[va], 0, 8)
        c.c_uint8.from_address(image + ready_rva).value = ready
        c.c_uint64.from_address(image + cell_rva + 40).value = bridge
        struct.pack_into('<QQQQQQ', args, 0, image + _pe(site), rax, rdx, 0x1111, 0x2222, 0)
        c.WINFUNCTYPE(c.c_uint64, c.c_void_p)(image + drv_rva)(c.addressof(args))
        return struct.unpack_from('<QQ', args, 40)  # rax, rdx after the site

    def stored(va):
        return c.c_uint64.from_address(cells[va]).value

    def bridge_args():
        return c.c_uint64.from_address(image + cell_rva).value, c.c_uint64.from_address(image + cell_rva + 8).value

    OBJ, TABLE, STOCK = 0x7FF6_1234_5000, 0x7FF6_9999_0000, 0x7FF6_0000_BEEF
    try:
        # Probe 0 (rdx value, rax = stock table pointer that the later code reuses).
        rax, rdx = run(0x0637E3B8, TABLE, 0, 1, OBJ)
        assert (rax, rdx) == (TABLE, OBJ) and stored(0x0B422E10) == OBJ and bridge_args() == (image, 0)
        rax, rdx = run(0x0637E3B8, TABLE, STOCK, 1, OBJ)          # stock hit: replay, owner not consulted
        assert stored(0x0B422E10) == STOCK and bridge_args() == (0, 0)
        run(0x0637E3B8, TABLE, 0, 0, OBJ)                         # FXDB completion not ready: stock null
        assert stored(0x0B422E10) == 0 and bridge_args() == (0, 0)
        run(0x0637E3B8, TABLE, 0, 1, 0)                           # owner declines: stock null
        assert stored(0x0B422E10) == 0 and bridge_args() == (image, 0)
        # Probe 1 (rax value).
        rax, rdx = run(0x0637E43F, 0, 0x4242, 1, OBJ)
        assert (rax, rdx) == (OBJ, 0x4242) and stored(0x0B422E18) == OBJ and bridge_args() == (image, 1)
        run(0x0637E43F, STOCK, 0x4242, 1, OBJ)
        assert stored(0x0B422E18) == STOCK and bridge_args() == (0, 0)
        run(0x0637E43F, 0, 0x4242, 0, OBJ)
        assert stored(0x0B422E18) == 0 and bridge_args() == (0, 0)
        run(0x0637E43F, 0, 0x4242, 1, 0)
        assert stored(0x0B422E18) == 0 and bridge_args() == (image, 1)
    finally:
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: stock hit / not-ready / owner declines replay the stock store; an owner object is stored '
          'with every other register intact (both probes)')


# ----------------------------------------------------------------------------- differential

class Stock:
    """Execute the stock ``0851FE00`` from the ELF bytes under Unicorn."""

    FUNC, RET, STACK, TLS, ALLOC, EFF, DECL, BLOCK, OBJ, HEAP = (
        0x0851FE00, 0x77000000, 0x7F000000, 0x70010000, 0x72000000, 0x73000000, 0x74000000, 0x75000000,
        0x76000000, 0x78000000)
    PAGE = 0x1000

    def __init__(self):
        from unicorn import (UC_ARCH_X86, UC_HOOK_CODE, UC_HOOK_MEM_FETCH_UNMAPPED, UC_HOOK_MEM_READ_UNMAPPED,
                             UC_HOOK_MEM_WRITE_UNMAPPED, UC_MODE_64, Uc)
        from unicorn.x86_const import UC_CPU_X86_HASWELL
        self.uc = Uc(UC_ARCH_X86, UC_MODE_64)
        self.uc.ctl_set_cpu_model(UC_CPU_X86_HASWELL)
        self.file = ELF.open('rb')
        head = self.file.read(64)
        phoff, = struct.unpack_from('<Q', head, 0x20)
        step, n = struct.unpack_from('<HH', head, 0x36)
        self.file.seek(phoff)
        ph = self.file.read(step * n)
        self.segs = [struct.unpack_from('<IIQQQQQQ', ph, i * step) for i in range(n)]
        self.segs = [(va, fs, off) for t, _, off, va, _, fs, _, _ in self.segs if t == 1]
        self.mapped = set()
        uc = self.uc
        uc.hook_add(UC_HOOK_MEM_READ_UNMAPPED | UC_HOOK_MEM_WRITE_UNMAPPED | UC_HOOK_MEM_FETCH_UNMAPPED, self.fault)
        self.bump = self.HEAP
        uc.mem_map(self.HEAP, 0x4000000)
        uc.mem_map(self.STACK - 0x100000, 0x200000)
        uc.mem_map(self.TLS - 0x10000, 0x20000)
        for base, size in ((self.EFF, 0x2000), (self.DECL, 0x100000), (self.BLOCK, 0x100000), (self.OBJ, 0x1000),
                           (self.RET, 0x1000), (self.ALLOC, 0x1000), (self.ALLOC + 0x1000, 0x1000)):
            uc.mem_map(base, size)
        uc.mem_write(self.RET, b'\xf4')
        uc.mem_write(self.ALLOC, b'\xc3')
        # TLS: [fs:0] = fs, init flag, allocator object -> vtable -> hooked `ret`.
        uc.mem_write(self.TLS, struct.pack('<Q', self.TLS))
        uc.mem_write(self.TLS - 0xAD0, b'\x01')
        uc.mem_write(self.TLS - 0x140, struct.pack('<Q', self.ALLOC + 0x800))
        uc.mem_write(self.ALLOC + 0x800, struct.pack('<Q', self.ALLOC + 0x900))
        uc.mem_write(self.ALLOC + 0x900, struct.pack('<Q', self.ALLOC))
        uc.msr_write(0xC0000100, self.TLS)  # FS base
        self.hook(self.ALLOC, self.alloc)
        # Guest helpers replaced by `ret` stubs executed after the Python hook.
        self.stub(0x08F67830, self.memset)
        self.stub(0x08F67840, self.memcpy)
        self.stub(0x0299ADE0, self.semantic)
        self.ids = lambda cls, h: 0
        self.UC_HOOK_CODE = UC_HOOK_CODE

    def hook(self, address, fn):
        self.uc.hook_add(self.UC_HOOK_CODE if hasattr(self, 'UC_HOOK_CODE') else 4, lambda uc, a, s, u: fn(),
                         begin=address, end=address)

    def stub(self, address, fn):
        self.page(address)
        self.uc.mem_write(address, b'\xc3')
        self.hook(address, fn)

    def page(self, address):
        base = address & ~(self.PAGE - 1)
        if base in self.mapped:
            return
        self.uc.mem_map(base, self.PAGE)
        self.mapped.add(base)
        data = b''
        for va, fs, off in self.segs:
            if va <= base < va + fs:
                self.file.seek(off + base - va)
                data = self.file.read(min(self.PAGE, va + fs - base))
        if data:
            self.uc.mem_write(base, data)
        # The only VEX (non-BMI) instructions of the builder: vxorps / vmovups xmm -> SSE.
        for fix_va, old, new in ((0x0851FE22, 'c5f857c0', '900f57c0'), (0x0851FE3B, 'c5f81185c0ebffff', '900f1185c0ebffff')):
            if base <= fix_va < base + self.PAGE:
                n = len(old) // 2
                cur = bytes(self.uc.mem_read(fix_va, n))
                assert cur == bytes.fromhex(old), (hex(fix_va), cur.hex())
                self.uc.mem_write(fix_va, bytes.fromhex(new))

    def fault(self, uc, access, address, size, value, user):
        base = address & ~(self.PAGE - 1)
        if base in self.mapped:
            return False
        self.page(base)
        return True

    def reg(self, name):
        from unicorn.x86_const import UC_X86_REG_RAX  # noqa: F401
        import unicorn.x86_const as K
        return self.uc.reg_read(getattr(K, f'UC_X86_REG_{name.upper()}'))

    def setreg(self, name, value):
        import unicorn.x86_const as K
        self.uc.reg_write(getattr(K, f'UC_X86_REG_{name.upper()}'), value)

    def alloc(self):
        size, align = self.reg('rsi'), self.reg('rdx')
        self.bump = (self.bump + align - 1) & ~(align - 1)
        pointer, self.bump = self.bump, self.bump + max(size, 1)
        self.uc.mem_write(pointer, bytes(size))
        self.setreg('rax', pointer)

    def memset(self):
        dst, value, n = self.reg('rdi'), self.reg('rsi'), self.reg('rdx')
        self.uc.mem_write(dst, bytes([value & 0xFF]) * n)
        self.setreg('rax', dst)

    def memcpy(self):
        dst, src, n = self.reg('rdi'), self.reg('rsi'), self.reg('rdx')
        self.uc.mem_write(dst, bytes(self.uc.mem_read(src, n)))
        self.setreg('rax', dst)

    def semantic(self):
        self.setreg('rax', self.ids(self.reg('rsi') & 0xFFFFFFFF, self.reg('rdi') & 0xFFFFFFFF))

    def run(self, case, ids):
        uc = self.uc
        self.ids = ids
        self.bump = self.HEAP
        decl, block = bytes.fromhex(case['decl']), bytes.fromhex(case['block'])
        uc.mem_write(self.EFF, bytes(0x1000))
        uc.mem_write(self.EFF + 0xC88, struct.pack('<Q', self.DECL))
        uc.mem_write(self.EFF + 0xC70, struct.pack('<Q', self.BLOCK))
        uc.mem_write(self.EFF + 0xCFA, struct.pack('<H', case['passes']))
        uc.mem_write(self.EFF + 0xCFD, bytes([case['cfd']]))
        uc.mem_write(self.DECL, decl or b'\0\0')
        # Stock memory: rows, lists, then the first +C78 dword (the Rust test passes 0x12345678).
        uc.mem_write(self.BLOCK, block + struct.pack('<I', 0x12345678))
        uc.mem_write(self.OBJ, bytes(0x70))
        rsp = self.STACK - 0x1000
        uc.mem_write(rsp, struct.pack('<Q', self.RET))
        for name, value in (('rsp', rsp), ('rbp', 0), ('rdi', self.OBJ), ('rsi', self.EFF)):
            self.setreg(name, value)
        uc.emu_start(self.FUNC, self.RET)  # stops when the function returns
        obj = bytes(uc.mem_read(self.OBJ, 0x70))
        return obj

    def slot(self, obj, off, length):
        pointer = struct.unpack_from('<Q', obj, off)[0]
        if length == 0:
            return b'', pointer
        return bytes(self.uc.mem_read(pointer, length)), pointer


def diff(dump_path):
    cases = json.loads(dump_path.read_text(encoding='utf-8'))
    stock = Stock()

    def ids(cls, h):
        return 0 if h % 7 == 0 else ((cls << 12) | (h & 0xFFF)) & 0xFFFF

    sizes = lambda h: {  # noqa: E731
        0x08: h[1], 0x10: h[1], 0x18: h[0] * 2, 0x20: h[0] * 8, 0x28: h[0] * 2, 0x30: h[1] * 2, 0x38: h[2] * 2,
        0x40: h[3] * 4, 0x48: h[3] * 2, 0x50: h[4] * 16}
    checked = mismatched = 0
    for case in cases:
        obj = stock.run(case, ids)
        head = bytes.fromhex(case['head'])
        problems = []
        if obj[:8] != head:
            problems.append(f'head stock {obj[:8].hex()} rust {head.hex()}')
        passes = case['passes']
        out_len = struct.unpack_from('<H', obj, 0x6A)[0]
        if struct.unpack_from('<H', obj, 0x68)[0] != passes:
            problems.append('pass count')
        want = sizes(obj)
        want[0x58], want[0x60] = passes * 2, out_len
        for off, length in want.items():
            data, pointer = stock.slot(obj, off, length)
            if off == 0x20:  # stock stores pointers into the decl table: compare as record offsets
                data = b''.join(struct.pack('<Q', struct.unpack_from('<Q', data, i)[0] - stock.DECL)
                                for i in range(0, len(data), 8))
            rust = bytes.fromhex(case['slots'][str(off)])
            if data != rust:
                problems.append(f'slot {off:#x} stock {data.hex()[:80]} rust {rust.hex()[:80]}')
        checked += 1
        if problems:
            mismatched += 1
            print(case['name'], problems[:3])
    print(f'differential: {checked} FXDB effects, stock 0851FE00 (Unicorn) vs Rust layout: {mismatched} mismatches')
    assert checked == 912 and mismatched == 0


def run_cargo(extra_env=None):
    env = {**os.environ, 'CARGO_BUILD_JOBS': '2', 'CMAKE_BUILD_PARALLEL_LEVEL': '1', **(extra_env or {})}
    for package in ('sv-effects', 'skylinevice-arena-host'):
        subprocess.run(['cargo', 'test', '--locked', '--release', '-p', package,
                        '--target-dir', str(OUT), '--lib', 'startup_effect_params', '--',
                        '--test-threads=1', '--nocapture'], check=True, cwd=ROOT, env=env)


def scratch_attach():
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')

    def replace_one(before, after):
        nonlocal source
        assert source.count(before) == 1, before
        source = source.replace(before, after, 1)

    at = 'from installers.sched.attach_ps5_row180_tailB import'
    replace_one(at, 'from installers.effects.attach_ps5_effect_params import EXPORTS as EFFECT_PARAMS, install_effect_params\n' + at)
    names_end = ' + EFFECT_REGISTRY\n'
    replace_one(names_end, names_end.rstrip('\n') + ' + EFFECT_PARAMS\n')
    hook = '    install_effect_registry(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    replace_one(hook, hook + '    install_effect_params(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n')
    script = OUT / 'attach_scratch.py'
    script.write_text(source, encoding='utf-8')
    staged = OUT / 'retail-effparams.exe'
    staged.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', '-B', str(script), str(INPUT_ROOT / 'target/ps5-boot-current/retail.exe'), str(staged)],
                   cwd=ROOT, check=True, env={**os.environ, 'PYTHONPATH': str(ROOT / 'tools/title-startup')})
    for site, *_ in PROBES:
        (data,) = observations(staged, False, [(site, 7)])
        assert data[0] == 0xE9 and data[5:] == b'\x90\x90', data.hex()
    print('full integrated scratch attach: exit 0, both merge-point JMPs read back from the staged PE')


def rust_table():
    text = SRC.read_text(encoding='utf-8')
    assert 'skylinevice_effect_params_inline_lookup' in text and EXPORTS == (b'skylinevice_effect_params_inline_lookup',)
    for site, *_ in PROBES:
        assert f'0x{site >> 16:04X}_{site & 0xFFFF:04X}' in text, hex(site)
    print('Rust: export and both probe sites agree with the installer')


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--attach', action='store_true')
    p.add_argument('--cargo', action='store_true')
    p.add_argument('--diff', action='store_true')
    args = p.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    proof()
    rust_table()
    fixture()
    if args.cargo or args.diff:
        dump = OUT / 'params-dump.json'
        dump.unlink(missing_ok=True)
        run_cargo({'SKYLINEVICE_PARAMS_DUMP': str(dump)} if args.diff else None)
        if args.diff:
            diff(dump)
    if args.attach:
        scratch_attach()
