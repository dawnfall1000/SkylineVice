"""SR ray-tracing receipts: preflight, scratch attach, fixture run.

py -3.12 tools/title-startup/tests/rt/test_ps5_rt_trace.py [--fixture] [--attach]
Does not launch retail. --fixture builds and runs the RTX 5080 fixture;
--attach runs attach_ps5_arena.py on a scratch copy with this installer added.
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
import subprocess
import sys
from pathlib import Path

from installers.rt.attach_ps5_rt_trace import WINDOWS, install_rt_trace
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-rttrace'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
ARENA_DEPS = ROOT / 'target/arena-host/release/deps'
FIXTURE_SRC = ROOT / 'crates/skylinevice-arena-host/tests/startup_rt_trace_fixture.rs'


def preflight():
    spans = [(va, len(raw)) for va, raw in WINDOWS.items()]
    for path, is_elf in ((ELF, True), (BASELINE, False)):
        got = observations(path, is_elf, spans)
        assert got == list(WINDOWS.values()), [hex(v) for v, a, b in zip(WINDOWS, got, WINDOWS.values()) if a != b]
    calls = []
    install_rt_trace(bytearray(), 0, None, lambda *a: calls.append(a),
                     lambda rva, n: WINDOWS[rva - 0x10000][:n])
    assert calls == [], 'installer must not patch'
    # Mutation: a changed byte is refused.
    bad = dict(WINDOWS)
    first = next(iter(bad))
    try:
        install_rt_trace(bytearray(), 0, None, None,
                         lambda rva, n: (b'\x90' if rva - 0x10000 == first else WINDOWS[rva - 0x10000])[:n] + b'')
    except ValueError:
        pass
    else:
        raise AssertionError('mutated recorder byte was accepted')
    print(f'{len(WINDOWS)} SR windows equal in ELF and baseline PE; installer is read-only')


def build_fixture():
    d = ARENA_DEPS.as_posix()
    ash = next(ARENA_DEPS.glob('libash-1a73d902eb6b27d5.rlib'))
    anyhow = next(ARENA_DEPS.glob('libanyhow-f75d33db06c286de.rlib'))
    exe = OUT / 'out/startup_rt_trace_fixture.exe'
    exe.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(['rustc', '--edition', '2024', '-C', 'opt-level=1', '-L', f'dependency={d}',
                    '--extern', f'ash={ash.as_posix()}', '--extern', f'anyhow={anyhow.as_posix()}',
                    str(FIXTURE_SRC), '-o', str(exe)], check=True)
    return exe


def run_fixture():
    exe = build_fixture()
    res = subprocess.run([str(exe)], capture_output=True, text=True, timeout=300)
    text = res.stdout + res.stderr
    print('\n'.join(l for l in text.splitlines() if 'FXDB timing' not in l))
    assert res.returncode == 0 and 'FIXTURE PASS' in text, res.returncode
    for needle in ('0 mismatches', 'bit-exact', 'RTX 5080', 'hit mapping', '0 bit mismatches'):
        assert needle in text, needle


def scratch_attach():
    """Run the shared attach on a scratch copy with this installer added."""
    src = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf8')
    scratch = ROOT / 'tools/title-startup/_scratch_attach_rt_trace.py'
    marker = '    install_row180_passtables(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    assert marker in src
    patched = src.replace(marker, marker + '    install_rt_trace(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n')
    patched = patched.replace('from installers.sched.attach_ps5_row180_passtables import', 'from installers.rt.attach_ps5_rt_trace import install_rt_trace\nfrom attach_ps5_row180_passtables import', 1)
    scratch.write_text(patched, encoding='utf8')
    out = OUT / 'attach-scratch.exe'
    out.unlink(missing_ok=True)
    try:
        res = subprocess.run([sys.executable, str(scratch), str(BASELINE), str(out)], cwd=str(ROOT / 'tools/title-startup'),
                             capture_output=True, text=True, timeout=1200)
    finally:
        scratch.unlink(missing_ok=True)
    print((res.stdout + res.stderr)[-1500:])
    assert res.returncode == 0, res.returncode
    assert out.exists()
    got = observations(out, False, [(va, len(raw)) for va, raw in WINDOWS.items()])
    assert got == list(WINDOWS.values()), 'a later installer patched an SR recorder window'
    print('scratch attach ok:', out, out.stat().st_size, 'bytes; all', len(WINDOWS), 'windows unpatched in the full integrated set')


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--fixture', action='store_true')
    ap.add_argument('--attach', action='store_true')
    a = ap.parse_args()
    preflight()
    if a.fixture:
        run_fixture()
    if a.attach:
        scratch_attach()
