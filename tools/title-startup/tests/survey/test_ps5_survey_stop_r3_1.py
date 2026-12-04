"""Survey stop r3-1 (r3-survey2): B2-B5 transient companion publication cut.

The first focused UD2 of the boot is the reject path of the ``publish`` thunk for ELF 0532D83A
(companion attachment, factory 0532D82A). Staged PE RVA 0x100c425a. The second UD2 (0x100c44c8) is the
same operation for the optional factory (ELF 0532D889 / factory 0532D873) and is reached only as
fallout of skipping the first.

1. Preflight: the patch windows equal the ELF and the baseline PE; the staged r3 PE retargets the
   two sites to thunks whose reject UD2s are PE RVA 0x100c425a and 0x100c44c8 (independent of the
   current tree).
2. The real installer thunks run from synthetic x64 callers into SysV stub exports: accept replays
   the stock stores, resumes and passes (image, entry=r15-8, wrapper, factory ELF, desc, clear);
   reject reaches the focused UD2 (separate process, expects 0xC000001D).
3. The owner source identifies records by (hash key, factory), not by registry ID.
4. Optional: the combined attach on the baseline PE (``--attach``) still succeeds.

Usage: py -3.12 test_ps5_survey_stop_r3_1.py [--staged retail.exe] [--attach]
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
import struct
import subprocess
import sys
from pathlib import Path

import installers.post.attach_ps5_transient_b2_b5 as mod
from installers.sched.attach_ps5_row188_189 import _pe

ROOT = _SV_ROOT
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
STAGED = ROOT / 'target/ps5-boot-current/retail.exe'
RUST = ROOT / 'crates/skylinevice-arena-host/src/post/startup_output/startup_transient_b2_b5.rs'
CUT1, CUT2 = 0x0532D83A, 0x0532D889
FACTORY = {CUT1: 0x0532D82A, CUT2: 0x0532D873}
STAGED_UD2 = {CUT1: 0x100C425A, CUT2: 0x100C44C8}
STOCK = {CUT1: bytes.fromhex('49894728'), CUT2: bytes.fromhex('49894708')}


class Elf:
    def __init__(self, path):
        self.data = Path(path).read_bytes()
        phoff, = struct.unpack_from('<Q', self.data, 32)
        entsize, count = struct.unpack_from('<HH', self.data, 54)
        self.loads = [struct.unpack_from('<IIQQQQ', self.data, phoff + entsize * i) for i in range(count)]

    def read(self, va, size):
        for kind, _, offset, start, _, filesz in self.loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return self.data[offset + va - start:offset + va - start + size]
        raise ValueError(f'not file-backed: {va:#x}')


class Image:
    def __init__(self, path):
        self.data = Path(path).read_bytes()
        peoff, = struct.unpack_from('<I', self.data, 0x3c)
        ns, = struct.unpack_from('<H', self.data, peoff + 6)
        opt, = struct.unpack_from('<H', self.data, peoff + 20)
        self.sections = [struct.unpack_from('<8sIIII', self.data, peoff + 24 + opt + 40 * i) for i in range(ns)]

    def read(self, rva, size):
        for _, vs, start, filesz, offset in self.sections:
            if start <= rva and rva + size <= start + max(vs, filesz):
                return self.data[offset + rva - start:offset + rva - start + size]
        raise ValueError(f'not file-backed: {rva:#x}')


def run_installer(elf):
    """Run the real installer with an ELF-backed byte reader; returns (patches, fragment, base, names)."""
    patches, scene, base = [], bytearray(), 0x2000
    names = {}

    def iat(name):
        return 0x800 + 8 * names.setdefault(name, len(names))

    def retarget(site, original, thunk, opcode):
        patches.append((site, bytes.fromhex(original), thunk, opcode))

    mod.install_transient_b2_b5(scene, base, iat, retarget, lambda site, size: elf.read(site - 0x10000, size))
    return patches, scene, base, names


def preflight(elf, baseline, staged):
    patches, scene, base, names = run_installer(elf)
    assert len(patches) == 10, len(patches)
    for site, original, thunk, opcode in patches:
        assert elf.read(site - 0x10000, len(original)) == original
        assert baseline.read(site, len(original)) == original, f'baseline differs at {site:#x}'
        assert opcode == b'\xe9' and base <= thunk < base + len(scene)
    assert {_pe(c) for c in (CUT1, CUT2)} <= {p[0] for p in patches}
    if staged is None:
        return
    for site, original, _, _ in patches:
        if site - 0x10000 not in STAGED_UD2:
            continue
        got = staged.read(site, 5)
        assert got[0] == 0xE9, f'staged PE site {site:#x} not retargeted'
        thunk = site + 5 + struct.unpack_from('<i', got, 1)[0]
        window = staged.read(thunk, 0x400)
        end = thunk + window.index(b'\x0f\x0b')
        assert end == STAGED_UD2[site - 0x10000], (hex(site), hex(end))
        print(f'staged site {site:#x} -> thunk {thunk:#x}, reject UD2 {end:#x}')


def source_contract():
    text = RUST.read_text(encoding='utf-8')
    assert 'recipe_for(key, factory_elf)' in text
    assert 'checked_sub(1)\n        .and_then(|index| RECORDS.get(usize::from(index)))\n        .context("unexpected stock transient identity")' not in text
    print('owner identifies records by (key, factory)')


# ---- x64 fixture ---------------------------------------------------------------------------

def build(patches, scene, base, names):
    k = C.windll.kernel32
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    size = 0x5500000
    mem = k.VirtualAlloc(None, size, 0x2000, 0x40)  # reserve RWX
    assert mem
    for lo, hi in ((0, 0xB000), (0x533D000, 0x533E000)):
        assert k.VirtualAlloc(mem + lo, hi - lo, 0x1000, 0x40)
    C.memmove(mem + base, bytes(scene), len(scene))
    assert base + len(scene) < 0x9000
    log = C.create_string_buffer(0x100)
    log_addr = C.addressof(log)
    # SysV stub: record rdi, rsi, rdx, rcx, r8, r9 and return log[0x30].
    stub = (b'\x48\xb8' + struct.pack('<Q', log_addr)
            + bytes.fromhex('488938' '48897008' '48895010' '48894818' '4c894020' '4c894828' '8a4030' 'c3'))
    stub_at = mem + 0x1000
    C.memmove(stub_at, stub, len(stub))
    for name, index in names.items():
        C.memmove(mem + 0x800 + 8 * index, struct.pack('<Q', stub_at), 8)
    for site, original, thunk, opcode in patches:
        if site not in (_pe(CUT1), _pe(CUT2)):
            continue
        C.memmove(mem + site, opcode + struct.pack('<i', thunk - (site + 5)), 5)
        C.memmove(mem + site + len(original), b'\xc3', 1)  # resume target returns to the caller
    return mem, log


def run_case(cut, accept):
    elf = Elf(ELF)
    patches, scene, base, names = run_installer(elf)
    mem, log = build(patches, scene, base, names)
    site = _pe(cut)
    frame = C.create_string_buffer(0x400)
    rbp = C.addressof(frame) + 0x300
    entry = C.create_string_buffer(0x80)
    entry_addr = C.addressof(entry)
    r15 = entry_addr + 8
    wrapper = 0x1004614200
    out = C.create_string_buffer(0x40)
    log[0x30] = 1 if accept else 0
    code = bytearray(bytes.fromhex('55' '4157' '53'))
    code += b'\x48\xbd' + struct.pack('<Q', rbp)
    code += b'\x49\xbf' + struct.pack('<Q', r15)
    code += b'\x48\xb8' + struct.pack('<Q', wrapper)
    code += b'\x48\xbb' + struct.pack('<Q', 0x1122334455667788)
    code += b'\x48\xb9' + struct.pack('<Q', 0xDEADBEEFCAFEBABE)
    code += bytes.fromhex('c5f857c0')
    code += b'\xe8' + struct.pack('<i', 0)
    call_at = len(code) - 4
    code += b'\x48\xb9' + struct.pack('<Q', C.addressof(out))
    code += bytes.fromhex('488919' '48896908' '48894110' '4c897918' '48895120')  # rbx, rbp, rax, r15, rdx -> out
    code += bytes.fromhex('5b' '415f' '5d' 'c3')
    caller = mem + 0x9000
    struct.pack_into('<i', code, call_at, (mem + site) - (caller + call_at + 4))
    C.memmove(caller, bytes(code), len(code))
    C.CFUNCTYPE(None)(caller)()
    rdi, rsi, rdx, rcx, r8, r9 = struct.unpack_from('<6Q', log.raw)
    rbx_out, rbp_out, rax_out, r15_out, rdx_out = struct.unpack_from('<5Q', out.raw)
    assert (rdi, rsi, rdx, rcx) == (mem, entry_addr, wrapper, FACTORY[cut]), (hex(rdi), hex(rsi), hex(rdx), hex(rcx))
    assert (r8, r9) == (rbp - 0x82, rbp - 0x50), (hex(r8), hex(r9))
    assert (rbx_out, rbp_out, r15_out) == (0x1122334455667788, rbp, r15)
    slot = 0x28 if cut == CUT1 else 8
    assert struct.unpack_from('<Q', entry.raw, 8 + slot)[0] == wrapper, 'stock publication store not replayed'
    if cut == CUT1:
        assert rax_out == 0, hex(rax_out)  # stock mov eax,0 replayed
    else:
        assert rax_out == wrapper and rdx_out == rbp - 0x90, (hex(rax_out), hex(rdx_out))  # stock lea rdx,[rbp-0x90]
    print(f'cut {cut:#x} accept: args, preserved registers and stock replay verified')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--staged', default=str(STAGED))
    parser.add_argument('--attach', action='store_true')
    parser.add_argument('--case', choices=['c1', 'c2', 'c1r', 'c2r'])
    args = parser.parse_args()
    if args.case:
        run_case(CUT1 if args.case.startswith('c1') else CUT2, not args.case.endswith('r'))
        print('RETURNED')  # a reject must never get here
        return
    elf = Elf(ELF)
    staged = Image(args.staged) if Path(args.staged).exists() else None
    preflight(elf, Image(BASELINE), staged)
    source_contract()
    print('preflight ok')
    for case in ('c1', 'c2'):
        subprocess.run([sys.executable, __file__, '--case', case], check=True)
    for case in ('c1r', 'c2r'):
        result = subprocess.run([sys.executable, __file__, '--case', case], capture_output=True, text=True)
        assert result.returncode & 0xFFFFFFFF == 0xC000001D and 'RETURNED' not in result.stdout, \
            (result.returncode, result.stdout, result.stderr)
        print(f'case {case}: reject reached the focused UD2 (exit {result.returncode & 0xFFFFFFFF:#x})')
    if args.attach:
        import installers.abi.attach_ps5_arena as attach
        out = attach.attach(bytearray(BASELINE.read_bytes()))
        assert len(out) > BASELINE.stat().st_size
        print('combined attach ok')
    print('PASS')


if __name__ == '__main__':
    main()
