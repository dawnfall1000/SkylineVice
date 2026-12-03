"""Survey stop r4-2a (r4-survey2): regular decoration mode transition refused before the
decoration colour/depth owner was published.

1. Preflight: the two ``install_regular_decoration_mode`` windows (ELF 02BB3CD4 / 02BB791B)
   equal the ELF and the baseline PE; in the staged r4 PE they are retargeted to thunks whose
   reject UD2s are PE RVA 0x100C151A and 0x100C1797 (the surveyed stop and its follow-on).
2. x64 fixture: the real thunks run from synthetic callers into SysV stub exports. Result 1
   skips the stock ``call 11F5120`` and resumes at site+5, result 0 replays the stock call,
   a different return address takes the stock path without calling the export, result 2 reaches
   the focused UD2 (child process, 0xC000001D). Registers/flags are preserved.
3. Optional ``--attach``: the combined attach on the baseline PE still succeeds.

Usage: py -3.12 test_ps5_survey_stop_r4_2a.py [--staged retail.exe] [--attach]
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

import installers.frame.attach_ps5_regular_decoration_mode as mod

ROOT = _SV_ROOT
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
STAGED = ROOT / 'target/wk-integ-r4/retail.exe'
PE = 0x10000
SITES = (0x02BB3CD4, 0x02BB791B)
STAGED_UD2 = {0x02BB3CD4: 0x100C151A, 0x02BB791B: 0x100C1797}
CALLEE = 0x011F5120
RETURN = 0x0113C969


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


def run_installer():
    patches, scene, base, names = [], bytearray(), 0x2000, {}

    def iat(name):
        return 0x800 + 8 * names.setdefault(name, len(names))

    def retarget(site, original, thunk, opcode):
        patches.append((site, bytes.fromhex(original), thunk, opcode))

    mod.install_regular_decoration_mode(scene, base, iat, retarget)
    return patches, scene, base, names


def preflight(elf, baseline, staged):
    patches, scene, base, names = run_installer()
    assert [p[0] - PE for p in patches] == list(SITES), patches
    for site, original, thunk, opcode in patches:
        assert elf.read(site - PE, len(original)) == original
        assert baseline.read(site, len(original)) == original, f'baseline differs at {site:#x}'
        assert opcode == b'\xe9' and base <= thunk < base + len(scene)
    if staged is None:
        return
    for site, original, _, _ in patches:
        got = staged.read(site, 5)
        assert got[0] == 0xE9, f'staged PE site {site:#x} not retargeted'
        thunk = site + 5 + struct.unpack_from('<i', got, 1)[0]
        window = staged.read(thunk, 0x300)
        end = thunk + window.index(b'\x0f\x0b')
        assert end == STAGED_UD2[site - PE], (hex(site), hex(end))
        print(f'staged site {site:#x} -> thunk {thunk:#x}, reject UD2 {end:#x}')


def build(patches, scene, base, names, marker):
    k = C.windll.kernel32
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    mem = k.VirtualAlloc(None, 0x2C00000, 0x2000, 0x40)
    assert mem
    for lo, hi in ((0, 0x4000), (CALLEE + PE & ~0xFFF, (CALLEE + PE & ~0xFFF) + 0x1000),
                   (SITES[0] + PE & ~0xFFF, (SITES[0] + PE & ~0xFFF) + 0x1000),
                   (SITES[1] + PE & ~0xFFF, (SITES[1] + PE & ~0xFFF) + 0x1000)):
        assert k.VirtualAlloc(mem + lo, hi - lo, 0x1000, 0x40)
    C.memmove(mem + base, bytes(scene), len(scene))
    log = C.create_string_buffer(0x100)
    la = C.addressof(log)
    # SysV stub: record rdi, rsi, rdx, rcx; count calls; return log[0x28] (32-bit).
    stub = (b'\x48\xb8' + struct.pack('<Q', la)
            + bytes.fromhex('488938' '48897008' '48895010' '48894818' 'ff4030' '8b4028' 'c3'))
    stub_at = mem + 0x1000
    C.memmove(stub_at, stub, len(stub))
    for _, index in names.items():
        C.memmove(mem + 0x800 + 8 * index, struct.pack('<Q', stub_at), 8)
    # stock callee marks that it ran, then returns to the retargeted call's return address
    callee = b'\x48\xb8' + struct.pack('<Q', C.addressof(marker)) + b'\xc6\x00\x01\xc3'
    C.memmove(mem + CALLEE + PE, callee, len(callee))
    for site, original, thunk, opcode in patches:
        C.memmove(mem + site, opcode + struct.pack('<i', thunk - (site + 5)), 5)
        C.memmove(mem + site + 5, b'\xc3', 1)  # resume target returns to the synthetic caller
    return mem, log


def run_case(site_elf, result, good_return=True):
    patches, scene, base, names = run_installer()
    marker = C.create_string_buffer(8)
    mem, log = build(patches, scene, base, names, marker)
    site = site_elf + PE
    frame = C.create_string_buffer(0x100)
    rbp = C.addressof(frame) + 0x40
    ret = (mem + RETURN + PE) if good_return else mem + 0x777
    C.memmove(rbp + 8, struct.pack('<Q', ret), 8)
    out = C.create_string_buffer(0x40)
    log[0x28] = result
    renderer, selector, receiver = 0, 1 if site_elf == SITES[0] else 2, 0x100460A000
    code = bytearray(bytes.fromhex('55' '4157' '4154' '53'))  # push rbp,r15,r12,rbx
    code += b'\x48\xbd' + struct.pack('<Q', rbp)
    code += b'\x49\xbc' + struct.pack('<Q', receiver)
    code += b'\x48\xbb' + struct.pack('<Q', 0x1122334455667788)
    code += b'\x49\xbf' + struct.pack('<Q', 0xA5A5A5A55A5A5A5A)
    code += b'\x48\xbf' + struct.pack('<Q', renderer)
    code += b'\xbe' + struct.pack('<I', selector)
    code += b'\xe8' + struct.pack('<i', 0)
    call_at = len(code) - 4
    code += b'\x48\xb8' + struct.pack('<Q', C.addressof(out))
    code += bytes.fromhex('488918' '48896808' '4c896010' '4c897818')  # rbx,rbp,r12,r15 -> out
    code += bytes.fromhex('5b' '415c' '415f' '5d' 'c3')
    caller = mem + 0x3000
    struct.pack_into('<i', code, call_at, (mem + site) - (caller + call_at + 4))
    C.memmove(caller, bytes(code), len(code))
    C.CFUNCTYPE(None)(caller)()
    rdi, rsi, rdx, rcx = struct.unpack_from('<4Q', log.raw)
    calls = log.raw[0x30]
    rbx_o, rbp_o, r12_o, r15_o = struct.unpack_from('<4Q', out.raw)
    assert (rbx_o, rbp_o, r12_o, r15_o) == (0x1122334455667788, rbp, receiver, 0xA5A5A5A55A5A5A5A)
    if not good_return:
        assert calls == 0 and marker.raw[0] == 1, 'foreign caller must replay the stock call untouched'
        print(f'site {site_elf:#x}: foreign return address -> stock call, export not entered')
        return
    # export args: rdi=image base, rsi=renderer (legacy context), rdx=selector, rcx=receiver
    assert (rdi, rsi, rdx, rcx) == (mem, renderer, selector, receiver), (hex(rdi), rsi, rdx, hex(rcx))
    assert calls == 1
    if result == 1:
        assert marker.raw[0] == 0, 'native success must skip the stock call'
        print(f'site {site_elf:#x}: native result 1 skips stock call, resumes at site+5')
    else:
        assert result == 0 and marker.raw[0] == 1
        print(f'site {site_elf:#x}: native result 0 replays stock call')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--staged', default=str(STAGED))
    parser.add_argument('--attach', action='store_true')
    parser.add_argument('--case')
    args = parser.parse_args()
    if args.case:
        kind, idx = args.case[:-1], int(args.case[-1])
        site = SITES[idx]
        run_case(site, {'ok': 1, 'stock': 0, 'rej': 2, 'foreign': 1}[kind], kind != 'foreign')
        print('RETURNED')
        return
    preflight(Elf(ELF), Image(BASELINE), Image(args.staged) if Path(args.staged).exists() else None)
    print('preflight ok')
    for case in ('ok0', 'ok1', 'stock0', 'stock1', 'foreign0', 'foreign1'):
        r = subprocess.run([sys.executable, __file__, '--case', case], capture_output=True, text=True)
        assert r.returncode == 0 and 'RETURNED' in r.stdout, (case, r.returncode, r.stdout, r.stderr)
        print(r.stdout.replace('RETURNED', '').strip())
    for case in ('rej0', 'rej1'):
        r = subprocess.run([sys.executable, __file__, '--case', case], capture_output=True, text=True)
        assert r.returncode & 0xFFFFFFFF == 0xC000001D and 'RETURNED' not in r.stdout, \
            (r.returncode, r.stdout, r.stderr)
        print(f'case {case}: result 2 reached the focused UD2 (exit {r.returncode & 0xFFFFFFFF:#x})')
    if args.attach:
        import installers.abi.attach_ps5_arena as attach
        out = attach.attach(bytearray(BASELINE.read_bytes()))
        assert len(out) > BASELINE.stat().st_size
        print('combined attach ok')
    print('PASS')


if __name__ == '__main__':
    main()
