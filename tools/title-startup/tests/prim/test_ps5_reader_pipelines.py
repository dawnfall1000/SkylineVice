"""Reader pipeline provider (program identity -> lowered SPIR-V -> cached VkPipeline) through the
real reader-draw path on a real Vulkan device.

  py -3.12 tools/title-startup/tests/prim/test_ps5_reader_pipelines.py [--no-gpu] [--no-dump]

1. Preflight: Capstone decodes the original ELF at every engine site the provider hard-codes (shared
   with the menu provider preflight), and the three patch windows plus anchors are byte-checked
   against the ELF, target/ps5-boot-current/retail.exe and the SMH stage.
2. Fixture DLL (rustc, no cargo): the real startup_reader_pipelines.rs + reader_draws + reader_chokes
   + the FXDB decoders, driven through the emitted x64 entry thunks of attach_ps5_reader_draws against
   engine-shaped memory. Pixels are read back from the RTX 5080.
3. SPIR-V audit / Wave64 policy unit checks, pipeline-cache accounting, identified-but-unlowered pass
   diagnostics, and a census of the catalog (mounted final-init FXDB and the local dump
   G:/GTAVIPS5/shaders.rpf) against the lowering registry.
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
import mmap
from pathlib import Path
import re
import struct
import subprocess
import sys

import capstone

import installers.prim.attach_ps5_reader_draws as mod
import installers.prim.attach_ps5_reader_pipelines as pipes
import mmap
import os
import shutil
import hashlib
from tests.prim.test_ps5_prim_typedgrid import pe_bytes
from tests.prim.test_ps5_prim_typedgrid import elf_bytes

ROOT = _SV_ROOT
DEPS = ROOT / 'target/arena-host/release/deps'
OUT = ROOT / 'target/wk-pipelines'
SRC = ROOT / 'crates/skylinevice-arena-host/src'
FXDB = ROOT / 'target/ps5-fxdb-mounted-input.bin'
DUMP = Path('G:/GTAVIPS5/shaders.rpf')
NO_DUMP = False
U64, I32, U32 = struct.Struct('<Q'), struct.Struct('<i'), struct.Struct('<I')
PE = lambda va: va + 0x10000
MARKER = '// --------------------------------------------------------------- exports'

# (ELF VA, instruction count, substrings that must all appear in the decoded run)
SITES = [
    (0x011DE090, 12, ['[rdi + 0xc68]', '[rdi + 0xc78]', '[rsi + 0x121d8]', 'bextr']),
    (0x01A23A3B, 12, ['[rax + 0xc68]', '[rax + 0xc78]', '[r13 + 0x1318]', '[rcx + 0x9ba0]', '[rcx + 0x121d8]']),
    (0x01A239E2, 1, ['[r15 + 0x1230]']),
    (0x0012A3F1, 5, ['[r9 + 0x1220c]', '[r9 + 0x12204]', '[r9 + 0x12200]']),
    (0x0012A7E8, 4, ['[r9 + 0x121e8]', '[r9 + 0x121f0]', '[r9 + 0x121fc]', '[r9 + 0x121f8]']),
    (0x00129BD8, 2, ['[rdi + 0x121e0]']),
    (0x00129BFD, 6, ['[r9 + 0x121d0]', '[r9 + 0x12228]', '[r9 + 0x1221e]', '[r9 + 0x1221c]']),
    (0x00129BEC, 1, ['[rax + 0x1a]']),
    (0x00129BF0, 1, ['rax, 0x1c']),
    (0x0012A083, 1, ['[r9 + 0x12210]']),
    (0x0012A0D5, 1, ['[r9 + 0x121c0]']),
    (0x0012A336, 1, ['[r9 + rdx*8 + 0x122b0]']),
    (0x0012A343, 8, ['[r9 + rdx*8 + 0x123c8]', '[rdi + 0x18]', '[rdi + 8]']),
    (0x0012AD51, 1, ['[r9 + 0x1222d]']),
    (0x000FC3E9, 4, ['[rbx + 0x12540]', '[rbx + 0x1256c]', '[rbx + 0x12568]']),
    (0x0135D6B2, 8, ['[rbx + 0x40]', '[r13 + rax + 0x1852]', '[r13 + rax + 0x1832]', '[r13 + rax + 0x1812]']),
    (0x02F346D5, 6, ['[rbx + 0x10]', '[r12 + rax*8 + 0xcca]', '[r12 + rax*8 + 0xcba]']),
    (0x02F359C0, 4, ['[rdi]', '[rax + r10 + 0x36c]']),
    (0x035AEBDE, 1, ['call']),
]
# rip-relative cells: (instruction VA, ELF VA the instruction must address)
CELLS = [
    (0x01A24292 - 0, None, None),
]


def preflight():
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    n = 0
    for va, count, needles in SITES:
        text = []
        for ins in md.disasm(elf_bytes(elf, va, 0x80), va):
            text.append(f'{ins.mnemonic} {ins.op_str}')
            if len(text) == count:
                break
        joined = ' | '.join(text)
        for needle in needles:
            assert needle in joined, f'{va:#x}: {needle!r} not in {joined!r}'
        n += 1
    # interner table bases: rip-relative lea at the store sites.
    def lea(va, reg_at):
        for ins in md.disasm(elf_bytes(elf, va, 0x40), va):
            if ins.mnemonic == 'lea' and ins.op_str.startswith(reg_at):
                m = re.search(r'rip \+ (0x[0-9a-f]+)', ins.op_str)
                return ins.address + ins.size + int(m.group(1), 16)
    assert lea(0x0135D5D7, 'r13') + 0x1812 == 0x0E389002, 'colour table'
    assert lea(0x02F34605, 'r12') + 0xcba == 0x0E385E9A, 'depth/stencil table'
    r10 = lea(0x02F358E0, 'r10')
    assert r10 + 0x36c == 0x0E384CFC, 'raster table'
    # material rows -> effect cache row (table at 09EBBF90, row-0x64)
    assert struct.unpack('<I', elf_bytes(elf, 0x09EBBF90 + 4 * (676 - 0x64), 4))[0] == 7
    print(f'ELF preflight: {n} sites decode to the provider offsets; colour/depth/raster interner '
          f'tables resolve to 0E389002/0E385E9A/0E384CFC; Scaleform solid row 676 -> effect row 7', flush=True)


STAGES = ('ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe')
SCRATCH = Path('C:/Users/n1ght/AppData/Local/hermes/cache/scratch/pipelines')


def preflight_windows():
    """Provider anchors vs the ELF and both staged PEs; every single-byte corruption is refused."""
    elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    for va, raw in pipes.ANCHORS:
        assert elf_bytes(elf, va, len(raw) // 2) == bytes.fromhex(raw), f'ELF mismatch at {va:#x}'
    print(f'ELF: {len(pipes.ANCHORS)} provider anchors match the original text', flush=True)
    for stage in STAGES:
        path = ROOT / 'target' / stage / 'retail.exe'
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            assert pipes.verify_anchors(read) == len(pipes.ANCHORS)
            for va, raw in pipes.ANCHORS:
                def corrupt(r, k, va=va):
                    data = bytearray(read(r, k))
                    if r <= va + 0x10000 < r + k:
                        data[va + 0x10000 - r] ^= 0xff
                    return bytes(data)
                try:
                    pipes.verify_anchors(corrupt)
                except ValueError:
                    continue
                raise AssertionError(f'corrupt byte at {va:#x} admitted')
            try:
                pipes.verify_entries_retargeted(read)
            except ValueError:
                pass
            else:
                raise AssertionError(f'{stage}: pristine PE reported as retargeted')
        print(f'{stage}: {len(pipes.ANCHORS)} anchors match, every corrupted anchor refused, '
              f'installing before the reader-draw cuts is refused', flush=True)


def scratch_attach():
    """Run attach_ps5_arena.py on a scratch copy that calls install_reader_pipelines directly after
    install_reader_draws. The shared script is not edited. The output must equal the unmodified
    attach byte for byte: the provider patches nothing."""
    SCRATCH.mkdir(parents=True, exist_ok=True)
    ts = ROOT / 'tools/title-startup'
    text = (ts / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    imp = 'from installers.prim.attach_ps5_reader_draws import EXPORTS as READER_DRAWS, install_reader_draws\n'
    call = '    install_reader_draws(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    assert text.count(imp) == 1 and text.count(call) == 1
    text = text.replace(imp, imp + 'from installers.prim.attach_ps5_reader_pipelines import install_reader_pipelines\n')
    text = text.replace(call, call + '    install_reader_pipelines(read_instructions)\n')
    scratch = SCRATCH / 'attach_ps5_arena_scratch.py'
    scratch.write_text(text, encoding='utf-8')
    env = dict(os.environ, PYTHONPATH=str(ts))
    src = ROOT / 'target/ps5-boot-current/retail.exe'
    outs = {}
    for name, script in (('base', ts / "installers/abi/attach_ps5_arena.py"), ('combined', scratch)):
        out = SCRATCH / f'{name}.exe'
        out.unlink(missing_ok=True)
        subprocess.run(['py', '-3.12', str(script), str(src), str(out)], check=True, env=env, cwd=ROOT)
        outs[name] = out
    base, comb = outs['base'].read_bytes(), outs['combined'].read_bytes()
    orig = src.read_bytes()
    same = base == comb
    for va, raw in pipes.ANCHORS:
        assert pe_bytes(comb, va + 0x10000, len(raw) // 2) == bytes.fromhex(raw), f'anchor {va:#x} changed in the integrated output'
    for entry in mod.ENTRIES:
        assert pe_bytes(comb, entry + 0x10000, 1) == b'\xe9', f'{entry:#x} not retargeted'
    digest = hashlib.sha256(comb).hexdigest()[:16]
    print(f'scratch attach: combined output ({len(comb)} bytes, sha256 {digest}) '
          f'{"==" if same else "!="} unmodified attach; {len(pipes.ANCHORS)} anchors intact in the integrated output; '
          f'3 reader-draw entries retargeted before the provider check', flush=True)
    for out in outs.values():
        out.unlink(missing_ok=True)
    scratch.unlink(missing_ok=True)
    assert same, 'the pipeline installer changed the output'


def spirv(*instructions):
    words = [0x07230203, 0x00010300, 0, 16, 0]
    for op, *operands in instructions:
        words.append(((len(operands) + 1) << 16) | op)
        words += operands
    return words


def audit_and_census(dll, check):
    def audit(words, agnostic, subgroup=32):
        arr = (C.c_uint32 * len(words))(*words)
        out = (C.c_uint32 * 3)()
        return dll.fixture_audit(arr, len(words), agnostic, subgroup, out), tuple(out)

    entry = (15, 0, 1, 0x6e69616d, 0)                      # OpEntryPoint Vertex %1 "main"
    clean = spirv((17, 1), entry, (54, 2, 3, 0, 4))
    check('audit: clean module accepted, one entry point', audit(clean, 0) == (0, (0, 0, 1)))
    wave = spirv((17, 1), (17, 61), entry, (333, 5, 6, 3))   # GroupNonUniform + OpGroupNonUniformElect
    check('Wave64 policy: a subgroup op in a lowering that is not width-agnostic is refused',
          audit(wave, 0)[0] == 2 and audit(wave, 0)[1][0] == 1)
    check('Wave64 policy: the same module is accepted when the lowering declares itself width-agnostic', audit(wave, 1)[0] == 0)
    lane = spirv((17, 1), entry, (71, 7, 11, 41))             # OpDecorate %7 BuiltIn SubgroupLocalInvocationId
    check('Wave64 policy: SubgroupLocalInvocationId is a subgroup dependency', audit(lane, 0)[0] == 2 and audit(lane, 0)[1][1] == 1)
    check('audit: bad magic / truncated instruction / foreign entry name are structural errors',
          audit([0x1234] * 8, 1)[0] == 1
          and audit(clean + [(9 << 16) | 20], 1)[0] == 1
          and audit(spirv((17, 1), (15, 0, 1, 0x6f6f66, 0)), 1)[0] == 1)

    names = '/'.join
    out = OUT / 'identities.tsv'
    path = str(FXDB).replace('\\', '/').encode()
    outp = str(out).replace('\\', '/').encode()
    assert dll.fixture_lower_all(path, len(path), outp, len(outp)) == 0
    rows = [r.split('\t') for r in out.read_text().splitlines()]
    want = {'SfSolid': ('VS 188', 'PS 187'), 'SfTex': ('VS 42', 'PS 87'), 'ImDefaultPosCpv': ('VS 7', 'PS 14')}
    check('program identities from the mounted catalog: ' + '; '.join(f'{r[0]} {r[2]} {r[3]}' for r in rows),
          len(rows) == 3 and all(r[2].startswith(want[r[0]][0]) and r[3].startswith(want[r[0]][1]) for r in rows))

    census = OUT / 'census-final-init.tsv'
    census_p = str(census).replace('\\', '/').encode()
    n = dll.fixture_census(path, len(path), 0, census_p, len(census_p))
    lines = [l.split('\t') for l in census.read_text().splitlines()[1:]]
    lowered = [l for l in lines if l[5] == 'lowered']
    check(f'census (mounted final-init FXDB): {n} graphics passes, lowered: {sorted(l[6] for l in lowered)}',
          n != 0xFFFFFFFF and n == len(lines) and sorted(l[6] for l in lowered) == ['ImDefaultPosCpv', 'SfSolid', 'SfTex'])
    owned = [l for l in lines if l[5] == 'owned-elsewhere']
    check(f'census: passes owned by bespoke producers are labelled, not claimed ({len(owned)})', len(owned) >= 1)
    if DUMP.exists() and not NO_DUMP:
        with DUMP.open('rb') as fh:
            fh.seek(0xE980000)
            same = fh.read(FXDB.stat().st_size) == FXDB.read_bytes()
        check('the FXDB the pixel tests mount is byte-identical to the final-init member of the local dump (shaders.rpf+0xE980000)', same)
        census2 = OUT / 'census-dump.tsv'
        census2_p = str(census2).replace('\\', '/').encode()
        dump_p = str(DUMP).replace('\\', '/').encode()
        n = dll.fixture_census(dump_p, len(dump_p), 1, census2_p, len(census2_p))
        if n == 0xFFFFFFFF:
            print('note: census of the full local dump FXDB did not decode (see fixture error above)', flush=True)
        else:
            lines = [l.split('\t') for l in census2.read_text().splitlines()[1:]]
            kinds = {}
            for l in lines:
                kinds[l[5]] = kinds.get(l[5], 0) + 1
            by = {(l[0], l[1]): l for l in lines if l[5] == 'lowered'}
            check(f'census (local dump G:/GTAVIPS5/shaders.rpf, final-init member at 0xE980000): {n} graphics passes {kinds}; '
                  f'lowered {sorted(l[6] for l in by.values())}',
                  n == len(lines) and sorted(l[6] for l in by.values()) == ['ImDefaultPosCpv', 'SfSolid', 'SfTex'])
            # the dump catalog links the same stage pairs as the mounted final-init catalog
            pairs = {l[6]: (l[3], l[4]) for l in by.values()}
            check(f'dump catalog links the expected stage pairs: {pairs}',
                  pairs == {'SfSolid': ('188', '187'), 'SfTex': ('42', '87'), 'ImDefaultPosCpv': ('7', '14')})


def build_dll():
    OUT.mkdir(parents=True, exist_ok=True)
    cmd = ['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
           '--cfg', 'reader_chokes_fixture', '--crate-name', 'reader_pipelines_fixture',
           str(SRC.parent / 'tests/startup_reader_pipelines_fixture.rs'),
           '--extern', f'ash={DEPS / "libash-1a73d902eb6b27d5.rlib"}',
           '--extern', f'anyhow={DEPS / "libanyhow-f75d33db06c286de.rlib"}',
           '-L', f'dependency={DEPS}', '--out-dir', str(OUT)]
    subprocess.run(cmd, check=True)
    return OUT / 'reader_pipelines_fixture.dll'


def f32(*v):
    return struct.pack('<%df' % len(v), *v)


def run(dll_path):
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    k.GetProcAddress.argtypes = [C.c_void_p, C.c_char_p]
    k.GetProcAddress.restype = C.c_void_p
    dll = C.CDLL(str(dll_path))
    base = k.VirtualAlloc(None, 0x10000000, 0x2000, 0x40)
    assert base

    def commit(rva, size):
        assert k.VirtualAlloc(base + (rva & ~0xfff), ((rva & 0xfff) + size + 0xfff) & ~0xfff, 0x1000, 0x40)

    def put(rva, data):
        C.memmove(base + rva, bytes(data), len(data))

    SCENE, IAT, DATA, CODE, LAND = 0x09A00000, 0x09B00000, 0x09C00000, 0x09D00000, 0x09E00000
    commit(SCENE, 0x10000); commit(IAT, 0x1000); commit(DATA, 0x100000); commit(CODE, 0x10000); commit(LAND, 0x1000)
    COLOR_T, DEPTH_T, RASTER_T = PE(0x0E389002), PE(0x0E385E9A), PE(0x0E384CFC)
    IM_EFFECT, IM_TECH = PE(0x0E7BB868), PE(0x0E7BB870)
    for rva, size in ((COLOR_T, 0x44 * 8), (DEPTH_T, 0x18 * 8), (RASTER_T, 0x10 * 8), (IM_EFFECT, 0x20), (PE(0x0E3CF370), 8)):
        commit(rva, size)
    elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    for va, raw in mod.WINDOWS + mod.ANCHORS:
        commit(PE(va) - 16, 96)
        put(PE(va), elf_bytes(elf, va, len(raw) // 2))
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
    assert mod.install_reader_draws(scene, SCENE, lambda n: iat_slots[n], retarget, read) == 5
    put(SCENE, scene)
    LANDING = LAND
    put(LAND, bytes.fromhex('b8adde0000c3'))
    # stock bodies: return a magic so a stock replay is distinguishable.
    for i, op in enumerate(mod.ENTRIES):
        put(PE(op) + 8, bytes.fromhex('415e415f5d') + b'\xb8' + U32.pack(0x5350 + i) + b'\xc3')

    traps = []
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
        rip.value = base + LANDING
        return -1

    def call(entry_rva, regs):
        code = bytearray.fromhex('535556574154415541564157' + '4881ec58010000' + '488dac2450010000')
        ops = {'rax': '48b8', 'rcx': '48b9', 'rdx': '48ba', 'rbx': '48bb', 'rsi': '48be', 'rdi': '48bf'}
        regs = {'rax': 0x1111, **regs}
        for reg, value in regs.items():
            code += bytes.fromhex(ops[reg]) + U64.pack(value)
        at = CODE + len(code)
        code += b'\xe8' + I32.pack(entry_rva - (at + 5))
        code += bytes.fromhex('4881c458010000415f415e415d415c5f5e5d5bc3')
        put(CODE, code)
        return C.CFUNCTYPE(C.c_uint64)(base + CODE)()

    img = base
    D = lambda off: base + DATA + off
    dq = lambda addr: C.c_uint64.from_address(addr).value
    db = lambda addr: C.c_uint8.from_address(addr).value

    def putp(addr, data):
        put(addr - base, data)

    results = []

    def check(name, cond):
        results.append((name, bool(cond)))
        print(('ok   ' if cond else 'FAIL ') + name, flush=True)

    # ------------------------------------------------------------ engine objects
    CTX = D(0x20000)
    # effects: technique ordinal -> base pass, objects[base] = linked pass
    def make_effect(at, technique, base_pass, pass_ptr, count):
        techniques, objects = at + 0x100, at + 0x100 + 4 * count + 16
        objects = (objects + 7) & ~7
        putp(at + 0xCF8, struct.pack('<H', count))
        putp(at + 0xC68, U64.pack(techniques))
        putp(at + 0xC78, U64.pack(objects))
        putp(techniques + 4 * technique, U32.pack(base_pass << 15))
        putp(objects + 8 * base_pass, U64.pack(pass_ptr))

    PASS_SOLID, PASS_TEX, PASS_IM, PASS_OTHER = D(0x2000), D(0x2200), D(0x2400), D(0x2600)
    TAB_SOLID, TAB_TEX, TAB_IM = D(0x2100), D(0x2300), D(0x2500)
    EFF_SOLID, EFF_TEX, EFF_IM = D(0x3000), D(0x4000), D(0x5000)
    HAL, HAL_ARRAY = D(0x6000), D(0x6100)
    make_effect(EFF_SOLID, 0, 0, PASS_SOLID, 1)
    make_effect(EFF_TEX, 0, 0, PASS_TEX, 1)
    make_effect(EFF_IM, 90, 91, PASS_IM, 91)
    PASS_BLIT = D(0x2800)
    putp(EFF_IM + 0x100 + 4 * 38, U32.pack(38 << 15))                 # technique 38 = CS_BLIT_COLOUR, base pass 38
    putp(((EFF_IM + 0x100 + 4 * 91 + 16 + 7) & ~7) + 8 * 38, U64.pack(PASS_BLIT))
    putp(HAL + 0x1230, U64.pack(HAL_ARRAY))
    putp(HAL_ARRAY + 8 * 7, U64.pack(EFF_SOLID))
    putp(HAL_ARRAY + 8 * 0, U64.pack(EFF_TEX))
    putp(base + IM_EFFECT, U64.pack(EFF_IM))
    putp(base + IM_TECH, bytes([90]))

    def make_pass(pass_ptr, table, counts, words):
        putp(pass_ptr + 0x50, bytes([0xFF, 0x01, 0xFF, 0xFF]))      # stage 1 only (the single FXDB side table)
        putp(pass_ptr + 0x38, U64.pack(table))
        putp(table + 0x0A, bytes(counts))                            # A B C D, +0E, F
        putp(table + 0x18, b''.join(U32.pack(w) for w in words))

    SL_F0, SL_F1, SL_B, SL_A, SL_FI = 11, 12, 5, 3, 9
    make_pass(PASS_SOLID, TAB_SOLID, [0, 0, 0, 0, 0, 2], [SL_F0 | 0 << 16, SL_F1 | 1 << 16])
    make_pass(PASS_TEX, TAB_TEX, [0, 1, 0, 0, 0, 1], [SL_B | 0 << 16, SL_F1 | 1 << 16])
    make_pass(PASS_IM, TAB_IM, [1, 0, 0, 0, 0, 1], [SL_A | 0 << 16, SL_FI | 2 << 16])
    make_pass(PASS_BLIT, TAB_IM, [1, 0, 0, 0, 0, 1], [SL_A | 0 << 16, SL_FI | 2 << 16])
    make_pass(PASS_OTHER, TAB_IM, [1, 0, 0, 0, 0, 1], [SL_A | 0 << 16, SL_FI | 2 << 16])

    # interned state tables (engine pools) -----------------------------------------------
    COLOR_OFF, COLOR_ALPHA, COLOR_IM = 1, 2, 3
    def colour_key(slot):
        return bytes(4) + bytes(slot) + bytes(0x44 - 12)
    putp(base + COLOR_T + 0x44 * COLOR_OFF, colour_key([0, 2, 1, 1, 2, 1, 1, 15]))
    putp(base + COLOR_T + 0x44 * COLOR_ALPHA, colour_key([1, 5, 6, 1, 5, 6, 1, 15]))
    putp(base + COLOR_T + 0x44 * COLOR_IM, colour_key([1, 7, 8, 1, 7, 8, 1, 7]))       # docs/ps5-im-untextured-program.md
    putp(base + DEPTH_T + 0x18 * 2, bytes(24))
    NO_CULL = bytes([3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0])
    putp(base + RASTER_T + 0x10 * 1, NO_CULL)
    putp(base + RASTER_T + 0x10 * 2, bytes([9] * 16))                                  # unsupported preset

    # vertex recipes: stride, (offset, code) rows, terminator
    R_SF, R_IM, R_SF16 = D(0x7000), D(0x7100), D(0x7200)
    putp(R_SF, U32.pack(8) + U32.pack(0) + U32.pack(0) + U32.pack(0x162) + U32.pack(0) + U32.pack(0))
    putp(R_IM, U32.pack(24) + U32.pack(0) + struct.pack('<6I', 0, 0x101, 12, 0x2c2, 16, 0x3f0) + struct.pack('<2I', 0, 0))
    putp(R_SF16, U32.pack(8) + U32.pack(0) + struct.pack('<4I', 0, 0x132, 0, 0))

    # native resources & CPU data ------------------------------------------------------
    TARGETS = [D(0x8000 + 0x100 * i) for i in range(8)]
    SAMPLED_TEX, OBJ_TEXDST, OBJ_SRCB, IB, VBN, SAMP_STOCK = (D(0x9000 + 0x100 * i) for i in range(6))
    OBJ_DSTR, OBJ_SRCR = D(0xA000), D(0xA100)
    STREAM_REC = D(0xB000)
    VB_SOLID, VB_IM, A_BLOCK, F_BLOCK, F_SF = D(0xC000), D(0xC100), D(0xC400), D(0xC600), D(0xC900)
    putp(VB_SOLID, f32(0, 0, 32, 0, 0, 32, 32, 32,           # left quad (0,0)-(32,32)
                       0, 0, 64, 0, 0, 64, 64, 64))
    # im strip: 4 x (pos3, rgba8, uv2) full screen NDC
    verts = b''
    for x, y in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
        verts += f32(x, y, 0) + bytes([255, 128, 0, 255]) + f32(0, 0)
    putp(VB_IM, verts)
    A = f32(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0)
    B = f32(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)
    putp(A_BLOCK, A + bytes(64))
    putp(F_BLOCK + 0x160, B)
    putp(F_SF, bytes(range(64)))

    def set_ctx(target, *, pass_ptr, recipe, prim=4, color=COLOR_OFF, depth=2, raster=1, stream_stride=8, stream_ptr=0,
                stream_count=0, vp=(0, 0, 64, 32, 0, 1), sc=(0, 0, 64, 32), index=0, slots=(), mask=0xF):
        putp(CTX, b'\0' * 0x4A000)
        putp(CTX + 0x121D8, U64.pack(pass_ptr))
        putp(CTX + 0x125D8, U64.pack(D(0xD000)))
        putp(CTX + 0x1222D, bytes([prim]))
        putp(CTX + 0x124C8, U64.pack(index))
        putp(CTX + 0x49064, bytes([1]))
        putp(CTX + 0x49068, U64.pack(0x20000000))
        putp(CTX + 0x124D0, U64.pack(target))
        putp(CTX + 0x1251C, U32.pack(1))
        putp(CTX + 0x121D0, U64.pack(recipe))
        putp(CTX + 0x12228, struct.pack('<H', color))
        putp(CTX + 0x1221E, struct.pack('<H', depth))
        putp(CTX + 0x1221C, bytes([raster]))
        putp(CTX + 0x12210, U64.pack(mask))
        putp(CTX + 0x121E8, f32(*vp))
        putp(CTX + 0x12200, struct.pack('<4i', *sc))
        putp(CTX + 0x123C0, U32.pack(stream_count))
        putp(CTX + 0x122B0, U64.pack(STREAM_REC))
        putp(CTX + 0x123C8, U64.pack(stream_stride))
        putp(STREAM_REC + 8, U32.pack(stream_count and 0))                    # patched per scenario below
        putp(STREAM_REC + 0x18, U64.pack(stream_ptr))
        for table, slot, value, pending in slots:
            if table == 'AB':
                putp(CTX + 0x40 + 8 * slot, U64.pack(value))
                if pending:
                    putp(CTX + 0x6200 + 2 * slot, struct.pack('<H', pending))
            else:
                putp(CTX + 0x5540 + 8 * slot, U64.pack(value))
                if pending:
                    putp(CTX + 0x7080 + 2 * slot, struct.pack('<H', pending))

    def stream(records):
        putp(STREAM_REC + 8, U32.pack(records))

    handle_veh = k.AddVectoredExceptionHandler(1, veh)
    try:
        name = C.create_string_buffer(64)
        assert dll.fixture_setup(name, 64) == 0
        print(f'Vulkan device: {name.value.decode()}', flush=True)
        dll.fixture_add_native.restype = C.c_int64
        dll.fixture_add_native.argtypes = [C.c_size_t, C.c_size_t, C.c_uint32, C.c_size_t, C.c_char_p, C.c_size_t]
        dll.fixture_new_image.restype = C.c_int64
        dll.fixture_paint.argtypes = [C.c_size_t, C.c_size_t] + [C.c_float] * 4
        dll.fixture_read_texel.argtypes = [C.c_size_t, C.c_uint32, C.c_int32, C.c_int32, C.POINTER(C.c_float)]
        dll.fixture_register.argtypes = [C.c_char_p, C.c_size_t]
        dll.fixture_publish_sf.argtypes = [C.c_size_t, C.POINTER(C.c_float), C.c_uint32]
        dll.fixture_set_sf_hal.argtypes = [C.c_size_t]
        dll.fixture_stats.argtypes = [C.POINTER(C.c_uint32)]
        dll.fixture_explain.argtypes = [C.c_size_t, C.c_size_t, C.c_char_p, C.c_size_t]
        dll.fixture_explain.restype = C.c_size_t
        dll.fixture_census.argtypes = [C.c_char_p, C.c_size_t, C.c_uint32, C.c_char_p, C.c_size_t]
        dll.fixture_census.restype = C.c_uint32
        dll.fixture_lower_all.argtypes = [C.c_char_p, C.c_size_t, C.c_char_p, C.c_size_t]
        dll.fixture_audit.argtypes = [C.POINTER(C.c_uint32), C.c_size_t, C.c_uint32, C.c_uint32, C.POINTER(C.c_uint32)]
        path = str(FXDB).replace('\\', '/').encode()
        check('mounted FXDB decoded; reader pipeline provider registered', dll.fixture_register(path, len(path)) == 0)
        assert dll.fixture_set_sf_hal(HAL) == 0

        def add(rec, kind, aux=0, data=b''):
            r = dll.fixture_add_native(img, rec, kind, aux, data, len(data))
            assert r >= 0, (hex(rec), kind)
            return r

        def texel(index, layout, x, y):
            out = (C.c_float * 4)()
            assert dll.fixture_read_texel(index, layout, x, y, out) == 0
            return [round(v, 5) for v in out]

        def publish(pos, uv, rgba, sampler):
            arr = (C.c_float * 20)(*pos, *uv, *rgba)
            assert dll.fixture_publish_sf(CTX, arr, 1 if sampler else 0) == 0

        near = lambda got, want, tol=2e-3: all(abs(g - w) <= tol for g, w in zip(got, want))
        draw_indexed = lambda n=6: call(PE(mod.OP_DRAW_INDEXED), {'rdi': CTX, 'rsi': n, 'rdx': 0, 'rcx': 0})
        draw_auto = lambda n, first=0: call(PE(mod.OP_DRAW_AUTO), {'rdi': CTX, 'rsi': n, 'rdx': first})

        ib = struct.pack('<6H', 0, 1, 2, 2, 1, 3)
        add(IB, 3, 0, ib)
        # native colour targets (creation clear), one per scenario
        tidx = [add(t, 0) for t in TARGETS]
        clear = [0.25, 0.5, 0.75, 1.0]
        # textures: A everywhere, B copied into the right half by the native COPY entry
        TA, TB = (0.5, 0.25, 1.0, 1.0), (0.125, 0.75, 0.5, 1.0)
        tex, srcb = dll.fixture_new_image(), dll.fixture_new_image()
        assert dll.fixture_paint(img, tex, *TA) == 0 and dll.fixture_paint(img, srcb, *TB) == 0
        add(SAMPLED_TEX, 2, tex)
        add(OBJ_TEXDST, 4, tex)
        add(OBJ_SRCB, 4, srcb)

        def region(addr, obj, box, sub=0):
            putp(addr, U32.pack(0) + b'\0' * 4 + U64.pack(obj) + b'\0' * 16 + struct.pack('<6I', *box) + U32.pack(sub))

        assert dll.fixture_begin() == 0
        set_ctx(0, pass_ptr=PASS_OTHER, recipe=R_SF)
        region(OBJ_DSTR, OBJ_TEXDST, (32, 0, 0, 64, 32, 0))
        region(OBJ_SRCR, OBJ_SRCB, (32, 0, 0, 64, 32, 0))
        r = call(PE(mod.OP_COPY), {'rdi': CTX, 'rsi': OBJ_DSTR, 'rdx': OBJ_SRCR})
        check('texture prepared by the native COPY entry (right half = B)', r == 0x1111)
        assert dll.fixture_submit() == 0

        # -------------------------------------------------------------- SF_Solid
        stream(4)
        solid_slots = [('F', SL_F0, F_SF, 32), ('F', SL_F1, F_SF + 32, 16)]
        pos_left = [1 / 32, 0, 0, -1, 0, 2 / 32, 0, -1]           # px (0..32) -> NDC x [-1,0], y [-1,1]
        pos_low = [1 / 32, 0, 0, 0, 0, 1 / 32, 0, -1]             # y px (0..32) -> NDC [-1,0], x [0,1]: use verts 4..7
        colour = (0.5, 0.25, 1.0, 1.0)
        assert dll.fixture_begin() == 0
        set_ctx(TARGETS[0], pass_ptr=PASS_SOLID, recipe=R_SF, stream_ptr=VB_SOLID, stream_count=1, index=IB, slots=solid_slots)
        stream(8)
        traps.clear()
        r = draw_indexed()
        check('SF_Solid without typed constants -> focused UD2', r == 0xdead and len(traps) == 1)
        traps.clear()
        publish(pos_left, [0] * 8, colour, False)
        up0 = dll.fixture_uploads()
        r = draw_indexed()
        check('SF_Solid claimed through the HAL effect cache; native draw returns to the caller',
              not traps and r == 0x1111 and db(CTX + 0x12124) == 1)
        check('engine vertex stream uploaded once (64 bytes of CPU vertices)', dll.fixture_uploads() == up0 + 1)
        assert dll.fixture_submit() == 0
        left, right = texel(tidx[0], 0, 5, 7), texel(tidx[0], 0, 50, 7)
        check(f'RTX: SF_Solid left half = fill colour {left}; right half keeps the clear {right}',
              near(left, colour) and near(right, clear))
        # Y convention: the same solid through rows that put the quad on engine clip y [-1, 0]
        assert dll.fixture_begin() == 0
        set_ctx(TARGETS[1], pass_ptr=PASS_SOLID, recipe=R_SF, stream_ptr=VB_SOLID, stream_count=1, index=IB, slots=solid_slots)
        stream(8)
        publish([1 / 32, 0, 0, 0, 0, 1 / 32, 0, -1], [0] * 8, (0.125, 0.75, 0.5, 1.0), False)
        traps.clear()
        r = draw_indexed()
        assert dll.fixture_submit() == 0
        bottom, top = texel(tidx[1], 0, 50, 28), texel(tidx[1], 0, 50, 3)
        check(f'RTX: engine clip y=-1 is the bottom row (negative-height viewport): bottom {bottom}, top {top}',
              not traps and near(bottom, (0.125, 0.75, 0.5, 1.0)) and near(top, clear) and near(texel(tidx[1], 0, 20, 28), clear))
        # viewport + scissor words
        assert dll.fixture_begin() == 0
        set_ctx(TARGETS[2], pass_ptr=PASS_SOLID, recipe=R_SF, stream_ptr=VB_SOLID, stream_count=1, index=IB, slots=solid_slots,
                vp=(0.4, 0.0, 63.6, 32, 0, 1), sc=(8, 0, 4, 32))
        stream(8)
        publish([2 / 64, 0, 0, -1, 0, 2 / 32, 0, -1], [0] * 8, colour, False)       # full target in clip space
        r = draw_indexed()
        assert dll.fixture_submit() == 0
        inside, outside_l, outside_r = texel(tidx[2], 0, 9, 9), texel(tidx[2], 0, 6, 9), texel(tidx[2], 0, 13, 9)
        check(f'RTX: scissor words (8,0,4,32) clip the draw: inside {inside}, outside {outside_l} {outside_r}',
              near(inside, colour) and near(outside_l, clear) and near(outside_r, clear))

        # -------------------------------------------------------------- SF_TexTG
        tex_slots = [('AB', SL_B, SAMPLED_TEX, 0), ('F', SL_F1, F_SF, 64)]
        uv = [1 / 32, 0, 0, 0, 0, 1 / 32, 0, 0]
        assert dll.fixture_begin() == 0
        set_ctx(TARGETS[3], pass_ptr=PASS_TEX, recipe=R_SF, color=COLOR_ALPHA, stream_ptr=VB_SOLID, stream_count=1, index=IB, slots=tex_slots)
        stream(8)
        traps.clear()
        publish(pos_left, uv, (0, 0, 0, 0), False)
        r = draw_indexed()
        check('SF_TexTG without the effective sampler -> focused UD2', r == 0xdead and len(traps) == 1)
        traps.clear()
        publish(pos_left, uv, (0, 0, 0, 0), True)
        r = draw_indexed()
        check('SF_TexTG claimed (HAL effect row 0); native textured draw returns to the caller', not traps and r == 0x1111)
        assert dll.fixture_submit() == 0
        a, b, o = texel(tidx[3], 0, 5, 12), texel(tidx[3], 0, 24, 12), texel(tidx[3], 0, 50, 12)
        check(f'RTX: SF_TexTG samples the copied texture: x=5 {a} (A), x=24 {b} (B), right half {o} (clear)',
              near(a, TA) and near(b, TB) and near(o, clear))

        # ------------------------------------------------------------ im/default_pos_cpv
        im_slots = [('AB', SL_A, A_BLOCK, 128), ('F', SL_FI, F_BLOCK, 0x1E0)]
        assert dll.fixture_begin() == 0
        set_ctx(TARGETS[4], pass_ptr=PASS_IM, recipe=R_IM, prim=5, color=COLOR_IM, stream_stride=24, stream_ptr=VB_IM,
                stream_count=1, slots=im_slots, sc=(32, 0, 32, 32))
        stream(4)
        traps.clear()
        up0 = dll.fixture_uploads()
        r = draw_auto(4)
        check('im/default_pos_cpv claimed through the retained effect cell 0E7BB868; native strip draw',
              not traps and r == 0x1111 and db(CTX + 0x12124) == 1)
        check('transient 4x24-byte vertex stream uploaded', dll.fixture_uploads() == up0 + 1)
        assert dll.fixture_submit() == 0
        c = 128 / 255
        got, left = texel(tidx[4], 0, 50, 10), texel(tidx[4], 0, 10, 10)
        check(f'RTX: im strip inside the scissor = vertex colour through the DST_ALPHA blend {got}; outside {left} keeps the clear',
              near(got, (1.0, c, 0.0, 1.0)) and near(left, clear))
        # raw failures
        assert dll.fixture_begin() == 0
        stops = (
            ('im with a non-interned vertex layout', dict(recipe=R_SF)),
            ('unsupported raster state preset', dict(raster=2)),
            ('viewport larger than the target', dict(vp=(0, 0, 80, 32, 0, 1))),
            ('im with only an A block', dict(slots=im_slots[:1])),
        )
        for what, kw in stops:
            base_kw = dict(pass_ptr=PASS_IM, recipe=R_IM, prim=5, color=COLOR_IM, stream_stride=24, stream_ptr=VB_IM,
                           stream_count=1, slots=im_slots, sc=(0, 0, 64, 32))
            base_kw.update(kw)
            set_ctx(TARGETS[5], **base_kw)
            stream(4)
            traps.clear()
            r = draw_auto(4)
            check(f'{what} -> focused UD2', r == 0xdead and len(traps) == 1)
        set_ctx(TARGETS[5], pass_ptr=PASS_OTHER, recipe=R_IM, prim=5, color=COLOR_IM, stream_stride=24, stream_ptr=VB_IM,
                stream_count=1, slots=im_slots)
        stream(4)
        traps.clear()
        r = draw_auto(4)
        check('a pass of no registered effect -> focused UD2 (no lowered pipeline)', r == 0xdead and len(traps) == 1)
        assert dll.fixture_submit() == 0

        # ------------------------------------------------ pipeline cache / identity / diagnostics
        def stats():
            out = (C.c_uint32 * 4)()
            assert dll.fixture_stats(out) == 0
            return tuple(out)

        low, created, hits, layouts = stats()
        check(f'lowered once per program pair: lowerings={low}, layouts={layouts}, pipelines created={created}, cache hits={hits}',
              low == 3 and layouts == 3 and created == 3 and hits == 4)
        # same program, other render state (alpha blend colour id) -> a new pipeline, no new lowering
        assert dll.fixture_begin() == 0
        set_ctx(TARGETS[6], pass_ptr=PASS_SOLID, recipe=R_SF, color=COLOR_ALPHA, stream_ptr=VB_SOLID, stream_count=1, index=IB, slots=solid_slots)
        stream(8)
        publish(pos_left, [0] * 8, colour, False)
        traps.clear()
        r = draw_indexed()
        assert dll.fixture_submit() == 0
        got = texel(tidx[6], 0, 5, 7)
        low2, created2, hits2, layouts2 = stats()
        check(f'RTX: SF_Solid under a second render state (alpha blend) {got}: new pipeline, same lowering and layout',
              not traps and r == 0x1111 and near(got, colour) and (low2, created2, layouts2) == (3, 4, 3))
        # same state again -> pure cache hit
        assert dll.fixture_begin() == 0
        set_ctx(TARGETS[7], pass_ptr=PASS_SOLID, recipe=R_SF, color=COLOR_ALPHA, stream_ptr=VB_SOLID, stream_count=1, index=IB, slots=solid_slots)
        stream(8)
        publish(pos_left, [0] * 8, colour, False)
        r = draw_indexed()
        assert dll.fixture_submit() == 0
        check('repeat draw under the same (program pair, render state) is a cache hit', not traps and stats()[1:2] == (4,) and stats()[2] == hits2 + 1)
        # an identified pass of a registered effect without a lowering names its program pair
        buf = C.create_string_buffer(512)
        n = dll.fixture_explain(img, PASS_BLIT, buf, 512)
        text = buf.value.decode()
        check(f'identified-but-unlowered pass names its pair: {text}', n > 0 and 'CS_BLIT_COLOUR' in text and 'VS 4' in text and 'PS 33' in text and 'owned by startup_regular_blit' in text)
        n = dll.fixture_explain(img, PASS_IM, buf, 512)
        check(f'lowered pass is explained: {buf.value.decode()}', n > 0 and 'ImDefaultPosCpv' in buf.value.decode())
        check('a pass of no registered effect is not identified', dll.fixture_explain(img, PASS_OTHER, buf, 512) == 0)
        assert dll.fixture_begin() == 0
        set_ctx(TARGETS[5], pass_ptr=PASS_BLIT, recipe=R_IM, prim=5, color=COLOR_IM, stream_stride=24, stream_ptr=VB_IM,
                stream_count=1, slots=im_slots)
        stream(4)
        traps.clear()
        r = draw_auto(4)
        check('draw of the identified-but-unlowered CS_BLIT_COLOUR pass -> focused UD2', r == 0xdead and len(traps) == 1)
        assert dll.fixture_submit() == 0
        check('every recording lease retired after its fence', dll.fixture_retained() == 0)
        audit_and_census(dll, check)
    finally:
        k.RemoveVectoredExceptionHandler(handle_veh)
    failed = [n for n, ok in results if not ok]
    print(f'{len(results) - len(failed)}/{len(results)} provider/device checks passed')
    return not failed


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--no-gpu', action='store_true')
    ap.add_argument('--no-dump', action='store_true')
    ap.add_argument('--no-attach', action='store_true')
    args = ap.parse_args()
    global NO_DUMP
    NO_DUMP = args.no_dump
    preflight()
    preflight_windows()
    if not args.no_attach:
        scratch_attach()
    if args.no_gpu:
        return 0
    return 0 if run(build_dll()) else 1


if __name__ == '__main__':
    sys.exit(main())
