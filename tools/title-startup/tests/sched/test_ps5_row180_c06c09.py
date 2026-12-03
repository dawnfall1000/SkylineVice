"""C06-C09 callers of the texfamily creator ``01BC6540``: byte-check, static re-proof, x64 + RTX 5080.

    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_c06c09.py [--attach] [--cargo]

* preflight: all 58 call sites are a stock ``call 01BC6540`` in the ELF, the baseline PE and the
  r4 PE (read-only comparison); the installer verifies them and emits nothing. A corrupted byte
  is rejected.
* static re-proof (Capstone on the ELF): key class (``xor edi,edi`` / ``mov edi,imm`` / dynamic),
  engine kind and format dword of every caller equal the Rust table; the bookkeeping readers of
  the admitted sites guard every ``RecordResourceAccessBookkeeping`` call with the engine's own
  ``dec id; cmp 16-bit; jae`` test (a native backing has id 0, so the call is skipped).
* Rust table: parsed from ``startup_row180_c06c09.rs``; verdict rules re-derived here.
* fixture (x64 thunks of the real texfamily installer + real Rust owner + RTX 5080): every one of
  the 58 return words is replayed through the hooked ``01BC6540`` entry. Strict mode off
  (default): key 0 with a mapped format is native, keyed or unmapped-format replays stock. Strict
  mode on: only the five ``Admit`` sites are native. Created Vulkan images are read back (format,
  extent, 2D/3D). The fixture owner is a scratch copy of texfamily with the one-line admission
  edit applied; the shared file is not touched.
* --attach: scratch copy of ``attach_ps5_arena.py`` with this installer added; full attach.
* --cargo: unit tests of the Rust module in the snapshot crate (own target dir).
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
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

import capstone
from capstone import x86

import installers.sched.attach_ps5_row180_c06c09 as edge
import tests.prim.test_ps5_prim_texfamily as T
from installers.sched.attach_ps5_row188_189 import _pe
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
SRC = ROOT / 'crates/skylinevice-arena-host/src'
RS = SRC / 'sched/startup_row180_c06c09.rs'
OUT = ROOT / 'target/wk-c06c09'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
IMAGES = (ROOT / 'target/ps5-boot-current/retail.exe', ROOT / 'target/wk-integ-r4/retail.exe')
ADMIT_OLD = '    elf < 0x08F6_A000 && EXISTING_ARM_RETURNS.binary_search(&(elf as u32)).is_err()\n'
ADMIT_NEW = ('    elf < 0x08F6_A000 && EXISTING_ARM_RETURNS.binary_search(&(elf as u32)).is_err()'
             ' && crate::startup_row180_c06c09::admits(elf as u32)\n')
BOOKKEEPING = 0x0023F890
# bookkeeping readers of the admitted sites (IDA function ranges, ELF VAs)
BK_READERS = ((0x0023B280, 0x0023B617), (0x0633AA60, 0x0633B209), (0x0632F110, 0x06332F5D),
              (0x06336160, 0x0633749B), (0x0632D750, 0x0632EAEA))
MARK = 0x57C0


def pe(elf):
    return elf + 0x10000


# ------------------------------------------------------------------ Rust table
def parse_table():
    text = RS.read_text(encoding='utf-8').replace('\r\n', '\n')
    rx = re.compile(r'Site \{ ret: 0x([0-9A-F]+), family: Family::(C0\d), key: (Key::\w+(?:\(0x[0-9A-F]+\))?), '
                    r'kind: (\d), fmt: 0x([0-9A-F]+), verdict: Verdict::(\w+),\n\s+readers: &\[([^\]]*)\],\n'
                    r'\s+open: &\[([^\]]*)\] \}')
    rows = []
    for m in rx.finditer(text):
        ret, fam, key, kind, fmt, verdict, readers_, open_ = m.groups()
        km = re.match(r'Key::(\w+)(?:\(0x([0-9A-F]+)\))?', key)
        rows.append(dict(ret=int(ret, 16), fam=fam, key=(km.group(1), int(km.group(2) or '0', 16)), kind=int(kind),
                         fmt=int(fmt, 16), verdict=verdict,
                         readers=[int(x, 16) for x in re.findall(r'0x([0-9A-F]+)', readers_)],
                         open=[int(x, 16) for x in re.findall(r'0x([0-9A-F]+)', open_)]))
    return rows


def table_rules(rows, mapped):
    assert len(rows) == 58 and [r['ret'] for r in rows] == sorted({r['ret'] for r in rows})
    fam = {f: sum(r['fam'] == f for r in rows) for f in ('C06', 'C07', 'C08', 'C09')}
    assert fam == {'C06': 14, 'C07': 23, 'C08': 15, 'C09': 6}, fam
    for r in rows:
        want = ('Keyed' if r['key'][0] == 'Const' else 'Format' if r['fmt'] not in mapped
                else 'Readers' if r['open'] else 'Admit')
        assert r['verdict'] == want, (hex(r['ret']), r['verdict'], want)
        assert set(r['open']) <= set(r['readers'])
    return [r['ret'] for r in rows if r['verdict'] == 'Admit']


# the engine formats texfamily maps with an identity lane route (startup_prim_formats.rs + OWNER_CODES)
MAPPED = {0x02, 0x03, 0x04, 0x06, 0x07, 0x08, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x10, 0x11, 0x12, 0x14, 0x16, 0x18, 0x19,
          0x1A, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x22, 0x23, 0x24, 0x25, 0x26, 0x28, 0x29, 0x2A, 0x2B, 0x31, 0x32,
          0x33, 0x34, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3D, 0x3E, 0x3F, 0x40, 0x43, 0x47, 0x55, 0x56, 0x76}


# ------------------------------------------------------------------ preflight
def preflight():
    elf = ELF.read_bytes()
    for img in IMAGES:
        read_elf, read_pe = readers(elf, img.read_bytes())
        for va, _ in edge.CALLS:
            assert read_elf(pe(va), 5) == read_pe(pe(va), 5), (hex(va), img.name)
            edge.check_call(read_pe, va)
        scene = bytearray()
        edge.install_row180_c06c09(scene, 0x10000000, lambda n: 0x10001000, lambda *a: (_ for _ in ()).throw(AssertionError), read_pe)
        assert not scene and edge.EXPORTS == ()
        # one corrupted byte is rejected, atomically (nothing emitted)
        bad_va = edge.CALLS[17][0]

        def damaged(rva, n, read=read_pe):
            raw = bytearray(read(rva, n))
            if rva == pe(bad_va):
                raw[0] ^= 1
            return bytes(raw)
        try:
            edge.install_row180_c06c09(scene, 0, None, None, damaged)
        except ValueError as e:
            assert f'{bad_va:#010x}' in str(e)
        else:
            raise AssertionError('damaged call site accepted')
    print(f'preflight: 58 call sites are stock `call 01BC6540` in the ELF, the baseline PE and the r4 PE; '
          f'installer emits no thunk/patch (EXPORTS=()); damaged byte rejected', flush=True)


# ------------------------------------------------------------------ static re-proof
def decode_back(elf, site):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    for start in range(site - 500, site - 300):
        ins = list(md.disasm(elf[start + 0x4000:site + 0x4000 + 5], start))
        if ins and ins[-1].address == site and ins[-1].mnemonic == 'call':
            return ins[:-1]
    raise AssertionError(hex(site))


def recover(elf, site):
    ins = decode_back(elf, site)
    key = 'Dynamic'
    for i in reversed(ins[-90:]):
        if i.mnemonic in ('call', 'ret'):
            break
        o = i.operands
        if o and o[0].type == x86.X86_OP_REG and i.reg_name(o[0].reg) in ('edi', 'rdi', 'di', 'dil'):
            if i.mnemonic == 'xor' and o[1].type == x86.X86_OP_REG and o[1].reg == o[0].reg:
                key = ('Zero', 0)
            elif i.mnemonic == 'mov' and o[1].type == x86.X86_OP_IMM:
                key = ('Zero', 0) if o[1].imm == 0 else ('Const', o[1].imm & 0xFFFFFFFF)
            break
    if key == 'Dynamic':
        key = ('Dynamic', 0)
    kind = fmt = None
    for i in reversed(ins[-90:]):
        if i.mnemonic in ('call', 'ret'):
            break
        o = i.operands
        if i.mnemonic == 'mov' and o[0].type == x86.X86_OP_MEM and o[1].type == x86.X86_OP_IMM and o[0].size == 4:
            v = o[1].imm & 0xFFFFFFFF
            if v >> 16 == 0xFF:
                kind, fmt = v & 0xFF, (v >> 8) & 0xFF
                break
    return key, kind, fmt


def bookkeeping_guarded(elf, lo, hi):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    ins = list(md.disasm(elf[lo + 0x4000:hi + 0x4000], lo))
    calls = [i for i in ins if i.mnemonic in ('call', 'jmp') and i.op_str == hex(BOOKKEEPING)]
    n = 0
    for c in calls:
        win = [i for i in ins if c.address - 0x70 <= i.address < c.address]
        dec = [i for i in win if i.mnemonic == 'dec']
        jae = [i for i in win if i.mnemonic in ('jae', 'jb')]
        assert dec and jae and dec[0].address < jae[-1].address, f'unguarded bookkeeping call at {c.address:#x}'
        n += 1
    return n


def static_proof(rows):
    elf = ELF.read_bytes()
    for r in rows:
        call = r['ret'] - 5
        assert elf[call + 0x4000] == 0xE8
        key, kind, fmt = recover(elf, call)
        assert key == r['key'], (hex(call), key, r['key'])
        assert (kind, fmt) == (r['kind'], r['fmt']) or (kind is None and r['fmt'] == 0), (hex(call), kind, fmt, r)
    # corrupted-table negative control
    bad = dict(rows[3], fmt=rows[3]['fmt'] ^ 1)
    key, kind, fmt = recover(elf, bad['ret'] - 5)
    assert (kind, fmt) != (bad['kind'], bad['fmt'])
    total = sum(bookkeeping_guarded(elf, lo, hi) for lo, hi in BK_READERS)
    assert total >= 30, total
    print(f'static: key/kind/format of all 58 callers re-derived from the ELF = Rust table; {total} bookkeeping calls in '
          f'the {len(BK_READERS)} bookkeeping readers of the admitted sites are all behind the `dec id; cmp; jae` skip', flush=True)


# ------------------------------------------------------------------ fixture
FIXTURE_EXTRA = r'''
#[path = "__C06C09__"]
mod startup_row180_c06c09;
#[unsafe(no_mangle)]
pub extern "system" fn fixture_c06c09_strict(on: u32) { startup_row180_c06c09::set_strict(on != 0); }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_c06c09_admits(ret: u32) -> u32 { startup_row180_c06c09::admits(ret) as u32 }
#[unsafe(no_mangle)]
pub extern "system" fn fixture_c06c09_image(base: usize, backing: usize, out: *mut u64) -> u32 {
    match resolve_backing(base, backing) {
        Some(b) => unsafe {
            let e = b.image.extent;
            *out = e.width as u64 | (e.height as u64) << 32;
            *out.add(1) = e.depth as u64 | (b.image.mips as u64) << 32 | (b.image.layers as u64) << 48;
            *out.add(2) = b.image.format.as_raw() as u64;
            *out.add(3) = b.image.usage.as_raw() as u64;
            1
        },
        None => 0,
    }
}
'''


def build_fixture():
    scratch = OUT / 'fx/src'
    shutil.rmtree(OUT / 'fx', ignore_errors=True)
    scratch.mkdir(parents=True)
    owner = (SRC / 'prim/startup_prim_texfamily.rs').read_text(encoding='utf-8').replace('\r\n', '\n')
    assert owner.count(ADMIT_OLD) == 1, 'texfamily admission line changed; update the diff'
    (scratch / 'prim/startup_prim_texfamily.rs').write_text(owner.replace(ADMIT_OLD, ADMIT_NEW), encoding='utf-8')
    shutil.copy(SRC / 'vkcore/startup_prim_formats.rs', scratch / 'vkcore/startup_prim_formats.rs')
    T.SRC = scratch
    T.OUT = OUT / 'fx'
    T.FIXTURE = T.FIXTURE + FIXTURE_EXTRA.replace('__C06C09__', RS.as_posix())
    return T.compile_fixture()


def desc_bytes(r):
    d = 4 if r['kind'] == 3 else 1
    return struct.pack('<HHHBBBBBHB', 8, 8, d, r['kind'], r['fmt'], 0xFF, 0, 1, 0, 0)


def fixture(rows):
    elf = str(ELF)
    scene, iats, patches = T.preflight(elf, [str(IMAGES[0])])
    dll_path = build_fixture()
    env = T.execute(scene, iats, patches, dll_path)
    dll, k, base, G, put, q, u8, u16, u32, u64, call, traps, MARKER, heap = env
    assert MARKER == MARK
    dll.fixture_c06c09_strict.argtypes = [C.c_uint32]
    dll.fixture_c06c09_admits.argtypes = [C.c_uint32]
    dll.fixture_c06c09_image.argtypes = [C.c_size_t, C.c_size_t, C.c_void_p]
    dll.fixture_retire.argtypes = [C.c_size_t, C.c_size_t]
    # the fixture's synthetic tables only cover codes <= 0x2B: load the real ones from the ELF
    read_elf = readers(ELF.read_bytes(), IMAGES[0].read_bytes())[0]
    put(G(0x09E8DC40), read_elf(pe(0x09E8DC40), 0x1F0))
    put(G(0x09E80880), read_elf(pe(0x09E80880), 64))
    DESC, CLR = 0x0B10_0000, 0x0B10_0100
    put(CLR, struct.pack('<4f', 0, 0, 0, 0))
    VT_ROOT, VT_BACKING = base + G(0x0A398DB8), base + G(0x0A398C50)
    vkfmt = {0x18: 'A2B10G10R10_UNORM', 0x1A: 'B10G11R11_UFLOAT', 0x1C: 'R8G8B8A8_UNORM', 0x22: 'R16G16_SFLOAT',
             0x29: 'R32_SFLOAT', 0x2A: 'R32_UINT', 0x31: 'R8G8_UNORM', 0x36: 'R16_SFLOAT', 0x39: 'R16_UINT',
             0x3E: 'R8_UINT', 0x0A: 'R16G16B16A16_SFLOAT'}
    # Vulkan format enum values (ash vk::Format raw)
    RAW = {'R8G8B8A8_UNORM': 37, 'R32_UINT': 98, 'R16_SFLOAT': 76, 'R16_UINT': 74, 'R8_UINT': 13, 'R8G8_UNORM': 16,
           'R16G16_SFLOAT': 83, 'R32_SFLOAT': 100, 'A2B10G10R10_UNORM': 64, 'B10G11R11_UFLOAT': 122,
           'R16G16B16A16_SFLOAT': 97}
    native = {False: 0, True: 0}
    admitted = {r['ret'] for r in rows if r['verdict'] == 'Admit'}
    for strict in (False, True):
        dll.fixture_c06c09_strict(int(strict))
        n_native = n_stock = 0
        for r in rows:
            assert dll.fixture_c06c09_admits(r['ret']) == (1 if (not strict or r['ret'] in admitted) else 0)
            put(DESC, desc_bytes(r))
            key = r['key'][1] if r['key'][0] == 'Const' else 0
            got = call(0x01BC6540, dict(rdi=key, rsi=0, rdx=0, rcx=base + DESC, r8=base + CLR, r9=0), (0x88, 0), ret_elf=r['ret'])
            expect_native = r['key'][0] != 'Const' and r['fmt'] in MAPPED and (not strict or r['ret'] in admitted)
            if not expect_native:
                assert got == MARK | 0, (strict, hex(r['ret']), r['verdict'], hex(got))
                n_stock += 1
                continue
            assert got >= base + heap and got != MARK, (strict, hex(r['ret']), hex(got))
            root = got - base
            assert u64(root) == VT_ROOT, hex(r['ret'])
            backing = u64(root + 8)
            assert u64(backing - base) == VT_BACKING and u64(backing - base + 24) == 0 and u16(backing - base + 18) == 0
            out = (C.c_uint64 * 4)()
            assert dll.fixture_c06c09_image(base, backing, out) == 1
            assert out[0] == (8 | 8 << 32) and out[1] & 0xFFFFFFFF == (4 if r['kind'] == 3 else 1), (hex(r['ret']), [hex(x) for x in out])
            assert (out[1] >> 32) & 0xFFFF == 1 and (out[1] >> 48) == (1 if r['kind'] == 3 else 1)
            assert out[2] == RAW[vkfmt[r['fmt']]], (hex(r['ret']), out[2], vkfmt[r['fmt']])
            assert out[3] & 0x4, 'SAMPLED usage'
            if r['ret'] in admitted and not strict:
                # existing-root re-description (second lane / resize) reuses the same root natively
                again = call(0x01BC6540, dict(rdi=key, rsi=0, rdx=got, rcx=base + DESC, r8=base + CLR, r9=0), (0x88, 0), ret_elf=r['ret'])
                assert again == got, hex(r['ret'])
            assert dll.fixture_retire(base, backing) in (0, 1)
            n_native += 1
        dyn = next(r for r in rows if r['key'][0] == 'Dynamic' and r['fmt'] in MAPPED and r['ret'] in admitted)
        put(DESC, desc_bytes(dyn))
        assert call(0x01BC6540, dict(rdi=5, rsi=0, rdx=0, rcx=base + DESC, r8=base + CLR, r9=0), (0x88, 0),
                    ret_elf=dyn['ret']) == MARK | 0, 'dynamic key != 0 at run time must replay stock'
        native[strict] = n_native
        print(f'fixture (strict={strict}): {n_native} native roots (Vulkan image read back), {n_stock} stock replays of 58', flush=True)
    assert native[True] == 5, native
    assert not traps, traps
    dll.fixture_c06c09_strict(0)
    dll.fixture_shutdown()
    return native


# ------------------------------------------------------------------ scratch attach / cargo
def scratch_attach():
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')
    at = 'from installers.prim.attach_ps5_prim_texfamily import EXPORTS as PRIM_TEXFAMILY, install_prim_texfamily'
    assert source.count(at) == 1
    source = source.replace(at, at + '\nfrom attach_ps5_row180_c06c09 import install_row180_c06c09')
    call = '    install_prim_texfamily(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    assert source.count(call) == 1
    source = source.replace(call, call + '\n    install_row180_c06c09(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    script = OUT / 'attach_ps5_arena_c06c09.py'
    script.write_text(source, encoding='utf-8')
    staged = OUT / 'retail.exe'
    staged.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', str(script), str(ROOT / 'target/ps5-boot-current/retail.exe'), str(staged)],
                   cwd=ROOT, check=True, env={**os.environ, 'PYTHONPATH': str(ROOT / 'tools/title-startup')})
    read_elf, read_pe = readers(ELF.read_bytes(), staged.read_bytes())
    for va, _ in edge.CALLS:
        edge.check_call(read_pe, va)
    entry = read_pe(pe(0x01BC6540), 6)
    assert entry[0] == 0xE9 and entry[5] == 0x90, entry.hex()
    print('full integrated scratch attach (+ this installer after texfamily): exit 0; 58 call sites still stock, '
          '01BC6540 entry = texfamily JMP', flush=True)


def cargo_tests():
    crate = OUT / 'crate'
    shutil.rmtree(crate / 'src', ignore_errors=True)
    shutil.copytree(SRC, crate / 'src')
    owner = crate / 'src/prim/startup_prim_texfamily.rs'
    text = owner.read_text(encoding='utf-8').replace('\r\n', '\n')
    assert text.count(ADMIT_OLD) == 1
    owner.write_text(text.replace(ADMIT_OLD, ADMIT_NEW), encoding='utf-8')
    lib = crate / 'src/lib.rs'
    text = lib.read_text(encoding='utf-8')
    anchor = 'mod startup_prim_texfamily;\n'
    assert text.count(anchor) == 1
    lib.write_text(text.replace(anchor, anchor + 'mod startup_row180_c06c09;\n'), encoding='utf-8')
    env = {**os.environ, 'CARGO_BUILD_JOBS': '2', 'CMAKE_BUILD_PARALLEL_LEVEL': '1'}
    r = subprocess.run(['cargo', 'test', '--locked', '--release', '--lib', '--target-dir', str(OUT / 'cargo'),
                        'startup_row180_c06c09'], cwd=crate, env=env, capture_output=True, text=True)
    (OUT / 'cargo-test.log').write_text(r.stdout + r.stderr, encoding='utf-8')
    assert r.returncode == 0 and 'test result: ok. 3 passed' in r.stdout, r.stdout[-800:]
    print('cargo test startup_row180_c06c09 (snapshot crate, own target dir): 3 passed', flush=True)


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--attach', action='store_true')
    p.add_argument('--cargo', action='store_true')
    args = p.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    rows = parse_table()
    admitted = table_rules(rows, MAPPED)
    print(f'rust table: 58 rows, rules re-derived; admitted returns = {[hex(a) for a in admitted]}', flush=True)
    static_proof(rows)
    fixture(rows)
    if args.attach:
        scratch_attach()
    if args.cargo:
        cargo_tests()
    print('row180 c06c09: all checks passed', flush=True)


if __name__ == '__main__':
    sys.exit(main())
