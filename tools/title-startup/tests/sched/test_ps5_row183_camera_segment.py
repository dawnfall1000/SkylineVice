"""Verify row 183's read-only witness against retail bytes and a disposable x64 process.

This never launches the title or claims render coverage. The fixture substitutes only
module-relative addresses in the CDB commands and executes all logging branches.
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
import os
import re
import struct
import subprocess
import tempfile
from pathlib import Path

from tests.prim.test_ps5_prim_agcdirect import observations

ROOT = _SV_ROOT
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
WITNESS = ROOT / 'target/census/row183-witness.cdb'
CDB = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
DELTA = 0x10000

SITES = {
    0x0449DA49: 'site_callback',
    0x0196A715: 'site_id', 0x0196AD9F: 'site_a', 0x0196AE60: 'site_b',
    0x011F71D3: 'site_span', 0x011F753F: 'site_wait', 0x000B4D32: 'site_publish',
}
LABELS = SITES | {0x036DCE54: 'ret_camera', 0x0196ADA4: 'ret_a', 0x0196AE65: 'ret_b'}


def preflight(pe_paths):
    edges = {0x0449DA49: 0x036DC7C0, 0x036DCE4F: 0x01969FC0, 0x0196AD9F: 0x011F7180,
             0x0196AE60: 0x011F7180, 0x011F753F: 0x00255CC0,
             0x011F7771: 0x000B44E0}
    expected = {0x0196A715: bytes.fromhex('4839b8e0ffffff488b98d8ffffff0f94c14885db0f95c020c83c017420'),
                0x011F71D3: bytes.fromhex('448baf90e60100'),
                0x011F7529: bytes.fromhex('488b83e0900400 488b3cf8 4883ffff 7411'),
                0x000B4D32: bytes.fromhex('488908')}
    for va, dest in edges.items():
        expected[va] = b'\xe8' + struct.pack('<i', dest - va - 5)
    ranges = [(va, len(raw)) for va, raw in expected.items()]
    for path in (ELF, *pe_paths):
        actual = observations(path, path == ELF, ranges)
        for (va, _), raw, want in zip(ranges, actual, expected.values(), strict=True):
            assert raw == want, (path, hex(va), raw.hex(), want.hex())
        if path != ELF:
            (tls,) = observations(path, False, [(0x0196A70C, 1)])
            assert tls == b'\xe9', (path, 'missing staged TLS translation')
        print(f'{path.parent.name}/{path.name}: {len(ranges)} byte/edge checks pass')

    text = WITNESS.read_text(encoding='ascii')
    lines = text.splitlines()
    bp_sites = []
    for line in lines:
        if line.startswith('$$ '):
            assert ';' not in line
        elif line == '.echo ROW183_WITNESS_ARMED':
            continue
        else:
            m = re.fullmatch(r'bp retail\+0x([\dA-F]+) ".*;gc"', line)
            assert m and not re.search(r'(?:^|;)\s*q\s*(?:;|\")', line), line
            bp_sites.append(int(m[1], 16) - DELTA)
    assert bp_sites == list(SITES), bp_sites
    return text


# Win64 caller frame and synthetic guest state. Actual TLS comparison and
# receipt store execute. The GPU submission is deliberately not simulated.
ASM = r'''
.intel_syntax noprefix
.text
.globl main
main:
    push rbx
    push rdi
    push rsi
    sub rsp, 32
    lea rax, [rip + ctx]
    mov [rip + tls_ctx], rax
    mov [rip + record + 0xa0], rax
    lea rax, [rip + header]
    mov [rip + ctx + 0x12118], rax
    lea rax, [rip + slots]
    mov [rip + ctx + 0x490e0], rax
    mov qword ptr [rip + slots + 24], 0x31
    mov dword ptr [rip + ctx + 0x490d0], 3
    mov dword ptr [rip + ctx + 0x1e690], 1
    mov edi, 2
site_callback:
    nop
fixture_again:
    call camera_fn
ret_camera:
    cmp qword ptr [rip + tls_cam], 0
    jne active_done
    call camera_fn  # unrelated return site and inactive identity
    lea rdi, [rip + camera]
    mov [rip + tls_cam], rdi
    jmp fixture_again
active_done:
    call publish
    cmp qword ptr [rip + slots + 24], 0x32
    jne failed
finish:
    xor eax, eax
    jmp done
failed:
    mov eax, 97
done:
    add rsp, 32
    pop rsi
    pop rdi
    pop rbx
    ret
camera_fn:
    push rbp
    mov rbp, rsp
    lea rax, [rip + tls_end]
    lea rdi, [rip + camera]
site_id:
    cmp [rax-0x20], rdi
    mov rbx, [rax-0x28]
    jne camera_done
    mov rdi, rbx
site_a:
    call rollover
ret_a:
    mov rdi, rbx
site_b:
    call rollover
ret_b:
camera_done:
    pop rbp
    ret
rollover:
    push rbp
    mov rbp, rsp
    lea r8, [rip + record]
site_span:
    mov r11d, [rbx+0x1e690]
    mov rax, [rbx+0x490e0]
    mov rdi, [rax+24]
site_wait:
    nop
    pop rbp
    ret
publish:
    push rbp
    mov rbp, rsp
    lea rax, [rip + slots + 24]
    lea rsi, [rip + record]
    mov ecx, 0x32
site_publish:
    mov [rax], rcx
    pop rbp
    ret
.data
.p2align 3
header: .long 0x0200ab00
record: .space 0x68
.long 7
.space 0x34
.quad 0
.space 8
.byte 2
camera: .space 0x6c0
.long 0x11223344, 0x55667788, 0x12345678
.space 0x4a
.byte 1
tls_ctx: .quad 0
tls_cam: .quad 0
.space 0x18
tls_end:
slots: .space 32
ctx: .space 0x49100
'''


def x64_witness(text, cdb, scratch):
    source = scratch / 'fixture.S'
    source.write_text(ASM, encoding='ascii')
    exe = scratch / 'retail.exe'
    image = 0x140000000
    subprocess.run(['clang', str(source), '-Wl,--image-base,0x140000000', '-o', str(exe)], check=True)
    symbols = subprocess.check_output(['llvm-nm', str(exe)], text=True)
    rvas = {m[3]: int(m[1], 16) - image for line in symbols.splitlines()
            if (m := re.fullmatch(r'([\da-fA-F]+) (\w) (\w+)', line))}
    pe = exe.read_bytes()
    entry_rva = struct.unpack_from('<I', pe, struct.unpack_from('<I', pe, 0x3c)[0] + 0x28)[0]
    remapped = re.sub(r'retail\+0x([0-9A-Fa-f]+)',
                      lambda m: f'(@$exentry-0x{entry_rva:x}+0x{rvas[LABELS[int(m[1], 16)-DELTA]]:x})', text)
    witness = scratch / 'fixture.cdb'
    witness.write_text(remapped, encoding='ascii')
    command = f'$$><{witness.as_posix()};bl;g'
    result = subprocess.run([cdb, '-G', '-c', command, str(exe)], cwd=scratch,
                            capture_output=True, text=True, errors='replace', timeout=35)
    log = result.stdout + result.stderr
    (scratch / 'cdb.log').write_text(log, encoding='utf-8')
    lines = [line for line in log.splitlines() if re.match(r'^ROW183_\w+(?: |$)', line)]
    markers = [line.split()[0] for line in lines]
    expected = ['ROW183_WITNESS_ARMED', 'ROW183_CALLBACK', 'ROW183_ID', 'ROW183_ID',
                'ROW183_ROLLOVER_A', 'ROW183_SPAN', 'ROW183_RING_WAIT', 'ROW183_ROLLOVER_B',
                'ROW183_SPAN', 'ROW183_RING_WAIT', 'ROW183_DCB_PUBLISH']
    assert result.returncode == 0 and markers == expected, log
    assert 'Syntax error' not in log and 'Memory access error' not in log, log
    assert 'mode=2' in lines[1], log
    inactive, active = lines[2:4]
    for row in (inactive, active):
        assert 'mode=1 oldMask=11223344 dirty=55667788 newMask=12345678' in row, log
    assert 'active=0000000000000000' in inactive, log
    found = re.search(r'camera=([0-9a-f`]+)', active)
    assert found, log
    assert f'active={found[1]}' in active, log
    assert all('slot=3' in s and re.search(r'prior=0*31\b', s) for s in lines if s.startswith('ROW183_RING_WAIT')), log
    assert re.search(r'next=0*32\b', lines[-1]), log
    print('x64 CDB: inactive and active identity, unrelated caller filtered, both conditional waits and receipt store')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--pe', action='append', type=Path, default=[])
    p.add_argument('--cdb', default=CDB)
    p.add_argument('--bytes-only', action='store_true')
    args = p.parse_args()
    text = preflight((BASELINE, *args.pe))
    if not args.bytes_only:
        scratch = os.environ.get('TMPDIR') or Path(os.environ['LOCALAPPDATA']) / 'hermes/cache/scratch'
        with tempfile.TemporaryDirectory(prefix='row183-x64-', dir=scratch) as d:
            x64_witness(text, args.cdb, Path(d))


if __name__ == '__main__':
    main()
