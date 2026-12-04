"""Reader choke byte preflight, CFG interior checks, and thunk disassembly.

  py -3.12 tools/title-startup/tests/prim/test_ps5_reader_chokes.py
  --gpu also runs the real Rust fixture on a Vulkan device (and requires both PEs).
  --require-staged-pe requires the historical menu-stage PE without running Vulkan.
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
import ctypes as C
import json
import mmap
from pathlib import Path
import re
import struct
import subprocess
import sys

import capstone

import installers.prim.attach_ps5_reader_chokes as mod
from tests.prim.test_ps5_f_table_roles import fde_range, functions
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
DEPS = ROOT / 'target/arena-host/release/deps'
OUT = ROOT / 'target/wk-reader-chokes'
STAGES = ('ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe')
U64, I32 = struct.Struct('<Q'), struct.Struct('<i')
PE = lambda va: va + 0x10000
CUT_COUNT = 111  # 15 original cuts + 96 READ-SLOT cuts
EXPORTS = tuple(b'skylinevice_reader_choke_' + name for name in (
    b'select', b'target', b'materialize', b'read', b'read_slot',
))
# r41-h1 guard_sites.json emitter entries, sized by the retail ELF unwind FDEs.
SLOT_FUNCS = {
    0x000115B0: 0x3016, 0x00014620: 0x3080, 0x0001F280: 0x3044,
    0x000500F0: 0x6139, 0x0006B7D0: 0x3056, 0x00071980: 0x30D0,
    0x00074A50: 0x3136, 0x0009B250: 0x13DAD, 0x000AF2A0: 0x5236,
    0x000B55E0: 0x34A6, 0x000F22A0: 0x9F6A, 0x001236D0: 0x3F99,
    0x001279C0: 0x1E7E, 0x0012B530: 0xB56F, 0x0014D220: 0x6532,
    0x002E2040: 0x644F, 0x00301320: 0x8437, 0x00B76890: 0x12D5,
    0x02E33470: 0x3D38, 0x085267F0: 0x2EF,
}
# Original enclosing functions (ELF VA, size) from the IDA function table.
FUNCS = {
    0x0006E830: 0x309d, 0x0008DF30: 0x25ec, 0x00129BB0: 0x1980,
    0x0026A900: 0x1918, 0x01989580: 0x3442, 0x000227E0: 0x2d222,
    **SLOT_FUNCS,
}


def owner(va):
    matches = [f for f, n in FUNCS.items() if f <= va < f + n]
    assert len(matches) == 1, f'{va:#x}: expected exactly one function, got {matches}'
    return matches[0]


def artifact_root():
    if (ROOT / '_decomp/ps5-retail/eboot.elf').is_file():
        return ROOT
    git_dir = subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'],
        cwd=ROOT, text=True,
    ).strip()
    return Path(git_dir).parent


def check_slot_inventory(elf):
    evidence = json.loads((ROOT / 'tools/census/r41_h1/guard_sites.json').read_text())
    expected = [(r['site'], r['bytes'], r['spill'], r['fn']) for r in evidence]
    assert len(expected) == len({row[0] for row in expected}) == 96
    assert sorted(mod.SLOT_READS) == sorted(expected)
    assert {row[3] for row in expected} == SLOT_FUNCS.keys() and len(SLOT_FUNCS) == 20
    for site, raw, _, emitter in expected:
        assert owner(site) == owner(site + len(raw) // 2 - 1) == emitter, hex(site)

    phoff = U64.unpack_from(elf, 0x20)[0]
    phsize, phnum = struct.unpack_from('<HH', elf, 0x36)
    (eh,) = [(va, off) for kind, _, off, va in (
        struct.unpack_from('<IIQQ', elf, phoff + phsize * i) for i in range(phnum)
    ) if kind == 0x6474E550]  # PT_GNU_EH_FRAME; retail has no section headers.
    starts, fdes, _, _ = functions(elf, eh)
    fde_by_start = dict(zip(starts, fdes))
    for start, size in SLOT_FUNCS.items():
        assert fde_range(elf, eh, fde_by_start[start]) == (start, size), hex(start)

    # The thunk supplies site and view; Rust maps site to emitter and formats the typed stop.
    # This is a source contract check, not execution of the host bridge.
    rust = (ROOT / 'crates/skylinevice-arena-host/src/prim/startup_reader_chokes.rs').read_text(encoding='utf-8')
    slots = rust.split('const SLOT_READ_SITES:', 1)[1].split('= [', 1)[1].split('];', 1)[0]
    pairs = re.findall(r'\((0x[\dA-Fa-f_]+),\s*(0x[\dA-Fa-f_]+)\)', slots)
    actual = [(int(site, 16), int(fn, 16)) for site, fn in pairs]
    assert sorted(actual) == sorted((site, fn) for site, _, _, fn in expected)
    read_slot = rust.split('unsafe fn read_slot(', 1)[1].split('\n}', 1)[0]
    assert 'SLOT_READ_SITES.iter().find(|s| s.0 == site)' in read_slot
    assert 'UnloweredRead { site, view, binding: binding.clone(), reason }' in read_slot
    assert re.search(r'bail!\("[^"\n]*emitter \{emitter:#010x\} site \{site:#010x\} view \{view:#x\}', read_slot)
    assert 'bridge("READ-SLOT", || unsafe { read_slot(image, site, view) })' in rust
    assert re.search(r'Ok\(Err\(error\)\) => \{\s*eprintln!\("SkylineVice reader choke '
                     r'\{name\} stop: \{error:#\}"\);\s*STOP\b', rust)


def check_slot_thunks(md, scene, base, patches, iat):
    md.detail = True
    by_site = {rva: (raw, addr, op) for rva, raw, addr, op in patches}
    ends = dict(zip((p[2] for p in patches), [p[2] for p in patches[1:]] + [base + len(scene)]))

    def ops(insns):
        return [(i.mnemonic, i.op_str) for i in insns]

    for site, raw, spill, _ in mod.SLOT_READS:
        actual, addr, opcode = by_site[PE(site)]
        assert (actual, opcode) == (raw, b'\xe9'), hex(site)
        code = scene[addr - base:ends[addr] - base]
        insns = list(md.disasm(code, addr))
        assert sum(i.size for i in insns) == len(code), hex(site)
        reg = {0x40: 'rax', 0x30: 'rdx', 0x18: 'r8'}[spill]
        assert ops(insns[:3]) == [('lea', 'rsp, [rsp - 0x80]'), ('pushfq', ''),
                                 ('cmp', f'qword ptr [{reg} + 0x18], 0')], hex(site)
        je, pop, lea, mov, load, resume, slow_pop, slow_lea = insns[3:11]
        assert ops([je]) == [('je', hex(slow_pop.address))], hex(site)
        restore = [('popfq', ''), ('lea', 'rsp, [rsp + 0x80]')]
        assert ops([pop, lea]) == ops([slow_pop, slow_lea]) == restore, hex(site)
        stock = bytes.fromhex(raw)
        assert mov.bytes + load.bytes == stock, hex(site)
        continuation = ('jmp', hex(PE(site) + len(stock)))
        assert ops([resume]) == [continuation], hex(site)

        (call_pos,) = [i for i, ins in enumerate(insns) if ins.mnemonic == 'call']
        spill_ptr, view_arg, site_arg, image_arg, _, call = insns[call_pos - 5:call_pos + 1]
        assert spill_ptr.address > slow_lea.address, hex(site)
        assert ops([spill_ptr, view_arg, site_arg]) == [
            ('mov', 'r11, qword ptr [rsp + 0x200]'),
            ('mov', f'rdx, qword ptr [r11 + {spill:#x}]'),
            ('mov', f'esi, {site:#x}'),
        ], hex(site)
        assert image_arg.bytes[:3] == b'\x48\x8d\x3d', hex(site)
        assert image_arg.address + image_arg.size + I32.unpack_from(image_arg.bytes, 3)[0] == 0, hex(site)
        assert call.bytes[:2] == b'\xff\x15', hex(site)
        assert call.address + call.size + I32.unpack_from(call.bytes, 2)[0] == iat(EXPORTS[-1]), hex(site)
        test, reject = insns[call_pos + 1:call_pos + 3]
        assert ops([test]) == [('test', 'eax, eax')] and reject.mnemonic == 'jne', hex(site)
        reject_pos = next(i for i, ins in enumerate(insns) if hex(ins.address) == reject.op_str)
        assert reject_pos > call_pos + 6, hex(site)
        assert [i.address for i in insns if any(i.group(group) for group in (
            capstone.CS_GRP_JUMP, capstone.CS_GRP_CALL, capstone.CS_GRP_RET,
        ))] == [je.address, resume.address, call.address, reject.address,
                insns[reject_pos - 1].address], hex(site)
        assert ops(insns[reject_pos - 1:reject_pos]) == [continuation], hex(site)
        assert insns[reject_pos - 3].bytes + insns[reject_pos - 2].bytes == stock, hex(site)
        assert code[insns[call_pos + 3].address - addr:insns[reject_pos - 3].address - addr] == \
            code[insns[reject_pos].address - addr:insns[-1].address - addr], hex(site)
        assert [i.address for i in insns if i.mnemonic == 'ud2'] == [insns[-1].address], hex(site)


def preflight(assets, require_staged_pe=False):
    elf_path = assets / '_decomp/ps5-retail/eboot.elf'
    assert mod.EXPORTS == EXPORTS
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        check_slot_inventory(elf)
        for va, raw in mod.WINDOWS + mod.ANCHORS:
            assert elf_bytes(elf, va, len(raw) // 2) == bytes.fromhex(raw), hex(va)
        # No direct branch/call may land strictly inside a patch window.
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        windows = [(va, va + len(raw) // 2) for va, raw in mod.WINDOWS]
        scanned = 0
        boundaries = {}
        for start, size in FUNCS.items():
            code = elf_bytes(elf, start, size)
            decoded = list(md.disasm(code, start))
            if start in SLOT_FUNCS:
                assert sum(i.size for i in decoded) == size, hex(start)
            # Keep the original instruction-boundary check for both ends of every window.
            boundaries[start] = {i.address for i in decoded}
            for ins in decoded:
                scanned += 1
                if ins.mnemonic.startswith(('j', 'loop')) or ins.mnemonic == 'call':
                    try:
                        target = int(ins.op_str, 16)
                    except ValueError:
                        continue
                    for lo, hi in windows:
                        assert not (lo < target < hi), f'{ins.address:#x} branches into window {lo:#x}'
        for lo, hi in windows:
            starts = boundaries[owner(lo)]
            assert lo in starts and hi in starts, f'window {lo:#x}..{hi:#x} not on instruction boundaries'
    print(f'ELF: {len(mod.WINDOWS)} windows + {len(mod.ANCHORS)} anchors match; '
          f'{scanned} instructions scanned, no branch into a window interior', flush=True)
    for stage in STAGES:
        path = assets / 'target' / stage / 'retail.exe'
        if stage != STAGES[0] and not require_staged_pe and not path.is_file():
            print(f'{stage}: not checked (optional staged PE absent)', flush=True)
            continue
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            scene, patches = bytearray(), []
            base = 0x20000000
            iat = lambda name: 0x30000000 + 8 * EXPORTS.index(name)
            n = mod.install_reader_chokes(scene, base, iat, lambda *p: patches.append(p), read)
            assert n == len(patches) == len(mod.WINDOWS) == CUT_COUNT, n
            assert [(rva, raw) for rva, raw, _, _ in patches] == [(PE(va), raw) for va, raw in mod.WINDOWS]
            check_slot_thunks(md, scene, base, patches, iat)
            for wrong, raw in mod.WINDOWS + mod.ANCHORS:
                def corrupt(r, k, wrong=wrong):
                    data = bytearray(read(r, k))
                    if r <= PE(wrong) < r + k:
                        data[PE(wrong) - r] ^= 0xff
                    return bytes(data)
                rec, frag = [], bytearray()
                try:
                    mod.install_reader_chokes(frag, 0x20000000, iat, lambda *p: rec.append(p), corrupt)
                except ValueError:
                    assert not rec and not frag
                else:
                    raise AssertionError(f'corrupt byte at {wrong:#x} admitted')
        print(f'{stage}: {CUT_COUNT} cuts, {len(EXPORTS)} exports, {len(scene)} thunk bytes; '
              f'{len(mod.SLOT_READS)} READ-SLOT thunks verified, every corrupted window/anchor refused',
              flush=True)


def build_dll():
    OUT.mkdir(parents=True, exist_ok=True)
    cmd = ['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
           '--cfg', 'reader_chokes_fixture', '--crate-name', 'reader_chokes_fixture',
           str(ROOT / 'crates/skylinevice-arena-host/tests/startup_reader_chokes_fixture.rs'),
           '--extern', f'ash={DEPS / "libash-1a73d902eb6b27d5.rlib"}',
           '--extern', f'anyhow={DEPS / "libanyhow-f75d33db06c286de.rlib"}',
           '-L', f'dependency={DEPS}', '--out-dir', str(OUT)]
    subprocess.run(cmd, check=True)
    return OUT / 'reader_chokes_fixture.dll'


def run_thunks(dll_path, assets):
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    k.GetProcAddress.argtypes = [C.c_void_p, C.c_char_p]
    k.GetProcAddress.restype = C.c_void_p
    dll = C.CDLL(str(dll_path))
    base = k.VirtualAlloc(None, 0x0A000000, 0x2000, 0x40)  # reserve
    assert base

    def commit(rva, size):
        assert k.VirtualAlloc(base + (rva & ~0xfff), ((rva & 0xfff) + size + 0xfff) & ~0xfff, 0x1000, 0x40)

    def put(rva, data):
        C.memmove(base + rva, bytes(data), len(data))

    def q(rva):
        return C.c_uint64.from_address(base + rva).value

    SCENE, IAT, DATA, CODE, LAND = 0x09A00000, 0x09B00000, 0x09C00000, 0x09D00000, 0x09E00000
    commit(IAT, 0x1000); commit(DATA, 0x40000); commit(CODE, 0x10000)
    commit(LAND, 0x1000)
    elf = (assets / '_decomp/ps5-retail/eboot.elf').read_bytes()
    for va, raw in mod.WINDOWS + mod.ANCHORS:
        commit(PE(va) - 16, 64)
        put(PE(va), elf_bytes(elf, va, len(raw) // 2))
    for va in (mod.SET_CX_INDIRECT, mod.MATERIALIZE_FN):
        commit(PE(va), 0x100)
    # IAT -> real sysv64 exports of the fixture DLL.
    handle = C.c_void_p(dll._handle)
    iat_slots = {}
    for i, name in enumerate(mod.EXPORTS):
        addr = k.GetProcAddress(handle, name)
        assert addr, name
        put(IAT + 8 * i, U64.pack(addr))
        iat_slots[name] = IAT + 8 * i
    scene = bytearray()

    def retarget(site, original, target, opcode):
        exp = bytes.fromhex(original)
        assert C.string_at(base + site, len(exp)) == exp, hex(site)
        put(site, (opcode + I32.pack(target - site - 5)).ljust(len(exp), b'\x90'))

    read = lambda r, n: C.string_at(base + r, n)
    assert mod.install_reader_chokes(scene, SCENE, lambda n: iat_slots[n], retarget, read) == CUT_COUNT
    assert SCENE + len(scene) <= IAT
    commit(SCENE, len(scene))
    put(SCENE, scene)

    # ---- stubs
    CELLS = DATA + 0x30000

    def rip_store(code, at, prefix, cell):
        # emit `prefix disp32` storing to CELLS cell; `at` = rva of this instruction
        end = at + len(code) + len(prefix) + 4
        code += prefix + I32.pack(cell - end)

    def stub(rva, stores, tail=b'\xc3', count_cell=None):
        code = bytearray()
        for prefix, cell in stores:
            rip_store(code, rva, bytes.fromhex(prefix), cell)
        if count_cell is not None:
            rip_store(code, rva, bytes.fromhex('48ff05'), count_cell)
        code += tail
        put(rva, code)

    # SetCxRegistersIndirect: rdi, rsi, rdx, count
    stub(PE(mod.SET_CX_INDIRECT), [('48893d', CELLS), ('488935', CELLS + 8), ('488915', CELLS + 16)],
         count_cell=CELLS + 24)
    # Materialize: rdi rsi rdx rcx r8 r9 [rsp+8], count
    mat = bytearray()
    m = PE(mod.MATERIALIZE_FN)
    for prefix, cell in (('48893d', 0x40), ('488935', 0x48), ('488915', 0x50), ('48890d', 0x58),
                         ('4c8905', 0x60), ('4c890d', 0x68)):
        rip_store(mat, m, bytes.fromhex(prefix), CELLS + cell)
    mat += bytes.fromhex('488b442408')
    rip_store(mat, m, bytes.fromhex('488905'), CELLS + 0x70)
    rip_store(mat, m, bytes.fromhex('48ff05'), CELLS + 0x78)
    mat += b'\xc3'
    put(m, mat)
    # SELECT stock body after the 8-byte prologue: record rdi, rsi, rdx, count; pop r14 r15 rbp; ret
    stub(PE(mod.SELECT) + 8, [('48893d', CELLS + 0x80), ('488935', CELLS + 0x88), ('488915', CELLS + 0x90)],
         tail=bytes.fromhex('415e415f5dc3'), count_cell=CELLS + 0x98)
    put(PE(mod.RT_COLOR_RESUME), b'\xc3')
    put(PE(mod.RT_DEPTH_RESUME), b'\xc3')
    for site, _ in mod.CLEAR_CALLS:
        put(PE(site) - 6, bytes.fromhex('4883ec084152'))  # sub rsp,8; push r10
        put(PE(site) + 5, bytes.fromhex('4883c410c3'))
    for site, raw, _ in mod.READS:
        put(PE(site) + 8, bytes.fromhex('c5fe7f01c5f877c3'))  # vmovdqu [rcx],ymm0; vzeroupper; ret
    put(LAND, bytes.fromhex('b8adde0000c3'))              # trap landing for call-entered sites
    put(LAND + 0x10, bytes.fromhex('4883c410b8adde0000c3'))  # landing for prefix-entered clears

    traps = []
    landing = [LAND]
    veh_t = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_size_t))

    @veh_t
    def veh(info):
        rec, ctx = info[0], info[1]
        if C.c_uint32.from_address(rec).value != 0xc000001d:
            return 0
        rip = C.c_uint64.from_address(ctx + 0xf8)
        if not (base + SCENE <= rip.value < base + SCENE + len(scene)):
            return 0
        traps.append(rip.value - base)
        rip.value = base + landing[0]
        return -1

    def call(entry_rva, regs, rbp_dcb=None):
        code = bytearray.fromhex('535556574154415541564157' + '4881ec58010000' + '488dac2450010000')
        if rbp_dcb is not None:
            code += bytes.fromhex('48b8') + U64.pack(rbp_dcb) + bytes.fromhex('4889442410')
        ops = {'rax': '48b8', 'rcx': '48b9', 'rdx': '48ba', 'rbx': '48bb', 'rsi': '48be', 'rdi': '48bf',
               'r8': '49b8', 'r9': '49b9', 'r10': '49ba', 'r14': '49be', 'r15': '49bf'}
        for reg, value in regs.items():
            code += bytes.fromhex(ops[reg]) + U64.pack(value)
        at = CODE + len(code)
        code += b'\xe8' + I32.pack(entry_rva - (at + 5))
        code += bytes.fromhex('4881c458010000415f415e415d415c5f5e5d5bc3')
        put(CODE, code)
        return C.CFUNCTYPE(C.c_uint64)(base + CODE)()

    img = base
    D = lambda off: base + DATA + off
    # records
    STOCK_VIEW, NATIVE_BUF, NULL_VIEW, TOKEN_VIEW = D(0x1000), D(0x2000), D(0x3000), D(0x4000)
    COLOR_A, COLOR_B, DEPTH_D, STOCK_RT, SAMPLED = D(0x5000), D(0x6000), D(0x7000), D(0x8000), D(0x9000)
    DESC, TOKEN, REGS = D(0xA000), D(0xB000), D(0xC000)
    CTX = DATA + 0x10000
    pattern = bytes(range(0x40, 0x60))
    put(DESC - base, pattern)
    put(TOKEN - base, struct.pack('<I', 0x31465854))
    put(REGS - base, b'\x11' * 0x100)
    for rec in (STOCK_VIEW, NATIVE_BUF):
        put(rec - base + 0x18, U64.pack(DESC))
    put(TOKEN_VIEW - base + 0x18, U64.pack(TOKEN))
    put(STOCK_RT - base + 0x20, b'\x22' * 0x80)
    results = []

    def check(name, cond):
        results.append((name, bool(cond)))
        print(('ok   ' if cond else 'FAIL ') + name, flush=True)

    handle_veh = k.AddVectoredExceptionHandler(1, veh)
    try:
        name = C.create_string_buffer(64)
        assert dll.fixture_setup(name, 64) == 0
        print(f'Vulkan device: {name.value.decode()}', flush=True)
        dll.fixture_add_native.restype = C.c_int64
        dll.fixture_add_native.argtypes = [C.c_size_t, C.c_size_t, C.c_uint32, C.c_size_t]
        dll.fixture_read_texel.argtypes = [C.c_size_t, C.POINTER(C.c_float)]
        dll.fixture_read_depth.argtypes = [C.c_size_t, C.POINTER(C.c_float)]
        dll.fixture_paint.argtypes = [C.c_size_t, C.c_float]
        dll.fixture_render_scope.argtypes = [C.c_size_t, C.c_size_t, C.POINTER(C.c_uint32)]
        dll.fixture_probe.argtypes = [C.c_size_t, C.c_size_t]
        dll.fixture_unlowered.argtypes = [C.c_size_t]
        a = dll.fixture_add_native(img, COLOR_A, 0, 0)
        d = dll.fixture_add_native(img, DEPTH_D, 1, 0)
        b = dll.fixture_add_native(img, COLOR_B, 2, 0)
        dll.fixture_add_native(img, NATIVE_BUF, 3, 0)
        dll.fixture_add_native(img, SAMPLED, 4, a)
        assert min(a, d, b) >= 0
        check('resolve_binding: native storage range offset/range/shader offset', dll.fixture_probe(img, NATIVE_BUF) == 1)

        # ---- READ guards
        for site, raw, spill in mod.READS:
            reg = 'rax' if spill == 0x40 else 'rdx'
            n = 16 if raw[10:12] == 'fa' else 32
            out = D(0xD000)
            put(out - base, b'\0' * 32)
            traps.clear(); landing[0] = LAND
            r = call(PE(site), {reg: STOCK_VIEW, 'rcx': out})
            check(f'READ {site:08X} stock replays {n}-byte copy',
                  not traps and C.string_at(out, n) == pattern[:n])
            for view, what in ((NATIVE_BUF, 'native'), (NULL_VIEW, 'null +18'), (TOKEN_VIEW, 'orphan TXF1')):
                traps.clear()
                r = call(PE(site), {reg: view, 'rcx': out})
                check(f'READ {site:08X} {what} -> focused UD2', r == 0xdead and len(traps) == 1)
        check('READ unlowered bindings recorded (3 per site)', dll.fixture_unlowered(img) == 30)

        # ---- RT-EMIT
        cells = lambda *offs: [C.c_uint64.from_address(base + CELLS + o).value for o in offs]
        DCB = D(0xE000)
        before = cells(24)[0]
        traps.clear()
        call(PE(mod.RT_COLOR), {'r14': STOCK_RT, 'r15': 0xA0, 'rbx': 1, 'r9': base + CTX}, rbp_dcb=DCB)
        check('RT colour stock packs exact (dcb, view+20+80*slot, 0x10)',
              not traps and cells(0, 8, 16, 24) == [DCB, STOCK_RT + 0xA0, 0x10, before + 1])
        call(PE(mod.RT_COLOR), {'r14': COLOR_A, 'r15': 0x20, 'rbx': 0, 'r9': base + CTX}, rbp_dcb=DCB)
        check('RT colour native skips the CX pack', not traps and cells(24)[0] == before + 1)
        call(PE(mod.RT_DEPTH), {'rbx': DEPTH_D, 'r9': base + CTX}, rbp_dcb=DCB)
        check('RT depth native skips the CX pack', not traps and cells(24)[0] == before + 1)
        call(PE(mod.RT_DEPTH), {'rbx': STOCK_RT, 'r9': base + CTX}, rbp_dcb=DCB)
        check('RT depth stock packs exact (dcb, view+20, 0x11)',
              not traps and cells(0, 8, 16, 24) == [DCB, STOCK_RT + 0x20, 0x11, before + 2])
        r = call(PE(mod.RT_COLOR), {'r14': DEPTH_D, 'r15': 0x20, 'rbx': 0, 'r9': base + CTX}, rbp_dcb=DCB)
        check('RT depth record in colour slot -> focused UD2', r == 0xdead and len(traps) == 1)

        # ---- SELECT
        ctx = base + CTX
        put(CTX + 0x124D0, U64.pack(COLOR_A) + U64.pack(STOCK_RT))
        put(CTX + 0x12510, U64.pack(DEPTH_D))
        put(CTX + 0x1251C, struct.pack('<I', 2))
        traps.clear()
        r = call(PE(mod.SELECT), {'rdi': ctx, 'rsi': 3, 'rdx': 1})
        check('SELECT native without an active recording -> focused UD2', r == 0xdead and len(traps) == 1)
        sel_count = cells(0x98)[0]
        assert dll.fixture_begin() == 0
        traps.clear()
        call(PE(mod.SELECT), {'rdi': ctx, 'rsi': 3, 'rdx': 1})
        check('SELECT continues the stock body with exact (ctx, mask, flag)',
              not traps and cells(0x80, 0x88, 0x90, 0x98) == [ctx, 3, 1, sel_count + 1])
        assert dll.fixture_submit() == 0
        texel, depth = (C.c_float * 4)(), (C.c_float * 1)()
        assert dll.fixture_read_texel(a, texel) == 0 and dll.fixture_read_depth(d, depth) == 0
        check(f'RTX: colour creation clear recorded {list(texel)}', list(texel) == [0.25, 0.5, 0.75, 1.0])
        check(f'RTX: depth creation clear recorded {depth[0]}', depth[0] == 1.0)
        assert dll.fixture_paint(a, 0.125) == 0
        assert dll.fixture_begin() == 0
        call(PE(mod.SELECT), {'rdi': ctx, 'rsi': 3, 'rdx': 1})
        assert dll.fixture_submit() == 0
        dll.fixture_read_texel(a, texel)
        check('RTX: second selection keeps contents (no re-clear)', list(texel) == [0.125] * 4)
        # Stock-only selection needs no recording.
        put(CTX + 0x124D0, U64.pack(STOCK_RT) + U64.pack(0))
        traps.clear()
        call(PE(mod.SELECT), {'rdi': ctx, 'rsi': 1, 'rdx': 0})
        check('SELECT stock-only passes without recording', not traps)
        # Render scope over live targets: mixed refused, native accepted.
        width = C.c_uint32()
        put(CTX + 0x124D0, U64.pack(COLOR_A) + U64.pack(STOCK_RT))
        assert dll.fixture_begin() == 0
        check('begin_rendering refuses a mixed stock/native pass', dll.fixture_render_scope(img, ctx, C.byref(width)) == 1)
        put(CTX + 0x124D0, U64.pack(COLOR_A) + U64.pack(COLOR_B))
        check('begin_rendering over native colour x2 + depth (first-use discard of B)',
              dll.fixture_render_scope(img, ctx, C.byref(width)) == 0 and width.value == 64)
        assert dll.fixture_submit() == 0
        dll.fixture_read_texel(a, texel)
        check('RTX: LOAD/STORE scope preserved colour A', list(texel) == [0.125] * 4)

        # ---- MATERIALIZE
        mcount = cells(0x78)[0]
        landing[0] = LAND + 0x10
        traps.clear()
        call(PE(mod.CLEAR_CALLS[0][0]) - 6, {'rdi': DCB, 'rsi': STOCK_RT + 0x20, 'rdx': 4, 'rcx': 1,
                                              'r8': 2, 'r9': 3, 'r10': 7})
        check('MATERIALIZE 01989C88 stock: exact regs and stack arg',
              not traps and cells(0x40, 0x48, 0x50, 0x58, 0x60, 0x68, 0x70, 0x78)
              == [DCB, STOCK_RT + 0x20, 4, 1, 2, 3, 7, mcount + 1])
        r = call(PE(mod.CLEAR_CALLS[0][0]) - 6, {'rdi': DCB, 'rsi': COLOR_A + 0x20, 'r10': 7})
        check('MATERIALIZE native view -> focused UD2', r == 0xdead and len(traps) == 1)
        put(REGS - base, U64.pack(TOKEN))
        traps.clear()
        r = call(PE(mod.CLEAR_CALLS[1][0]) - 6, {'rdi': DCB, 'rsi': REGS, 'r10': 9})
        check('deferred clear with TXF1 body -> focused UD2', r == 0xdead and len(traps) == 1)
        put(REGS - base, b'\x11' * 8)
        traps.clear()
        call(PE(mod.CLEAR_CALLS[1][0]) - 6, {'rdi': DCB, 'rsi': REGS, 'r10': 9})
        check('deferred clear stock: exact args', not traps and cells(0x48, 0x70, 0x78) == [REGS, 9, mcount + 2])
    finally:
        k.RemoveVectoredExceptionHandler(handle_veh)
    failed = [n for n, ok in results if not ok]
    print(f'{len(results) - len(failed)}/{len(results)} thunk/device checks passed')
    return not failed


def main():
    ap = argparse.ArgumentParser()
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument('--no-gpu', action='store_true', help='run static preflight only (the default)')
    mode.add_argument('--gpu', action='store_true', help='also run the Vulkan device fixture')
    ap.add_argument('--require-staged-pe', action='store_true')
    args = ap.parse_args()
    assets = artifact_root()
    preflight(assets, require_staged_pe=args.require_staged_pe or args.gpu)
    if not args.gpu:
        return 0
    ok = run_thunks(build_dll(), assets)
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main())
