"""Survey stop 1 (r2-survey1): transient half-pair publication cuts.

1. Preflight: the six transient_transition windows equal the ELF and the baseline PE; the staged
   r2 survey PE retargets ELF 04236C3C / 04236C7B to thunks whose reject UD2s are PE RVA
   0x100be3aa and 0x100be614 (independent of the current tree, which has since grown 0x4ae bytes
   earlier in .svtext).
2. The real installer thunks run from synthetic x64 callers into SysV stub exports: accept replays
   the stock instruction and resumes, with registers and the five arguments exactly as the Rust
   owner expects; reject reaches the focused UD2 (separate process, expects 0xC000001D).
3. Optional: the combined attach on the baseline PE (``--attach``) still succeeds.

Usage: py -3.12 test_ps5_survey_stop1.py [--staged retail.exe] [--attach]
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

import installers.post.attach_ps5_transient_transition as mod
from installers.sched.attach_ps5_row188_189 import _pe

ROOT = _SV_ROOT
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
STAGED = ROOT / 'target/ps5-boot-native-menu-r2-survey1/retail.exe'
CUT1, CUT2 = 0x04236C3C, 0x04236C7B
STAGED_UD2 = {CUT1: 0x100BE3AA, CUT2: 0x100BE614}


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
    """Run the real installer with an ELF-backed byte reader; returns (patches, fragment, base)."""
    patches, scene, base = [], bytearray(), 0x2000
    names = {}

    def iat(name):
        return 0x800 + 8 * names.setdefault(name, len(names))

    def retarget(site, original, thunk, opcode):
        patches.append((site, bytes.fromhex(original), thunk, opcode))

    mod.install_transient_transition(scene, base, iat, retarget, lambda site, size: elf.read(site - 0x10000, size))
    return patches, scene, base, names


def preflight(elf, baseline, staged):
    patches, scene, base, names = run_installer(elf)
    assert len(patches) == 6, len(patches)
    for site, original, thunk, opcode in patches:
        assert elf.read(site - 0x10000, len(original)) == original
        assert baseline.read(site, len(original)) == original, f'baseline differs at {site:#x}'
        assert opcode == b'\xe9' and base <= thunk < base + len(scene)
    if staged is None:
        return
    for site, original, _, _ in patches:
        got = staged.read(site, 5)
        assert got[0] == 0xE9, f'staged PE site {site:#x} not retargeted'
        thunk = site + 5 + struct.unpack_from('<i', got, 1)[0]
        window = staged.read(thunk, 0x400)
        end = thunk + window.index(b'\x0f\x0b')
        if site - 0x10000 in STAGED_UD2:
            assert end == STAGED_UD2[site - 0x10000], (hex(site), hex(end))
            print(f'staged site {site:#x} -> thunk {thunk:#x}, reject UD2 {end:#x}')


# ---- x64 fixture ---------------------------------------------------------------------------

def build(patches, scene, base, names):
    k = C.windll.kernel32
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    size = 0x4400000
    mem = k.VirtualAlloc(None, size, 0x2000, 0x40)  # reserve RWX
    assert mem
    for lo, hi in ((0, 0x4000), (0x4246000, 0x4248000)):
        assert k.VirtualAlloc(mem + lo, hi - lo, 0x1000, 0x40)
    C.memmove(mem + base, bytes(scene), len(scene))
    log = C.create_string_buffer(0x100)
    log_addr = C.addressof(log)
    # SysV stub: record rdi, rsi, rdx, rcx, r8 and return log[0x28].
    stub = (b'\x48\xb8' + struct.pack('<Q', log_addr) + bytes.fromhex('488938' '48897008' '48895010' '48894818' '4c894020' '8a4028' 'c3'))
    stub_at = mem + 0x1000
    C.memmove(stub_at, stub, len(stub))
    for name, index in names.items():
        C.memmove(mem + 0x800 + 8 * index, struct.pack('<Q', stub_at), 8)
    for site, original, thunk, opcode in patches:
        if site not in (_pe(CUT1), _pe(CUT2)):
            continue  # only the two half-pair sites are committed in the fixture image
        C.memmove(mem + site, opcode + struct.pack('<i', thunk - (site + 5)), 5)
        C.memmove(mem + site + len(original), b'\xc3', 1)  # resume target returns to the caller
    return mem, log


def run_case(cut, accept):
    elf = Elf(ELF)
    patches, scene, base, names = run_installer(elf)
    mem, log = build(patches, scene, base, names)
    site = _pe(cut)
    frame = C.create_string_buffer(0x400)
    frame_base = C.addressof(frame)
    rbp = frame_base + 0x300
    r15 = rbp - 0x60
    C.memset(r15, 0xFF, 16)
    wrapper = 0x1004614200
    out = C.create_string_buffer(0x40)
    log[0x28] = 1 if accept else 0
    # synthetic caller: push rbp/r15/rbx, load registers, call the site, store results, pop, ret
    code = bytearray(bytes.fromhex('55' '4157' '53'))
    code += b'\x48\xbd' + struct.pack('<Q', rbp)
    code += b'\x49\xbf' + struct.pack('<Q', r15)
    code += b'\x48\xb8' + struct.pack('<Q', wrapper)
    code += b'\x48\xbb' + struct.pack('<Q', 0x1122334455667788)
    code += b'\x48\xb9' + struct.pack('<Q', 0xDEADBEEFCAFEBABE)
    code += bytes.fromhex('c5f857c0')  # vxorps xmm0 (stock zeroes it just before the site)
    code += b'\xe8' + struct.pack('<i', 0)  # fixed below
    call_at = len(code) - 4
    code += b'\x48\xb9' + struct.pack('<Q', C.addressof(out))
    code += bytes.fromhex('488919' '48896908' '48894110' '4c897918')  # rbx, rbp, rax, r15 -> out
    code += bytes.fromhex('5b' '415f' '5d' 'c3')
    caller = mem + 0x3000
    struct.pack_into('<i', code, call_at, (mem + site) - (caller + call_at + 4))
    C.memmove(caller, bytes(code), len(code))
    C.CFUNCTYPE(None)(caller)()
    rdi, rsi, rdx, rcx, r8 = struct.unpack_from('<5Q', log.raw)
    rbx_out, rbp_out, rax_out, r15_out = struct.unpack_from('<4Q', out.raw)
    ordinal = 0 if cut == CUT1 else 1
    assert (rdi, rsi, rdx) == (mem, ordinal, wrapper), (hex(rdi), rsi, hex(rdx))
    assert rcx == rbp - 0x14A and r8 == rbp - 0x60, (hex(rcx), hex(r8))
    assert (rbx_out, rbp_out, r15_out) == (0x1122334455667788, rbp, r15)
    if cut == CUT1:
        assert C.string_at(r15, 16) == bytes(16), 'stock vmovups [r15],xmm0 not replayed'
        assert rax_out == wrapper
    else:
        assert rax_out & 0xFFFF == 1 and rax_out >> 16 == wrapper >> 16, hex(rax_out)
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
