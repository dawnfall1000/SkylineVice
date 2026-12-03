"""SR master-enable option receipts. Does not launch retail; no Vulkan; no boot.

py -3.12 -B tools/title-startup/tests/rt/test_ps5_sr_enable.py            # preflight + unit checks
py -3.12 -B tools/title-startup/tests/rt/test_ps5_sr_enable.py --attach   # + scratch attach of the real installer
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
import hashlib
import os
import subprocess
import tempfile
from pathlib import Path

from installers.sched.attach_ps5_row188_189 import _pe
from installers.rt.attach_ps5_sr_enable import (CONTEXT, ENV, INDIRECT_DIFFUSE, SR, RUST_SOURCE, immediate,
                                  indirect_diffuse_option, install_sr_enable, parse_bool, preflight,
                                  rust_default, sr_option)
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-srenable'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
SOURCE = ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py'
WINDOWS = {SR.insn: SR.raw, INDIRECT_DIFFUSE.insn: INDIRECT_DIFFUSE.raw, **CONTEXT}


def real_read(path, is_elf):
    def read(rva, n):
        return observations(path, is_elf, [(rva - 0x10000 if is_elf else rva - 0x10000, n)])[0]
    return read


def check_preflight():
    for path, is_elf in ((ELF, True), (BASELINE, False)):
        got = observations(path, is_elf, [(va, len(raw)) for va, raw in WINDOWS.items()])
        assert got == list(WINDOWS.values()), [(hex(v), a.hex(), b.hex()) for v, a, b in zip(WINDOWS, got, WINDOWS.values()) if a != b]
        preflight(real_read(path, is_elf))
    # The one-byte site decodes as: 66 C7 05 <disp32> <imm16>; imm low byte = DD4, high = DD5.
    assert SR.imm == 0x063254E6 and _pe(SR.imm) == 0x063354E6 and SR.raw[7:] == b'\x01\x01'
    print(f'preflight: {len(WINDOWS)} windows equal in ELF and baseline PE; DD4 imm byte ELF {SR.imm:#010x} / PE {_pe(SR.imm):#010x} = 01')


def check_option():
    assert rust_default() is False, 'menu milestone default must be SR off'
    assert sr_option({}) is False and sr_option({ENV: '1'}) is True and sr_option({ENV: 'off'}) is False
    assert indirect_diffuse_option({}) is None and indirect_diffuse_option({'SKYLINEVICE_INDIRECT_DIFFUSE_ENABLED': '0'}) is False
    for bad in ('maybe', '2'):
        try:
            parse_bool(bad, ENV)
        except ValueError:
            continue
        raise AssertionError(bad)
    # Rust and Python agree on the immediate table (the Rust unit tests cover the Rust side).
    text = RUST_SOURCE.read_text(encoding='utf-8')
    assert 'SR_MASTER_ENABLE_IMMEDIATE_VA: u32 = 0x0632_54E6' in text and 'SR_MASTER_ENABLE_CELL_VA: u32 = 0x0B3F_3DD4' in text
    assert immediate(True) == 1 and immediate(False) == 0
    print('option: Rust default off; env/arg override parsed; Rust constants match the installer')


def fake_install(read, enabled, indirect=None):
    """Run install_sr_enable on a synthetic image; return (replacements, scene bytes)."""
    calls, scene = [], bytearray()
    def retarget(*a): pass
    def replace(start, end, digest, code):
        original = read(start, end - start)
        assert hashlib.sha256(original).hexdigest() == digest, 'digest must be of the exact original instruction'
        assert len(code) == len(original) and sum(a != b for a, b in zip(code, original)) == 1
        calls.append((start, end, code))
    receipt = install_sr_enable(read, replace, enabled, indirect)
    return calls, receipt


def check_installer():
    read = real_read(BASELINE, False)
    calls, receipt = fake_install(read, False)
    assert len(calls) == 1 and calls[0][0] == _pe(SR.insn) and calls[0][2][7] == 0x00 and calls[0][2][8] == 0x01 and calls[0][2][:7] == SR.raw[:7]
    assert receipt['sr_byte_pe_rva'] == 0x063354E6 and receipt['sr_byte'] == 0
    calls, _ = fake_install(read, True)
    assert calls == [], 'option ON must not write'
    calls, receipt = fake_install(read, False, False)
    assert [c[0] for c in calls] == [_pe(SR.insn), _pe(INDIRECT_DIFFUSE.insn)] and calls[1][2][7] == 0 and receipt['indirect_diffuse'] is False
    assert INDIRECT_DIFFUSE.imm == 0x062FE61A and calls[1][2][8] == 0x01  # B3EFE0D stays 1
    # Any drift anywhere in the checked windows refuses before writing.
    for site, raw in WINDOWS.items():
        def tampered(rva, n, site=site, raw=raw):
            data = bytearray(read(rva, n))
            lo = _pe(site)
            for i in range(n):
                if lo <= rva + i < lo + len(raw):
                    data[i] ^= 0x40
                    break
            return bytes(data)
        try:
            fake_install(tampered, False, False)
        except ValueError:
            continue
        raise AssertionError(f'tampered window {site:#x} was accepted')
    print('installer: OFF patches exactly byte ELF 063254E6 (digest-checked), ON writes nothing, companion optional, '
          f'{len(WINDOWS)} tamper cases refused before any write')


def scratch_attach(name, enabled, indirect=None):
    """Splice the option installer after the LAST install_* of the current tree's attach."""
    OUT.mkdir(parents=True, exist_ok=True)
    text = SOURCE.read_text(encoding='utf-8')
    lines = text.split('\n')
    last = max(i for i, l in enumerate(lines) if l.startswith('    install_') and 'scene_code' in l)
    assert enabled is None or True
    if name != 'reference':
        call = ('    print("SR_ENABLE_RECEIPT", install_sr_enable(read_instructions, replace_instructions, '
                f'enabled={enabled!r}, indirect_diffuse={indirect!r}))')
        lines.insert(last + 1, call)
        first_import = next(i for i, l in enumerate(lines) if l.startswith('from attach_ps5_'))
        lines.insert(first_import, 'from installers.rt.attach_ps5_sr_enable import install_sr_enable')
    script = OUT / f'attach_{name}.py'
    script.write_text('\n'.join(lines), encoding='utf-8')
    output = OUT / f'retail-{name}.exe'
    output.unlink(missing_ok=True)
    env = {**os.environ, 'PYTHONPATH': str(_SV_START)}
    env.pop(ENV, None)
    env.pop('SKYLINEVICE_INDIRECT_DIFFUSE_ENABLED', None)
    run = subprocess.run(['py', '-3.12', '-B', str(script), str(BASELINE), str(output)], cwd=ROOT, env=env,
                         capture_output=True, text=True)
    (OUT / f'attach_{name}.log').write_text(run.stdout + run.stderr, encoding='utf-8')
    run.check_returncode()
    return output, run.stdout


def pe_offset(data, rva):
    import struct
    pe, = struct.unpack_from('<I', data, 60)
    n, = struct.unpack_from('<H', data, pe + 6)
    opt, = struct.unpack_from('<H', data, pe + 20)
    for i in range(n):
        _, va, size, off = struct.unpack_from('<IIII', data, pe + 24 + opt + i * 40 + 8)
        if va <= rva < va + size:
            return off + rva - va
    raise ValueError(hex(rva))


def check_attach():
    ref, _ = scratch_attach('reference', None)          # current tree, unmodified
    on, out_on = scratch_attach('on', True)
    off, out_off = scratch_attach('off', False)
    both, out_both = scratch_attach('off_indirect_off', False, False)
    a, b, c, d = (p.read_bytes() for p in (ref, on, off, both))
    assert len(a) == len(b) == len(c) == len(d)
    assert a == b, 'option ON must equal the current tree byte for byte'
    diff = [i for i in range(len(b)) if b[i] != c[i]]
    site = pe_offset(b, _pe(SR.imm))
    assert diff == [site] and b[site] == 1 and c[site] == 0, diff
    assert c[site - 7:site - 4] == bytes.fromhex('66c705') and c[site + 1] == 1   # DD5 stays 1
    diff2 = [i for i in range(len(c)) if c[i] != d[i]]
    site2 = pe_offset(b, _pe(INDIRECT_DIFFUSE.imm))
    assert diff2 == [site2] and c[site2] == 1 and d[site2] == 0
    for out in (out_on, out_off, out_both):
        assert 'SR_ENABLE_RECEIPT' in out
    print(f'scratch attach (current tree + option after the last installer): ON == tree byte-identical; OFF differs at exactly '
          f'file offset {site:#x} (PE RVA {_pe(SR.imm):#010x}) 01 -> 00; companion adds exactly {site2:#x} '
          f'(RVA {_pe(INDIRECT_DIFFUSE.imm):#010x}). outputs in {OUT}')


if __name__ == '__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('--attach', action='store_true')
    args = cli.parse_args()
    check_preflight()
    check_option()
    check_installer()
    if args.attach:
        check_attach()
    print('OK')
